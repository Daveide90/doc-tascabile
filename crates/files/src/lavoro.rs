//! Un lavoro lungo sui file (copiare, spostare, estrarre, comprimere): i conteggi che lo schermo
//! legge mentre un thread lavora, «Annulla», la copia a pezzi e come è andata alla fine (piano del
//! gestore dei file del 10/12, compito 2).

use std::fmt;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// Se il `Debug` dei tipi che portano nomi di file e percorsi li scrive. Solo nelle prove di questo
/// crate, per capire una prova che fallisce. Fuori no (regola 8: i nomi dei file non finiscono
/// nella diagnosi, e basta un `{esito:?}` in una riga del registro per mettercene uno; revisione
/// dell'11/12): lì il `Debug` dice solo conteggi e motivi.
pub(crate) const NOMI_NEL_DEBUG: bool = cfg!(test);

/// I conteggi di un lavoro: li scrive il thread che lavora, li legge lo schermo a ogni frame.
/// «Annulla» va nel senso opposto: lo schermo lo chiede, il lavoro lo guarda prima di ogni pezzo.
#[derive(Default)]
pub struct Avanzamento {
    voci_fatte: AtomicU64,
    voci_totali: AtomicU64,
    byte_fatti: AtomicU64,
    byte_totali: AtomicU64,
    annullato: AtomicBool,
    corrente: Mutex<String>,
}

impl fmt::Debug for Avanzamento {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Avanzamento").field("conteggi", &self.conteggi()).field("annullato", &self.annullato()).finish()
    }
}

/// I conteggi di un lavoro in un momento.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Conteggi {
    pub voci_fatte: u64,
    pub voci_totali: u64,
    pub byte_fatti: u64,
    pub byte_totali: u64,
    /// Il nome della voce che si sta facendo: solo per lo schermo, mai per la diagnosi (i nomi dei
    /// file spesso contengono il nome di una persona).
    pub corrente: String,
}

impl fmt::Debug for Conteggi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut scritto = f.debug_struct("Conteggi");
        scritto
            .field("voci_fatte", &self.voci_fatte)
            .field("voci_totali", &self.voci_totali)
            .field("byte_fatti", &self.byte_fatti)
            .field("byte_totali", &self.byte_totali);
        if NOMI_NEL_DEBUG {
            scritto.field("corrente", &self.corrente);
        }
        scritto.finish()
    }
}

impl Avanzamento {
    pub fn nuovo() -> Arc<Avanzamento> {
        Arc::new(Avanzamento::default())
    }

    /// Quante voci e quanti byte ha il lavoro in tutto, contati prima di cominciare.
    pub fn totali(&self, voci: u64, byte: u64) {
        self.voci_totali.store(voci, Ordering::Relaxed);
        self.byte_totali.store(byte, Ordering::Relaxed);
    }

    /// Altri byte da fare, scoperti a lavoro cominciato (uno spostamento che diventa una copia).
    pub fn altri_byte_totali(&self, byte: u64) {
        self.byte_totali.fetch_add(byte, Ordering::Relaxed);
    }

    /// La voce che si comincia adesso.
    pub fn voce(&self, nome: &str) {
        let mut corrente = self.corrente.lock().unwrap_or_else(|rotto| rotto.into_inner());
        corrente.clear();
        corrente.push_str(nome);
    }

    pub fn voce_fatta(&self) {
        self.voci_fatte.fetch_add(1, Ordering::Relaxed);
    }

    /// Altri `n` byte fatti.
    pub fn byte(&self, n: u64) {
        self.byte_fatti.fetch_add(n, Ordering::Relaxed);
    }

    pub fn annulla(&self) {
        self.annullato.store(true, Ordering::Relaxed);
    }

    pub fn annullato(&self) -> bool {
        self.annullato.load(Ordering::Relaxed)
    }

    pub fn conteggi(&self) -> Conteggi {
        Conteggi {
            voci_fatte: self.voci_fatte.load(Ordering::Relaxed),
            voci_totali: self.voci_totali.load(Ordering::Relaxed),
            byte_fatti: self.byte_fatti.load(Ordering::Relaxed),
            byte_totali: self.byte_totali.load(Ordering::Relaxed),
            corrente: self.corrente.lock().unwrap_or_else(|rotto| rotto.into_inner()).clone(),
        }
    }
}

/// Quanti byte si copiano fra un controllo di «Annulla» e l'altro.
pub const PEZZO: usize = 1024 * 1024;

