//! Il navigatore in modo «scegli dove» (piano del gestore dei file, compito 14): dopo «Sposta» o
//! «Copia» la sezione «File» mostra solo le cartelle, si entra e si risale come sempre, e in fondo
//! «Sposta qui» o «Copia qui» porta le voci scelte nella cartella sullo schermo. Una cartella non
//! si sceglie per metterla dentro se stessa, e uno spostamento non si sceglie dove le voci stanno
//! già: lì il pulsante è spento.
//!
//! Nella diagnosi solo misure, mai i nomi delle cartelle.

use std::io;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, Ui, Vec2, vec2};
use tascabile_files::{Chiave, Ordine, Voce, elenca, ordina};
use tascabile_platform::diagnosi;
use tascabile_touch::tema;
use tascabile_touch::{BarraAlta, Peso, Pulsante, Scheda, icone, t};

use crate::home::con_margini;

/// I pulsanti in fondo.
pub(crate) const SPOSTA_QUI: &str = "Sposta qui";
pub(crate) const COPIA_QUI: &str = "Copia qui";
pub(crate) const ANNULLA: &str = "Annulla";
/// Sotto il nome della cartella, nella barra alta.
const DOVE_SPOSTARE: &str = "Scegli dove spostare";
const DOVE_COPIARE: &str = "Scegli dove copiare";
const DOVE_ESTRARRE: &str = "Scegli dove estrarre";

/// Che cosa si fa nella cartella scelta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Modo {
    Sposta,
    Copia,
    /// «Estrai in…» di un archivio (compito 17): la voce è l'archivio.
    EstraiIn,
}

/// Com'è finita la scelta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Scelta {
    /// «Sposta qui» o «Copia qui»: la cartella.
    Qui(PathBuf),
    Annulla,
}

/// Il navigatore che sceglie una cartella: dove si è, le sottocartelle lette entrando.
pub(crate) struct ScegliDove {
    pub(crate) modo: Modo,
    /// Le voci da spostare o copiare.
    pub(crate) voci: Vec<PathBuf>,
    /// Sopra la radice (la memoria del telefono) non si sale.
    radice: PathBuf,
    cartella: PathBuf,
    sottocartelle: io::Result<Vec<Voce>>,
}

impl ScegliDove {
    /// Il navigatore per `voci`, aperto sulla cartella `da` (quella da cui si è partiti).
    pub(crate) fn nuovo(modo: Modo, voci: Vec<PathBuf>, da: PathBuf, radice: PathBuf) -> Self {
        let mut s = ScegliDove { modo, voci, radice, cartella: da.clone(), sottocartelle: Ok(Vec::new()) };
        s.entra(da);
        s
    }

    /// La cartella sullo schermo.
    #[cfg(test)]
    pub(crate) fn cartella(&self) -> &Path {
        &self.cartella
    }

    /// Entra in `cartella` e ne legge le sottocartelle.
    pub(crate) fn entra(&mut self, cartella: PathBuf) {
        let mut voci = elenca(&cartella).map(|v| v.into_iter().filter(|v| v.cartella).collect::<Vec<_>>());
        if let Ok(v) = voci.as_mut() {
            ordina(v, Ordine::per(Chiave::Nome));
            diagnosi(format!("scegli dove: {} cartelle", v.len()));
        }
        self.sottocartelle = voci;
        self.cartella = cartella;
    }

    /// Si può salire: solo dentro la radice.
    pub(crate) fn si_risale(&self) -> bool {
        self.cartella != self.radice && self.cartella.starts_with(&self.radice)
    }

    /// La cartella sopra, mai oltre la radice.
    pub(crate) fn su(&mut self) {
        if self.si_risale()
            && let Some(sopra) = self.cartella.parent().map(Path::to_path_buf)
        {
            self.entra(sopra);
        }
    }

    /// La cartella sullo schermo si può scegliere: non è una delle voci né sta dentro una di
    /// loro (una cartella non va dentro se stessa), e per uno spostamento non è quella dove le
    /// voci stanno già (non cambierebbe niente).
    pub(crate) fn si_sceglie(&self) -> bool {
        let vera = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let qui = vera(&self.cartella);
        let dentro_una_voce = self.voci.iter().any(|v| qui.starts_with(vera(v)));
        let gia_qui = self.modo == Modo::Sposta && self.voci.iter().all(|v| v.parent().is_some_and(|p| vera(p) == qui));
        !dentro_una_voce && !gia_qui
    }

