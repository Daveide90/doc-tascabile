//! La sezione «File» (piano del gestore dei file, compito 13, G1): le cartelle del telefono, con la
//! barra alta col percorso e il Cerca, le due viste («Con le cartelle», «Tutti i file»),
//! l'ordine, il filtro per tipo, la ricerca nella cartella e il menu di ogni file. È venuta via
//! dalla Home così com'era: la Home tiene recenti, «Nuovo», scansione e ricerca, e le sue
//! scorciatoie aprono qui la loro cartella. Fra le due sezioni si passa con la barra in basso.
//!
//! Dalla 0.12.0 (richiesta dell'autore del 13/12) la sezione mostra tutti i file, non solo quelli
//! che l'app apre: un file che Tascabile non apre (una foto, un video) va a un'altra app, in
//! sola lettura («Apri con un'altra app»). L'ordine ha quattro chiavi e due versi, e il filtro
//! lascia i file di un solo genere.
//!
//! Il disco si legge solo quando serve (entrando in una cartella, tornando nella sezione, quando
//! l'app ritrova il fuoco), mai a ogni frame. Nella diagnosi solo misure: mai nomi di file o di
//! cartelle, né quello che si cerca, che possono essere personali.

pub(crate) mod archivio;
pub(crate) mod cestino;
pub(crate) mod lavori;
pub(crate) mod scegli_cartella;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use eframe::egui::{self, Frame, Margin, Rect, RichText, ScrollArea, Ui, Vec2};
use tascabile_files::{
    Chiave, ContoFile, GIORNI_NEL_CESTINO, Genere, Ordine, Recente, Scorciatoia, Tipo, Voce, elenca, elenca_tutto, genere_da_nome, nome_contiene,
    ordina_con, scorciatoie, tipo_da_nome,
};
use tascabile_platform::diagnosi;
use tascabile_touch::tema::{self, Carattere};
use tascabile_touch::{
    BarraAlta, BarraContesto, CampoTesto, Chip, Dialogo, FoglioDalFondo, Menu, Peso, PulsanteIcona, RispostaDialogo, SceltaMenu, Scheda, icone, t,
};

use crate::home::{
    Azione, Contesto, RINOMINA, con_margini, e_uri, etichetta_menu_file, misura, nome_della_cartella, riquadro_accesso, secondi, si_apre,
    tipo_del_genere,
};
use crate::quando::{self, Locale};
use archivio::{SceltaArchivio, VistaArchivio};
use cestino::{CESTINO, VistaCestino};
use lavori::Lavoro;
use scegli_cartella::{Modo, ScegliDove, Scelta};

/// Il nome della sezione nella barra in basso, e il titolo della sezione senza l'accesso ai file.
pub const FILE: &str = "File";
/// La ricerca dentro una cartella aperta (richiesta dell'autore, 3/11: «metti un pulsante cerca»).
pub const CERCA_IN_CARTELLA: &str = "Cerca in questa cartella";
pub const CERCA_PULSANTE: &str = "Cerca";
/// Le due viste di una cartella (richiesta dell'autore, 3/11: «fai decidere se voler visualizzare le cartelle
/// con sotto cartelle oppure tutte insieme»).
pub const VISTA_CARTELLE: &str = "Con le cartelle";
pub const VISTA_TUTTI: &str = "Tutti i file";
/// Il file della vista scelta, nella cartella dell'app.
pub const FILE_VISTA: &str = "vista-cartelle";
/// L'ordine dei file di una cartella (richieste dell'autore del 10/11 e del 13/12: «ultimo
/// utilizzo (default), tipo ecc.»): le quattro chiavi, la voce che gira il verso, e il file dove
/// la scelta resta scritta, nella cartella dell'app. Il pulsante dice la chiave di adesso e apre
/// il menu con le altre.
pub const ORDINE_USO: &str = "Ultimo utilizzo";
pub const ORDINE_NOME: &str = "Nome";
pub const ORDINE_MISURA: &str = "Dimensione";
pub const ORDINE_GENERE: &str = "Tipo";
pub const INVERTI_ORDINE: &str = "Inverti l'ordine";
pub const FILE_ORDINE: &str = "ordine-file";
/// Il filtro per tipo di file (richiesta dell'autore del 13/12): il pulsante dice il genere di
/// adesso e apre il menu con gli altri. Senza filtro, tutti.
pub const FILTRO_TUTTI: &str = "Tutti i tipi";
/// «Apri con un'altra app»: la voce del menu, il titolo dell'elenco delle app, e gli avvisi.
pub const APRI_FUORI: &str = "Apri con un'altra app";
pub(crate) const NESSUNA_APP: &str = "Nessuna app sul telefono apre questo file.";
pub(crate) const NON_SI_INSTALLA: &str = "Le app non si installano da qui: usa il gestore dei file del telefono.";
pub(crate) const NON_SI_APRE_FUORI: &str = "Questo file non si può dare a un'altra app.";
/// I file al più nella vista «Tutti i file» e nella ricerca di una cartella.
const TUTTI_AL_MASSIMO: usize = 2000;
/// Mentre si leggono tutti i file di una cartella.
pub(crate) const CERCO_I_DOCUMENTI: &str = "Cerco i file…";

/// Il nome di una chiave dell'ordine, sul pulsante e nel menu.
pub(crate) fn nome_della_chiave(chiave: Chiave) -> &'static str {
    match chiave {
        Chiave::Uso => ORDINE_USO,
        Chiave::Nome => ORDINE_NOME,
        Chiave::Misura => ORDINE_MISURA,
        Chiave::Genere => ORDINE_GENERE,
    }
}

/// Le chiavi dell'ordine, come stanno nel menu.
const CHIAVI: [Chiave; 4] = [Chiave::Uso, Chiave::Nome, Chiave::Misura, Chiave::Genere];

/// Il nome di un genere nel filtro, al plurale; senza filtro «Tutti i tipi».
pub(crate) fn nome_del_filtro(filtro: Option<Genere>) -> &'static str {
    match filtro {
        None => FILTRO_TUTTI,
        Some(Genere::Documento) => "Documenti",
        Some(Genere::Pdf) => "PDF",
        Some(Genere::Foglio) => "Fogli",
        Some(Genere::Presentazione) => "Slide",
        Some(Genere::Immagine) => "Immagini",
        Some(Genere::Video) => "Video",
        Some(Genere::Audio) => "Audio",
        Some(Genere::Archivio) => "Archivi",
        Some(Genere::Altro) => "Altro",
    }
}

/// Mette `voci` nell'ordine scelto; per «Ultimo utilizzo» contano anche le aperture in Tascabile
/// (`aperti`: il percorso e quando, in secondi UTC, dai recenti).
fn metti_in_ordine(voci: &mut [Voce], ordine: Ordine, aperti: &HashMap<PathBuf, u64>) {
    ordina_con(voci, ordine, |p| aperti.get(p).map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(*s)));
}

/// La prima azione della barra della selezione (compito 16).
pub const SCEGLI_TUTTI: &str = "Scegli tutti";

/// Un'azione della barra della selezione, sulle voci scelte (compito 16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AzioneScelti {
    ScegliTutti,
    Sposta,
    Copia,
    Elimina,
    Condividi,
    Comprimi,
}

impl AzioneScelti {
    /// Le azioni, nell'ordine della barra, con l'icona e l'etichetta.
    const TUTTE: [(AzioneScelti, &'static str, &'static str); 6] = [
        (AzioneScelti::ScegliTutti, icone::SELECT_ALL, SCEGLI_TUTTI),
        (AzioneScelti::Sposta, icone::ARROW_RIGHT_ALT, "Sposta"),
        (AzioneScelti::Copia, icone::CONTENT_COPY, "Copia"),
        (AzioneScelti::Elimina, icone::DELETE, ELIMINA),
        (AzioneScelti::Condividi, icone::SHARE, "Condividi"),
        (AzioneScelti::Comprimi, icone::FOLDER_ZIP, "Comprimi"),
    ];
}

/// Che cosa si è fatto su una riga della cartella.
enum Tocco {
    Apri,
    /// Il pulsante del menu, col suo posto.
    Menu(Rect),
    /// La pressione lunga (col dito; sul PC il tasto destro): la selezione.
    Lunga,
}

/// Una riga di file o di cartella, se si vede (altrimenti solo il suo posto: una cartella con
/// mille file non si misura tutta a ogni frame): che cosa si è toccato.
fn riga(ui: &mut Ui, voce: tascabile_touch::Voce<'_>) -> Option<Tocco> {
    let posto = Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), tema::VOCE));
    if !ui.is_rect_visible(posto) {
        ui.allocate_space(posto.size());
        return None;
    }
    let r = voce.mostra(ui);
    if r.menu_toccato() {
        return r.menu.map(|m| Tocco::Menu(m.rect));
    }
    if r.response.secondary_clicked() {
        return Some(Tocco::Lunga);
    }
    r.aperta().then_some(Tocco::Apri)
}

/// Una riga che non si vede occupa solo il suo posto, senza costruire i suoi testi (data, misura,
/// etichetta del menu): vero se è così, e chi disegna passa alla riga dopo. Dalla 0.12.0 la
/// sezione mostra tutti i file, e in una cartella con migliaia di foto costruire quei testi per
/// ogni riga a ogni frame rallentava lo schermo (giro di audit 6 del 13/12). `riga` fa lo stesso
/// controllo, ma dopo che i testi sono già fatti.
fn salta_se_non_si_vede(ui: &mut Ui) -> bool {
    let posto = Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), tema::VOCE));
    if ui.is_rect_visible(posto) {
        return false;
    }
    ui.allocate_space(posto.size());
    true
}

/// I file di una cartella e delle sue sottocartelle, per la vista «Tutti i file» e per la ricerca:
/// con un filtro, quelli di quel genere, al più [`TUTTI_AL_MASSIMO`]. Senza filtro i file che
/// l'app tratta (documenti, PDF, slide, fogli, archivi) e tutti gli altri si contano a parte,
/// ognuno col suo tetto: dalla 0.12.0 si vedono anche foto e video, e in una memoria con migliaia
/// di foto recenti i documenti uscivano dal tetto, così la ricerca non li trovava più (giro di
/// audit 6 del 13/12). Legge il disco a lungo: va chiamata su un thread.
fn tutti_i_file(cartella: &Path, filtro: Option<Genere>) -> Vec<Voce> {
    match filtro {
        Some(genere) => elenca_tutto(cartella, TUTTI_AL_MASSIMO, |v| v.genere() == genere),
        None => {
            let suoi = |v: &Voce| si_apre(v.tipo) || v.tipo == Tipo::Archivio;
            let mut tutti = elenca_tutto(cartella, TUTTI_AL_MASSIMO, suoi);
            tutti.extend(elenca_tutto(cartella, TUTTI_AL_MASSIMO, |v| !suoi(v)));
            tutti
        }
    }
}

/// La voce in testa a una cartella che ne crea una dentro (compito 14).
pub const NUOVA_CARTELLA: &str = "Nuova cartella";
/// Il foglio coi dettagli di un file o di una cartella, e le sue righe.
pub(crate) const DETTAGLI: &str = "Dettagli";
const DETTAGLIO_NOME: &str = "Nome";
const DETTAGLIO_CARTELLA: &str = "Cartella";
const DETTAGLIO_MISURA: &str = "Misura";
const DETTAGLIO_MODIFICATO: &str = "Modificato";
const DETTAGLIO_TIPO: &str = "Tipo";
/// Il pulsante che conferma l'eliminazione (nel cestino).
pub(crate) const ELIMINA: &str = "Elimina";

/// L'etichetta del pulsante del menu di una cartella, per l'accessibilità e le prove.
pub fn etichetta_menu_cartella(nome: &str) -> String {
    tascabile_touch::tf!("Azioni della cartella: {}", nome)
}

/// Una voce del menu di un file o di una cartella della sezione (compito 14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VoceMenu {
    Apri,
    /// Il file a un'altra app, scelta dall'elenco di Android (0.12.0): per i file che Tascabile
    /// non apre è la prima voce.
    ApriFuori,
    /// Un archivio: le voci che ha dentro (compito 17).
    GuardaDentro,
    /// Un archivio: estratto in una cartella nuova accanto a lui.
    EstraiQui,
    Rinomina,
    Sposta,
    Copia,
    Duplica,
    Comprimi,
    Condividi,
    Dettagli,
    Elimina,
}