/// Perché una copia a pezzi si è fermata.
#[derive(Debug)]
pub enum ErroreCopia {
    Annullata,
    /// La sorgente ha più byte del tetto: un archivio che si gonfia.
    OltreIlTetto,
    /// La sorgente non si legge (o, per una voce di un archivio, è rovinata).
    Lettura(io::Error),
    /// L'arrivo non si scrive: per esempio lo spazio è finito.
    Scrittura(io::Error),
}

/// Copia `da` in `a` a pezzi di [`PEZZO`] byte: prima di ogni pezzo guarda «Annulla», dopo conta
/// i byte nell'avanzamento. Oltre `tetto` byte si ferma senza scrivere il pezzo che lo supera.
/// I byte copiati.
pub fn copia_a_pezzi(mut da: impl Read, mut a: impl Write, av: &Avanzamento, tetto: u64) -> Result<u64, ErroreCopia> {
    let mut pezzo = vec![0u8; PEZZO];
    let mut copiati = 0u64;
    loop {
        if av.annullato() {
            return Err(ErroreCopia::Annullata);
        }
        let n = match da.read(&mut pezzo) {
            Ok(0) => return Ok(copiati),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(ErroreCopia::Lettura(e)),
        };
        if copiati + n as u64 > tetto {
            return Err(ErroreCopia::OltreIlTetto);
        }
        a.write_all(&pezzo[..n]).map_err(ErroreCopia::Scrittura)?;
        copiati += n as u64;
        av.byte(n as u64);
    }
}

/// Perché una voce non si è fatta. Un errore su una voce non ferma le altre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    /// È il documento aperto adesso: non si sposta e non si elimina.
    DocumentoAperto,
    /// Una cartella dentro se stessa.
    DentroSeStessa,
    /// Un collegamento simbolico: non si segue.
    Collegamento,
    SpazioFinito,
    NonSiLegge,
    NonSiScrive,
    /// Non c'è più: un'altra app l'ha tolta nel frattempo.
    Sparito,
    /// Un'altra app l'ha cambiata mentre la si spostava copiandola (fra due memorie): resta
    /// dov'era, con la versione nuova.
    Cambiato,
    /// È una cartella dell'app che non si maneggia (il cestino), o ne contiene una, o sta dentro
    /// una: non si sposta, non si rinomina e non si elimina (revisione del 12/12, A1).
    Protetta,
}

/// Come è andato un lavoro su tante voci.
#[derive(Default, PartialEq, Eq)]
pub struct Esito {
    /// Le voci fatte: da dove, e dove sono adesso.
    pub fatti: Vec<(PathBuf, PathBuf)>,
    pub saltati: Vec<(PathBuf, Motivo)>,
    /// Fermato da «Annulla»: le voci già fatte restano fatte, quella in corso non lascia niente.
    pub annullato: bool,
}

impl fmt::Debug for Esito {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut scritto = f.debug_struct("Esito");
        if NOMI_NEL_DEBUG {
            scritto.field("fatti", &self.fatti).field("saltati", &self.saltati);
        } else {
            scritto.field("fatti", &self.fatti.len()).field("saltati", &self.saltati.iter().map(|(_, motivo)| *motivo).collect::<Vec<_>>());
        }
        scritto.field("annullato", &self.annullato).finish()
    }
}

/// Il nome di un file o di una cartella a metà: nascosto, di questo processo, mai lo stesso due
/// volte. Si scrive lì e solo alla fine si rinomina sul nome vero, così chi guarda la cartella
/// trova il lavoro finito o niente. I resti di un'app chiusa a metà li toglie `togli_i_resti`.
pub(crate) fn nome_parziale() -> String {
    static PROSSIMO: AtomicU64 = AtomicU64::new(0);
    format!(".tascabile-{}-{}.parziale", std::process::id(), PROSSIMO.fetch_add(1, Ordering::Relaxed))
}

