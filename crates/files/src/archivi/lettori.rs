//! Come si aprono e si scorrono gli archivi: lo zip con gli stessi controlli degli zip dei
//! documenti, il tar voce per voce senza fidarsi di quello che dichiara.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{ErroreArchivio, TettiArchivi};
use crate::archivio::{ErroreZip, voci_dichiarate};
use crate::lavoro::Avanzamento;
use crate::nomi::accorcia_a_byte;

/// Uno zip del disco, aperto e controllato: le voci dichiarate e quanto è grande la sua directory
/// (prima di aprirlo: `ZipArchive` prenota memoria per le prime e tiene in memoria tutta la
/// seconda), le voci vere, e che le due intestazioni di ogni voce coincidano (CVE-2026-115905:
/// altrimenti «Guarda dentro» mostrerebbe un archivio e un'altra app ne estrarrebbe un altro).
pub(crate) fn apri_zip(archivio: &Path, tetti: &TettiArchivi, av: &Avanzamento) -> Result<zip::ZipArchive<BufReader<File>>, ErroreArchivio> {
    controlla_lo_zip_prima(BufReader::new(File::open(archivio)?), tetti, av)?;
    let mut zip = zip::ZipArchive::new(BufReader::new(File::open(archivio)?)).map_err(|_| ErroreArchivio::NonValido)?;
    if zip.len() as u64 > tetti.voci {
        return Err(ErroreArchivio::TroppeVoci);
    }
    zip.validate_header_consistency().map_err(|e| match e {
        zip::result::ZipError::Io(_) => ErroreArchivio::Rovinato,
        _ => ErroreArchivio::Incoerente,
    })?;
    Ok(zip)
}

/// Una lettura sola del file, a pezzi di 1 MiB (un archivio dell'utente può pesare dei GB), prima
/// di darlo alla libreria zip: le voci che dichiara (`voci_dichiarate`) e i byte della sua
/// directory. Ogni pezzo si guarda insieme alla coda di quello prima, così quello che sta a
/// cavallo fra due pezzi si vede intero. Fra un pezzo e l'altro ascolta «Annulla»: uno zip di
/// qualche GB si legge in decine di secondi.
fn controlla_lo_zip_prima(mut file: impl Read, tetti: &TettiArchivi, av: &Avanzamento) -> Result<(), ErroreArchivio> {
    const PEZZO: u64 = 1 << 20;
    // Bastano per la fine d'archivio (40 byte fino all'ultimo campo) e per la parte fissa di
    // un'intestazione della directory (46).
    const CODA: usize = 64;
    let mut finestra = Vec::with_capacity(PEZZO as usize + CODA);
    let (mut directory, mut gia_contati) = (0u64, 0usize);
    loop {
        if av.annullato() {
            return Err(ErroreArchivio::Annullato);
        }
        let letti = (&mut file).take(PEZZO).read_to_end(&mut finestra).map_err(|_| ErroreArchivio::Rovinato)?;
        voci_dichiarate(&finestra, tetti.voci).map_err(|e| match e {
            ErroreZip::TroppeVoci => ErroreArchivio::TroppeVoci,
            ErroreZip::Rovinato => ErroreArchivio::Rovinato,
            _ => ErroreArchivio::NonValido,
        })?;
        directory = directory.saturating_add(byte_della_directory(&finestra, gia_contati));
        if directory > tetti.directory {
            return Err(ErroreArchivio::TroppeVoci);
        }
        if letti == 0 {
            return Ok(());
        }
        let tolti = finestra.len().saturating_sub(CODA);
        finestra.drain(..tolti);
        // Nella coda che resta, le intestazioni che ci stavano intere sono già contate.
        gia_contati = finestra.len().saturating_sub(INTESTAZIONE_DELLA_DIRECTORY - 1);
    }
}

/// La parte fissa dell'intestazione di una voce nella directory di uno zip.
const INTESTAZIONE_DELLA_DIRECTORY: usize = 46;

