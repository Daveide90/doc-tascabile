//! «Nascondi i dati personali» (piano un documento interno di lavoro,
//! decisione dell'analisi un documento interno di lavoro, sezione 10): il testo
//! di un documento con dei segnaposto al posto dei dati che identificano direttamente una persona,
//! da mandare a un assistente di IA; poi la risposta coi valori rimessi. La logica sul testo sta in
//! `tascabile_pseudonimi`; qui le mappe sul disco e lo schermo.
//!
//! Non è un'anonimizzazione e non lo dice mai: la mappa rimette i dati, e il resto del testo può
//! ancora far riconoscere la persona.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;
use eframe::egui::text::LayoutJob;
use eframe::egui::{Align, Color32, Galley, Layout, Rect, RichText, Sense, TextFormat, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};
use tascabile_platform::diagnosi;
use tascabile_pseudonimi::{MASSIMO_BYTE_MAPPA, Mappa, Revisione, Tipo, Trovato};
use tascabile_touch::tema::{self, Carattere};
use tascabile_touch::{BarraAlta, Dialogo, Peso, Pulsante, PulsanteIcona, RispostaDialogo, Scheda, icone, t};

use crate::pdf_ocr::Lavoro;
use crate::{Errore, Schermata, TascabileApp, impostazioni};

/// La cartella delle mappe, dentro la cartella privata dell'app (cifrata dal telefono, chiusa alle
/// altre app e fuori dai backup): un file per lavoro, `<id>.json`.
pub(crate) const CARTELLA_MAPPE: &str = "pseudonimi";

/// Il nome della funzione, nei menu, nel «Nuovo» della Home, in cima allo schermo e nella guida:
/// UNA costante sola, così si cambia in un punto (proposta del piano, decisione 1, in attesa di
/// conferma). Mai «Anonimizza»: la funzione non anonimizza.
pub(crate) const NASCONDI: &str = "Nascondi i dati personali";
/// La riga sotto il nome, nei menu e nel «Nuovo».
pub(crate) const PER_L_IA: &str = "Per mandare il testo a un'IA";

/// L'avviso della sezione 10 dell'analisi: il titolo (la frase in grassetto) e il testo.
pub(crate) const AVVISO_TITOLO: &str = "Questa funzione non anonimizza il documento.";
pub(crate) const AVVISO_TESTO: &str = "Sostituisce con dei segnaposto i dati che identificano direttamente una persona (nomi, \
     codici, contatti, data di nascita). Serve ad aumentare la protezione dei dati, ma non è un'anonimizzazione completa: \
     il resto del testo resta com'è e può ancora far riconoscere la persona. Controlla che cosa resta prima di mandarlo. \
     Per i dati dei pazienti valgono le regole della tua struttura.";
pub(crate) const HO_CAPITO: &str = "Ho capito";
/// Il pulsante «i» in cima allo schermo, che rimostra l'avviso.
pub(crate) const AVVISO: &str = "Avviso";

/// Il primo passo dalla Home: il testo dagli appunti, e i lavori da finire.
pub(crate) const INCOLLA_UN_TESTO: &str = "Incolla un testo";
pub(crate) const APPUNTI_VUOTI: &str = "Negli appunti non c'è testo: copialo prima da un'altra app.";
/// Un testo vuoto o fatto solo di spazi.
pub(crate) const SENZA_TESTO: &str = "Non c'è testo da controllare.";
/// Un testo oltre il tetto della libreria.
pub(crate) const TROPPO_LUNGO: &str = "Il testo è troppo lungo: prendine una parte.";
/// Il PDF senza testo (una scansione non riconosciuta), col rimando a «Riconosci testo».
pub(crate) const PDF_SENZA_TESTO: &str = "Questo PDF non ha testo";
pub(crate) const SPIEGA_PDF_SENZA_TESTO: &str =
    "Sembra una scansione: le pagine sono immagini. Prima usa «Riconosci testo» negli Strumenti, poi riprova.";
/// Il PDF che non si è letto.
pub(crate) const PDF_NON_LETTO: &str = "Non riesco a leggere il testo di questo PDF.";
/// Mentre il testo del PDF si legge.
pub(crate) const LEGGO_IL_PDF: &str = "Leggo il testo del PDF…";
/// L'inizio dalla Home.
pub(crate) const NASCONDI_IN_UN_TESTO: &str = "Nascondi i dati in un testo";
pub(crate) const SPIEGA_INIZIO: &str = "Copia il testo in un'altra app, poi tocca «Incolla un testo». Da un documento Word o da un PDF \
     aperto c'è «{}» nel menu.";
/// Il passo «Controlla».
pub(crate) const CONTROLLA: &str = "Controlla che cosa si nasconde";
pub(crate) const COME_SI_TOCCA: &str = "Un tocco su un dato lo lascia com'è; un tocco su una parola la nasconde, ovunque compaia.";
pub(crate) const DATI_INDIRETTI: &str = "Anche reparto, parenti, luoghi, date e malattie rare possono far riconoscere la persona: \
     se vanno nascosti, toccali.";
pub(crate) const NESSUN_DATO: &str = "Nessun dato trovato: tocca le parole da nascondere.";
pub(crate) const AVANTI: &str = "Avanti";
/// Il passo «Testo pronto».
pub(crate) const TESTO_PRONTO: &str = "Il testo è pronto";
pub(crate) const SPIEGA_PRONTO: &str = "I dati sono diventati segnaposto come [NOME_1]. Il telefono tiene i dati tolti per {} giorni, \
     per rimetterli nella risposta dell'IA.";
pub(crate) const SENZA_DATI_PRONTO: &str = "Non hai scelto dati da nascondere: il testo resta com'è.";
pub(crate) const FORSE_RESTA: &str = "Forse è rimasto qualche dato personale ({}): è in rosso nel testo. Controlla prima di mandarlo.";
pub(crate) const TORNA_A_CONTROLLARE: &str = "Torna a controllare";
/// L'etichetta accanto a un dato che sembra rimasto.
pub(crate) const DA_GUARDARE: &str = "da guardare";
pub(crate) const COPIA: &str = "Copia";
pub(crate) const CONDIVIDI: &str = "Condividi";
pub(crate) const COPIATO: &str = "Copiato. Gli appunti si svuotano fra 2 minuti.";
/// Dopo «Incolla un testo»: negli appunti non resta il testo di partenza, coi dati.
pub(crate) const APPUNTI_SVUOTATI: &str = "Ho svuotato gli appunti: lì c'era il testo coi dati.";
/// La domanda prima di far uscire un testo che ha ancora dei dati «da guardare».
pub(crate) const MANDARE_LO_STESSO: &str = "Mandarlo lo stesso?";
pub(crate) const COPIA_LO_STESSO: &str = "Copia lo stesso";
pub(crate) const CONDIVIDI_LO_STESSO: &str = "Condividi lo stesso";
/// «Apri come documento» col documento di partenza modificato: di chi sono le modifiche.
pub(crate) const MODIFICHE_DI: &str = "«{}» ha modifiche che non sono state salvate: aprendo la risposta si chiude.";
/// Il titolo del foglio di condivisione del telefono.
pub(crate) const CONDIVIDI_IL_TESTO: &str = "Condividi il testo";
pub(crate) const RIMETTI_I_DATI: &str = "Rimetti i dati";
/// L'elenco dei lavori, nell'inizio dalla Home.
pub(crate) const SPIEGA_LAVORI: &str = "I testi degli ultimi giorni: tocca quello a cui l'IA ha risposto.";
pub(crate) const NESSUN_LAVORO: &str = "Nessun lavoro aperto.";
pub(crate) const LAVORO_DEL: &str = "Lavoro del {} alle {}";
pub(crate) const DATI_E_SCADENZA: &str = "Dati: {} · scade fra {} giorni";
pub(crate) const DATI_E_SCADE_OGGI: &str = "Dati: {} · scade entro un giorno";
pub(crate) const ELIMINA_IL_LAVORO: &str = "Elimina il lavoro del {} alle {}";
pub(crate) const ELIMINARE_IL_LAVORO: &str = "Eliminare questo lavoro?";
pub(crate) const SPIEGA_ELIMINA: &str = "I dati tolti da questo testo si cancellano: nella risposta dell'IA non si potranno più rimettere.";
pub(crate) const ELIMINA: &str = "Elimina";
/// Il passo «Rimetti i dati».
pub(crate) const SPIEGA_RIMETTI: &str = "Copia la risposta dell'IA, poi tocca «Incolla la risposta»: i segnaposto come [NOME_1] \
     tornano i dati di prima.";
pub(crate) const INCOLLA_LA_RISPOSTA: &str = "Incolla la risposta";
pub(crate) const DATI_RIMESSI: &str = "Dati rimessi: {}";
pub(crate) const SCONOSCIUTI: &str = "Segnaposto che non sono di questo lavoro: {}. Restano come sono, in rosso: controllali.";
pub(crate) const MAI_TORNATI: &str = "Dati che la risposta non usa: {}";
pub(crate) const TRONCATO: &str = "La risposta è troppo lunga: in fondo i segnaposto sono rimasti come sono.";
/// I segnaposto del lavoro trovati dentro un link: lì i valori non tornano (un link fatto apposta
/// li porterebbe a un sito, revisione della libreria del 12/12, M9).
pub(crate) const NEI_LINK: &str = "Segnaposto dentro un link o subito dopo: {}. Lì i dati non si rimettono: controlla dove porta il link.";
/// I pezzi che sembrano segnaposto ma sono scritti in un modo che non si riconosce.
pub(crate) const SCRITTI_MALE: &str = "Segnaposto scritti male: {}. Restano come sono: correggili a mano.";
/// Le etichette accanto a un segnaposto dentro un link e a uno scritto male.
pub(crate) const IN_UN_LINK: &str = "in un link";
pub(crate) const SCRITTO_MALE: &str = "scritto male";
/// L'etichetta accanto a un segnaposto che non è di questo lavoro.
pub(crate) const NON_RICONOSCIUTO: &str = "non riconosciuto";
pub(crate) const APRI_COME_DOCUMENTO: &str = "Apri come documento";
/// Il nome del documento nuovo con la risposta.
pub(crate) const RISPOSTA_DELL_IA: &str = "Risposta dell'IA";
pub(crate) const LAVORO_SCADUTO: &str = "I dati di questo lavoro non ci sono più (sono passati 7 giorni, o sono stati cancellati).";
pub(crate) const MAPPA_NON_SALVATA: &str = "Non riesco a salvare i dati tolti, che servono a rimetterli: il testo non è pronto.";

/// Quanto è alta la fila dei pulsanti in fondo allo schermo.
const ALTO_FONDO: f32 = tema::PULSANTE + 24.0;

/// Quanti byte può avere al più un testo che entra nello schermo o ne esce (256 KiB, circa 130
/// pagine). Android porta un testo negli appunti e nel foglio di condivisione con una chiamata
/// sola, che non passa oltre 1 MB circa, e lì il testo viaggia in UTF-16: fino a due byte per
/// ogni byte di qui. Oltre, la copia non riuscirebbe, lo schermo direbbe «Copiato» e negli appunti
/// resterebbe quello che c'era prima: magari il testo di partenza, coi dati.
pub(crate) const MASSIMO_BYTE_PER_USCIRE: usize = 256 * 1024;

/// La riga delle Impostazioni che toglie tutte le mappe, e il suo dialogo.
pub(crate) const CANCELLA_DATI_NASCOSTI: &str = "Cancella i dati nascosti";
pub(crate) const LAVORI_APERTI_N: &str = "Lavori aperti: {}";
pub(crate) const CANCELLARE_I_DATI_NASCOSTI: &str = "Cancellare i dati nascosti?";
const SPIEGA_CANCELLA_TUTTO: &str = "I dati tolti dai testi restano sul telefono per rimetterli nelle risposte dell'IA. \
     Cancellati, non si possono più rimettere.";
pub(crate) const CANCELLA: &str = "Cancella";
pub(crate) const ANNULLA: &str = "Annulla";
const DATI_NASCOSTI_CANCELLATI: &str = "Dati nascosti cancellati";
const NON_CANCELLATI: &str = "Non riesco a cancellare i dati nascosti.";

/// Un testo che può contenere dati (quello coi segnaposto, la risposta coi valori rimessi) mentre
/// viaggia fuori dallo schermo, per esempio in un'uscita trattenuta fino al ritorno nell'app: il
/// `Debug` dice solo quanto è lungo, così un `{:?}` in un registro non lo fa uscire.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct TestoRiservato(String);

impl TestoRiservato {
    pub(crate) fn nuovo(testo: String) -> Self {
        TestoRiservato(testo)
    }

    pub(crate) fn testo(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for TestoRiservato {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TestoRiservato({} byte)", self.0.len())
    }
}

/// Che cosa chiede conferma prima di togliere delle mappe.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Conferma {
    /// «Cancella i dati nascosti» delle Impostazioni: tutte le mappe.
    CancellaTutto,
    /// «Elimina» nell'elenco dei lavori: la mappa di questo lavoro (l'id).
    Elimina(String),
    /// «Copia» o «Condividi» con dei dati «da guardare» nel testo pronto: quanti sono.
    Esci(Uscire, usize),
}

/// Come esce il testo pronto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Uscire {
    Copia,
    Condividi,
}

/// Un passo dello schermo. Si va avanti mettendone uno sopra l'altro, e Indietro torna a quello
/// sotto: dal documento si parte da «Controlla», dalla Home dall'«Inizio».
enum Passo {
    /// Dalla Home: «Incolla un testo» e i lavori aperti.
    Inizio(Vec<LavoroSalvato>),
    /// Il testo di un PDF che si legge sul suo thread: quante pagine e il testo, o perché no.
    Lettura(Lavoro<Result<(usize, String), &'static str>>),
    /// Il testo coi dati trovati, da controllare con un tocco.
    Controlla(Controllo),
    /// Il testo coi segnaposto, da copiare o condividere.
    Pronto(Pronto),
    /// La risposta dell'IA coi valori rimessi.
    Rimetti(Rimetti),
}

/// Il passo «Rimetti i dati» di un lavoro.
struct Rimetti {
    lavoro: LavoroSalvato,
    /// La risposta incollata, coi valori rimessi.
    ritorno: Option<tascabile_pseudonimi::Ritorno>,
    /// Quello che nel testo rimesso va fatto vedere, in ordine e mai sovrapposto: dove sono
    /// tornati i dati e i segnaposto rimasti come sono, col perché.
    segni: Vec<(usize, usize, Segno)>,
}

/// Un pezzo del testo rimesso da far vedere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Segno {
    /// Un valore rimesso al posto del suo segnaposto.
    Rimesso,
    /// Un segnaposto che non è di questo lavoro.
    Sconosciuto,
    /// Un segnaposto del lavoro dentro un link: lì il valore non torna.
    NelLink,
    /// Un pezzo che sembra un segnaposto scritto male.
    ScrittoMale,
}

impl Rimetti {
    /// Quanti segni di questo genere ci sono nel testo rimesso.
    fn quanti(&self, segno: Segno) -> usize {
        self.segni.iter().filter(|s| s.2 == segno).count()
    }
}

/// I segni del testo rimesso: i valori tornati (dove dice la libreria) e i segnaposto rimasti,
/// cercati nel testo come sono scritti. Ordinati e mai sovrapposti: dove due si toccano resta
/// quello che comincia prima (a parità, il più lungo).
fn segni_del_ritorno(ritorno: &tascabile_pseudonimi::Ritorno) -> Vec<(usize, usize, Segno)> {
    let mut segni: Vec<(usize, usize, Segno)> = ritorno.rimessi_dove.iter().map(|&(da, a)| (da, a, Segno::Rimesso)).collect();
    for (scritti, segno) in [(&ritorno.sconosciuti, Segno::Sconosciuto), (&ritorno.nei_link, Segno::NelLink), (&ritorno.sospetti, Segno::ScrittoMale)]
    {
        segni.extend(posti_di(&ritorno.testo, scritti).into_iter().map(|(da, a)| (da, a, segno)));
    }
    segni.sort_by_key(|&(da, a, _)| (da, std::cmp::Reverse(a)));
    let mut fine = 0;
    segni.retain(|&(da, a, _)| {
        let tieni = da >= fine && da < a && ritorno.testo.is_char_boundary(da) && ritorno.testo.is_char_boundary(a);
        if tieni {
            fine = a;
        }
        tieni
    });
    segni
}

/// Il passo «Testo pronto».
struct Pronto {
    /// Il testo coi segnaposto.
    testo: String,
    /// Il lavoro (la mappa salvata); None se non c'era nessun dato da nascondere.
    id: Option<String>,
    /// Quello che sembra ancora un dato personale (`residui`).
    residui: Vec<Trovato>,
    /// Dove stanno i segnaposto, per farli vedere.
    segnaposti: Vec<(usize, usize)>,
    /// Il testo è uscito (copiato o condiviso): tornando a controllare la sua mappa resta.
    uscito: bool,
    /// Quando è stata creata la mappa, quanti dati tiene e le iniziali del primo nome, per il
    /// suo «Rimetti i dati».
    creata: u64,
    dati: usize,
    iniziali: TestoRiservato,
}

/// Il passo «Controlla»: la revisione e i conteggi per tipo, rifatti a ogni tocco.
struct Controllo {
    revisione: Revisione,
    conteggi: Vec<(Tipo, usize)>,
}

impl Controllo {
    fn nuovo(revisione: Revisione) -> Self {
        let conteggi = conteggi(&revisione);
        Controllo { revisione, conteggi }
    }
}

/// Lo stato di «Nascondi i dati personali» nell'app.
#[derive(Default)]
pub(crate) struct Pseudonimi {
    /// La schermata da cui si è arrivati: Indietro dal primo passo torna lì.
    prima: Option<Schermata>,
    /// I passi fatti, l'ultimo sullo schermo; vuoto fuori dallo schermo.
    passi: Vec<Passo>,
    /// L'avviso è sullo schermo; `letto` se «Ho capito» c'è già stato (allora un tocco fuori o
    /// Indietro lo chiudono, se no si esce dallo schermo).
    avviso: bool,
    avviso_letto: bool,
    /// Il dialogo che chiede conferma, se è aperto.
    conferma: Option<Conferma>,
    /// Quante mappe ci sono sul disco, contate l'ultima volta (None: da contare): la riga delle
    /// Impostazioni non rilegge la cartella a ogni frame.
    lavori_sul_disco: Option<usize>,
    /// I paragrafi del testo visibili all'ultimo frame (per le prove, che toccano un carattere).
    disegnati: Vec<Disegnato>,
    /// Le mappe dei testi pronti lasciati senza farli uscire, da togliere al prossimo frame.
    da_togliere: Vec<String>,
    /// Quando si tolgono di nuovo le mappe scadute, anche senza entrare nello schermo: l'app può
    /// restare aperta per giorni (revisione finale del 12/12, R7). None: al primo passo.
    prossima_pulizia: Option<std::time::Instant>,
    /// Per le prove: un tetto più basso di [`MASSIMO_BYTE_PER_USCIRE`], per non scrivere testi di
    /// centinaia di kilobyte.
    #[cfg(test)]
    tetto_di_prova: Option<usize>,
}

/// Un lavoro aperto: una mappa salvata e non scaduta, per l'elenco di «Rimetti i dati».
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LavoroSalvato {
    /// Il nome del file senza `.json`: 16 cifre esadecimali a caso, che non dicono niente.
    pub(crate) id: String,
    /// Quando è stata creata la mappa, in secondi dall'epoca.
    pub(crate) creata: u64,
    /// Quanti dati diversi tiene.
    pub(crate) dati: usize,
    /// Le iniziali del primo nome nascosto («Z. K.»), per riconoscere il lavoro nell'elenco: due
    /// lavori dello stesso minuto, di due pazienti, hanno la stessa data e la stessa ora. In un
    /// tipo che non le stampa in un `{:?}`.
    pub(crate) iniziali: TestoRiservato,
}

/// Le iniziali del primo nome di una mappa, al più tre: «Zanzibar Kilimangiaro» dà «Z. K.».
/// Vuote se la mappa non ha nomi.
fn iniziali_del_primo_nome(mappa: &Mappa) -> String {
    let Some(nome) = mappa.voci().iter().find(|v| v.tipo() == Tipo::Nome) else { return String::new() };
    let iniziali: Vec<String> = nome
        .valore()
        .split_whitespace()
        .filter_map(|parola| parola.chars().find(|c| c.is_alphabetic()))
        .take(3)
        .map(|c| format!("{}.", c.to_uppercase()))
        .collect();
    iniziali.join(" ")
}

/// La riga sotto il titolo di un lavoro: le iniziali, se ci sono, poi i dati e la scadenza.
fn sotto_del_lavoro(l: &LavoroSalvato, adesso: u64) -> String {
    let dati = dati_e_scadenza(l, adesso);
    if l.iniziali.testo().is_empty() { dati } else { format!("{} · {dati}", l.iniziali.testo()) }
}

/// Il numero più alto dei segnaposto dei lavori aperti: un lavoro nuovo numera da lì in su
/// (revisione dello schermo del 12/12, M4). Se ogni lavoro ripartisse da `[NOME_1]`, la risposta
/// scritta per un paziente, rimessa nel lavoro di un altro, darebbe i dati dell'altro senza nessun
/// avviso; così quei segnaposto non sono di questo lavoro, e il ritorno li segna in rosso.
fn numero_piu_alto_dei_lavori(cartella_app: &Path, adesso: u64) -> u32 {
    id_nella_cartella(cartella_app)
        .iter()
        .filter_map(|id| rileggi(cartella_app, id).filter(|m| !m.scaduta(adesso)))
        .filter_map(|m| m.voci().iter().map(|v| v.numero()).max())
        .max()
        .unwrap_or(0)
}

