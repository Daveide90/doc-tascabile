//! Copiare, spostare e duplicare file e cartelle, e fare una cartella nuova (piano del gestore
//! dei file del 10/12, compito 3). Le regole, per ogni operazione:
//!
//! - nessun file che esiste già viene sostituito: si scrive in un file (o una cartella) a metà,
//!   nascosto, dentro la cartella d'arrivo, e solo alla fine lo si rinomina su un nome libero
//!   («Verbale (2).docx»);
//! - la prova del timestamp (`Nome.pdf.ots`, accanto al file) segue il suo file e prende lo
//!   stesso nome nuovo;
//! - il documento aperto non si sposta;
//! - una cartella non finisce dentro se stessa, e i collegamenti simbolici non si seguono;
//! - un errore su una voce non ferma le altre; «Annulla» ferma tutto e la voce in corso non
//!   lascia niente a metà.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::lavoro::{Avanzamento, ErroreCopia, Esito, Motivo, copia_a_pezzi, nome_parziale};
use crate::nomi::{ErroreRinomina, MASSIMO_BYTE_NOME, accorcia_a_byte, ripulita, sposta_senza_sostituire};
use crate::spazio::ci_sta;

/// Quello che un'operazione deve sapere dall'app.
pub struct Regole<'a> {
    /// Il documento aperto adesso: non si sposta (e non va nel cestino). Una funzione, che la
    /// libreria chiama prima di ogni voce: un documento aperto mentre il lavoro gira conta dalla
    /// voce dopo (revisione del 12/12, M4: prima era una fotografia presa quando il lavoro
    /// partiva).
    pub aperto: &'a dyn Fn() -> Vec<PathBuf>,
    /// Lo spazio libero nella memoria di una cartella: `spazio_libero` nell'app, un numero finto
    /// nelle prove.
    pub spazio: &'a dyn Fn(&Path) -> io::Result<u64>,
    /// Le cartelle dell'app che non si maneggiano (revisione del 12/12, A1): nell'app il cestino
    /// (`cartella_del_cestino`). Una cartella protetta non si copia (dentro un'altra si salta in
    /// silenzio); una voce che è una protetta, che ne contiene una o che sta dentro una protetta
    /// non si sposta e non va nel cestino ([`Motivo::Protetta`]).
    pub protette: &'a [PathBuf],
}

/// Come si apre un file da copiare: `File::open`, o nelle prove una sorgente che a un certo punto
/// chiede «Annulla».
type Apri<'a> = &'a dyn Fn(&Path) -> io::Result<Box<dyn Read>>;

fn apri_il_file(file: &Path) -> io::Result<Box<dyn Read>> {
    Ok(Box::new(File::open(file)?))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Modo {
    Copia,
    /// `solo_copiando`: senza provare a rinominare, come fra due memorie diverse (il telefono e
    /// la scheda): copia, controllo, e solo dopo via l'originale. Nelle prove.
    Sposta {
        solo_copiando: bool,
    },
}

/// Copia `voci` (file e cartelle) dentro la cartella `dentro`.
pub fn copia(voci: &[PathBuf], dentro: &Path, regole: &Regole, av: &Avanzamento) -> Esito {
    lavora(voci, dentro, regole, av, Modo::Copia, &apri_il_file)
}

/// Sposta `voci` dentro la cartella `dentro`. Nella stessa memoria è un cambio di nome, senza
/// copiare; fra due memorie si copia, si controlla e solo dopo si toglie l'originale.
pub fn sposta(voci: &[PathBuf], dentro: &Path, regole: &Regole, av: &Avanzamento) -> Esito {
    lavora(voci, dentro, regole, av, Modo::Sposta { solo_copiando: false }, &apri_il_file)
}

/// Una copia di `voce` accanto a lei: «Verbale (2).docx».
pub fn duplica(voce: &Path, regole: &Regole, av: &Avanzamento) -> Esito {
    match voce.parent() {
        Some(cartella) => copia(&[voce.to_path_buf()], cartella, regole, av),
        None => Esito { saltati: vec![(voce.to_path_buf(), Motivo::NonSiLegge)], ..Esito::default() },
    }
}

/// Una cartella nuova in `dentro`. Il nome passa dalla pulizia dei nomi dei file; una cartella o
/// un file con quel nome non si tocca.
pub fn nuova_cartella(dentro: &Path, nome: &str) -> Result<PathBuf, ErroreRinomina> {
    let pulito = ripulita(nome);
    let base = accorcia_a_byte(pulito.trim_matches(['.', ' ']), MASSIMO_BYTE_NOME);
    if base.is_empty() {
        return Err(ErroreRinomina::Vuoto);
    }
    let cartella = dentro.join(base);
    match fs::create_dir(&cartella) {
        Ok(()) => Ok(cartella),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(ErroreRinomina::Esiste),
        Err(e) => Err(ErroreRinomina::Disco(e.kind())),
    }
}

/// `voce` è una delle cartelle `protette`, ne contiene una o sta dentro una, confrontando i
/// percorsi veri (coi collegamenti risolti, fin dove esistono). Per l'app, prima di rinominare una
/// cartella e per il menu (revisione del 12/12, A1); le operazioni della libreria fanno lo stesso
/// controllo da sé.
pub fn tocca_una_protetta(voce: &Path, protette: &[PathBuf]) -> bool {
    let voce = senza_maiuscole(&vero(voce));
    veri(protette).iter().any(|p| p.starts_with(&voce) || voce.starts_with(p))
}

/// Un percorso per il confronto con le cartelle protette: senza maiuscole. La memoria condivisa
/// del telefono non le distingue: se sul disco la cartella dell'app si chiama «tascabile», il suo
/// cestino è lo stesso che l'app chiama `Tascabile/.cestino` (revisione finale del 12/12, D1). Su
/// una memoria che le distingue, una cartella «TASCABILE» accanto conta per protetta: non fa
/// danni, si lascia stare.
pub(crate) fn senza_maiuscole(p: &Path) -> PathBuf {
    PathBuf::from(p.to_string_lossy().to_lowercase())
}

/// Il percorso vero di `p`: coi collegamenti e i «..» risolti fin dove esiste, e il resto
/// aggiunto com'è (una cartella protetta che non c'è ancora resta riconoscibile).
pub(crate) fn vero(p: &Path) -> PathBuf {
    if let Ok(vero) = fs::canonicalize(p) {
        return vero;
    }
    for sopra in p.ancestors().skip(1) {
        if let (Ok(vero), Ok(resto)) = (fs::canonicalize(sopra), p.strip_prefix(sopra)) {
            return vero.join(resto);
        }
    }
    p.to_path_buf()
}

/// I percorsi veri delle cartelle protette (vedi [`vero`]), senza maiuscole (vedi
/// [`senza_maiuscole`]): si confrontano solo con percorsi passati dalla stessa funzione.
pub(crate) fn veri(protette: &[PathBuf]) -> Vec<PathBuf> {
    protette.iter().map(|p| senza_maiuscole(&vero(p))).collect()
}

/// La prova del timestamp accanto a un file (`Nome.pdf.ots`), se c'è.
pub fn prova_accanto(file: &Path) -> Option<PathBuf> {
    let prova = con_ots(file);
    fs::symlink_metadata(&prova).is_ok_and(|m| m.is_file()).then_some(prova)
}

/// Il percorso della prova del timestamp di `file`: lo stesso, con «.ots» in fondo.
pub(crate) fn con_ots(file: &Path) -> PathBuf {
    let mut nome = OsString::from(file.as_os_str());
    nome.push(".ots");
    PathBuf::from(nome)
}

/// Quante volte si riprova un nome quando un altro lo prende fra il controllo e lo spostamento.
const TENTATIVI: usize = 5;

/// Il numero più alto che si prova per un nome libero: «Verbale (10000).docx».
const ULTIMO_NUMERO: u32 = 10_000;

/// Le voci che la misura di una cartella guarda al più: oltre, il conto dei byte si ferma lì (è
/// solo per la barra dell'avanzamento e per il controllo dello spazio).
const VOCI_DA_MISURARE: usize = 500_000;

/// Perché il lavoro su una voce si ferma.
pub(crate) enum Fermata {
    /// «Annulla»: si ferma tutto il lavoro.
    Annullata,
    /// Questa voce no; le altre sì.
    Per(Motivo),
}

impl From<Motivo> for Fermata {
    fn from(motivo: Motivo) -> Self {
        Fermata::Per(motivo)
    }
}

pub(crate) fn motivo_di_lettura(e: &io::Error) -> Motivo {
    if e.kind() == io::ErrorKind::NotFound { Motivo::Sparito } else { Motivo::NonSiLegge }
}

pub(crate) fn motivo_di_scrittura(e: &io::Error) -> Motivo {
    if e.kind() == io::ErrorKind::StorageFull { Motivo::SpazioFinito } else { Motivo::NonSiScrive }
}

/// Che cos'è `voce`, senza seguire i collegamenti: un collegamento non si tocca.
fn guarda(voce: &Path) -> Result<fs::Metadata, Fermata> {
    let meta = fs::symlink_metadata(voce).map_err(|e| Fermata::from(motivo_di_lettura(&e)))?;
    if meta.is_symlink() {
        return Err(Motivo::Collegamento.into());
    }
    Ok(meta)
}

fn nome_di(voce: &Path) -> Result<String, Fermata> {
    voce.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or(Fermata::Per(Motivo::NonSiLegge))
}

/// I byte di un file (con la sua prova) o di tutti i file di una cartella, senza seguire i
/// collegamenti.
pub(crate) fn misura(voce: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(voce) else { return 0 };
    if meta.is_file() {
        let prova = prova_accanto(voce).and_then(|p| fs::symlink_metadata(p).ok()).map_or(0, |m| m.len());
        return meta.len().saturating_add(prova);
    }
    if !meta.is_dir() {
        return 0;
    }
    let (mut byte, mut viste) = (0u64, 0usize);
    let mut da_vedere = vec![voce.to_path_buf()];
    while let Some(cartella) = da_vedere.pop() {
        let Ok(voci) = fs::read_dir(&cartella) else { continue };
        for v in voci.flatten() {
            viste += 1;
            if viste > VOCI_DA_MISURARE {
                return byte;
            }
            // `DirEntry::metadata` non segue i collegamenti.
            let Ok(m) = v.metadata() else { continue };
            if m.is_dir() {
                da_vedere.push(v.path());
            } else if m.is_file() {
                byte = byte.saturating_add(m.len());
            }
        }
    }
    byte
}

/// Quanti file ci sono in una voce e quanto pesano, contati fino a un tetto (revisione del
/// 12/12, M3: la domanda prima di eliminare una cartella lo dice).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ContoFile {
    /// I file contati (con i nascosti e le prove del timestamp), al più il tetto.
    pub file: u64,
    /// I byte dei file contati.
    pub byte: u64,
    /// Il conto si è fermato al tetto (dei file o delle cartelle): `file` e `byte` sono quelli
    /// visti fin lì, e ce ne possono essere altri.
    pub oltre: bool,
}

