//! «Guarda dentro» un archivio ed estrarlo (piano del gestore dei file, compito 17). Un tocco su
//! un archivio (zip, tar, gz, tar.gz) nella sezione «File» lo legge sul thread dei lavori (un
//! tar.gz va decompresso tutto anche solo per guardarlo) e mostra le voci, con la misura in
//! tutto; in fondo «Estrai qui» e «Estrai in…». Se una voce ha la password, la si chiede quando
//! si estrae, in un campo segreto che si svuota quando l'app si blocca, come gli altri (audit del
//! 27/11, A5). Dopo l'estrazione si apre la cartella nuova; le voci saltate si dicono, quante e
//! perché.
//!
//! I nomi delle voci arrivano da fuori e possono essere fatti apposta: qui si mostrano soltanto
//! (accorciati se lunghi), mai si usano per scrivere (lo fa la libreria, con `nome_sicuro`). Nella
//! diagnosi solo conteggi e generi di errore, mai i nomi; la password mai, nemmeno quanto è lunga.

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText, ScrollArea, Ui, Vec2, vec2};
use tascabile_files::archivi::{ErroreArchivio, Saltata, VoceArchivio};
use tascabile_files::tipo_da_nome;
use tascabile_platform::{TipoTastiera, diagnosi};
use tascabile_touch::tema::{self, Carattere};
use tascabile_touch::{BarraAlta, CampoTesto, Dialogo, Peso, Pulsante, RispostaDialogo, Scheda, icone, t};

use super::lavori::{Lavoro, Segreto};
use crate::home::{con_margini, misura, tipo_della_voce};
use crate::{Fuoco, TascabileApp};

/// I pulsanti in fondo a «Guarda dentro», e la voce del menu.
pub(crate) const ESTRAI_QUI: &str = "Estrai qui";
pub(crate) const ESTRAI_IN: &str = "Estrai in…";
pub(crate) const GUARDA_DENTRO: &str = "Guarda dentro";
/// Il dialogo della password.
pub(crate) const CON_PASSWORD: &str = "Archivio con password";
pub(crate) const ESTRAI: &str = "Estrai";
const VUOTO_PASSWORD: &str = "Password";
pub(crate) const PASSWORD_SBAGLIATA: &str = "Password sbagliata: riprova.";
/// I titoli dei dialoghi degli errori.
pub(crate) const NON_SI_APRE: &str = "L'archivio non si apre";
pub(crate) const NON_ESTRATTO: &str = "Archivio non estratto";

/// La frase di un errore di un archivio, da mostrare (in tre lingue: la traduce `t`).
pub(crate) fn frase_dell_errore(e: ErroreArchivio) -> &'static str {
    match e {
        ErroreArchivio::NonValido => "Questo file non è un archivio che so aprire.",
        ErroreArchivio::Incoerente => "Questo archivio è costruito in modo ambiguo: per sicurezza non lo apro.",
        ErroreArchivio::Rovinato => "Questo archivio è rovinato: una parte non si legge.",
        ErroreArchivio::Cifrato => "Questo archivio si apre con una password.",
        ErroreArchivio::PasswordSbagliata => "La password non è quella giusta.",
        ErroreArchivio::CompressioneIgnota => "Questo archivio usa una compressione che questa versione non conosce.",
        ErroreArchivio::TroppeVoci => "Questo archivio ha troppi file per aprirlo qui.",
        ErroreArchivio::TroppoGrande => "Estratto, questo archivio supererebbe il massimo che l'app scrive: non lo apro.",
        ErroreArchivio::Sospetto => "Questo archivio diventerebbe troppo grande una volta estratto: non lo apro.",
        ErroreArchivio::SpazioFinito => "Sul telefono non c'è abbastanza spazio.",
        ErroreArchivio::Annullato => "Annullato: non è rimasto niente a metà.",
        ErroreArchivio::FormatoNonGestito => "Questo formato non si apre ancora in questa versione.",
        ErroreArchivio::Io(_) => "Il telefono non è riuscito a leggere o a scrivere il file.",
    }
}

/// La frase di una voce non estratta, accanto al suo nome.
pub(crate) fn frase_della_saltata(s: Saltata) -> &'static str {
    match s {
        Saltata::NomePericoloso => "ha un nome che porterebbe fuori dalla cartella",
        Saltata::Collegamento => "è un collegamento: non si crea",
        Saltata::Speciale => "non è un file",
        Saltata::Doppione => "troppi file con lo stesso nome",
    }
}