/// I byte che le intestazioni della directory di uno zip dichiarano (la parte fissa più il nome,
/// i campi in più e il commento), fra quelle che cominciano da `da` in poi e la cui parte fissa
/// sta intera in `b`. Conta ogni intestazione che c'è nel file, anche dentro i dati di una voce:
/// più di quello che la libreria leggerà, mai di meno (revisione dell'11/12: una directory di
/// centinaia di MB finiva tutta in memoria). Dopo una firma si avanza di un byte solo (giro di
/// audit del 13/12, A2): saltando l'intestazione intera, una firma finta in fondo al commento di
/// una voce nascondeva l'intestazione vera che viene subito dopo.
fn byte_della_directory(b: &[u8], da: usize) -> u64 {
    let mut somma = 0u64;
    let mut i = da;
    while i + INTESTAZIONE_DELLA_DIRECTORY <= b.len() {
        if b[i] == b'P' && b[i + 1] == b'K' && b[i + 2] == 1 && b[i + 3] == 2 {
            let lunga = |k: usize| u64::from(u16::from_le_bytes([b[i + k], b[i + k + 1]]));
            somma = somma.saturating_add(INTESTAZIONE_DELLA_DIRECTORY as u64 + lunga(28) + lunga(30) + lunga(32));
        }
        i += 1;
    }
    somma
}

/// L'errore di `zip` nell'aprire una voce, detto coi nostri.
pub(crate) fn errore_della_voce_zip(e: zip::result::ZipError) -> ErroreArchivio {
    use zip::result::ZipError;
    match e {
        ZipError::UnsupportedArchive(testo) if testo == ZipError::PASSWORD_REQUIRED => ErroreArchivio::Cifrato,
        ZipError::InvalidPassword => ErroreArchivio::PasswordSbagliata,
        ZipError::UnsupportedArchive(_) | ZipError::CompressionMethodNotSupported(_) => ErroreArchivio::CompressioneIgnota,
        _ => ErroreArchivio::Rovinato,
    }
}

/// Che cos'è una voce di un tar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GenereTar {
    File,
    Cartella,
    /// Un collegamento, simbolico o no: non si estrae.
    Collegamento,
    /// Un dispositivo, una coda, altro: non si estrae.
    Speciale,
}

/// Una voce di un tar mentre lo si scorre.
pub(crate) struct VoceTar<'a> {
    pub nome: &'a str,
    pub genere: GenereTar,
    pub byte: u64,
    pub modificato: Option<SystemTime>,
    /// Il nome era più lungo di [`NOME_TENUTO`] e qui è tagliato: va bene per mostrarlo, non per
    /// scrivere la voce.
    pub tagliato: bool,
}

/// Quanto può essere lungo un nome lungo (o un'intestazione pax) di un tar. `tar` li leggerebbe
/// in memoria per intero, quanto dichiarano: un tar fatto apposta ne dichiara dei GB.
const NOME_LUNGO: u64 = 64 * 1024;

/// Quanti byte di un nome si tengono: quanto il percorso più lungo che il telefono accetta. Un
/// nome più lungo non si potrebbe scrivere comunque, e centomila nomi da 64 KiB fanno dei GB
/// (revisione dell'11/12).
pub(crate) const NOME_TENUTO: usize = 4096;

/// Un nome scritto in un archivio, da tenere in memoria: al più [`NOME_TENUTO`] byte, coi byte
/// che non sono UTF-8 sostituiti. Vero se è stato tagliato.
pub(crate) fn nome_da_tenere(byte: &[u8]) -> (String, bool) {
    let tagliato = byte.len() > NOME_TENUTO;
    let nome = String::from_utf8_lossy(&byte[..byte.len().min(NOME_TENUTO)]);
    // Ogni byte sostituito ne diventa tre: si taglia di nuovo.
    (accorcia_a_byte(&nome, NOME_TENUTO).to_owned(), tagliato)
}