/// Ogni quanto, con l'app aperta, si tolgono le mappe scadute.
const OGNI_QUANTO_LA_PULIZIA: std::time::Duration = std::time::Duration::from_secs(3600);

/// Il file, nella cartella privata dell'app, col numero più alto dato finora a un segnaposto.
const FILE_DEL_NUMERO: &str = "pseudonimi-ultimo-numero";

/// Il numero più alto dato finora a un segnaposto, ricordato sul disco (zero se non c'è o non si
/// legge). I numeri non ripartono quando i lavori se ne vanno (revisione finale del 12/12, R3):
/// una risposta arrivata dopo che il suo lavoro è scaduto o è stato eliminato, rimessa in un
/// lavoro più nuovo, troverebbe gli stessi numeri e prenderebbe i dati di un'altra persona senza
/// niente in rosso. È solo un numero: non dice niente di nessuno, e «Cancella i dati nascosti»
/// lo lascia.
fn numero_ricordato(cartella_app: &Path) -> u32 {
    std::fs::read_to_string(cartella_app.join(FILE_DEL_NUMERO)).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// Ricorda `numero`, se è più alto di quello ricordato. Se non si riesce a scriverlo lo dice la
/// diagnosi: finché il lavoro resta aperto i suoi numeri contano lo stesso.
fn ricorda_il_numero(cartella_app: &Path, numero: u32) {
    if numero <= numero_ricordato(cartella_app) {
        return;
    }
    if let Err(e) = tascabile_word::salva::scrivi_atomico(&cartella_app.join(FILE_DEL_NUMERO), numero.to_string().as_bytes()) {
        diagnosi(format!("pseudonimi: numero dei segnaposto non ricordato ({:?})", e.kind()));
    }
}

/// Quante cifre esadecimali ha un id: 64 bit a caso.
const CIFRE_DELL_ID: usize = 16;

/// La cartella delle mappe.
fn cartella_delle_mappe(cartella_app: &Path) -> PathBuf {
    cartella_app.join(CARTELLA_MAPPE)
}

/// Un id come li scrive [`salva_mappa`]: solo così un nome entra nel percorso, e non ne esce.
fn id_valido(id: &str) -> bool {
    id.len() == CIFRE_DELL_ID && id.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Il file della mappa `id`, se l'id è dei nostri.
fn file_della_mappa(cartella_app: &Path, id: &str) -> Option<PathBuf> {
    id_valido(id).then(|| cartella_delle_mappe(cartella_app).join(format!("{id}.json")))
}

/// Gli id delle mappe nella cartella (i file `<id>.json`); gli altri file non si guardano.
fn id_nella_cartella(cartella_app: &Path) -> Vec<String> {
    let Ok(voci) = std::fs::read_dir(cartella_delle_mappe(cartella_app)) else { return Vec::new() };
    voci.flatten()
        .filter(|v| v.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|v| v.file_name().to_str()?.strip_suffix(".json").filter(|id| id_valido(id)).map(str::to_string))
        .collect()
}

/// La mappa del file `id`, letta con un tetto ai byte prima di leggerla: un file manomesso o
/// enorme non riempie la memoria. L'errore non porta niente del file.
fn rileggi(cartella_app: &Path, id: &str) -> Option<Mappa> {
    let file = file_della_mappa(cartella_app, id)?;
    let byte = std::fs::metadata(&file).ok()?.len();
    if byte > MASSIMO_BYTE_MAPPA as u64 {
        return None;
    }
    Mappa::da_json(&std::fs::read_to_string(&file).ok()?).ok()
}

/// Toglie il file della mappa `id`, se c'è.
fn togli(cartella_app: &Path, id: &str) -> io::Result<()> {
    let Some(file) = file_della_mappa(cartella_app, id) else { return Ok(()) };
    match std::fs::remove_file(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        altro => altro,
    }
}

/// Salva la mappa in un file nuovo, tutto o niente (temporaneo accanto, poi il rename);
/// restituisce l'id del lavoro. La mappa non esce mai dalla cartella privata dell'app.
pub(crate) fn salva_mappa(cartella_app: &Path, mappa: &Mappa) -> io::Result<String> {
    let cartella = cartella_delle_mappe(cartella_app);
    std::fs::create_dir_all(&cartella)?;
    let mut caso = [0u8; CIFRE_DELL_ID / 2];
    // Due tentativi bastano: 64 bit a caso non si ripetono.
    for _ in 0..2 {
        getrandom::fill(&mut caso).map_err(|_| io::Error::other("numero a caso non disponibile"))?;
        let id: String = caso.iter().map(|b| format!("{b:02x}")).collect();
        let file = cartella.join(format!("{id}.json"));
        if file.exists() {
            continue;
        }
        tascabile_word::salva::scrivi_atomico(&file, mappa.in_json().as_bytes())?;
        return Ok(id);
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}

/// I lavori aperti, dal più recente: le mappe che si rileggono e non sono scadute. Un file
/// rovinato non ferma l'elenco: si salta (all'avvio lo toglie [`togli_scadute`]).
pub(crate) fn lavori(cartella_app: &Path, adesso: u64) -> Vec<LavoroSalvato> {
    let mut elenco: Vec<LavoroSalvato> = id_nella_cartella(cartella_app)
        .into_iter()
        .filter_map(|id| {
            let mappa = rileggi(cartella_app, &id).filter(|m| !m.scaduta(adesso))?;
            let iniziali = TestoRiservato::nuovo(iniziali_del_primo_nome(&mappa));
            Some(LavoroSalvato { id, creata: mappa.creata(), dati: mappa.voci().len(), iniziali })
        })
        .collect();
    elenco.sort_by(|a, b| b.creata.cmp(&a.creata).then_with(|| a.id.cmp(&b.id)));
    elenco
}

/// La mappa del lavoro `id`, se c'è, si rilegge e non è scaduta; una scaduta si toglie subito,
/// prima di usarla.
pub(crate) fn leggi_mappa(cartella_app: &Path, id: &str, adesso: u64) -> Option<Mappa> {
    let mappa = rileggi(cartella_app, id)?;
    if mappa.scaduta(adesso) {
        let _ = togli(cartella_app, id);
        return None;
    }
    Some(mappa)
}

/// All'avvio: via le mappe scadute e quelle che non si rileggono (un dato in chiaro che non
/// serve più a niente). Restituisce quante.
pub(crate) fn togli_scadute(cartella_app: &Path, adesso: u64) -> usize {
    id_nella_cartella(cartella_app)
        .into_iter()
        .filter(|id| rileggi(cartella_app, id).is_none_or(|m| m.scaduta(adesso)))
        .filter(|id| togli(cartella_app, id).is_ok())
        .count()
}

/// Tutte le mappe via («Cancella i dati nascosti» delle Impostazioni). Restituisce quante. Un
/// file che non si toglie non ferma gli altri (revisione dello schermo del 12/12, B4): si va fino
/// in fondo, e alla fine l'errore è quello del primo che è rimasto.
pub(crate) fn togli_tutte(cartella_app: &Path) -> io::Result<usize> {
    let mut tolte = 0;
    let mut rimasto = None;
    for id in id_nella_cartella(cartella_app) {
        match togli(cartella_app, &id) {
            Ok(()) => tolte += 1,
            Err(e) => {
                rimasto.get_or_insert(e);
            }
        }
    }
    rimasto.map_or(Ok(tolte), Err)
}

/// Via le mappe scadute o rovinate, adesso, con una riga nella diagnosi (solo quante). L'app può
/// restare viva per giorni senza ripartire: non basta farlo all'avvio.
fn togli_le_scadute_adesso(cartella_app: &Path) {
    let tolte = togli_scadute(cartella_app, crate::adesso());
    if tolte > 0 {
        diagnosi(format!("pseudonimi: mappe scadute o rovinate tolte: {tolte}"));
    }
}

impl Pseudonimi {
    /// Quante mappe ci sono sul disco (contate una volta, poi ricordate finché una non si crea o
    /// non si toglie).
    pub(crate) fn lavori_sul_disco(&mut self, cartella_app: &Path) -> usize {
        *self.lavori_sul_disco.get_or_insert_with(|| {
            // Prima via quelle scadute: non sono lavori aperti, e non devono restare sul disco
            // finché l'app non riparte (revisione dello schermo del 12/12, M2).
            togli_le_scadute_adesso(cartella_app);
            id_nella_cartella(cartella_app).len()
        })
    }

    /// Le mappe sul disco vanno ricontate (si entra nelle Impostazioni: intanto può esserne
    /// scaduta una).
    pub(crate) fn da_ricontare(&mut self) {
        self.lavori_sul_disco = None;
    }

    /// Quanti byte può avere al più un testo che entra nello schermo o ne esce.
    fn tetto(&self) -> usize {
        #[cfg(test)]
        if let Some(tetto) = self.tetto_di_prova {
            return tetto;
        }
        MASSIMO_BYTE_PER_USCIRE
    }

    /// «Cancella i dati nascosti» toccato nelle Impostazioni: prima si chiede.
    pub(crate) fn chiedi_cancella_tutto(&mut self) {
        self.conferma = Some(Conferma::CancellaTutto);
    }

    /// Uscendo dallo schermo: il testo, le scelte e le risposte se ne vanno con lui.
    pub(crate) fn lascia(&mut self) {
        for passo in self.passi.drain(..) {
            if let Passo::Pronto(p) = passo {
                self.da_togliere.extend(p.id.filter(|_| !p.uscito));
            }
        }
        self.avviso = false;
        self.disegnati.clear();
    }

    /// Il testo del passo sullo schermo, quello dei paragrafi disegnati.
    fn testo_sullo_schermo(&self) -> Option<&str> {
        match self.passi.last() {
            Some(Passo::Controlla(c)) => Some(c.revisione.testo()),
            Some(Passo::Pronto(p)) => Some(&p.testo),
            Some(Passo::Rimetti(r)) => r.ritorno.as_ref().map(|r| r.testo.as_str()),
            _ => None,
        }
    }

    /// Per le prove: il testo coi dati rimessi, se è sullo schermo.
    #[cfg(test)]
    fn testo_rimesso(&self) -> Option<&str> {
        match self.passi.last() {
            Some(Passo::Rimetti(r)) => r.ritorno.as_ref().map(|r| r.testo.as_str()),
            _ => None,
        }
    }

    /// Per le prove: il testo pronto, se è sullo schermo.
    #[cfg(test)]
    fn testo_pronto(&self) -> Option<&str> {
        match self.passi.last() {
            Some(Passo::Pronto(p)) => Some(&p.testo),
            _ => None,
        }
    }

    /// Per le prove: il testo che si sta controllando.
    #[cfg(test)]
    fn testo_in_revisione(&self) -> Option<&str> {
        match self.passi.last() {
            Some(Passo::Controlla(c)) => Some(c.revisione.testo()),
            _ => None,
        }
    }

    /// Per le prove: le scelte del testo che si sta controllando.
    #[cfg(test)]
    fn scelte_in_revisione(&self) -> Vec<tascabile_pseudonimi::Trovato> {
        match self.passi.last() {
            Some(Passo::Controlla(c)) => c.revisione.scelte().to_vec(),
            _ => Vec::new(),
        }
    }

    /// Per le prove: il testo di un PDF si sta leggendo.
    #[cfg(test)]
    fn legge(&self) -> bool {
        matches!(self.passi.last(), Some(Passo::Lettura(_)))
    }
}

impl TascabileApp {
    /// All'avvio: via le mappe scadute o rovinate, con una riga nella diagnosi (solo quante).
    pub(crate) fn pulisci_le_mappe(cartella_app: &Path) {
        let tolte = togli_scadute(cartella_app, crate::adesso());
        if tolte > 0 {
            diagnosi(format!("pseudonimi: mappe scadute o rovinate tolte all'avvio: {tolte}"));
        }
    }

    /// I dialoghi di «Nascondi i dati personali», sopra qualunque schermata.
    pub(crate) fn mostra_dialoghi_pseudonimi(&mut self, ctx: &egui::Context) {
        if self.schermata == Schermata::Pseudonimi && self.pseudonimi.avviso {
            self.mostra_avviso_pseudonimi(ctx);
        }
        let Some(conferma) = self.pseudonimi.conferma.clone() else { return };
        let risposta = match conferma {
            Conferma::CancellaTutto => Dialogo::new(egui::Id::new("pseudonimi_cancella_tutto"), CANCELLARE_I_DATI_NASCOSTI)
                .testo(SPIEGA_CANCELLA_TUTTO)
                .pulsante(ANNULLA, Peso::Testo)
                .pulsante(CANCELLA, Peso::Principale)
                .mostra(ctx),
            Conferma::Elimina(_) => Dialogo::new(egui::Id::new("pseudonimi_elimina"), ELIMINARE_IL_LAVORO)
                .testo(SPIEGA_ELIMINA)
                .pulsante(ANNULLA, Peso::Testo)
                .pulsante(ELIMINA, Peso::Principale)
                .mostra(ctx),
            // Il pulsante in evidenza è quello che non manda niente.
            Conferma::Esci(come, quanti) => Dialogo::new(egui::Id::new("pseudonimi_esci"), MANDARE_LO_STESSO)
                .testo(&tascabile_touch::tf!(FORSE_RESTA, quanti))
                .pulsante(if come == Uscire::Copia { COPIA_LO_STESSO } else { CONDIVIDI_LO_STESSO }, Peso::Testo)
                .pulsante(ANNULLA, Peso::Principale)
                .mostra(ctx),
        };
        match (risposta, conferma) {
            (None, _) => {}
            (Some(RispostaDialogo::Pulsante(0)), Conferma::Esci(come, _)) => {
                self.pseudonimi.conferma = None;
                diagnosi("pseudonimi: dati da guardare, esce lo stesso");
                self.esce_il_testo_pronto(come);
            }
            (Some(RispostaDialogo::Pulsante(1)), Conferma::CancellaTutto) => {
                self.pseudonimi.conferma = None;
                self.cancella_tutti_i_dati_nascosti();
            }
            (Some(RispostaDialogo::Pulsante(1)), Conferma::Elimina(id)) => {
                self.pseudonimi.conferma = None;
                self.elimina_il_lavoro(&id);
            }
            (Some(_), _) => self.pseudonimi.conferma = None,
        }
    }

    /// «Copia» o «Condividi» nel testo pronto. Coi dati «da guardare» in rosso prima si chiede
    /// (revisione dello schermo del 12/12, B1): il testo non esce al primo tocco.
    fn chiede_di_uscire(&mut self, come: Uscire) {
        let Some(Passo::Pronto(p)) = self.pseudonimi.passi.last() else { return };
        if p.residui.is_empty() {
            self.esce_il_testo_pronto(come);
        } else {
            diagnosi(format!("pseudonimi: dati da guardare: {}, chiesto prima di uscire", p.residui.len()));
            self.pseudonimi.conferma = Some(Conferma::Esci(come, p.residui.len()));
        }
    }

    fn esce_il_testo_pronto(&mut self, come: Uscire) {
        match come {
            Uscire::Copia => self.copia_il_testo_pronto(),
            Uscire::Condividi => self.condividi_il_testo_pronto(),
        }
    }

    /// L'avviso della sezione 10: «Ho capito» lo chiude e, la prima volta, lo ricorda; un tocco
    /// fuori lo chiude solo se era già stato letto.
    fn mostra_avviso_pseudonimi(&mut self, ctx: &egui::Context) {
        let risposta =
            Dialogo::new(egui::Id::new("pseudonimi_avviso"), AVVISO_TITOLO).testo(AVVISO_TESTO).pulsante(HO_CAPITO, Peso::Principale).mostra(ctx);
        match risposta {
            Some(RispostaDialogo::Pulsante(_)) => {
                self.pseudonimi.avviso = false;
                if !self.pseudonimi.avviso_letto {
                    self.pseudonimi.avviso_letto = true;
                    match impostazioni::scrivi_avviso_pseudonimi(&self.piattaforma.cartella_app()) {
                        Ok(()) => diagnosi("pseudonimi: avviso letto"),
                        Err(e) => diagnosi(format!("pseudonimi: avviso letto, non ricordato ({:?})", e.kind())),
                    }
                }
            }
            Some(RispostaDialogo::Fuori) if self.pseudonimi.avviso_letto => self.pseudonimi.avviso = false,
            _ => {}
        }
    }

    /// Tutte le mappe via, dopo la conferma.
    fn cancella_tutti_i_dati_nascosti(&mut self) {
        self.pseudonimi.lavori_sul_disco = None;
        match togli_tutte(&self.piattaforma.cartella_app()) {
            Ok(n) => {
                diagnosi(format!("pseudonimi: mappe cancellate dalle impostazioni: {n}"));
                self.avviso_breve.avvisa(DATI_NASCOSTI_CANCELLATI);
            }
            Err(e) => {
                let rimaste = id_nella_cartella(&self.piattaforma.cartella_app()).len();
                diagnosi(format!("pseudonimi: mappe non cancellate, {rimaste} rimaste ({:?})", e.kind()));
                self.errore = Some(crate::Errore { titolo: CANCELLA_DATI_NASCOSTI, testo: NON_CANCELLATI.to_string() });
            }
        }
    }

    /// Al blocco dell'app: i dialoghi dello schermo si chiudono (dietro il blocco non resta aperto
    /// niente). Lo schermo non ha campi con la tastiera: il testo arriva dagli appunti.
    pub(crate) fn pseudonimi_al_blocco(&mut self) {
        if self.pseudonimi.conferma.take().is_some() {
            diagnosi("pseudonimi: conferma chiusa dal blocco");
        }
    }

    /// Indietro con un dialogo dello schermo aperto: si chiude (vero). L'avviso non ancora letto
    /// non si chiude: senza «Ho capito» si esce dallo schermo.
    pub(crate) fn indietro_pseudonimi(&mut self) -> bool {
        if self.pseudonimi.conferma.take().is_some() {
            return true;
        }
        if self.schermata == Schermata::Pseudonimi && std::mem::take(&mut self.pseudonimi.avviso) {
            if !self.pseudonimi.avviso_letto {
                diagnosi("pseudonimi: avviso non letto, fuori");
                self.esci_dai_pseudonimi();
            }
            return true;
        }
        false
    }

    /// Entra nello schermo col passo `passo`: la tastiera, il ponte e i menu del documento si
    /// chiudono (il documento resta aperto, sotto); la prima volta l'avviso.
    fn entra_nei_pseudonimi(&mut self, passo: Passo) {
        if self.piattaforma.keyboard_visible() {
            self.piattaforma.hide_keyboard();
        }
        self.fuoco_al_documento();
        if let Some(e) = self.editor_mut() {
            e.ponte.chiudi();
        }
        self.chiudi_sopra_l_editor();
        if self.schermata != Schermata::Pseudonimi {
            self.pseudonimi.prima = Some(self.schermata);
        }
        let letto = impostazioni::leggi_avviso_pseudonimi(&self.piattaforma.cartella_app());
        self.pseudonimi.passi = vec![passo];
        self.pseudonimi.avviso_letto = letto;
        self.pseudonimi.avviso = !letto;
        self.vai(Schermata::Pseudonimi);
    }

    /// Esce dallo schermo, verso la schermata da cui si era arrivati (la Home, se il documento di
    /// allora non c'è più).
    fn esci_dai_pseudonimi(&mut self) {
        let prima = match self.pseudonimi.prima.take() {
            Some(Schermata::Editor) if self.aperto.is_none() => Schermata::Home,
            Some(Schermata::Pdf) if self.pdf.is_none() => Schermata::Home,
            Some(Schermata::Pseudonimi) | None => Schermata::Home,
            Some(s) => s,
        };
        if let Some(Passo::Lettura(l)) = self.pseudonimi.passi.last() {
            l.ferma();
        }
        self.vai(prima);
    }

    /// Il passo «Controlla» per `testo`, arrivato `da` (per la diagnosi); None (e l'avviso) se
    /// il testo è vuoto o troppo lungo.
    fn passo_controlla(&mut self, testo: &str, da: &str) -> Option<Passo> {
        if testo.trim().is_empty() {
            diagnosi(format!("pseudonimi: {da}, senza testo"));
            self.avviso_breve.avvisa(SENZA_TESTO);
            return None;
        }
        // Un testo che poi non starebbe negli appunti non si comincia nemmeno.
        if testo.len() > self.pseudonimi.tetto() {
            diagnosi(format!("pseudonimi: {da}, testo oltre il tetto degli appunti"));
            self.errore = Some(Errore { titolo: NASCONDI, testo: TROPPO_LUNGO.to_string() });
            return None;
        }
        diagnosi(format!("pseudonimi: {da}, {} byte", testo.len()));
        match Revisione::nuova(testo) {
            // Più dati diversi di quanti la libreria ne tiene: quelli in più andrebbero all'IA in
            // chiaro. Il rimedio è lo stesso di un testo troppo lungo: prenderne una parte.
            Ok(r) if r.valori_fuori_dal_tetto() > 0 => {
                diagnosi(format!("pseudonimi: troppi dati diversi, {} fuori dal tetto", r.valori_fuori_dal_tetto()));
                self.errore = Some(Errore { titolo: NASCONDI, testo: TROPPO_LUNGO.to_string() });
                None
            }
            Ok(r) => {
                diagnosi(format!("pseudonimi: dati trovati: {}", conteggio_per_la_diagnosi(r.scelte())));
                Some(Passo::Controlla(Controllo::nuovo(r)))
            }
            Err(_) => {
                diagnosi("pseudonimi: testo troppo lungo");
                self.errore = Some(Errore { titolo: NASCONDI, testo: TROPPO_LUNGO.to_string() });
                None
            }
        }
    }

    /// Per le prove: il punto dello schermo al centro del carattere che mostra il byte `byte` del
    /// testo del passo sullo schermo, com'era all'ultimo frame.
    #[doc(hidden)]
    pub fn byte_sullo_schermo_di_prova(&self, byte: usize) -> Option<egui::Pos2> {
        let testo = self.pseudonimi.testo_sullo_schermo()?;
        self.pseudonimi.disegnati.iter().find_map(|d| {
            let car = d.carattere_del_byte(testo, byte)?;
            let sinistra = d.galley.pos_from_cursor(egui::text::CCursor::new(car));
            let destra = d.galley.pos_from_cursor(egui::text::CCursor::new(car + 1));
            let x =
                if (destra.center().y - sinistra.center().y).abs() < 1.0 { (sinistra.left() + destra.left()) / 2.0 } else { sinistra.left() + 2.0 };
            Some(d.rect.min + vec2(x, sinistra.center().y))
        })
    }

    /// Per le schermate: un testo negli appunti finti del PC, come se lo si fosse copiato in
    /// un'altra app (la risposta dell'IA).
    #[doc(hidden)]
    #[cfg(not(target_os = "android"))]
    pub fn appunti_di_prova(&self, testo: &str) {
        self.piattaforma.copia_testo(testo);
    }

    /// «Nascondi i dati personali» nel «Nuovo» della Home: l'inizio, con «Incolla un testo».
    pub(crate) fn pseudonimi_dalla_home(&mut self) {
        diagnosi("pseudonimi: dalla home");
        togli_le_scadute_adesso(&self.piattaforma.cartella_app());
        self.pseudonimi.lavori_sul_disco = None;
        let lavori = lavori(&self.piattaforma.cartella_app(), crate::adesso());
        self.entra_nei_pseudonimi(Passo::Inizio(lavori));
    }

    /// «Incolla un testo»: il testo degli appunti, da controllare.
    fn incolla_un_testo(&mut self) {
        let testo = self.piattaforma.incolla_testo().filter(|t| !t.trim().is_empty());
        let Some(testo) = testo else {
            self.avviso_breve.avvisa(APPUNTI_VUOTI);
            return;
        };
        // Negli appunti non resta il testo di partenza, coi dati (revisione dello schermo del
        // 12/12, M3): nell'app dell'IA la tastiera lo proporrebbe a un tocco. Anche quando il testo
        // non si prende perché è troppo lungo (revisione finale, R6): lo dice l'errore.
        let passo = self.passo_controlla(&testo, "dagli appunti");
        self.piattaforma.copia_testo("");
        if let Some(passo) = passo {
            self.pseudonimi.passi.push(passo);
            self.avviso_breve.avvisa(APPUNTI_SVUOTATI);
        }
    }

    /// «Nascondi i dati personali» nel menu di un documento Word: il suo testo come si legge (il
    /// documento non cambia).
    pub(crate) fn pseudonimi_dal_word(&mut self) {
        let Some(e) = self.editor() else { return };
        let testo = tascabile_word::editor::testo_del_documento(&e.s);
        if let Some(passo) = self.passo_controlla(&testo, "dal word") {
            self.entra_nei_pseudonimi(passo);
        }
    }

    /// «Nascondi i dati personali» nel menu di un PDF: il testo delle pagine, letto sul suo
    /// thread dal PDF com'è adesso. Coi rettangoli di Oscura non applicati non si parte.
    pub(crate) fn pseudonimi_dal_pdf(&mut self, ctx: &egui::Context) {
        if self.oscura_da_applicare() {
            return;
        }
        let Some(p) = self.pdf.as_ref() else { return };
        let stato = p.motore.stato();
        let (byte, password) = (stato.display.clone(), stato.configurazione.password.clone());
        let lavoro = Lavoro::avvia("pdf-testo", ctx, move |_| {
            let pdf = tascabile_pdf::Pdf::apri_condiviso(byte, password.as_deref()).map_err(|_| "apertura")?;
            let pagine = pdf.testo_delle_pagine();
            Ok((pagine.len(), pagine.join("\n\n")))
        });
        match lavoro {
            Some(l) => self.entra_nei_pseudonimi(Passo::Lettura(l)),
            None => self.errore = Some(Errore { titolo: NASCONDI, testo: PDF_NON_LETTO.to_string() }),
        }
    }

    /// A ogni frame: le mappe dei testi mai usciti, lasciando lo schermo; il testo del PDF, se è
    /// pronto. Senza testo si torna al lettore, con l'errore che rimanda a «Riconosci testo».
    pub(crate) fn passo_pseudonimi(&mut self) {
        self.togli_le_mappe_mai_usate();
        // Ogni ora, via le mappe scadute, anche senza entrare nello schermo o nelle Impostazioni
        // (revisione finale del 12/12, R7). All'avvio le ha già tolte `pulisci_le_mappe`.
        let ora = std::time::Instant::now();
        if self.pseudonimi.prossima_pulizia.is_none_or(|quando| ora >= quando) {
            if self.pseudonimi.prossima_pulizia.is_some() {
                togli_le_scadute_adesso(&self.piattaforma.cartella_app());
                self.pseudonimi.lavori_sul_disco = None;
            }
            self.pseudonimi.prossima_pulizia = Some(ora + OGNI_QUANTO_LA_PULIZIA);
        }
        let Some(Passo::Lettura(l)) = self.pseudonimi.passi.last() else { return };
        let Some(esito) = l.esito() else { return };
        self.pseudonimi.passi.pop();
        match esito {
            Some(Ok((pagine, testo))) if testo.trim().is_empty() => {
                diagnosi(format!("pseudonimi: dal pdf, {pagine} pagine, senza testo"));
                self.esci_dai_pseudonimi();
                self.errore = Some(Errore { titolo: PDF_SENZA_TESTO, testo: SPIEGA_PDF_SENZA_TESTO.to_string() });
            }
            Some(Ok((pagine, testo))) => match self.passo_controlla(&testo, &format!("dal pdf, {pagine} pagine")) {
                Some(passo) => self.pseudonimi.passi.push(passo),
                None => self.esci_dai_pseudonimi(),
            },
            Some(Err(genere)) => {
                diagnosi(format!("pseudonimi: testo del pdf non letto ({genere})"));
                self.esci_dai_pseudonimi();
                self.errore = Some(Errore { titolo: NASCONDI, testo: PDF_NON_LETTO.to_string() });
            }
            None => {
                diagnosi("pseudonimi: lettura del pdf fermata");
                self.esci_dai_pseudonimi();
            }
        }
    }

    /// Indietro nello schermo, senza dialoghi aperti: il passo di prima, o fuori dal primo. Un
    /// testo pronto mai uscito si lascia con la sua mappa, che non serve a nessuno.
    pub(crate) fn indietro_nei_pseudonimi(&mut self) {
        if self.pseudonimi.passi.len() > 1 {
            if let Some(Passo::Pronto(p)) = self.pseudonimi.passi.pop() {
                self.pseudonimi.da_togliere.extend(p.id.filter(|_| !p.uscito));
            }
            diagnosi("pseudonimi: indietro di un passo");
            self.togli_le_mappe_mai_usate();
            self.rileggi_i_lavori();
        } else {
            self.esci_dai_pseudonimi();
        }
    }

    /// Le mappe dei testi pronti lasciati senza farli uscire: via.
    fn togli_le_mappe_mai_usate(&mut self) {
        if self.pseudonimi.da_togliere.is_empty() {
            return;
        }
        let cartella = self.piattaforma.cartella_app();
        let tolte = std::mem::take(&mut self.pseudonimi.da_togliere).iter().filter(|id| togli(&cartella, id).is_ok()).count();
        self.pseudonimi.lavori_sul_disco = None;
        diagnosi(format!("pseudonimi: mappe di testi mai usciti tolte: {tolte}"));
    }

    /// Lo schermo: la barra alta col nome, Indietro e il pulsante «i» dell'avviso; sotto il passo.
    pub(crate) fn mostra_pseudonimi(&mut self, ui: &mut egui::Ui) {
        let mut azione = None;
        let passi = &mut self.pseudonimi.passi;
        let disegnati = &mut self.pseudonimi.disegnati;
        disegnati.clear();
        egui::CentralPanel::no_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let barra = BarraAlta::new(NASCONDI).indietro("Indietro").azione(PulsanteIcona::new(icone::INFO, AVVISO)).mostra(ui);
            if barra.indietro {
                azione = Some(Azione::Indietro);
            } else if barra.azione == Some(0) {
                azione = Some(Azione::Avviso);
            }
            let dentro = match passi.last_mut() {
                Some(Passo::Inizio(lavori)) => mostra_inizio(ui, lavori),
                Some(Passo::Lettura(_)) => {
                    mostra_lettura(ui);
                    None
                }
                Some(Passo::Controlla(c)) => mostra_controlla(ui, c, disegnati),
                Some(Passo::Pronto(p)) => mostra_pronto(ui, p, disegnati),
                Some(Passo::Rimetti(r)) => mostra_rimetti(ui, r, disegnati),
                None => None,
            };
            if azione.is_none() {
                azione = dentro;
            }
        });
        match azione {
            Some(Azione::Indietro) => self.indietro_nei_pseudonimi(),
            Some(Azione::Avviso) => {
                diagnosi("pseudonimi: avviso dal pulsante");
                self.pseudonimi.avviso = true;
            }
            Some(Azione::Incolla) => self.incolla_un_testo(),
            Some(Azione::Tocca(byte)) => self.tocca_nel_testo(byte),
            Some(Azione::Avanti) => self.avanti_al_testo_pronto(),
            Some(Azione::Copia) => self.chiede_di_uscire(Uscire::Copia),
            Some(Azione::Condividi) => self.chiede_di_uscire(Uscire::Condividi),
            Some(Azione::TornaAControllare) => self.indietro_nei_pseudonimi(),
            Some(Azione::ApriLavoro(lavoro)) => self.apri_il_lavoro(lavoro),
            Some(Azione::EliminaLavoro(id)) => self.pseudonimi.conferma = Some(Conferma::Elimina(id)),
            Some(Azione::IncollaRisposta) => self.incolla_la_risposta(),
            Some(Azione::CopiaRisposta) => self.copia_la_risposta(),
            Some(Azione::ApriComeDocumento) => self.apri_la_risposta_come_documento(),
            None => {}
        }
    }

    /// «Avanti»: il testo coi segnaposto e la mappa, salvata prima di mostrarlo (se non si salva,
    /// il testo non è pronto: senza la mappa i dati non tornerebbero). Poi il secondo controllo,
    /// `residui`, su quello che uscirà.
    fn avanti_al_testo_pronto(&mut self) {
        let tetto = self.pseudonimi.tetto();
        let Some(Passo::Controlla(c)) = self.pseudonimi.passi.last() else { return };
        let adesso = crate::adesso();
        let cartella = self.piattaforma.cartella_app();
        // I numeri cominciano dopo quelli dei lavori aperti e dopo il più alto mai dato.
        let dopo = numero_piu_alto_dei_lavori(&cartella, adesso).max(numero_ricordato(&cartella));
        let fatto = c.revisione.pseudonimizza_da(adesso, dopo);
        // Coi segnaposto il testo può allungarsi; e un valore che la libreria non ha potuto
        // tenere andrebbe fuori in chiaro. In tutti e due i casi il testo non è pronto, e la
        // mappa non si scrive.
        if fatto.testo.len() > tetto || c.revisione.valori_fuori_dal_tetto() > 0 {
            diagnosi("pseudonimi: testo pronto oltre il tetto degli appunti");
            self.errore = Some(Errore { titolo: NASCONDI, testo: TROPPO_LUNGO.to_string() });
            return;
        }
        let id = if fatto.mappa.voci().is_empty() {
            None
        } else {
            match salva_mappa(&self.piattaforma.cartella_app(), &fatto.mappa) {
                Ok(id) => Some(id),
                Err(e) => {
                    diagnosi(format!("pseudonimi: mappa non salvata ({:?})", e.kind()));
                    self.errore = Some(Errore { titolo: NASCONDI, testo: MAPPA_NON_SALVATA.to_string() });
                    return;
                }
            }
        };
        self.pseudonimi.lavori_sul_disco = None;
        if let Some(numero) = fatto.mappa.voci().iter().map(|v| v.numero()).max() {
            ricorda_il_numero(&cartella, numero);
        }
        // Il secondo controllo cerca anche i valori della mappa rimasti in chiaro: una scelta
        // tolta con un tocco, o un dato scritto in un modo che la prima ricerca non ha visto.
        let residui = tascabile_pseudonimi::residui_con_la_mappa(&fatto.testo, &fatto.mappa);
        let segnaposti = posti_dei_segnaposto(&fatto.testo, &fatto.mappa);
        diagnosi(format!(
            "pseudonimi: testo pronto, {} byte, dati nella mappa: {}, da guardare: {}",
            fatto.testo.len(),
            fatto.mappa.voci().len(),
            residui.len()
        ));
        let (creata, dati) = (fatto.mappa.creata(), fatto.mappa.voci().len());
        let iniziali = TestoRiservato::nuovo(iniziali_del_primo_nome(&fatto.mappa));
        self.pseudonimi.passi.push(Passo::Pronto(Pronto { testo: fatto.testo, id, residui, segnaposti, uscito: false, creata, dati, iniziali }));
    }

    /// «Copia»: il testo pronto negli appunti (sensibili, che il telefono svuota dopo 2 minuti).
    fn copia_il_testo_pronto(&mut self) {
        let Some(Passo::Pronto(p)) = self.pseudonimi.passi.last_mut() else { return };
        p.uscito = true;
        diagnosi(format!("pseudonimi: testo copiato, {} byte", p.testo.len()));
        self.piattaforma.copia_testo(&p.testo);
        self.avviso_breve.avvisa(COPIATO);
    }

    /// «Condividi»: il testo pronto al foglio di condivisione, dal cancello del blocco
    /// (`manda_fuori`): con l'app bloccata non esce.
    pub(crate) fn condividi_il_testo_pronto(&mut self) {
        let Some(Passo::Pronto(p)) = self.pseudonimi.passi.last_mut() else { return };
        p.uscito = true;
        diagnosi(format!("pseudonimi: testo condiviso, {} byte", p.testo.len()));
        let uscita = crate::blocco::Uscita::Testo { testo: TestoRiservato::nuovo(p.testo.clone()), titolo: CONDIVIDI_IL_TESTO };
        self.manda_fuori(uscita);
    }

    /// Un lavoro dell'elenco (o quello del testo pronto): il suo «Rimetti i dati».
    fn apri_il_lavoro(&mut self, lavoro: LavoroSalvato) {
        diagnosi(format!("pseudonimi: rimetti i dati, lavoro con {} dati", lavoro.dati));
        self.pseudonimi.passi.push(Passo::Rimetti(Rimetti { lavoro, ritorno: None, segni: Vec::new() }));
    }

    /// «Elimina» confermato: la mappa del lavoro se ne va, e l'elenco si rilegge.
    fn elimina_il_lavoro(&mut self, id: &str) {
        let cartella = self.piattaforma.cartella_app();
        match togli(&cartella, id) {
            Ok(()) => diagnosi("pseudonimi: lavoro eliminato"),
            Err(e) => {
                diagnosi(format!("pseudonimi: lavoro non eliminato ({:?})", e.kind()));
                self.errore = Some(Errore { titolo: NASCONDI, testo: NON_CANCELLATI.to_string() });
            }
        }
        self.pseudonimi.lavori_sul_disco = None;
        self.rileggi_i_lavori();
    }

    /// L'elenco dei lavori dell'inizio, se è il passo sullo schermo, si rilegge dal disco.
    fn rileggi_i_lavori(&mut self) {
        if let Some(Passo::Inizio(elenco)) = self.pseudonimi.passi.last_mut() {
            togli_le_scadute_adesso(&self.piattaforma.cartella_app());
            self.pseudonimi.lavori_sul_disco = None;
            *elenco = lavori(&self.piattaforma.cartella_app(), crate::adesso());
        }
    }

    /// «Incolla la risposta»: la risposta dell'IA dagli appunti, coi valori rimessi dalla mappa
    /// (riletta e controllata adesso: una mappa scaduta non rimette niente e se ne va).
    fn incolla_la_risposta(&mut self) {
        let Some(Passo::Rimetti(r)) = self.pseudonimi.passi.last() else { return };
        let id = r.lavoro.id.clone();
        let Some(risposta) = self.piattaforma.incolla_testo().filter(|t| !t.trim().is_empty()) else {
            self.avviso_breve.avvisa(APPUNTI_VUOTI);
            return;
        };
        // Lo stesso tetto del testo che esce: la risposta coi dati si copia negli appunti.
        let tetto = self.pseudonimi.tetto();
        if risposta.len() > tetto {
            diagnosi("pseudonimi: risposta oltre il tetto degli appunti");
            self.errore = Some(Errore { titolo: RIMETTI_I_DATI, testo: TROPPO_LUNGO.to_string() });
            return;
        }
        let Some(mappa) = leggi_mappa(&self.piattaforma.cartella_app(), &id, crate::adesso()) else {
            diagnosi("pseudonimi: risposta, mappa scaduta o non letta");
            self.pseudonimi.lavori_sul_disco = None;
            self.errore = Some(Errore { titolo: RIMETTI_I_DATI, testo: LAVORO_SCADUTO.to_string() });
            self.pseudonimi.passi.pop();
            self.rileggi_i_lavori();
            return;
        };
        let ritorno = tascabile_pseudonimi::rimetti(&risposta, &mappa);
        if ritorno.testo.len() > tetto {
            diagnosi("pseudonimi: risposta coi dati oltre il tetto degli appunti");
            self.errore = Some(Errore { titolo: RIMETTI_I_DATI, testo: TROPPO_LUNGO.to_string() });
            return;
        }
        let segni = segni_del_ritorno(&ritorno);
        let quanti = |segno: Segno| segni.iter().filter(|s| s.2 == segno).count();
        diagnosi(format!(
            "pseudonimi: risposta, {} byte, rimessi {}, sconosciuti {}, nei link {}, scritti male {}, mai tornati {}{}",
            risposta.len(),
            ritorno.rimessi,
            quanti(Segno::Sconosciuto),
            quanti(Segno::NelLink),
            quanti(Segno::ScrittoMale),
            ritorno.mai_tornati.len(),
            if ritorno.troncato { ", troncata" } else { "" }
        ));
        if let Some(Passo::Rimetti(r)) = self.pseudonimi.passi.last_mut() {
            r.ritorno = Some(ritorno);
            r.segni = segni;
        }
    }

    /// «Copia» della risposta coi dati rimessi (appunti sensibili, svuotati dopo 2 minuti).
    fn copia_la_risposta(&mut self) {
        let Some(Passo::Rimetti(Rimetti { ritorno: Some(ritorno), .. })) = self.pseudonimi.passi.last() else { return };
        diagnosi(format!("pseudonimi: risposta coi dati copiata, {} byte", ritorno.testo.len()));
        self.piattaforma.copia_testo(&ritorno.testo);
        self.avviso_breve.avvisa(COPIATO);
    }

    /// «Apri come documento»: un documento Word nuovo con la risposta coi dati rimessi; prima, se
    /// il documento aperto ha modifiche, «Salvare le modifiche?», come quando lo si chiude.
    fn apri_la_risposta_come_documento(&mut self) {
        let Some(Passo::Rimetti(Rimetti { ritorno: Some(ritorno), .. })) = self.pseudonimi.passi.last() else { return };
        let testo = TestoRiservato::nuovo(ritorno.testo.clone());
        self.chiudi_poi(crate::Dopo::DocumentoDalTesto(testo));
    }

    /// Il documento nuovo con `testo`, un paragrafo per riga, già «da salvare»: chi esce se lo
    /// sente chiedere, e Salva chiede dove (è nuovo, non sovrascrive niente).
    pub(crate) fn apri_testo_come_documento(&mut self, testo: TestoRiservato) {
        use wordcraft_engine::doc::{CharProps, Paragraph, para_block};
        let mut s = tascabile_word::documento::nuovo();
        // `lines` toglie anche il ritorno a capo di Windows, che resterebbe invisibile in fondo a
        // ogni paragrafo.
        s.doc.body = testo.testo().lines().map(|riga| para_block(Paragraph::with_text(riga, CharProps::default()))).collect();
        s.doc.ensure_nonempty();
        s.dirty = true;
        diagnosi(format!("pseudonimi: risposta aperta come documento nuovo, {} byte", testo.testo().len()));
        self.cambia_documento(tascabile_word::editor::Editor::new(s, t(RISPOSTA_DELL_IA)));
    }

    /// Un tocco sul testo da controllare: un dato torna in chiaro, una parola si nasconde (con
    /// tutte le volte che compaiono); i conteggi si rifanno.
    fn tocca_nel_testo(&mut self, byte: usize) {
        let Some(Passo::Controlla(c)) = self.pseudonimi.passi.last_mut() else { return };
        let prima = c.revisione.scelte().len();
        c.revisione.tocca(byte);
        if c.revisione.scelte().len() == prima && c.revisione.scelte().iter().all(|s| s.a <= byte || byte < s.da) {
            // Uno spazio, un segno: niente cambia.
            return;
        }
        c.conteggi = conteggi(&c.revisione);
        diagnosi(format!("pseudonimi: tocco, dati scelti: {}", conteggio_per_la_diagnosi(c.revisione.scelte())));
    }
}

/// Quello che si è toccato nello schermo.
enum Azione {
    Indietro,
    /// Il pulsante «i»: l'avviso.
    Avviso,
    /// «Incolla un testo».
    Incolla,
    /// Un tocco sul testo, al byte del carattere sotto il dito.
    Tocca(usize),
    /// «Avanti»: il testo coi segnaposto.
    Avanti,
    Copia,
    Condividi,
    /// «Torna a controllare»: il passo di prima.
    TornaAControllare,
    /// Un lavoro dell'elenco, o «Rimetti i dati» dal testo pronto: il ritorno di quel lavoro.
    ApriLavoro(LavoroSalvato),
    /// L'icona del cestino di un lavoro dell'elenco (l'id).
    EliminaLavoro(String),
    IncollaRisposta,
    CopiaRisposta,
    ApriComeDocumento,
}

/// Il titolo di un passo, ai margini del testo.
fn titolo_del_passo(ui: &mut egui::Ui, testo: &str) {
    let ctx = ui.ctx().clone();
    margini(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(t(testo)).font(Carattere::Titolo.font(&ctx, 22.0)).color(tema::inchiostro())).wrap());
    });
}