impl VoceMenu {
    /// L'icona e l'etichetta (italiana: il menu la traduce).
    fn icona_ed_etichetta(self) -> (&'static str, &'static str) {
        match self {
            VoceMenu::Apri => (icone::FILE_OPEN, "Apri"),
            VoceMenu::ApriFuori => (icone::OPEN_IN_NEW, APRI_FUORI),
            VoceMenu::GuardaDentro => (icone::VISIBILITY, archivio::GUARDA_DENTRO),
            VoceMenu::EstraiQui => (icone::FOLDER_OPEN, archivio::ESTRAI_QUI),
            VoceMenu::Rinomina => (icone::DRIVE_FILE_RENAME_OUTLINE, RINOMINA),
            VoceMenu::Sposta => (icone::ARROW_RIGHT_ALT, "Sposta"),
            VoceMenu::Copia => (icone::CONTENT_COPY, "Copia"),
            VoceMenu::Duplica => (icone::FILE_COPY, "Duplica"),
            VoceMenu::Comprimi => (icone::FOLDER_ZIP, "Comprimi"),
            VoceMenu::Condividi => (icone::SHARE, "Condividi"),
            VoceMenu::Dettagli => (icone::INFO, DETTAGLI),
            VoceMenu::Elimina => (icone::DELETE, ELIMINA),
        }
    }
}

/// Il menu aperto di un file o di una cartella: di chi è e dove si apre.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MenuFile {
    pub(crate) percorso: PathBuf,
    pub(crate) nome: String,
    pub(crate) cartella: bool,
    /// Un archivio (zip, tar, gz): «Guarda dentro» ed «Estrai qui» al posto di «Apri».
    pub(crate) archivio: bool,
    /// Una cartella che contiene il cestino dell'app (la cartella dell'app e quelle sopra):
    /// niente Rinomina, Sposta ed Elimina (revisione del 12/12, A1). Guardato una volta, quando il
    /// menu si apre.
    pub(crate) protetta: bool,
    /// L'angolo in alto a destra del pulsante del menu.
    angolo: egui::Pos2,
}

impl MenuFile {
    /// Il menu della voce `v`, aperto dal pulsante nel rettangolo `pulsante`; `protette` sono le
    /// cartelle che l'app non maneggia (il cestino).
    fn di(v: &Voce, pulsante: Rect, protette: &[PathBuf]) -> MenuFile {
        MenuFile {
            percorso: v.percorso.clone(),
            nome: v.nome.clone(),
            cartella: v.cartella,
            archivio: !v.cartella && v.tipo == Tipo::Archivio,
            protetta: v.cartella && tascabile_files::tocca_una_protetta(&v.percorso, protette),
            angolo: pulsante.right_top(),
        }
    }
}

/// Le voci del menu di un file o di una cartella. Il documento aperto adesso (`aperto`) non si
/// sposta e non si elimina (regola 5 del piano), e nemmeno la cartella che lo contiene: quelle due
/// voci non ci sono. Una cartella che contiene il cestino (`protetta`) non si rinomina, non si
/// sposta e non si elimina (revisione del 12/12, A1). Una cartella non si condivide (si
/// condividono i file). Un archivio si guarda dentro e si estrae, invece di aprirsi, e non si
/// comprime di nuovo (compito 17). Un file va anche a un'altra app («Apri con un'altra app»,
/// 0.12.0): per quelli che Tascabile non apre (una foto, un video) è la prima voce, e «Apri» non
/// c'è.
pub(crate) fn voci_del_menu(percorso: &Path, cartella: bool, archivio: bool, aperto: Option<&Path>, protetta: bool) -> Vec<VoceMenu> {
    let tocca_l_aperto = protetta || aperto.is_some_and(|a| a.starts_with(percorso));
    let si_apre_qui = cartella || percorso.file_name().is_some_and(|n| si_apre(tipo_da_nome(&n.to_string_lossy())));
    let mut voci = match (archivio, si_apre_qui) {
        (true, _) => vec![VoceMenu::GuardaDentro, VoceMenu::EstraiQui],
        (false, true) => vec![VoceMenu::Apri],
        (false, false) => Vec::new(),
    };
    if !cartella {
        voci.push(VoceMenu::ApriFuori);
    }
    if !protetta {
        voci.push(VoceMenu::Rinomina);
    }
    if !tocca_l_aperto {
        voci.push(VoceMenu::Sposta);
    }
    voci.extend([VoceMenu::Copia, VoceMenu::Duplica]);
    if !archivio {
        voci.push(VoceMenu::Comprimi);
    }
    if !cartella {
        voci.push(VoceMenu::Condividi);
    }
    voci.push(VoceMenu::Dettagli);
    if !tocca_l_aperto {
        voci.push(VoceMenu::Elimina);
    }
    voci
}

/// Il nome dell'archivio che «Comprimi» crea per una voce: il nome del file senza l'estensione,
/// quello della cartella così com'è (lo `.zip` lo mette la libreria).
fn nome_dell_archivio(percorso: &Path, cartella: bool) -> String {
    let nome = if cartella { percorso.file_name() } else { percorso.file_stem().or_else(|| percorso.file_name()) };
    nome.map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Una domanda prima di un'operazione che toglie qualcosa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Conferma {
    /// Nel cestino: le voci, e il nome se è una sola (la domanda lo dice). Se fra le voci c'è una
    /// cartella, quanti file ci sono in tutto e quanto pesano (revisione del 12/12, M3: una
    /// cartella con dentro solo file che la sezione non mostra sembrava vuota).
    Elimina { voci: Vec<PathBuf>, nome: Option<String>, conto: Option<ContoFile> },
}

/// Fin dove si contano i file prima di eliminare una cartella: il conto gira sul thread dello
/// schermo, e oltre la domanda dice che sono troppi per contarli tutti.
const FILE_DA_CONTARE: u64 = 10_000;

impl Conferma {
    /// La domanda prima di buttare `voci` nel cestino: col nome se è una, e col conto dei file
    /// se c'è una cartella.
    fn elimina(voci: Vec<PathBuf>, nome: Option<String>) -> Conferma {
        let conto = voci.iter().any(|v| v.is_dir()).then(|| tascabile_files::conta_i_file(&voci, FILE_DA_CONTARE));
        Conferma::Elimina { voci, nome, conto }
    }
}

/// La riga della domanda col conto dei file: «In tutto 300 file, 1,2 GB.».
fn frase_del_conto(conto: &ContoFile) -> String {
    match conto {
        // Fermato al tetto dei file o a quello delle cartelle: quelli contati sono un minimo.
        ContoFile { oltre: true, file, byte } => tascabile_touch::tf!("Almeno {} file, {}: sono troppi per contarli tutti.", file, misura(*byte)),
        ContoFile { file: 0, .. } => t("Dentro non ci sono file.").to_string(),
        ContoFile { file: 1, byte, .. } => tascabile_touch::tf!("In tutto 1 file, {}.", misura(*byte)),
        ContoFile { file, byte, .. } => tascabile_touch::tf!("In tutto {} file, {}.", file, misura(*byte)),
    }
}

/// Il nome del genere di un file per i dettagli.
fn nome_del_genere(genere: Genere, cartella: bool) -> &'static str {
    if cartella {
        return "Cartella";
    }
    match genere {
        Genere::Documento => "Documento",
        Genere::Pdf => "PDF",
        Genere::Presentazione => "Presentazione",
        Genere::Foglio => "Foglio di calcolo",
        Genere::Immagine => "Immagine",
        Genere::Video => "File video",
        Genere::Audio => "File audio",
        Genere::Archivio => "Archivio",
        Genere::Altro => "Altro",
    }
}

/// I dettagli di un file o di una cartella, letti quando si apre il foglio: le righe (etichetta,
/// valore) da mostrare. Il nome sta solo sullo schermo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Dettagli {
    pub(crate) righe: Vec<(&'static str, String)>,
}

impl Dettagli {
    /// I dettagli di `percorso`: nome, cartella (come la chiama la sezione), misura (per una
    /// cartella quante voci ha dentro), quando è stato modificato e il tipo.
    fn di(percorso: &Path, cartella: &str, adesso: u64) -> Dettagli {
        let meta = std::fs::symlink_metadata(percorso).ok();
        let e_cartella = meta.as_ref().is_some_and(|m| m.is_dir());
        let nome = percorso.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let tipo = t(nome_del_genere(genere_da_nome(&nome), e_cartella)).to_string();
        // Il nome e la cartella si mostrano puliti (revisione del 12/12, D3).
        let (nome, cartella) = (archivio::nome_da_mostrare(&nome), archivio::nome_da_mostrare(cartella));
        let misura = match &meta {
            Some(_) if e_cartella => match std::fs::read_dir(percorso).map(|d| d.count()) {
                Ok(1) => t("1 elemento").to_string(),
                Ok(n) => tascabile_touch::tf!("{} elementi", n),
                Err(_) => t("Non si legge").to_string(),
            },
            Some(m) => misura(m.len()),
            None => t("Non si legge").to_string(),
        };
        let modificato = meta
            .and_then(|m| m.modified().ok())
            .map(|q| quando::quando(&Locale::da_utc(secondi(q)), &Locale::da_utc(adesso)))
            .unwrap_or_else(|| "—".to_string());
        Dettagli {
            righe: vec![
                (DETTAGLIO_NOME, nome),
                (DETTAGLIO_CARTELLA, cartella),
                (DETTAGLIO_MISURA, misura),
                (DETTAGLIO_MODIFICATO, modificato),
                (DETTAGLIO_TIPO, tipo),
            ],
        }
    }
}

/// La cartella aperta, letta quando ci si è entrati.
struct Cartella {
    percorso: PathBuf,
    /// Il contenuto, oppure l'errore della lettura: mai un elenco a metà.
    voci: io::Result<Vec<Voce>>,
    /// Tutti i file anche delle sottocartelle, letti la prima volta che servono, su un thread
    /// (una cartella grande fermava lo schermo per secondi: revisione del 3/11).
    tutti: Option<Vec<Voce>>,
    in_lettura: Option<std::sync::mpsc::Receiver<Vec<Voce>>>,
}

/// La sezione «File»: la cartella aperta, la strada fatta per arrivarci, la vista, l'ordine e la
/// ricerca. Resta com'è quando si passa a «Inizio» e si ritrova tornando.
pub struct Gestore {
    /// Da dove partono le cartelle (sul telefono la memoria condivisa): sopra non si sale.
    radice: PathBuf,
    /// Le scorciatoie che esistono: danno il nome delle cartelle («Documents/Lavoro»).
    scorciatoie: Vec<Scorciatoia>,
    accesso: bool,
    cartella: Option<Cartella>,
    /// Le cartelle aperte prima di quella sullo schermo: la freccia indietro ci torna.
    storia: Vec<PathBuf>,
    /// Il campo della ricerca nella cartella: suo, non più quello della Home.
    ricerca: CampoTesto,
    /// Nella cartella aperta: tutti i file insieme invece delle sottocartelle, e la ricerca.
    tutti_insieme: bool,
    cerca_in_cartella: bool,
    file_vista: PathBuf,
    /// L'ordine dei file delle cartelle, e il file dove resta scritto.
    ordine: Ordine,
    file_ordine: PathBuf,
    /// Il genere dei soli file da mostrare (0.12.0); None: tutti. Resta finché l'app è aperta,
    /// non si scrive; una scorciatoia della Home lo toglie.
    filtro: Option<Genere>,
    /// Quando i file dei recenti sono stati aperti in Tascabile (secondi UTC), per l'ordine
    /// «Ultimo utilizzo»: li dà l'app prima di disegnare (`imposta_aperti`).
    aperti: HashMap<PathBuf, u64>,
    /// Il menu dell'ordine e quello del filtro, se sono aperti: dove sta il loro angolo.
    menu_ordine: Option<egui::Pos2>,
    menu_filtro: Option<egui::Pos2>,
    /// Il menu aperto di un file o di una cartella (compito 14).
    menu: Option<MenuFile>,
    /// Il navigatore «scegli dove» di Sposta e Copia: finché c'è, la sezione mostra lui.
    scegli: Option<ScegliDove>,
    /// La domanda prima di eliminare, se è aperta.
    conferma: Option<Conferma>,
    /// Il foglio dei dettagli, con quello che mostra.
    foglio_dettagli: FoglioDalFondo,
    dettagli: Option<Dettagli>,
    /// Il documento aperto adesso, dal contesto dell'ultimo disegno: non si sposta né si elimina.
    aperto: Option<PathBuf>,
    /// Adesso, in secondi UTC, dal contesto dell'ultimo disegno (per i dettagli).
    adesso: u64,
    /// Lo schermo del cestino (compito 15): finché c'è, la sezione mostra lui.
    cestino: Option<VistaCestino>,
    /// Quante voci ha il cestino, per la voce in fondo alle cartelle (None: non si legge).
    nel_cestino: Option<usize>,
    /// «Guarda dentro» un archivio (compito 17): finché c'è, la sezione mostra lui.
    archivio: Option<VistaArchivio>,
    /// La selezione di tanti file (compito 16): None fuori dalla selezione.
    scelti: Option<Vec<PathBuf>>,
    /// Le voci sullo schermo all'ultimo disegno, per «Scegli tutti».
    visibili: Vec<PathBuf>,
}