/// Conta i file di `voci` (un file è uno; una cartella, tutti quelli del suo albero, nascosti
/// compresi) e i loro byte, senza seguire i collegamenti. Oltre `tetto` file, o `tetto` cartelle
/// scorse, si ferma e lo dice: sta sul thread dello schermo, e un albero enorme non deve
/// fermarlo. Quello che non si legge non si conta.
pub fn conta_i_file(voci: &[PathBuf], tetto: u64) -> ContoFile {
    let mut conto = ContoFile::default();
    let conta = |meta: &fs::Metadata, conto: &mut ContoFile| {
        if conto.file >= tetto {
            conto.oltre = true;
            return false;
        }
        conto.file += 1;
        conto.byte = conto.byte.saturating_add(meta.len());
        true
    };
    // Le cartelle scorse: il tetto vale anche per loro (revisione finale del 12/12, F3). Un
    // albero di sole cartelle, senza file, si scendeva tutto, sul thread dello schermo.
    let mut cartelle = 0u64;
    for voce in voci {
        let Ok(meta) = fs::symlink_metadata(voce) else { continue };
        if meta.is_file() {
            if !conta(&meta, &mut conto) {
                return conto;
            }
            continue;
        }
        if !meta.is_dir() {
            continue;
        }
        let mut da_vedere = vec![voce.clone()];
        while let Some(cartella) = da_vedere.pop() {
            if cartelle >= tetto {
                conto.oltre = true;
                return conto;
            }
            cartelle += 1;
            let Ok(dentro) = fs::read_dir(&cartella) else { continue };
            for v in dentro.flatten() {
                // `DirEntry::metadata` non segue i collegamenti.
                let Ok(m) = v.metadata() else { continue };
                if m.is_dir() {
                    da_vedere.push(v.path());
                } else if m.is_file() && !conta(&m, &mut conto) {
                    return conto;
                }
            }
        }
    }
    conto
}

/// `voce` (col suo percorso vero `vera`) è il documento aperto adesso o una cartella che lo
/// contiene. Il documento aperto si chiede a `regole.aperto` ogni volta, prima di ogni voce
/// (revisione del 12/12, M4).
pub(crate) fn tocca_l_aperto(regole: &Regole, voce: &Path, vera: &Path) -> bool {
    (regole.aperto)().iter().any(|aperto| {
        let aperto_vero = fs::canonicalize(aperto).unwrap_or_else(|_| aperto.clone());
        aperto_vero.starts_with(vera) || aperto.starts_with(voce)
    })
}

/// Lo spazio basta per `byte` in più nella memoria di `dentro`. Se non si riesce a saperlo si
/// prova lo stesso: lo dirà la scrittura.
pub(crate) fn basta_lo_spazio(regole: &Regole, dentro: &Path, byte: u64) -> bool {
    match (regole.spazio)(dentro) {
        Ok(liberi) => ci_sta(liberi, byte),
        Err(_) => true,
    }
}

/// Il nome diviso dove va il numero di «(2)»: «Verbale.docx» è «Verbale» e «docx»,
/// «archivio.tar.gz» è «archivio» e «tar.gz». Una cartella non ha estensione, e nemmeno un nome
/// col punto in mezzo a una frase («Lettera al Dott. Rossi»).
pub(crate) fn base_ed_estensione(nome: &str, cartella: bool) -> (&str, &str) {
    if cartella {
        return (nome, "");
    }
    let Some((base, estensione)) = nome.rsplit_once('.') else { return (nome, "") };
    let vera = !base.is_empty() && !estensione.is_empty() && estensione.len() <= 10 && estensione.chars().all(|c| c.is_ascii_alphanumeric());
    if !vera {
        return (nome, "");
    }
    match base.len().checked_sub(4) {
        Some(taglio) if taglio > 0 && base.is_char_boundary(taglio) && base[taglio..].eq_ignore_ascii_case(".tar") => {
            (&base[..taglio], &nome[taglio + 1..])
        }
        _ => (base, estensione),
    }
}

/// Un lavoro di copia o di spostamento verso una cartella.
struct Lavoro<'a> {
    dentro: &'a Path,
    /// `dentro` senza collegamenti e senza «..», per i confronti.
    dentro_vera: PathBuf,
    /// Le cartelle protette, senza collegamenti (revisione del 12/12, A1).
    protette_vere: Vec<PathBuf>,
    regole: &'a Regole<'a>,
    av: &'a Avanzamento,
    apri: Apri<'a>,
}

/// Le voci senza le prove del timestamp scelte insieme al loro file: la prova viaggia con lui,
/// non due volte.
pub(crate) fn senza_le_prove_dei_loro_file(voci: &[PathBuf]) -> Vec<&PathBuf> {
    let compagne: HashSet<PathBuf> =
        voci.iter().filter(|v| fs::symlink_metadata(v).is_ok_and(|m| m.is_file())).filter_map(|v| prova_accanto(v)).collect();
    voci.iter().filter(|v| !compagne.contains(*v)).collect()
}

/// Sposta una voce sola dentro `dentro`, senza toccare i totali dell'avanzamento: per chi fa un
/// lavoro suo su tante voci (il cestino). Con le stesse regole di [`sposta`].
pub(crate) fn sposta_una_voce(
    voce: &Path,
    dentro: &Path,
    regole: &Regole,
    av: &Avanzamento,
    saltati: &mut Vec<(PathBuf, Motivo)>,
) -> Result<Coppie, Fermata> {
    let lavoro = Lavoro::verso(dentro, regole, av, &apri_il_file).ok_or(Fermata::Per(Motivo::NonSiScrive))?;
    lavoro.sposta_una(voce, false, saltati)
}

fn lavora(voci: &[PathBuf], dentro: &Path, regole: &Regole, av: &Avanzamento, modo: Modo, apri: Apri) -> Esito {
    let voci = senza_le_prove_dei_loro_file(voci);
    let tutte_saltate = |motivo: Motivo| Esito { saltati: voci.iter().map(|v| ((*v).clone(), motivo)).collect(), ..Esito::default() };
    let Some(lavoro) = Lavoro::verso(dentro, regole, av, apri) else { return tutte_saltate(Motivo::NonSiScrive) };
    let mut byte_totali = 0u64;
    if modo == Modo::Copia {
        byte_totali = voci.iter().map(|v| misura(v)).fold(0, u64::saturating_add);
        if !basta_lo_spazio(regole, dentro, byte_totali) {
            return tutte_saltate(Motivo::SpazioFinito);
        }
    }
    av.totali(voci.len() as u64, byte_totali);
    let mut esito = Esito::default();
    let mut in_fila = voci.into_iter();
    while let Some(voce) = in_fila.next() {
        if av.annullato() {
            esito.annullato = true;
            break;
        }
        let fatta = match modo {
            Modo::Copia => lavoro.copia_una(voce, &mut esito.saltati),
            Modo::Sposta { solo_copiando } => lavoro.sposta_una(voce, solo_copiando, &mut esito.saltati),
        };
        match fatta {
            Ok(coppie) => esito.fatti.extend(coppie),
            Err(Fermata::Annullata) => {
                esito.annullato = true;
                break;
            }
            // Lo spazio è finito: ci si ferma qui, e le voci dopo si dicono saltate. Provarle
            // riempirebbe di nuovo il telefono fino a zero, una dopo l'altra (revisione dell'11/12).
            Err(Fermata::Per(Motivo::SpazioFinito)) => {
                esito.saltati.push((voce.clone(), Motivo::SpazioFinito));
                esito.saltati.extend(in_fila.map(|dopo| (dopo.clone(), Motivo::SpazioFinito)));
                break;
            }
            Err(Fermata::Per(motivo)) => esito.saltati.push((voce.clone(), motivo)),
        }
        av.voce_fatta();
    }
    esito
}

/// Com'era un file dell'originale quando è stato copiato: alla fine di uno spostamento fra due
/// memorie dice se nel frattempo un'altra app l'ha cambiato.
struct Copiato {
    percorso: PathBuf,
    lunghezza: u64,
    modificato: Option<SystemTime>,
    inode: u64,
}

impl Copiato {
    fn di(percorso: &Path, meta: &fs::Metadata) -> Copiato {
        Copiato { percorso: percorso.to_path_buf(), lunghezza: meta.len(), modificato: meta.modified().ok(), inode: inode(meta) }
    }

    /// Il file è ancora quello che è stato copiato: stesso file, stessa lunghezza, stessa data.
    fn ancora_uguale(&self) -> bool {
        fs::symlink_metadata(&self.percorso)
            .is_ok_and(|meta| meta.is_file() && meta.len() == self.lunghezza && meta.modified().ok() == self.modificato && inode(&meta) == self.inode)
    }
}

#[cfg(unix)]
fn inode(meta: &fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::ino(meta)
}

#[cfg(not(unix))]
fn inode(_: &fs::Metadata) -> u64 {
    0
}

/// Quello che `copia_albero` ha copiato, per chi poi deve togliere l'originale: i file, e le
/// cartelle nell'ordine in cui le ha lette (ogni cartella prima di quelle che contiene).
#[derive(Default)]
struct Copiati {
    file: Vec<Copiato>,
    cartelle: Vec<PathBuf>,
}

/// Le coppie «da dove, dove adesso» di una voce fatta.
pub(crate) type Coppie = Vec<(PathBuf, PathBuf)>;

impl<'a> Lavoro<'a> {
    /// Il lavoro verso la cartella `dentro`, che deve esistere.
    fn verso(dentro: &'a Path, regole: &'a Regole<'a>, av: &'a Avanzamento, apri: Apri<'a>) -> Option<Self> {
        let dentro_vera = fs::canonicalize(dentro).ok()?;
        Some(Lavoro { dentro, dentro_vera, protette_vere: veri(regole.protette), regole, av, apri })
    }

    /// `vera` (un percorso vero) è una cartella protetta, ne contiene una o sta dentro una.
    fn tocca_una_protetta(&self, vera: &Path) -> bool {
        let vera = senza_maiuscole(vera);
        self.protette_vere.iter().any(|p| p.starts_with(&vera) || vera.starts_with(p))
    }

    /// `vera` (un percorso vero) è una cartella protetta o sta dentro una.
    fn dentro_una_protetta(&self, vera: &Path) -> bool {
        let vera = senza_maiuscole(vera);
        self.protette_vere.iter().any(|p| vera.starts_with(p))
    }