/// Scorre le voci di un tar, in fila: per ognuna chiama `per_voce` con le sue notizie e i suoi
/// byte da leggere (quelli non letti si saltano). Legge il tar «grezzo», con le voci di servizio
/// in chiaro, per mettere un tetto ai nomi lunghi (GNU) e alle intestazioni pax, di cui usa solo
/// il nome. Un errore di lettura è «rovinato»: chi legge sotto un conto chiede a lui il motivo.
pub(crate) fn per_ogni_voce_tar<R: Read>(
    lettore: R,
    massimo_voci: u64,
    mut per_voce: impl FnMut(&VoceTar, &mut dyn Read) -> Result<(), ErroreArchivio>,
) -> Result<(), ErroreArchivio> {
    let mut archivio = tar::Archive::new(lettore);
    let voci = archivio.entries().map_err(|_| ErroreArchivio::Rovinato)?.raw(true);
    let mut nome_lungo: Option<Vec<u8>> = None;
    let mut misura_pax: Option<u64> = None;
    let mut viste = 0u64;
    for voce in voci {
        let mut voce = voce.map_err(|_| ErroreArchivio::Rovinato)?;
        let tipo = voce.header().entry_type();
        if tipo.is_gnu_longname() || tipo.is_pax_local_extensions() {
            let mut dati = Vec::new();
            (&mut voce).take(NOME_LUNGO + 1).read_to_end(&mut dati).map_err(|_| ErroreArchivio::Rovinato)?;
            if dati.len() as u64 > NOME_LUNGO {
                return Err(ErroreArchivio::Rovinato);
            }
            if tipo.is_gnu_longname() {
                while dati.last() == Some(&0) {
                    dati.pop();
                }
                nome_lungo = Some(dati);
            } else {
                let pax = leggi_pax(&dati);
                if pax.percorso.is_some() {
                    nome_lungo = pax.percorso;
                }
                if pax.misura.is_some() {
                    misura_pax = pax.misura;
                }
            }
            continue;
        }
        if tipo.is_gnu_longlink() || tipo.is_pax_global_extensions() {
            continue;
        }
        if tipo.is_gnu_sparse() {
            // I file «con i buchi» hanno intestazioni in più che qui non si leggono.
            return Err(ErroreArchivio::CompressioneIgnota);
        }
        viste += 1;
        if viste > massimo_voci {
            return Err(ErroreArchivio::TroppeVoci);
        }
        // La misura scritta nell'intestazione pax qui non si applica (il tar si legge grezzo),
        // mentre gli altri programmi la applicano: se dice un'altra cosa dell'intestazione, lo
        // stesso archivio mostrerebbe voci diverse a programmi diversi. Come per lo zip con le
        // due intestazioni diverse, non si legge.
        if misura_pax.take().is_some_and(|misura| misura != voce.size()) {
            return Err(ErroreArchivio::Incoerente);
        }
        let nome = nome_lungo.take().unwrap_or_else(|| voce.path_bytes().into_owned());
        let (nome, tagliato) = nome_da_tenere(&nome);
        let genere = if tipo.is_dir() || (tipo.is_file() && nome.ends_with('/')) {
            GenereTar::Cartella
        } else if tipo.is_file() || tipo.is_contiguous() {
            GenereTar::File
        } else if tipo.is_symlink() || tipo.is_hard_link() {
            GenereTar::Collegamento
        } else {
            GenereTar::Speciale
        };
        // `checked_add`: una data scritta in base 256 vale fino a 2^64 - 1 secondi, e sommarla
        // con «+» è un panico (revisione dell'11/12).
        let modificato =
            voce.header().mtime().ok().filter(|secondi| *secondi > 0).and_then(|secondi| UNIX_EPOCH.checked_add(Duration::from_secs(secondi)));
        let notizie = VoceTar { nome: &nome, genere, byte: voce.size(), modificato, tagliato };
        per_voce(&notizie, &mut voce)?;
    }
    Ok(())
}

/// Quello che qui serve di un'intestazione pax: il nome (`path`) e la misura (`size`) della voce
/// che segue.
#[derive(Default)]
struct Pax {
    percorso: Option<Vec<u8>>,
    /// La misura scritta; se non è un numero, una che non coincide con niente.
    misura: Option<u64>,
}

