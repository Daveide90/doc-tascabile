//! «Ritaglia e ingrandisci» (0.10.2, progetto del 9/12/2026): un riquadro di una pagina del PDF
//! diventa un foglio A4, A3, A5 o un'etichetta 10×15 cm, in un PDF nuovo in Documents/Tascabile.
//! La richiesta dell'autore: «un'etichetta piccola nel documento originale che diventa un'etichetta
//! tutto schermo nel file che voglio».
//!
//! Sulla pagina che si legge compare un riquadro, già attorno alla parte stampata quando il thread
//! `ritaglio-inchiostro` la trova (finché non la trova, la pagina con un decimo di margine). Si
//! sposta col dito, si misura dai due pallini come il rettangolo di Oscura (stesse funzioni), e un
//! dito fuori dal riquadro ne disegna uno nuovo, anche su un'altra pagina; due dita ingrandiscono
//! la pagina. «Ingrandisci» apre il foglio con il foglio da usare, «tutte le pagine» e «Crea».
//!
//! Il PDF lo fa la stampa del motore (`tascabile_pdf::stampa`), sul thread del motore: vettoriale,
//! e senza il resto della pagina (tolto davvero, non solo nascosto). Il documento aperto non cambia;
//! la finestra «Ritaglio pronto» dice dov'è, con Stampa, Condividi e, se il PDF aperto non ha niente
//! da salvare, «Apri il ritaglio».

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use eframe::egui::{self, Color32, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, WidgetInfo, WidgetType, pos2, vec2};

use tascabile_pdf::Misura;
use tascabile_pdf::stampa::{Foglio, Lavoro, MASSIMO_PAGINE_RITAGLIO, riquadro_inchiostrato};
use tascabile_platform::diagnosi;
use tascabile_touch::tema::{self, Carattere};
use tascabile_touch::{BarraContesto, Chip, Dialogo, Peso, Pulsante, RispostaDialogo, Tipo, Voce, etichetta_sezione, icone, t};

use crate::TascabileApp;
use crate::pdf_lavoro::AzioneSalva;
use crate::pdf_modifica::{ANNULLA_OSCURA, MANIGLIA, PRESA_OSCURA, da_due_punti, maniglie_oscura, misurato_oscura, spostato_oscura};

/// La voce nel menu e negli Strumenti, e il titolo del foglio.
pub(crate) const RITAGLIA: &str = "Ritaglia e ingrandisci";
pub(crate) const RITAGLIO_NON_FATTO: &str = "Ritaglio non riuscito";
/// Il motore rifiuta: la stampa è vietata, o l'oscuramento del resto della pagina.
pub(crate) const RITAGLIO_VIETATO: &str = "Chi ha creato questo PDF non permette di stamparlo o di modificarlo: il ritaglio non si può fare.";
pub(crate) const SPIEGA_RITAGLIO: &str = "Sposta il riquadro col dito, o tiralo da un pallino";
pub(crate) const INGRANDISCI: &str = "Ingrandisci";
const SU_CHE_FOGLIO: &str = "Su che foglio";
pub(crate) const TUTTE_LE_PAGINE: &str = "Tutte le pagine";
const STESSO_RIQUADRO: &str = "Lo stesso riquadro su ogni pagina, un foglio per pagina";
pub(crate) const CREA: &str = "Crea";
const DOVE_NASCE: &str = "Nasce un PDF nuovo in Documents/Tascabile con dentro solo il riquadro, ingrandito. Questo PDF resta com'è.";
pub(crate) const RITAGLIO_PRONTO: &str = "Ritaglio pronto";
pub(crate) const RITAGLIO_SENZA_PASSWORD: &str = "Il ritaglio sarà senza password";
pub(crate) const SPIEGA_SENZA_PASSWORD: &str = "Questo PDF si apre con una password, il ritaglio no: chi ha il file lo apre senza scriverla. Va in Documents/Tascabile, dove possono leggerlo anche le app che hanno il permesso dei file.";
pub(crate) const CREA_SENZA_PASSWORD: &str = "Crea senza password";
pub(crate) const STAMPA_DI_UN_PDF_CON_PASSWORD: &str = "Questo PDF ha una password";
pub(crate) const SPIEGA_STAMPA_SENZA_PASSWORD: &str = "Per stamparlo il telefono passa alla stampa una copia senza password. Se nella finestra di stampa scegli «Salva come PDF», anche quel file sarà senza password.";
pub(crate) const APRI_IL_RITAGLIO: &str = "Apri il ritaglio";
const PREPARO_LA_STAMPA: &str = "Preparo la stampa…";
const PREPARO_IL_RITAGLIO: &str = "Preparo il ritaglio…";