/// Toglie dalle cartelle date (senza scendere nelle sottocartelle) i file e le cartelle a metà
/// lasciati da un lavoro interrotto: Android può chiudere l'app mentre copia o estrae. Solo quelli
/// col nome di [`nome_parziale`], di un altro processo (i nostri sono di un lavoro in corso) e
/// fermi da almeno un'ora. Va chiamata all'avvio, con le cartelle dove l'app ha lavorato. Quanti
/// ne ha tolti.
pub fn togli_i_resti(cartelle: &[PathBuf], adesso: SystemTime) -> usize {
    const FERMO_DA: Duration = Duration::from_secs(60 * 60);
    let mut tolti = 0;
    for cartella in cartelle {
        let Ok(voci) = std::fs::read_dir(cartella) else { continue };
        for voce in voci.flatten() {
            if !a_meta_di_un_altro_processo(&voce.file_name().to_string_lossy()) {
                continue;
            }
            // `DirEntry::metadata` non segue i collegamenti: un collegamento con quel nome si
            // toglie lui, non quello a cui porta.
            let Ok(meta) = voce.metadata() else { continue };
            let fermo = meta.modified().map_or(true, |quando| adesso.duration_since(quando).is_ok_and(|da| da >= FERMO_DA));
            if !fermo {
                continue;
            }
            let tolto = if meta.is_dir() { std::fs::remove_dir_all(voce.path()) } else { std::fs::remove_file(voce.path()) };
            tolti += usize::from(tolto.is_ok());
        }
    }
    tolti
}

/// Il nome è quello di un file o di una cartella a metà ([`nome_parziale`]) di un processo
/// diverso da questo.
fn a_meta_di_un_altro_processo(nome: &str) -> bool {
    processo_del_nome_a_meta(nome).is_some_and(|processo| processo != std::process::id())
}

/// Se `nome` ha la forma di [`nome_parziale`], il processo che c'è scritto.
fn processo_del_nome_a_meta(nome: &str) -> Option<u32> {
    let mezzo = nome.strip_prefix(".tascabile-")?.strip_suffix(".parziale")?;
    let (processo, numero) = mezzo.split_once('-')?;
    numero.parse::<u64>().ok()?;
    processo.parse::<u32>().ok()
}