impl Gestore {
    /// La sezione con la vista e l'ordine scritti in `cartella_app`; le cartelle si leggono la
    /// prima volta che la sezione va sullo schermo.
    pub fn nuovo(radice: PathBuf, cartella_app: &Path, accesso: bool) -> Self {
        Self {
            radice,
            scorciatoie: Vec::new(),
            accesso,
            cartella: None,
            storia: Vec::new(),
            ricerca: CampoTesto::new(),
            tutti_insieme: std::fs::read_to_string(cartella_app.join(FILE_VISTA)).is_ok_and(|v| v.trim() == "tutti"),
            cerca_in_cartella: false,
            file_vista: cartella_app.join(FILE_VISTA),
            ordine: std::fs::read_to_string(cartella_app.join(FILE_ORDINE)).map(|t| Ordine::da_testo(&t)).unwrap_or_default(),
            file_ordine: cartella_app.join(FILE_ORDINE),
            filtro: None,
            aperti: HashMap::new(),
            menu_ordine: None,
            menu_filtro: None,
            menu: None,
            scegli: None,
            conferma: None,
            foglio_dettagli: FoglioDalFondo::new(egui::Id::new("foglio_dettagli")),
            dettagli: None,
            aperto: None,
            adesso: 0,
            cestino: None,
            nel_cestino: None,
            archivio: None,
            scelti: None,
            visibili: Vec::new(),
        }
    }

    /// L'accesso ai file appena ricontrollato: senza, la sezione chiede di darlo.
    pub fn imposta_accesso(&mut self, accesso: bool) {
        self.accesso = accesso;
    }

    /// Il campo della ricerca nella cartella, che riceve la tastiera quando ha il fuoco.
    pub fn ricerca_mut(&mut self) -> &mut CampoTesto {
        &mut self.ricerca
    }

    /// Rilegge dal disco le scorciatoie e, con l'accesso ai file, la cartella aperta (la prima
    /// volta la radice): tornando nella sezione o nell'app può essere cambiato qualcosa. Solo con
    /// la sezione sullo schermo. Rileggere non è entrare: la storia resta com'era.
    pub fn aggiorna(&mut self) {
        self.scorciatoie = scorciatoie(&self.radice);
        if !self.accesso {
            return;
        }
        self.cestino_cambiato();
        let percorso = self.cartella.as_ref().map_or_else(|| self.radice.clone(), |c| c.percorso.clone());
        self.leggi(percorso);
    }

    /// Una scorciatoia toccata nella Home: la sua cartella, con la strada fatta prima dimenticata
    /// (la freccia indietro torna alla Home, come quando le cartelle stavano lì).
    pub fn apri_dalla_scorciatoia(&mut self, percorso: PathBuf) {
        self.scorciatoie = scorciatoie(&self.radice);
        self.cestino_cambiato();
        self.storia.clear();
        self.chiudi_ricerca_in_cartella();
        // Chi arriva da una scorciatoia vuole vedere quella cartella, tutta.
        self.filtro = None;
        // Revisione del 12/12, M1: la selezione non segue la sezione in un'altra cartella.
        self.scelti = None;
        self.cartella = None;
        self.leggi(percorso);
    }

    /// Apre `percorso` nella sezione, leggendolo dal disco; quella di prima va nella storia, per
    /// la freccia indietro. La cartella di prima resta finché `leggi` non la cambia, così `leggi`
    /// vede che cambia e chiude la selezione (revisione del 12/12, M1: prima si toglieva qui, e
    /// la selezione restava accesa).
    pub fn entra(&mut self, percorso: PathBuf) {
        if let Some(c) = &self.cartella {
            self.storia.push(c.percorso.clone());
        }
        self.leggi(percorso);
    }

    /// Chiude la ricerca nella cartella e la svuota.
    fn chiudi_ricerca_in_cartella(&mut self) {
        if std::mem::take(&mut self.cerca_in_cartella) {
            let _ = self.ricerca.svuota();
        }
    }

    /// La vista delle cartelle: tutti i file insieme o le sottocartelle; resta per le volte dopo.
    fn scegli_vista(&mut self, tutti: bool) {
        if self.tutti_insieme == tutti {
            return;
        }
        self.tutti_insieme = tutti;
        diagnosi(format!("cartella: vista {}", if tutti { "tutti i file" } else { "con le cartelle" }));
        if let Err(e) = std::fs::write(&self.file_vista, if tutti { "tutti" } else { "cartelle" }) {
            diagnosi(format!("cartella: vista non salvata ({:?})", e.kind()));
        }
    }

    /// L'ordine dei file delle cartelle (la chiave e il verso); resta per le volte dopo. La
    /// cartella aperta si rimette in ordine subito, anche coi file delle sottocartelle.
    fn scegli_ordine(&mut self, ordine: Ordine) {
        if self.ordine == ordine {
            return;
        }
        self.ordine = ordine;
        diagnosi(format!("cartella: ordine per {}", ordine.testo()));
        if let Err(e) = std::fs::write(&self.file_ordine, ordine.testo()) {
            diagnosi(format!("cartella: ordine non salvato ({:?})", e.kind()));
        }
        self.rimetti_in_ordine();
    }

    /// La cartella aperta di nuovo nell'ordine scelto, senza rileggere il disco.
    fn rimetti_in_ordine(&mut self) {
        let (ordine, aperti) = (self.ordine, &self.aperti);
        if let Some(c) = self.cartella.as_mut() {
            if let Ok(voci) = c.voci.as_mut() {
                metti_in_ordine(voci, ordine, aperti);
            }
            if let Some(tutti) = c.tutti.as_mut() {
                metti_in_ordine(tutti, ordine, aperti);
            }
        }
    }

    /// Le aperture in Tascabile, dai recenti: servono all'ordine «Ultimo utilizzo». L'app le dà
    /// prima di disegnare la sezione; se sono cambiate (un documento appena aperto) e l'ordine è
    /// quello, la cartella si rimette in ordine. I documenti arrivati da un'altra app non sono
    /// file delle cartelle e non contano.
    pub fn imposta_aperti(&mut self, recenti: &[Recente]) {
        let nuovi: HashMap<PathBuf, u64> = recenti.iter().filter(|r| !e_uri(&r.chiave)).map(|r| (PathBuf::from(&r.chiave), r.aperto_alle)).collect();
        if nuovi == self.aperti {
            return;
        }
        self.aperti = nuovi;
        if self.ordine.chiave == Chiave::Uso {
            self.rimetti_in_ordine();
        }
    }

    /// Il filtro per genere: solo i file di quel genere, o tutti. I file delle sottocartelle si
    /// rileggono, perché il tetto di «Tutti i file» conta solo quelli che passano il filtro.
    fn scegli_filtro(&mut self, filtro: Option<Genere>) {
        if self.filtro == filtro {
            return;
        }
        self.filtro = filtro;
        diagnosi(format!("cartella: filtro {}", filtro.map_or_else(|| "tolto".to_string(), |g| format!("{g:?}"))));
        if let Some(c) = self.cartella.as_mut() {
            c.tutti = None;
            c.in_lettura = None;
        }
        // Una selezione fatta con un altro filtro toccherebbe file che non si vedono più.
        self.scelti = None;
    }

    /// Il filtro di adesso.
    #[cfg(test)]
    pub(crate) fn filtro(&self) -> Option<Genere> {
        self.filtro
    }

    /// L'ordine di adesso.
    #[cfg(test)]
    pub(crate) fn ordine(&self) -> Ordine {
        self.ordine
    }

    /// Legge `percorso` e lo mette sullo schermo, senza toccare la storia. Una selezione finisce
    /// se si cambia cartella (anche quando non se ne sa una di prima); rileggere la stessa la
    /// lascia com'è.
    fn leggi(&mut self, percorso: PathBuf) {
        if self.cartella.as_ref().is_none_or(|c| c.percorso != percorso) {
            self.scelti = None;
        }
        let mut voci = elenca(&percorso);
        if let Ok(v) = voci.as_mut() {
            metti_in_ordine(v, self.ordine, &self.aperti);
        }
        match &voci {
            Ok(v) => {
                let cartelle = v.iter().filter(|v| v.cartella).count();
                diagnosi(format!("cartella: {cartelle} cartelle e {} file", v.len() - cartelle));
            }
            Err(e) => diagnosi(format!("cartella: errore di lettura ({:?})", e.kind())),
        }
        self.cartella = Some(Cartella { percorso, voci, tutti: None, in_lettura: None });
    }

    /// Si può salire di una cartella: solo dentro la radice.
    pub fn si_risale(&self) -> bool {
        self.cartella.as_ref().is_some_and(|c| c.percorso != self.radice && c.percorso.starts_with(&self.radice))
    }

    /// «..»: la cartella che contiene quella aperta, mai sopra la radice.
    pub fn su(&mut self) {
        if !self.si_risale() {
            return;
        }
        if let Some(su) = self.cartella.as_ref().and_then(|c| c.percorso.parent()).map(Path::to_path_buf) {
            self.entra(su);
        }
    }

    /// La freccia indietro della cartella: la cartella di prima, se c'è. Falso se la strada è
    /// finita: si torna a «Inizio», e la sezione resta sulla cartella di adesso.
    pub fn indietro_cartella(&mut self) -> bool {
        self.chiudi_ricerca_in_cartella();
        match self.storia.pop() {
            Some(prima) => {
                self.leggi(prima);
                true
            }
            None => false,
        }
    }

    /// Indietro di Android sopra tutto: chiude il menu di un file, la domanda prima di eliminare
    /// o il foglio dei dettagli. Vero se ha chiuso qualcosa.
    pub fn chiudi_sopra(&mut self) -> bool {
        if self.cestino.as_mut().is_some_and(VistaCestino::chiudi_sopra) {
            return true;
        }
        if self.menu.take().is_some() || self.conferma.take().is_some() {
            return true;
        }
        if self.menu_ordine.take().is_some() || self.menu_filtro.take().is_some() {
            return true;
        }
        if self.foglio_dettagli.indietro() {
            self.dettagli = None;
            return true;
        }
        false
    }

    /// Si lascia la sezione (si passa a «Inizio» o si apre un documento): si chiude quello che
    /// sta sopra (menu, domanda, dettagli) e la selezione.
    pub fn lascia(&mut self) {
        if let Some(c) = self.cestino.as_mut() {
            c.chiudi_sopra();
        }
        self.menu = None;
        self.menu_ordine = None;
        self.menu_filtro = None;
        self.conferma = None;
        if self.foglio_dettagli.aperto() {
            self.foglio_dettagli.chiudi();
        }
        self.dettagli = None;
        if self.scelti.take().is_some() {
            diagnosi("selezione: chiusa lasciando la sezione");
        }
    }

    /// Indietro di Android, dopo la tastiera: il navigatore «scegli dove» (la scelta si annulla),
    /// la ricerca nella cartella, poi la cartella di prima. Falso se non c'era niente da chiudere:
    /// si torna a «Inizio».
    pub fn indietro(&mut self) -> bool {
        if self.scegli.take().is_some() {
            diagnosi("indietro: scegli dove annullato");
            return true;
        }
        if self.cestino.take().is_some() {
            diagnosi("indietro: cestino chiuso");
            return true;
        }
        if self.archivio.take().is_some() {
            diagnosi("indietro: archivio chiuso");
            return true;
        }
        if self.scelti.take().is_some() {
            diagnosi("indietro: selezione chiusa");
            return true;
        }
        if self.cerca_in_cartella {
            diagnosi("indietro: ricerca nella cartella chiusa");
            self.chiudi_ricerca_in_cartella();
            return true;
        }
        if self.indietro_cartella() {
            diagnosi("indietro: cartella di prima");
            return true;
        }
        false
    }

    /// Un file rinominato dall'app (7/11): la cartella aperta si rilegge.
    pub fn rinominato(&mut self) {
        if let Some(percorso) = self.cartella.as_ref().map(|c| c.percorso.clone()) {
            self.leggi(percorso);
        }
    }