/// Legge un'intestazione pax: righe «LUNGHEZZA chiave=valore\n», dove la lunghezza conta tutta
/// la riga. Si ferma alla prima riga che non si legge, con quello che ha trovato fin lì.
fn leggi_pax(mut dati: &[u8]) -> Pax {
    let mut pax = Pax::default();
    while !dati.is_empty() {
        let Some(spazio) = dati.iter().position(|c| *c == b' ') else { break };
        let Some(lunga) = std::str::from_utf8(&dati[..spazio]).ok().and_then(|n| n.parse::<usize>().ok()) else { break };
        if lunga <= spazio + 1 || lunga > dati.len() {
            break;
        }
        let riga = &dati[spazio + 1..lunga];
        let riga = riga.strip_suffix(b"\n").unwrap_or(riga);
        if let Some(valore) = riga.strip_prefix(b"path=") {
            pax.percorso = Some(valore.to_vec());
        } else if let Some(valore) = riga.strip_prefix(b"size=") {
            pax.misura = Some(std::str::from_utf8(valore).ok().and_then(|n| n.parse().ok()).unwrap_or(u64::MAX));
        }
        dati = &dati[lunga..];
    }
    pax
}

/// Il nome del file che esce da un `.gz`: quello dell'archivio senza «.gz» («referto.pdf.gz» dà
/// «referto.pdf», come fa gunzip); se l'archivio non finisce in «.gz», il nome scritto nella sua
/// intestazione (solo l'ultimo pezzo: niente cartelle); se non c'è nemmeno quello, il nome
/// dell'archivio.
pub(crate) fn nome_del_gz(archivio: &Path, nell_intestazione: Option<&[u8]>) -> String {
    let dell_archivio = archivio.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some((base, estensione)) = dell_archivio.rsplit_once('.')
        && !base.is_empty()
        && estensione.eq_ignore_ascii_case("gz")
    {
        return base.to_owned();
    }
    let scritto = nell_intestazione.map(String::from_utf8_lossy).unwrap_or_default();
    match scritto.rsplit(['/', '\\']).next().filter(|ultimo| !ultimo.is_empty() && *ultimo != "." && *ultimo != "..") {
        Some(ultimo) => ultimo.to_owned(),
        None => dell_archivio,
    }
}

#[cfg(test)]
mod test {
    use super::*;

    /// Giro di audit del 13/12, A2: una firma finta negli ultimi byte del commento di
    /// un'intestazione non deve nascondere l'intestazione vera che viene subito dopo. Prima,
    /// dopo ogni firma, la scansione saltava 46 byte: il nome lungo dell'intestazione nascosta
    /// non entrava nel conto, e il tetto sulla directory non valeva più.
    #[test]
    fn una_firma_finta_nel_commento_non_nasconde_l_intestazione_dopo() {
        let firma = [b'P', b'K', 1, 2];
        // La prima intestazione: 46 byte e un commento di 10, che comincia con la firma finta.
        let mut b = vec![0u8; INTESTAZIONE_DELLA_DIRECTORY];
        b[..4].copy_from_slice(&firma);
        b[32..34].copy_from_slice(&10u16.to_le_bytes());
        b.extend_from_slice(&firma);
        b.extend_from_slice(&[0u8; 6]);
        // La seconda, vera: dichiara un nome di 4096 byte.
        let seconda = b.len();
        b.extend_from_slice(&[0u8; INTESTAZIONE_DELLA_DIRECTORY]);
        b[seconda..seconda + 4].copy_from_slice(&firma);
        b[seconda + 28..seconda + 30].copy_from_slice(&4096u16.to_le_bytes());
        b.extend_from_slice(&[0u8; 64]);
        let vero = (INTESTAZIONE_DELLA_DIRECTORY as u64 + 10) + (INTESTAZIONE_DELLA_DIRECTORY as u64 + 4096);
        assert!(byte_della_directory(&b, 0) >= vero, "contati {} byte, la directory ne dichiara {vero}", byte_della_directory(&b, 0));
    }
}
