//! I lavori sui file della sezione «File» (piano del gestore dei file, compiti 14 e 16): copiare,
//! spostare, duplicare, comprimere, buttare nel cestino, preparare la condivisione. Ogni lavoro è
//! descritto da un [`Lavoro`] e lo fa [`fai`], con le funzioni di `tascabile_files` e le loro
//! regole (niente si sostituisce, il documento aperto non si sposta, tutto o niente).
//!
//! Nella diagnosi, come in tutta la sezione, solo il genere del lavoro, conteggi e generi di
//! errore: mai i nomi dei file o delle cartelle (regola 8 del piano), che spesso dicono di chi è
//! un documento. Per questo il `Debug` di [`Lavoro`] non li scrive.

use std::collections::VecDeque;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use tascabile_files::archivi::{Compresso, ErroreArchivio, Estratto, TETTI_ARCHIVI, VoceArchivio, comprimi, elenca, estrai};
use tascabile_files::{Avanzamento, Cestino, Esito, Motivo, Regole, copia, duplica, spazio_libero, sposta};
use tascabile_platform::{ErroreCondivisi, diagnosi};
use tascabile_touch::tema::{self, Carattere};
use tascabile_touch::{Dialogo, FoglioDalFondo, Peso, Pulsante, t};

use crate::home::misura;
use crate::{Errore, TascabileApp};

/// Una password data per un archivio (compito 17): sta in memoria il meno possibile, e quando non
/// serve più i suoi byte si azzerano. Il `Debug` non la scrive, nemmeno quanto è lunga.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Segreto(Vec<u8>);

impl Segreto {
    pub(crate) fn nuovo(byte: Vec<u8>) -> Segreto {
        Segreto(byte)
    }

    pub(crate) fn byte(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for Segreto {
    /// I byte a zero prima di restituire la memoria; `black_box` impedisce al compilatore di
    /// togliere la scrittura come inutile.
    fn drop(&mut self) {
        self.0.fill(0);
        std::hint::black_box(&self.0);
    }
}

impl std::fmt::Debug for Segreto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Segreto(…)")
    }
}

/// Un lavoro da fare sui file.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Lavoro {
    /// Copia le voci dentro una cartella.
    Copia { voci: Vec<PathBuf>, dentro: PathBuf },
    /// Sposta le voci dentro una cartella.
    Sposta { voci: Vec<PathBuf>, dentro: PathBuf },
    /// Una copia accanto all'originale: «Verbale (2).docx».
    Duplica { voce: PathBuf },
    /// Un `.zip` (solo zip, senza password: le password e gli altri formati sono la fase 4) con
    /// le voci, nella cartella `dove`, col nome `nome` (o col primo numero libero).
    Comprimi { voci: Vec<PathBuf>, dove: PathBuf, nome: String },
    /// Nel cestino dell'app.
    Butta { voci: Vec<PathBuf> },
    /// Le copie dei file da condividere, nella cache: su questo thread, perché sono tanti MB.
    Condividi { voci: Vec<PathBuf> },
    /// Riporta dov'erano le voci del cestino con questi posti (compito 15).
    Ripristina { id: Vec<String> },
    /// Toglie per sempre una voce del cestino.
    EliminaPerSempre { id: String },
    /// Toglie per sempre le voci del cestino con questi posti: quelle che la domanda di «Svuota»
    /// ha contato, non quelle arrivate dopo (revisione del 12/12, M2).
    Svuota { id: Vec<String> },
    /// All'avvio, senza foglio né avviso: le voci del cestino buttate da più di 30 giorni
    /// (`Cestino::pulisci`) e i resti dei lavori interrotti nelle cartelle date (`togli_i_resti`).
    Pulizia { cartelle: Vec<PathBuf> },
    /// «Guarda dentro» un archivio (compito 17): le voci, senza estrarre niente. Un tar.gz va
    /// decompresso tutto anche solo per guardarlo: per questo è un lavoro, con «Annulla».
    Elenca { archivio: PathBuf },
    /// Estrae un archivio in una cartella nuova dentro `dove`, con la password se serve.
    Estrai { archivio: PathBuf, dove: PathBuf, password: Option<Segreto> },
    /// Nelle prove: un lavoro finto, lento, di `passi` voci, che ascolta «Annulla».
    #[cfg(test)]
    Finto { passi: u64, pausa_ms: u64 },
    /// Nelle prove: un lavoro che va in panico.
    #[cfg(test)]
    Panico,
}

impl std::fmt::Debug for Lavoro {
    /// Il genere e quante voci, mai i nomi.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lavoro({}, {} voci)", self.genere(), self.quante_voci())
    }
}

impl Lavoro {
    /// Il genere del lavoro, per la diagnosi.
    pub(crate) fn genere(&self) -> &'static str {
        match self {
            Lavoro::Copia { .. } => "copia",
            Lavoro::Sposta { .. } => "spostamento",
            Lavoro::Duplica { .. } => "duplicato",
            Lavoro::Comprimi { .. } => "compressione",
            Lavoro::Butta { .. } => "cestino",
            Lavoro::Condividi { .. } => "condivisione",
            Lavoro::Ripristina { .. } => "ripristino",
            Lavoro::EliminaPerSempre { .. } => "eliminazione per sempre",
            Lavoro::Svuota { .. } => "svuotamento del cestino",
            Lavoro::Pulizia { .. } => "pulizia",
            Lavoro::Elenca { .. } => "elenco dell'archivio",
            Lavoro::Estrai { .. } => "estrazione",
            #[cfg(test)]
            Lavoro::Finto { .. } | Lavoro::Panico => "prova",
        }
    }

    /// Su quante voci lavora, per la diagnosi.
    pub(crate) fn quante_voci(&self) -> usize {
        match self {
            Lavoro::Copia { voci, .. } | Lavoro::Sposta { voci, .. } | Lavoro::Comprimi { voci, .. } => voci.len(),
            Lavoro::Butta { voci } | Lavoro::Condividi { voci } => voci.len(),
            Lavoro::Duplica { .. } | Lavoro::EliminaPerSempre { .. } | Lavoro::Elenca { .. } | Lavoro::Estrai { .. } => 1,
            Lavoro::Ripristina { id } | Lavoro::Svuota { id } => id.len(),
            Lavoro::Pulizia { cartelle } => cartelle.len(),
            #[cfg(test)]
            Lavoro::Finto { passi, .. } => *passi as usize,
            #[cfg(test)]
            Lavoro::Panico => 0,
        }
    }

    /// Le cartelle dove il lavoro scrive file o cartelle a metà: se l'app si chiude a metà, lì
    /// restano i resti da togliere all'avvio dopo (regola 6).
    pub(crate) fn cartelle_di_arrivo(&self) -> Vec<PathBuf> {
        match self {
            Lavoro::Copia { dentro, .. } | Lavoro::Sposta { dentro, .. } => vec![dentro.clone()],
            Lavoro::Duplica { voce } => voce.parent().map(Path::to_path_buf).into_iter().collect(),
            Lavoro::Comprimi { dove, .. } | Lavoro::Estrai { dove, .. } => vec![dove.clone()],
            _ => Vec::new(),
        }
    }
}

