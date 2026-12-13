//! Lo schermo del cestino nella sezione «File» (piano del gestore dei file, compito 15). Quello
//! che si elimina dalla sezione va nel cestino dell'app (`tascabile_files::Cestino`, in
//! `Documents/Tascabile/.cestino`) e ci resta 30 giorni. Qui si vede, con la data e la cartella da
//! cui viene; dal menu di una voce si ripristina (torna dov'era) o si elimina per sempre, con la
//! domanda col nome; «Svuota il cestino» chiede col numero delle voci. Ripristinare, eliminare
//! per sempre e svuotare sono lavori sul thread dei lavori (`lavori`), come gli altri.
//!
//! Nella diagnosi solo conteggi, mai i nomi.

use std::path::Path;

use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, Ui, Vec2};
use tascabile_files::{Buttato, Cestino, GIORNI_NEL_CESTINO, tipo_da_nome};
use tascabile_platform::diagnosi;
use tascabile_touch::tema::{self, Carattere};
use tascabile_touch::{BarraAlta, Dialogo, Menu, Peso, PulsanteIcona, RispostaDialogo, SceltaMenu, Scheda, icone, t};

use super::archivio::nome_da_mostrare;
use super::lavori::Lavoro;
use crate::home::{con_margini, tipo_della_voce};
use crate::quando::{self, Locale};

/// Il nome del cestino: la voce in fondo alla sezione e il titolo dello schermo.
pub(crate) const CESTINO: &str = "Cestino";
/// Le voci del menu di una voce del cestino.
pub(crate) const RIPRISTINA: &str = "Ripristina";
pub(crate) const ELIMINA_PER_SEMPRE: &str = "Elimina per sempre";
/// L'azione della barra alta, e il pulsante della sua domanda.
pub(crate) const SVUOTA: &str = "Svuota il cestino";
pub(crate) const SVUOTA_PULSANTE: &str = "Svuota";

/// L'etichetta del menu di una voce del cestino, per l'accessibilità e le prove.
pub(crate) fn etichetta_menu_cestino(nome: &str) -> String {
    tascabile_touch::tf!("Azioni nel cestino: {}", nome)
}

/// Una domanda prima di togliere qualcosa per sempre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DomandaCestino {
    /// Una voce: il suo posto nel cestino e il nome.
    EliminaPerSempre { id: String, nome: String },
    /// Tutto: le voci contate quando si è chiesto (i loro posti nel cestino). Il lavoro toglie
    /// solo quelle (revisione del 12/12, M2).
    Svuota(Vec<String>),
}

/// Lo schermo del cestino: le voci lette quando si apre (e dopo ogni lavoro), il menu aperto e
/// la domanda.
pub(crate) struct VistaCestino {
    voci: Vec<Buttato>,
    /// Il cestino non si legge: il genere dell'errore.
    errore: Option<std::io::ErrorKind>,
    /// Il menu di una voce: il suo posto nel cestino e l'angolo.
    menu: Option<(String, egui::Pos2)>,
    pub(crate) domanda: Option<DomandaCestino>,
}

impl VistaCestino {
    /// Il cestino sotto `radice`, letto adesso.
    pub(crate) fn apri(radice: &Path) -> VistaCestino {
        let mut v = VistaCestino { voci: Vec::new(), errore: None, menu: None, domanda: None };
        v.rileggi(radice);
        v
    }

    /// Rilegge le voci dal disco: dopo un lavoro sul cestino.
    pub(crate) fn rileggi(&mut self, radice: &Path) {
        match Cestino::apri(radice) {
            Ok(c) => {
                self.voci = c.voci().to_vec();
                self.errore = None;
                diagnosi(format!("cestino: {} voci", self.voci.len()));
            }
            Err(e) => {
                self.voci.clear();
                self.errore = Some(e.kind());
                diagnosi(format!("cestino: non si legge ({:?})", e.kind()));
            }
        }
    }

    /// Le voci, dall'ultima buttata.
    #[cfg(test)]
    pub(crate) fn voci(&self) -> &[Buttato] {
        &self.voci
    }