    /// Una voce scelta nel menu di un file o di una cartella (compito 14). Quello che fa l'app
    /// (aprire, rinominare, un lavoro sui file) torna come azione, coi percorsi; quello che resta
    /// nella sezione (entrare in una cartella, «scegli dove», la domanda prima di eliminare, i
    /// dettagli) si apre qui. Nella diagnosi la voce, mai il nome.
    pub(crate) fn scegli_voce(&mut self, voce: VoceMenu, m: MenuFile) -> Option<Azione> {
        diagnosi(format!("cartella: menu, {:?} su {}", voce, if m.cartella { "una cartella" } else { "un file" }));
        let cartella = || m.percorso.parent().map(Path::to_path_buf).unwrap_or_else(|| self.radice.clone());
        match voce {
            VoceMenu::Apri if m.cartella => {
                self.chiudi_ricerca_in_cartella();
                self.entra(m.percorso);
                None
            }
            VoceMenu::Apri => Some(Azione::ApriFile { percorso: m.percorso, nome: m.nome }),
            VoceMenu::ApriFuori => Some(Azione::ApriFuori { percorso: m.percorso, scegli: true }),
            VoceMenu::GuardaDentro => Some(Azione::Lavoro(Lavoro::Elenca { archivio: m.percorso })),
            VoceMenu::EstraiQui => Some(Azione::Estrai { dove: cartella(), archivio: m.percorso }),
            VoceMenu::Rinomina => Some(Azione::Rinomina { chiave: m.percorso.to_string_lossy().into_owned(), nome: m.nome }),
            VoceMenu::Sposta | VoceMenu::Copia => {
                let modo = if voce == VoceMenu::Sposta { Modo::Sposta } else { Modo::Copia };
                let da = cartella();
                self.scegli = Some(ScegliDove::nuovo(modo, vec![m.percorso], da, self.radice.clone()));
                None
            }
            VoceMenu::Duplica => Some(Azione::Lavoro(Lavoro::Duplica { voce: m.percorso })),
            VoceMenu::Comprimi => {
                let nome = nome_dell_archivio(&m.percorso, m.cartella);
                Some(Azione::Lavoro(Lavoro::Comprimi { dove: cartella(), voci: vec![m.percorso], nome }))
            }
            VoceMenu::Condividi => Some(Azione::Lavoro(Lavoro::Condividi { voci: vec![m.percorso] })),
            VoceMenu::Dettagli => {
                let dove = self.nome_cartella(&cartella());
                self.dettagli = Some(Dettagli::di(&m.percorso, &dove, self.adesso));
                self.foglio_dettagli.apri();
                None
            }
            VoceMenu::Elimina => {
                self.conferma = Some(Conferma::elimina(vec![m.percorso], Some(m.nome)));
                None
            }
        }
    }

    /// La selezione: le voci scelte, se si sta scegliendo.
    #[cfg(test)]
    pub(crate) fn scelti(&self) -> Option<&[PathBuf]> {
        self.scelti.as_deref()
    }

    /// Una voce premuta a lungo, o toccata nella selezione: entra fra le scelte o ne esce. Senza
    /// più voci scelte la selezione finisce.
    pub(crate) fn cambia_scelta(&mut self, percorso: &Path) {
        let scelti = self.scelti.get_or_insert_with(Vec::new);
        match scelti.iter().position(|p| p == percorso) {
            Some(i) => {
                scelti.remove(i);
            }
            None => scelti.push(percorso.to_path_buf()),
        }
        let n = scelti.len();
        if n == 0 {
            self.scelti = None;
        }
        diagnosi(format!("selezione: {n} scelti"));
    }