/// Quello che un lavoro deve sapere dall'app: la memoria del telefono (per il cestino), la cache
/// (per la condivisione), il documento aperto (che non si sposta né si butta), le cartelle che non
/// si maneggiano e l'ora.
pub(crate) struct Ambiente {
    pub(crate) radice: PathBuf,
    pub(crate) cache: PathBuf,
    /// La cartella privata dell'app, dove si annotano le cartelle dei lavori (regola 6).
    pub(crate) cartella_app: PathBuf,
    /// I documenti aperti o che si stanno aprendo, nella cella che lo schermo aggiorna a ogni
    /// passo: il lavoro la legge prima di ogni voce (revisione del 12/12, M4; prima era una copia
    /// presa quando partiva).
    pub(crate) aperto: Arc<Mutex<Vec<PathBuf>>>,
    /// Le cartelle dell'app che non si copiano, non si comprimono e non si spostano: il cestino
    /// (revisione del 12/12, A1).
    pub(crate) protette: Vec<PathBuf>,
    /// Adesso, in secondi UTC: quando una voce è stata buttata.
    pub(crate) adesso: u64,
}

/// Com'è andato un lavoro.
pub(crate) enum Fatto {
    /// Copia, spostamento, duplicato, cestino: le voci fatte e quelle saltate, col motivo.
    Esito(Esito),
    Compresso(Result<Compresso, ErroreArchivio>),
    /// Le copie pronte da mandare al foglio di condivisione, o perché non si possono preparare.
    Condivisi(Result<Vec<PathBuf>, ErroreCondivisi>),
    /// Il cestino svuotato: quante voci sono andate, quante ne aveva contate la domanda, e se
    /// «Annulla» l'ha fermato a metà.
    Svuotato {
        tolte: usize,
        chieste: usize,
        annullato: bool,
    },
    /// Una voce del cestino tolta per sempre, o il genere dell'errore.
    EliminatoPerSempre(Result<(), std::io::ErrorKind>),
    /// La pulizia dell'avvio: le voci vecchie tolte dal cestino e i resti dei lavori interrotti.
    Pulito {
        cestino: usize,
        resti: usize,
    },
    /// Le voci di un archivio, o perché non si legge.
    Elencato(Result<Vec<VoceArchivio>, ErroreArchivio>),
    /// Com'è andata un'estrazione e, se è riuscita, i file nuovi da dire ad Android (al più
    /// duemila), raccolti dal lavoro sul suo thread (revisione del 12/12, B2).
    Estratto {
        esito: Result<Estratto, ErroreArchivio>,
        da_segnalare: Vec<PathBuf>,
    },
    /// Il lavoro è andato in panico, o il suo thread non è partito: niente di fatto a metà resta
    /// (le funzioni dei file sono tutto o niente), e la fila va avanti.
    Fermato,
}

/// Fa il lavoro, sul thread che la chiama; `av` porta i conteggi allo schermo e «Annulla» al
/// lavoro.
pub(crate) fn fai(lavoro: &Lavoro, ambiente: &Ambiente, av: &Avanzamento) -> Fatto {
    let aperto = || ambiente.aperto.lock().unwrap_or_else(|rotto| rotto.into_inner()).clone();
    let regole = Regole { aperto: &aperto, spazio: &spazio_libero, protette: &ambiente.protette };
    match lavoro {
        Lavoro::Copia { voci, dentro } => Fatto::Esito(copia(voci, dentro, &regole, av)),
        Lavoro::Sposta { voci, dentro } => Fatto::Esito(sposta(voci, dentro, &regole, av)),
        Lavoro::Duplica { voce } => Fatto::Esito(duplica(voce, &regole, av)),
        Lavoro::Comprimi { voci, dove, nome } => Fatto::Compresso(comprimi(voci, dove, nome, None, &spazio_libero, &ambiente.protette, av)),
        Lavoro::Butta { voci } => Fatto::Esito(match Cestino::apri(&ambiente.radice) {
            Ok(mut cestino) => cestino.butta(voci, ambiente.adesso, &regole, av),
            Err(_) => Esito { saltati: voci.iter().map(|v| (v.clone(), Motivo::NonSiScrive)).collect(), ..Esito::default() },
        }),
        Lavoro::Condividi { voci } => Fatto::Condivisi(tascabile_platform::prepara_tanti_condivisi(&ambiente.cache, voci, &AvDeiCondivisi(av))),
        Lavoro::Ripristina { id } => Fatto::Esito(match Cestino::apri(&ambiente.radice) {
            Ok(mut cestino) => {
                // Revisione del 12/12, B1: prima di cominciare, le cartelle dove il ripristino
                // scrive (quella d'origine di ogni voce e il ripiego), per i resti di un'app chiusa
                // a metà. Lette dalle schede qui, sul thread del lavoro.
                ricorda_le_cartelle(&ambiente.cartella_app, cartelle_del_ripristino(&cestino, id, &ambiente.radice));
                cestino.ripristina(id, av)
            }
            Err(_) => Esito { saltati: vec![(ambiente.radice.clone(), Motivo::NonSiLegge)], ..Esito::default() },
        }),
        Lavoro::EliminaPerSempre { id } => {
            Fatto::EliminatoPerSempre(Cestino::apri(&ambiente.radice).and_then(|mut c| c.elimina_per_sempre(id)).map_err(|e| e.kind()))
        }
        Lavoro::Svuota { id } => {
            let tolte = Cestino::apri(&ambiente.radice).map_or(0, |mut c| c.svuota(id, av));
            Fatto::Svuotato { tolte, chieste: id.len(), annullato: av.annullato() }
        }
        Lavoro::Pulizia { cartelle } => Fatto::Pulito {
            cestino: Cestino::apri(&ambiente.radice).map_or(0, |mut c| c.pulisci(ambiente.adesso)),
            resti: tascabile_files::togli_i_resti(cartelle, std::time::SystemTime::now()),
        },
        Lavoro::Elenca { archivio } => Fatto::Elencato(elenca(archivio, &TETTI_ARCHIVI, av)),
        Lavoro::Estrai { archivio, dove, password } => {
            let esito = estrai(archivio, dove, password.as_ref().map(Segreto::byte), &TETTI_ARCHIVI, &spazio_libero, av);
            // I file nuovi della cartella estratta (al più duemila), o il file di un `.gz`: qui,
            // non sul thread dello schermo, che scorrendo un albero grande si fermava.
            let da_segnalare = match &esito {
                Ok(x) if x.dove.is_dir() => tascabile_files::elenca_tutto(&x.dove, 2000, |_| true).into_iter().map(|v| v.percorso).collect(),
                Ok(x) => vec![x.dove.clone()],
                Err(_) => Vec::new(),
            };
            Fatto::Estratto { esito, da_segnalare }
        }
        #[cfg(test)]
        Lavoro::Finto { passi, pausa_ms } => {
            av.totali(*passi, 0);
            let mut esito = Esito::default();
            for i in 0..*passi {
                if av.annullato() {
                    esito.annullato = true;
                    break;
                }
                av.voce(&format!("Prova Kilimangiaro {i}.pdf"));
                std::thread::sleep(Duration::from_millis(*pausa_ms));
                let finto = PathBuf::from(format!("/finto/{i}"));
                esito.fatti.push((finto.clone(), finto));
                av.voce_fatta();
            }
            Fatto::Esito(esito)
        }
        #[cfg(test)]
        Lavoro::Panico => panic!("un lavoro di prova che va in panico"),
    }
}