/// Quanti caratteri al più si mostrano di un nome scritto in un archivio, fuori dagli elenchi
/// (che lo accorciano alla larghezza della riga): nel dialogo delle voci saltate.
const CARATTERI_DEL_NOME: usize = 120;

/// Il nome di una voce di un archivio come si mostra: arriva da fuori e può essere fatto apposta.
/// Dalla revisione del 12/12 (D3) la stessa pulizia vale per i nomi dei file veri nelle domande,
/// in «Vedi», nei Dettagli e nel cestino.
/// I caratteri di controllo (un a capo farebbe saltare la riga) e quelli che girano il verso del
/// testo (con loro «exe.pdf» si legge al contrario) diventano «_»; oltre [`CARATTERI_DEL_NOME`]
/// caratteri si taglia con «…». Solo per lo schermo: per scrivere usa i nomi la libreria.
pub(crate) fn nome_da_mostrare(nome: &str) -> String {
    let mut fuori: String = nome
        .chars()
        .take(CARATTERI_DEL_NOME)
        .map(|c| if c.is_control() || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}') { '_' } else { c })
        .collect();
    if nome.chars().nth(CARATTERI_DEL_NOME).is_some() {
        fuori.push('…');
    }
    fuori
}

/// Lo schermo di «Guarda dentro»: l'archivio e le sue voci.
pub(crate) struct VistaArchivio {
    pub(crate) percorso: PathBuf,
    nome: String,
    voci: Vec<VoceArchivio>,
    /// I nomi delle voci come si mostrano (`nome_da_mostrare`).
    nomi: Vec<String>,
    /// I byte di tutte le voci che li dicono.
    totale: u64,
    cifrate: bool,
}

/// Che cosa si è toccato in «Guarda dentro».
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SceltaArchivio {
    Chiudi,
    EstraiQui,
    EstraiIn,
}

impl VistaArchivio {
    /// Lo schermo di `percorso`, con le voci lette dal lavoro.
    pub(crate) fn nuova(percorso: PathBuf, voci: Vec<VoceArchivio>) -> VistaArchivio {
        let nome = percorso.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let totale = voci.iter().filter_map(|v| v.byte).fold(0u64, u64::saturating_add);
        let cifrate = voci.iter().any(|v| v.cifrata);
        let nomi = voci.iter().map(|v| nome_da_mostrare(&v.nome)).collect();
        VistaArchivio { percorso, nome, voci, nomi, totale, cifrate }
    }

    #[cfg(test)]
    pub(crate) fn voci(&self) -> &[VoceArchivio] {
        &self.voci
    }