    /// Un'azione della barra della selezione. Tranne «Scegli tutti», la selezione finisce: le
    /// voci passano a «scegli dove», alla domanda prima di eliminare o a un lavoro.
    pub(crate) fn azione_sulle_scelte(&mut self, a: AzioneScelti) -> Option<Azione> {
        if a == AzioneScelti::ScegliTutti {
            self.scelti = Some(self.visibili.clone()).filter(|v| !v.is_empty());
            diagnosi(format!("selezione: tutti, {}", self.visibili.len()));
            return None;
        }
        let voci = self.scelti.take()?;
        let cartella = self.cartella.as_ref().map_or_else(|| self.radice.clone(), |c| c.percorso.clone());
        diagnosi(format!("selezione: {a:?} su {} voci", voci.len()));
        match a {
            AzioneScelti::ScegliTutti => None,
            AzioneScelti::Sposta | AzioneScelti::Copia => {
                let modo = if a == AzioneScelti::Sposta { Modo::Sposta } else { Modo::Copia };
                self.scegli = Some(ScegliDove::nuovo(modo, voci, cartella, self.radice.clone()));
                None
            }
            AzioneScelti::Elimina => {
                let nome = (voci.len() == 1).then(|| voci[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                self.conferma = Some(Conferma::elimina(voci, nome));
                None
            }
            AzioneScelti::Condividi => Some(Azione::Lavoro(Lavoro::Condividi { voci })),
            AzioneScelti::Comprimi => {
                let nome = match voci.as_slice() {
                    [una] => nome_dell_archivio(una, una.is_dir()),
                    _ => cartella.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| t("Archivio").to_string()),
                };
                Some(Azione::Lavoro(Lavoro::Comprimi { voci, dove: cartella, nome }))
            }
        }
    }

    /// Com'è finito il navigatore «scegli dove»: con la cartella scelta, il lavoro che sposta o
    /// copia lì le voci.
    pub(crate) fn dopo_la_scelta(&mut self, scelta: Scelta) -> Option<Azione> {
        let s = self.scegli.take()?;
        match scelta {
            Scelta::Annulla => {
                diagnosi("scegli dove: annullato");
                None
            }
            Scelta::Qui(dentro) => match s.modo {
                Modo::Sposta => Some(Azione::Lavoro(Lavoro::Sposta { voci: s.voci, dentro })),
                Modo::Copia => Some(Azione::Lavoro(Lavoro::Copia { voci: s.voci, dentro })),
                Modo::EstraiIn => {
                    // Come per «Estrai qui»: «Guarda dentro», sotto «scegli dove», si chiude
                    // (revisione del 12/12, B4).
                    self.archivio = None;
                    s.voci.into_iter().next().map(|archivio| Azione::Estrai { archivio, dove: dentro })
                }
            },
        }
    }

    /// La risposta alla domanda prima di eliminare: sì, il lavoro che butta le voci nel cestino.
    pub(crate) fn risposta_alla_conferma(&mut self, si: bool) -> Option<Azione> {
        let conferma = self.conferma.take()?;
        if !si {
            diagnosi("cartella: eliminazione annullata");
            return None;
        }
        match conferma {
            Conferma::Elimina { voci, .. } => Some(Azione::Lavoro(Lavoro::Butta { voci })),
        }
    }

    #[cfg(test)]
    pub fn cartella_aperta(&self) -> Option<&Path> {
        self.cartella.as_ref().map(|c| c.percorso.as_path())
    }

    /// Il contenuto della cartella aperta (vuoto se non ce n'è una), o l'errore della lettura.
    #[cfg(test)]
    pub fn voci(&self) -> Result<&[Voce], &io::Error> {
        match &self.cartella {
            Some(c) => c.voci.as_deref(),
            None => Ok(&[]),
        }
    }

    /// Il cestino è cambiato (un file buttato, ripristinato, eliminato per sempre): si rileggono
    /// lo schermo del cestino, se è aperto, e quante voci ha.
    pub(crate) fn cestino_cambiato(&mut self) {
        if let Some(v) = self.cestino.as_mut() {
            v.rileggi(&self.radice);
        }
        self.nel_cestino = tascabile_files::Cestino::apri(&self.radice).ok().map(|c| c.voci().len());
    }

    /// «Guarda dentro»: le voci lette dal lavoro, sullo schermo al posto della cartella.
    pub(crate) fn mostra_archivio(&mut self, percorso: PathBuf, voci: Vec<tascabile_files::archivi::VoceArchivio>) {
        self.archivio = Some(VistaArchivio::nuova(percorso, voci));
    }

    /// Per le prove: «Guarda dentro» sullo schermo.
    #[cfg(test)]
    pub(crate) fn archivio_aperto(&self) -> Option<&VistaArchivio> {
        self.archivio.as_ref()
    }

    /// Un archivio estratto in `dove` (una cartella nuova, o un file per un `.gz`): «Guarda
    /// dentro» si chiude e si apre la cartella nuova (o si rilegge quella dove è nato il file).
    pub(crate) fn estratto(&mut self, dove: &Path) {
        self.archivio = None;
        if dove.is_dir() {
            self.chiudi_ricerca_in_cartella();
            self.entra(dove.to_path_buf());
        } else {
            self.rinominato();
        }
    }

    /// Apre lo schermo del cestino, letto adesso.
    pub(crate) fn apri_cestino(&mut self) {
        diagnosi("cestino: aperto");
        self.cestino = Some(VistaCestino::apri(&self.radice));
    }

    #[cfg(test)]
    pub(crate) fn nel_cestino(&self) -> Option<usize> {
        self.nel_cestino
    }

    #[cfg(test)]
    pub(crate) fn cestino_aperto(&self) -> Option<&VistaCestino> {
        self.cestino.as_ref()
    }

    /// Il nome di una cartella come lo mostra la sezione: dalla scorciatoia più vicina, dalla
    /// radice («Memoria del telefono»), o il percorso com'è.
    pub(crate) fn nome_cartella(&self, cartella: &Path) -> String {
        nome_della_cartella(&self.radice, &self.scorciatoie, cartella)
    }

    /// Disegna la sezione: la cartella aperta, o il riquadro che chiede l'accesso ai file.
    pub fn mostra(&mut self, ui: &mut Ui, c: &Contesto) -> Option<Azione> {
        let mut azione = None;
        if !self.accesso {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            BarraAlta::new(FILE).mostra(ui);
            riquadro_accesso(ui, &mut azione);
            return azione;
        }
        self.aperto = c.aperto.clone();
        self.adesso = c.adesso;
        // «Scegli dove»: al posto della cartella, finché non si sceglie o si annulla.
        if let Some(s) = self.scegli.as_mut() {
            let (radice, scorciatoie) = (&self.radice, &self.scorciatoie);
            if let Some(scelta) = s.mostra(ui, |p| nome_della_cartella(radice, scorciatoie, p)) {
                return self.dopo_la_scelta(scelta);
            }
            return None;
        }
        // «Guarda dentro» un archivio, al posto della cartella.
        if let Some(v) = self.archivio.as_ref() {
            let accanto = v.percorso.parent().map_or_else(|| self.radice.clone(), Path::to_path_buf);
            match v.mostra(ui) {
                Some(SceltaArchivio::Chiudi) => self.archivio = None,
                // Revisione del 12/12, B4: «Guarda dentro» si chiude subito, così un secondo tocco
                // non mette in fila un'altra estrazione dello stesso archivio.
                Some(SceltaArchivio::EstraiQui) => {
                    let archivio = v.percorso.clone();
                    self.archivio = None;
                    return Some(Azione::Estrai { archivio, dove: accanto });
                }
                Some(SceltaArchivio::EstraiIn) => {
                    self.scegli = Some(ScegliDove::nuovo(Modo::EstraiIn, vec![v.percorso.clone()], accanto, self.radice.clone()));
                }
                None => {}
            }
            return None;
        }
        // Il cestino, al posto della cartella, finché non si chiude.
        if let Some(v) = self.cestino.as_mut() {
            let (radice, scorciatoie) = (&self.radice, &self.scorciatoie);
            let (chiudi, lavoro) = v.mostra(ui, c.adesso, |p| nome_della_cartella(radice, scorciatoie, p));
            if chiudi {
                self.cestino = None;
            }
            return lavoro.map(Azione::Lavoro);
        }
        if self.cartella.is_none() {
            // Non dovrebbe succedere (`aggiorna` la legge prima): la radice, una volta.
            self.aggiorna();
        }
        let zona = ui.max_rect();
        self.mostra_cartella(ui, c, &mut azione);
        let ctx = ui.ctx().clone();
        // La barra della selezione, sopra il fondo della sezione.
        if self.scelti.is_some() {
            let fondo = Rect::from_min_max(egui::pos2(zona.left(), zona.bottom()), zona.max);
            let barra = AzioneScelti::TUTTE.iter().fold(BarraContesto::new(), |b, (_, icona, nome)| b.azione(icona, nome));
            if let Some(i) = barra.mostra_in_primo_piano(&ctx, egui::Id::new("barra_scelti"), fondo, zona)
                && let Some((a, _, _)) = AzioneScelti::TUTTE.get(i)
                && let Some(x) = self.azione_sulle_scelte(*a)
            {
                azione = Some(x);
            }
        }
        if let Some(a) = self.mostra_menu(&ctx) {
            azione = Some(a);
        }
        self.mostra_menu_ordine(&ctx);
        self.mostra_menu_filtro(&ctx);
        if let Some(a) = self.mostra_conferma(&ctx) {
            azione = Some(a);
        }
        self.mostra_dettagli(&ctx);
        azione
    }

    /// Il menu aperto di un file o di una cartella, con le voci di `voci_del_menu`. Si chiude con
    /// una scelta o con un tocco fuori.
    fn mostra_menu(&mut self, ctx: &egui::Context) -> Option<Azione> {
        let m = self.menu.clone()?;
        let voci = voci_del_menu(&m.percorso, m.cartella, m.archivio, self.aperto.as_deref(), m.protetta);
        let mut menu = Menu::new(egui::Id::new("menu_file"));
        for (i, v) in voci.iter().enumerate() {
            let (icona, etichetta) = v.icona_ed_etichetta();
            menu = match (i, v) {
                (0, _) => menu.primo(icona, etichetta),
                (_, VoceMenu::Dettagli) => menu.separatore().voce(icona, etichetta),
                _ => menu.voce(icona, etichetta),
            };
        }
        let scelta = menu.mostra(ctx, m.angolo)?;
        self.menu = None;
        match scelta {
            SceltaMenu::Voce(i) => self.scegli_voce(*voci.get(i)?, m),
            SceltaMenu::Fuori => None,
        }
    }

    /// Il menu dell'ordine, se è aperto: le quattro chiavi (quella di adesso in grassetto, col
    /// segno di spunta) e «Inverti l'ordine». Si chiude con una scelta o con un tocco fuori.
    fn mostra_menu_ordine(&mut self, ctx: &egui::Context) {
        let Some(angolo) = self.menu_ordine else { return };
        let ordine = self.ordine;
        let mut menu = Menu::new(egui::Id::new("menu_ordine"));
        for chiave in CHIAVI {
            let nome = nome_della_chiave(chiave);
            menu = if chiave == ordine.chiave { menu.primo(icone::CHECK, nome) } else { menu.voce(icone::SORT, nome) };
        }
        let verso = if ordine.inverso { icone::ARROW_DOWNWARD } else { icone::ARROW_UPWARD };
        let Some(scelta) = menu.separatore().voce(verso, INVERTI_ORDINE).mostra(ctx, angolo) else { return };
        self.menu_ordine = None;
        match scelta {
            SceltaMenu::Voce(i) => match CHIAVI.get(i) {
                // Una chiave nuova parte dal suo verso solito.
                Some(chiave) if *chiave != ordine.chiave => self.scegli_ordine(Ordine::per(*chiave)),
                Some(_) => {}
                None => self.scegli_ordine(Ordine { inverso: !ordine.inverso, ..ordine }),
            },
            SceltaMenu::Fuori => {}
        }
    }

    /// Il menu del filtro, se è aperto: «Tutti i tipi» e i generi, quello di adesso in grassetto.
    fn mostra_menu_filtro(&mut self, ctx: &egui::Context) {
        let Some(angolo) = self.menu_filtro else { return };
        let filtro = self.filtro;
        let scelte: Vec<Option<Genere>> = std::iter::once(None).chain(Genere::TUTTI.into_iter().map(Some)).collect();
        let mut menu = Menu::new(egui::Id::new("menu_filtro"));
        for f in &scelte {
            let icona = f.map_or(icone::APPS, |g| tipo_del_genere(g).icona());
            let nome = nome_del_filtro(*f);
            menu = if *f == filtro { menu.primo(icona, nome) } else { menu.voce(icona, nome) };
        }
        let Some(scelta) = menu.mostra(ctx, angolo) else { return };
        self.menu_filtro = None;
        if let SceltaMenu::Voce(i) = scelta
            && let Some(f) = scelte.get(i)
        {
            self.scegli_filtro(*f);
        }
    }

    /// La domanda prima di eliminare: «Eliminare «Verbale.docx»?» col nome, o quante voci; il
    /// cestino le tiene per 30 giorni. Un tocco fuori vale Annulla.
    fn mostra_conferma(&mut self, ctx: &egui::Context) -> Option<Azione> {
        let Conferma::Elimina { voci, nome, conto } = self.conferma.as_ref()?;
        // I nomi dei file veri come quelli delle voci di un archivio: senza a capo né caratteri
        // che girano il verso, accorciati se lunghi (revisione del 12/12, D3).
        let titolo = match nome {
            Some(nome) => tascabile_touch::tf!("Eliminare «{}»?", archivio::nome_da_mostrare(nome)),
            None => tascabile_touch::tf!("Eliminare {} elementi?", voci.len()),
        };
        let mut testo = if voci.len() == 1 {
            tascabile_touch::tf!("Va nel cestino di Tascabile: per {} giorni si può ripristinare.", GIORNI_NEL_CESTINO)
        } else {
            tascabile_touch::tf!("Vanno nel cestino di Tascabile: per {} giorni si possono ripristinare.", GIORNI_NEL_CESTINO)
        };
        if let Some(conto) = conto {
            testo = format!("{}\n{testo}", frase_del_conto(conto));
        }
        let risposta = Dialogo::new(egui::Id::new("conferma_elimina"), &titolo)
            .testo(&testo)
            .pulsante(scegli_cartella::ANNULLA, Peso::Testo)
            .pulsante(ELIMINA, Peso::Principale)
            .mostra(ctx)?;
        self.risposta_alla_conferma(risposta == RispostaDialogo::Pulsante(1))
    }

    /// Il foglio dei dettagli di un file o di una cartella: un'etichetta grigia e sotto il valore,
    /// riga per riga.
    fn mostra_dettagli(&mut self, ctx: &egui::Context) {
        let dettagli = &self.dettagli;
        self.foglio_dettagli.mostra(ctx, DETTAGLI, |ui| {
            let Some(d) = dettagli else { return };
            ui.spacing_mut().item_spacing.y = 2.0;
            for (etichetta, valore) in &d.righe {
                ui.label(RichText::new(t(etichetta)).font(Carattere::Testo.font(ui.ctx(), 13.0)).color(tema::matita()));
                ui.add(egui::Label::new(RichText::new(valore).font(Carattere::Testo.font(ui.ctx(), 16.0)).color(tema::inchiostro())).wrap());
                ui.add_space(10.0);
            }
        });
        if !self.foglio_dettagli.aperto() {
            self.dettagli = None;
        }
    }

    /// La schermata della cartella aperta: la barra alta col percorso e il Cerca; la ricerca, se è
    /// aperta; le due viste («Con le cartelle»: «..», le sottocartelle e i file; «Tutti i file»:
    /// anche quelli delle sottocartelle, i più recenti prima). Tutti i file, o quelli del genere
    /// scelto nel filtro.
    fn mostra_cartella(&mut self, ui: &mut Ui, c: &Contesto, azione: &mut Option<Azione>) {
        let (tutti_insieme, ordine, filtro) = (self.tutti_insieme, self.ordine, self.filtro);
        let passa = move |v: &Voce| filtro.is_none_or(|g| v.genere() == g);
        let cercato = if self.cerca_in_cartella { self.ricerca.testo().trim().to_string() } else { String::new() };
        // Tutti i file della cartella, letti la prima volta che servono (vista o ricerca), su un
        // thread; intanto «Cerco i documenti…».
        if (tutti_insieme || !cercato.is_empty())
            && let Some(c) = self.cartella.as_mut()
            && c.tutti.is_none()
        {
            match &c.in_lettura {
                None => {
                    let (manda, arriva) = std::sync::mpsc::channel();
                    let percorso = c.percorso.clone();
                    let lavoro = move || {
                        let _ = manda.send(tutti_i_file(&percorso, filtro));
                    };
                    if std::thread::Builder::new().name("cartella-tutti".into()).spawn(lavoro).is_err() {
                        let mut tutti = tutti_i_file(&c.percorso, filtro);
                        metti_in_ordine(&mut tutti, ordine, &self.aperti);
                        c.tutti = Some(tutti);
                    } else {
                        c.in_lettura = Some(arriva);
                    }
                }
                Some(arriva) => match arriva.try_recv() {
                    Ok(mut tutti) => {
                        diagnosi(format!("cartella: {} file con le sottocartelle", tutti.len()));
                        // Arrivano dal più recente: si mettono nell'ordine scelto.
                        metti_in_ordine(&mut tutti, ordine, &self.aperti);
                        c.tutti = Some(tutti);
                        c.in_lettura = None;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        c.tutti = Some(Vec::new());
                        c.in_lettura = None;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                },
            }
            if c.tutti.is_none() {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        let Some(cartella) = &self.cartella else { return };
        let oggi = Locale::da_utc(c.adesso);
        let titolo = self.nome_cartella(&cartella.percorso);
        let sotto = conteggio(&cartella.voci);
        let sopra = cartella.percorso.parent().map(|p| self.nome_cartella(p)).unwrap_or_default();
        let si_risale = self.si_risale();
        let protette = lavori::cartelle_protette(&self.radice);
        let (mut indietro, mut su, mut vai, mut vista, mut cerca) = (false, false, None, None, false);
        let (mut apri_ordine, mut apri_filtro): (Option<egui::Pos2>, Option<egui::Pos2>) = (None, None);
        let mut menu: Option<MenuFile> = None;
        let (mut nuova, mut apri_cestino) = (false, false);
        let nel_cestino = match self.nel_cestino {
            Some(0) => t("Vuoto").to_string(),
            Some(1) => t("1 elemento").to_string(),
            Some(n) => tascabile_touch::tf!("{} elementi", n),
            None => t("Non si legge").to_string(),
        };
        // Nella selezione (compito 16) la barra alta dice quante voci sono scelte, e Indietro ne esce.
        let scelti = self.scelti.clone();
        let in_selezione = scelti.is_some();
        let (mut cambia, mut visibili): (Option<PathBuf>, Vec<PathBuf>) = (None, Vec::new());
        let quadretto = |p: &Path| match &scelti {
            Some(s) if s.iter().any(|x| x == p) => Some(icone::CHECK_BOX),
            Some(_) => Some(icone::CHECK_BOX_OUTLINE_BLANK),
            None => None,
        };
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let barra = match scelti.as_ref().map(Vec::len) {
            Some(n) => {
                let quanti = if n == 1 { t("1 scelto").to_string() } else { tascabile_touch::tf!("{} scelti", n) };
                BarraAlta::nome_proprio(&quanti).indietro("Indietro").mostra(ui)
            }
            None => BarraAlta::nome_proprio(&titolo)
                .indietro("Indietro")
                .sottotitolo(&sotto)
                .azione(PulsanteIcona::new(icone::SEARCH, CERCA_PULSANTE))
                .mostra(ui),
        };
        indietro |= barra.indietro;
        cerca |= barra.azione.is_some();
        if self.cerca_in_cartella {
            ui.add_space(8.0);
            con_margini(ui, tema::MARGINE_LARGO, |ui| {
                let r = self.ricerca.mostra_ricerca(ui, CERCA_IN_CARTELLA);
                if r.svuota {
                    *azione = Some(Azione::SvuotaRicerca);
                } else if r.campo.clicked() {
                    *azione = Some(Azione::Cerca);
                }
            });
        }
        ui.add_space(10.0);
        con_margini(ui, tema::MARGINE_LARGO, |ui| {
            ui.spacing_mut().interact_size.y = tema::CHIP;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tema::SPAZIO;
                if ui.add(Chip::new(VISTA_CARTELLE).acceso(!tutti_insieme)).clicked() {
                    vista = Some(false);
                }
                if ui.add(Chip::new(VISTA_TUTTI).acceso(tutti_insieme)).clicked() {
                    vista = Some(true);
                }
            });
            // L'ordine e il filtro: due pulsanti che dicono la scelta di adesso e aprono il loro
            // menu sotto di sé, dentro lo schermo. Quello del filtro è acceso se un filtro c'è.
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tema::SPAZIO;
                let bordo = ui.ctx().content_rect().right() - tema::SPAZIO;
                let sotto = |r: Rect| egui::pos2((r.left() + tema::MENU).min(bordo), r.bottom() + 4.0);
                let verso = if ordine.inverso { icone::ARROW_UPWARD } else { icone::SORT };
                let r = ui.add(Chip::new(nome_della_chiave(ordine.chiave)).icona(verso));
                if r.clicked() {
                    apri_ordine = Some(sotto(r.rect));
                }
                let r = ui.add(Chip::new(nome_del_filtro(filtro)).icona(icone::FILTER_LIST).acceso(filtro.is_some()));
                if r.clicked() {
                    apri_filtro = Some(sotto(r.rect));
                }
            });
        });
        ui.add_space(6.0);
        let id = egui::Id::new("cartella").with(&cartella.percorso).with(tutti_insieme);
        ScrollArea::vertical().id_salt(id).scroll_source(egui::scroll_area::ScrollSource::ALL).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.add_space(4.0);
            con_margini(ui, tema::MARGINE, |ui| {
                Scheda::new().show(ui, |ui| {
                    // La ricerca, o tutti i file insieme: con la sottocartella dove stanno.
                    if !cercato.is_empty() || tutti_insieme {
                        let Some(tutti) = cartella.tutti.as_deref() else {
                            Frame::NONE
                                .inner_margin(Margin::same(18))
                                .show(ui, |ui| ui.label(RichText::new(t(CERCO_I_DOCUMENTI)).color(tema::matita())));
                            return;
                        };
                        let trovati: Vec<&Voce> = tutti.iter().filter(|v| cercato.is_empty() || nome_contiene(&v.nome, &cercato)).collect();
                        if trovati.is_empty() {
                            let testo = if cercato.is_empty() { "Nessun file qui." } else { "Nessun file trovato." };
                            Frame::NONE.inner_margin(Margin::same(18)).show(ui, |ui| ui.label(RichText::new(t(testo)).color(tema::matita())));
                        }
                        for (i, v) in trovati.iter().enumerate() {
                            visibili.push(v.percorso.clone());
                            if salta_se_non_si_vede(ui) {
                                continue;
                            }
                            let dove = dove_nella_cartella(&cartella.percorso, v, &oggi);
                            let etichetta = etichetta_menu_file(&v.nome);
                            let mut voce = tascabile_touch::Voce::nome_proprio(tipo_del_genere(v.genere()), &v.nome)
                                .dove(icone::SCHEDULE, &dove)
                                .ultima(i + 1 == trovati.len());
                            voce = match quadretto(&v.percorso) {
                                Some(q) => voce.icona(q),
                                None => voce.menu(&etichetta),
                            };
                            match riga(ui, voce) {
                                Some(Tocco::Apri) if in_selezione => cambia = Some(v.percorso.clone()),
                                Some(Tocco::Apri) => *azione = Some(apri_la_voce(v)),
                                Some(Tocco::Menu(r)) => menu = Some(MenuFile::di(v, r, &protette)),
                                Some(Tocco::Lunga) => cambia = Some(v.percorso.clone()),
                                None => {}
                            }
                        }
                        return;
                    }
                    // Le cartelle sempre, per poterci entrare; i file tutti, o quelli del filtro.
                    let voci: Vec<&Voce> = cartella.voci.as_deref().unwrap_or(&[]).iter().filter(|v| v.cartella || passa(v)).collect();
                    // In testa, «Nuova cartella» (compito 14); non nella selezione.
                    if cartella.voci.is_ok() && !in_selezione {
                        nuova = tascabile_touch::Voce::new(tascabile_touch::Tipo::Cartella, NUOVA_CARTELLA).icona(icone::ADD).mostra(ui).aperta();
                    }
                    if si_risale && !in_selezione {
                        let voce = tascabile_touch::Voce::new(tascabile_touch::Tipo::Cartella, "..").icona(icone::ARROW_UPWARD).sotto(&sopra);
                        su = voce.ultima(voci.is_empty() && cartella.voci.is_ok()).mostra(ui).aperta();
                    }
                    match &cartella.voci {
                        Err(e) => {
                            let testo = tascabile_touch::tf!("Non riesco a leggere questa cartella ({}).", format!("{:?}", e.kind()));
                            Frame::NONE.inner_margin(Margin::same(18)).show(ui, |ui| ui.colored_label(tema::rosso(), testo));
                        }
                        Ok(tutte) if voci.is_empty() => {
                            // Vuota davvero, o con dentro solo file che il filtro lascia fuori.
                            let testo = if tutte.is_empty() { "Cartella vuota." } else { "Nessun file di questo tipo qui." };
                            Frame::NONE.inner_margin(Margin::same(18)).show(ui, |ui| ui.label(RichText::new(t(testo)).color(tema::matita())));
                        }
                        Ok(_) => {
                            for (i, v) in voci.iter().enumerate() {
                                let ultima = i + 1 == voci.len();
                                visibili.push(v.percorso.clone());
                                if salta_se_non_si_vede(ui) {
                                    continue;
                                }
                                let (dove, etichetta) = if v.cartella {
                                    (String::new(), etichetta_menu_cartella(&v.nome))
                                } else {
                                    (dove_del_file(v, &oggi), etichetta_menu_file(&v.nome))
                                };
                                let tipo = if v.cartella { tascabile_touch::Tipo::Cartella } else { tipo_del_genere(v.genere()) };
                                let mut voce = tascabile_touch::Voce::nome_proprio(tipo, &v.nome).ultima(ultima);
                                if !v.cartella {
                                    voce = voce.dove(icone::SCHEDULE, &dove);
                                }
                                voce = match quadretto(&v.percorso) {
                                    Some(q) => voce.icona(q),
                                    None => voce.menu(&etichetta),
                                };
                                match riga(ui, voce) {
                                    Some(Tocco::Apri) if in_selezione => cambia = Some(v.percorso.clone()),
                                    Some(Tocco::Apri) if v.cartella => vai = Some(v.percorso.clone()),
                                    Some(Tocco::Apri) => *azione = Some(apri_la_voce(v)),
                                    Some(Tocco::Menu(r)) => menu = Some(MenuFile::di(v, r, &protette)),
                                    Some(Tocco::Lunga) => cambia = Some(v.percorso.clone()),
                                    None => {}
                                }
                            }
                        }
                    }
                });
            });
            // In fondo, il cestino (compito 15); non nella selezione.
            if cercato.is_empty() && !tutti_insieme && !in_selezione {
                ui.add_space(12.0);
                con_margini(ui, tema::MARGINE, |ui| {
                    Scheda::new().show(ui, |ui| {
                        let voce = tascabile_touch::Voce::new(tascabile_touch::Tipo::Cartella, CESTINO).icona(icone::DELETE).sotto(&nel_cestino);
                        apri_cestino = voce.ultima(true).mostra(ui).aperta();
                    });
                });
            }
            // Nella selezione la barra delle azioni sta sopra il fondo: le ultime voci si scoprono
            // scorrendo.
            ui.add_space(if in_selezione { 24.0 + 2.0 * tema::CONTESTO + 28.0 } else { 24.0 });
        });
        self.visibili = visibili;
        if menu.is_some() {
            diagnosi("cartella: menu aperto");
            self.menu = menu;
        }
        if nuova {
            *azione = Some(Azione::NuovaCartella(cartella.percorso.clone()));
        }
        if apri_cestino {
            self.apri_cestino();
        }
        if let Some(p) = cambia {
            self.cambia_scelta(&p);
        }
        if let Some(t) = vista {
            self.scegli_vista(t);
        }
        if apri_ordine.is_some() {
            diagnosi("cartella: menu dell'ordine aperto");
            self.menu_ordine = apri_ordine;
        }
        if apri_filtro.is_some() {
            diagnosi("cartella: menu del filtro aperto");
            self.menu_filtro = apri_filtro;
        }
        if cerca {
            if self.cerca_in_cartella {
                self.chiudi_ricerca_in_cartella();
            } else {
                diagnosi("cartella: ricerca aperta");
                let _ = self.ricerca.svuota();
                self.cerca_in_cartella = true;
                *azione = Some(Azione::Cerca);
            }
        }
        if indietro && in_selezione {
            diagnosi("selezione: chiusa");
            self.scelti = None;
        } else if indietro {
            // La strada fatta è finita: si torna a «Inizio».
            if !self.indietro_cartella() {
                *azione = Some(Azione::Inizio);
            }
        } else if su {
            self.chiudi_ricerca_in_cartella();
            self.su();
        } else if let Some(p) = vai {
            self.chiudi_ricerca_in_cartella();
            self.entra(p);
        }
    }
}