/// L'avanzamento di un lavoro dato alla preparazione dei file da condividere, che sta nella
/// piattaforma e non conosce `tascabile_files` (revisione del 12/12, M5): i conteggi vanno al
/// foglio del lavoro, «Annulla» arriva fra un file e l'altro.
struct AvDeiCondivisi<'a>(&'a Avanzamento);

impl tascabile_platform::AvanzamentoCondivisi for AvDeiCondivisi<'_> {
    fn totali(&self, file: u64, byte: u64) {
        self.0.totali(file, byte);
    }

    fn file_fatto(&self, byte: u64) {
        self.0.byte(byte);
        self.0.voce_fatta();
    }

    fn annullato(&self) -> bool {
        self.0.annullato()
    }
}

/// Quante voci ha fatto un lavoro: le coppie dell'esito senza le prove del timestamp che hanno
/// viaggiato col loro file (`Nome.pdf.ots` con `Nome.pdf`), che non sono una voce in più.
pub(crate) fn voci_fatte(esito: &Esito) -> usize {
    let da: std::collections::HashSet<&std::path::Path> = esito.fatti.iter().map(|(da, _)| da.as_path()).collect();
    let compagna = |d: &std::path::Path| d.to_string_lossy().strip_suffix(".ots").is_some_and(|file| da.contains(std::path::Path::new(file)));
    esito.fatti.iter().filter(|(d, _)| !compagna(d)).count()
}

/// La frase dell'avviso alla fine di un lavoro sui file: «Fatto: 12 file. 2 saltati.»; prima
/// «Annullato.» se si è fermato con «Annulla».
pub(crate) fn riepilogo(esito: &Esito) -> String {
    let fatte = voci_fatte(esito);
    let mut pezzi: Vec<String> = Vec::new();
    if esito.annullato {
        pezzi.push(t("Annullato.").to_string());
    }
    pezzi.push(match fatte {
        0 => t("Niente fatto.").to_string(),
        1 => t("Fatto: 1 file.").to_string(),
        n => tascabile_touch::tf!("Fatto: {} file.", n),
    });
    match esito.saltati.len() {
        0 => {}
        1 => pezzi.push(t("1 saltato.").to_string()),
        n => pezzi.push(tascabile_touch::tf!("{} saltati.", n)),
    }
    pezzi.join(" ")
}

impl TascabileApp {
    /// Quello che serve a un lavoro: la memoria del telefono, la cache, il documento aperto, le
    /// cartelle protette, l'ora.
    fn ambiente_dei_lavori(&self) -> Ambiente {
        let radice = self.piattaforma.radice_archivio();
        Ambiente {
            protette: cartelle_protette(&radice),
            radice,
            cache: self.piattaforma.cartella_cache(),
            cartella_app: self.piattaforma.cartella_app(),
            aperto: Arc::clone(&self.lavori.aperto),
            adesso: crate::adesso(),
        }
    }

    /// Un lavoro sui file: parte subito sul suo thread, o aspetta in fila che finisca quello in
    /// corso. Nella diagnosi il genere e quante voci.
    pub(crate) fn avvia_lavoro(&mut self, lavoro: Lavoro) {
        if self.lavori.in_corso.is_some() {
            diagnosi(format!("lavori: {} di {} voci, in fila dopo altri {}", lavoro.genere(), lavoro.quante_voci(), self.lavori.fila.len() + 1));
            self.lavori.fila.push_back(lavoro);
            return;
        }
        self.parti(lavoro);
    }

    /// Fa partire il lavoro sul thread `tascabile-lavoro`. Un panico dentro il lavoro non chiude
    /// l'app e non blocca la fila: arriva come «il lavoro si è fermato».
    fn parti(&mut self, lavoro: Lavoro) {
        diagnosi(format!("lavori: {} di {} voci, cominciato", lavoro.genere(), lavoro.quante_voci()));
        ricorda_le_cartelle(&self.piattaforma.cartella_app(), lavoro.cartelle_di_arrivo());
        let ambiente = self.ambiente_dei_lavori();
        let av = Avanzamento::nuovo();
        let (manda, arriva) = std::sync::mpsc::channel();
        let (sul_thread, av_del_thread, risveglio) = (lavoro.clone(), Arc::clone(&av), self.risveglio.clone());
        let corpo = move || {
            let fatto = std::panic::catch_unwind(AssertUnwindSafe(|| fai(&sul_thread, &ambiente, &av_del_thread))).unwrap_or(Fatto::Fermato);
            let _ = manda.send(fatto);
            risveglio();
        };
        match std::thread::Builder::new().name("tascabile-lavoro".into()).spawn(corpo) {
            Ok(_) => {
                self.lavori.nascosto = false;
                self.lavori.in_corso = Some(InCorso { lavoro, av, arriva, inizio: Instant::now() });
            }
            Err(e) => {
                diagnosi(format!("lavori: thread non partito ({:?})", e.kind()));
                self.dopo_il_lavoro(&lavoro, Fatto::Fermato, false);
            }
        }
    }