    /// Disegna lo schermo: la barra alta col nome, quante voci e quanto pesano; se qualcuna ha la
    /// password, un avviso; l'elenco (solo le righe che si vedono: possono essere centomila); in
    /// fondo «Estrai in…» ed «Estrai qui».
    pub(crate) fn mostra(&self, ui: &mut Ui) -> Option<SceltaArchivio> {
        let mut scelta = None;
        let sotto = match self.voci.len() {
            1 => format!("{} · {}", t("1 voce"), misura(self.totale)),
            n => format!("{} · {}", tascabile_touch::tf!("{} voci", n), misura(self.totale)),
        };
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        if BarraAlta::nome_proprio(&self.nome).indietro("Indietro").sottotitolo(&sotto).mostra(ui).indietro {
            scelta = Some(SceltaArchivio::Chiudi);
        }
        if self.cifrate {
            ui.add_space(8.0);
            con_margini(ui, tema::MARGINE_LARGO, |ui| {
                let testo = t("Alcuni file hanno la password: te la chiedo quando estrai.");
                ui.add(egui::Label::new(RichText::new(testo).font(Carattere::Testo.font(ui.ctx(), 14.0)).color(tema::matita())).wrap());
            });
        }
        let striscia = tema::PULSANTE + 2.0 * 12.0;
        let alto = (ui.available_height() - striscia).max(tema::VOCE);
        ui.allocate_ui(vec2(ui.available_width(), alto), |ui| {
            ui.add_space(8.0);
            con_margini(ui, tema::MARGINE, |ui| {
                Scheda::new().show(ui, |ui| {
                    let n = self.voci.len();
                    ScrollArea::vertical()
                        .id_salt(egui::Id::new("guarda dentro").with(&self.percorso))
                        .scroll_source(egui::scroll_area::ScrollSource::ALL)
                        .auto_shrink([false, true])
                        .show_rows(ui, tema::VOCE, n, |ui, righe| {
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            for i in righe {
                                let v = &self.voci[i];
                                let (tipo, icona, dove) = if v.collegamento {
                                    (tascabile_touch::Tipo::Altro, icone::LINK, t("Collegamento: non si estrae").to_string())
                                } else if v.cartella {
                                    (tascabile_touch::Tipo::Cartella, icone::FOLDER, t("Cartella").to_string())
                                } else {
                                    let tipo = tipo_della_voce(tipo_da_nome(&v.nome));
                                    let dove = v.byte.map_or_else(|| t("Misura non detta").to_string(), misura);
                                    (tipo, if v.cifrata { icone::LOCK } else { tipo.icona() }, dove)
                                };
                                let icona_dove = if v.cifrata { icone::KEY } else { icone::INFO };
                                tascabile_touch::Voce::nome_proprio(tipo, &self.nomi[i])
                                    .icona(icona)
                                    .dove(icona_dove, &dove)
                                    .ultima(i + 1 == n)
                                    .mostra(ui);
                            }
                        });
                });
            });
        });
        // I pulsanti stanno in fondo, anche con poche voci.
        let resta = ui.available_height() - striscia;
        if resta > 0.0 {
            ui.add_space(resta);
        }
        con_margini(ui, tema::MARGINE_LARGO, |ui| {
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), tema::PULSANTE), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = tema::SPAZIO;
                if ui.add(Pulsante::new(ESTRAI_QUI, Peso::Principale)).clicked() {
                    scelta = Some(SceltaArchivio::EstraiQui);
                }
                if ui.add(Pulsante::new(ESTRAI_IN, Peso::Testo)).clicked() {
                    scelta = Some(SceltaArchivio::EstraiIn);
                }
            });
        });
        scelta
    }
}

/// La password chiesta per estrarre un archivio: dove, il campo segreto e se l'ultima era
/// sbagliata. Sta solo nel campo finché non si tocca «Estrai»; poi va al lavoro, che la azzera.
pub(crate) struct PasswordArchivio {
    archivio: PathBuf,
    dove: PathBuf,
    pub(crate) campo: CampoTesto,
    visibile: bool,
    sbagliata: bool,
}

impl TascabileApp {
    /// Estrae l'archivio nella cartella `dove`, sul thread dei lavori, senza password.
    pub(crate) fn estrai_archivio(&mut self, archivio: PathBuf, dove: PathBuf) {
        self.avvia_lavoro(Lavoro::Estrai { archivio, dove, password: None });
    }

    /// L'archivio chiede la password (o quella data era sbagliata): il dialogo col campo segreto,
    /// che prende la tastiera delle password.
    pub(crate) fn chiedi_la_password_dell_archivio(&mut self, archivio: &Path, dove: &Path, sbagliata: bool) {
        diagnosi(if sbagliata { "archivio: password sbagliata, si richiede" } else { "archivio: chiesta la password" });
        self.password_archivio = Some(PasswordArchivio {
            archivio: archivio.to_path_buf(),
            dove: dove.to_path_buf(),
            campo: CampoTesto::segreto(),
            visibile: false,
            sbagliata,
        });
        self.fuoco_alla_password_dell_archivio();
    }

    /// Il campo della password prende la tastiera (quella delle password).
    fn fuoco_alla_password_dell_archivio(&mut self) {
        let dopo = self.versioni.versione();
        let Some(p) = self.password_archivio.as_mut() else { return };
        let st = p.campo.prendi_fuoco(dopo);
        self.versioni.continua_dalla_versione(st.versione);
        self.fuoco = Fuoco::Campo;
        self.piattaforma.tipo_tastiera(TipoTastiera::Password);
        self.piattaforma.set_ime_state(st.testo, st.sel.0, st.sel.1, st.versione);
        self.piattaforma.show_keyboard();
    }

    /// Il campo si svuota, e con lui il testo che la tastiera tiene.
    fn svuota_la_password_dell_archivio(&mut self) {
        let Some(st) = self.password_archivio.as_mut().and_then(|p| p.campo.svuota()) else { return };
        self.versioni.continua_dalla_versione(st.versione);
        self.piattaforma.set_ime_state(st.testo, st.sel.0, st.sel.1, st.versione);
    }