    /// Indietro sopra lo schermo: il menu o la domanda. Vero se ha chiuso qualcosa.
    pub(crate) fn chiudi_sopra(&mut self) -> bool {
        self.menu.take().is_some() || self.domanda.take().is_some()
    }

    /// Una voce del menu scelta: «Ripristina» parte subito, «Elimina per sempre» chiede.
    pub(crate) fn scegli(&mut self, id: &str, ripristina: bool) -> Option<Lavoro> {
        let b = self.voci.iter().find(|b| b.id == id)?;
        if ripristina {
            diagnosi("cestino: ripristina");
            return Some(Lavoro::Ripristina { id: vec![b.id.clone()] });
        }
        self.domanda = Some(DomandaCestino::EliminaPerSempre { id: b.id.clone(), nome: b.nome.clone() });
        None
    }

    /// «Svuota il cestino»: la domanda col numero delle voci, che ricorda quali sono (con il
    /// cestino vuoto, niente).
    pub(crate) fn chiedi_svuota(&mut self) {
        if !self.voci.is_empty() {
            self.domanda = Some(DomandaCestino::Svuota(self.voci.iter().map(|b| b.id.clone()).collect()));
        }
    }

    /// La risposta alla domanda: sì, il lavoro che toglie per sempre.
    pub(crate) fn risposta(&mut self, si: bool) -> Option<Lavoro> {
        let domanda = self.domanda.take()?;
        if !si {
            diagnosi("cestino: annullato");
            return None;
        }
        Some(match domanda {
            DomandaCestino::EliminaPerSempre { id, .. } => Lavoro::EliminaPerSempre { id },
            DomandaCestino::Svuota(id) => Lavoro::Svuota { id },
        })
    }