/// Il menu di un file (di una cartella o fra quelli trovati dalla Home), se è aperto: Apri,
/// Rinomina. La scelta come azione; il menu si chiude con una scelta o un tocco fuori.
pub(crate) fn mostra_menu_file(ctx: &egui::Context, menu: &mut Option<(PathBuf, String, egui::Pos2)>) -> Option<Azione> {
    let (percorso, nome, angolo) = menu.clone()?;
    let scelta =
        Menu::new(egui::Id::new("menu_file")).primo(icone::FILE_OPEN, "Apri").voce(icone::DRIVE_FILE_RENAME_OUTLINE, RINOMINA).mostra(ctx, angolo)?;
    *menu = None;
    match scelta {
        SceltaMenu::Voce(0) => Some(Azione::ApriFile { percorso, nome }),
        SceltaMenu::Voce(1) => Some(Azione::Rinomina { chiave: percorso.to_string_lossy().into_owned(), nome }),
        _ => None,
    }
}

/// Che cosa fa un tocco su un file della sezione: lo apre; un archivio, ci si guarda dentro; un
/// file che Tascabile non apre (una foto, un video) va all'app solita del telefono (0.12.0).
fn apri_la_voce(v: &Voce) -> Azione {
    if v.tipo == Tipo::Archivio {
        return Azione::Lavoro(Lavoro::Elenca { archivio: v.percorso.clone() });
    }
    if !si_apre(v.tipo) {
        return Azione::ApriFuori { percorso: v.percorso.clone(), scegli: false };
    }
    Azione::ApriFile { percorso: v.percorso.clone(), nome: v.nome.clone() }
}

/// La riga sotto un file nella vista «Tutti i file» o nella ricerca di una cartella: la
/// sottocartella dove sta (se non è quella aperta), la data, la misura.
fn dove_nella_cartella(cartella: &Path, v: &Voce, oggi: &Locale) -> String {
    let sotto = v.percorso.parent().and_then(|p| p.strip_prefix(cartella).ok()).map(|p| p.to_string_lossy().into_owned()).filter(|p| !p.is_empty());
    match sotto {
        Some(s) => format!("{s} · {}", dove_del_file(v, oggi)),
        None => dove_del_file(v, oggi),
    }
}

/// La riga sotto un file della cartella: quando è stato modificato e quanto pesa («21 ottobre ·
/// 24 KB»).
fn dove_del_file(v: &Voce, oggi: &Locale) -> String {
    let data = v.modificato.map(|t| quando::quando(&Locale::da_utc(secondi(t)), oggi));
    let mut pezzi: Vec<String> = Vec::new();
    pezzi.extend(data);
    pezzi.push(misura(v.byte));
    pezzi.join(" · ")
}