    /// Per le prove: c'è un lavoro in corso o in fila.
    #[cfg(test)]
    pub(crate) fn lavori_in_corso(&self) -> bool {
        self.lavori.in_corso.is_some() || !self.lavori.fila.is_empty()
    }

    /// Per le prove: quanti lavori aspettano in fila, e l'avanzamento di quello in corso.
    #[cfg(test)]
    pub(crate) fn lavori_in_fila(&self) -> usize {
        self.lavori.fila.len()
    }

    #[cfg(test)]
    pub(crate) fn avanzamento_del_lavoro(&self) -> Option<Arc<Avanzamento>> {
        self.lavori.in_corso.as_ref().map(|c| Arc::clone(&c.av))
    }

    /// A ogni passo, anche con l'app bloccata (il lavoro va avanti): il lavoro finito, poi il
    /// prossimo della fila; dopo lo sblocco, il riepilogo che aspettava.
    pub(crate) fn passo_lavori(&mut self) {
        let finito = match self.lavori.in_corso.as_ref().map(|c| c.arriva.try_recv()) {
            Some(Ok(fatto)) => Some(fatto),
            // Il thread è finito senza dire niente: come un panico.
            Some(Err(TryRecvError::Disconnected)) => Some(Fatto::Fermato),
            Some(Err(TryRecvError::Empty)) | None => None,
        };
        if let Some(fatto) = finito
            && let Some(c) = self.lavori.in_corso.take()
        {
            self.lavori.foglio.chiudi();
            self.dopo_il_lavoro(&c.lavoro, fatto, c.av.annullato());
        }
        if self.lavori.in_corso.is_none()
            && let Some(prossimo) = self.lavori.fila.pop_front()
        {
            self.parti(prossimo);
        }
        if !self.blocco.bloccata
            && let Some(testo) = self.lavori.in_attesa.take()
        {
            self.mostra_il_riepilogo(testo);
        }
        if !self.blocco.bloccata
            && let Some((archivio, dove, sbagliata)) = self.lavori.password_in_attesa.take()
        {
            self.chiedi_la_password_dell_archivio(&archivio, &dove, sbagliata);
        }
    }