/// Il riquadro di partenza, prima che arrivi quello della parte stampata: un decimo di margine.
const MARGINE_INIZIALE: f32 = 0.1;
/// Un riquadro nuovo più piccolo di tanti pt per lato non si prende (era un tocco).
const MINIMO_NUOVO: f32 = 10.0;
/// Un riquadro che comincia a meno di tanti dp dalla cima delle pagine ha il pallino sotto la riga
/// che spiega: allora la riga va in fondo, sopra la barra.
const RIGA_IN_CIMA: f32 = 64.0;
/// Il velo sulla pagina fuori dal riquadro.
const VELO: Color32 = Color32::from_rgba_unmultiplied_const(0, 0, 0, 110);

/// Il ritaglio del PDF aperto: il riquadro che si sceglie e il ritaglio appena fatto.
#[derive(Default)]
pub(crate) struct StatoRitaglio {
    pub(crate) attivo: Option<Riquadro>,
    /// Il PDF del ritaglio appena scritto: la finestra «Ritaglio pronto».
    pub(crate) pronto: Option<PathBuf>,
    /// Il ritaglio di un PDF con la password, che aspetta il sì: la stampa del motore toglie la
    /// cifratura, e il ritaglio va in Documents/Tascabile, dove lo leggono anche le app che hanno
    /// il permesso dei file (piano del 9/12, sezione 3).
    pub(crate) senza_password: Option<Lavoro>,
    /// La stampa di un PDF con la password, che aspetta il sì all'avviso: alla stampa va una copia
    /// senza password (controllo di Neon del 9/12, punto 1).
    pub(crate) stampa_senza_password: bool,
}

/// Il riquadro sulla pagina (pt della pagina come si vede, asse che scende) con le scelte del foglio.
pub(crate) struct Riquadro {
    pub(crate) pagina: usize,
    pub(crate) rettangolo: [f32; 4],
    pub(crate) foglio: Foglio,
    pub(crate) tutte: bool,
    gesto: Option<Gesto>,
    /// La parte stampata della pagina, che arriva dal suo thread.
    inchiostro: Option<Attesa>,
    /// Il dito ha già toccato il riquadro: quello che arriva dopo dal thread non lo sposta più.
    toccato: bool,
}

/// La risposta del thread che cerca la parte stampata. Finché questa attesa c'è, la ricerca serve:
/// quando sparisce (il riquadro si chiude, il PDF si chiude, un altro riquadro prende il posto)
/// una ricerca ancora in coda non parte più.
struct Attesa {
    arriva: Receiver<Option<[f32; 4]>>,
    _serve: Arc<()>,
}

/// I lavori in sottofondo di un genere, uno alla volta in tutta l'app (controllo di Neon del 9/12
/// sulla 0.10.2: il thread `ritaglio-inchiostro` nasceva a ogni apertura del riquadro, senza
/// limite e senza modo di fermarlo; aprendo e chiudendo il riquadro su pagine pesanti i disegni
/// si accumulavano). Un lavoro che gira non si interrompe (è un disegno solo del motore), ma
/// dietro di lui ne aspetta al più uno, l'ultimo chiesto: quelli chiesti prima si buttano, e uno
/// che non serve più a nessuno non parte.
#[derive(Clone, Default)]
pub(crate) struct UnoAllaVolta(Arc<Mutex<Coda>>);

#[derive(Default)]
struct Coda {
    in_corso: bool,
    prossimo: Option<Richiesta>,
}

struct Richiesta {
    lavoro: Box<dyn FnOnce() + Send>,
    serve: Weak<()>,
}

impl UnoAllaVolta {
    /// Chiede `lavoro` su un thread di nome `nome`. `serve`: finché qualcuno lo tiene, il lavoro
    /// serve ancora. Errore solo se il thread non nasce.
    pub(crate) fn chiedi(&self, nome: &str, serve: &Arc<()>, lavoro: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
        let richiesta = Richiesta { lavoro: Box::new(lavoro), serve: Arc::downgrade(serve) };
        let mut coda = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if coda.in_corso {
            // Chi aspettava prima non parte più: aveva chiesto per un riquadro che non c'è più.
            coda.prossimo = Some(richiesta);
            return Ok(());
        }
        coda.in_corso = true;
        drop(coda);
        let mut libera = Libera { coda: self.0.clone(), a_posto: false };
        let nato = std::thread::Builder::new().name(nome.into()).spawn(move || {
            let mut adesso = Some(richiesta);
            while let Some(r) = adesso.take() {
                if r.serve.strong_count() > 0 {
                    (r.lavoro)();
                }
                let mut coda = libera.coda.lock().unwrap_or_else(PoisonError::into_inner);
                adesso = coda.prossimo.take();
                if adesso.is_none() {
                    // Sotto lo stesso lucchetto: chi chiede da adesso fa nascere un thread nuovo.
                    coda.in_corso = false;
                    libera.a_posto = true;
                }
            }
        });
        // Se il thread non nasce, la chiusura si butta e `Libera` rimette la coda a posto.
        nato.map(|_| ())
    }