/// Il sottotitolo della barra di una cartella: «2 cartelle · 12 file», «Vuota», «Non si legge».
fn conteggio(voci: &io::Result<Vec<Voce>>) -> String {
    let Ok(voci) = voci else { return t("Non si legge").to_string() };
    let cartelle = voci.iter().filter(|v| v.cartella).count();
    // Tutti i file: dalla 0.12.0 si vedono anche quelli che l'app non apre.
    let file = voci.iter().filter(|v| !v.cartella).count();
    let mut pezzi = Vec::new();
    match cartelle {
        0 => {}
        1 => pezzi.push(t("1 cartella").to_string()),
        n => pezzi.push(tascabile_touch::tf!("{} cartelle", n)),
    }
    if file > 0 {
        pezzi.push(tascabile_touch::tf!("{} file", file));
    }
    if pezzi.is_empty() { t("Vuota").to_string() } else { pezzi.join(" · ") }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::prova::cartella_di_prova;
    use tascabile_files::Tipo;

    /// Radice finta con Download, Documents e Documents/Tascabile; cartella dell'app accanto.
    fn radice_di_prova(nome: &str) -> (PathBuf, PathBuf) {
        let d = cartella_di_prova(nome);
        let radice = d.join("radice");
        for c in ["Download", "Documents/Tascabile"] {
            std::fs::create_dir_all(radice.join(c)).unwrap();
        }
        (radice, d.join("app"))
    }

    #[test]
    fn le_misure_e_le_righe_della_cartella() {
        assert_eq!(misura(512), "512 byte");
        assert_eq!(misura(24 * 1024), "24 KB");
        assert_eq!(misura(1_300_000), "1,2 MB");
        let voce = |nome: &str, cartella: bool| Voce {
            nome: nome.into(),
            percorso: PathBuf::from(nome),
            cartella,
            tipo: if cartella { Tipo::Altro } else { tascabile_files::tipo_da_nome(nome) },
            modificato: None,
            byte: 2048,
        };
        assert_eq!(conteggio(&Ok(vec![])), "Vuota");
        assert_eq!(conteggio(&Ok(vec![voce("Lavoro", true)])), "1 cartella");
        assert_eq!(conteggio(&Ok(vec![voce("A", true), voce("B", true), voce("c.docx", false)])), "2 cartelle · 1 file");
        assert_eq!(conteggio(&Err(io::Error::from(io::ErrorKind::NotFound))), "Non si legge");
        let oggi = Locale { anno: 2026, mese: 10, giorno: 24, ora: 10, minuti: 0 };
        assert_eq!(dove_del_file(&voce("c.docx", false), &oggi), "2 KB");
        assert_eq!(dove_del_file(&voce("b.pdf", false), &oggi), "2 KB");
        assert_eq!(dove_del_file(&voce("c.pptx", false), &oggi), "2 KB");
        assert!(si_apre(Tipo::Documento) && si_apre(Tipo::Pdf) && si_apre(Tipo::Presentazione));
        assert!(!si_apre(Tipo::Altro));
    }

    #[test]
    fn un_file_di_una_sottocartella_dice_dove_sta() {
        let oggi = Locale::da_utc(0);
        let v = |p: &str| Voce {
            nome: "R.docx".into(),
            percorso: PathBuf::from(p),
            cartella: false,
            tipo: Tipo::Documento,
            byte: 2048,
            modificato: None,
        };
        assert_eq!(dove_nella_cartella(Path::new("/r/Download"), &v("/r/Download/Lavoro/Turni/R.docx"), &oggi), "Lavoro/Turni · 2 KB");
        assert_eq!(dove_nella_cartella(Path::new("/r/Download"), &v("/r/Download/R.docx"), &oggi), "2 KB");
    }

    #[test]
    fn il_navigatore_entra_e_risale_fino_alla_radice() {
        let (radice, app) = radice_di_prova("home-navigatore");
        std::fs::write(radice.join("Download/Verbale.docx"), b"x").unwrap();
        let mut home = Gestore::nuovo(radice.clone(), &app, true);
        assert_eq!(home.cartella_aperta(), None);
        home.entra(radice.join("Documents/Tascabile"));
        assert_eq!(home.cartella_aperta(), Some(radice.join("Documents/Tascabile").as_path()));
        assert!(home.si_risale());
        home.su();
        assert_eq!(home.cartella_aperta(), Some(radice.join("Documents").as_path()));
        home.su();
        assert_eq!(home.cartella_aperta(), Some(radice.as_path()));
        // Sopra la radice non si va: sul telefono /storage/emulated non si legge.
        assert!(!home.si_risale());
        home.su();
        assert_eq!(home.cartella_aperta(), Some(radice.as_path()));
        let nomi: Vec<String> = home.voci().unwrap().iter().map(|v| v.nome.clone()).collect();
        assert_eq!(nomi, ["Documents", "Download"]);
        // La freccia indietro ripercorre la strada fatta; finita la strada si torna a «Inizio»
        // (falso), e la sezione resta sull'ultima cartella.
        assert!(home.indietro_cartella());
        assert_eq!(home.cartella_aperta(), Some(radice.join("Documents").as_path()));
        assert!(home.indietro_cartella());
        assert_eq!(home.cartella_aperta(), Some(radice.join("Documents/Tascabile").as_path()));
        assert!(!home.indietro_cartella());
        assert_eq!(home.cartella_aperta(), Some(radice.join("Documents/Tascabile").as_path()));
    }

    #[test]
    fn la_cartella_nella_diagnosi_senza_nomi() {
        let (radice, app) = radice_di_prova("home-diagnosi");
        let zanzibar = radice.join("Download/Zanzibar");
        std::fs::create_dir_all(&zanzibar).unwrap();
        for nome in ["Kilimangiaro.docx", "Timbuctù.pdf"] {
            std::fs::write(zanzibar.join(nome), b"x").unwrap();
        }
        std::fs::create_dir(zanzibar.join("Sotto Zanzibar")).unwrap();
        let mut home = Gestore::nuovo(radice, &app, true);
        home.entra(zanzibar.clone());
        // Sparita fra l'elenco e il tocco: l'errore, mai un elenco a metà.
        home.entra(zanzibar.join("Sparita Zanzibar"));
        assert_eq!(home.voci().unwrap_err().kind(), std::io::ErrorKind::NotFound);
        let d = tascabile_platform::diagnosi_testo();
        assert!(d.contains("] cartella: 1 cartelle e 2 file\n"), "{d}");
        assert!(d.contains("] cartella: errore di lettura (NotFound)\n"), "{d}");
        for parola in ["Zanzibar", "Kilimangiaro", "Timbuctù", "prove-app"] {
            assert!(!d.contains(parola), "«{parola}» nella diagnosi:\n{d}");
        }
    }

    /// Una sezione su Download, con un documento e una cartella dentro.
    fn sezione_con_un_file(nome: &str) -> (Gestore, PathBuf, PathBuf) {
        let (radice, app) = radice_di_prova(nome);
        let file = radice.join("Download/Verbale riunione.docx");
        std::fs::write(&file, b"verbale").unwrap();
        std::fs::create_dir_all(radice.join("Download/Lavoro")).unwrap();
        let mut g = Gestore::nuovo(radice.clone(), &app, true);
        g.entra(radice.join("Download"));
        (g, file, radice)
    }

    fn menu_di(percorso: &Path) -> MenuFile {
        let nome = percorso.file_name().unwrap().to_string_lossy().into_owned();
        let archivio = tipo_da_nome(&nome) == Tipo::Archivio;
        MenuFile { cartella: percorso.is_dir(), percorso: percorso.to_path_buf(), nome, archivio, protetta: false, angolo: egui::Pos2::ZERO }
    }

    // Piano del gestore dei file, compito 14: una prova per voce del menu, che dice che cosa parte
    // e con quali percorsi.

    #[test]
    fn il_menu_apri_apre_il_file_o_entra_nella_cartella() {
        let (mut g, file, radice) = sezione_con_un_file("menu-apri");
        let a = g.scegli_voce(VoceMenu::Apri, menu_di(&file));
        assert_eq!(a, Some(Azione::ApriFile { percorso: file.clone(), nome: "Verbale riunione.docx".into() }));
        assert_eq!(g.scegli_voce(VoceMenu::Apri, menu_di(&radice.join("Download/Lavoro"))), None);
        assert_eq!(g.cartella_aperta(), Some(radice.join("Download/Lavoro").as_path()));
        // Ci si è entrati: la freccia indietro torna a Download.
        assert!(g.indietro_cartella());
        assert_eq!(g.cartella_aperta(), Some(radice.join("Download").as_path()));
    }

    #[test]
    fn il_menu_rinomina_da_la_chiave_e_il_nome() {
        let (mut g, file, radice) = sezione_con_un_file("menu-rinomina");
        let a = g.scegli_voce(VoceMenu::Rinomina, menu_di(&file));
        assert_eq!(a, Some(Azione::Rinomina { chiave: file.to_string_lossy().into_owned(), nome: "Verbale riunione.docx".into() }));
        let cartella = radice.join("Download/Lavoro");
        let a = g.scegli_voce(VoceMenu::Rinomina, menu_di(&cartella));
        assert_eq!(a, Some(Azione::Rinomina { chiave: cartella.to_string_lossy().into_owned(), nome: "Lavoro".into() }));
    }

    #[test]
    fn il_menu_sposta_sceglie_dove_e_poi_sposta() {
        let (mut g, file, radice) = sezione_con_un_file("menu-sposta");
        assert_eq!(g.scegli_voce(VoceMenu::Sposta, menu_di(&file)), None);
        let s = g.scegli.as_mut().expect("scegli dove non si è aperto");
        assert_eq!((s.modo, s.voci.clone(), s.cartella().to_path_buf()), (Modo::Sposta, vec![file.clone()], radice.join("Download")));
        s.entra(radice.join("Documents"));
        let a = g.dopo_la_scelta(Scelta::Qui(radice.join("Documents")));
        assert_eq!(a, Some(Azione::Lavoro(Lavoro::Sposta { voci: vec![file], dentro: radice.join("Documents") })));
        assert!(g.scegli.is_none());
    }

    #[test]
    fn il_menu_copia_sceglie_dove_e_annulla_non_fa_niente() {
        let (mut g, file, radice) = sezione_con_un_file("menu-copia");
        assert_eq!(g.scegli_voce(VoceMenu::Copia, menu_di(&file)), None);
        assert_eq!(g.scegli.as_ref().map(|s| s.modo), Some(Modo::Copia));
        assert_eq!(g.dopo_la_scelta(Scelta::Annulla), None);
        assert!(g.scegli.is_none());
        g.scegli_voce(VoceMenu::Copia, menu_di(&file));
        let a = g.dopo_la_scelta(Scelta::Qui(radice.join("Documents/Tascabile")));
        assert_eq!(a, Some(Azione::Lavoro(Lavoro::Copia { voci: vec![file], dentro: radice.join("Documents/Tascabile") })));
        // Indietro di Android annulla la scelta, prima di tutto il resto.
        let cartella = radice.join("Download/Lavoro");
        g.scegli_voce(VoceMenu::Copia, menu_di(&cartella));
        assert!(g.indietro());
        assert!(g.scegli.is_none());
        assert_eq!(g.cartella_aperta(), Some(radice.join("Download").as_path()));
    }

    #[test]
    fn il_menu_duplica_duplica_quel_file() {
        let (mut g, file, _) = sezione_con_un_file("menu-duplica");
        assert_eq!(g.scegli_voce(VoceMenu::Duplica, menu_di(&file)), Some(Azione::Lavoro(Lavoro::Duplica { voce: file })));
    }

    #[test]
    fn il_menu_comprimi_fa_uno_zip_accanto_col_nome_della_voce() {
        let (mut g, file, radice) = sezione_con_un_file("menu-comprimi");
        let a = g.scegli_voce(VoceMenu::Comprimi, menu_di(&file));
        let attesa = Lavoro::Comprimi { voci: vec![file], dove: radice.join("Download"), nome: "Verbale riunione".into() };
        assert_eq!(a, Some(Azione::Lavoro(attesa)));
        let cartella = radice.join("Download/Lavoro");
        let a = g.scegli_voce(VoceMenu::Comprimi, menu_di(&cartella));
        let attesa = Lavoro::Comprimi { voci: vec![cartella], dove: radice.join("Download"), nome: "Lavoro".into() };
        assert_eq!(a, Some(Azione::Lavoro(attesa)));
    }

    #[test]
    fn il_menu_condividi_condivide_il_file_e_una_cartella_non_lo_ha() {
        let (mut g, file, radice) = sezione_con_un_file("menu-condividi");
        assert_eq!(g.scegli_voce(VoceMenu::Condividi, menu_di(&file)), Some(Azione::Lavoro(Lavoro::Condividi { voci: vec![file.clone()] })));
        assert!(voci_del_menu(&file, false, false, None, false).contains(&VoceMenu::Condividi));
        assert!(!voci_del_menu(&radice.join("Download/Lavoro"), true, false, None, false).contains(&VoceMenu::Condividi));
    }

    #[test]
    fn il_menu_dettagli_dice_nome_cartella_misura_data_e_tipo() {
        let (mut g, file, radice) = sezione_con_un_file("menu-dettagli");
        g.adesso = secondi(std::time::SystemTime::now());
        assert_eq!(g.scegli_voce(VoceMenu::Dettagli, menu_di(&file)), None);
        assert!(g.foglio_dettagli.aperto());
        let righe = g.dettagli.clone().unwrap().righe;
        let valori: Vec<&str> = righe.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(valori[0], "Verbale riunione.docx");
        assert_eq!(valori[1], "Download");
        assert_eq!(valori[2], "7 byte");
        assert!(valori[3].starts_with("oggi"), "{valori:?}");
        assert_eq!(valori[4], "Documento");
        g.scegli_voce(VoceMenu::Dettagli, menu_di(&radice.join("Download/Lavoro")));
        let righe = g.dettagli.clone().unwrap().righe;
        assert_eq!((righe[2].1.as_str(), righe[4].1.as_str()), ("0 elementi", "Cartella"));
        // Indietro chiude il foglio.
        assert!(g.chiudi_sopra());
        assert!(!g.foglio_dettagli.aperto() && g.dettagli.is_none());
    }

    #[test]
    fn il_menu_elimina_chiede_conferma_col_nome_e_poi_butta_nel_cestino() {
        let (mut g, file, _) = sezione_con_un_file("menu-elimina");
        assert_eq!(g.scegli_voce(VoceMenu::Elimina, menu_di(&file)), None);
        assert_eq!(g.conferma, Some(Conferma::Elimina { voci: vec![file.clone()], nome: Some("Verbale riunione.docx".into()), conto: None }));
        // «Annulla»: niente.
        assert_eq!(g.risposta_alla_conferma(false), None);
        assert!(g.conferma.is_none());
        g.scegli_voce(VoceMenu::Elimina, menu_di(&file));
        assert_eq!(g.risposta_alla_conferma(true), Some(Azione::Lavoro(Lavoro::Butta { voci: vec![file] })));
    }

    /// La funzione del menu, con un documento aperto dato a mano. Nell'app, mentre la sezione è
    /// sullo schermo, un documento aperto di solito non c'è (si apre dalla sezione e la si
    /// lascia): la regola 5 che conta davvero è quella della libreria, che chiede il documento
    /// aperto prima di ogni voce di un lavoro (revisione del 12/12, M4: prova
    /// `un_documento_aperto_durante_il_lavoro_non_va_nel_cestino` in `lib.rs`).
    #[test]
    fn il_documento_aperto_non_mostra_sposta_ne_elimina() {
        let (_, file, radice) = sezione_con_un_file("menu-aperto");
        let tutte = voci_del_menu(&file, false, false, None, false);
        assert!(tutte.contains(&VoceMenu::Sposta) && tutte.contains(&VoceMenu::Elimina));
        let aperto = voci_del_menu(&file, false, false, Some(&file), false);
        assert!(!aperto.contains(&VoceMenu::Sposta) && !aperto.contains(&VoceMenu::Elimina), "{aperto:?}");
        assert!(aperto.contains(&VoceMenu::Copia) && aperto.contains(&VoceMenu::Rinomina));
        // Nemmeno la cartella che lo contiene; un altro file sì.
        let cartella = voci_del_menu(&radice.join("Download"), true, false, Some(&file), false);
        assert!(!cartella.contains(&VoceMenu::Sposta) && !cartella.contains(&VoceMenu::Elimina));
        let altro = voci_del_menu(&radice.join("Download/Lavoro"), true, false, Some(&file), false);
        assert!(altro.contains(&VoceMenu::Sposta) && altro.contains(&VoceMenu::Elimina));
    }

    /// Compito 17: un archivio ha «Guarda dentro» ed «Estrai qui» al posto di «Apri», e non si
    /// comprime di nuovo; «Guarda dentro» è il lavoro che lo legge, «Estrai qui» estrae accanto.
    #[test]
    fn il_menu_di_un_archivio_guarda_dentro_ed_estrae() {
        let (mut g, _, radice) = sezione_con_un_file("menu-archivio");
        let zip = radice.join("Download/Referti.zip");
        std::fs::write(&zip, b"PK\x05\x06").unwrap();
        let voci = voci_del_menu(&zip, false, true, None, false);
        assert_eq!(&voci[..2], [VoceMenu::GuardaDentro, VoceMenu::EstraiQui]);
        assert!(!voci.contains(&VoceMenu::Apri) && !voci.contains(&VoceMenu::Comprimi), "{voci:?}");
        assert_eq!(g.scegli_voce(VoceMenu::GuardaDentro, menu_di(&zip)), Some(Azione::Lavoro(Lavoro::Elenca { archivio: zip.clone() })));
        assert_eq!(g.scegli_voce(VoceMenu::EstraiQui, menu_di(&zip)), Some(Azione::Estrai { archivio: zip.clone(), dove: radice.join("Download") }));
        // Nella cartella l'archivio si vede, col suo tipo.
        g.aggiorna();
        let v = g.voci().unwrap().iter().find(|v| v.nome == "Referti.zip").cloned().unwrap();
        assert_eq!(v.tipo, Tipo::Archivio);
        assert_eq!(apri_la_voce(&v), Azione::Lavoro(Lavoro::Elenca { archivio: zip }));
        assert_eq!(conteggio(&Ok(vec![v])), "1 file");
    }

    /// 0.12.0 (richiesta dell'autore del 13/12): un file che Tascabile non apre ha «Apri con
    /// un'altra app» come prima voce del menu e non ha «Apri»; gli altri file l'hanno dopo «Apri»
    /// (o dopo le voci dell'archivio); una cartella no. Il tocco su un file così lo dà all'app
    /// solita del telefono, la voce del menu all'elenco delle app.
    #[test]
    fn un_file_che_l_app_non_apre_va_a_un_altra_app() {
        let (mut g, file, radice) = sezione_con_un_file("menu-apri-fuori");
        let foto = radice.join("Download/ferita.jpg");
        std::fs::write(&foto, b"jpg").unwrap();
        let voci = voci_del_menu(&foto, false, false, None, false);
        assert_eq!(voci[0], VoceMenu::ApriFuori);
        assert!(!voci.contains(&VoceMenu::Apri), "{voci:?}");
        assert!(voci.contains(&VoceMenu::Rinomina) && voci.contains(&VoceMenu::Condividi) && voci.contains(&VoceMenu::Elimina));
        assert_eq!(&voci_del_menu(&file, false, false, None, false)[..2], [VoceMenu::Apri, VoceMenu::ApriFuori]);
        let zip = radice.join("Download/Referti.zip");
        assert_eq!(&voci_del_menu(&zip, false, true, None, false)[..3], [VoceMenu::GuardaDentro, VoceMenu::EstraiQui, VoceMenu::ApriFuori]);
        assert!(!voci_del_menu(&radice.join("Download/Lavoro"), true, false, None, false).contains(&VoceMenu::ApriFuori));
        assert_eq!(g.scegli_voce(VoceMenu::ApriFuori, menu_di(&foto)), Some(Azione::ApriFuori { percorso: foto.clone(), scegli: true }));
        g.aggiorna();
        let v = g.voci().unwrap().iter().find(|v| v.nome == "ferita.jpg").cloned().expect("la foto non si vede");
        assert_eq!((v.tipo, v.genere()), (Tipo::Altro, Genere::Immagine));
        assert_eq!(apri_la_voce(&v), Azione::ApriFuori { percorso: foto, scegli: false });
        // I nomi dei generi nei dettagli e nel filtro.
        assert_eq!((nome_del_genere(Genere::Immagine, false), nome_del_genere(Genere::Video, false)), ("Immagine", "File video"));
        assert_eq!(nome_del_genere(Genere::Immagine, true), "Cartella");
        assert_eq!((nome_del_filtro(None), nome_del_filtro(Some(Genere::Immagine))), (FILTRO_TUTTI, "Immagini"));
    }

    /// 0.12.0: per «Ultimo utilizzo» contano le aperture in Tascabile. I recenti dati alla
    /// sezione rimettono in ordine la cartella aperta; un documento arrivato da un'altra app non
    /// è un file delle cartelle e non conta; il filtro chiude la selezione.
    #[test]
    fn le_aperture_in_tascabile_contano_per_l_ultimo_utilizzo() {
        let (mut g, file, radice) = sezione_con_un_file("uso-aperture");
        let nuovo = radice.join("Download/Nuovo.pdf");
        std::fs::write(&nuovo, b"%PDF-1.7").unwrap();
        let alle = |secondi: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(secondi);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(alle(1_000)).unwrap();
        std::fs::File::options().write(true).open(&nuovo).unwrap().set_modified(alle(2_000)).unwrap();
        g.aggiorna();
        let nomi = |g: &Gestore| g.voci().unwrap().iter().filter(|v| !v.cartella).map(|v| v.nome.clone()).collect::<Vec<_>>();
        let nome_del_file = file.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(nomi(&g), ["Nuovo.pdf".to_string(), nome_del_file.clone()]);
        let recente = |chiave: String, aperto_alle: u64| Recente {
            chiave,
            nome: String::new(),
            tipo: Tipo::Documento,
            aperto_alle,
            pagine: None,
            impronta: None,
        };
        g.imposta_aperti(&[recente(file.to_string_lossy().into_owned(), 3_000), recente("content://altra.app/documento/7".into(), 9_000)]);
        assert_eq!(nomi(&g), [nome_del_file.clone(), "Nuovo.pdf".to_string()]);
        assert_eq!(g.aperti.len(), 1, "un documento arrivato da un'altra app non è un file delle cartelle");
        // Con un altro ordine le aperture non spostano niente.
        g.scegli_ordine(Ordine::per(Chiave::Nome));
        g.imposta_aperti(&[]);
        assert_eq!(nomi(&g), ["Nuovo.pdf".to_string(), nome_del_file]);
        // Il filtro chiude la selezione: toccherebbe file che non si vedono più.
        g.cambia_scelta(&file);
        assert!(g.scelti().is_some());
        g.scegli_filtro(Some(Genere::Pdf));
        assert!(g.scelti().is_none());
        assert_eq!(g.filtro(), Some(Genere::Pdf));
    }

    /// Giro di audit 6 del 13/12: in «Tutti i file» senza filtro i documenti non escono dal tetto
    /// per colpa delle foto. Un documento vecchio e più foto recenti del tetto: il documento c'è
    /// ancora, insieme alle foto più recenti; col filtro delle immagini ci sono solo loro.
    #[test]
    fn in_tutti_i_file_le_foto_non_cacciano_i_documenti() {
        let (radice, _) = radice_di_prova("tutti-foto-e-documenti");
        let dcim = radice.join("DCIM");
        std::fs::create_dir_all(&dcim).unwrap();
        let alle = |secondi: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(secondi);
        let scrivi = |p: PathBuf, quando: u64| {
            std::fs::write(&p, b"x").unwrap();
            std::fs::File::options().write(true).open(&p).unwrap().set_modified(alle(quando)).unwrap();
        };
        scrivi(radice.join("Documents/Tascabile/Verbale vecchio.docx"), 1_000);
        for i in 0..TUTTI_AL_MASSIMO + 5 {
            scrivi(dcim.join(format!("IMG_{i:05}.jpg")), 2_000_000 + i as u64);
        }
        let tutti = tutti_i_file(&radice, None);
        assert!(tutti.iter().any(|v| v.nome == "Verbale vecchio.docx"), "il documento è uscito dall'elenco");
        assert_eq!(tutti.iter().filter(|v| v.genere() == Genere::Immagine).count(), TUTTI_AL_MASSIMO);
        assert!(tutti.iter().any(|v| v.nome == format!("IMG_{:05}.jpg", TUTTI_AL_MASSIMO + 4)), "manca la foto più recente");
        assert!(!tutti.iter().any(|v| v.nome == "IMG_00000.jpg"), "la foto più vecchia è oltre il tetto");
        let foto = tutti_i_file(&radice, Some(Genere::Immagine));
        assert_eq!(foto.len(), TUTTI_AL_MASSIMO);
        assert!(foto.iter().all(|v| v.genere() == Genere::Immagine));
        assert_eq!(tutti_i_file(&radice, Some(Genere::Documento)).len(), 1);
    }

    /// Revisione del 12/12, M1: la selezione restava accesa quando la cartella cambiava senza
    /// passare da Indietro (una scorciatoia, la fine di un'estrazione) e quando si lasciava la
    /// sezione: le azioni toccavano file che non si vedevano. Ora si chiude a ogni cambio di
    /// cartella e quando si lascia la sezione; rileggere la stessa cartella la lascia com'è.
    #[test]
    fn cambiare_cartella_chiude_la_selezione() {
        let (mut g, file, radice) = sezione_con_un_file("selezione-cambia-cartella");
        let estratta = radice.join("Download/Estratta");
        std::fs::create_dir_all(&estratta).unwrap();
        let scegli = |g: &mut Gestore| {
            g.cambia_scelta(&file);
            assert!(g.scelti().is_some());
        };
        scegli(&mut g);
        g.aggiorna();
        assert!(g.scelti().is_some(), "rileggere la stessa cartella non chiude la selezione");
        g.apri_dalla_scorciatoia(radice.join("Documents"));
        assert!(g.scelti().is_none(), "una scorciatoia ha lasciato la selezione");
        g.entra(radice.join("Download"));
        scegli(&mut g);
        g.estratto(&estratta);
        assert_eq!(g.cartella_aperta(), Some(estratta.as_path()));
        assert!(g.scelti().is_none(), "la fine di un'estrazione ha lasciato la selezione");
        g.entra(radice.join("Download"));
        scegli(&mut g);
        g.entra(radice.join("Download/Lavoro"));
        assert!(g.scelti().is_none(), "entrare in un'altra cartella ha lasciato la selezione");
        g.entra(radice.join("Download"));
        scegli(&mut g);
        g.lascia();
        assert!(g.scelti().is_none(), "lasciare la sezione ha lasciato la selezione");
    }

    #[test]
    fn aggiorna_rilegge_la_cartella_aperta() {
        let (radice, app) = radice_di_prova("gestore-aggiorna");
        let mut g = Gestore::nuovo(radice.clone(), &app, true);
        g.entra(radice.join("Download"));
        assert!(g.voci().unwrap().is_empty());
        std::fs::write(radice.join("Download/Arrivato.docx"), b"x").unwrap();
        g.aggiorna();
        assert_eq!(g.voci().unwrap()[0].nome, "Arrivato.docx");
        // Rileggere non è entrare: la storia resta com'era.
        assert!(!g.indietro_cartella());
        assert_eq!(g.cartella_aperta(), Some(radice.join("Download").as_path()));
    }
}