    /// Com'è andato un lavoro, in un avviso breve; con l'app bloccata aspetta lo sblocco. Le voci
    /// saltate (nome e motivo) restano per «Vedi». Se quelle di un lavoro di prima non sono ancora
    /// state guardate (il suo avviso con «Vedi» è ancora sullo schermo, o aspetta lo sblocco), si
    /// sommano: un lavoro finito subito dopo non le fa perdere (revisione del 12/12, B5).
    fn riepiloga(&mut self, testo: String, saltati: Vec<(String, &'static str)>) {
        let da_guardare = self.lavori.in_attesa.is_some() || (self.lavori.vedi_nell_avviso && self.avviso_breve.visibile());
        if da_guardare {
            self.lavori.saltati.extend(saltati);
        } else {
            self.lavori.saltati = saltati;
            self.lavori.saltati_in_piu = 0;
        }
        if self.blocco.bloccata {
            self.lavori.in_attesa = Some(testo);
            return;
        }
        self.mostra_il_riepilogo(testo);
    }

    /// L'avviso del riepilogo: con «Vedi» se qualcosa è stato saltato.
    fn mostra_il_riepilogo(&mut self, testo: String) {
        if self.lavori.saltati.is_empty() {
            self.lavori.vedi_nell_avviso = false;
            self.avviso_breve.avvisa(testo);
        } else {
            self.pronto_da_condividere = None;
            self.avviso_breve.avvisa_con_azione(testo, VEDI);
            self.lavori.vedi_nell_avviso = true;
        }
    }

    /// Il foglio dal fondo del lavoro in corso (dopo [`FOGLIO_DOPO`], se non è stato chiuso a
    /// mano): la barra dell'avanzamento, quante voci e quanti byte, il file di adesso, «Annulla»;
    /// sotto, quanti lavori aspettano. Poi, se è aperto, il dialogo coi saltati.
    pub(crate) fn mostra_lavori(&mut self, ctx: &egui::Context) {
        if let Some(c) = &self.lavori.in_corso {
            let silenzioso = matches!(c.lavoro, Lavoro::Pulizia { .. });
            let passato = c.inizio.elapsed();
            if !silenzioso && !self.lavori.nascosto && !self.lavori.foglio.aperto() {
                if passato >= FOGLIO_DOPO {
                    self.lavori.foglio.apri();
                } else {
                    ctx.request_repaint_after(FOGLIO_DOPO - passato);
                }
            }
        }
        let in_fila = self.lavori.fila.len();
        let Lavori { in_corso, foglio, .. } = &mut self.lavori;
        let titolo = in_corso.as_ref().map_or("", |c| titolo_del_lavoro(&c.lavoro));
        let annulla = foglio
            .mostra(ctx, titolo, |ui| {
                let Some(c) = in_corso.as_ref() else { return false };
                ui.ctx().request_repaint_after(Duration::from_millis(100));
                let n = c.av.conteggi();
                let parte = if n.byte_totali > 0 {
                    n.byte_fatti as f32 / n.byte_totali as f32
                } else if n.voci_totali > 0 {
                    n.voci_fatte as f32 / n.voci_totali as f32
                } else {
                    0.0
                };
                ui.spacing_mut().item_spacing.y = 6.0;
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 4.0, tema::velo());
                let pieno = egui::Rect::from_min_size(r.min, egui::vec2(r.width() * parte.clamp(0.0, 1.0), r.height()));
                ui.painter().rect_filled(pieno, 4.0, tema::blu());
                let mut quanto = tascabile_touch::tf!("{} di {}", n.voci_fatte, n.voci_totali);
                if n.byte_totali > 0 {
                    quanto = format!("{quanto} · {}", tascabile_touch::tf!("{} di {}", misura(n.byte_fatti), misura(n.byte_totali)));
                }
                ui.label(RichText::new(quanto).font(Carattere::Testo.font(ui.ctx(), 15.0)).color(tema::inchiostro()));
                if c.av.annullato() {
                    ui.label(RichText::new(t("Mi fermo…")).font(Carattere::Testo.font(ui.ctx(), 14.0)).color(tema::matita()));
                } else if !n.corrente.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&n.corrente).font(Carattere::Testo.font(ui.ctx(), 14.0)).color(tema::matita())).truncate());
                }
                match in_fila {
                    0 => {}
                    1 => {
                        ui.label(
                            RichText::new(t("Poi un altro lavoro, che aspetta.")).font(Carattere::Testo.font(ui.ctx(), 14.0)).color(tema::matita()),
                        );
                    }
                    n => {
                        ui.label(
                            RichText::new(tascabile_touch::tf!("Poi altri {} lavori, che aspettano.", n))
                                .font(Carattere::Testo.font(ui.ctx(), 14.0))
                                .color(tema::matita()),
                        );
                    }
                }
                ui.add_space(8.0);
                let mut annulla = false;
                // Con un id suo: le righe sopra vanno e vengono (il file di adesso, la fila), e
                // un id che cambia da un frame all'altro perderebbe il tocco.
                if !c.av.annullato() {
                    annulla = ui.push_id("annulla il lavoro", |ui| ui.add(Pulsante::new(ANNULLA, Peso::Principale)).clicked()).inner;
                }
                ui.add_space(4.0);
                annulla
            })
            .unwrap_or(false);
        if annulla && let Some(c) = &self.lavori.in_corso {
            diagnosi(format!("lavori: {} annullato", c.lavoro.genere()));
            c.av.annulla();
        }
        // Chiuso a mano (la X o un tocco fuori): il lavoro va avanti senza foglio.
        if self.lavori.in_corso.is_some()
            && !self.lavori.foglio.aperto()
            && self.lavori.in_corso.as_ref().is_some_and(|c| c.inizio.elapsed() >= FOGLIO_DOPO)
        {
            self.lavori.nascosto = true;
        }
        if self.lavori.vedi {
            self.mostra_i_saltati(ctx);
        }
    }

    /// Il dialogo di «Vedi»: le voci saltate dall'ultimo lavoro, una per riga col suo motivo.
    fn mostra_i_saltati(&mut self, ctx: &egui::Context) {
        let mut righe: Vec<String> =
            self.lavori.saltati.iter().take(SALTATI_NEL_DIALOGO).map(|(nome, perche)| format!("«{nome}»: {}", t(perche))).collect();
        let altri = self.lavori.saltati.len().saturating_sub(SALTATI_NEL_DIALOGO) as u64 + self.lavori.saltati_in_piu;
        if altri > 0 {
            righe.push(tascabile_touch::tf!("E altri {}.", altri));
        }
        let testo = righe.join("\n");
        let risposta = Dialogo::new(egui::Id::new("saltati"), NON_FATTI).testo(&testo).pulsante(crate::HO_CAPITO, Peso::Principale).mostra(ctx);
        if risposta.is_some() {
            self.lavori.vedi = false;
        }
    }

    /// Alla fine di un lavoro: la cartella si rilegge e si dice com'è andata. `annullato`: è stato
    /// chiesto «Annulla» (una condivisione annullata non esce, anche se le copie erano già
    /// pronte). Nella diagnosi conteggi e generi di errore, mai i nomi.
    pub(crate) fn dopo_il_lavoro(&mut self, lavoro: &Lavoro, fatto: Fatto, annullato: bool) {
        let genere = lavoro.genere();
        // Android sa subito dei file nuovi, spostati e tolti (regola 4).
        self.piattaforma.segnala_ad_android(&da_segnalare(lavoro, &fatto));
        match fatto {
            Fatto::Esito(esito) => {
                let annullato = if esito.annullato { ", annullato" } else { "" };
                diagnosi(format!("lavori: {genere} finito, {} fatti, {} saltati{annullato}", voci_fatte(&esito), esito.saltati.len()));
                // I recenti seguono i file spostati e lasciano quelli buttati (regola 3 del piano).
                match lavoro {
                    Lavoro::Sposta { .. } => self.home.spostati(&esito.fatti),
                    Lavoro::Butta { .. } => self.home.tolti(&esito.fatti.iter().map(|(da, _)| da.clone()).collect::<Vec<_>>()),
                    _ => {}
                }
                self.gestore.rinominato();
                if matches!(lavoro, Lavoro::Butta { .. } | Lavoro::Ripristina { .. }) {
                    self.gestore.cestino_cambiato();
                }
                // Una voce ripristinata: dove è tornata.
                let tornata = match (lavoro, esito.fatti.as_slice(), esito.saltati.is_empty()) {
                    (Lavoro::Ripristina { .. }, [(_, a)], true) => a.parent().map(|c| self.gestore.nome_cartella(c)),
                    _ => None,
                };
                let testo = match tornata {
                    Some(cartella) => tascabile_touch::tf!("Ripristinato in {}", cartella),
                    None => riepilogo(&esito),
                };
                self.riepiloga(testo, saltati_da_mostrare(&esito.saltati));
            }
            Fatto::Compresso(Ok(c)) => {
                diagnosi(format!("lavori: {genere} finita, {} file, {} saltati", c.file, c.saltati.len()));
                self.gestore.rinominato();
                let nome = c.archivio.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                // Quanti file sono entrati: anche quelli che la sezione non mostra (M3).
                let mut testo = if c.file == 1 {
                    tascabile_touch::tf!("Archivio pronto: {}, con 1 file.", nome)
                } else {
                    tascabile_touch::tf!("Archivio pronto: {}, con {} file.", nome, c.file)
                };
                match c.saltati.len() {
                    0 => {}
                    1 => testo = format!("{testo} {}", t("1 saltato.")),
                    n => testo = format!("{testo} {}", tascabile_touch::tf!("{} saltati.", n)),
                }
                self.riepiloga(testo, saltati_da_mostrare(&c.saltati));
            }
            Fatto::Compresso(Err(e)) => {
                diagnosi(format!("lavori: {genere} non riuscita, {}", e.genere()));
                self.errore = Some(Errore { titolo: ARCHIVIO_NON_CREATO, testo: t(super::archivio::frase_dell_errore(e)).to_string() });
            }
            // Revisione del 12/12, M5: annullata, la condivisione non esce, e le copie già pronte
            // nella cache si tolgono.
            Fatto::Condivisi(Ok(percorsi)) if annullato => {
                diagnosi(format!("lavori: {genere} annullata, {} copie tolte", percorsi.len()));
                let cache = self.piattaforma.cartella_cache();
                for p in &percorsi {
                    tascabile_platform::togli_il_condiviso(&cache, p);
                }
                self.riepiloga(t("Annullato.").to_string(), Vec::new());
            }
            Fatto::Condivisi(Err(ErroreCondivisi::Annullata)) => {
                diagnosi(format!("lavori: {genere} annullata"));
                self.riepiloga(t("Annullato.").to_string(), Vec::new());
            }
            Fatto::Condivisi(preparati) => self.consegna_i_condivisi(preparati),
            Fatto::Svuotato { tolte, chieste, annullato } => {
                let fermato = if annullato { ", annullato" } else { "" };
                diagnosi(format!("lavori: {genere} finito, {tolte} voci tolte su {chieste}{fermato}"));
                self.gestore.cestino_cambiato();
                self.riepiloga(avviso_dello_svuotato(tolte, chieste, annullato), Vec::new());
            }
            Fatto::EliminatoPerSempre(Ok(())) => {
                diagnosi(format!("lavori: {genere} fatta"));
                self.gestore.cestino_cambiato();
                self.riepiloga(t("Eliminato per sempre.").to_string(), Vec::new());
            }
            Fatto::EliminatoPerSempre(Err(k)) => {
                diagnosi(format!("lavori: {genere} non riuscita ({k:?})"));
                self.gestore.cestino_cambiato();
                self.errore = Some(Errore { titolo: NON_ELIMINATO, testo: t("Non riesco a eliminarlo: forse non c'è più.").to_string() });
            }
            Fatto::Elencato(Ok(voci)) => {
                diagnosi(format!("lavori: {genere} finito, {} voci", voci.len()));
                if let Lavoro::Elenca { archivio } = lavoro {
                    self.gestore.mostra_archivio(archivio.clone(), voci);
                }
            }
            Fatto::Elencato(Err(e)) => {
                diagnosi(format!("lavori: {genere} non riuscito, {}", e.genere()));
                if e != ErroreArchivio::Annullato {
                    self.errore = Some(Errore { titolo: super::archivio::NON_SI_APRE, testo: t(super::archivio::frase_dell_errore(e)).to_string() });
                }
            }
            Fatto::Estratto { esito: Ok(x), .. } => {
                let saltate = x.saltate.len() as u64 + x.saltate_in_piu;
                diagnosi(format!("lavori: {genere} finita, {} file, {saltate} voci saltate", x.file));
                self.gestore.estratto(&x.dove);
                let mut testo = if x.file == 1 { t("Estratto 1 file.").to_string() } else { tascabile_touch::tf!("Estratti {} file.", x.file) };
                match saltate {
                    0 => {}
                    1 => testo = format!("{testo} {}", t("1 saltato.")),
                    n => testo = format!("{testo} {}", tascabile_touch::tf!("{} saltati.", n)),
                }
                let lista =
                    x.saltate.iter().map(|(nome, s)| (super::archivio::nome_da_mostrare(nome), super::archivio::frase_della_saltata(*s))).collect();
                self.riepiloga(testo, lista);
                self.lavori.saltati_in_piu += x.saltate_in_piu;
            }
            Fatto::Estratto { esito: Err(e), .. } => {
                diagnosi(format!("lavori: {genere} non riuscita, {}", e.genere()));
                let Lavoro::Estrai { archivio, dove, .. } = lavoro else { return };
                match e {
                    // Revisione del 12/12, B3: con l'app bloccata il dialogo e la tastiera non
                    // salgono sopra il blocco; la richiesta aspetta lo sblocco, come il riepilogo.
                    ErroreArchivio::Cifrato | ErroreArchivio::PasswordSbagliata if self.blocco.bloccata => {
                        diagnosi("archivio: password da chiedere dopo lo sblocco");
                        self.lavori.password_in_attesa = Some((archivio.clone(), dove.clone(), e == ErroreArchivio::PasswordSbagliata));
                    }
                    ErroreArchivio::Cifrato | ErroreArchivio::PasswordSbagliata => {
                        self.chiedi_la_password_dell_archivio(archivio, dove, e == ErroreArchivio::PasswordSbagliata)
                    }
                    ErroreArchivio::Annullato => self.riepiloga(t(super::archivio::frase_dell_errore(e)).to_string(), Vec::new()),
                    _ => {
                        self.errore =
                            Some(Errore { titolo: super::archivio::NON_ESTRATTO, testo: t(super::archivio::frase_dell_errore(e)).to_string() })
                    }
                }
            }
            Fatto::Fermato => {
                diagnosi(format!("lavori: {genere} si è fermato"));
                self.gestore.rinominato();
                self.gestore.cestino_cambiato();
                // Revisione del 12/12, B6: uno spostamento (o un «Elimina») fermato a metà ha già
                // fatto una parte. I recenti delle voci che non ci sono più si tolgono, e l'avviso
                // dice di controllare.
                let testo = match lavoro {
                    Lavoro::Sposta { voci, .. } | Lavoro::Butta { voci } => {
                        let spariti: Vec<PathBuf> = voci.iter().filter(|v| std::fs::symlink_metadata(v).is_err()).cloned().collect();
                        diagnosi(format!("lavori: {genere} fermato, {} voci non più al loro posto", spariti.len()));
                        self.home.tolti(&spariti);
                        t("Il lavoro si è fermato per un errore a metà: qualcosa potrebbe essere già stato spostato. Controlla la cartella.")
                    }
                    _ => t("Il lavoro si è fermato per un errore: quello che era a metà non è rimasto."),
                };
                self.riepiloga(testo.to_string(), Vec::new());
            }
            Fatto::Pulito { cestino, resti } => {
                diagnosi(format!("lavori: {genere} finita, {cestino} voci vecchie tolte dal cestino, {resti} resti di lavori interrotti"));
            }
        }
    }
}