    /// Per le prove: un lavoro gira o aspetta.
    #[cfg(test)]
    fn occupato(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).in_corso
    }
}

/// Rimette la coda a posto se il thread dei lavori finisce male: un lavoro va in panico, o il
/// thread non è mai nato. Senza, la coda resterebbe occupata e nessuna ricerca partirebbe più.
/// Quando il thread finisce bene la coda l'ha già liberata lui (`a_posto`).
struct Libera {
    coda: Arc<Mutex<Coda>>,
    a_posto: bool,
}

impl Drop for Libera {
    fn drop(&mut self) {
        if !self.a_posto {
            let mut coda = self.coda.lock().unwrap_or_else(PoisonError::into_inner);
            coda.in_corso = false;
            coda.prossimo = None;
        }
    }
}

/// Quello che il dito sta facendo col riquadro.
#[derive(Debug, Clone, Copy)]
enum Gesto {
    /// Un riquadro nuovo: da dove il dito si è appoggiato a dov'è adesso (sullo schermo).
    Nuovo(Pos2, Pos2),
    /// Il riquadro che si sposta: com'era (pt) e dove il dito l'ha preso (sullo schermo).
    Sposta { prima: [f32; 4], da: Pos2 },
    /// Il riquadro che si misura da un pallino (quello in alto a sinistra o in basso a destra).
    Misura { prima: [f32; 4], in_alto: bool, da: Pos2 },
}

/// Una scelta del foglio delle opzioni.
#[derive(Clone, Copy)]
enum Scelta {
    Foglio(Foglio),
    Tutte,
    Crea,
}

impl StatoRitaglio {
    /// Il riquadro è sulla pagina: per lo schermo del PDF, che spegne gli altri tocchi.
    pub(crate) fn attivo(&self) -> bool {
        self.attivo.is_some()
    }
}

impl TascabileApp {
    /// «Ritaglia e ingrandisci» dal menu o dagli Strumenti: il riquadro sulla pagina che si legge,
    /// e il thread che cerca la parte stampata.
    pub(crate) fn apri_ritaglio_pdf(&mut self) {
        if self.oscura_da_applicare() {
            return;
        }
        let (risveglio, cerca) = (self.risveglio.clone(), self.cerca_inchiostro.clone());
        let Some(p) = self.pdf.as_mut() else { return };
        let n = p.lettore.pagine();
        if n == 0 {
            return;
        }
        let pagina = p.lettore.pagina_corrente().min(n - 1);
        let stato = p.motore.stato();
        let Some(g) = stato.geometrie.get(pagina) else { return };
        let (w, h) = (g.width, g.height);
        let misura = Misura { larghezza: w, altezza: h };
        let rettangolo = [w * MARGINE_INIZIALE, h * MARGINE_INIZIALE, w * (1.0 - MARGINE_INIZIALE), h * (1.0 - MARGINE_INIZIALE)];
        let (display, configurazione) = (stato.display.clone(), stato.configurazione.clone());
        let (manda, arriva) = mpsc::channel();
        let lavoro = move || {
            let _ = manda.send(riquadro_inchiostrato(display, configurazione, pagina, misura));
            risveglio();
        };
        let serve = Arc::new(());
        let inchiostro = match cerca.chiedi("ritaglio-inchiostro", &serve, lavoro) {
            Ok(()) => Some(Attesa { arriva, _serve: serve }),
            Err(e) => {
                diagnosi(format!("pdf: ritaglio, parte stampata non cercata ({:?})", e.kind()));
                None
            }
        };
        // Come scegliere un altro modo: quello che si faceva nei modi resta lì.
        p.compila.trascina = None;
        p.modifica.chiudi();
        p.annota.chiudi();
        p.ritaglio.attivo = Some(Riquadro { pagina, rettangolo, foglio: Foglio::default(), tutte: false, gesto: None, inchiostro, toccato: false });
        diagnosi(format!("pdf: ritaglio aperto sulla pagina {} di {n}", pagina + 1));
    }