    /// «Estrai» (o Invio) nel dialogo: la password va al lavoro, il campo si svuota.
    pub(crate) fn estrai_con_la_password(&mut self) {
        let Some(p) = self.password_archivio.as_ref() else { return };
        if p.campo.testo().is_empty() {
            return;
        }
        let password = Segreto::nuovo(p.campo.testo().as_bytes().to_vec());
        self.svuota_la_password_dell_archivio();
        self.chiudi_la_password_dell_archivio();
        let Some(p) = self.password_archivio.take() else { return };
        diagnosi("archivio: password data, si estrae");
        self.avvia_lavoro(Lavoro::Estrai { archivio: p.archivio, dove: p.dove, password: Some(password) });
    }

    /// Il campo lascia la tastiera.
    fn chiudi_la_password_dell_archivio(&mut self) {
        let campo = self.fuoco == Fuoco::Campo;
        self.fuoco_al_documento();
        if campo && self.piattaforma.keyboard_visible() {
            self.piattaforma.hide_keyboard();
        }
    }

    /// Annulla, Indietro o il blocco dell'app: il campo si svuota e il dialogo si chiude.
    pub(crate) fn annulla_la_password_dell_archivio(&mut self) {
        if self.password_archivio.is_none() {
            return;
        }
        self.svuota_la_password_dell_archivio();
        self.chiudi_la_password_dell_archivio();
        self.password_archivio = None;
        diagnosi("archivio: password non data");
    }

    /// Il dialogo della password: il nome, il campo coi punti e l'occhio, «Password sbagliata» se
    /// l'ultima non andava, Annulla ed Estrai. Un tocco fuori non lo chiude.
    pub(crate) fn mostra_password_archivio(&mut self, ctx: &egui::Context) {
        let Some(p) = self.password_archivio.as_ref() else { return };
        let nome = p.archivio.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // Il nome del file vero, pulito come quelli delle voci (revisione del 12/12, D3).
        let testo = tascabile_touch::tf!("«{}» si apre con una password.", nome_da_mostrare(&nome));
        let (risposta, tocchi) = Dialogo::new(egui::Id::new("password_archivio"), CON_PASSWORD)
            .testo(&testo)
            .pulsante(super::scegli_cartella::ANNULLA, Peso::Testo)
            .pulsante(ESTRAI, Peso::Principale)
            .mostra_con(ctx, |ui| {
                let r = p.campo.mostra_segreto(ui, VUOTO_PASSWORD, p.visibile);
                if p.sbagliata {
                    ui.add_space(8.0);
                    ui.label(RichText::new(t(PASSWORD_SBAGLIATA)).font(Carattere::Grassetto.font(ui.ctx(), 15.0)).color(tema::rosso()));
                }
                ui.add_space(12.0);
                (r.campo.clicked(), r.occhio)
            });
        let (campo, occhio) = tocchi.unwrap_or_default();
        if occhio && let Some(p) = self.password_archivio.as_mut() {
            p.visibile = !p.visibile;
        }
        if campo {
            self.fuoco_alla_password_dell_archivio();
        }
        match risposta {
            Some(RispostaDialogo::Pulsante(1)) => self.estrai_con_la_password(),
            Some(RispostaDialogo::Pulsante(_)) => self.annulla_la_password_dell_archivio(),
            Some(RispostaDialogo::Fuori) | None => {}
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    /// I nomi delle voci arrivano da fuori: niente a capo né caratteri che girano il verso del
    /// testo, e un nome lunghissimo si accorcia.
    #[test]
    fn i_nomi_delle_voci_si_mostrano_senza_trucchi() {
        assert_eq!(nome_da_mostrare("Referti/esame.pdf"), "Referti/esame.pdf");
        assert_eq!(nome_da_mostrare("prima\nseconda.txt"), "prima_seconda.txt");
        assert_eq!(nome_da_mostrare("Referto\u{202E}fdp.exe"), "Referto_fdp.exe");
        assert_eq!(nome_da_mostrare("a\u{2066}b\u{200F}c\u{7}"), "a_b_c_");
        let lungo = "è".repeat(500);
        let mostrato = nome_da_mostrare(&lungo);
        assert_eq!(mostrato.chars().count(), CARATTERI_DEL_NOME + 1);
        assert!(mostrato.ends_with('…'));
    }
}
