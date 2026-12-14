//! Rinominare un file (7/11/2026, segnalazione dell'autore: «non c'è la possibilità di cambiare
//! nome ai file»). Dal menu ⋮ di un recente o di un file in una cartella, e dal menu dell'Editor
//! per il documento aperto: un foglio dal fondo col nome di adesso, senza l'estensione, e
//! «Fatto». Il nome cambia nella stessa cartella e l'estensione resta (`tascabile_files::rinomina`);
//! poi il recente, la cartella aperta e il documento aperto prendono il nome nuovo. Un documento
//! arrivato con «Apri con» appartiene all'app che l'ha mandato: non si rinomina, se ne salva una
//! copia.
//!
//! Lo stesso foglio serve a «Nuova cartella» della sezione «File» (piano del gestore dei file,
//! compito 14): il campo vuoto, «Crea», e la cartella nasce dentro quella aperta.
//!
//! Dalla 0.12.0 il foglio si apre col nome tutto scelto, e il nome si tocca: il cursore va dove
//! tocca il dito, un doppio tocco o una pressione lunga scelgono la parola e aprono Taglia, Copia,
//! Incolla e Tutto (segnalazione del 13/12: «non mi fa evidenziare il testo, se devo fare un copia
//! non me lo fa fare»). Lo fa `CampoTesto`, per tutti i campi dell'app.
//!
//! Nella diagnosi com'è andata, mai il nome.

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText, vec2};
use tascabile_files::ErroreRinomina;
use tascabile_platform::{TipoTastiera, diagnosi};
use tascabile_touch::tema::{self, Carattere};
use tascabile_touch::{CampoTesto, FoglioDalFondo, Peso, Pulsante};
use tascabile_word::salva::Origine;

use crate::fissa_data::{TimestampRinominato, rinomina_il_timestamp};
use crate::{Errore, Fuoco, TascabileApp, home};
use tascabile_touch::t;

/// Il titolo del foglio, la voce dei menu.
pub(crate) const RINOMINA: &str = home::RINOMINA;
/// Il titolo dei documenti aperti che si tocca per rinominarli (14/12/2026), per l'accessibilità
/// e le prove.
pub(crate) const RINOMINA_IL_DOCUMENTO: &str = "Rinomina il documento";
/// Il testo grigio del campo vuoto.
pub(crate) const NOME_NUOVO: &str = "Nome del file";
/// «Fatto» del foglio.
pub(crate) const FATTO: &str = "Fatto";
const SPIEGA: &str = "Il nome nuovo, nella stessa cartella. L'estensione resta quella di prima.";
/// Un documento arrivato con «Apri con».
pub(crate) const DA_ALTRA_APP: &str =
    "Questo documento è arrivato da un'altra app ed è suo: qui non si rinomina. Per dargli un nome tuo, salvane una copia.";
pub(crate) const NOME_PRESO: &str = "C'è già un file con questo nome in questa cartella.";
pub(crate) const NOME_VUOTO: &str = "Scrivi il nome nuovo.";
const NON_RINOMINATO: &str = "Non rinominato";
/// «Nuova cartella»: il testo del campo vuoto, la spiegazione, il pulsante, gli avvisi.
pub(crate) const NOME_CARTELLA: &str = "Nome della cartella";
const SPIEGA_CARTELLA: &str = "La cartella nuova nasce dentro quella aperta.";
pub(crate) const CREA: &str = "Crea";
pub(crate) const CARTELLA_PRESA: &str = "C'è già una cartella o un file con questo nome qui.";
const CARTELLA_NON_CREATA: &str = "Cartella non creata";

/// Che cosa fa il foglio: rinomina un file (o una cartella) o ne crea una nuova.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Scopo {
    Rinomina(PathBuf),
    /// La cartella nuova, dentro questa.
    NuovaCartella(PathBuf),
}

/// Il foglio del rinomina: il campo col nome e il file da rinominare.
pub(crate) struct StatoRinomina {
    pub(crate) foglio: FoglioDalFondo,
    pub(crate) campo: CampoTesto,
    scopo: Option<Scopo>,
    /// Il foglio è stato aperto: chiuso toccando fuori o con Indietro, il campo lascia la tastiera.
    aperto: bool,
}

impl Default for StatoRinomina {
    fn default() -> Self {
        StatoRinomina { foglio: FoglioDalFondo::new(egui::Id::new("foglio_rinomina")), campo: CampoTesto::new(), scopo: None, aperto: false }
    }
}