/// Dopo quanto sale il foglio dell'avanzamento: un lavoro breve (uno spostamento nella stessa
/// memoria) finisce prima e non lo fa lampeggiare.
const FOGLIO_DOPO: Duration = Duration::from_millis(400);
/// Il file, nella cartella privata dell'app, con le cartelle dove hanno lavorato i lavori: all'avvio
/// lì si tolgono i resti di quelli interrotti (Android può chiudere l'app a metà; regola 6).
pub(crate) const FILE_CARTELLE: &str = "cartelle-dei-lavori.json";
/// Quante cartelle ricorda, le ultime.
const CARTELLE_AL_MASSIMO: usize = 64;
/// Il pulsante del foglio dell'avanzamento e quello dell'avviso alla fine.
pub(crate) const ANNULLA: &str = "Annulla";
pub(crate) const VEDI: &str = "Vedi";
/// Il titolo del dialogo coi saltati.
pub(crate) const NON_FATTI: &str = "Che cosa non si è fatto";
/// Quante voci saltate elenca il dialogo, al più.
const SALTATI_NEL_DIALOGO: usize = 30;

/// Un lavoro sul suo thread: l'avanzamento che legge lo schermo e da dove arriva com'è andato.
struct InCorso {
    lavoro: Lavoro,
    av: Arc<Avanzamento>,
    arriva: Receiver<Fatto>,
    inizio: Instant,
}