/// Un paragrafo di spiegazione, grigio, ai margini del testo.
fn spiegazione(ui: &mut egui::Ui, testo: &str) {
    let ctx = ui.ctx().clone();
    margini(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(testo).font(Carattere::Testo.font(&ctx, 15.0)).color(tema::matita())).wrap());
    });
}

/// `contenuto` ai margini dello schermo, largo quanto lo spazio che resta.
fn margini<R>(ui: &mut egui::Ui, contenuto: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(tema::MARGINE_LARGO as i8, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contenuto(ui)
        })
        .inner
}

/// L'inizio, dalla Home: come si parte e «Incolla un testo».
fn mostra_inizio(ui: &mut egui::Ui, lavori: &[LavoroSalvato]) -> Option<Azione> {
    let mut azione = None;
    egui::ScrollArea::vertical().id_salt("pseudonimi_inizio").scroll_source(egui::scroll_area::ScrollSource::ALL).auto_shrink([false, false]).show(
        ui,
        |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.add_space(12.0);
            titolo_del_passo(ui, NASCONDI_IN_UN_TESTO);
            ui.add_space(8.0);
            spiegazione(ui, &tascabile_touch::tf!(SPIEGA_INIZIO, t(NASCONDI)));
            ui.add_space(16.0);
            if margini(ui, |ui| ui.add(Pulsante::new(INCOLLA_UN_TESTO, Peso::Principale).icona(icone::CONTENT_PASTE)).clicked()) {
                azione = Some(Azione::Incolla);
            }
            ui.add_space(28.0);
            titolo_del_passo(ui, RIMETTI_I_DATI);
            ui.add_space(8.0);
            spiegazione(ui, t(if lavori.is_empty() { NESSUN_LAVORO } else { SPIEGA_LAVORI }));
            if lavori.is_empty() {
                return;
            }
            ui.add_space(12.0);
            let adesso = crate::adesso();
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(tema::MARGINE as i8, 0)).show(ui, |ui| {
                Scheda::new().show(ui, |ui| {
                    for (i, l) in lavori.iter().enumerate() {
                        let (aperto, elimina) = riga_del_lavoro(ui, l, adesso, i + 1 == lavori.len());
                        if elimina {
                            azione = Some(Azione::EliminaLavoro(l.id.clone()));
                        } else if aperto {
                            azione = Some(Azione::ApriLavoro(l.clone()));
                        }
                    }
                });
            });
            ui.add_space(24.0);
        },
    );
    azione
}