    fn copia_una(&self, voce: &Path, saltati: &mut Vec<(PathBuf, Motivo)>) -> Result<Coppie, Fermata> {
        let meta = guarda(voce)?;
        let nome = nome_di(voce)?;
        let vera = fs::canonicalize(voce).map_err(|e| Fermata::from(motivo_di_lettura(&e)))?;
        // Una cartella protetta, o quello che ha dentro, non si copia; una cartella che ne contiene
        // una sì, senza di lei (`copia_albero`).
        if self.dentro_una_protetta(&vera) {
            return Err(Motivo::Protetta.into());
        }
        if meta.is_dir() {
            self.non_dentro_se_stessa(voce)?;
            let parziale = self.cartella_parziale()?;
            if let Err(fermata) = self.copia_albero(voce, &vera, &parziale, saltati, None) {
                let _ = fs::remove_dir_all(&parziale);
                return Err(fermata);
            }
            let arrivo = self.metti_la_cartella(&parziale, &nome)?;
            Ok(vec![(voce.to_path_buf(), arrivo)])
        } else if meta.is_file() {
            self.copia_un_file(voce, &nome, &meta)
        } else {
            Err(Motivo::NonSiLegge.into())
        }
    }

    /// Copia un file e, se c'è, la sua prova del timestamp: prima tutti e due a metà, poi tutti e
    /// due al loro posto, con lo stesso nome.
    fn copia_un_file(&self, voce: &Path, nome: &str, meta: &fs::Metadata) -> Result<Coppie, Fermata> {
        let parziale = self.dentro.join(nome_parziale());
        self.scrivi_in(voce, &parziale, meta)?;
        let prova = prova_accanto(voce);
        let prova_a_meta = match &prova {
            None => None,
            Some(p) => {
                let a_meta = self.dentro.join(nome_parziale());
                match guarda(p).and_then(|m| self.scrivi_in(p, &a_meta, &m)) {
                    Ok(()) => Some(a_meta),
                    Err(fermata) => {
                        let _ = fs::remove_file(&parziale);
                        return Err(fermata);
                    }
                }
            }
        };
        let arrivo = match self.metti_il_file(&parziale, nome, prova.is_some()) {
            Ok(arrivo) => arrivo,
            Err(fermata) => {
                if let Some(a_meta) = &prova_a_meta {
                    let _ = fs::remove_file(a_meta);
                }
                return Err(fermata);
            }
        };
        let mut coppie = vec![(voce.to_path_buf(), arrivo.clone())];
        if let (Some(prova), Some(a_meta)) = (prova, prova_a_meta) {
            let arrivo_della_prova = con_ots(&arrivo);
            match sposta_senza_sostituire(&a_meta, &arrivo_della_prova) {
                Ok(()) => coppie.push((prova, arrivo_della_prova)),
                // Un altro ha preso il nome della prova in quell'istante: la copia resta senza
                // prova (l'originale ha ancora la sua), e chi sposta lo vede dalle coppie.
                Err(_) => drop(fs::remove_file(&a_meta)),
            }
        }
        Ok(coppie)
    }

    /// Copia `file` in `arrivo`, che non deve esistere, con la data di modifica dell'originale. Se
    /// la copia si ferma, quello che c'è di `arrivo` sparisce.
    fn scrivi_in(&self, file: &Path, arrivo: &Path, meta: &fs::Metadata) -> Result<(), Fermata> {
        let sorgente = (self.apri)(file).map_err(|e| Fermata::from(motivo_di_lettura(&e)))?;
        let scritto = File::options().write(true).create_new(true).open(arrivo).map_err(|e| Fermata::from(motivo_di_scrittura(&e)))?;
        self.av.voce(&file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        match copia_a_pezzi(sorgente, &scritto, self.av, u64::MAX) {
            Ok(_) => {
                if let Ok(quando) = meta.modified() {
                    let _ = scritto.set_modified(quando);
                }
                Ok(())
            }
            Err(errore) => {
                drop(scritto);
                let _ = fs::remove_file(arrivo);
                Err(match errore {
                    ErroreCopia::Annullata => Fermata::Annullata,
                    ErroreCopia::Scrittura(e) => motivo_di_scrittura(&e).into(),
                    ErroreCopia::Lettura(_) | ErroreCopia::OltreIlTetto => Motivo::NonSiLegge.into(),
                })
            }
        }
    }

    /// Copia quello che c'è in `da` (il cui percorso vero è `da_vera`) dentro `a`, che c'è già ed
    /// è vuota. Un file che non si legge o un collegamento si saltano e si dicono in `saltati`; una
    /// cartella protetta si salta in silenzio (revisione del 12/12, A1: il suo percorso vero è
    /// quello della cartella sopra più il suo nome, perché i collegamenti non si seguono). Se non
    /// si riesce a scrivere, o con «Annulla», si ferma: la cartella a metà la toglie chi chiama.
    fn copia_albero(
        &self,
        da: &Path,
        da_vera: &Path,
        a: &Path,
        saltati: &mut Vec<(PathBuf, Motivo)>,
        mut copiati: Option<&mut Copiati>,
    ) -> Result<(), Fermata> {
        let mut da_fare = vec![(da.to_path_buf(), a.to_path_buf(), da_vera.to_path_buf())];
        while let Some((sorgente, arrivo, vera)) = da_fare.pop() {
            let voci = match fs::read_dir(&sorgente) {
                Ok(voci) => voci,
                Err(e) => {
                    saltati.push((sorgente, motivo_di_lettura(&e)));
                    continue;
                }
            };
            if let Some(copiati) = copiati.as_deref_mut() {
                copiati.cartelle.push(sorgente.clone());
            }
            for voce in voci {
                if self.av.annullato() {
                    return Err(Fermata::Annullata);
                }
                let Ok(voce) = voce else {
                    saltati.push((sorgente.clone(), Motivo::NonSiLegge));
                    break;
                };
                let (percorso, nuovo) = (voce.path(), arrivo.join(voce.file_name()));
                let meta = match guarda(&percorso) {
                    Ok(meta) => meta,
                    Err(Fermata::Per(motivo)) => {
                        saltati.push((percorso, motivo));
                        continue;
                    }
                    Err(fermata) => return Err(fermata),
                };
                if meta.is_dir() {
                    let vera_dentro = vera.join(voce.file_name());
                    if self.protette_vere.contains(&senza_maiuscole(&vera_dentro)) {
                        continue;
                    }
                    fs::create_dir(&nuovo).map_err(|e| Fermata::from(motivo_di_scrittura(&e)))?;
                    da_fare.push((percorso, nuovo, vera_dentro));
                } else if meta.is_file() {
                    match self.scrivi_in(&percorso, &nuovo, &meta) {
                        Ok(()) => {
                            if let Some(copiati) = copiati.as_deref_mut() {
                                copiati.file.push(Copiato::di(&percorso, &meta));
                            }
                        }
                        Err(Fermata::Per(motivo @ (Motivo::NonSiLegge | Motivo::Sparito))) => saltati.push((percorso, motivo)),
                        Err(fermata) => return Err(fermata),
                    }
                } else {
                    saltati.push((percorso, Motivo::NonSiLegge));
                }
            }
        }
        Ok(())
    }

    fn non_dentro_se_stessa(&self, cartella: &Path) -> Result<(), Fermata> {
        let vera = fs::canonicalize(cartella).map_err(|e| Fermata::from(motivo_di_lettura(&e)))?;
        if self.dentro_vera.starts_with(&vera) { Err(Motivo::DentroSeStessa.into()) } else { Ok(()) }
    }

    fn cartella_parziale(&self) -> Result<PathBuf, Fermata> {
        let parziale = self.dentro.join(nome_parziale());
        fs::create_dir(&parziale).map_err(|e| Fermata::from(motivo_di_scrittura(&e)))?;
        Ok(parziale)
    }

    fn libero(&self, nome: &str, cartella: bool, con_prova: bool) -> PathBuf {
        nome_libero_esatto(self.dentro, nome, cartella, con_prova)
    }

    /// Dà al file a metà il suo nome, libero, senza sostituire niente. Se non riesce, il file a
    /// metà sparisce.
    fn metti_il_file(&self, parziale: &Path, nome: &str, con_prova: bool) -> Result<PathBuf, Fermata> {
        let mut motivo = Motivo::NonSiScrive;
        for _ in 0..TENTATIVI {
            let arrivo = self.libero(nome, false, con_prova);
            match sposta_senza_sostituire(parziale, &arrivo) {
                Ok(()) => return Ok(arrivo),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => {
                    motivo = motivo_di_scrittura(&e);
                    break;
                }
            }
        }
        let _ = fs::remove_file(parziale);
        Err(motivo.into())
    }

    /// Dà alla cartella a metà il suo nome, libero. Rinominare una cartella sopra un file o sopra
    /// una cartella con qualcosa dentro non riesce (e allora si prova il nome dopo); sopra una
    /// cartella vuota comparsa in quell'istante riesce, e non si perde niente.
    fn metti_la_cartella(&self, parziale: &Path, nome: &str) -> Result<PathBuf, Fermata> {
        let mut motivo = Motivo::NonSiScrive;
        for _ in 0..TENTATIVI {
            let arrivo = self.libero(nome, true, false);
            match fs::rename(parziale, &arrivo) {
                Ok(()) => return Ok(arrivo),
                Err(e) if nome_preso(&e) => continue,
                Err(e) => {
                    motivo = motivo_di_scrittura(&e);
                    break;
                }
            }
        }
        let _ = fs::remove_dir_all(parziale);
        Err(motivo.into())
    }

    fn sposta_una(&self, voce: &Path, solo_copiando: bool, saltati: &mut Vec<(PathBuf, Motivo)>) -> Result<Coppie, Fermata> {
        let meta = guarda(voce)?;
        let nome = nome_di(voce)?;
        if !meta.is_dir() && !meta.is_file() {
            return Err(Motivo::NonSiLegge.into());
        }
        let vera = fs::canonicalize(voce).map_err(|e| Fermata::from(motivo_di_lettura(&e)))?;
        // Una cartella protetta, una che ne contiene una, o quello che ha dentro (revisione del
        // 12/12, A1: spostata, la cartella dell'app lasciava il cestino orfano).
        if self.tocca_una_protetta(&vera) {
            return Err(Motivo::Protetta.into());
        }
        // Il documento aperto adesso, chiesto per questa voce, o una cartella che lo contiene.
        if tocca_l_aperto(self.regole, voce, &vera) {
            return Err(Motivo::DocumentoAperto.into());
        }
        if vera.parent() == Some(self.dentro_vera.as_path()) {
            // È già lì: niente da fare, e niente «(2)».
            return Ok(vec![(voce.to_path_buf(), voce.to_path_buf())]);
        }
        if meta.is_dir() && self.dentro_vera.starts_with(&vera) {
            return Err(Motivo::DentroSeStessa.into());
        }
        let prova = if meta.is_file() { prova_accanto(voce) } else { None };
        if !solo_copiando && let Some(coppie) = self.sposta_rinominando(voce, &meta, &nome, prova.as_deref(), saltati)? {
            return Ok(coppie);
        }
        self.sposta_copiando(voce, &meta, &nome, prova.is_some(), saltati)
    }

    /// Lo spostamento nella stessa memoria: un cambio di nome. `None` se la cartella d'arrivo sta
    /// in un'altra memoria, dove bisogna copiare.
    fn sposta_rinominando(
        &self,
        voce: &Path,
        meta: &fs::Metadata,
        nome: &str,
        prova: Option<&Path>,
        saltati: &mut Vec<(PathBuf, Motivo)>,
    ) -> Result<Option<Coppie>, Fermata> {
        for _ in 0..TENTATIVI {
            let arrivo = self.libero(nome, meta.is_dir(), prova.is_some());
            let spostato = if meta.is_dir() { fs::rename(voce, &arrivo) } else { sposta_senza_sostituire(voce, &arrivo) };
            match spostato {
                Ok(()) => {
                    let mut coppie = vec![(voce.to_path_buf(), arrivo.clone())];
                    if let Some(prova) = prova {
                        let arrivo_della_prova = con_ots(&arrivo);
                        if sposta_senza_sostituire(prova, &arrivo_della_prova).is_err() {
                            // La prova non ha seguito il file: il file torna dov'era, con lei.
                            if sposta_senza_sostituire(&arrivo, voce).is_ok() {
                                return Err(Motivo::NonSiScrive.into());
                            }
                            // Nemmeno il ritorno è riuscito (un altro ha preso quel nome in
                            // quell'istante): il file è arrivato e la prova è rimasta indietro. Si
                            // dice com'è, così chi chiama tiene giusti i recenti (revisione
                            // dell'11/12: prima si diceva «non fatto» di un file spostato).
                            saltati.push((prova.to_path_buf(), Motivo::NonSiScrive));
                            return Ok(Some(coppie));
                        }
                        coppie.push((prova.to_path_buf(), arrivo_della_prova));
                    }
                    return Ok(Some(coppie));
                }
                Err(e) if e.kind() == io::ErrorKind::CrossesDevices => return Ok(None),
                Err(e) if nome_preso(&e) => continue,
                Err(e) => return Err(motivo_di_scrittura(&e).into()),
            }
        }
        Err(Motivo::NonSiScrive.into())
    }

    /// Lo spostamento fra due memorie: copia, controllo, e solo dopo via l'originale. Una cartella
    /// che non si copia tutta non si sposta: l'originale resta com'era e la copia a metà sparisce.
    /// Dell'originale si toglie solo quello che è rimasto com'era quando è stato copiato: un file
    /// che un'altra app ha riscritto nel frattempo, o che è nato dopo, resta dov'è (revisione
    /// dell'11/12: prima l'originale si cancellava tutto, e quei file andavano persi).
    fn sposta_copiando(
        &self,
        voce: &Path,
        meta: &fs::Metadata,
        nome: &str,
        con_prova: bool,
        saltati: &mut Vec<(PathBuf, Motivo)>,
    ) -> Result<Coppie, Fermata> {
        let byte = misura(voce);
        if !basta_lo_spazio(self.regole, self.dentro, byte) {
            return Err(Motivo::SpazioFinito.into());
        }
        self.av.altri_byte_totali(byte);
        if meta.is_dir() {
            self.non_dentro_se_stessa(voce)?;
            let parziale = self.cartella_parziale()?;
            let (mut saltati_qui, mut copiati) = (Vec::new(), Copiati::default());
            let vera = fs::canonicalize(voce).map_err(|e| Fermata::from(motivo_di_lettura(&e)))?;
            let fermata = match self.copia_albero(voce, &vera, &parziale, &mut saltati_qui, Some(&mut copiati)) {
                Err(fermata) => Some(fermata),
                Ok(()) => saltati_qui.first().map(|(_, motivo)| Fermata::Per(*motivo)),
            };
            if let Some(fermata) = fermata {
                let _ = fs::remove_dir_all(&parziale);
                saltati.extend(saltati_qui);
                return Err(fermata);
            }
            // Regola 5 anche a copia finita (revisione finale del 12/12, F2): la copia di una
            // cartella grande dura minuti, e un documento aperto intanto se ne andava con
            // l'originale. Resta dov'è, e la copia si toglie.
            if tocca_l_aperto(self.regole, voce, &vera) {
                let _ = fs::remove_dir_all(&parziale);
                return Err(Motivo::DocumentoAperto.into());
            }
            let arrivo = self.metti_la_cartella(&parziale, nome)?;
            for file in &copiati.file {
                if file.ancora_uguale() {
                    let _ = fs::remove_file(&file.percorso);
                } else if fs::symlink_metadata(&file.percorso).is_ok() {
                    saltati.push((file.percorso.clone(), Motivo::Cambiato));
                }
            }
            // Le cartelle dal fondo: `remove_dir` lascia quelle dove è rimasto o è nato qualcosa.
            for cartella in copiati.cartelle.iter().rev() {
                let _ = fs::remove_dir(cartella);
            }
            return Ok(vec![(voce.to_path_buf(), arrivo)]);
        }
        let prima = Copiato::di(voce, meta);
        let prova_prima = prova_accanto(voce).and_then(|prova| fs::symlink_metadata(&prova).ok().map(|m| Copiato::di(&prova, &m)));
        let coppie = self.copia_un_file(voce, nome, meta)?;
        // Il controllo: ogni copia è lunga quanto il suo originale, la prova c'è, e gli originali
        // sono ancora quelli di prima della copia (un file riscritto intanto, anche lungo uguale,
        // ha un'altra data).
        let uguali =
            |(da, a): &(PathBuf, PathBuf)| matches!((fs::symlink_metadata(da), fs::symlink_metadata(a)), (Ok(x), Ok(y)) if x.len() == y.len());
        let completa = coppie.len() == 1 + usize::from(con_prova) && coppie.iter().all(uguali);
        let fermi = prima.ancora_uguale() && prova_prima.as_ref().is_none_or(Copiato::ancora_uguale);
        if !completa || !fermi {
            for (_, copia) in &coppie {
                let _ = fs::remove_file(copia);
            }
            return Err(if completa { Motivo::Cambiato } else { Motivo::NonSiLegge }.into());
        }
        // Regola 5 anche a copia finita, come per le cartelle: aperto intanto, resta dov'è.
        if fs::canonicalize(voce).is_ok_and(|vera| tocca_l_aperto(self.regole, voce, &vera)) {
            for (_, copia) in &coppie {
                let _ = fs::remove_file(copia);
            }
            return Err(Motivo::DocumentoAperto.into());
        }
        for (originale, _) in &coppie {
            let _ = fs::remove_file(originale);
        }
        Ok(coppie)
    }
}

/// Un nome che in `dentro` non c'è: `nome` così com'è (una copia non cambia il nome di un file:
/// niente pulizia), poi «Nome (2).est», «Nome (3).est»... `con_prova`: libero anche il nome della
/// sua prova del timestamp. Se nemmeno il numero 10.000 è libero dà il nome di partenza, che
/// libero non è: lo spostamento, che non sostituisce, dirà di no.
pub(crate) fn nome_libero_esatto(dentro: &Path, nome: &str, cartella: bool, con_prova: bool) -> PathBuf {
    let c_e = |p: &Path| !matches!(fs::symlink_metadata(p), Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory));
    // Un nome con la forma dei file a metà non si dà mai: `togli_i_resti` lo cancellerebbe.
    let riservato = |p: &Path| p.file_name().is_some_and(|n| crate::lavoro::e_un_nome_a_meta(&n.to_string_lossy()));
    let occupato = |p: &Path| c_e(p) || riservato(p) || (con_prova && c_e(&con_ots(p)));
    let primo = dentro.join(nome);
    if !occupato(&primo) {
        return primo;
    }
    for numero in 2..=ULTIMO_NUMERO {
        let candidato = dentro.join(nome_numerato(nome, cartella, numero));
        if !occupato(&candidato) {
            return candidato;
        }
    }
    primo
}