/// Il nome ha la forma di un file o di una cartella a metà, di qualunque processo. Un file o una
/// cartella dell'utente non devono mai prendere un nome così: `togli_i_resti` li cancellerebbe
/// (revisione dell'11/12: un archivio chiamato «.tascabile-1-1.parziale.zip» dava una cartella
/// con quel nome).
pub(crate) fn e_un_nome_a_meta(nome: &str) -> bool {
    processo_del_nome_a_meta(nome).is_some()
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::prova::{albero, cartella_di_prova, scrivi};
    use std::path::Path;

    #[test]
    fn all_avvio_si_tolgono_i_resti_di_un_lavoro_interrotto() {
        let d = cartella_di_prova("lavoro-resti");
        let adesso = SystemTime::now();
        let invecchia = |percorso: &Path, minuti: u64| {
            let quando = adesso - Duration::from_secs(minuti * 60);
            std::fs::File::open(percorso).unwrap().set_modified(quando).unwrap();
        };
        let un_altro = std::process::id() + 1;
        // Di un altro processo, vecchi di due ore: un file e una cartella con dentro qualcosa.
        let file_vecchio = scrivi(&d.join(format!(".tascabile-{un_altro}-0.parziale")), b"mezzo file");
        let cartella_vecchia = d.join(format!(".tascabile-{un_altro}-1.parziale"));
        scrivi(&cartella_vecchia.join("Referti/esame.pdf"), b"mezza estrazione");
        // Di un altro processo ma di un minuto fa; e nostro, anche se vecchio: un lavoro in corso.
        let recente = scrivi(&d.join(format!(".tascabile-{un_altro}-2.parziale")), b"appena scritto");
        let nostro = scrivi(&d.join(format!(".tascabile-{}-3.parziale", std::process::id())), b"nostro");
        // Nomi che somigliano e non sono nostri, e un file dell'utente.
        let somiglianti: Vec<PathBuf> =
            [".tascabile-x-0.parziale", ".tascabile-1.parziale", "tascabile-1-0.parziale", ".tascabile-1-0.parziale.txt", "Verbale.docx"]
                .iter()
                .map(|nome| scrivi(&d.join(nome), b"non toccare"))
                .collect();
        // In una sottocartella non si guarda: solo le cartelle date.
        let sotto = scrivi(&d.join("sotto").join(format!(".tascabile-{un_altro}-4.parziale")), b"sotto");
        for vecchio in [&file_vecchio, &cartella_vecchia, &nostro, &sotto].into_iter().chain(&somiglianti) {
            invecchia(vecchio, 120);
        }
        invecchia(&recente, 1);

        assert_eq!(togli_i_resti(&[d.clone(), d.join("non-c-e")], adesso), 2);
        assert!(!file_vecchio.exists() && !cartella_vecchia.exists());
        assert!(recente.exists() && nostro.exists() && sotto.exists());
        assert!(somiglianti.iter().all(|f| f.exists()));
        assert_eq!(albero(&d).len(), 9, "il resto è com'era");
        assert_eq!(togli_i_resti(&[d.join("sotto")], adesso), 1);
        // Un'ora esatta basta.
        invecchia(&recente, 60);
        assert_eq!(togli_i_resti(std::slice::from_ref(&d), adesso), 1);
    }

    #[test]
    fn l_avanzamento_conta_voci_e_byte() {
        let av = Avanzamento::nuovo();
        assert_eq!(av.conteggi(), Conteggi::default());
        av.totali(3, 1000);
        av.voce("Verbale.docx");
        av.byte(400);
        av.byte(100);
        av.voce_fatta();
        av.voce("Bolletta.pdf");
        assert_eq!(
            av.conteggi(),
            Conteggi { voci_fatte: 1, voci_totali: 3, byte_fatti: 500, byte_totali: 1000, corrente: "Bolletta.pdf".to_owned() }
        );
    }

    #[test]
    fn annulla_si_vede_da_un_altro_thread() {
        let av = Avanzamento::nuovo();
        assert!(!av.annullato());
        let dallo_schermo = Arc::clone(&av);
        std::thread::spawn(move || dallo_schermo.annulla()).join().unwrap();
        assert!(av.annullato());
    }

    /// Byte che non si ripetono a ogni pezzo: una copia che ne salta o ne ripete uno si vede.
    fn byte_di_prova(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i % 251) as u8).collect()
    }

    #[test]
    fn copia_a_pezzi_copia_tutto_e_conta_i_byte() {
        let av = Avanzamento::nuovo();
        let sorgente = byte_di_prova(5 * PEZZO + 123);
        let mut copia = Vec::new();
        let n = copia_a_pezzi(sorgente.as_slice(), &mut copia, &av, u64::MAX).unwrap();
        assert_eq!(n, sorgente.len() as u64);
        assert!(copia == sorgente, "i byte copiati non sono quelli della sorgente");
        assert_eq!(av.conteggi().byte_fatti, sorgente.len() as u64);
    }

    /// Una sorgente che chiede «Annulla» dopo aver dato due pezzi.
    struct AnnullaDopoDue<'a> {
        dentro: &'a [u8],
        letture: usize,
        av: &'a Avanzamento,
    }

    impl Read for AnnullaDopoDue<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.letture += 1;
            if self.letture == 2 {
                self.av.annulla();
            }
            self.dentro.read(buffer)
        }
    }

    #[test]
    fn copia_a_pezzi_si_ferma_quando_si_annulla() {
        let av = Avanzamento::nuovo();
        let sorgente = byte_di_prova(5 * PEZZO);
        let mut copia = Vec::new();
        let esito = copia_a_pezzi(AnnullaDopoDue { dentro: &sorgente, letture: 0, av: &av }, &mut copia, &av, u64::MAX);
        assert!(matches!(esito, Err(ErroreCopia::Annullata)), "{esito:?}");
        assert_eq!(copia.len(), 2 * PEZZO, "dopo «Annulla» non si scrive un altro pezzo");
    }

    #[test]
    fn copia_a_pezzi_si_ferma_oltre_il_tetto() {
        let av = Avanzamento::nuovo();
        let sorgente = byte_di_prova(5 * PEZZO);
        let mut copia = Vec::new();
        let tetto = 3 * PEZZO as u64 + 10;
        let esito = copia_a_pezzi(sorgente.as_slice(), &mut copia, &av, tetto);
        assert!(matches!(esito, Err(ErroreCopia::OltreIlTetto)), "{esito:?}");
        assert!(copia.len() as u64 <= tetto, "scritti {} byte con un tetto di {tetto}", copia.len());
        // Giusto al tetto passa.
        let mut copia = Vec::new();
        assert_eq!(copia_a_pezzi(sorgente.as_slice(), &mut copia, &av, sorgente.len() as u64).unwrap(), sorgente.len() as u64);
    }

    #[test]
    fn i_nomi_parziali_sono_nascosti_e_tutti_diversi() {
        let (a, b) = (nome_parziale(), nome_parziale());
        assert_ne!(a, b);
        assert!(a.starts_with(".tascabile-") && a.ends_with(".parziale"), "{a}");
    }
}