/// Quando è stato creato un lavoro, nell'ora del telefono: («24/10», «09:30»).
fn quando_del_lavoro(creata: u64) -> (String, String) {
    let (_, mese, giorno, ora, minuti) = tascabile_word::salva::ora_locale(creata as i64);
    (format!("{giorno:02}/{mese:02}"), format!("{ora:02}:{minuti:02}"))
}

/// «Dati: 4 · scade fra 6 giorni».
fn dati_e_scadenza(l: &LavoroSalvato, adesso: u64) -> String {
    let scadenza = l.creata.saturating_add(tascabile_pseudonimi::GIORNI_DELLA_MAPPA * 86_400);
    // Con l'orologio spostato indietro la mappa sembra creata nel futuro: mai più dei suoi giorni.
    let giorni = scadenza.saturating_sub(adesso).div_ceil(86_400).min(tascabile_pseudonimi::GIORNI_DELLA_MAPPA);
    if giorni <= 1 { tascabile_touch::tf!(DATI_E_SCADE_OGGI, l.dati) } else { tascabile_touch::tf!(DATI_E_SCADENZA, l.dati, giorni) }
}

/// Una riga dell'elenco dei lavori: il riquadro, quando, quanti dati e la scadenza, il cestino.
/// Restituisce (riga toccata, cestino toccato).
fn riga_del_lavoro(ui: &mut egui::Ui, l: &LavoroSalvato, adesso: u64, ultima: bool) -> (bool, bool) {
    let ctx = ui.ctx().clone();
    let (data, ora) = quando_del_lavoro(l.creata);
    let titolo = tascabile_touch::tf!(LAVORO_DEL, data, ora);
    let sotto = sotto_del_lavoro(l, adesso);
    let largo = ui.available_width();
    let (rect, r) = ui.allocate_exact_size(vec2(largo, tema::VOCE), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &titolo));
    if tascabile_touch::premuto(ui, &r) {
        ui.painter().rect_filled(rect, 0.0, tema::premuto());
    }
    if !ultima {
        ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - 1.0), rect.max), 0.0, tema::filo());
    }
    let riquadro = Rect::from_min_size(pos2(rect.left() + 14.0, rect.center().y - tema::TIPO / 2.0), egui::Vec2::splat(tema::TIPO));
    ui.painter().rect_filled(riquadro, tema::RAGGIO_SEGMENTO, tema::velo());
    ui.painter().text(
        riquadro.center(),
        egui::Align2::CENTER_CENTER,
        icone::VISIBILITY_OFF,
        Carattere::IconaPiena.font(&ctx, tema::ICONA),
        tema::matita(),
    );
    let cestino =
        Rect::from_min_size(pos2(rect.right() - 8.0 - tema::PULSANTE, rect.center().y - tema::PULSANTE / 2.0), egui::Vec2::splat(tema::PULSANTE));
    let sinistra = riquadro.right() + 14.0;
    let largo_testo = (cestino.left() - 8.0 - sinistra).max(40.0);
    let nome = ui.painter().layout(titolo.clone(), Carattere::Grassetto.font(&ctx, 16.0), tema::inchiostro(), largo_testo);
    let riga_sotto = ui.painter().layout(sotto, Carattere::Testo.font(&ctx, 13.0), tema::matita(), largo_testo);
    let y = rect.center().y - (nome.size().y + 2.0 + riga_sotto.size().y) / 2.0;
    let sotto_y = y + nome.size().y + 2.0;
    ui.painter().galley(pos2(sinistra, y), nome, tema::inchiostro());
    ui.painter().galley(pos2(sinistra, sotto_y), riga_sotto, tema::matita());
    let elimina = ui.put(cestino, PulsanteIcona::new(icone::DELETE, &tascabile_touch::tf!(ELIMINA_IL_LAVORO, data, ora))).clicked();
    (r.clicked() && !elimina, elimina)
}

/// «Rimetti i dati»: il lavoro, come si fa, «Incolla la risposta»; poi com'è andata, il testo coi
/// dati rimessi (i segnaposto sconosciuti in rosso) e in fondo «Apri come documento» e «Copia».
fn mostra_rimetti(ui: &mut egui::Ui, r: &Rimetti, disegnati: &mut Vec<Disegnato>) -> Option<Azione> {
    let (sopra, fondo) = if r.ritorno.is_some() { dividi_col_fondo(ui) } else { (ui.available_rect_before_wrap(), Rect::NOTHING) };
    let mut azione = None;
    ui.scope_builder(UiBuilder::new().max_rect(sopra), |ui| {
        ui.add_space(12.0);
        titolo_del_passo(ui, RIMETTI_I_DATI);
        ui.add_space(6.0);
        let (data, ora) = quando_del_lavoro(r.lavoro.creata);
        spiegazione(ui, &format!("{} · {}", tascabile_touch::tf!(LAVORO_DEL, data, ora), sotto_del_lavoro(&r.lavoro, crate::adesso())));
        ui.add_space(6.0);
        spiegazione(ui, t(SPIEGA_RIMETTI));
        ui.add_space(12.0);
        let peso = if r.ritorno.is_some() { Peso::Tenue } else { Peso::Principale };
        if margini(ui, |ui| ui.add(Pulsante::new(INCOLLA_LA_RISPOSTA, peso).icona(icone::CONTENT_PASTE)).clicked()) {
            azione = Some(Azione::IncollaRisposta);
        }
        let Some(ritorno) = &r.ritorno else { return };
        ui.add_space(12.0);
        let ctx = ui.ctx().clone();
        let riga = |ui: &mut egui::Ui, testo: String, colore: Color32| {
            margini(ui, |ui| ui.add(egui::Label::new(RichText::new(testo).font(Carattere::Testo.font(&ctx, 15.0)).color(colore)).wrap()));
        };
        riga(ui, tascabile_touch::tf!(DATI_RIMESSI, ritorno.rimessi), tema::inchiostro());
        for (segno, frase) in [(Segno::Sconosciuto, SCONOSCIUTI), (Segno::NelLink, NEI_LINK), (Segno::ScrittoMale, SCRITTI_MALE)] {
            let quanti = r.quanti(segno);
            if quanti > 0 {
                ui.add_space(4.0);
                riga(ui, tascabile_touch::tf!(frase, quanti), tema::rosso());
            }
        }
        if !ritorno.mai_tornati.is_empty() {
            ui.add_space(4.0);
            riga(ui, tascabile_touch::tf!(MAI_TORNATI, ritorno.mai_tornati.len()), tema::matita());
        }
        if ritorno.troncato {
            ui.add_space(4.0);
            riga(ui, t(TRONCATO).to_string(), tema::rosso());
        }
        ui.add_space(12.0);
        // I dati tornati col fondo dei segnaposto (si vede dove guardare); quello che è rimasto
        // un segnaposto in rosso, col perché scritto accanto.
        let evidenze: Vec<Evidenza> = r
            .segni
            .iter()
            .map(|&(da, a, segno)| {
                let perche = match segno {
                    Segno::Rimesso => return Evidenza { da, a, fondo: tema::velo(), colore: tema::matita(), etichetta: None },
                    Segno::Sconosciuto => NON_RICONOSCIUTO,
                    Segno::NelLink => IN_UN_LINK,
                    Segno::ScrittoMale => SCRITTO_MALE,
                };
                Evidenza { da, a, fondo: tema::rosso_tenue(), colore: tema::rosso(), etichetta: Some(t(perche)) }
            })
            .collect();
        scheda_col_testo(ui, "pseudonimi_rimetti", &ritorno.testo, &evidenze, disegnati);
    });
    if r.ritorno.is_some() {
        let pulsanti = [(COPIA, Peso::Principale, icone::CONTENT_COPY), (APRI_COME_DOCUMENTO, Peso::Tenue, icone::NOTE_ADD)];
        let toccato = match fila_in_fondo(ui, fondo, &pulsanti) {
            Some(0) => Some(Azione::CopiaRisposta),
            Some(_) => Some(Azione::ApriComeDocumento),
            None => None,
        };
        azione = azione.or(toccato);
    }
    azione
}

/// Il testo del PDF che si legge.
fn mostra_lettura(ui: &mut egui::Ui) {
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        ui.add(egui::Spinner::new().size(32.0).color(tema::blu()));
        ui.add_space(12.0);
        ui.label(RichText::new(t(LEGGO_IL_PDF)).font(Carattere::Testo.font(ui.ctx(), 15.0)).color(tema::matita()));
    });
}

/// Il nome del tipo di dato, scritto accanto al dato e nei conteggi.
fn nome_del_tipo(tipo: Tipo) -> &'static str {
    match tipo {
        Tipo::Nome => "nome",
        Tipo::CodiceFiscale => "codice fiscale",
        Tipo::PartitaIva => "partita IVA",
        Tipo::TesseraSanitaria => "tessera sanitaria",
        Tipo::Cartella => "numero di cartella",
        Tipo::Telefono => "telefono",
        Tipo::Email => "email",
        Tipo::Indirizzo => "indirizzo",
        Tipo::Iban => "IBAN",
        Tipo::DataDiNascita => "data di nascita",
        Tipo::Altro => "scelto da te",
    }
}

/// Quanti dati diversi per tipo (quanti segnaposto diventeranno), nell'ordine dei tipi: dalla
/// mappa che la revisione farebbe adesso, così lo stesso valore scritto in due modi conta uno.
fn conteggi(revisione: &Revisione) -> Vec<(Tipo, usize)> {
    let mappa = revisione.pseudonimizza(0).mappa;
    Tipo::TUTTI
        .into_iter()
        .filter_map(|tipo| {
            let n = mappa.voci().iter().filter(|v| v.tipo() == tipo).count();
            (n > 0).then_some((tipo, n))
        })
        .collect()
}

/// Un conteggio come si legge in testa al passo «Controlla».
fn conteggio_scritto(tipo: Tipo, n: usize) -> String {
    format!("{}: {n}", t(nome_del_tipo(tipo)))
}

/// Le scelte per tipo, per la diagnosi: quante in tutto e, per ogni tipo, quante. Mai i valori.
fn conteggio_per_la_diagnosi(scelte: &[Trovato]) -> String {
    let per_tipo: Vec<String> = Tipo::TUTTI
        .iter()
        .filter_map(|tipo| {
            let n = scelte.iter().filter(|s| s.tipo == *tipo).count();
            (n > 0).then(|| format!("{} {n}", tipo.etichetta().to_lowercase()))
        })
        .collect();
    if per_tipo.is_empty() { "0".to_string() } else { format!("{} ({})", scelte.len(), per_tipo.join(", ")) }
}

/// Un pezzo del testo da evidenziare: `da..a` in byte del testo, il fondo, e l'etichetta (già
/// tradotta) scritta accanto, piccola, nel suo colore: così il tipo si legge anche senza
/// distinguere i colori.
#[derive(Clone, Copy)]
struct Evidenza<'a> {
    da: usize,
    a: usize,
    fondo: Color32,
    colore: Color32,
    etichetta: Option<&'a str>,
}

/// Un paragrafo disegnato all'ultimo frame e visibile: dove sta, il suo disegno e da dove viene
/// ogni pezzo (per le prove, che toccano un carattere preciso).
struct Disegnato {
    rect: Rect,
    galley: Arc<Galley>,
    pezzi: Vec<Pezzo>,
}

/// I caratteri `car_da..car_a` del disegno di un paragrafo: un pezzo del testo che comincia al
/// byte `byte`, o (con `etichetta`) l'etichetta dell'evidenza che comincia al byte `byte`.
#[derive(Clone, Copy)]
struct Pezzo {
    car_da: usize,
    car_a: usize,
    byte: usize,
    etichetta: bool,
}

impl Disegnato {
    /// Il byte del testo sotto il carattere `car` del disegno: per un'etichetta, l'inizio della sua
    /// evidenza.
    fn byte_del_carattere(&self, testo: &str, car: usize) -> Option<usize> {
        let p = self.pezzi.iter().find(|p| p.car_da <= car && car < p.car_a)?;
        if p.etichetta {
            return Some(p.byte);
        }
        testo[p.byte..].char_indices().nth(car - p.car_da).map(|(i, _)| p.byte + i)
    }

    /// Il carattere del disegno che mostra il byte `byte` del testo, se è in questo paragrafo.
    fn carattere_del_byte(&self, testo: &str, byte: usize) -> Option<usize> {
        self.pezzi.iter().filter(|p| !p.etichetta).find_map(|p| {
            let fine = p.byte + testo[p.byte..].chars().take(p.car_a - p.car_da).map(char::len_utf8).sum::<usize>();
            (p.byte <= byte && byte < fine && testo.is_char_boundary(byte)).then(|| p.car_da + testo[p.byte..byte].chars().count())
        })
    }
}

/// Il carattere del disegno sotto il punto `punto` (relativo all'angolo del disegno): quello
/// che il dito copre, non il confine più vicino.
fn carattere_sotto(galley: &Galley, punto: egui::Vec2) -> Option<usize> {
    let mut prima = 0;
    for riga in &galley.rows {
        let r = riga.rect();
        if punto.y >= r.top() && punto.y < r.bottom() {
            return riga
                .glyphs
                .iter()
                .position(|g| {
                    let x = riga.pos.x + g.pos.x;
                    punto.x >= x && punto.x < x + g.advance_width
                })
                .map(|i| prima + i);
        }
        prima += riga.char_count_including_newline().0;
    }
    None
}

/// Disegna `testo` a paragrafi (uno per riga), con le evidenze (ordinate, mai sovrapposte), e
/// restituisce il byte del testo toccato. Si disegnano solo i paragrafi che si vedono, ma tutti
/// prendono il loro posto (egui tiene il disegno di quelli già fatti).
fn testo_evidenziato(ui: &mut egui::Ui, testo: &str, evidenze: &[Evidenza], disegnati: &mut Vec<Disegnato>) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let normale = TextFormat { font_id: Carattere::Testo.font(&ctx, 15.5), color: tema::inchiostro(), ..Default::default() };
    let piccolo = Carattere::Grassetto.font(&ctx, 11.0);
    let largo = ui.available_width();
    disegnati.clear();
    let mut toccato = None;
    let mut k = 0;
    let mut p0 = 0;
    for riga in testo.split('\n') {
        let p1 = p0 + riga.len();
        let mut job = LayoutJob::default();
        job.wrap.max_width = largo;
        let mut pezzi = Vec::new();
        let mut car = 0;
        let mut aggiungi = |job: &mut LayoutJob, pezzo: &str, byte: usize, formato: TextFormat, etichetta: bool| {
            let n = pezzo.chars().count();
            job.append(pezzo, 0.0, formato);
            pezzi.push(Pezzo { car_da: car, car_a: car + n, byte, etichetta });
            car += n;
        };
        let mut pos = p0;
        while k < evidenze.len() && evidenze[k].da < p1.max(p0 + 1) {
            let e = evidenze[k];
            let (da, a) = (e.da.max(p0), e.a.min(p1));
            if pos < da {
                aggiungi(&mut job, &testo[pos..da], pos, normale.clone(), false);
            }
            let acceso = TextFormat { background: e.fondo, ..normale.clone() };
            if da < a {
                aggiungi(&mut job, &testo[da..a], da, acceso.clone(), false);
            }
            pos = a.max(pos);
            if e.a > p1 {
                // Continua nel paragrafo dopo.
                break;
            }
            if let Some(etichetta) = e.etichetta {
                let formato =
                    TextFormat { font_id: piccolo.clone(), color: e.colore, background: e.fondo, valign: egui::Align::Center, ..Default::default() };
                aggiungi(&mut job, &format!(" {etichetta}"), e.da, formato, true);
            }
            k += 1;
        }
        if pos < p1 {
            aggiungi(&mut job, &testo[pos..p1], pos, normale.clone(), false);
        }
        if job.is_empty() {
            job.append(" ", 0.0, normale.clone());
        }
        let galley = ui.painter().layout_job(job);
        let (rect, r) = ui.allocate_exact_size(egui::vec2(largo, galley.size().y), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, galley.text()));
        if ui.is_rect_visible(rect) {
            ui.painter().galley(rect.min, galley.clone(), tema::inchiostro());
            let d = Disegnato { rect, galley, pezzi };
            if r.clicked()
                && let Some(punto) = r.interact_pointer_pos()
                && let Some(car) = carattere_sotto(&d.galley, punto - rect.min)
            {
                toccato = d.byte_del_carattere(testo, car);
            }
            disegnati.push(d);
        }
        ui.add_space(6.0);
        p0 = p1 + 1;
    }
    toccato
}

/// Il fondo e il colore dell'etichetta di un tipo di dato: un colore per famiglia (nomi blu, date
/// di nascita rosse, contatti e indirizzi verdi, codici e numeri ocra, scelti a mano grigi),
/// dalla tavolozza del tema, che li tiene leggibili nel chiaro e nello scuro. Il tipo preciso lo
/// dice l'etichetta accanto.
fn colori_del_tipo(tipo: Tipo) -> (Color32, Color32) {
    match tipo {
        Tipo::Nome => (tema::blu_tenue(), tema::blu()),
        Tipo::DataDiNascita => (tema::rosso_tenue(), tema::rosso()),
        Tipo::Telefono | Tipo::Email | Tipo::Indirizzo => (tema::verde_tenue(), tema::verde()),
        Tipo::CodiceFiscale | Tipo::PartitaIva | Tipo::TesseraSanitaria | Tipo::Cartella | Tipo::Iban => (tema::ocra_tenue(), tema::ocra()),
        Tipo::Altro => (tema::premuto_velo(), tema::matita()),
    }
}