    /// Il riquadro sopra il lettore (`pagine`, la sua zona): i gesti, il velo fuori dal riquadro, la
    /// riga che spiega e la barra con «Lascia stare» e «Ingrandisci».
    pub(crate) fn mostra_ritaglio(&mut self, ui: &mut egui::Ui, pagine: Rect) {
        let ctx = ui.ctx().clone();
        let Some(p) = self.pdf.as_mut() else { return };
        let geometrie = p.motore.stato().geometrie.clone();
        let painter = ui.painter_at(pagine);
        let risposta = ui.interact(pagine, Id::new("ritaglio_pdf"), Sense::click_and_drag());
        risposta.widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, t(SPIEGA_RITAGLIO)));
        let dita = ui.input(|i| i.multi_touch().is_some()) || p.lettore.pizzica();
        let lettore = &p.lettore;
        let Some(r) = p.ritaglio.attivo.as_mut() else { return };
        if let Some(attesa) = &r.inchiostro {
            match attesa.arriva.try_recv() {
                Ok(trovato) => {
                    match trovato {
                        Some(q) if !r.toccato => {
                            r.rettangolo = q;
                            diagnosi("pdf: ritaglio, riquadro attorno alla parte stampata");
                        }
                        Some(_) => diagnosi("pdf: ritaglio, parte stampata trovata dopo il primo tocco, lasciata"),
                        None => diagnosi("pdf: ritaglio, pagina senza parte stampata"),
                    }
                    r.inchiostro = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => r.inchiostro = None,
            }
        }
        if dita && let Some(Gesto::Sposta { prima, .. } | Gesto::Misura { prima, .. }) = r.gesto.take() {
            r.rettangolo = prima;
        }
        let misura = geometrie.get(r.pagina).map_or(Vec2::INFINITY, |g| vec2(g.width, g.height));
        let k = lettore.dp_per_pt(r.pagina).max(1e-3);
        let sullo_schermo = lettore.sullo_schermo(r.pagina, r.rettangolo);
        if risposta.drag_started()
            && !dita
            && let Some(da) = ui.input(|i| i.pointer.press_origin())
        {
            // Un pallino, se il dito gli è più vicino che al centro del riquadro.
            let pallino = sullo_schermo.and_then(|s| {
                let [alto, basso] = maniglie_oscura(s).map(|m| m.distance(da));
                let (in_alto, d) = if alto <= basso { (true, alto) } else { (false, basso) };
                (d <= PRESA_OSCURA && d < s.center().distance(da)).then_some(in_alto)
            });
            r.gesto = Some(match pallino {
                Some(in_alto) => Gesto::Misura { prima: r.rettangolo, in_alto, da },
                None if sullo_schermo.is_some_and(|s| s.contains(da)) => Gesto::Sposta { prima: r.rettangolo, da },
                None => Gesto::Nuovo(da, da),
            });
            r.toccato = true;
        }
        if risposta.dragged()
            && let Some(qui) = risposta.interact_pointer_pos()
        {
            match r.gesto.as_mut() {
                Some(Gesto::Nuovo(_, a)) => *a = qui,
                Some(Gesto::Sposta { prima, da }) => r.rettangolo = spostato_oscura(*prima, (qui - *da) / k, misura),
                Some(Gesto::Misura { prima, in_alto, da }) => r.rettangolo = misurato_oscura(*prima, *in_alto, (qui - *da) / k, misura),
                None => {}
            }
        }
        if risposta.drag_stopped() {
            match r.gesto.take() {
                Some(Gesto::Nuovo(da, a)) => {
                    if let (Some((pagina, x)), Some((pagina_b, y))) = (lettore.sulla_pagina(da), lettore.sulla_pagina(a))
                        && pagina == pagina_b
                    {
                        let q = [x.x.min(y.x), x.y.min(y.y), x.x.max(y.x), x.y.max(y.y)];
                        if q[2] - q[0] >= MINIMO_NUOVO && q[3] - q[1] >= MINIMO_NUOVO {
                            r.pagina = pagina;
                            r.rettangolo = q;
                            diagnosi(format!("pdf: ritaglio, riquadro nuovo sulla pagina {}", pagina + 1));
                        }
                    }
                }
                Some(Gesto::Sposta { .. }) => diagnosi("pdf: ritaglio, riquadro spostato"),
                Some(Gesto::Misura { .. }) => diagnosi("pdf: ritaglio, riquadro misurato"),
                None => {}
            }
        }
        // Fuori dal riquadro la pagina velata; il riquadro col bordo blu e i due pallini (non mentre
        // se ne disegna uno nuovo).
        let nuovo = matches!(r.gesto, Some(Gesto::Nuovo(..)));
        let s = match r.gesto {
            Some(Gesto::Nuovo(da, a)) => Some(da_due_punti(da, a)),
            _ => lettore.sullo_schermo(r.pagina, r.rettangolo),
        };
        if let Some(s) = s {
            let intorno = [
                Rect::from_min_max(pagine.min, pos2(pagine.max.x, s.min.y)),
                Rect::from_min_max(pos2(pagine.min.x, s.max.y), pagine.max),
                Rect::from_min_max(pos2(pagine.min.x, s.min.y), pos2(s.min.x, s.max.y)),
                Rect::from_min_max(pos2(s.max.x, s.min.y), pos2(pagine.max.x, s.max.y)),
            ];
            for v in intorno {
                let v = v.intersect(pagine);
                if v.is_positive() {
                    painter.rect_filled(v, 0.0, VELO);
                }
            }
            painter.rect_stroke(s, 0.0, Stroke::new(2.0, tema::pagina::BLU), StrokeKind::Outside);
            if !nuovo {
                for m in maniglie_oscura(s) {
                    painter.circle(m, MANIGLIA, tema::pagina::BLU, Stroke::new(2.0, tema::pagina::FOGLIO));
                }
            }
        }
        // La riga che spiega, finché il dito non ha toccato il riquadro. In alto, o sopra la barra
        // in fondo se il riquadro comincia in cima: lì c'è il pallino in alto a sinistra, e la riga
        // lo coprirebbe.
        if !r.toccato {
            let g = painter.layout(t(SPIEGA_RITAGLIO).to_string(), Carattere::Testo.font(&ctx, 14.0), tema::pagina::FOGLIO, pagine.width() - 48.0);
            let in_cima = s.is_some_and(|s| s.top() < pagine.top() + RIGA_IN_CIMA);
            let y = if in_cima { pagine.bottom() - 160.0 } else { pagine.top() + 28.0 };
            let fondo = Rect::from_center_size(pos2(pagine.center().x, y), g.size() + vec2(24.0, 14.0));
            painter.rect_filled(fondo, 8.0, tema::pagina::INCHIOSTRO);
            painter.galley(fondo.min + vec2(12.0, 7.0), g, tema::pagina::FOGLIO);
        }
        let sotto = Rect::from_center_size(pos2(pagine.center().x, pagine.bottom() - 40.0), vec2(1.0, 1.0));
        let barra = BarraContesto::new().azione(icone::CLOSE, ANNULLA_OSCURA).azione(icone::CROP, INGRANDISCI);
        match barra.mostra_in_primo_piano(&ctx, Id::new("barra_ritaglio"), sotto, pagine) {
            Some(0) => {
                diagnosi("pdf: ritaglio, lasciato stare");
                p.ritaglio.attivo = None;
            }
            Some(_) => {
                diagnosi("pdf: ritaglio, foglio delle scelte aperto");
                self.fogli_pdf.ritaglio.apri();
            }
            None => {}
        }
    }

    /// A ogni frame: il foglio delle scelte del ritaglio, la pillola mentre il motore prepara la
    /// stampa o il ritaglio, e la finestra «Ritaglio pronto».
    pub(crate) fn mostra_fogli_ritaglio(&mut self, ctx: &egui::Context) {
        self.mostra_attesa_stampa(ctx);
        self.mostra_ritaglio_pronto(ctx);
        self.mostra_ritaglio_senza_password(ctx);
        self.mostra_stampa_senza_password(ctx);
        let (n, foglio, tutte) = self
            .pdf
            .as_ref()
            .and_then(|p| p.ritaglio.attivo.as_ref().map(|r| (p.lettore.pagine(), r.foglio, r.tutte)))
            .unwrap_or((0, Foglio::default(), false));
        let scelta = self
            .fogli_pdf
            .ritaglio
            .mostra(ctx, RITAGLIA, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut scelta = None;
                etichetta_sezione(ui, SU_CHE_FOGLIO);
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for f in Foglio::TUTTI {
                        if ui.add(Chip::new(f.nome()).acceso(f == foglio)).clicked() {
                            scelta = Some(Scelta::Foglio(f));
                        }
                    }
                });
                ui.add_space(12.0);
                if n > 1 {
                    let voce = Voce::new(Tipo::Cartella, TUTTE_LE_PAGINE).icona(icone::FILE_COPY).sotto(STESSO_RIQUADRO).ultima(true);
                    if voce.interruttore(tutte).mostra(ui).aperta() {
                        scelta = Some(Scelta::Tutte);
                    }
                    ui.add_space(12.0);
                }
                ui.label(RichText::new(t(DOVE_NASCE)).font(Carattere::Testo.font(ui.ctx(), 14.0)).color(tema::matita()));
                ui.add_space(12.0);
                if ui.add(Pulsante::new(CREA, Peso::Principale).icona(icone::CROP).larghezza(ui.available_width())).clicked() {
                    scelta = Some(Scelta::Crea);
                }
                ui.add_space(6.0);
                scelta
            })
            .flatten();
        let Some(scelta) = scelta else { return };
        let Some(p) = self.pdf.as_mut() else { return };
        // Solo la password per aprirlo conta: quella del proprietario da sola non protegge la lettura.
        let cifrato = p.motore.stato().apre_con_password;
        let Some(r) = p.ritaglio.attivo.as_mut() else { return };
        match scelta {
            Scelta::Foglio(f) => {
                r.foglio = f;
                diagnosi(format!("pdf: ritaglio, foglio {}", f.nome()));
            }
            Scelta::Tutte => {
                r.tutte = !r.tutte;
                diagnosi(if r.tutte { "pdf: ritaglio, tutte le pagine" } else { "pdf: ritaglio, solo questa pagina" });
            }
            Scelta::Crea if r.tutte && n > MASSIMO_PAGINE_RITAGLIO => {
                diagnosi(format!("pdf: ritaglio di tutte le {n} pagine, oltre il tetto"));
                let testo = tascabile_touch::tf!(
                    "«Tutte le pagine» si fa fino a {} pagine, e questo PDF ne ha {}: scegli una pagina alla volta.",
                    MASSIMO_PAGINE_RITAGLIO,
                    n
                );
                self.errore = Some(crate::Errore { titolo: RITAGLIO_NON_FATTO, testo });
            }
            Scelta::Crea => {
                let pagine = if r.tutte { (0..n).collect() } else { vec![r.pagina] };
                diagnosi(format!("pdf: ritaglio, crea {} fogli {}", pagine.len(), r.foglio.nome()));
                let lavoro = Lavoro::Ritaglio { pagine, riquadro: r.rettangolo, foglio: r.foglio };
                self.fogli_pdf.ritaglio.chiudi();
                if cifrato {
                    // Il riquadro resta: con «Annulla» si torna lì.
                    diagnosi("pdf: ritaglio di un pdf con la password, si chiede prima");
                    p.ritaglio.senza_password = Some(lavoro);
                    return;
                }
                p.ritaglio.attivo = None;
                self.crea_ritaglio_pdf(lavoro);
            }
        }
    }

    /// La domanda prima del ritaglio di un PDF con la password: il ritaglio non l'avrà. «Annulla»
    /// (o un tocco fuori) torna al riquadro; «Crea senza password» lo fa.
    fn mostra_ritaglio_senza_password(&mut self, ctx: &egui::Context) {
        if !self.pdf.as_ref().is_some_and(|p| p.ritaglio.senza_password.is_some()) {
            return;
        }
        let risposta = Dialogo::new(Id::new("pdf_ritaglio_senza_password"), RITAGLIO_SENZA_PASSWORD)
            .testo(SPIEGA_SENZA_PASSWORD)
            .pulsante(crate::schermo_pdf::ANNULLA, Peso::Testo)
            .pulsante(CREA_SENZA_PASSWORD, Peso::Principale)
            .mostra(ctx);
        let Some(risposta) = risposta else { return };
        let Some(p) = self.pdf.as_mut() else { return };
        let Some(lavoro) = p.ritaglio.senza_password.take() else { return };
        if risposta == RispostaDialogo::Pulsante(1) {
            diagnosi("pdf: ritaglio senza password, sì");
            p.ritaglio.attivo = None;
            self.crea_ritaglio_pdf(lavoro);
        } else {
            diagnosi("pdf: ritaglio senza password, annullato");
        }
    }

    /// L'avviso prima di stampare un PDF con la password: alla stampa va una copia senza, e «Salva
    /// come PDF» della finestra di stampa la salverebbe così. «Annulla» (o un tocco fuori) non
    /// stampa; «Stampa» sì.
    fn mostra_stampa_senza_password(&mut self, ctx: &egui::Context) {
        if !self.pdf.as_ref().is_some_and(|p| p.ritaglio.stampa_senza_password) {
            return;
        }
        let risposta = Dialogo::new(Id::new("pdf_stampa_senza_password"), STAMPA_DI_UN_PDF_CON_PASSWORD)
            .testo(SPIEGA_STAMPA_SENZA_PASSWORD)
            .pulsante(crate::schermo_pdf::ANNULLA, Peso::Testo)
            .pulsante(crate::schermo_pdf::STAMPA, Peso::Principale)
            .mostra(ctx);
        let Some(risposta) = risposta else { return };
        if let Some(p) = self.pdf.as_mut() {
            p.ritaglio.stampa_senza_password = false;
        }
        if risposta == RispostaDialogo::Pulsante(1) {
            diagnosi("stampa pdf con la password: sì");
            self.stampa_pdf_confermata();
        } else {
            diagnosi("stampa pdf con la password: annullata");
        }
    }

    /// Il ritaglio è scritto: la sua finestra al posto del riquadro.
    pub(crate) fn ritaglio_pronto(&mut self, percorso: PathBuf) {
        if let Some(p) = self.pdf.as_mut() {
            p.ritaglio.pronto = Some(percorso);
        }
    }

    /// «Preparo la stampa…» o «Preparo il ritaglio…» in una pillola scura in mezzo, mentre il motore
    /// prepara il PDF (come «Apro il PDF…»).
    fn mostra_attesa_stampa(&self, ctx: &egui::Context) {
        let testo = match self.pdf.as_ref().and_then(|p| p.scrittura_chiesta) {
            Some(AzioneSalva::Stampa) => PREPARO_LA_STAMPA,
            Some(AzioneSalva::Ritaglio) => PREPARO_IL_RITAGLIO,
            _ => return,
        };
        let zona = ctx.content_rect();
        egui::Area::new(Id::new("attesa_stampa")).order(egui::Order::Foreground).fixed_pos(zona.min).interactable(false).show(ctx, |ui| {
            let font = Carattere::Grassetto.font(ui.ctx(), 15.0);
            let g = ui.painter().layout_no_wrap(t(testo).to_string(), font, tema::sull_indicatore());
            let pillola = Rect::from_center_size(zona.center(), vec2(g.size().x + 32.0, 44.0));
            ui.painter().rect_filled(pillola, 22.0, tema::indicatore());
            ui.painter().galley(pillola.center() - g.size() / 2.0, g, Color32::PLACEHOLDER);
        });
    }

    /// La finestra «Ritaglio pronto»: dov'è, e Stampa (il principale: un'etichetta si ritaglia per
    /// stamparla), Condividi, «Apri il ritaglio» solo se il PDF aperto non ha niente da salvare
    /// (aprirlo lo chiude), Chiudi. Resta finché non si risponde.
    fn mostra_ritaglio_pronto(&mut self, ctx: &egui::Context) {
        let Some(p) = self.pdf.as_ref() else { return };
        let Some(percorso) = p.ritaglio.pronto.clone() else { return };
        let apri = !p.motore.stato().modificato && !p.copia.recuperato;
        let nome = percorso.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let testo = tascabile_touch::tf!("«{}» è nella memoria del telefono, in Documents/Tascabile. Il tuo PDF è rimasto com'è.", nome);
        let mut d = Dialogo::new(Id::new("pdf_ritaglio_pronto"), RITAGLIO_PRONTO).testo(&testo).pulsante(crate::schermo_pdf::CHIUDI, Peso::Testo);
        if apri {
            d = d.pulsante(APRI_IL_RITAGLIO, Peso::Testo);
        }
        let risposta = d.pulsante(crate::CONDIVIDI_SUBITO, Peso::Testo).pulsante(crate::schermo_pdf::STAMPA, Peso::Principale).mostra(ctx);
        let Some(risposta) = risposta else { return };
        if let Some(p) = self.pdf.as_mut() {
            p.ritaglio.pronto = None;
        }
        let primo = usize::from(apri);
        match risposta {
            RispostaDialogo::Pulsante(1) if apri => {
                diagnosi("pdf: ritaglio pronto, aperto");
                self.apri_file(&percorso, &nome);
            }
            RispostaDialogo::Pulsante(i) if i == primo + 1 => {
                diagnosi("pdf: ritaglio pronto, condiviso");
                self.condividi_il_file(&percorso);
            }
            RispostaDialogo::Pulsante(i) if i == primo + 2 => {
                diagnosi("pdf: ritaglio pronto, stampato");
                self.stampa_il_file(&percorso);
            }
            _ => diagnosi("pdf: ritaglio pronto, chiuso"),
        }
    }

    /// Indietro nel ritaglio: il foglio delle scelte, la finestra del ritaglio pronto, il riquadro.
    pub(crate) fn indietro_ritaglio_pdf(&mut self) -> bool {
        if self.fogli_pdf.ritaglio.indietro() {
            diagnosi("indietro: foglio del ritaglio chiuso");
            return true;
        }
        let Some(p) = self.pdf.as_mut() else { return false };
        if p.ritaglio.senza_password.take().is_some() {
            diagnosi("indietro: ritaglio senza password, annullato");
            return true;
        }
        if std::mem::take(&mut p.ritaglio.stampa_senza_password) {
            diagnosi("indietro: stampa pdf con la password, annullata");
            return true;
        }
        if p.ritaglio.pronto.take().is_some() {
            diagnosi("indietro: ritaglio pronto, chiuso");
            return true;
        }
        if p.ritaglio.attivo.take().is_some() {
            diagnosi("indietro: ritaglio lasciato stare");
            return true;
        }
        false
    }

    /// Per le prove a schermo: il riquadro del ritaglio (pagina e rettangolo in pt), se è aperto.
    #[doc(hidden)]
    pub fn riquadro_del_ritaglio(&self) -> Option<(usize, [f32; 4])> {
        self.pdf.as_ref().and_then(|p| p.ritaglio.attivo.as_ref()).map(|r| (r.pagina, r.rettangolo))
    }

    /// Per le prove a schermo: il ritaglio appena fatto, la cui finestra è da mostrare.
    #[doc(hidden)]
    pub fn ritaglio_pronto_di_prova(&self) -> Option<PathBuf> {
        self.pdf.as_ref().and_then(|p| p.ritaglio.pronto.clone())
    }
}