impl StatoRinomina {
    /// Il campo, se il foglio è aperto: riceve la tastiera prima degli altri.
    pub(crate) fn campo_mut(&mut self) -> Option<&mut CampoTesto> {
        self.foglio.aperto().then_some(&mut self.campo)
    }

    pub(crate) fn aperto(&self) -> bool {
        self.aperto
    }
}

impl TascabileApp {
    /// «Rinomina» toccato: per un file il foglio col nome di adesso; per un documento arrivato
    /// da un'altra app, l'avviso.
    pub(crate) fn apri_rinomina(&mut self, chiave: &str, nome: &str) {
        if home::e_uri(chiave) {
            diagnosi("rinomina: documento di un'altra app, non si rinomina");
            self.errore = Some(Errore { titolo: NON_RINOMINATO, testo: DA_ALTRA_APP.to_string() });
            return;
        }
        let percorso = PathBuf::from(chiave);
        let base = Path::new(nome).file_stem().or_else(|| percorso.file_stem()).map(|b| b.to_string_lossy().into_owned()).unwrap_or_default();
        // Il nome tutto scelto (0.12.0): scrivere lo sostituisce, un tocco mette il cursore, e con
        // un doppio tocco o una pressione lunga si copia.
        self.rinomina.campo = CampoTesto::new().con_testo_scelto(&base);
        self.rinomina.scopo = Some(Scopo::Rinomina(percorso));
        self.rinomina.foglio.apri();
        self.rinomina.aperto = true;
        diagnosi("rinomina: foglio aperto");
        self.fuoco_al_campo_rinomina();
    }

    /// «Nuova cartella» nella sezione «File»: il foglio col campo vuoto, che prende la tastiera.
    pub(crate) fn apri_nuova_cartella(&mut self, dentro: &Path) {
        self.rinomina.campo = CampoTesto::new();
        self.rinomina.scopo = Some(Scopo::NuovaCartella(dentro.to_path_buf()));
        self.rinomina.foglio.apri();
        self.rinomina.aperto = true;
        diagnosi("nuova cartella: foglio aperto");
        self.fuoco_al_campo_rinomina();
    }

    /// «Crea» (o Invio) nel foglio di «Nuova cartella»: la cartella nasce, la sezione si rilegge.
    /// Un nome vuoto o già preso lo dice e il foglio resta aperto.
    fn conferma_nuova_cartella(&mut self, dentro: &Path) {
        let nome = self.rinomina.campo.testo().to_string();
        match tascabile_files::nuova_cartella(dentro, &nome) {
            Ok(nuova) => {
                diagnosi("nuova cartella: fatta");
                // Android sa della cartella nuova, come dopo gli altri lavori (regola 4; revisione
                // del 12/12, D7).
                self.piattaforma.segnala_ad_android(std::slice::from_ref(&nuova));
                self.chiudi_rinomina();
                self.gestore.rinominato();
                let nome = nuova.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.avviso_breve.avvisa(tascabile_touch::tf!("Cartella creata: {}", nome));
            }
            Err(ErroreRinomina::Vuoto | ErroreRinomina::Uguale) => {
                diagnosi("nuova cartella: nome vuoto");
                self.avviso_breve.avvisa(NOME_VUOTO);
            }
            Err(ErroreRinomina::Esiste) => {
                diagnosi("nuova cartella: nome già preso");
                self.avviso_breve.avvisa(CARTELLA_PRESA);
            }
            Err(ErroreRinomina::Disco(k)) => {
                diagnosi(format!("nuova cartella: non fatta ({k:?})"));
                self.chiudi_rinomina();
                self.errore = Some(Errore {
                    titolo: CARTELLA_NON_CREATA,
                    testo: t("Non riesco a creare la cartella: forse qui non si può scrivere.").to_string(),
                });
            }
        }
    }

    /// «Rinomina» dal menu di un documento aperto, o il suo titolo toccato (14/12/2026: Editor,
    /// lettore dei PDF e delle scansioni, Slide, fogli di calcolo): il foglio col nome del suo
    /// file. Un documento nuovo, mai salvato, non ha ancora un file: lo dice; uno arrivato da
    /// un'altra app lo dice `apri_rinomina`. Un PDF che si sta salvando aspetta: il salvataggio
    /// scrive sul file col nome di adesso, e col nome nuovo il file vecchio tornerebbe.
    pub(crate) fn rinomina_documento_aperto(&mut self) {
        let Some((chiave, nome)) = self.file_dell_aperto() else { return };
        // Il campo di un modulo che si sta scrivendo va al motore prima, come per «Salvare le
        // modifiche?»: il foglio prende la tastiera, e il testo scritto non resta in sospeso.
        self.conferma_scrittura_pdf(true);
        if self.pdf.as_ref().is_some_and(|p| p.motore.scrive()) {
            diagnosi("rinomina: il pdf si sta salvando, si aspetta");
            self.avviso_breve.avvisa(crate::elimina::STA_SALVANDO);
            return;
        }
        match chiave {
            Some(chiave) => self.apri_rinomina(&chiave, &nome),
            None => {
                diagnosi("rinomina: documento mai salvato");
                self.avviso_breve.avvisa("Questo documento non è ancora un file: salvalo, e il nome sarà il tuo.");
            }
        }
    }