    /// Disegna il navigatore: la barra alta col nome della cartella (`nome` lo dà come lo mostra la
    /// sezione), «..» e le sottocartelle, e in fondo «Annulla» e «Sposta qui» o «Copia qui».
    pub(crate) fn mostra(&mut self, ui: &mut Ui, nome: impl Fn(&Path) -> String) -> Option<Scelta> {
        let mut scelta = None;
        let (mut vai, mut su) = (None, false);
        let titolo = nome(&self.cartella);
        let sotto = t(match self.modo {
            Modo::Sposta => DOVE_SPOSTARE,
            Modo::Copia => DOVE_COPIARE,
            Modo::EstraiIn => DOVE_ESTRARRE,
        });
        let sopra = self.cartella.parent().map(&nome).unwrap_or_default();
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        if BarraAlta::nome_proprio(&titolo).indietro("Indietro").sottotitolo(sotto).mostra(ui).indietro {
            scelta = Some(Scelta::Annulla);
        }
        // I pulsanti in fondo, nella loro striscia; l'elenco scorre sopra.
        let striscia = tema::PULSANTE + 2.0 * 12.0;
        let alto = (ui.available_height() - striscia).max(tema::VOCE);
        ui.allocate_ui(vec2(ui.available_width(), alto), |ui| {
            ScrollArea::vertical()
                .id_salt(egui::Id::new("scegli dove").with(&self.cartella))
                .scroll_source(egui::scroll_area::ScrollSource::ALL)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.add_space(8.0);
                    con_margini(ui, tema::MARGINE, |ui| {
                        Scheda::new().show(ui, |ui| {
                            let cartelle: &[Voce] = self.sottocartelle.as_deref().unwrap_or(&[]);
                            if self.si_risale() {
                                let voce = tascabile_touch::Voce::new(tascabile_touch::Tipo::Cartella, "..").icona(icone::ARROW_UPWARD).sotto(&sopra);
                                su = voce.ultima(cartelle.is_empty() && self.sottocartelle.is_ok()).mostra(ui).aperta();
                            }
                            match &self.sottocartelle {
                                Err(e) => {
                                    let testo = tascabile_touch::tf!("Non riesco a leggere questa cartella ({}).", format!("{:?}", e.kind()));
                                    Frame::NONE.inner_margin(Margin::same(18)).show(ui, |ui| ui.colored_label(tema::rosso(), testo));
                                }
                                Ok(_) if cartelle.is_empty() => {
                                    Frame::NONE
                                        .inner_margin(Margin::same(18))
                                        .show(ui, |ui| ui.label(RichText::new(t("Nessuna cartella qui.")).color(tema::matita())));
                                }
                                Ok(_) => {
                                    for (i, v) in cartelle.iter().enumerate() {
                                        let voce = tascabile_touch::Voce::nome_proprio(tascabile_touch::Tipo::Cartella, &v.nome)
                                            .ultima(i + 1 == cartelle.len());
                                        if voce.mostra(ui).aperta() {
                                            vai = Some(v.percorso.clone());
                                        }
                                    }
                                }
                            }
                        });
                    });
                    ui.add_space(12.0);
                });
        });
        let qui = match self.modo {
            Modo::Sposta => SPOSTA_QUI,
            Modo::Copia => COPIA_QUI,
            Modo::EstraiIn => super::archivio::ESTRAI_QUI,
        };
        let si_sceglie = self.si_sceglie();
        con_margini(ui, tema::MARGINE_LARGO, |ui| {
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), tema::PULSANTE), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = tema::SPAZIO;
                if ui.add(Pulsante::new(qui, Peso::Principale).spento(!si_sceglie)).clicked() && si_sceglie {
                    scelta = Some(Scelta::Qui(self.cartella.clone()));
                }
                if ui.add(Pulsante::new(ANNULLA, Peso::Testo)).clicked() {
                    scelta = Some(Scelta::Annulla);
                }
            });
        });
        if let Some(p) = vai {
            self.entra(p);
        } else if su {
            self.su();
        }
        scelta
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::prova::cartella_di_prova;

    /// Piano del gestore dei file, compito 14: «Sposta qui» e «Copia qui» non si danno sulla
    /// cartella che si sposta o si copia, né dentro di lei; uno spostamento nemmeno dove la voce
    /// sta già. Altrove sì.
    #[test]
    fn scegli_dove_non_lascia_scegliere_la_cartella_stessa() {
        let d = cartella_di_prova("scegli-dove");
        let radice = d.join("radice");
        for c in ["Download/Lavoro/Sotto", "Documents"] {
            std::fs::create_dir_all(radice.join(c)).unwrap();
        }
        let lavoro = radice.join("Download/Lavoro");
        tascabile_platform::ascolta_diagnosi();
        let mut s = ScegliDove::nuovo(Modo::Sposta, vec![lavoro.clone()], radice.join("Download"), radice.clone());
        let nomi = |s: &ScegliDove| s.sottocartelle.as_ref().unwrap().iter().map(|v| v.nome.clone()).collect::<Vec<_>>();
        assert_eq!(nomi(&s), ["Lavoro"]);
        // Dove sta già: uno spostamento non cambierebbe niente.
        assert!(!s.si_sceglie());
        s.entra(lavoro.clone());
        assert!(!s.si_sceglie(), "la cartella stessa");
        s.entra(lavoro.join("Sotto"));
        assert!(!s.si_sceglie(), "dentro la cartella stessa");
        s.entra(radice.join("Documents"));
        assert!(s.si_sceglie());
        s.su();
        assert_eq!(s.cartella(), radice.as_path());
        assert!(!s.si_risale());
        s.su();
        assert_eq!(s.cartella(), radice.as_path(), "sopra la radice non si sale");
        assert!(s.si_sceglie());
        // Una copia dove sta già si può («Lavoro (2)»), dentro se stessa no.
        let mut c = ScegliDove::nuovo(Modo::Copia, vec![lavoro.clone()], radice.join("Download"), radice.clone());
        assert!(c.si_sceglie());
        c.entra(lavoro.join("Sotto"));
        assert!(!c.si_sceglie());
        // Nella diagnosi i conteggi, mai i nomi.
        let d = tascabile_platform::righe_ascoltate();
        assert!(d.contains("scegli dove: 1 cartelle\n"), "{d}");
        assert!(!d.contains("Lavoro"), "{d}");
    }
}