#[cfg(test)]
mod test {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use super::*;

    /// Aspetta che la coda sia vuota e ferma, al più due secondi.
    fn ferma(coda: &UnoAllaVolta) {
        let da = Instant::now();
        while coda.occupato() {
            assert!(da.elapsed() < Duration::from_secs(2), "la coda dei lavori non si svuota");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Controllo di Neon del 9/12 sulla 0.10.2: la ricerca della parte stampata gira una alla
    /// volta. Mentre una gira, di quelle chieste dopo parte solo l'ultima; e una che non serve più
    /// a nessuno (il riquadro si è chiuso) non parte.
    #[test]
    fn la_ricerca_della_parte_stampata_gira_una_alla_volta_e_vince_l_ultima_chiesta() {
        let coda = UnoAllaVolta::default();
        let (insieme, massimo) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let fatti = Arc::new(Mutex::new(Vec::new()));
        let (apri, cancello) = mpsc::channel::<()>();
        let cancello = Arc::new(Mutex::new(cancello));
        let lavoro = |n: usize| {
            let (insieme, massimo, fatti, cancello) = (insieme.clone(), massimo.clone(), fatti.clone(), cancello.clone());
            move || {
                massimo.fetch_max(insieme.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                if n == 0 {
                    // Il primo resta lì finché la prova non apre il cancello.
                    cancello.lock().unwrap().recv_timeout(Duration::from_secs(2)).unwrap();
                }
                fatti.lock().unwrap().push(n);
                insieme.fetch_sub(1, Ordering::SeqCst);
            }
        };
        let servono: Vec<Arc<()>> = (0..5).map(|_| Arc::new(())).collect();
        for (n, serve) in servono.iter().enumerate().take(4) {
            coda.chiedi("prova-uno-alla-volta", serve, lavoro(n)).unwrap();
        }
        apri.send(()).unwrap();
        ferma(&coda);
        assert_eq!(*fatti.lock().unwrap(), vec![0, 3], "girano il primo e l'ultimo chiesto, non quelli in mezzo");
        assert_eq!(massimo.load(Ordering::SeqCst), 1, "due ricerche insieme");

        // Una ricerca in coda che non serve più: il primo gira, lei aspetta, chi l'aspettava sparisce.
        fatti.lock().unwrap().clear();
        let (apri, cancello_nuovo) = mpsc::channel::<()>();
        *cancello.lock().unwrap() = cancello_nuovo;
        coda.chiedi("prova-uno-alla-volta", &servono[0], lavoro(0)).unwrap();
        let chiusa = Arc::new(());
        coda.chiedi("prova-uno-alla-volta", &chiusa, lavoro(4)).unwrap();
        drop(chiusa);
        apri.send(()).unwrap();
        ferma(&coda);
        assert_eq!(*fatti.lock().unwrap(), vec![0], "è partita una ricerca che non serviva più");
        // E dopo la coda lavora ancora, anche se un lavoro è finito male.
        coda.chiedi("prova-uno-alla-volta", &servono[1], || std::panic::resume_unwind(Box::new(()))).unwrap();
        ferma(&coda);
        coda.chiedi("prova-uno-alla-volta", &servono[4], lavoro(4)).unwrap();
        ferma(&coda);
        assert_eq!(*fatti.lock().unwrap(), vec![0, 4]);
    }
}