    /// Il campo del rinomina prende la tastiera, come quello dell'autore.
    pub(crate) fn fuoco_al_campo_rinomina(&mut self) {
        let dopo = self.versioni.versione();
        let st = self.rinomina.campo.prendi_fuoco(dopo);
        self.versioni.continua_dalla_versione(st.versione);
        self.fuoco = Fuoco::Campo;
        self.piattaforma.tipo_tastiera(TipoTastiera::Testo);
        self.piattaforma.set_ime_state(st.testo, st.sel.0, st.sel.1, st.versione);
        self.piattaforma.show_keyboard();
    }

    /// «Fatto» o Invio: il file prende il nome nuovo. Un nome vuoto o già preso lo dice e il
    /// foglio resta aperto, per correggerlo.
    pub(crate) fn conferma_rinomina(&mut self) {
        let vecchio = match self.rinomina.scopo.clone() {
            Some(Scopo::Rinomina(vecchio)) => vecchio,
            Some(Scopo::NuovaCartella(dentro)) => return self.conferma_nuova_cartella(&dentro),
            None => return,
        };
        // La cartella dell'app, o una sopra: dentro c'è il cestino, che rinominata resterebbe
        // orfano (revisione del 12/12, A1). Il menu non lo offre; qui il controllo vale per tutti.
        let protette = crate::gestore::lavori::cartelle_protette(&self.piattaforma.radice_archivio());
        if vecchio.is_dir() && tascabile_files::tocca_una_protetta(&vecchio, &protette) {
            diagnosi("rinomina: cartella col cestino, non si rinomina");
            self.chiudi_rinomina();
            self.errore = Some(Errore { titolo: NON_RINOMINATO, testo: t(crate::gestore::lavori::QUI_C_E_IL_CESTINO).to_string() });
            return;
        }
        let nome = self.rinomina.campo.testo().to_string();
        match tascabile_files::rinomina(&vecchio, &nome) {
            Ok(nuovo) => {
                diagnosi("rinomina: fatto");
                let timestamp = self.dopo_rinomina(&vecchio, &nuovo);
                // Android sa del nome vecchio e del nuovo (regola 4; revisione del 12/12, D7).
                self.piattaforma.segnala_ad_android(&[vecchio.clone(), nuovo.clone()]);
                self.chiudi_rinomina();
                let nome = nuovo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.avviso_breve.avvisa(match timestamp {
                    TimestampRinominato::Nessuno => tascabile_touch::tf!("Rinominato: {}", nome),
                    TimestampRinominato::Seguito => tascabile_touch::tf!("Rinominato: {}, col suo timestamp", nome),
                    TimestampRinominato::Rimasto => tascabile_touch::tf!("Rinominato: {}. Il suo timestamp è rimasto col nome di prima.", nome),
                });
            }
            Err(ErroreRinomina::Uguale) => {
                diagnosi("rinomina: nome uguale, niente da fare");
                self.chiudi_rinomina();
            }
            Err(ErroreRinomina::Vuoto) => {
                diagnosi("rinomina: nome vuoto");
                self.avviso_breve.avvisa(NOME_VUOTO);
            }
            Err(ErroreRinomina::Esiste) => {
                diagnosi("rinomina: nome già preso");
                self.avviso_breve.avvisa(NOME_PRESO);
            }
            Err(ErroreRinomina::Disco(k)) => {
                diagnosi(format!("rinomina: non fatto ({k:?})"));
                self.chiudi_rinomina();
                self.errore = Some(Errore {
                    titolo: NON_RINOMINATO,
                    testo: "Non riesco a cambiare il nome: forse il file è stato spostato, o in questa cartella non si può scrivere.".to_string(),
                });
            }
        }
    }