/// `nome` col numero di una copia: «Verbale (2).docx», «archivio (2).tar.gz», «Cartella (2)»,
/// accorciato quanto serve perché stia in un nome di file. Il numero di una prova del timestamp
/// va dove andrà quello del suo file: «x.pdf.ots» diventa «x (2).pdf.ots», non «x.pdf (2).ots».
pub(crate) fn nome_numerato(nome: &str, cartella: bool, numero: u32) -> String {
    let (nome, prova) = match nome.len().checked_sub(4) {
        Some(taglio) if !cartella && taglio > 0 && nome.is_char_boundary(taglio) && nome[taglio..].eq_ignore_ascii_case(".ots") => {
            (&nome[..taglio], &nome[taglio..])
        }
        _ => (nome, ""),
    };
    let (base, estensione) = base_ed_estensione(nome, cartella);
    let coda = if estensione.is_empty() { format!(" ({numero}){prova}") } else { format!(" ({numero}).{estensione}{prova}") };
    format!("{}{coda}", accorcia_a_byte(base, MASSIMO_BYTE_NOME.saturating_sub(coda.len())))
}

/// Il nome d'arrivo l'ha preso un altro fra il controllo e lo spostamento.
pub(crate) fn nome_preso(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::AlreadyExists | io::ErrorKind::DirectoryNotEmpty | io::ErrorKind::NotADirectory | io::ErrorKind::IsADirectory)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::lavoro::PEZZO;
    use crate::prova::{albero, cartella_di_prova, scrivi};
    use std::cell::Cell;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::sync::Arc;
    use std::time::{Duration, SystemTime};

    fn tanto(_: &Path) -> io::Result<u64> {
        Ok(u64::MAX)
    }

    fn libere() -> Regole<'static> {
        Regole { aperto: &Vec::new, spazio: &tanto, protette: &[] }
    }

    /// Due cartelle vuote per una prova: da dove e verso dove.
    fn due_cartelle(nome: &str) -> (PathBuf, PathBuf) {
        let d = cartella_di_prova(nome);
        let (da, a) = (d.join("da"), d.join("a"));
        fs::create_dir_all(&da).unwrap();
        fs::create_dir_all(&a).unwrap();
        (da, a)
    }

    #[test]
    fn copia_un_file_in_un_altra_cartella() {
        let (da, a) = due_cartelle("operazioni-copia");
        let file = scrivi(&da.join("Verbale.docx"), b"ciao");
        let av = Avanzamento::nuovo();
        let esito = copia(std::slice::from_ref(&file), &a, &libere(), &av);
        assert_eq!(esito, Esito { fatti: vec![(file.clone(), a.join("Verbale.docx"))], ..Esito::default() });
        assert_eq!(fs::read(a.join("Verbale.docx")).unwrap(), b"ciao");
        assert_eq!(fs::read(&file).unwrap(), b"ciao", "l'originale resta");
        assert_eq!(albero(&a), ["Verbale.docx"], "nessun file a metà");
    }

    #[test]
    fn copia_non_sostituisce_mai_e_usa_il_nome_libero() {
        let (da, a) = due_cartelle("operazioni-nome-libero");
        let file = scrivi(&da.join("Verbale.docx"), b"nuovo");
        scrivi(&a.join("Verbale.docx"), b"vecchio");
        let av = Avanzamento::nuovo();
        let esito = copia(std::slice::from_ref(&file), &a, &libere(), &av);
        assert_eq!(esito.fatti, [(file.clone(), a.join("Verbale (2).docx"))]);
        assert_eq!(fs::read(a.join("Verbale.docx")).unwrap(), b"vecchio", "quello che c'era non si tocca");
        assert_eq!(fs::read(a.join("Verbale (2).docx")).unwrap(), b"nuovo");
        let esito = copia(std::slice::from_ref(&file), &a, &libere(), &av);
        assert_eq!(esito.fatti, [(file, a.join("Verbale (3).docx"))]);
        assert_eq!(albero(&a), ["Verbale (2).docx", "Verbale (3).docx", "Verbale.docx"]);
    }

    #[test]
    fn la_prova_del_timestamp_segue_il_file_e_il_suo_nome() {
        let (da, a) = due_cartelle("operazioni-prova");
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        let prova = scrivi(&da.join("Verbale.docx.ots"), b"prova");
        assert_eq!(prova_accanto(&file), Some(prova.clone()));
        assert_eq!(prova_accanto(&prova), None);
        scrivi(&a.join("Verbale.docx"), b"un altro");
        let av = Avanzamento::nuovo();
        let esito = copia(std::slice::from_ref(&file), &a, &libere(), &av);
        assert_eq!(esito.fatti, [(file, a.join("Verbale (2).docx")), (prova, a.join("Verbale (2).docx.ots"))]);
        assert_eq!(fs::read(a.join("Verbale (2).docx.ots")).unwrap(), b"prova");
        assert_eq!(albero(&a), ["Verbale (2).docx", "Verbale (2).docx.ots", "Verbale.docx"]);

        // Una prova rimasta sola nella cartella d'arrivo occupa anche il nome del suo file: la
        // prova nuova non la sostituisce e non si separa dal suo file.
        let referto = scrivi(&da.join("Referto.pdf"), b"referto");
        scrivi(&da.join("Referto.pdf.ots"), b"prova del referto");
        scrivi(&a.join("Referto.pdf.ots"), b"prova rimasta sola");
        let esito = copia(&[referto], &a, &libere(), &av);
        assert_eq!(esito.fatti[0].1, a.join("Referto (2).pdf"));
        assert_eq!(fs::read(a.join("Referto (2).pdf.ots")).unwrap(), b"prova del referto");
        assert_eq!(fs::read(a.join("Referto.pdf.ots")).unwrap(), b"prova rimasta sola");
        assert!(!a.join("Referto.pdf").exists());
    }

    #[test]
    fn la_prova_scelta_insieme_al_suo_file_non_si_copia_due_volte() {
        let (da, a) = due_cartelle("operazioni-prova-scelta");
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        let prova = scrivi(&da.join("Verbale.docx.ots"), b"prova");
        let av = Avanzamento::nuovo();
        let esito = copia(&[prova, file], &a, &libere(), &av);
        assert_eq!(esito.fatti.len(), 2);
        assert!(esito.saltati.is_empty());
        assert_eq!(albero(&a), ["Verbale.docx", "Verbale.docx.ots"]);
        assert_eq!(av.conteggi().voci_totali, 1, "la prova non è una voce a parte");
    }

    /// Una cartella con dentro file, sottocartelle, una cartella vuota e un file nascosto.
    fn cartella_piena(dentro: &Path) -> PathBuf {
        let c = dentro.join("Cartella");
        scrivi(&c.join("a.txt"), b"a");
        scrivi(&c.join("sotto/b.txt"), b"bb");
        scrivi(&c.join(".nascosto"), b"n");
        fs::create_dir_all(c.join("sotto/vuota")).unwrap();
        c
    }

    const CARTELLA_PIENA: [&str; 6] =
        ["Cartella/", "Cartella/.nascosto", "Cartella/a.txt", "Cartella/sotto/", "Cartella/sotto/b.txt", "Cartella/sotto/vuota/"];

    #[test]
    fn copia_una_cartella_con_le_sottocartelle() {
        let (da, a) = due_cartelle("operazioni-cartella");
        let c = cartella_piena(&da);
        let av = Avanzamento::nuovo();
        let esito = copia(std::slice::from_ref(&c), &a, &libere(), &av);
        assert_eq!(esito, Esito { fatti: vec![(c.clone(), a.join("Cartella"))], ..Esito::default() });
        assert_eq!(albero(&a), CARTELLA_PIENA);
        assert_eq!(fs::read(a.join("Cartella/sotto/b.txt")).unwrap(), b"bb");
        assert_eq!(albero(&da), CARTELLA_PIENA, "l'originale resta");
        // La seconda copia non si mescola alla prima.
        let esito = copia(std::slice::from_ref(&c), &a, &libere(), &av);
        assert_eq!(esito.fatti, [(c, a.join("Cartella (2)"))]);
        assert_eq!(albero(&a).len(), 2 * CARTELLA_PIENA.len());
    }

    #[test]
    fn non_si_copia_ne_si_sposta_una_cartella_dentro_se_stessa() {
        let (da, _) = due_cartelle("operazioni-dentro-se-stessa");
        let c = cartella_piena(&da);
        let av = Avanzamento::nuovo();
        for dentro in [c.clone(), c.join("sotto"), c.join("sotto/vuota")] {
            let saltata = vec![(c.clone(), Motivo::DentroSeStessa)];
            assert_eq!(copia(std::slice::from_ref(&c), &dentro, &libere(), &av).saltati, saltata, "{}", dentro.display());
            assert_eq!(sposta(std::slice::from_ref(&c), &dentro, &libere(), &av).saltati, saltata, "{}", dentro.display());
        }
        assert_eq!(albero(&da), CARTELLA_PIENA, "niente è cambiato");
    }

    #[test]
    fn il_documento_aperto_non_si_sposta() {
        let (da, a) = due_cartelle("operazioni-aperto");
        let (uno, due, tre) = (scrivi(&da.join("uno.pdf"), b"1"), scrivi(&da.join("due.pdf"), b"2"), scrivi(&da.join("tre.pdf"), b"3"));
        let regole = Regole { aperto: &|| vec![due.clone()], spazio: &tanto, protette: &[] };
        let av = Avanzamento::nuovo();
        let esito = sposta(&[uno.clone(), due.clone(), tre.clone()], &a, &regole, &av);
        assert_eq!(esito.fatti, [(uno, a.join("uno.pdf")), (tre, a.join("tre.pdf"))]);
        assert_eq!(esito.saltati, [(due.clone(), Motivo::DocumentoAperto)]);
        assert!(due.exists());
        // Nemmeno la cartella che lo contiene.
        let c = cartella_piena(&da);
        let dentro = c.join("sotto/b.txt");
        let regole = Regole { aperto: &|| vec![dentro.clone()], spazio: &tanto, protette: &[] };
        assert_eq!(sposta(std::slice::from_ref(&c), &a, &regole, &av).saltati, [(c.clone(), Motivo::DocumentoAperto)]);
        assert!(dentro.exists());
        // Copiarlo si può: l'originale resta com'è.
        let regole = Regole { aperto: &|| vec![due.clone()], spazio: &tanto, protette: &[] };
        assert_eq!(copia(std::slice::from_ref(&due), &a, &regole, &av).fatti, [(due, a.join("due.pdf"))]);
    }

    /// Revisione del 12/12, M4: il documento aperto si guardava una volta sola, quando il lavoro
    /// partiva. Un documento aperto mentre un lavoro lungo girava si spostava lo stesso quando
    /// arrivava il suo turno. Ora la libreria chiede il documento aperto prima di ogni voce.
    #[test]
    fn il_documento_aperto_si_guarda_prima_di_ogni_voce() {
        let (da, a) = due_cartelle("operazioni-aperto-a-meta");
        let file: Vec<PathBuf> = (1..=3).map(|i| scrivi(&da.join(format!("{i}.pdf")), b"x")).collect();
        let chieste = Cell::new(0u32);
        // Il terzo file si apre dopo la prima voce, mentre il lavoro gira.
        let aperto = || {
            chieste.set(chieste.get() + 1);
            (chieste.get() > 1).then(|| file[2].clone()).into_iter().collect()
        };
        let regole = Regole { aperto: &aperto, spazio: &tanto, protette: &[] };
        let esito = sposta(&file, &a, &regole, &Avanzamento::nuovo());
        assert_eq!(esito.saltati, [(file[2].clone(), Motivo::DocumentoAperto)]);
        assert!(file[2].exists());
        assert_eq!(esito.fatti.len(), 2);
        // Lo stesso per il cestino.
        let radice = cartella_di_prova("operazioni-aperto-a-meta-cestino");
        let file: Vec<PathBuf> = (1..=3).map(|i| scrivi(&radice.join(format!("Download/{i}.pdf")), b"x")).collect();
        let chieste = Cell::new(0u32);
        let aperto = || {
            chieste.set(chieste.get() + 1);
            (chieste.get() > 1).then(|| file[2].clone()).into_iter().collect()
        };
        let regole = Regole { aperto: &aperto, spazio: &tanto, protette: &[] };
        let esito = crate::Cestino::apri(&radice).unwrap().butta(&file, 1_000, &regole, &Avanzamento::nuovo());
        assert_eq!(esito.saltati, [(file[2].clone(), Motivo::DocumentoAperto)]);
        assert!(file[2].exists());
    }

    #[test]
    fn i_collegamenti_non_si_seguono() {
        let (da, a) = due_cartelle("operazioni-collegamenti");
        let fuori = da.parent().unwrap().join("fuori");
        scrivi(&fuori.join("segreto.txt"), b"segreto");
        let collegamento = da.join("verso-fuori");
        std::os::unix::fs::symlink(&fuori, &collegamento).unwrap();
        let av = Avanzamento::nuovo();
        for esito in [copia(std::slice::from_ref(&collegamento), &a, &libere(), &av), sposta(std::slice::from_ref(&collegamento), &a, &libere(), &av)]
        {
            assert_eq!(esito.saltati, [(collegamento.clone(), Motivo::Collegamento)]);
            assert!(esito.fatti.is_empty());
        }
        // Dentro una cartella: la cartella si copia, il collegamento no, e si dice.
        let c = cartella_piena(&da);
        let dentro = c.join("sotto/verso-il-segreto");
        std::os::unix::fs::symlink(fuori.join("segreto.txt"), &dentro).unwrap();
        let esito = copia(std::slice::from_ref(&c), &a, &libere(), &av);
        assert_eq!(esito.fatti, [(c, a.join("Cartella"))]);
        assert_eq!(esito.saltati, [(dentro, Motivo::Collegamento)]);
        assert_eq!(albero(&a), CARTELLA_PIENA, "il segreto non è stato copiato");
    }

    /// Un file che chiede «Annulla» alla lettura numero `quando`.
    struct AnnullaAllaLettura {
        dentro: File,
        letture: usize,
        quando: usize,
        av: Arc<Avanzamento>,
    }

    impl Read for AnnullaAllaLettura {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.letture += 1;
            if self.letture == self.quando {
                self.av.annulla();
            }
            self.dentro.read(buffer)
        }
    }

    #[test]
    fn una_copia_annullata_non_lascia_file_a_meta() {
        let (da, a) = due_cartelle("operazioni-annullata");
        let grande = scrivi(&da.join("grande.bin"), &vec![7u8; 3 * PEZZO]);

        // Annullata prima di cominciare.
        let av = Avanzamento::nuovo();
        av.annulla();
        let esito = copia(std::slice::from_ref(&grande), &a, &libere(), &av);
        assert_eq!(esito, Esito { annullato: true, ..Esito::default() });
        assert_eq!(albero(&a), [""; 0]);

        // Annullata a metà di un file.
        let av = Avanzamento::nuovo();
        let apri = |file: &Path| -> io::Result<Box<dyn Read>> {
            Ok(Box::new(AnnullaAllaLettura { dentro: File::open(file)?, letture: 0, quando: 2, av: Arc::clone(&av) }))
        };
        let esito = lavora(std::slice::from_ref(&grande), &a, &libere(), &av, Modo::Copia, &apri);
        assert_eq!(esito, Esito { annullato: true, ..Esito::default() });
        assert_eq!(albero(&a), [""; 0], "il file a metà è stato tolto");
        assert_eq!(fs::metadata(&grande).unwrap().len(), 3 * PEZZO as u64);

        // Annullata a metà di una cartella: la cartella a metà sparisce tutta.
        let c = da.join("Tanti");
        for i in 0..3 {
            scrivi(&c.join(format!("{i}.txt")), b"x");
        }
        let av = Avanzamento::nuovo();
        let aperti = Cell::new(0);
        let apri = |file: &Path| {
            aperti.set(aperti.get() + 1);
            if aperti.get() == 2 {
                av.annulla();
            }
            apri_il_file(file)
        };
        let esito = lavora(std::slice::from_ref(&c), &a, &libere(), &av, Modo::Copia, &apri);
        assert_eq!(esito, Esito { annullato: true, ..Esito::default() });
        assert_eq!(albero(&a), [""; 0], "la cartella a metà è stata tolta");
        assert_eq!(albero(&c).len(), 3);

        // Lo stesso per uno spostamento che copia: l'originale resta intero.
        let av = Avanzamento::nuovo();
        let apri = |file: &Path| -> io::Result<Box<dyn Read>> {
            Ok(Box::new(AnnullaAllaLettura { dentro: File::open(file)?, letture: 0, quando: 2, av: Arc::clone(&av) }))
        };
        let esito = lavora(std::slice::from_ref(&grande), &a, &libere(), &av, Modo::Sposta { solo_copiando: true }, &apri);
        assert_eq!(esito, Esito { annullato: true, ..Esito::default() });
        assert_eq!(albero(&a), [""; 0]);
        assert_eq!(fs::metadata(&grande).unwrap().len(), 3 * PEZZO as u64);
    }

    #[test]
    fn sposta_nella_stessa_memoria_non_copia() {
        let (da, a) = due_cartelle("operazioni-sposta");
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        let prova = scrivi(&da.join("Verbale.docx.ots"), b"prova");
        let c = cartella_piena(&da);
        let numero = |p: &Path| fs::metadata(p).unwrap().ino();
        let (del_file, della_cartella) = (numero(&file), numero(&c));
        scrivi(&a.join("Verbale.docx"), b"un altro");
        let av = Avanzamento::nuovo();
        let esito = sposta(&[file.clone(), c.clone()], &a, &libere(), &av);
        assert_eq!(
            esito.fatti,
            [(file.clone(), a.join("Verbale (2).docx")), (prova, a.join("Verbale (2).docx.ots")), (c.clone(), a.join("Cartella"))]
        );
        assert!(esito.saltati.is_empty());
        assert_eq!(numero(&a.join("Verbale (2).docx")), del_file, "lo stesso file, non una copia");
        assert_eq!(numero(&a.join("Cartella")), della_cartella);
        assert_eq!(albero(&da), [""; 0], "da dove sono partiti non resta niente");
        assert_eq!(fs::read(a.join("Verbale.docx")).unwrap(), b"un altro");
        assert_eq!(fs::read(a.join("Verbale (2).docx.ots")).unwrap(), b"prova");
        assert_eq!(av.conteggi().voci_fatte, 2);
    }

    #[test]
    fn sposta_dove_sta_gia_non_fa_niente() {
        let (da, _) = due_cartelle("operazioni-sposta-qui");
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        let av = Avanzamento::nuovo();
        let esito = sposta(std::slice::from_ref(&file), &da, &libere(), &av);
        assert_eq!(esito, Esito { fatti: vec![(file.clone(), file)], ..Esito::default() });
        assert_eq!(albero(&da), ["Verbale.docx"]);
    }

    #[test]
    fn sposta_fra_memorie_copia_controlla_e_cancella() {
        let (da, a) = due_cartelle("operazioni-sposta-copiando");
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        let prova = scrivi(&da.join("Verbale.docx.ots"), b"prova");
        let c = cartella_piena(&da);
        let numero = fs::metadata(&file).unwrap().ino();
        let av = Avanzamento::nuovo();
        let modo = Modo::Sposta { solo_copiando: true };
        let esito = lavora(&[file.clone(), c.clone()], &a, &libere(), &av, modo, &apri_il_file);
        assert_eq!(esito.fatti, [(file, a.join("Verbale.docx")), (prova, a.join("Verbale.docx.ots")), (c.clone(), a.join("Cartella"))]);
        assert!(esito.saltati.is_empty(), "{:?}", esito.saltati);
        assert_ne!(fs::metadata(a.join("Verbale.docx")).unwrap().ino(), numero, "una copia, non lo stesso file");
        assert_eq!(fs::read(a.join("Verbale.docx")).unwrap(), b"documento");
        assert_eq!(albero(&da), [""; 0], "gli originali sono stati tolti");
        assert_eq!(albero(&a).len(), 2 + CARTELLA_PIENA.len());

        // Una cartella che non si copia tutta non si sposta: l'originale resta com'era.
        let c = cartella_piena(&da);
        let collegamento = c.join("verso-fuori");
        std::os::unix::fs::symlink(&a, &collegamento).unwrap();
        let prima = albero(&da);
        let esito = lavora(std::slice::from_ref(&c), &a, &libere(), &av, modo, &apri_il_file);
        assert!(esito.fatti.is_empty());
        assert_eq!(esito.saltati, [(collegamento, Motivo::Collegamento), (c, Motivo::Collegamento)]);
        assert_eq!(albero(&da), prima);
        assert_eq!(albero(&a).len(), 2 + CARTELLA_PIENA.len(), "nessuna copia a metà");
    }

    #[test]
    fn lo_spazio_che_non_basta_ferma_prima_di_cominciare() {
        let (da, a) = due_cartelle("operazioni-spazio");
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        let poco = |_: &Path| Ok(100 * 1024 * 1024);
        let regole = Regole { aperto: &Vec::new, spazio: &poco, protette: &[] };
        let av = Avanzamento::nuovo();
        let esito = copia(std::slice::from_ref(&file), &a, &regole, &av);
        assert_eq!(esito, Esito { saltati: vec![(file.clone(), Motivo::SpazioFinito)], ..Esito::default() });
        assert_eq!(albero(&a), [""; 0]);
        let esito = lavora(std::slice::from_ref(&file), &a, &regole, &av, Modo::Sposta { solo_copiando: true }, &apri_il_file);
        assert_eq!(esito.saltati, [(file.clone(), Motivo::SpazioFinito)]);
        assert!(file.exists());
        // Nella stessa memoria uno spostamento non occupa spazio.
        assert_eq!(sposta(std::slice::from_ref(&file), &a, &regole, &av).fatti, [(file, a.join("Verbale.docx"))]);
        // Se lo spazio non si riesce a sapere si prova lo stesso: lo dirà la scrittura.
        let non_si_sa = |_: &Path| Err(io::Error::other("non si sa"));
        let regole = Regole { aperto: &Vec::new, spazio: &non_si_sa, protette: &[] };
        let altro = scrivi(&da.join("Altro.docx"), b"altro");
        assert_eq!(copia(&[altro], &a, &regole, &av).fatti.len(), 1);
    }

    #[test]
    fn un_file_che_non_si_legge_non_ferma_gli_altri() {
        let (da, a) = due_cartelle("operazioni-non-si-legge");
        let (uno, due, tre) = (scrivi(&da.join("uno.pdf"), b"1"), scrivi(&da.join("due.pdf"), b"2"), scrivi(&da.join("tre.pdf"), b"3"));
        fs::set_permissions(&due, fs::Permissions::from_mode(0o000)).unwrap();
        if File::open(&due).is_ok() {
            return; // Chi fa girare le prove è root: legge tutto.
        }
        let sparito = da.join("sparito.pdf");
        let av = Avanzamento::nuovo();
        let esito = copia(&[uno.clone(), due.clone(), sparito.clone(), tre.clone()], &a, &libere(), &av);
        assert_eq!(esito.fatti, [(uno, a.join("uno.pdf")), (tre, a.join("tre.pdf"))]);
        assert_eq!(esito.saltati, [(due.clone(), Motivo::NonSiLegge), (sparito, Motivo::Sparito)]);
        assert_eq!(albero(&a), ["tre.pdf", "uno.pdf"], "niente a metà per il file che non si legge");
        // Dentro una cartella: si copia il resto e si dice quale file manca.
        let c = cartella_piena(&da);
        let chiuso = c.join("sotto/b.txt");
        fs::set_permissions(&chiuso, fs::Permissions::from_mode(0o000)).unwrap();
        let esito = copia(std::slice::from_ref(&c), &a, &libere(), &av);
        assert_eq!(esito.fatti, [(c, a.join("Cartella"))]);
        assert_eq!(esito.saltati, [(chiuso.clone(), Motivo::NonSiLegge)]);
        assert!(!a.join("Cartella/sotto/b.txt").exists());
        assert!(a.join("Cartella/a.txt").exists());
        for f in [due, chiuso] {
            fs::set_permissions(f, fs::Permissions::from_mode(0o644)).unwrap();
        }
    }

    #[test]
    fn la_data_di_modifica_resta_quella_dell_originale() {
        let (da, a) = due_cartelle("operazioni-data");
        let quando = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        let c = cartella_piena(&da);
        for f in [&file, &c.join("sotto/b.txt")] {
            File::options().write(true).open(f).unwrap().set_modified(quando).unwrap();
        }
        let av = Avanzamento::nuovo();
        copia(&[file, c], &a, &libere(), &av);
        for f in ["Verbale.docx", "Cartella/sotto/b.txt"] {
            assert_eq!(fs::metadata(a.join(f)).unwrap().modified().unwrap(), quando, "{f}");
        }
    }

    #[test]
    fn duplica_mette_la_copia_accanto_col_numero() {
        let (da, _) = due_cartelle("operazioni-duplica");
        let av = Avanzamento::nuovo();
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        assert_eq!(duplica(&file, &libere(), &av).fatti, [(file, da.join("Verbale (2).docx"))]);
        let c = cartella_piena(&da);
        assert_eq!(duplica(&c, &libere(), &av).fatti, [(c, da.join("Cartella (2)"))]);
        assert_eq!(fs::read(da.join("Cartella (2)/sotto/b.txt")).unwrap(), b"bb");
        // Il numero va prima dell'estensione, anche di quella doppia degli archivi; un punto in
        // mezzo a un nome senza estensione non la diventa.
        for (nome, copia) in
            [("archivio.tar.gz", "archivio (2).tar.gz"), ("Lettera al Dott. Rossi", "Lettera al Dott. Rossi (2)"), ("v1.2", "v1 (2).2")]
        {
            let file = scrivi(&da.join(nome), b"x");
            assert_eq!(duplica(&file, &libere(), &av).fatti, [(file, da.join(copia))], "{nome}");
        }
    }

    #[test]
    fn copiare_e_spostare_non_cambia_i_nomi() {
        let (da, a) = due_cartelle("operazioni-nomi-come-sono");
        let av = Avanzamento::nuovo();
        // Due spazi di fila, un punto davanti, caratteri che un nome nuovo non avrebbe.
        for nome in ["Referto  Rossi.pdf", ".appunti", "a:b?.txt", "Übergabe – «bozza».docx"] {
            let file = scrivi(&da.join(nome), b"x");
            assert_eq!(copia(std::slice::from_ref(&file), &a, &libere(), &av).fatti, [(file.clone(), a.join(nome))], "{nome}");
            let altrove = a.join("altrove");
            fs::create_dir_all(&altrove).unwrap();
            assert_eq!(sposta(std::slice::from_ref(&file), &altrove, &libere(), &av).fatti, [(file, altrove.join(nome))], "{nome}");
        }
        let c = da.join("Cartella  con due spazi");
        scrivi(&c.join("dentro.txt"), b"x");
        assert_eq!(copia(std::slice::from_ref(&c), &a, &libere(), &av).fatti, [(c, a.join("Cartella  con due spazi"))]);
    }

    #[test]
    fn nuova_cartella_non_sostituisce_e_pulisce_il_nome() {
        let d = cartella_di_prova("operazioni-nuova-cartella");
        assert_eq!(nuova_cartella(&d, "Referti 2026"), Ok(d.join("Referti 2026")));
        assert!(d.join("Referti 2026").is_dir());
        scrivi(&d.join("Referti 2026/esame.pdf"), b"esame");
        assert_eq!(nuova_cartella(&d, "Referti 2026"), Err(ErroreRinomina::Esiste));
        assert!(d.join("Referti 2026/esame.pdf").exists(), "la cartella che c'era non si tocca");
        scrivi(&d.join("Verbale.docx"), b"un file");
        assert_eq!(nuova_cartella(&d, "Verbale.docx"), Err(ErroreRinomina::Esiste));
        for vuoto in ["", "   ", "..", " . ", "///"] {
            assert_eq!(nuova_cartella(&d, vuoto), Err(ErroreRinomina::Vuoto), "{vuoto:?}");
        }
        // Niente cartelle dentro il nome, niente caratteri vietati, mai nascosta.
        assert_eq!(nuova_cartella(&d, "../a/b:c"), Ok(d.join("a b c")));
        assert_eq!(nuova_cartella(&d, ".nascosta"), Ok(d.join("nascosta")));
        assert_eq!(nuova_cartella(&d.join("non-c-e"), "x"), Err(ErroreRinomina::Disco(io::ErrorKind::NotFound)));
    }

    #[test]
    fn l_avanzamento_conta_le_voci_scelte_e_i_byte() {
        let (da, a) = due_cartelle("operazioni-avanzamento");
        let (uno, due) = (scrivi(&da.join("uno.bin"), &[1; 10]), scrivi(&da.join("due.bin"), &[2; 20]));
        scrivi(&da.join("due.bin.ots"), &[3; 5]);
        let av = Avanzamento::nuovo();
        copia(&[uno, due], &a, &libere(), &av);
        let c = av.conteggi();
        assert_eq!((c.voci_fatte, c.voci_totali, c.byte_fatti, c.byte_totali), (2, 2, 35, 35));
    }

    /// Revisione dell'11/12, M1: spostando una cartella fra due memorie, alla fine l'originale
    /// si cancellava tutto senza guardare. Un file riscritto da un'altra app dopo essere stato
    /// copiato (o nato nel frattempo) andava perso. Ora dall'originale si toglie solo quello che
    /// è rimasto com'era quando è stato copiato; il resto resta, e si dice.
    #[test]
    fn un_file_cambiato_durante_lo_spostamento_fra_memorie_non_si_perde() {
        let (da, a) = due_cartelle("operazioni-cambiato-durante");
        let c = da.join("Foto");
        scrivi(&c.join("1.jpg"), b"prima");
        scrivi(&c.join("2.jpg"), b"altra");
        scrivi(&c.join("sotto/3.jpg"), b"terza");
        let aperti = Cell::new(0u32);
        let apri = |file: &Path| -> io::Result<Box<dyn Read>> {
            aperti.set(aperti.get() + 1);
            if aperti.get() == 3 {
                // Mentre si copia l'ultimo file, un'altra app riscrive uno di quelli già copiati
                // e ne salva uno nuovo.
                let gia_copiato = if file.ends_with("1.jpg") { c.join("2.jpg") } else { c.join("1.jpg") };
                fs::write(&gia_copiato, b"versione nuova, piu lunga").unwrap();
                fs::write(c.join("nata-adesso.jpg"), b"foto nuova").unwrap();
            }
            apri_il_file(file)
        };
        let av = Avanzamento::nuovo();
        let esito = lavora(std::slice::from_ref(&c), &a, &libere(), &av, Modo::Sposta { solo_copiando: true }, &apri);
        // La copia c'è tutta, com'era quando è stata letta.
        assert_eq!(esito.fatti, [(c.clone(), a.join("Foto"))]);
        assert_eq!(fs::read(a.join("Foto/sotto/3.jpg")).unwrap(), b"terza");
        // Nell'originale restano il file riscritto e quello nuovo, e si dice; il resto è andato.
        let rimasti = albero(&c);
        assert_eq!(rimasti.len(), 2, "{rimasti:?}");
        assert!(rimasti.contains(&"nata-adesso.jpg".to_owned()), "{rimasti:?}");
        let riscritto = c.join(rimasti.iter().find(|r| *r != "nata-adesso.jpg").unwrap());
        assert_eq!(fs::read(&riscritto).unwrap(), b"versione nuova, piu lunga");
        assert_eq!(esito.saltati, [(riscritto, Motivo::Cambiato)]);
    }

    /// Revisione dell'11/12, M1: per un file solo il controllo guardava la lunghezza. Un file
    /// riscritto mentre lo si copia, lungo uguale, passava, e l'originale (la versione nuova)
    /// si cancellava. Ora si guarda anche la data di modifica: il file resta dov'è.
    #[test]
    fn un_file_riscritto_mentre_si_sposta_fra_memorie_resta_dov_e() {
        struct RiscriveAllaFine {
            dentro: File,
            percorso: PathBuf,
            fatto: bool,
        }
        impl Read for RiscriveAllaFine {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                let letti = self.dentro.read(buffer)?;
                if letti == 0 && !self.fatto {
                    self.fatto = true;
                    fs::write(&self.percorso, b"DOCUMENTO").unwrap();
                }
                Ok(letti)
            }
        }
        let (da, a) = due_cartelle("operazioni-riscritto-durante");
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        File::options().write(true).open(&file).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000)).unwrap();
        let apri = |f: &Path| -> io::Result<Box<dyn Read>> {
            Ok(Box::new(RiscriveAllaFine { dentro: File::open(f)?, percorso: f.to_path_buf(), fatto: false }))
        };
        let av = Avanzamento::nuovo();
        let esito = lavora(std::slice::from_ref(&file), &a, &libere(), &av, Modo::Sposta { solo_copiando: true }, &apri);
        assert!(esito.fatti.is_empty(), "{:?}", esito.fatti);
        assert_eq!(esito.saltati, [(file.clone(), Motivo::Cambiato)]);
        assert_eq!(fs::read(&file).unwrap(), b"DOCUMENTO", "la versione nuova è ancora al suo posto");
        assert_eq!(albero(&a), [""; 0], "la copia della versione vecchia non resta");
    }

    /// Revisione dell'11/12, B9: lo spazio finito ferma tutto il lavoro, non solo la voce. Prima
    /// ogni voce dopo riprovava, riempiendo di nuovo il telefono fino a zero.
    #[test]
    fn lo_spazio_finito_ferma_tutto_il_lavoro() {
        let (da, a) = due_cartelle("operazioni-spazio-finito-a-meta");
        let file: Vec<PathBuf> = (1..=3).map(|i| scrivi(&da.join(format!("{i}.txt")), b"testo")).collect();
        let chieste = Cell::new(0u32);
        // Lo spazio c'è per la prima voce; poi il telefono si è riempito.
        let spazio = |_: &Path| {
            chieste.set(chieste.get() + 1);
            Ok(if chieste.get() == 1 { u64::MAX } else { 0 })
        };
        let regole = Regole { aperto: &Vec::new, spazio: &spazio, protette: &[] };
        let av = Avanzamento::nuovo();
        let esito = lavora(&file, &a, &regole, &av, Modo::Sposta { solo_copiando: true }, &apri_il_file);
        assert_eq!(esito.fatti, [(file[0].clone(), a.join("1.txt"))]);
        assert_eq!(esito.saltati, [(file[1].clone(), Motivo::SpazioFinito), (file[2].clone(), Motivo::SpazioFinito)]);
        assert_eq!(chieste.get(), 2, "la terza voce non si prova nemmeno");
    }

    /// Revisione finale del 12/12, F2. Regola 5 fra due memorie: un documento che si apre mentre
    /// la sua cartella si sta copiando resta dov'è, e lo spostamento di quella cartella non si fa.
    /// Prima il documento aperto si guardava solo prima di cominciare la voce, e finita la copia
    /// l'originale se ne andava con gli altri.
    #[test]
    fn il_documento_aperto_durante_la_copia_di_uno_spostamento_resta() {
        let (da, a) = due_cartelle("operazioni-aperto-durante-la-copia");
        let c = cartella_piena(&da);
        let dentro = c.join("sotto/b.txt");
        let aperto_ora = Cell::new(false);
        let apri = |p: &Path| -> io::Result<Box<dyn Read>> {
            if p == dentro {
                aperto_ora.set(true);
            }
            apri_il_file(p)
        };
        let aperto = || aperto_ora.get().then(|| dentro.clone()).into_iter().collect();
        let regole = Regole { aperto: &aperto, spazio: &tanto, protette: &[] };
        let esito = lavora(std::slice::from_ref(&c), &a, &regole, &Avanzamento::nuovo(), Modo::Sposta { solo_copiando: true }, &apri);
        assert!(aperto_ora.get(), "la prova non vale: il documento non è stato letto");
        assert!(dentro.is_file(), "il documento aperto è stato tolto con l'originale");
        assert_eq!(esito.saltati, [(c.clone(), Motivo::DocumentoAperto)]);
        assert_eq!(albero(&a), [""; 0], "la copia a metà è rimasta");
        // Lo stesso per un file solo, aperto mentre lo si copia.
        let file = scrivi(&da.join("solo.txt"), b"solo");
        let aperto_ora = Cell::new(false);
        let apri = |p: &Path| -> io::Result<Box<dyn Read>> {
            if p == file {
                aperto_ora.set(true);
            }
            apri_il_file(p)
        };
        let aperto = || aperto_ora.get().then(|| file.clone()).into_iter().collect();
        let regole = Regole { aperto: &aperto, spazio: &tanto, protette: &[] };
        let esito = lavora(std::slice::from_ref(&file), &a, &regole, &Avanzamento::nuovo(), Modo::Sposta { solo_copiando: true }, &apri);
        assert!(file.is_file(), "il documento aperto è stato tolto");
        assert_eq!(esito.saltati, [(file.clone(), Motivo::DocumentoAperto)]);
        assert_eq!(albero(&a), [""; 0], "la copia è rimasta");
    }

    /// Revisione finale del 12/12, F3: il conto sta sul thread dello schermo, e si ferma anche su
    /// un albero di sole cartelle (prima il tetto contava i file, e le cartelle si scendevano tutte).
    #[test]
    fn conta_i_file_si_ferma_anche_sulle_cartelle() {
        let (da, _) = due_cartelle("operazioni-conta-cartelle");
        let c = da.join("Tante");
        for i in 0..50 {
            fs::create_dir_all(c.join(format!("{i}/dentro"))).unwrap();
        }
        let conto = conta_i_file(std::slice::from_ref(&c), 10);
        assert!(conto.oltre, "100 cartelle scorse tutte con un tetto di 10: {conto:?}");
    }

    /// Revisione finale del 12/12, dubbio D1: la memoria condivisa del telefono non distingue le
    /// maiuscole. Se sul disco la cartella dell'app si chiama «tascabile», il cestino che ha
    /// dentro è protetto lo stesso: il confronto con le cartelle protette non bada alle maiuscole.
    #[test]
    fn le_cartelle_protette_non_badano_alle_maiuscole() {
        let (da, a) = due_cartelle("operazioni-protette-maiuscole");
        let app = da.join("tascabile");
        scrivi(&app.join("Lettera.docx"), b"lettera");
        scrivi(&app.join(".cestino/1-0/dentro/Referto Zanzibar.pdf"), b"referto");
        // L'app dice il suo cestino col nome che gli dà lei.
        let protette = [da.join("Tascabile/.cestino")];
        assert!(tocca_una_protetta(&app, &protette) && tocca_una_protetta(&app.join(".cestino/1-0"), &protette));
        assert!(!tocca_una_protetta(&da.join("Altro"), &protette));
        let regole = Regole { aperto: &Vec::new, spazio: &tanto, protette: &protette };
        let av = Avanzamento::nuovo();
        assert_eq!(copia(std::slice::from_ref(&app), &a, &regole, &av).fatti.len(), 1);
        assert_eq!(albero(&a), ["tascabile/", "tascabile/Lettera.docx"], "il cestino è stato copiato");
        assert_eq!(sposta(std::slice::from_ref(&app), &a.join("tascabile"), &regole, &av).saltati, [(app.clone(), Motivo::Protetta)]);
    }

    /// La cartella dell'app con dentro il suo cestino (un file eliminato e la sua scheda) e una
    /// lettera: il percorso della cartella dell'app e quello del cestino.
    fn app_col_cestino(dentro: &Path) -> (PathBuf, PathBuf) {
        let app = dentro.join("Tascabile");
        let cestino = app.join(".cestino");
        scrivi(&app.join("Lettera.docx"), b"lettera");
        scrivi(&cestino.join("1-0/dentro/Referto Zanzibar.pdf"), b"referto");
        scrivi(&cestino.join("1-0/scheda.json"), b"{}");
        (app, cestino)
    }

    /// Revisione del 12/12, A1: il cestino dell'app sta dentro la cartella dell'app. Copiarla (o
    /// duplicarla) portava con sé il cestino, coi file eliminati e le loro schede; spostarla lo
    /// lasciava orfano. Ora una cartella protetta non si copia (dentro un'altra si salta in
    /// silenzio), e una voce che è una protetta, che ne contiene una o che sta dentro una non si
    /// sposta, nemmeno fra due memorie. I percorsi si confrontano veri: anche detta con un
    /// collegamento, la cartella protetta è lei.
    #[test]
    fn le_cartelle_protette_non_si_copiano_e_non_si_spostano() {
        let (da, a) = due_cartelle("operazioni-protette");
        let (app, cestino) = app_col_cestino(&da);
        // La protetta detta passando da un collegamento alla cartella dell'app.
        let collegamento = da.parent().unwrap().join("verso-l-app");
        std::os::unix::fs::symlink(&app, &collegamento).unwrap();
        let protette = [collegamento.join(".cestino")];
        let regole = Regole { aperto: &Vec::new, spazio: &tanto, protette: &protette };
        let av = Avanzamento::nuovo();
        let esito = copia(std::slice::from_ref(&app), &a, &regole, &av);
        assert_eq!(esito, Esito { fatti: vec![(app.clone(), a.join("Tascabile"))], ..Esito::default() });
        assert_eq!(albero(&a), ["Tascabile/", "Tascabile/Lettera.docx"], "il cestino è stato copiato");
        assert_eq!(duplica(&app, &regole, &av).fatti, [(app.clone(), da.join("Tascabile (2)"))]);
        assert_eq!(albero(&da.join("Tascabile (2)")), ["Lettera.docx"], "il cestino è stato duplicato");
        // Il cestino stesso, e quello che ha dentro, non si copiano.
        let dentro = cestino.join("1-0/dentro/Referto Zanzibar.pdf");
        let esito = copia(&[cestino.clone(), dentro.clone()], &a, &regole, &av);
        assert_eq!(esito.saltati, [(cestino.clone(), Motivo::Protetta), (dentro.clone(), Motivo::Protetta)]);
        let prima = albero(&da);
        for modo in [Modo::Sposta { solo_copiando: false }, Modo::Sposta { solo_copiando: true }] {
            let esito = lavora(&[app.clone(), cestino.clone(), dentro.clone()], &a.join("Tascabile"), &regole, &av, modo, &apri_il_file);
            assert!(esito.fatti.is_empty(), "{modo:?}: {:?}", esito.fatti);
            assert_eq!(esito.saltati, [(app.clone(), Motivo::Protetta), (cestino.clone(), Motivo::Protetta), (dentro.clone(), Motivo::Protetta)]);
        }
        assert_eq!(albero(&da), prima, "niente si è mosso");
        // Senza cartelle protette, si copia tutto come prima.
        let tutto = copia(std::slice::from_ref(&app), &a.join("Tascabile"), &libere(), &av);
        assert!(tutto.saltati.is_empty());
        assert!(a.join("Tascabile/Tascabile/.cestino/1-0/scheda.json").is_file());
    }

    /// Revisione del 12/12, A1: il controllo che l'app fa prima di rinominare una cartella e per
    /// il menu. Vale per la protetta, per le cartelle che la contengono e per quello che ha dentro;
    /// non per le altre, nemmeno per una sorella col nome che comincia uguale.
    #[test]
    fn tocca_una_protetta_guarda_sopra_e_dentro() {
        let (da, _) = due_cartelle("operazioni-tocca-protetta");
        let (app, cestino) = app_col_cestino(&da);
        let sorella = scrivi(&da.join("Tascabile vecchia/.cestino-no"), b"x");
        let protette = [app.join("../Tascabile/.cestino")];
        for voce in [&cestino, &app, &da, &cestino.join("1-0/dentro/Referto Zanzibar.pdf")] {
            assert!(tocca_una_protetta(voce, &protette), "{}", voce.display());
        }
        for voce in [app.join("Lettera.docx"), da.join("Tascabile vecchia"), sorella] {
            assert!(!tocca_una_protetta(&voce, &protette), "{}", voce.display());
        }
        assert!(!tocca_una_protetta(&app, &[]));
    }

    /// Revisione del 12/12, M3: una cartella che nella sezione sembra vuota (dentro solo foto, che
    /// la sezione non mostra) si buttava senza dire che cosa conteneva. `conta_i_file` conta tutto
    /// l'albero, nascosti compresi, senza seguire i collegamenti, e si ferma oltre il tetto.
    #[test]
    fn conta_i_file_di_tutto_l_albero_fino_al_tetto() {
        let (da, _) = due_cartelle("operazioni-conta");
        let c = cartella_piena(&da);
        scrivi(&c.join("sotto/foto.jpg"), &[1; 10]);
        let fuori = scrivi(&da.parent().unwrap().join("fuori-dal-conto.bin"), &[2; 1000]);
        std::os::unix::fs::symlink(&fuori, c.join("verso-fuori")).unwrap();
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        assert_eq!(conta_i_file(std::slice::from_ref(&c), 100), ContoFile { file: 4, byte: 1 + 2 + 1 + 10, oltre: false });
        assert_eq!(conta_i_file(&[c.clone(), file], 100), ContoFile { file: 5, byte: 14 + 9, oltre: false });
        let fermo = conta_i_file(std::slice::from_ref(&c), 2);
        assert_eq!((fermo.file, fermo.oltre), (2, true));
        assert_eq!(conta_i_file(&[da.join("non-c-e")], 100), ContoFile::default());
    }

    /// Revisione dell'11/12, B7: un file che si chiama come un file a metà di un altro processo,
    /// copiato, non tiene quel nome: `togli_i_resti` lo cancellerebbe un'ora dopo.
    #[test]
    fn un_file_col_nome_di_un_resto_copiato_prende_un_altro_nome() {
        let (da, a) = due_cartelle("operazioni-nome-riservato");
        let file = scrivi(&da.join(".tascabile-1-1.parziale"), b"dati");
        let esito = copia(std::slice::from_ref(&file), &a, &libere(), &Avanzamento::nuovo());
        let arrivo = &esito.fatti[0].1;
        assert_ne!(arrivo.file_name(), file.file_name());
        let fra_due_ore = SystemTime::now() + Duration::from_secs(2 * 60 * 60);
        assert_eq!(crate::lavoro::togli_i_resti(std::slice::from_ref(&a), fra_due_ore), 0);
        assert_eq!(fs::read(arrivo).unwrap(), b"dati");
        assert_eq!(nome_numerato("x.pdf.ots", false, 2), "x (2).pdf.ots");
        assert_eq!(nome_numerato("archivio.tar.gz", false, 3), "archivio (3).tar.gz");
        assert_eq!(nome_numerato("Cartella.v2", true, 2), "Cartella.v2 (2)");
    }
}