/// Lo spazio dello schermo diviso in due: sopra il passo, sotto la fila dei pulsanti.
fn dividi_col_fondo(ui: &egui::Ui) -> (Rect, Rect) {
    let tutto = ui.available_rect_before_wrap();
    let fondo = Rect::from_min_max(pos2(tutto.left(), tutto.bottom() - ALTO_FONDO), tutto.max);
    (Rect::from_min_max(tutto.min, pos2(tutto.right(), fondo.top())), fondo)
}

/// La fila dei pulsanti in fondo, allineati a destra, sopra un filo: (etichetta, peso, icona),
/// il primo il più a destra. Se con le icone non stanno nella riga (lo spagnolo è lungo), senza.
/// Restituisce quale si è toccato.
fn fila_in_fondo(ui: &mut egui::Ui, fondo: Rect, pulsanti: &[(&str, Peso, &str)]) -> Option<usize> {
    ui.painter().rect_filled(Rect::from_min_size(fondo.min, vec2(fondo.width(), 1.0)), 0.0, tema::filo());
    let dentro = fondo.shrink2(vec2(tema::MARGINE_LARGO, 0.0));
    let fra = tema::SPAZIO * pulsanti.len().saturating_sub(1) as f32;
    let con_icone: f32 = pulsanti.iter().map(|&(e, p, i)| Pulsante::new(e, p).icona(i).larghezza_per(ui)).sum();
    let icone_si = con_icone + fra <= dentro.width();
    ui.scope_builder(UiBuilder::new().max_rect(dentro).layout(Layout::right_to_left(Align::Center)), |ui| {
        ui.spacing_mut().item_spacing = vec2(tema::SPAZIO, 0.0);
        let mut toccato = None;
        for (k, &(etichetta, peso, icona)) in pulsanti.iter().enumerate() {
            let p = if icone_si { Pulsante::new(etichetta, peso).icona(icona) } else { Pulsante::new(etichetta, peso) };
            if ui.add(p).clicked() {
                toccato = Some(k);
            }
        }
        toccato
    })
    .inner
}

/// Il testo in una scheda bianca che scorre, alta quanto resta.
fn scheda_col_testo(ui: &mut egui::Ui, id: &str, testo: &str, evidenze: &[Evidenza], disegnati: &mut Vec<Disegnato>) -> Option<usize> {
    margini(ui, |ui| {
        Scheda::new()
            .margine(egui::Margin::same(14))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(id)
                    .scroll_source(egui::scroll_area::ScrollSource::ALL)
                    .auto_shrink([false, false])
                    .max_height((ui.available_height() - 10.0).max(40.0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                        testo_evidenziato(ui, testo, evidenze, disegnati)
                    })
                    .inner
            })
            .inner
    })
}

/// I conteggi per tipo, come pillole del colore del tipo, che vanno a capo.
fn mostra_conteggi(ui: &mut egui::Ui, conteggi: &[(Tipo, usize)]) {
    if conteggi.is_empty() {
        spiegazione(ui, t(NESSUN_DATO));
        return;
    }
    const ALTA: f32 = 28.0;
    const DENTRO: f32 = 10.0;
    const FRA: f32 = 6.0;
    margini(ui, |ui| {
        let ctx = ui.ctx().clone();
        let largo = ui.available_width();
        // Le pillole una dopo l'altra, a capo quando la riga è piena (una sola più larga della
        // riga si taglia, non va a capo dentro di sé).
        let pillole: Vec<(String, Arc<Galley>, Color32)> = conteggi
            .iter()
            .map(|&(tipo, n)| {
                let testo = conteggio_scritto(tipo, n);
                let g = ui.painter().layout_no_wrap(testo.clone(), Carattere::Testo.font(&ctx, 13.5), tema::inchiostro());
                (testo, g, colori_del_tipo(tipo).0)
            })
            .collect();
        let mut posti = Vec::with_capacity(pillole.len());
        let (mut x, mut y) = (0.0f32, 0.0f32);
        for (_, g, _) in &pillole {
            let w = (g.size().x + 2.0 * DENTRO).min(largo);
            if x > 0.0 && x + w > largo {
                x = 0.0;
                y += ALTA + FRA;
            }
            posti.push(Rect::from_min_size(pos2(x, y), vec2(w, ALTA)));
            x += w + FRA;
        }
        let (zona, _) = ui.allocate_exact_size(vec2(largo, y + ALTA), Sense::hover());
        for (i, ((testo, g, fondo), posto)) in pillole.into_iter().zip(posti).enumerate() {
            let r = posto.translate(zona.min.to_vec2());
            ui.painter().rect_filled(r, 10, fondo);
            let dentro = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            dentro.galley(pos2(r.left() + DENTRO, r.center().y - g.size().y / 2.0), g, tema::inchiostro());
            ui.interact(r, ui.id().with(("conteggio", i)), Sense::hover()).widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &testo));
        }
    });
}

/// «Controlla»: il titolo, i conteggi, come si tocca, i dati indiretti, il testo coi dati
/// evidenziati; in fondo «Avanti».
fn mostra_controlla(ui: &mut egui::Ui, c: &Controllo, disegnati: &mut Vec<Disegnato>) -> Option<Azione> {
    let (sopra, fondo) = dividi_col_fondo(ui);
    let mut azione = None;
    ui.scope_builder(UiBuilder::new().max_rect(sopra), |ui| {
        ui.add_space(12.0);
        titolo_del_passo(ui, CONTROLLA);
        ui.add_space(10.0);
        mostra_conteggi(ui, &c.conteggi);
        ui.add_space(10.0);
        spiegazione(ui, t(COME_SI_TOCCA));
        ui.add_space(6.0);
        spiegazione(ui, t(DATI_INDIRETTI));
        ui.add_space(12.0);
        let evidenze: Vec<Evidenza> = c
            .revisione
            .scelte()
            .iter()
            .map(|s| {
                let (fondo, colore) = colori_del_tipo(s.tipo);
                Evidenza { da: s.da, a: s.a, fondo, colore, etichetta: Some(t(nome_del_tipo(s.tipo))) }
            })
            .collect();
        if let Some(byte) = scheda_col_testo(ui, "pseudonimi_controlla", c.revisione.testo(), &evidenze, disegnati) {
            azione = Some(Azione::Tocca(byte));
        }
    });
    if fila_in_fondo(ui, fondo, &[(AVANTI, Peso::Principale, icone::ARROW_FORWARD)]).is_some() {
        azione = Some(Azione::Avanti);
    }
    azione
}

/// «Testo pronto»: che cosa è successo, l'avviso dei dati che sembrano rimasti con «Torna a
/// controllare», il testo coi segnaposto (e quei dati in rosso); in fondo «Condividi» e «Copia».
fn mostra_pronto(ui: &mut egui::Ui, p: &Pronto, disegnati: &mut Vec<Disegnato>) -> Option<Azione> {
    let (sopra, fondo) = dividi_col_fondo(ui);
    let mut azione = None;
    ui.scope_builder(UiBuilder::new().max_rect(sopra), |ui| {
        ui.add_space(12.0);
        titolo_del_passo(ui, TESTO_PRONTO);
        ui.add_space(8.0);
        if let Some(id) = &p.id {
            spiegazione(ui, &tascabile_touch::tf!(SPIEGA_PRONTO, tascabile_pseudonimi::GIORNI_DELLA_MAPPA));
            ui.add_space(4.0);
            margini(ui, |ui| {
                if ui.add(Pulsante::new(RIMETTI_I_DATI, Peso::Testo).icona(icone::RESTORE)).clicked() {
                    let lavoro = LavoroSalvato { id: id.clone(), creata: p.creata, dati: p.dati, iniziali: p.iniziali.clone() };
                    azione = Some(Azione::ApriLavoro(lavoro));
                }
            });
        } else {
            spiegazione(ui, t(SENZA_DATI_PRONTO));
        }
        if !p.residui.is_empty() {
            ui.add_space(10.0);
            margini(ui, |ui| {
                egui::Frame::NONE.fill(tema::rosso_tenue()).corner_radius(14).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let testo = tascabile_touch::tf!(FORSE_RESTA, p.residui.len());
                    ui.add(egui::Label::new(RichText::new(testo).font(Carattere::Testo.font(ui.ctx(), 15.0)).color(tema::inchiostro())).wrap());
                    ui.add_space(8.0);
                    if ui.add(Pulsante::new(TORNA_A_CONTROLLARE, Peso::Tenue).icona(icone::ARROW_BACK)).clicked() {
                        azione = Some(Azione::TornaAControllare);
                    }
                });
            });
        }
        ui.add_space(12.0);
        let mut evidenze: Vec<Evidenza> = p
            .segnaposti
            .iter()
            .map(|&(da, a)| Evidenza { da, a, fondo: tema::velo(), colore: tema::matita(), etichetta: None })
            .chain(p.residui.iter().map(|r| Evidenza {
                da: r.da,
                a: r.a,
                fondo: tema::rosso_tenue(),
                colore: tema::rosso(),
                etichetta: Some(t(DA_GUARDARE)),
            }))
            .collect();
        evidenze.sort_by_key(|e| e.da);
        scheda_col_testo(ui, "pseudonimi_pronto", &p.testo, &evidenze, disegnati);
    });
    let toccato = match fila_in_fondo(ui, fondo, &[(COPIA, Peso::Principale, icone::CONTENT_COPY), (CONDIVIDI, Peso::Tenue, icone::SHARE)]) {
        Some(0) => Some(Azione::Copia),
        Some(_) => Some(Azione::Condividi),
        None => None,
    };
    azione.or(toccato)
}

/// Quanti pezzi senza quadre (i segnaposto scritti male) si cercano al più nel testo rimesso:
/// ognuno vuole una passata sul testo.
const MASSIMO_SENZA_QUADRE: usize = 200;

/// Dove stanno nel testo rimesso i pezzi `scritti` (i segnaposto che la mappa non ha, quelli
/// dentro un link, quelli scritti male, com'erano nella risposta), ordinati e mai sovrapposti.
/// Quelli fra quadre si trovano in una passata sola, da ogni «[» (revisione dello schermo del
/// 12/12, B9: uno per uno, ventimila segnaposto diversi fermavano lo schermo per un quarto di
/// minuto); gli altri uno per uno, ma al più [`MASSIMO_SENZA_QUADRE`].
fn posti_di(testo: &str, scritti: &[String]) -> Vec<(usize, usize)> {
    let (fra_quadre, altri): (Vec<&str>, Vec<&str>) =
        scritti.iter().map(String::as_str).filter(|s| !s.is_empty()).partition(|s| s.starts_with('[') && s.ends_with(']'));
    let fra_quadre: std::collections::HashSet<&str> = fra_quadre.into_iter().collect();
    let piu_lungo = fra_quadre.iter().map(|s| s.len()).max().unwrap_or(0);
    let mut posti = Vec::new();
    let mut da = 0;
    while piu_lungo > 0
        && let Some(i) = testo[da..].find('[')
    {
        let inizio = da + i;
        let finestra = &testo.as_bytes()[inizio..(inizio + piu_lungo).min(testo.len())];
        match finestra.iter().position(|&b| b == b']').map(|j| inizio + j + 1) {
            Some(fine) if fra_quadre.contains(&testo[inizio..fine]) => {
                posti.push((inizio, fine));
                da = fine;
            }
            _ => da = inizio + 1,
        }
    }
    for pezzo in altri.into_iter().take(MASSIMO_SENZA_QUADRE) {
        posti.extend(testo.match_indices(pezzo).map(|(i, m)| (i, i + m.len())));
    }
    posti.sort_unstable();
    posti.dedup();
    let mut fine = 0;
    posti.retain(|&(da, a)| {
        let tieni = da >= fine;
        if tieni {
            fine = a;
        }
        tieni
    });
    posti
}