/// I lavori sui file (compito 16): uno alla volta, ognuno sul suo thread `tascabile-lavoro`, gli
/// altri in fila; il foglio dal fondo con l'avanzamento; le voci saltate dell'ultimo, per «Vedi».
pub(crate) struct Lavori {
    in_corso: Option<InCorso>,
    fila: VecDeque<Lavoro>,
    foglio: FoglioDalFondo,
    /// Il foglio del lavoro in corso è stato chiuso a mano: il lavoro va avanti, il foglio non
    /// risale.
    nascosto: bool,
    /// Le voci saltate dall'ultimo lavoro: il nome da mostrare e perché; e quante altre, oltre
    /// quelle col nome (un archivio ne ricorda al più mille).
    saltati: Vec<(String, &'static str)>,
    saltati_in_piu: u64,
    /// L'avviso sullo schermo ha «Vedi» (e non «Condividi»).
    vedi_nell_avviso: bool,
    /// Il dialogo coi saltati è aperto.
    vedi: bool,
    /// Il riepilogo di un lavoro finito con l'app bloccata: si dice dopo lo sblocco.
    in_attesa: Option<String>,
    /// Un'estrazione finita con l'app bloccata che chiede la password: l'archivio, dove
    /// estrarlo e se quella data era sbagliata. Il dialogo si apre dopo lo sblocco (revisione del
    /// 12/12, B3).
    password_in_attesa: Option<(PathBuf, PathBuf, bool)>,
    /// I file del telefono aperti adesso o che si stanno aprendo (un PDF che aspetta la password
    /// compreso), aggiornati a ogni passo dello schermo: i lavori li leggono prima di ogni voce
    /// (revisione del 12/12, M4; revisione finale, F1: prima era uno solo, e solo dell'Editor).
    aperto: Arc<Mutex<Vec<PathBuf>>>,
}

impl Default for Lavori {
    fn default() -> Self {
        Lavori {
            in_corso: None,
            fila: VecDeque::new(),
            foglio: FoglioDalFondo::new(egui::Id::new("foglio_lavoro")),
            nascosto: false,
            saltati: Vec::new(),
            saltati_in_piu: 0,
            vedi_nell_avviso: false,
            vedi: false,
            in_attesa: None,
            password_in_attesa: None,
            aperto: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl Lavori {
    /// I documenti aperti (o in apertura) in questo momento, per i lavori in corso e in fila: si
    /// scrivono solo se sono cambiati.
    pub(crate) fn aperto_adesso(&self, aperto: Vec<PathBuf>) {
        let mut cella = self.aperto.lock().unwrap_or_else(|rotto| rotto.into_inner());
        if *cella != aperto {
            *cella = aperto;
        }
    }

    /// L'avviso sullo schermo non è più quello di un lavoro (un altro l'ha preso): «Vedi» no.
    pub(crate) fn avviso_d_altro(&mut self) {
        self.vedi_nell_avviso = false;
    }

    /// L'azione dell'avviso toccata: se era «Vedi», si apre il dialogo coi saltati (vero).
    pub(crate) fn tocca_vedi(&mut self) -> bool {
        if std::mem::take(&mut self.vedi_nell_avviso) {
            self.vedi = true;
            return true;
        }
        false
    }

    /// Indietro: chiude il dialogo coi saltati o il foglio dell'avanzamento (il lavoro va
    /// avanti). Vero se ha chiuso qualcosa.
    pub(crate) fn indietro(&mut self) -> bool {
        if std::mem::take(&mut self.vedi) {
            return true;
        }
        if self.foglio.indietro() {
            self.nascosto = true;
            return true;
        }
        false
    }
}

/// La frase di un motivo per cui una voce non si è fatta, da mostrare accanto al suo nome.
pub(crate) fn frase_del_motivo(motivo: Motivo) -> &'static str {
    match motivo {
        Motivo::DocumentoAperto => "è il documento aperto adesso",
        Motivo::DentroSeStessa => "una cartella non va dentro se stessa",
        Motivo::Collegamento => "è un collegamento: non si segue",
        Motivo::SpazioFinito => "lo spazio del telefono è finito",
        Motivo::NonSiLegge => "non si riesce a leggere",
        Motivo::NonSiScrive => "lì non si riesce a scrivere",
        Motivo::Sparito => "non c'è più",
        Motivo::Cambiato => "un'altra app l'ha cambiato intanto: è rimasto dov'era",
        Motivo::Protetta => QUI_C_E_IL_CESTINO,
    }
}

/// Le voci saltate come le mostra «Vedi»: il nome del file (solo sullo schermo, pulito come i
/// nomi delle voci di un archivio: revisione del 12/12, D3) e la frase.
fn saltati_da_mostrare(saltati: &[(PathBuf, Motivo)]) -> Vec<(String, &'static str)> {
    saltati
        .iter()
        .map(|(p, m)| {
            let nome = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
            (super::archivio::nome_da_mostrare(&nome), frase_del_motivo(*m))
        })
        .collect()
}

/// Il titolo del foglio dell'avanzamento.
fn titolo_del_lavoro(lavoro: &Lavoro) -> &'static str {
    match lavoro {
        Lavoro::Copia { .. } => "Copio i file",
        Lavoro::Sposta { .. } => "Sposto i file",
        Lavoro::Duplica { .. } => "Duplico il file",
        Lavoro::Comprimi { .. } => "Creo l'archivio",
        Lavoro::Butta { .. } => "Sposto nel cestino",
        Lavoro::Condividi { .. } => "Preparo i file da condividere",
        Lavoro::Ripristina { .. } => "Ripristino",
        Lavoro::EliminaPerSempre { .. } => "Elimino per sempre",
        Lavoro::Svuota { .. } => "Svuoto il cestino",
        Lavoro::Pulizia { .. } => "Metto in ordine",
        Lavoro::Elenca { .. } => "Guardo dentro l'archivio",
        Lavoro::Estrai { .. } => "Estraggo l'archivio",
        #[cfg(test)]
        Lavoro::Finto { .. } | Lavoro::Panico => "Lavoro di prova",
    }
}

/// Le cartelle dove un ripristino delle voci `id` può scrivere: quella d'origine di ognuna (se
/// sta nella memoria del telefono, senza «..») e `Documents/Tascabile`, dove torna una voce che
/// non può tornare dov'era (revisione del 12/12, B1).
fn cartelle_del_ripristino(cestino: &Cestino, id: &[String], radice: &Path) -> Vec<PathBuf> {
    let mut cartelle: Vec<PathBuf> = cestino
        .voci()
        .iter()
        .filter(|b| id.contains(&b.id))
        .filter_map(|b| b.origine.parent().map(Path::to_path_buf))
        .filter(|c| c.strip_prefix(radice).is_ok_and(|resto| resto.components().all(|p| matches!(p, std::path::Component::Normal(_)))))
        .collect();
    cartelle.push(tascabile_files::cartella_tascabile(radice));
    cartelle.sort();
    cartelle.dedup();
    cartelle
}

/// Legge le cartelle scritte da [`ricorda_le_cartelle`]; un file che non c'è o rovinato è vuoto.
pub(crate) fn cartelle_dei_lavori(cartella_app: &Path) -> Vec<PathBuf> {
    std::fs::read(cartella_app.join(FILE_CARTELLE)).ok().and_then(|b| serde_json::from_slice::<Vec<PathBuf>>(&b).ok()).unwrap_or_default()
}

/// Aggiunge le cartelle dove sta per lavorare un lavoro al file della cartella privata (le ultime
/// [`CARTELLE_AL_MASSIMO`], senza doppioni), scritto prima di cominciare: se Android chiude l'app
/// a metà, all'avvio dopo lì si tolgono i resti. Se non si scrive, lo dice la diagnosi.
fn ricorda_le_cartelle(cartella_app: &Path, nuove: Vec<PathBuf>) {
    if nuove.is_empty() {
        return;
    }
    let mut cartelle = cartelle_dei_lavori(cartella_app);
    for c in nuove {
        cartelle.retain(|x| *x != c);
        cartelle.push(c);
    }
    let via = cartelle.len().saturating_sub(CARTELLE_AL_MASSIMO);
    cartelle.drain(..via);
    let scritto = serde_json::to_vec(&cartelle).map_err(std::io::Error::other).and_then(|b| {
        let a_meta = cartella_app.join(format!("{FILE_CARTELLE}.nuovo"));
        std::fs::create_dir_all(cartella_app)?;
        std::fs::write(&a_meta, b)?;
        std::fs::rename(&a_meta, cartella_app.join(FILE_CARTELLE))
    });
    if let Err(e) = scritto {
        diagnosi(format!("lavori: cartelle dei lavori non scritte ({:?})", e.kind()));
    }
}

/// I file da dire ad Android dopo un lavoro (regola 4 del piano): quelli nuovi, quelli spostati
/// (da dove e dove sono adesso) e quelli tolti.
pub(crate) fn da_segnalare(lavoro: &Lavoro, fatto: &Fatto) -> Vec<PathBuf> {
    match (lavoro, fatto) {
        (Lavoro::Copia { .. } | Lavoro::Duplica { .. } | Lavoro::Ripristina { .. }, Fatto::Esito(e)) => {
            e.fatti.iter().map(|(_, a)| a.clone()).collect()
        }
        (Lavoro::Sposta { .. }, Fatto::Esito(e)) => e.fatti.iter().flat_map(|(da, a)| [da.clone(), a.clone()]).collect(),
        (Lavoro::Butta { .. }, Fatto::Esito(e)) => e.fatti.iter().map(|(da, _)| da.clone()).collect(),
        (_, Fatto::Compresso(Ok(c))) => vec![c.archivio.clone()],
        // I file nuovi della cartella estratta (al più duemila), o il file di un `.gz`.
        // Raccolti dal lavoro, sul suo thread (revisione del 12/12, B2).
        (_, Fatto::Estratto { da_segnalare, .. }) => da_segnalare.clone(),
        _ => Vec::new(),
    }
}

/// L'avviso alla fine di «Svuota»: quante voci sono andate per sempre; se «Annulla» l'ha
/// fermato, quante su quelle chieste e che le altre restano (revisione del 12/12, M2).
pub(crate) fn avviso_dello_svuotato(tolte: usize, chieste: usize, annullato: bool) -> String {
    // «Annulla» arrivato durante l'ultima voce non ha lasciato niente: allora è svuotato, e
    // l'avviso non dice che qualcosa resta (revisione finale del 12/12, F4).
    match (annullato, tolte) {
        (true, _) if tolte < chieste => {
            tascabile_touch::tf!("Annullato: tolti per sempre {} di {}. Gli altri restano nel cestino.", tolte, chieste)
        }
        (_, _) if tolte < chieste => tascabile_touch::tf!("Tolti per sempre {} di {}.", tolte, chieste),
        (_, 1) => t("Cestino svuotato: 1 elemento tolto per sempre.").to_string(),
        (_, n) => tascabile_touch::tf!("Cestino svuotato: {} elementi tolti per sempre.", n),
    }
}

/// Le cartelle dell'app che la sezione «File» non maneggia, sotto `radice`: il cestino
/// (revisione del 12/12, A1). Non si copiano e non entrano in un archivio; loro e le cartelle che
/// le contengono non si spostano, non si rinominano e non si eliminano.
pub(crate) fn cartelle_protette(radice: &Path) -> Vec<PathBuf> {
    vec![tascabile_files::cartella_del_cestino(radice)]
}

/// Perché la cartella dell'app (e quelle sopra) non si sposta, non si rinomina e non si elimina:
/// dentro c'è il cestino (revisione del 12/12, A1).
pub(crate) const QUI_C_E_IL_CESTINO: &str = "Qui dentro c'è il cestino di Tascabile: questa cartella non si sposta, non si rinomina e non si elimina";
/// Il titolo del dialogo quando «Comprimi» non riesce.
const ARCHIVIO_NON_CREATO: &str = "Archivio non creato";
/// Il titolo del dialogo quando una voce del cestino non si elimina per sempre.
const NON_ELIMINATO: &str = "Non eliminato";