    /// Dopo il rinomina: il timestamp del file, che lo segue col nome nuovo, poi il recente e la
    /// cartella aperta (che rilegge i file, col `.ots` già al suo posto), e il documento aperto
    /// se è lui. Una cartella non ha timestamp: un «Nome.ots» accanto a lei è di un file, e resta
    /// dov'è (revisione del 12/12, B7). Com'è andata al timestamp.
    fn dopo_rinomina(&mut self, vecchio: &Path, nuovo: &Path) -> TimestampRinominato {
        let timestamp =
            if nuovo.is_file() { rinomina_il_timestamp(vecchio, nuovo, &self.piattaforma.radice_archivio()) } else { TimestampRinominato::Nessuno };
        match timestamp {
            TimestampRinominato::Nessuno => {}
            TimestampRinominato::Seguito => diagnosi("rinomina: anche il timestamp"),
            TimestampRinominato::Rimasto => diagnosi("rinomina: il timestamp è rimasto col nome di prima"),
        }
        let vecchia = vecchio.to_string_lossy().into_owned();
        self.home.rinominato(&vecchia, nuovo);
        self.gestore.rinominato();
        let nome = nuovo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(e) = self.editor_mut()
            && matches!(&e.origine, Origine::File(p) if p == vecchio)
        {
            e.origine = Origine::File(nuovo.to_path_buf());
            e.nome = nome.clone();
            diagnosi("rinomina: anche il documento aperto");
        }
        let nuova = nuovo.to_str().map(str::to_string);
        if let Some(p) = self.pdf.as_mut()
            && p.chiave.as_deref() == Some(vecchia.as_str())
        {
            p.chiave = nuova.clone();
            p.nome = nome.clone();
            diagnosi("rinomina: anche il PDF aperto");
        }
        // Dal 14/12/2026 si rinominano anche le Slide e i fogli di calcolo aperti, dal titolo.
        if let Some(s) = self.slide.as_mut()
            && s.chiave.as_deref() == Some(vecchia.as_str())
        {
            s.chiave = nuova.clone();
            s.cambia_nome(nome.clone());
            diagnosi("rinomina: anche le slide aperte");
        }
        if let Some(f) = self.foglio.as_mut()
            && f.chiave.as_deref() == Some(vecchia.as_str())
        {
            f.chiave = nuova.clone();
            f.nome = nome.clone();
            diagnosi("rinomina: anche il foglio di calcolo aperto");
        }
        timestamp
    }

    /// Chiude il foglio del rinomina; il campo lascia la tastiera.
    pub(crate) fn chiudi_rinomina(&mut self) {
        let campo = self.fuoco == Fuoco::Campo;
        self.fuoco_al_documento();
        self.rinomina.foglio.chiudi();
        self.rinomina.aperto = false;
        self.rinomina.scopo = None;
        if campo && self.piattaforma.keyboard_visible() {
            self.piattaforma.hide_keyboard();
        }
    }

    /// Il foglio del rinomina, sopra la schermata di adesso.
    pub(crate) fn mostra_rinomina(&mut self, ctx: &egui::Context) {
        if !self.rinomina.aperto {
            return;
        }
        let campo = &self.rinomina.campo;
        let (titolo, spiega, vuoto, pulsante) = match self.rinomina.scopo {
            Some(Scopo::NuovaCartella(_)) => (crate::gestore::NUOVA_CARTELLA, SPIEGA_CARTELLA, NOME_CARTELLA, CREA),
            _ => (RINOMINA, SPIEGA, NOME_NUOVO, FATTO),
        };
        let scelta = self
            .rinomina
            .foglio
            .mostra(ctx, titolo, |ui| {
                let ctx = ui.ctx().clone();
                let mut s = None;
                ui.label(RichText::new(t(spiega)).font(Carattere::Testo.font(&ctx, 15.0)).color(tema::matita()));
                ui.add_space(12.0);
                if ui.allocate_ui(vec2(ui.available_width(), tema::PULSANTE), |ui| campo.mostra(ui, vuoto).clicked()).inner {
                    s = Some(false);
                }
                ui.add_space(14.0);
                if ui.add(Pulsante::new(pulsante, Peso::Principale)).clicked() {
                    s = Some(true);
                }
                ui.add_space(8.0);
                s
            })
            .flatten();
        match scelta {
            Some(true) => self.conferma_rinomina(),
            Some(false) => self.fuoco_al_campo_rinomina(),
            None => {}
        }
        // Chiuso toccando fuori o con Indietro: il campo lascia la tastiera.
        if self.rinomina.aperto && !self.rinomina.foglio.aperto() {
            self.chiudi_rinomina();
        }
    }
}