/// Dove stanno nel testo pronto i segnaposto della mappa (scritti nella nostra forma), in una
/// passata sola: da ogni «[» si guarda se c'è un segnaposto della mappa.
fn posti_dei_segnaposto(testo: &str, mappa: &Mappa) -> Vec<(usize, usize)> {
    let nostri: std::collections::HashSet<&str> = mappa.voci().iter().map(|v| v.segnaposto()).collect();
    let piu_lungo = nostri.iter().map(|s| s.len()).max().unwrap_or(0);
    let mut posti = Vec::new();
    let mut da = 0;
    while let Some(i) = testo[da..].find('[') {
        let inizio = da + i;
        // Si guarda solo fin dove può arrivare un segnaposto: niente giri lunghi su un testo
        // pieno di «[».
        let finestra = &testo.as_bytes()[inizio..(inizio + piu_lungo).min(testo.len())];
        let fine = finestra.iter().position(|&b| b == b']').map(|j| inizio + j + 1);
        match fine {
            Some(fine) if nostri.contains(&testo[inizio..fine]) => {
                posti.push((inizio, fine));
                da = fine;
            }
            _ => da = inizio + 1,
        }
    }
    posti
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::prova::cartella_di_prova;
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};
    use std::time::Instant;
    use tascabile_platform::Piattaforma;
    use tascabile_pseudonimi::{GIORNI_DELLA_MAPPA, Revisione};

    /// Piattaforma con le cartelle di una prova in target/ (mai quelle vere del PC), che ascolta
    /// le righe della diagnosi di questo thread.
    fn piattaforma_di_prova(nome: &str) -> (Piattaforma, PathBuf) {
        tascabile_platform::ascolta_diagnosi();
        let d = cartella_di_prova(nome);
        std::fs::create_dir_all(d.join("radice")).unwrap();
        (Piattaforma::con_cartelle(d.join("app"), d.join("cache"), d.join("radice")), d)
    }

    type Telefono = egui_kittest::Harness<'static, TascabileApp>;

    /// L'app disegnata senza GPU su uno schermo di telefono (412 × 915 dp), dopo qualche frame.
    fn telefono(app: TascabileApp) -> Telefono {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(412.0, 915.0)).with_pixels_per_point(2.625).build_ui_state(
            |ui, app: &mut TascabileApp| {
                let ctx = ui.ctx().clone();
                app.passo_logica(&ctx);
                app.disegna(ui);
            },
            app,
        );
        h.run_steps(4);
        h
    }

    /// Tocca il pulsante con questa etichetta, poi qualche frame.
    fn tocca(h: &mut Telefono, etichetta: &str) {
        h.get_by_role_and_label(Role::Button, etichetta).click();
        h.run_steps(3);
    }

    /// Dalla Home le Impostazioni, poi la riga `voce`, portata in vista.
    fn dalle_impostazioni(h: &mut Telefono, voce: &str) {
        tocca(h, "Impostazioni");
        h.get_by_role_and_label(Role::Button, voce).scroll_to_me();
        h.run_steps(12);
        tocca(h, voce);
    }

    /// Le righe della diagnosi scritte da questa prova, col «] » davanti come nel registro.
    fn diagnosi_della_prova() -> String {
        tascabile_platform::righe_ascoltate().lines().map(|r| format!("] {r}\n")).collect()
    }

    /// Indietro di Android (Esc sul PC), poi qualche frame.
    fn indietro(h: &mut Telefono) {
        h.key_press(egui::Key::BrowserBack);
        h.run_steps(3);
    }

    /// Dalla Home, «Nuovo» e poi «Nascondi i dati personali» nel foglio che sale.
    fn dal_nuovo(h: &mut Telefono) {
        tocca(h, "Nuovo");
        h.run_steps(6);
        tocca(h, NASCONDI);
        h.run_steps(2);
    }

    /// Aspetta che arrivi quello che un thread prepara (un documento, un PDF, il suo testo).
    fn aspetta(h: &mut Telefono, cosa: &str, finito: impl Fn(&TascabileApp) -> bool) {
        let fine = Instant::now() + std::time::Duration::from_secs(20);
        h.step();
        while !finito(h.state()) {
            assert!(Instant::now() < fine, "{cosa}: non è arrivato in 20 s");
            std::thread::sleep(std::time::Duration::from_millis(5));
            h.step();
        }
        h.run_steps(3);
    }

    /// Un .docx vero con questo testo, un paragrafo per riga, scritto dal motore.
    fn docx(percorso: &Path, testo: &str) {
        let s = tascabile_word::documento::apri_byte("prova.txt", testo.as_bytes()).unwrap();
        std::fs::write(percorso, wordcraft_engine::io::save_bytes("prova.docx", &s.doc).unwrap()).unwrap();
    }

    /// L'app con l'avviso già letto, sul telefono, col PDF `nome` (questi byte) aperto nel lettore.
    fn col_file_aperto(prova: &str, nome: &str, byte: &[u8]) -> (Telefono, PathBuf) {
        let (piattaforma, d) = piattaforma_di_prova(prova);
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        let percorso = d.join("radice").join(nome);
        std::fs::write(&percorso, byte).unwrap();
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        h.state_mut().apri_file(&percorso, nome);
        aspetta(&mut h, "il lettore", |a| a.schermata == crate::Schermata::Pdf && a.pdf_in_attesa() == Some(false));
        (h, percorso)
    }

    /// Un referto inventato: nessun dato è di una persona vera.
    const REFERTO: &str = "Paziente Zanzibar Kilimangiaro, nato il 03/04/1950, tel. 335 1234567.\n\
                           Ricoverato in medicina per polmonite. Il sig. Kilimangiaro riferisce dispnea.";

    /// Un giorno in secondi.
    const GIORNO: u64 = 86_400;

    fn mappa_di(testo: &str, adesso: u64) -> Mappa {
        Revisione::nuova(testo).expect("testo corto").pseudonimizza(adesso).mappa
    }

    /// I file della cartella delle mappe, per nome.
    fn file_delle_mappe(app: &Path) -> Vec<String> {
        let mut nomi: Vec<String> = std::fs::read_dir(app.join(CARTELLA_MAPPE))
            .map(|v| v.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        nomi.sort();
        nomi
    }

    #[test]
    fn una_mappa_si_scrive_si_rilegge_e_scade() {
        let app = cartella_di_prova("pseudonimi-mappa").join("app");
        let creata = 1_800_000_000;
        let mappa = mappa_di(REFERTO, creata);
        assert!(mappa.voci().len() >= 3, "il referto ha nome, data di nascita e telefono: {mappa:?}");
        let id = salva_mappa(&app, &mappa).unwrap();
        // Un file solo, col nome dell'id: niente temporanei rimasti, niente dati nel nome.
        assert_eq!(file_delle_mappe(&app), [format!("{id}.json")]);
        assert!(id.len() == 16 && id.chars().all(|c| c.is_ascii_hexdigit()), "{id}");
        // Un altro lavoro ha un altro id.
        let altro = salva_mappa(&app, &mappa_di("Paziente Timbuctù Ottavio.", creata + 10)).unwrap();
        assert_ne!(id, altro);
        // L'elenco, dal più recente, coi dati di ogni lavoro.
        let elenco = lavori(&app, creata + 60);
        assert_eq!(elenco.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), [altro.as_str(), id.as_str()]);
        assert_eq!((elenco[1].creata, elenco[1].dati), (creata, mappa.voci().len()));
        assert_eq!(leggi_mappa(&app, &id, creata + 60), Some(mappa.clone()));
        // Un id che non è dei nostri non esce dalla cartella.
        assert_eq!(leggi_mappa(&app, "../recenti", creata + 60), None);
        // Dopo sette giorni la mappa è scaduta: non si usa più e il suo file se ne va.
        let scadenza = creata + GIORNI_DELLA_MAPPA * GIORNO;
        assert_eq!(leggi_mappa(&app, &id, scadenza), None);
        assert_eq!(file_delle_mappe(&app), [format!("{altro}.json")]);
        assert!(lavori(&app, scadenza + 10).is_empty());
        // All'avvio se ne vanno quelle scadute.
        assert_eq!(togli_scadute(&app, scadenza + 10), 1);
        assert!(file_delle_mappe(&app).is_empty());
    }

    #[test]
    fn una_mappa_rovinata_non_ferma_l_elenco() {
        let app = cartella_di_prova("pseudonimi-rovinata").join("app");
        let creata = 1_800_000_000;
        let buona = salva_mappa(&app, &mappa_di(REFERTO, creata)).unwrap();
        let cartella = app.join(CARTELLA_MAPPE);
        // Un file che non è una mappa, uno troncato, uno enorme (rado: non occupa il disco).
        std::fs::write(cartella.join("00000000000000aa.json"), b"Zanzibar").unwrap();
        let intera = std::fs::read_to_string(cartella.join(format!("{buona}.json"))).unwrap();
        std::fs::write(cartella.join("00000000000000bb.json"), &intera[..intera.len() / 2]).unwrap();
        let enorme = std::fs::File::create(cartella.join("00000000000000cc.json")).unwrap();
        enorme.set_len(MASSIMO_BYTE_MAPPA as u64 + 1).unwrap();
        drop(enorme);
        // Un file che non è nostro resta dov'è e non entra nell'elenco.
        std::fs::write(cartella.join("appunti.txt"), b"x").unwrap();
        let elenco = lavori(&app, creata + 60);
        assert_eq!(elenco.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), [buona.as_str()]);
        assert_eq!(leggi_mappa(&app, "00000000000000aa", creata + 60), None);
        // All'avvio i file rovinati se ne vanno (un dato in chiaro che non serve più a niente).
        assert_eq!(togli_scadute(&app, creata + 60), 3);
        let mut restano = vec![format!("{buona}.json"), "appunti.txt".to_string()];
        restano.sort();
        assert_eq!(file_delle_mappe(&app), restano);
    }

    #[test]
    fn togli_tutte_svuota_la_cartella_delle_mappe() {
        let app = cartella_di_prova("pseudonimi-togli-tutte").join("app");
        assert_eq!(togli_tutte(&app).unwrap(), 0, "senza cartella non è un errore");
        for i in 0..3 {
            salva_mappa(&app, &mappa_di(REFERTO, 1_800_000_000 + i)).unwrap();
        }
        assert_eq!(togli_tutte(&app).unwrap(), 3);
        assert!(file_delle_mappe(&app).is_empty());
    }

    #[test]
    fn all_avvio_le_mappe_scadute_se_ne_vanno() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-avvio");
        let app = d.join("app");
        let adesso = crate::adesso();
        salva_mappa(&app, &mappa_di(REFERTO, adesso - GIORNI_DELLA_MAPPA * GIORNO - 1)).unwrap();
        let nuova = salva_mappa(&app, &mappa_di(REFERTO, adesso)).unwrap();
        let _app = TascabileApp::new(piattaforma, Instant::now());
        assert_eq!(file_delle_mappe(&app), [format!("{nuova}.json")]);
        let d = diagnosi_della_prova();
        assert!(d.contains("] pseudonimi: mappe scadute o rovinate tolte all'avvio: 1\n"), "{d}");
    }

    /// Piano, compito 2: «Cancella i dati nascosti» nelle Impostazioni (sezione «Sicurezza e
    /// privacy») c'è solo con dei lavori aperti, chiede conferma e toglie tutte le mappe.
    #[test]
    fn cancella_dati_toglie_le_mappe() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-cancella");
        let app = d.join("app");
        let adesso = crate::adesso();
        for i in 0..2 {
            salva_mappa(&app, &mappa_di(REFERTO, adesso - i)).unwrap();
        }
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        dalle_impostazioni(&mut h, CANCELLA_DATI_NASCOSTI);
        // Il dialogo chiede; Annulla lascia tutto com'è.
        h.get_by_label(CANCELLARE_I_DATI_NASCOSTI);
        tocca(&mut h, ANNULLA);
        assert!(h.query_by_label(CANCELLARE_I_DATI_NASCOSTI).is_none());
        assert_eq!(lavori(&app, adesso).len(), 2);
        // Indietro chiude il dialogo, e si resta nelle Impostazioni.
        tocca(&mut h, CANCELLA_DATI_NASCOSTI);
        h.key_press(egui::Key::BrowserBack);
        h.run_steps(3);
        assert!(h.query_by_label(CANCELLARE_I_DATI_NASCOSTI).is_none());
        assert_eq!(h.state().schermata, crate::Schermata::Impostazioni);
        // Cancella: le mappe se ne vanno, e la riga con loro.
        tocca(&mut h, CANCELLA_DATI_NASCOSTI);
        tocca(&mut h, CANCELLA);
        assert!(file_delle_mappe(&app).is_empty());
        h.run_steps(3);
        assert!(h.query_by_label(CANCELLA_DATI_NASCOSTI).is_none(), "la riga resta senza lavori");
        h.get_by_label(DATI_NASCOSTI_CANCELLATI);
        let d = diagnosi_della_prova();
        assert!(d.contains("] pseudonimi: mappe cancellate dalle impostazioni: 2\n"), "{d}");
        assert!(!d.contains("Zanzibar") && !d.contains("Kilimangiaro"), "{d}");
    }

    /// Piano, compito 3: la prima volta lo schermo comincia con l'avviso della sezione 10, che si
    /// chiude solo con «Ho capito» (Indietro esce dallo schermo); poi resta dietro il pulsante «i».
    #[test]
    fn la_prima_volta_si_legge_l_avviso() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-avviso");
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        dal_nuovo(&mut h);
        assert_eq!(h.state().schermata, crate::Schermata::Pseudonimi);
        h.get_by_label(AVVISO_TITOLO);
        h.get_by_label(AVVISO_TESTO);
        // Senza «Ho capito» non si va avanti: Indietro torna alla Home, e l'avviso resta da leggere.
        indietro(&mut h);
        assert_eq!(h.state().schermata, crate::Schermata::Home);
        assert!(!crate::impostazioni::leggi_avviso_pseudonimi(&d.join("app")));
        dal_nuovo(&mut h);
        h.get_by_label(AVVISO_TITOLO);
        tocca(&mut h, HO_CAPITO);
        assert!(h.query_by_label(AVVISO_TITOLO).is_none(), "l'avviso è rimasto");
        assert!(crate::impostazioni::leggi_avviso_pseudonimi(&d.join("app")));
        h.get_by_role_and_label(Role::Button, INCOLLA_UN_TESTO);
        // La volta dopo non c'è; il pulsante «i» lo rimostra, e Indietro lo chiude soltanto.
        indietro(&mut h);
        assert_eq!(h.state().schermata, crate::Schermata::Home);
        dal_nuovo(&mut h);
        assert_eq!(h.state().schermata, crate::Schermata::Pseudonimi);
        assert!(h.query_by_label(AVVISO_TITOLO).is_none(), "l'avviso c'è ancora");
        tocca(&mut h, AVVISO);
        h.get_by_label(AVVISO_TITOLO);
        indietro(&mut h);
        assert!(h.query_by_label(AVVISO_TITOLO).is_none());
        assert_eq!(h.state().schermata, crate::Schermata::Pseudonimi);
        let d = diagnosi_della_prova();
        assert_eq!(d.matches("] pseudonimi: avviso letto\n").count(), 1, "{d}");
    }

    /// Piano, compito 3: dal menu di un documento Word parte il testo del documento come si
    /// legge; Indietro torna al documento, che non è cambiato.
    #[test]
    fn dal_menu_di_word_parte_col_testo_del_documento() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-word");
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        let percorso = d.join("radice/Referto.docx");
        docx(&percorso, REFERTO);
        let originale = std::fs::read(&percorso).unwrap();
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        h.state_mut().apri_file(&percorso, "Referto.docx");
        aspetta(&mut h, "il documento", |a| !a.documento_in_apertura());
        assert_eq!(h.state().schermata, crate::Schermata::Editor);
        tocca(&mut h, crate::schermo_editor::MENU);
        tocca(&mut h, NASCONDI);
        assert_eq!(h.state().schermata, crate::Schermata::Pseudonimi);
        assert_eq!(h.state().pseudonimi.testo_in_revisione(), Some(REFERTO));
        let scelte = h.state().pseudonimi.scelte_in_revisione();
        let valori: Vec<&str> = scelte.iter().map(|t| &REFERTO[t.da..t.a]).collect();
        for dato in ["Zanzibar Kilimangiaro", "03/04/1950", "335 1234567"] {
            assert!(valori.contains(&dato), "manca «{dato}» fra {valori:?}");
        }
        // L'avviso già letto non c'è.
        assert!(h.query_by_label(AVVISO_TITOLO).is_none());
        indietro(&mut h);
        assert_eq!(h.state().schermata, crate::Schermata::Editor);
        assert!(!h.state().modifiche_da_salvare(), "il documento ha delle modifiche");
        assert_eq!(std::fs::read(&percorso).unwrap(), originale);
        let d = diagnosi_della_prova();
        assert!(d.contains(&format!("] pseudonimi: dal word, {} byte\n", REFERTO.len())), "{d}");
        assert!(d.contains("] pseudonimi: dati trovati: "), "{d}");
        assert!(!d.contains("Zanzibar") && !d.contains("Kilimangiaro") && !d.contains("1234567"), "{d}");
    }

    /// Piano, compito 3: dal menu di un PDF parte il testo delle sue pagine, letto sul suo thread.
    #[test]
    fn dal_menu_del_pdf_parte_col_testo_delle_pagine() {
        let (mut h, _) = col_file_aperto("pseudonimi-pdf", "Pagina.pdf", &tascabile_pdf::prova::pagina_italiana());
        assert_eq!(h.state().schermata, crate::Schermata::Pdf);
        tocca(&mut h, crate::schermo_pdf::MENU);
        tocca(&mut h, NASCONDI);
        aspetta(&mut h, "il testo del pdf", |a| !a.pseudonimi.legge());
        assert_eq!(h.state().schermata, crate::Schermata::Pseudonimi);
        let testo = h.state().pseudonimi.testo_in_revisione().expect("il testo da controllare").to_string();
        for riga in tascabile_pdf::prova::RIGHE {
            assert!(testo.contains(riga), "manca «{riga}» in {testo:?}");
        }
        indietro(&mut h);
        assert_eq!(h.state().schermata, crate::Schermata::Pdf);
        assert!(diagnosi_della_prova().contains("] pseudonimi: dal pdf, 1 pagine, "));
    }

    /// Piano, compito 3: un PDF senza testo (una scansione non riconosciuta) lo dice e rimanda a
    /// «Riconosci testo»; si resta nel lettore.
    #[test]
    fn da_un_pdf_senza_testo_lo_dice() {
        let (mut h, _) = col_file_aperto("pseudonimi-scansione", "Scansione.pdf", &tascabile_pdf::prova::scansione_italiana());
        tocca(&mut h, crate::schermo_pdf::MENU);
        tocca(&mut h, NASCONDI);
        aspetta(&mut h, "il testo del pdf", |a| !a.pseudonimi.legge());
        assert_eq!(h.state().schermata, crate::Schermata::Pdf);
        h.get_by_label(PDF_SENZA_TESTO);
        h.get_by_label(SPIEGA_PDF_SENZA_TESTO);
        assert!(diagnosi_della_prova().contains("] pseudonimi: dal pdf, 1 pagine, senza testo\n"));
    }

    /// Piano, compito 3: coi rettangoli di Oscura non applicati non si parte, come per le altre
    /// uscite (nel file il testo sotto c'è ancora).
    #[test]
    fn con_oscura_non_applicato_non_parte() {
        let (mut h, _) = col_file_aperto("pseudonimi-oscura", "Pagina.pdf", &tascabile_pdf::prova::pagina_italiana());
        let mut oscura = crate::pdf_modifica::Oscura::default();
        oscura.pagina = Some(0);
        oscura.rettangoli.push([60.0, 700.0, 300.0, 760.0]);
        h.state_mut().pdf.as_mut().unwrap().modifica.oscura = Some(oscura);
        tocca(&mut h, crate::schermo_pdf::MENU);
        tocca(&mut h, NASCONDI);
        h.run_steps(4);
        assert_eq!(h.state().schermata, crate::Schermata::Pdf);
        assert!(!h.state().pseudonimi.legge());
        h.get_by_label(crate::pdf_modifica::PRIMA_APPLICA);
        assert!(!diagnosi_della_prova().contains("] pseudonimi: dal pdf"));
    }

    /// Piano, compito 3: dalla Home «Incolla un testo» prende gli appunti; senza testo negli
    /// appunti lo dice.
    #[test]
    fn incolla_un_testo_parte_dagli_appunti() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-incolla");
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        dal_nuovo(&mut h);
        tocca(&mut h, INCOLLA_UN_TESTO);
        h.get_by_label(APPUNTI_VUOTI);
        assert_eq!(h.state().pseudonimi.testo_in_revisione(), None);
        h.state().piattaforma.copia_testo(REFERTO);
        tocca(&mut h, INCOLLA_UN_TESTO);
        assert_eq!(h.state().pseudonimi.testo_in_revisione(), Some(REFERTO));
        // Indietro torna all'inizio dello schermo, poi alla Home.
        indietro(&mut h);
        h.get_by_role_and_label(Role::Button, INCOLLA_UN_TESTO);
        indietro(&mut h);
        assert_eq!(h.state().schermata, crate::Schermata::Home);
        let d = diagnosi_della_prova();
        assert!(d.contains(&format!("] pseudonimi: dagli appunti, {} byte\n", REFERTO.len())), "{d}");
        assert!(!d.contains("Zanzibar"), "{d}");
    }

    /// L'app con l'avviso già letto, nel passo «Controlla» di `testo`, incollato dalla Home.
    fn al_controllo(prova: &str, testo: &str) -> (Telefono, PathBuf) {
        let (piattaforma, d) = piattaforma_di_prova(prova);
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        piattaforma.copia_testo(testo);
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        dal_nuovo(&mut h);
        tocca(&mut h, INCOLLA_UN_TESTO);
        h.run_steps(4);
        assert_eq!(h.state().pseudonimi.testo_in_revisione(), Some(testo));
        (h, d)
    }

    /// Un tocco sul carattere che mostra il byte `byte` del testo sullo schermo.
    fn tocca_il_byte(h: &mut Telefono, byte: usize) {
        let punto = h.state().byte_sullo_schermo_di_prova(byte).expect("il byte non è sullo schermo");
        h.event(egui::Event::PointerMoved(punto));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: punto, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run_steps(3);
    }

    /// I valori scelti nel passo «Controlla», col loro tipo.
    fn scelti(h: &Telefono) -> Vec<(String, Tipo)> {
        let testo = h.state().pseudonimi.testo_in_revisione().unwrap_or_default();
        h.state().pseudonimi.scelte_in_revisione().iter().map(|s| (testo[s.da..s.a].to_string(), s.tipo)).collect()
    }

    /// Piano, compito 4: ogni dato trovato è evidenziato col tipo scritto accanto (non solo il
    /// colore); un tocco su un dato lo lascia in chiaro, con tutte le volte che compare.
    #[test]
    fn un_tocco_su_un_dato_lo_lascia_in_chiaro() {
        let testo = format!("{REFERTO}\nRichiamare Zanzibar Kilimangiaro domani.");
        let (mut h, _) = al_controllo("pseudonimi-tocco-dato", &testo);
        let nome = "Zanzibar Kilimangiaro".to_string();
        assert_eq!(scelti(&h).iter().filter(|(v, t)| *v == nome && *t == Tipo::Nome).count(), 2, "{:?}", scelti(&h));
        // Il tipo si legge accanto al dato, nel testo sullo schermo.
        let col_tipo = format!("{nome} {}", t(nome_del_tipo(Tipo::Nome)));
        assert_eq!(h.query_all_by_label_contains(&col_tipo).count(), 2, "il tipo non si legge accanto al nome");
        tocca_il_byte(&mut h, testo.find("Zanzibar").unwrap() + 3);
        assert!(scelti(&h).iter().all(|(v, _)| *v != nome), "il nome è ancora scelto: {:?}", scelti(&h));
        assert!(scelti(&h).iter().any(|(v, _)| v == "335 1234567"), "il telefono non è più scelto");
        assert_eq!(h.query_all_by_label_contains(&col_tipo).count(), 0);
        let d = diagnosi_della_prova();
        assert!(d.contains("] pseudonimi: tocco, dati scelti: "), "{d}");
        assert!(!d.contains("Zanzibar") && !d.contains("Kilimangiaro"), "{d}");
    }

    /// Piano, compito 4: un tocco su una parola che non è un dato la nasconde, con tutte le volte
    /// che compare; un tocco su uno spazio non fa niente.
    #[test]
    fn un_tocco_su_una_parola_la_nasconde_ovunque() {
        let testo = format!("{REFERTO}\nControllo della polmonite fra sette giorni.");
        let (mut h, _) = al_controllo("pseudonimi-tocco-parola", &testo);
        let prima = scelti(&h);
        assert!(prima.iter().all(|(v, _)| v != "polmonite"));
        tocca_il_byte(&mut h, testo.find(" fra").unwrap());
        assert_eq!(scelti(&h), prima, "un tocco su uno spazio ha cambiato le scelte");
        tocca_il_byte(&mut h, testo.rfind("polmonite").unwrap() + 4);
        let polmoniti: Vec<(String, Tipo)> = scelti(&h).into_iter().filter(|(v, _)| v == "polmonite").collect();
        assert_eq!(polmoniti, [("polmonite".to_string(), Tipo::Altro), ("polmonite".to_string(), Tipo::Altro)]);
        assert_eq!(h.query_all_by_label_contains(&format!("polmonite {}", t(nome_del_tipo(Tipo::Altro)))).count(), 2);
    }

    /// Piano, compito 4: in testa, quanti dati diversi per tipo (come diventeranno segnaposto), e
    /// la riga che ricorda i dati indiretti; i conteggi cambiano coi tocchi.
    #[test]
    fn i_conteggi_seguono_le_scelte() {
        let (mut h, _) = al_controllo("pseudonimi-conteggi", REFERTO);
        h.get_by_label(DATI_INDIRETTI);
        // Gli stessi conti della libreria, fatti qui su una revisione uguale.
        let mut r = Revisione::nuova(REFERTO).unwrap();
        let attesi = |r: &Revisione| conteggi(r);
        for (tipo, n) in attesi(&r) {
            h.get_by_label(&conteggio_scritto(tipo, n));
        }
        let byte = REFERTO.find("335").unwrap();
        tocca_il_byte(&mut h, byte);
        r.tocca(byte);
        assert!(attesi(&r).iter().all(|(tipo, _)| *tipo != Tipo::Telefono));
        assert!(h.query_by_label_contains(&format!("{}:", t(nome_del_tipo(Tipo::Telefono)))).is_none(), "il conteggio dei telefoni è rimasto");
        for (tipo, n) in attesi(&r) {
            h.get_by_label(&conteggio_scritto(tipo, n));
        }
        // Senza nessun dato lo dice.
        let (h, _) = al_controllo("pseudonimi-conteggi-zero", "Ricoverato in medicina per polmonite.");
        h.get_by_label(NESSUN_DATO);
    }

    /// Un telefono di questa misura (dp) e densità.
    fn telefono_di(app: TascabileApp, misura: egui::Vec2, densita: f32) -> Telefono {
        let mut h = egui_kittest::Harness::builder().with_size(misura).with_pixels_per_point(densita).build_ui_state(
            |ui, app: &mut TascabileApp| {
                let ctx = ui.ctx().clone();
                app.passo_logica(&ctx);
                app.disegna(ui);
            },
            app,
        );
        h.run_steps(4);
        h
    }

    /// La voce si raggiunge nei menu di Word e del PDF, anche col menu del PDF più lungo (con
    /// «Ripeti» in cima, sui telefoni stretti) e sul telefono da 360 × 760 dp, dove il menu scorre;
    /// la cima del menu resta com'era.
    #[test]
    fn la_voce_sta_nei_menu_anche_sui_telefoni_stretti() {
        for (nome, misura) in [("372", egui::vec2(372.0, 827.0)), ("360", egui::vec2(360.0, 760.0))] {
            let schermo = egui::Rect::from_min_size(egui::Pos2::ZERO, misura);
            let (piattaforma, d) = piattaforma_di_prova(&format!("pseudonimi-menu-{nome}"));
            let (pdf, word) = (d.join("radice/Pagina.pdf"), d.join("radice/Referto.docx"));
            std::fs::write(&pdf, tascabile_pdf::prova::pagina_italiana()).unwrap();
            docx(&word, REFERTO);
            let mut h = telefono_di(TascabileApp::new(piattaforma, Instant::now()), misura, 3.0);
            // Il PDF con una modifica annullata: «Ripeti» va in cima al menu.
            h.state_mut().apri_file(&pdf, "Pagina.pdf");
            aspetta(&mut h, "il lettore", |a| a.schermata == crate::Schermata::Pdf && a.pdf_in_attesa() == Some(false));
            h.state_mut().modifica_pdf(tascabile_pdf::prova::nota(0, [100.0, 700.0]));
            h.state_mut().aspetta_il_motore_pdf();
            h.run_steps(3);
            tocca(&mut h, crate::pdf_lavoro::ANNULLA_MODIFICA);
            h.state_mut().aspetta_il_motore_pdf();
            h.run_steps(3);
            tocca(&mut h, crate::schermo_pdf::MENU);
            for voce in [crate::pdf_lavoro::RIPETI_MODIFICA, crate::pdf_lavoro::SALVA, crate::schermo_pdf::INFORMAZIONI] {
                let r = h.get_by_role_and_label(Role::Button, voce).rect();
                assert!(schermo.contains_rect(r), "{nome}, pdf: «{voce}» esce dallo schermo: {r:?}");
            }
            // In fondo, se il menu è più alto dello schermo, ci si arriva scorrendo.
            h.get_by_role_and_label(Role::Button, NASCONDI).scroll_to_me();
            h.run_steps(6);
            let r = h.get_by_role_and_label(Role::Button, NASCONDI).rect();
            assert!(schermo.contains_rect(r), "{nome}, pdf: «{NASCONDI}» non si raggiunge: {r:?}");
            tocca(&mut h, NASCONDI);
            aspetta(&mut h, "il testo del pdf", |a| !a.pseudonimi.legge());
            assert_eq!(h.state().schermata, crate::Schermata::Pseudonimi, "{nome}");
            indietro(&mut h);
            assert_eq!(h.state().schermata, crate::Schermata::Pdf, "{nome}");
            // Il documento Word.
            h.state_mut().apri_file(&word, "Referto.docx");
            aspetta(&mut h, "il documento", |a| !a.documento_in_apertura() && a.schermata == crate::Schermata::Editor);
            tocca(&mut h, crate::schermo_editor::MENU);
            for voce in ["Salva", NASCONDI] {
                let r = h.get_by_role_and_label(Role::Button, voce).rect();
                assert!(schermo.contains_rect(r), "{nome}, word: «{voce}» esce dallo schermo: {r:?}");
            }
        }
    }

    /// Dal passo «Controlla» di `testo`, «Avanti».
    fn al_testo_pronto(prova: &str, testo: &str) -> (Telefono, PathBuf) {
        let (mut h, d) = al_controllo(prova, testo);
        tocca(&mut h, AVANTI);
        assert!(h.state().pseudonimi.testo_pronto().is_some(), "«Avanti» non ha portato al testo pronto");
        (h, d)
    }

    /// Piano, compito 5: «Avanti» salva la mappa e mostra il testo coi segnaposto; «Copia» lo
    /// mette negli appunti (sul telefono sensibili e svuotati dopo 2 minuti).
    #[test]
    fn copia_mette_il_testo_coi_segnaposto_negli_appunti() {
        let (mut h, d) = al_testo_pronto("pseudonimi-copia", REFERTO);
        let pronto = h.state().pseudonimi.testo_pronto().unwrap().to_string();
        assert!(pronto.contains("[NOME_1]") && pronto.contains("[TELEFONO_1]"), "{pronto}");
        assert!(!pronto.contains("Zanzibar") && !pronto.contains("1234567") && !pronto.contains("1950"), "{pronto}");
        assert!(pronto.contains("polmonite") && pronto.contains("medicina"), "il contenuto clinico è cambiato: {pronto}");
        let lavori = lavori(&d.join("app"), crate::adesso());
        assert_eq!(lavori.len(), 1);
        assert!(lavori[0].dati >= 3, "{lavori:?}");
        tocca(&mut h, COPIA);
        assert_eq!(h.state().piattaforma.incolla_testo().as_deref(), Some(pronto.as_str()));
        h.get_by_label(COPIATO);
        let d = diagnosi_della_prova();
        assert!(d.contains(&format!("] pseudonimi: testo copiato, {} byte\n", pronto.len())), "{d}");
    }

    /// Piano, compito 5 e regola 2: «Condividi» passa dal cancello del blocco; con l'app bloccata
    /// il testo non esce (e non si vede); sbloccata, esce dal foglio di condivisione.
    #[test]
    fn con_l_app_bloccata_il_testo_non_esce() {
        let (mut h, _) = al_testo_pronto("pseudonimi-blocco", REFERTO);
        let pronto = h.state().pseudonimi.testo_pronto().unwrap().to_string();
        h.state_mut().blocca_di_prova();
        h.run_steps(3);
        assert!(h.query_all_by_label_contains("NOME_1").next().is_none(), "il testo si vede dietro il blocco");
        h.state_mut().condividi_il_testo_pronto();
        let d = diagnosi_della_prova();
        assert!(d.contains("] blocco: condivisione di un testo non partita, app bloccata\n"), "{d}");
        assert!(!d.contains("] condividi testo:"), "{d}");
        h.state_mut().sblocca_di_prova();
        h.run_steps(3);
        tocca(&mut h, CONDIVIDI);
        let d = diagnosi_della_prova();
        assert!(d.contains(&format!("] condividi testo: {} caratteri\n", pronto.chars().count())), "{d}");
        assert!(d.contains(&format!("] pseudonimi: testo condiviso, {} byte\n", pronto.len())), "{d}");
        // Un'uscita trattenuta non stampa il testo.
        let uscita = crate::blocco::Uscita::Testo { testo: TestoRiservato::nuovo(pronto.clone()), titolo: CONDIVIDI_IL_TESTO };
        assert!(!format!("{uscita:?}").contains("NOME_1"));
    }

    /// Piano, compito 5: se nel testo pronto sembra rimasto un dato, si vede in rosso con
    /// «Torna a controllare»; tornando, la mappa di quel testo (mai uscito) se ne va.
    #[test]
    fn i_residui_si_vedono_e_si_torna_a_controllare() {
        let (mut h, d) = al_controllo("pseudonimi-residui", REFERTO);
        // Il telefono lasciato in chiaro con un tocco: il secondo controllo lo trova.
        tocca_il_byte(&mut h, REFERTO.find("335").unwrap());
        tocca(&mut h, AVANTI);
        h.get_by_label(&tascabile_touch::tf!(FORSE_RESTA, 1));
        assert_eq!(h.query_all_by_label_contains(&format!("335 1234567 {}", t(DA_GUARDARE))).count(), 1);
        assert_eq!(lavori(&d.join("app"), crate::adesso()).len(), 1);
        tocca(&mut h, TORNA_A_CONTROLLARE);
        assert!(h.state().pseudonimi.testo_in_revisione().is_some(), "non si è tornati a controllare");
        h.run_steps(3);
        assert!(lavori(&d.join("app"), crate::adesso()).is_empty(), "la mappa di un testo mai uscito è rimasta");
    }

    /// Piano, regola 1: nella diagnosi niente del testo, dei valori, dei segnaposto: solo conteggi
    /// e misure, per tutto il giro.
    #[test]
    fn la_diagnosi_non_ha_ne_testo_ne_valori() {
        let testo = format!("{REFERTO}\nControllo della polmonite fra sette giorni, chiamare zanzibar@esempio.it.");
        let (mut h, _) = al_controllo("pseudonimi-diagnosi", &testo);
        tocca_il_byte(&mut h, testo.rfind("polmonite").unwrap());
        tocca(&mut h, AVANTI);
        tocca(&mut h, COPIA);
        tocca(&mut h, CONDIVIDI);
        tocca(&mut h, AVVISO);
        tocca(&mut h, HO_CAPITO);
        indietro(&mut h);
        indietro(&mut h);
        let d = diagnosi_della_prova();
        assert!(d.contains("] pseudonimi: "), "{d}");
        for vietato in ["Zanzibar", "zanzibar", "Kilimangiaro", "1234567", "1950", "polmonite", "medicina", "NOME_", "TELEFONO_", "esempio.it"] {
            assert!(!d.contains(vietato), "«{vietato}» nella diagnosi:\n{d}");
        }
    }

    /// Una risposta inventata dell'IA, coi segnaposto del referto (anche scritti male).
    const RISPOSTA: &str = "Sintesi: [NOME_1], nato il [DATA_NASCITA_1], ha una polmonite.\n\
                            Richiamare **[nome_1]** al [TELEFONO_1].";

    /// Piano, compito 6: dal testo pronto «Rimetti i dati», «Incolla la risposta»: i segnaposto
    /// tornano i valori (anche quelli storpiati che il ritorno riconosce); «Copia» la porta negli
    /// appunti. Lo stesso lavoro si ritrova dalla Home, nell'elenco.
    #[test]
    fn la_risposta_incollata_torna_coi_valori() {
        let (mut h, _) = al_testo_pronto("pseudonimi-ritorno", REFERTO);
        tocca(&mut h, COPIA);
        tocca(&mut h, RIMETTI_I_DATI);
        // Gli appunti hanno ancora il testo coi segnaposto: si incolla la risposta vera.
        h.state().piattaforma.copia_testo(RISPOSTA);
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        let rimesso = h.state().pseudonimi.testo_rimesso().expect("la risposta coi dati").to_string();
        assert_eq!(
            rimesso,
            "Sintesi: Zanzibar Kilimangiaro, nato il 03/04/1950, ha una polmonite.\nRichiamare **Zanzibar Kilimangiaro** al 335 1234567."
        );
        h.get_by_label(&tascabile_touch::tf!(DATI_RIMESSI, 4));
        tocca(&mut h, COPIA);
        assert_eq!(h.state().piattaforma.incolla_testo().as_deref(), Some(rimesso.as_str()));
        // Fuori dallo schermo, e dentro dalla Home: il lavoro è nell'elenco, e si riapre.
        indietro(&mut h);
        indietro(&mut h);
        indietro(&mut h);
        indietro(&mut h);
        assert_eq!(h.state().schermata, crate::Schermata::Home);
        dal_nuovo(&mut h);
        let lavori = lavori(&h.state().piattaforma.cartella_app(), crate::adesso());
        assert_eq!(lavori.len(), 1);
        let (data, ora) = quando_del_lavoro(lavori[0].creata);
        tocca(&mut h, &tascabile_touch::tf!(LAVORO_DEL, data, ora));
        h.state().piattaforma.copia_testo("Va tutto bene per [NOME_1].");
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        assert_eq!(h.state().pseudonimi.testo_rimesso(), Some("Va tutto bene per Zanzibar Kilimangiaro."));
        let d = diagnosi_della_prova();
        assert!(d.contains("] pseudonimi: risposta, "), "{d}");
        for vietato in ["Zanzibar", "Kilimangiaro", "1234567", "1950", "NOME_", "Sintesi"] {
            assert!(!d.contains(vietato), "«{vietato}» nella diagnosi:\n{d}");
        }
    }

    /// Piano, compito 6: i segnaposto che la mappa non ha (inventati o storpiati dall'IA) restano
    /// come sono, si vedono in rosso col loro avviso e si contano; non si indovina.
    #[test]
    fn i_segnaposto_inventati_si_vedono_e_si_contano() {
        let (mut h, _) = al_testo_pronto("pseudonimi-sconosciuti", REFERTO);
        tocca(&mut h, RIMETTI_I_DATI);
        h.state().piattaforma.copia_testo("Per [NOME_1] e [NOME_9], via [INDIRIZZO_1]; ancora [NOME_9].");
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        let rimesso = h.state().pseudonimi.testo_rimesso().unwrap().to_string();
        assert_eq!(rimesso, "Per Zanzibar Kilimangiaro e [NOME_9], via [INDIRIZZO_1]; ancora [NOME_9].");
        h.get_by_label(&tascabile_touch::tf!(SCONOSCIUTI, 3));
        // Della mappa la risposta usa solo [NOME_1].
        let dati = lavori(&h.state().piattaforma.cartella_app(), crate::adesso())[0].dati;
        h.get_by_label(&tascabile_touch::tf!(MAI_TORNATI, dati - 1));
        let etichetta = t(NON_RICONOSCIUTO);
        let mostrato = h.get_by_label_contains("Per Zanzibar").accesskit_node().value().unwrap_or_default();
        assert_eq!(mostrato.matches(etichetta).count(), 3, "{mostrato}");
        assert!(mostrato.contains(&format!("[NOME_9] {etichetta}")) && mostrato.contains(&format!("[INDIRIZZO_1] {etichetta}")), "{mostrato}");
    }

    /// Piano, compito 6 e regola 6: «Apri come documento» apre un documento Word NUOVO con la
    /// risposta (da salvare, con Salva che chiede dove); il documento di partenza non cambia, e se
    /// aveva modifiche prima si chiede se salvarle.
    #[test]
    fn apri_come_documento_non_tocca_l_originale() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-documento");
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        let percorso = d.join("radice/Referto.docx");
        docx(&percorso, REFERTO);
        let originale = std::fs::read(&percorso).unwrap();
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        h.state_mut().apri_file(&percorso, "Referto.docx");
        aspetta(&mut h, "il documento", |a| !a.documento_in_apertura());
        // Una modifica non salvata nel documento di partenza.
        h.state_mut().editor_mut().unwrap().s.dirty = true;
        tocca(&mut h, crate::schermo_editor::MENU);
        tocca(&mut h, NASCONDI);
        tocca(&mut h, AVANTI);
        tocca(&mut h, RIMETTI_I_DATI);
        h.state().piattaforma.copia_testo(RISPOSTA);
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        let rimesso = h.state().pseudonimi.testo_rimesso().unwrap().to_string();
        tocca(&mut h, APRI_COME_DOCUMENTO);
        // Prima «Salvare le modifiche?» per il documento di partenza: «Non salvare».
        tocca(&mut h, "Non salvare");
        assert_eq!(h.state().schermata, crate::Schermata::Editor);
        let e = h.state().editor().unwrap();
        assert_eq!(e.origine, tascabile_word::salva::Origine::Nuovo);
        assert!(e.s.dirty, "il documento nuovo non chiede di essere salvato");
        assert_eq!(tascabile_word::editor::testo_del_documento(&e.s), rimesso);
        assert_eq!(std::fs::read(&percorso).unwrap(), originale, "il documento di partenza è cambiato");
        let d = diagnosi_della_prova();
        assert!(d.contains(&format!("] pseudonimi: risposta aperta come documento nuovo, {} byte\n", rimesso.len())), "{d}");
    }

    /// Piano, compito 6: dall'elenco un lavoro si elimina, dopo la conferma; la sua mappa se ne va.
    #[test]
    fn un_lavoro_si_elimina_dall_elenco() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-elimina");
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        let app = d.join("app");
        let creata = crate::adesso() - 2 * GIORNO;
        let id = salva_mappa(&app, &mappa_di(REFERTO, creata)).unwrap();
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        dal_nuovo(&mut h);
        let (data, ora) = quando_del_lavoro(creata);
        h.get_by_role_and_label(Role::Button, &tascabile_touch::tf!(LAVORO_DEL, data, ora));
        let elimina = tascabile_touch::tf!(ELIMINA_IL_LAVORO, data, ora);
        tocca(&mut h, &elimina);
        h.get_by_label(ELIMINARE_IL_LAVORO);
        tocca(&mut h, ANNULLA);
        assert!(app.join(CARTELLA_MAPPE).join(format!("{id}.json")).exists());
        tocca(&mut h, &elimina);
        tocca(&mut h, ELIMINA);
        assert!(!app.join(CARTELLA_MAPPE).join(format!("{id}.json")).exists());
        h.get_by_label(NESSUN_LAVORO);
        assert!(diagnosi_della_prova().contains("] pseudonimi: lavoro eliminato\n"));
    }

    /// Piano, regola 5: una mappa scaduta mentre lo schermo era aperto non rimette niente, e se
    /// ne va dal disco.
    #[test]
    fn una_mappa_scaduta_non_rimette_niente() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-scaduta");
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        let app = d.join("app");
        let creata = crate::adesso() - GIORNO;
        let id = salva_mappa(&app, &mappa_di(REFERTO, creata)).unwrap();
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        dal_nuovo(&mut h);
        let (data, ora) = quando_del_lavoro(creata);
        tocca(&mut h, &tascabile_touch::tf!(LAVORO_DEL, data, ora));
        // Con «Rimetti i dati» aperto la mappa scade: la stessa, con la data di otto giorni fa.
        // Senza aspettare la scadenza vera: una prova che dorme dipende dal carico del PC.
        let scaduta = mappa_di(REFERTO, crate::adesso() - (GIORNI_DELLA_MAPPA + 1) * GIORNO);
        std::fs::write(file_della_mappa(&app, &id).unwrap(), scaduta.in_json()).unwrap();
        h.state().piattaforma.copia_testo(RISPOSTA);
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        assert_eq!(h.state().pseudonimi.testo_rimesso(), None);
        h.get_by_label(LAVORO_SCADUTO);
        assert!(lavori(&app, crate::adesso()).is_empty());
        assert!(file_delle_mappe(&app).is_empty(), "la mappa scaduta è rimasta sul disco");
    }

    /// Il testo dell'errore sullo schermo, se c'è.
    fn errore(h: &Telefono) -> Option<&str> {
        h.state().errore.as_ref().map(|e| e.testo.as_str())
    }

    /// Revisione del 12/12: un testo più grande di quello che Android porta negli appunti non si
    /// prende. «Copia» non riuscirebbe, lo schermo direbbe «Copiato» e negli appunti resterebbe il
    /// testo di partenza, coi dati, pronto da incollare nell'IA.
    #[test]
    fn un_testo_che_non_starebbe_negli_appunti_non_si_prende() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-tetto-entrata");
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        dal_nuovo(&mut h);
        let riga = "Polmonite basale destra, terapia in corso.\n";
        let troppo = riga.repeat(MASSIMO_BYTE_PER_USCIRE / riga.len() + 1);
        assert!(troppo.len() > MASSIMO_BYTE_PER_USCIRE && troppo.len() < tascabile_pseudonimi::MASSIMO_BYTE_TESTO);
        h.state().piattaforma.copia_testo(&troppo);
        tocca(&mut h, INCOLLA_UN_TESTO);
        assert_eq!(h.state().pseudonimi.testo_in_revisione().map(str::len), None, "è entrato un testo che non starebbe negli appunti");
        assert_eq!(errore(&h), Some(TROPPO_LUNGO));
        // Revisione finale del 12/12, R6: il testo rifiutato, coi dati, non resta negli appunti.
        assert_ne!(h.state().piattaforma.incolla_testo().map(|t| t.len()), Some(troppo.len()), "il testo rifiutato è rimasto negli appunti");
        let diagnosi = diagnosi_della_prova();
        assert!(diagnosi.contains("] pseudonimi: dagli appunti, testo oltre il tetto degli appunti\n"), "{diagnosi}");
        assert!(!diagnosi.contains("Polmonite"), "{diagnosi}");
    }

    /// Revisione del 12/12: coi segnaposto il testo può allungarsi («[DATA_NASCITA_1]» è più
    /// lungo di una data). Se supera il tetto non è pronto, e la sua mappa non resta sul disco.
    #[test]
    fn il_testo_pronto_oltre_il_tetto_non_esce() {
        let testo = "Il paziente è nato il 03/04/1950 e sta bene.";
        let (mut h, d) = al_controllo("pseudonimi-tetto-pronto", testo);
        h.state_mut().pseudonimi.tetto_di_prova = Some(testo.len());
        tocca(&mut h, AVANTI);
        assert_eq!(h.state().pseudonimi.testo_pronto(), None, "è pronto un testo che non starebbe negli appunti");
        assert_eq!(errore(&h), Some(TROPPO_LUNGO));
        assert!(file_delle_mappe(&d.join("app")).is_empty(), "la mappa di un testo che non esce è rimasta");
    }

    /// Revisione del 12/12: la risposta dell'IA, e la risposta coi dati rimessi, stanno nello
    /// stesso tetto: oltre, «Copia» non riuscirebbe e lo schermo direbbe «Copiato».
    #[test]
    fn la_risposta_oltre_il_tetto_non_si_rimette() {
        let (mut h, _) = al_testo_pronto("pseudonimi-tetto-risposta", REFERTO);
        tocca(&mut h, COPIA);
        tocca(&mut h, RIMETTI_I_DATI);
        // La risposta sta nel tetto, ma coi dati rimessi lo supera.
        let risposta = "Va tutto bene per [NOME_1].";
        h.state_mut().pseudonimi.tetto_di_prova = Some(risposta.len());
        h.state().piattaforma.copia_testo(risposta);
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        assert_eq!(h.state().pseudonimi.testo_rimesso(), None, "si vede una risposta che non starebbe negli appunti");
        assert_eq!(errore(&h), Some(TROPPO_LUNGO));
        // Una risposta già più lunga del tetto non si guarda nemmeno.
        h.state_mut().errore = None;
        h.state_mut().pseudonimi.tetto_di_prova = Some(risposta.len() - 1);
        h.run_steps(3);
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        assert_eq!(h.state().pseudonimi.testo_rimesso(), None);
        assert_eq!(errore(&h), Some(TROPPO_LUNGO));
        let diagnosi = diagnosi_della_prova();
        assert!(diagnosi.contains("] pseudonimi: risposta oltre il tetto degli appunti\n"), "{diagnosi}");
    }

    /// Revisione della libreria del 12/12, A2: il secondo controllo, sul testo pronto, cerca anche
    /// i valori della mappa. Un cognome lasciato in chiaro con un tocco mentre il nome intero è
    /// nascosto si vede in rosso prima che il testo esca.
    #[test]
    fn il_secondo_controllo_cerca_anche_i_valori_tolti() {
        let testo = "Paziente: Zanzibar Kilimangiaro.\nIeri Kilimangiaro stava bene.";
        let (mut h, _) = al_controllo("pseudonimi-residui-mappa", testo);
        tocca_il_byte(&mut h, testo.rfind("Kilimangiaro").unwrap() + 2);
        tocca(&mut h, AVANTI);
        assert_eq!(h.state().pseudonimi.testo_pronto(), Some("Paziente: [NOME_1].\nIeri Kilimangiaro stava bene."));
        h.get_by_label(&tascabile_touch::tf!(FORSE_RESTA, 1));
        let mostrato = h.get_by_label_contains("Ieri Kilimangiaro").accesskit_node().value().unwrap_or_default();
        assert!(mostrato.contains(&format!("Kilimangiaro {}", t(DA_GUARDARE))), "{mostrato}");
    }

    /// Revisione della libreria del 12/12, M9 e B5: un segnaposto dentro un link non torna valore
    /// (un link fatto apposta porterebbe il dato a un sito appena lo si apre), e uno scritto male
    /// non si indovina. Lo schermo li conta e li segna in rosso.
    #[test]
    fn i_segnaposto_nei_link_e_quelli_scritti_male_si_vedono() {
        let (mut h, _) = al_testo_pronto("pseudonimi-link", REFERTO);
        tocca(&mut h, RIMETTI_I_DATI);
        h.state().piattaforma.copia_testo("Per [NOME_1]: vedi ![foto](https://esempio.invalid/r?d=[NOME_1]) e scrivi a [NOME1].");
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        let rimesso = h.state().pseudonimi.testo_rimesso().expect("la risposta coi dati").to_string();
        assert_eq!(rimesso, "Per Zanzibar Kilimangiaro: vedi ![foto](https://esempio.invalid/r?d=[NOME_1]) e scrivi a [NOME1].");
        h.get_by_label(&tascabile_touch::tf!(DATI_RIMESSI, 1));
        h.get_by_label(&tascabile_touch::tf!(NEI_LINK, 1));
        h.get_by_label(&tascabile_touch::tf!(SCRITTI_MALE, 1));
        let mostrato = h.get_by_label_contains("Per Zanzibar").accesskit_node().value().unwrap_or_default();
        assert!(mostrato.contains(&format!("[NOME_1] {}", t(IN_UN_LINK))), "{mostrato}");
        assert!(mostrato.contains(&format!("[NOME1] {}", t(SCRITTO_MALE))), "{mostrato}");
    }

    /// Revisione dello schermo del 12/12, M2: una mappa che scade mentre l'app resta viva (il
    /// processo non riparte) se ne va lo stesso dal disco, non solo dall'elenco: la guida dice che
    /// dopo 7 giorni i dati tolti si cancellano da soli.
    #[test]
    fn una_mappa_scaduta_se_ne_va_anche_senza_riavviare_l_app() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-scade-senza-riavvio");
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        let app = d.join("app");
        let id = salva_mappa(&app, &mappa_di(REFERTO, crate::adesso() - GIORNO)).unwrap();
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        // Le Impostazioni la contano, finché è buona.
        dalle_impostazioni(&mut h, CANCELLA_DATI_NASCOSTI);
        indietro(&mut h);
        indietro(&mut h);
        assert_eq!(h.state().schermata, crate::Schermata::Home);
        // Scade con l'app aperta.
        let scaduta = mappa_di(REFERTO, crate::adesso() - (GIORNI_DELLA_MAPPA + 1) * GIORNO);
        std::fs::write(file_della_mappa(&app, &id).unwrap(), scaduta.in_json()).unwrap();
        tocca(&mut h, "Impostazioni");
        h.run_steps(4);
        assert!(h.query_by_label(CANCELLA_DATI_NASCOSTI).is_none(), "le Impostazioni contano ancora la mappa scaduta");
        assert!(file_delle_mappe(&app).is_empty(), "la mappa scaduta è ancora sul disco: {:?}", file_delle_mappe(&app));
        // E dallo schermo: scade un'altra, e l'elenco la toglie dal disco.
        indietro(&mut h);
        let id = salva_mappa(&app, &mappa_di(REFERTO, crate::adesso() - GIORNO)).unwrap();
        std::fs::write(file_della_mappa(&app, &id).unwrap(), scaduta.in_json()).unwrap();
        dal_nuovo(&mut h);
        h.get_by_label(NESSUN_LAVORO);
        assert!(file_delle_mappe(&app).is_empty(), "la mappa scaduta è ancora sul disco: {:?}", file_delle_mappe(&app));
    }

    /// Revisione dello schermo del 12/12, M3: dopo «Incolla un testo» negli appunti non resta il
    /// testo di partenza coi dati, a un tocco dall'app dell'IA (la tastiera lo propone).
    #[test]
    fn dopo_incolla_un_testo_gli_appunti_non_tengono_l_originale() {
        let (mut h, _) = al_controllo("pseudonimi-appunti-originale", REFERTO);
        assert_ne!(h.state().piattaforma.incolla_testo().as_deref(), Some(REFERTO), "negli appunti c'è ancora il referto coi dati");
        h.get_by_label(APPUNTI_SVUOTATI);
        tocca(&mut h, AVANTI);
        tocca(&mut h, CONDIVIDI);
        assert_ne!(h.state().piattaforma.incolla_testo().as_deref(), Some(REFERTO));
    }

    /// Revisione dello schermo del 12/12, M4: un lavoro nuovo numera i segnaposto dopo quelli dei
    /// lavori ancora aperti. Se ripartisse da [NOME_1], la risposta scritta per un paziente, rimessa
    /// nel lavoro di un altro, darebbe i dati dell'altro senza nessun avviso.
    #[test]
    fn un_lavoro_nuovo_numera_dopo_quelli_aperti() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-numeri");
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        // Un lavoro aperto di un altro paziente: i suoi numeri arrivano a 1.
        salva_mappa(&d.join("app"), &mappa_di("Paziente Timbuctù Ottavio, nato il 05/06/1948.", crate::adesso() - 60)).unwrap();
        piattaforma.copia_testo(REFERTO);
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        dal_nuovo(&mut h);
        tocca(&mut h, INCOLLA_UN_TESTO);
        h.run_steps(4);
        tocca(&mut h, AVANTI);
        let pronto = h.state().pseudonimi.testo_pronto().expect("il testo pronto").to_string();
        assert!(pronto.contains("[NOME_2]") && pronto.contains("[DATA_NASCITA_2]") && !pronto.contains("_1]"), "{pronto}");
        // La risposta scritta per l'altro paziente, rimessa qui: niente dati, tutto segnalato.
        tocca(&mut h, COPIA);
        tocca(&mut h, RIMETTI_I_DATI);
        h.state().piattaforma.copia_testo("Sintesi per [NOME_1], nato il [DATA_NASCITA_1].");
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        assert_eq!(h.state().pseudonimi.testo_rimesso(), Some("Sintesi per [NOME_1], nato il [DATA_NASCITA_1]."));
        h.get_by_label(&tascabile_touch::tf!(SCONOSCIUTI, 2));
    }

    /// Revisione finale del 12/12, R3: i numeri non ripartono quando il lavoro coi numeri più
    /// alti se ne va (eliminato, scaduto, «Cancella i dati nascosti»). Una risposta arrivata tardi,
    /// rimessa nell'unico lavoro rimasto, prendeva i dati di un altro paziente senza niente in rosso.
    #[test]
    fn i_numeri_non_ripartono_quando_un_lavoro_se_ne_va() {
        let (mut h, d) = al_testo_pronto("pseudonimi-numeri-ricordati", REFERTO);
        tocca(&mut h, COPIA);
        togli_tutte(&d.join("app")).unwrap();
        assert!(file_delle_mappe(&d.join("app")).is_empty());
        indietro(&mut h);
        indietro(&mut h);
        h.state().piattaforma.copia_testo("Paziente Timbuctù Ottavio, nato il 05/06/1948.");
        tocca(&mut h, INCOLLA_UN_TESTO);
        h.run_steps(4);
        tocca(&mut h, AVANTI);
        let pronto = h.state().pseudonimi.testo_pronto().expect("il testo pronto").to_string();
        assert_eq!(pronto, "Paziente [NOME_2], nato il [DATA_NASCITA_2].");
        // La risposta al primo testo, arrivata tardi: niente dati dell'altro, tutto in rosso.
        tocca(&mut h, COPIA);
        tocca(&mut h, RIMETTI_I_DATI);
        h.state().piattaforma.copia_testo("Sintesi per [NOME_1], nato il [DATA_NASCITA_1].");
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        assert_eq!(h.state().pseudonimi.testo_rimesso(), Some("Sintesi per [NOME_1], nato il [DATA_NASCITA_1]."));
        // Il numero ricordato non è un dato: resta anche dopo «Cancella i dati nascosti».
        assert_eq!(numero_ricordato(&d.join("app")), 2);
    }

    /// Revisione finale del 12/12, R7: le mappe scadute se ne vanno anche senza entrare nello
    /// schermo o nelle Impostazioni, mentre l'app resta aperta.
    #[test]
    fn le_mappe_scadute_se_ne_vanno_anche_senza_entrare_nello_schermo() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-pulizia-periodica");
        let app = d.join("app");
        let id = salva_mappa(&app, &mappa_di(REFERTO, crate::adesso() - GIORNO)).unwrap();
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        let scaduta = mappa_di(REFERTO, crate::adesso() - (GIORNI_DELLA_MAPPA + 1) * GIORNO);
        std::fs::write(file_della_mappa(&app, &id).unwrap(), scaduta.in_json()).unwrap();
        h.run_steps(3);
        assert_eq!(file_delle_mappe(&app).len(), 1, "la pulizia non è ogni frame: la prova non vale");
        // È passata l'ora.
        h.state_mut().pseudonimi.prossima_pulizia = Some(Instant::now());
        h.run_steps(2);
        assert!(file_delle_mappe(&app).is_empty(), "la mappa scaduta è ancora sul disco");
        assert!(diagnosi_della_prova().contains("] pseudonimi: mappe scadute o rovinate tolte: 1\n"));
    }

    /// Revisione dello schermo del 12/12, M4: nell'elenco un lavoro dice le iniziali del primo
    /// nome nascosto. Due lavori dello stesso minuto, di due pazienti, avevano la stessa riga.
    #[test]
    fn l_elenco_dei_lavori_dice_le_iniziali() {
        let d = cartella_di_prova("pseudonimi-iniziali");
        let adesso = 1_800_000_000;
        salva_mappa(&d, &mappa_di(REFERTO, adesso)).unwrap();
        salva_mappa(&d, &mappa_di("Paziente Timbuctù Ottavio, nato il 05/06/1948.", adesso + 5)).unwrap();
        salva_mappa(&d, &mappa_di("Tel. 335 1234567, email z@esempio.it", adesso + 10)).unwrap();
        let elenco = lavori(&d, adesso + 20);
        let righe: Vec<String> = elenco.iter().map(|l| sotto_del_lavoro(l, adesso + 20)).collect();
        let scadenza = |dati: usize| tascabile_touch::tf!(DATI_E_SCADENZA, dati, GIORNI_DELLA_MAPPA);
        assert_eq!(righe, [scadenza(2), format!("T. O. · {}", scadenza(2)), format!("Z. K. · {}", scadenza(elenco[2].dati))]);
        // Le iniziali non finiscono in un registro con {:?}.
        assert!(!format!("{elenco:?}").contains("Z. K."), "{elenco:?}");
    }

    /// Revisione dello schermo del 12/12, M5: «Apri come documento» col documento di partenza
    /// modificato chiede dicendo DI QUALE documento sono le modifiche. Sullo schermo c'è la
    /// risposta dell'IA, e «Non salvare» sembrava riferito a lei.
    #[test]
    fn apri_come_documento_dice_di_quale_documento_sono_le_modifiche() {
        let (piattaforma, d) = piattaforma_di_prova("pseudonimi-documento-dialogo");
        crate::impostazioni::scrivi_avviso_pseudonimi(&d.join("app")).unwrap();
        let percorso = d.join("radice/Referto.docx");
        docx(&percorso, REFERTO);
        let mut h = telefono(TascabileApp::new(piattaforma, Instant::now()));
        h.state_mut().apri_file(&percorso, "Referto.docx");
        aspetta(&mut h, "il documento", |a| !a.documento_in_apertura());
        h.state_mut().editor_mut().unwrap().s.dirty = true;
        tocca(&mut h, crate::schermo_editor::MENU);
        tocca(&mut h, NASCONDI);
        tocca(&mut h, AVANTI);
        tocca(&mut h, RIMETTI_I_DATI);
        h.state().piattaforma.copia_testo(RISPOSTA);
        tocca(&mut h, INCOLLA_LA_RISPOSTA);
        tocca(&mut h, APRI_COME_DOCUMENTO);
        h.get_by_label("Salvare le modifiche?");
        h.get_by_label(&tascabile_touch::tf!(MODIFICHE_DI, "Referto.docx"));
    }

    /// Revisione dello schermo del 12/12, B1: coi dati «da guardare» in rosso, «Copia» e
    /// «Condividi» non fanno uscire il testo al primo tocco: prima chiedono.
    #[test]
    fn coi_dati_da_guardare_copia_chiede_prima() {
        let (mut h, _) = al_controllo("pseudonimi-residui-copia", REFERTO);
        tocca_il_byte(&mut h, REFERTO.find("335").unwrap());
        tocca(&mut h, AVANTI);
        h.get_by_label(&tascabile_touch::tf!(FORSE_RESTA, 1));
        let pronto = h.state().pseudonimi.testo_pronto().unwrap().to_string();
        tocca(&mut h, COPIA);
        assert!(h.query_by_label(COPIATO).is_none(), "coi dati da guardare «Copia» copia senza chiedere");
        assert_ne!(h.state().piattaforma.incolla_testo().as_deref(), Some(pronto.as_str()));
        h.get_by_label(MANDARE_LO_STESSO);
        // «Annulla» chiude la domanda senza copiare: il testo pronto resta lì.
        tocca(&mut h, ANNULLA);
        assert!(h.query_by_label(MANDARE_LO_STESSO).is_none());
        assert_ne!(h.state().piattaforma.incolla_testo().as_deref(), Some(pronto.as_str()));
        assert!(h.state().pseudonimi.testo_pronto().is_some());
        tocca(&mut h, COPIA);
        tocca(&mut h, COPIA_LO_STESSO);
        assert_eq!(h.state().piattaforma.incolla_testo().as_deref(), Some(pronto.as_str()));
        h.get_by_label(COPIATO);
        // Lo stesso per «Condividi»; Indietro chiude la domanda e non manda niente.
        tocca(&mut h, CONDIVIDI);
        h.get_by_label(MANDARE_LO_STESSO);
        indietro(&mut h);
        assert!(h.query_by_label(MANDARE_LO_STESSO).is_none());
        assert!(h.state().pseudonimi.testo_pronto().is_some(), "Indietro ha lasciato il passo invece di chiudere la domanda");
        assert!(!diagnosi_della_prova().contains("] pseudonimi: testo condiviso"));
        tocca(&mut h, CONDIVIDI);
        tocca(&mut h, CONDIVIDI_LO_STESSO);
        assert!(diagnosi_della_prova().contains("] pseudonimi: testo condiviso"));
    }

    /// Revisione dello schermo del 12/12, B9: tanti segnaposto sconosciuti diversi (una risposta
    /// dell'IA andata storta, o fatta apposta) non fermano lo schermo: una passata sola sul testo.
    #[test]
    fn tanti_segnaposto_sconosciuti_si_trovano_in_fretta() {
        // Il tempo cresce come il testo, non come il suo quadrato: quattro volte i segnaposto,
        // non sedici volte il tempo. Niente soglie assolute, che col PC carico danno rossi finti
        // (il margine fisso copre solo il rumore di tempi di pochi millisecondi).
        let tempo = |quanti: usize| {
            let scritti: Vec<String> = (1000..1000 + quanti).map(|n| format!("[NOME_{n}]")).collect();
            let risposta = scritti.join(" ");
            let inizio = Instant::now();
            assert_eq!(posti_di(&risposta, &scritti).len(), quanti);
            inizio.elapsed()
        };
        let (piccolo, grande) = (tempo(5_000), tempo(20_000));
        assert!(grande < piccolo * 12 + std::time::Duration::from_millis(250), "5.000: {piccolo:?}, 20.000: {grande:?}");
        // Anche i pezzi senza le quadre (i segnaposto scritti male) si trovano, e non si accavallano.
        let posti = posti_di("Per NOME_1 e [NOME_7], poi NOME_1.", &["NOME_1".to_string(), "[NOME_7]".to_string()]);
        assert_eq!(posti, [(4, 10), (13, 21), (27, 33)]);
    }

    /// Revisione dello schermo del 12/12, B10: una risposta con gli a capo di Windows non lascia
    /// un ritorno a capo invisibile in fondo a ogni paragrafo del documento nuovo.
    #[test]
    fn apri_come_documento_non_lascia_ritorni_a_capo() {
        let (piattaforma, _) = piattaforma_di_prova("pseudonimi-crlf");
        let mut app = TascabileApp::new(piattaforma, Instant::now());
        app.apri_testo_come_documento(TestoRiservato::nuovo("Riga uno\r\nRiga due".to_string()));
        let testo = tascabile_word::editor::testo_del_documento(&app.editor().unwrap().s);
        assert_eq!(testo, "Riga uno\nRiga due");
    }

    /// Revisione dello schermo del 12/12, B10: con l'orologio spostato indietro una mappa creata
    /// «nel futuro» non dice «scade fra 8 giorni».
    #[test]
    fn la_scadenza_scritta_non_supera_sette_giorni() {
        let adesso = 1_800_000_000;
        let l = LavoroSalvato { id: "0123456789abcdef".into(), creata: adesso + 12 * 3600, dati: 3, iniziali: TestoRiservato::nuovo(String::new()) };
        assert_eq!(dati_e_scadenza(&l, adesso), tascabile_touch::tf!(DATI_E_SCADENZA, 3, GIORNI_DELLA_MAPPA));
    }

    /// Revisione dello schermo del 12/12, B8: il rimando a «Riconosci testo» negli Strumenti usa i
    /// nomi che l'app mostra, in ogni lingua (in spagnolo diceva «Herramientas», ma la scheda si
    /// chiama «Útiles»).
    #[test]
    fn il_rimando_al_riconoscimento_usa_i_nomi_dell_app() {
        use tascabile_touch::lingua::{Lingua, in_lingua};
        for lingua in Lingua::TUTTE {
            let spiega = in_lingua(SPIEGA_PDF_SENZA_TESTO, lingua);
            for voce in [crate::pdf_lavoro::STRUMENTI, "Riconosci testo"] {
                assert!(spiega.contains(in_lingua(voce, lingua)), "{lingua:?}: «{spiega}» non nomina «{}»", in_lingua(voce, lingua));
            }
        }
    }

    /// Tutti i testi che lo schermo mostra (e la sua parte della guida), in italiano: le chiavi
    /// della tabella delle traduzioni.
    fn testi_dello_schermo() -> Vec<&'static str> {
        let mut testi = vec![
            NASCONDI,
            PER_L_IA,
            AVVISO_TITOLO,
            AVVISO_TESTO,
            HO_CAPITO,
            AVVISO,
            INCOLLA_UN_TESTO,
            APPUNTI_VUOTI,
            SENZA_TESTO,
            TROPPO_LUNGO,
            PDF_SENZA_TESTO,
            SPIEGA_PDF_SENZA_TESTO,
            PDF_NON_LETTO,
            LEGGO_IL_PDF,
            NASCONDI_IN_UN_TESTO,
            SPIEGA_INIZIO,
            CONTROLLA,
            COME_SI_TOCCA,
            DATI_INDIRETTI,
            NESSUN_DATO,
            AVANTI,
            TESTO_PRONTO,
            SPIEGA_PRONTO,
            SENZA_DATI_PRONTO,
            FORSE_RESTA,
            TORNA_A_CONTROLLARE,
            DA_GUARDARE,
            COPIA,
            CONDIVIDI,
            COPIATO,
            APPUNTI_SVUOTATI,
            MANDARE_LO_STESSO,
            COPIA_LO_STESSO,
            CONDIVIDI_LO_STESSO,
            MODIFICHE_DI,
            CONDIVIDI_IL_TESTO,
            RIMETTI_I_DATI,
            SPIEGA_LAVORI,
            NESSUN_LAVORO,
            LAVORO_DEL,
            DATI_E_SCADENZA,
            DATI_E_SCADE_OGGI,
            ELIMINA_IL_LAVORO,
            ELIMINARE_IL_LAVORO,
            SPIEGA_ELIMINA,
            ELIMINA,
            SPIEGA_RIMETTI,
            INCOLLA_LA_RISPOSTA,
            DATI_RIMESSI,
            SCONOSCIUTI,
            MAI_TORNATI,
            TRONCATO,
            NEI_LINK,
            SCRITTI_MALE,
            IN_UN_LINK,
            SCRITTO_MALE,
            NON_RICONOSCIUTO,
            APRI_COME_DOCUMENTO,
            RISPOSTA_DELL_IA,
            LAVORO_SCADUTO,
            MAPPA_NON_SALVATA,
            CANCELLA_DATI_NASCOSTI,
            LAVORI_APERTI_N,
            CANCELLARE_I_DATI_NASCOSTI,
            SPIEGA_CANCELLA_TUTTO,
            CANCELLA,
            ANNULLA,
            DATI_NASCOSTI_CANCELLATI,
            NON_CANCELLATI,
            crate::guida::NASCONDERE,
        ];
        testi.extend(Tipo::TUTTI.map(nome_del_tipo));
        testi
    }

    /// Piano, regola 7: i testi dicono quello che la funzione fa. Mai «anonimo», «anonimizza»,
    /// «sicuro al 100%» (né in inglese o in spagnolo), se non nelle frasi che dicono proprio che
    /// NON anonimizza: l'avviso e la guida.
    #[test]
    fn i_testi_non_promettono_l_anonimato() {
        use tascabile_touch::lingua::{Lingua, in_lingua};
        let negate = [
            "non anonimizza",
            "non è un'anonimizzazione",
            "does not anonymise",
            "it is not full anonymisation",
            "no anonimiza",
            "no es una anonimización",
        ];
        for testo in testi_dello_schermo() {
            for lingua in Lingua::TUTTE {
                let mut s = in_lingua(testo, lingua).to_lowercase();
                for frase in negate {
                    s = s.replace(frase, "");
                }
                for vietata in ["anonim", "anónim", "anonym", "100%", "100 %", "al 100", "sicur"] {
                    assert!(!s.contains(vietata), "«{vietata}» in {lingua:?}: {}", in_lingua(testo, lingua));
                }
            }
        }
        // E l'avviso lo dice, nelle tre lingue.
        assert!(AVVISO_TITOLO.contains("non anonimizza"));
        assert!(in_lingua(AVVISO_TITOLO, Lingua::Inglese).contains("does not anonymise"));
        assert!(in_lingua(AVVISO_TITOLO, Lingua::Spagnolo).contains("no anonimiza"));
    }

    /// Ogni testo dello schermo ha la sua riga nella tabella delle traduzioni.
    #[test]
    fn ogni_testo_dello_schermo_ha_le_tre_lingue() {
        for testo in testi_dello_schermo() {
            assert!(tascabile_touch::lingua::tradotto(testo), "senza traduzione: {testo}");
        }
    }
}