    /// Disegna lo schermo del cestino. `nome` dà il nome di una cartella come lo mostra la
    /// sezione. Restituisce se chiuderlo (la freccia indietro) e il lavoro chiesto.
    pub(crate) fn mostra(&mut self, ui: &mut Ui, adesso: u64, nome: impl Fn(&Path) -> String) -> (bool, Option<Lavoro>) {
        let oggi = Locale::da_utc(adesso);
        let mut lavoro = None;
        let mut menu = None;
        let sotto = match self.voci.len() {
            0 => t("Vuoto").to_string(),
            1 => t("1 elemento").to_string(),
            n => tascabile_touch::tf!("{} elementi", n),
        };
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let mut barra = BarraAlta::new(CESTINO).indietro("Indietro").sottotitolo(&sotto);
        if !self.voci.is_empty() {
            barra = barra.azione(PulsanteIcona::new(icone::DELETE_SWEEP, SVUOTA));
        }
        let barra = barra.mostra(ui);
        if barra.azione.is_some() {
            self.chiedi_svuota();
        }
        let spiega = tascabile_touch::tf!("Quello che elimini resta qui {} giorni, poi se ne va da solo.", GIORNI_NEL_CESTINO);
        ScrollArea::vertical().id_salt("cestino").scroll_source(egui::scroll_area::ScrollSource::ALL).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.add_space(10.0);
            con_margini(ui, tema::MARGINE_LARGO, |ui| {
                ui.add(egui::Label::new(RichText::new(&spiega).font(Carattere::Testo.font(ui.ctx(), 14.0)).color(tema::matita())).wrap());
            });
            ui.add_space(10.0);
            con_margini(ui, tema::MARGINE, |ui| {
                Scheda::new().show(ui, |ui| {
                    if let Some(k) = self.errore {
                        let testo = tascabile_touch::tf!("Non riesco a leggere il cestino ({}).", format!("{k:?}"));
                        Frame::NONE.inner_margin(Margin::same(18)).show(ui, |ui| ui.colored_label(tema::rosso(), testo));
                        return;
                    }
                    if self.voci.is_empty() {
                        Frame::NONE
                            .inner_margin(Margin::same(18))
                            .show(ui, |ui| ui.label(RichText::new(t("Il cestino è vuoto.")).color(tema::matita())));
                        return;
                    }
                    for (i, b) in self.voci.iter().enumerate() {
                        // Nomi puliti come quelli delle voci di un archivio (revisione del 12/12, D3).
                        let cartella = nome_da_mostrare(&b.origine.parent().map(&nome).unwrap_or_default());
                        let mostrato = nome_da_mostrare(&b.nome);
                        let quando = quando::quando(&Locale::da_utc(b.quando), &oggi);
                        let dove = format!("{cartella} · {quando}");
                        let tipo = if b.cartella { tascabile_touch::Tipo::Cartella } else { tipo_della_voce(tipo_da_nome(&b.nome)) };
                        let etichetta = etichetta_menu_cestino(&mostrato);
                        let voce = tascabile_touch::Voce::nome_proprio(tipo, &mostrato)
                            .dove(icone::HISTORY, &dove)
                            .menu(&etichetta)
                            .ultima(i + 1 == self.voci.len());
                        // Un tocco sulla voce, come sul suo pulsante, apre il menu.
                        let r = voce.mostra(ui);
                        if let Some(m) = r.menu.as_ref().filter(|m| m.clicked()) {
                            menu = Some((b.id.clone(), m.rect.right_top()));
                        } else if r.aperta() {
                            let riga = r.response.rect;
                            menu = Some((b.id.clone(), egui::pos2(riga.right() - 8.0, riga.center().y)));
                        }
                    }
                });
            });
            ui.add_space(24.0);
        });
        if menu.is_some() {
            self.menu = menu;
        }
        let ctx = ui.ctx().clone();
        if let Some(l) = self.mostra_menu(&ctx) {
            lavoro = Some(l);
        }
        if let Some(l) = self.mostra_domanda(&ctx) {
            lavoro = Some(l);
        }
        (barra.indietro, lavoro)
    }

    /// Il menu di una voce: Ripristina, Elimina per sempre.
    fn mostra_menu(&mut self, ctx: &egui::Context) -> Option<Lavoro> {
        let (id, angolo) = self.menu.clone()?;
        let scelta =
            Menu::new(egui::Id::new("menu_cestino")).primo(icone::RESTORE, RIPRISTINA).voce(icone::DELETE, ELIMINA_PER_SEMPRE).mostra(ctx, angolo)?;
        self.menu = None;
        match scelta {
            SceltaMenu::Voce(0) => self.scegli(&id, true),
            SceltaMenu::Voce(_) => self.scegli(&id, false),
            SceltaMenu::Fuori => None,
        }
    }

    /// La domanda: «Eliminare per sempre «Verbale.docx»?» col nome; «Svuotare il cestino?» col
    /// numero delle voci. Un tocco fuori vale Annulla.
    fn mostra_domanda(&mut self, ctx: &egui::Context) -> Option<Lavoro> {
        let (titolo, testo, pulsante) = match self.domanda.as_ref()? {
            DomandaCestino::EliminaPerSempre { nome, .. } => (
                tascabile_touch::tf!("Eliminare per sempre «{}»?", nome_da_mostrare(nome)),
                t("Non si potrà più ripristinare.").to_string(),
                ELIMINA_PER_SEMPRE,
            ),
            DomandaCestino::Svuota(id) if id.len() == 1 => {
                (t("Svuotare il cestino?").to_string(), t("1 elemento se ne va per sempre.").to_string(), SVUOTA_PULSANTE)
            }
            DomandaCestino::Svuota(id) => {
                (t("Svuotare il cestino?").to_string(), tascabile_touch::tf!("{} elementi se ne vanno per sempre.", id.len()), SVUOTA_PULSANTE)
            }
        };
        let risposta = Dialogo::new(egui::Id::new("domanda_cestino"), &titolo)
            .testo(&testo)
            .pulsante(super::scegli_cartella::ANNULLA, Peso::Testo)
            .pulsante(pulsante, Peso::Principale)
            .mostra(ctx)?;
        self.risposta(risposta == RispostaDialogo::Pulsante(1))
    }
}
