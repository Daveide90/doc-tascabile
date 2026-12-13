//! Estrarre un archivio in una cartella nuova: tutto o niente (compito 8).
//!
//! Mai `ZipArchive::extract` né `tar::Archive::unpack`: sostituiscono i file che trovano e creano
//! i collegamenti simbolici scritti nell'archivio. Qui ogni voce si scrive a mano: il suo nome
//! passa da `nome_sicuro`, il file si crea solo se non c'è, i collegamenti si saltano.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::date::da_locale;
use super::lettori::{GenereTar, apri_zip, errore_della_voce_zip, nome_del_gz, per_ogni_voce_tar};
use super::sorveglia::{Conto, Limiti};
use super::{ErroreArchivio, Formato, TettiArchivi, formato_del_file, nome_sicuro};
use crate::lavoro::{Avanzamento, ErroreCopia, NOMI_NEL_DEBUG, copia_a_pezzi, nome_parziale};
use crate::nomi::sposta_senza_sostituire;
use crate::operazioni::{base_ed_estensione, nome_libero_esatto, nome_numerato, nome_preso};
use crate::spazio::ci_sta;

/// Com'è andata un'estrazione.
#[derive(Clone, PartialEq, Eq)]
pub struct Estratto {
    /// La cartella nuova con dentro le voci; per un `.gz`, il file che ne è uscito.
    pub dove: PathBuf,
    /// Quanti file sono stati scritti.
    pub file: u64,
    /// Le voci non estratte, col nome scritto nell'archivio (accorciato a 255 caratteri), e
    /// perché: al più [`MASSIMO_SALTATE`], le prime.
    pub saltate: Vec<(String, Saltata)>,
    /// Quante altre voci non sono state estratte, oltre a quelle di `saltate`.
    pub saltate_in_piu: u64,
}

/// Senza i nomi, fuori dalle prove di questo crate: vedi [`NOMI_NEL_DEBUG`].
impl std::fmt::Debug for Estratto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut scritto = f.debug_struct("Estratto");
        if NOMI_NEL_DEBUG {
            scritto.field("dove", &self.dove).field("file", &self.file).field("saltate", &self.saltate);
        } else {
            scritto.field("file", &self.file).field("saltate", &self.saltate.iter().map(|(_, perche)| *perche).collect::<Vec<_>>());
        }
        scritto.field("saltate_in_piu", &self.saltate_in_piu).finish()
    }
}

/// Quante voci saltate si ricordano col loro nome: le altre si contano soltanto. Un archivio fatto
/// apposta ne ha centomila, ognuna con un nome di migliaia di byte.
pub const MASSIMO_SALTATE: usize = 1_000;

/// Perché una voce non è stata estratta. Le altre sì.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saltata {
    /// Il nome porterebbe fuori dalla cartella, o non si può scrivere lì dentro.
    NomePericoloso,
    /// Un collegamento: non si crea mai.
    Collegamento,
    /// Un dispositivo, una coda, altro che non è un file.
    Speciale,
    /// Lo stesso nome troppe volte nella stessa cartella: i primi cento si estraggono coi numeri
    /// («a (2).txt»), gli altri no.
    Doppione,
}

/// Estrae `archivio` in una cartella nuova dentro `dove`, col nome dell'archivio («Referti.zip»
/// dà «Referti», o «Referti (2)» se c'è già): niente di quello che c'è si tocca. Un `.gz` è un
/// file solo e dà un file, non una cartella. Tutto o niente: con un errore, o con «Annulla», in
/// `dove` non resta niente. `spazio`: lo spazio libero di una cartella.
pub fn estrai(
    archivio: &Path,
    dove: &Path,
    password: Option<&[u8]>,
    tetti: &TettiArchivi,
    spazio: &dyn Fn(&Path) -> io::Result<u64>,
    av: &Avanzamento,
) -> Result<Estratto, ErroreArchivio> {
    estrai_con(archivio, dove, password, tetti, spazio, av, &|_| ())
}

/// Il lavoro di [`estrai`], con una spia chiamata dopo ogni voce col numero delle voci fatte:
/// nelle prove chiede «Annulla» a metà.
fn estrai_con(
    archivio: &Path,
    dove: &Path,
    password: Option<&[u8]>,
    tetti: &TettiArchivi,
    spazio: &dyn Fn(&Path) -> io::Result<u64>,
    av: &Avanzamento,
    spia: &dyn Fn(u64),
) -> Result<Estratto, ErroreArchivio> {
    let formato = formato_del_file(archivio)?.ok_or(ErroreArchivio::NonValido)?;
    if !formato.si_apre() {
        return Err(ErroreArchivio::FormatoNonGestito);
    }
    if av.annullato() {
        return Err(ErroreArchivio::Annullato);
    }
    let liberi = spazio(dove).ok();
    let conto = Conto::nuovo(Limiti::per(tetti, fs::metadata(archivio)?.len(), liberi), av);
    let nome_dell_archivio = archivio.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if formato == Formato::Gz {
        return estrai_gz(archivio, dove, &conto);
    }
    // La cartella a metà sta dentro `dove`: nella stessa memoria, così alla fine prende il suo
    // nome con un cambio di nome, senza copiare. Se l'estrazione non arriva in fondo la toglie
    // la sua guardia.
    let a_meta = dove.join(nome_parziale());
    fs::create_dir(&a_meta)?;
    let guardia = AMeta::nuova(&a_meta);
    let mut uscita = Uscita::nuova(&a_meta, &conto, spia, tetti.voci);
    match formato {
        Formato::Zip => estrai_zip(archivio, password, tetti, liberi, &mut uscita),
        _ => estrai_tar(archivio, formato == Formato::TarGz, tetti, &mut uscita),
    }?;
    let (file, saltate, saltate_in_piu) = (uscita.file, uscita.saltate, uscita.saltate_in_piu);
    let (base, _) = base_ed_estensione(&nome_dell_archivio, false);
    for _ in 0..TENTATIVI {
        let arrivo = nome_libero_esatto(dove, base, true, false);
        match fs::rename(&a_meta, &arrivo) {
            Ok(()) => {
                guardia.finita();
                return Ok(Estratto { dove: arrivo, file, saltate, saltate_in_piu });
            }
            Err(e) if nome_preso(&e) => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(ErroreArchivio::Io(io::ErrorKind::AlreadyExists))
}

/// La cartella o il file a metà di un'estrazione. Se l'estrazione non arriva in fondo, per un
/// errore, per «Annulla» o per un panico, quando questa guardia sparisce porta via quello che
/// c'è: nella cartella dell'utente non resta niente (regola 6; revisione dell'11/12: dopo un
/// panico la cartella a metà restava).
struct AMeta {
    percorso: PathBuf,
    finita: bool,
}

impl AMeta {
    fn nuova(percorso: &Path) -> AMeta {
        AMeta { percorso: percorso.to_path_buf(), finita: false }
    }

    /// L'estrazione è arrivata in fondo e la cartella ha il suo nome: non c'è più niente a metà.
    fn finita(mut self) {
        self.finita = true;
    }
}

impl Drop for AMeta {
    fn drop(&mut self) {
        if self.finita {
            return;
        }
        let _ = match fs::symlink_metadata(&self.percorso) {
            Ok(meta) if meta.is_dir() => fs::remove_dir_all(&self.percorso),
            _ => fs::remove_file(&self.percorso),
        };
    }
}

/// Quante volte si riprova un nome quando un altro lo prende fra il controllo e lo spostamento.
const TENTATIVI: usize = 5;

/// Quanto occupa sul disco una cartella o un file nuovo, oltre ai suoi byte: un blocco, circa
/// 4 KiB su ext4 e f2fs. Va nel conto dell'archivio come i byte dei file (revisione dell'11/12).
const COSTO_DI_UN_POSTO: u64 = 4096;

/// Quante volte lo stesso nome può stare nella stessa cartella: «a.txt», «a (2).txt»… fino a
/// «a (100).txt». Le voci dopo si saltano.
const MASSIMO_DOPPIONI: u32 = 100;

/// Di quanti nomi doppi o rinominati ci si ricorda: un archivio fatto apposta ne ha centomila.
const NOMI_RICORDATI: usize = 10_000;

/// Il percorso più lungo che si prova a scrivere, in byte: sopra, il telefono lo rifiuta
/// (`PATH_MAX` è 4096) e l'errore fermerebbe tutta l'estrazione invece di saltare una voce.
const PERCORSO_MASSIMO: usize = 4000;

/// Dove si scrivono le voci di un archivio: la cartella a metà, col conto dei byte e dei posti.
struct Uscita<'u, 'a> {
    radice: &'u Path,
    conto: &'u Conto<'a>,
    spia: &'u dyn Fn(u64),
    /// Quante cartelle si possono creare: quante le voci di un archivio.
    massimo_cartelle: u64,
    voci: u64,
    file: u64,
    cartelle: u64,
    /// L'ultima cartella che c'è di sicuro: le voci di una cartella arrivano di solito in fila,
    /// e così non la si ricontrolla pezzo per pezzo a ogni voce.
    ultima_cartella: Option<PathBuf>,
    /// Per i nomi che nell'archivio ci sono più volte nella stessa cartella (in minuscolo: la
    /// memoria del telefono non distingue le maiuscole), il prossimo numero da provare.
    doppioni: HashMap<PathBuf, u32>,
    /// I file usciti con un altro nome: dal percorso che avrebbero avuto al nome che hanno. Serve
    /// alla loro prova del timestamp, che deve prendere lo stesso nome (regola 2).
    rinominati: HashMap<PathBuf, String>,
    saltate: Vec<(String, Saltata)>,
    saltate_in_piu: u64,
}

impl<'u, 'a> Uscita<'u, 'a> {
    fn nuova(radice: &'u Path, conto: &'u Conto<'a>, spia: &'u dyn Fn(u64), massimo_cartelle: u64) -> Self {
        Uscita {
            radice,
            conto,
            spia,
            massimo_cartelle,
            voci: 0,
            file: 0,
            cartelle: 0,
            ultima_cartella: None,
            doppioni: HashMap::new(),
            rinominati: HashMap::new(),
            saltate: Vec::new(),
            saltate_in_piu: 0,
        }
    }

    /// Una voce è passata, estratta o saltata.
    fn voce_fatta(&mut self) {
        self.voci += 1;
        self.conto.av().voce_fatta();
        (self.spia)(self.voci);
    }

    /// Una voce che non si estrae: le prime si ricordano col nome (accorciato), le altre si
    /// contano.
    fn salta(&mut self, nome: &str, perche: Saltata) {
        if self.saltate.len() < MASSIMO_SALTATE {
            self.saltate.push((nome.chars().take(255).collect(), perche));
        } else {
            self.saltate_in_piu += 1;
        }
    }

    /// Il percorso sicuro di una voce dentro la cartella a metà, se si può scrivere.
    fn sicuro(&self, nome: &str) -> Option<PathBuf> {
        nome_sicuro(nome).filter(|sicuro| self.radice.as_os_str().len() + 1 + sicuro.as_os_str().len() <= PERCORSO_MASSIMO)
    }

    /// Crea le cartelle di `relativa` che mancano, una alla volta, contandole: ognuna occupa un
    /// posto sul disco e ha il suo tetto. Falso se al posto di una cartella c'è un file
    /// dell'archivio: la voce si salta.
    fn crea_le_cartelle(&mut self, relativa: &Path) -> Result<bool, ErroreArchivio> {
        if relativa.as_os_str().is_empty() {
            return Ok(true);
        }
        let intera = self.radice.join(relativa);
        if self.ultima_cartella.as_deref() == Some(intera.as_path()) {
            return Ok(true);
        }
        let mut qui = self.radice.to_path_buf();
        for parte in relativa.components() {
            qui.push(parte);
            match fs::create_dir(&qui) {
                Ok(()) => {
                    self.cartelle += 1;
                    if self.cartelle > self.massimo_cartelle {
                        return Err(ErroreArchivio::TroppeVoci);
                    }
                    self.conto.aggiungi(COSTO_DI_UN_POSTO)?;
                }
                // C'è già: una cartella fatta prima, o un file dell'archivio al suo posto.
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    if !fs::symlink_metadata(&qui).is_ok_and(|meta| meta.is_dir()) {
                        return Ok(false);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotADirectory => return Ok(false),
                Err(e) => return Err(e.into()),
            }
        }
        self.ultima_cartella = Some(intera);
        Ok(true)
    }

    fn cartella(&mut self, nome: &str) -> Result<(), ErroreArchivio> {
        let Some(sicuro) = self.sicuro(nome) else {
            self.salta(nome, Saltata::NomePericoloso);
            return Ok(());
        };
        if !self.crea_le_cartelle(&sicuro)? {
            self.salta(nome, Saltata::NomePericoloso);
        }
        Ok(())
    }

    /// Scrive un file dai byte `dati` della sua voce. `cifrata`: se non si legge, è la password.
    fn file(&mut self, nome: &str, dati: &mut dyn Read, modificato: Option<SystemTime>, cifrata: bool) -> Result<(), ErroreArchivio> {
        let Some(sicuro) = self.sicuro(nome) else {
            self.salta(nome, Saltata::NomePericoloso);
            return Ok(());
        };
        let (Some(relativa), Some(ultimo)) = (sicuro.parent(), sicuro.file_name().and_then(|n| n.to_str())) else {
            self.salta(nome, Saltata::NomePericoloso);
            return Ok(());
        };
        // Al posto di una cartella di questo percorso c'è già un file dell'archivio.
        if !self.crea_le_cartelle(relativa)? {
            self.salta(nome, Saltata::NomePericoloso);
            return Ok(());
        }
        let cartella = self.radice.join(relativa);
        let ultimo = self.col_nome_del_suo_file(&cartella, ultimo);
        let Some(scritto) = self.crea_senza_sostituire(&cartella, &ultimo)? else {
            self.salta(nome, Saltata::Doppione);
            return Ok(());
        };
        self.conto.aggiungi(COSTO_DI_UN_POSTO)?;
        self.conto.av().voce(&ultimo);
        copia_a_pezzi(dati, &scritto, self.conto.av(), u64::MAX).map_err(|errore| errore_di_copia(errore, self.conto, cifrata))?;
        if let Some(quando) = modificato {
            let _ = scritto.set_modified(quando);
        }
        self.file += 1;
        Ok(())
    }

    /// Il nome da dare a una voce: se è la prova del timestamp («x.pdf.ots») di un file che in
    /// questa cartella è uscito con un altro nome («x (2).pdf»), la prova prende lo stesso
    /// («x (2).pdf.ots»); altrimenti il suo.
    fn col_nome_del_suo_file(&self, cartella: &Path, nome: &str) -> String {
        let del_file = nome.len().checked_sub(4).filter(|taglio| nome.is_char_boundary(*taglio) && nome[*taglio..].eq_ignore_ascii_case(".ots"));
        match del_file.and_then(|taglio| self.rinominati.get(&cartella.join(&nome[..taglio])).map(|nuovo| format!("{nuovo}{}", &nome[taglio..]))) {
            Some(della_prova) => della_prova,
            None => nome.to_owned(),
        }
    }

    /// Crea il file `nome` in `cartella` solo se non c'è; se c'è (lo stesso nome due volte
    /// nell'archivio, o due nomi che una memoria che non distingue le maiuscole vede uguali) col
    /// numero: «a (2).txt». Mai sopra un file che esiste. Ogni doppione riparte dal numero dopo
    /// l'ultimo dato, non da «(2)»: centomila voci omonime non fanno un lavoro che cresce col
    /// quadrato. `None` oltre [`MASSIMO_DOPPIONI`]: la voce si salta.
    fn crea_senza_sostituire(&mut self, cartella: &Path, nome: &str) -> Result<Option<File>, ErroreArchivio> {
        let occupato = |e: &io::Error| matches!(e.kind(), io::ErrorKind::AlreadyExists | io::ErrorKind::IsADirectory);
        let chiave = cartella.join(nome.to_lowercase());
        let mut numero = match self.doppioni.get(&chiave) {
            Some(prossimo) => *prossimo,
            None => match File::create_new(cartella.join(nome)) {
                Ok(file) => return Ok(Some(file)),
                Err(e) if occupato(&e) => 2,
                Err(e) => return Err(e.into()),
            },
        };
        while numero <= MASSIMO_DOPPIONI {
            let numerato = nome_numerato(nome, false, numero);
            numero += 1;
            match File::create_new(cartella.join(&numerato)) {
                Ok(file) => {
                    self.ricorda_il_doppione(chiave, numero);
                    if self.rinominati.len() < NOMI_RICORDATI {
                        self.rinominati.insert(cartella.join(nome), numerato);
                    }
                    return Ok(Some(file));
                }
                Err(e) if occupato(&e) => {}
                Err(e) => return Err(e.into()),
            }
        }
        self.ricorda_il_doppione(chiave, numero);
        Ok(None)
    }

    fn ricorda_il_doppione(&mut self, chiave: PathBuf, prossimo: u32) {
        if self.doppioni.len() < NOMI_RICORDATI || self.doppioni.contains_key(&chiave) {
            self.doppioni.insert(chiave, prossimo);
        }
    }
}

/// L'errore di una copia dall'archivio al disco, detto coi nostri. Una lettura non riuscita: se
/// l'ha fermata il conto, il suo motivo; se la voce è cifrata, la password (lo zip vecchio lascia
/// passare una password sbagliata su 256, e allora non torna il CRC); altrimenti è rovinato.
fn errore_di_copia(errore: ErroreCopia, conto: &Conto, cifrata: bool) -> ErroreArchivio {
    match errore {
        ErroreCopia::Annullata => ErroreArchivio::Annullato,
        ErroreCopia::OltreIlTetto => ErroreArchivio::TroppoGrande,
        ErroreCopia::Scrittura(e) => e.into(),
        ErroreCopia::Lettura(_) => conto.motivo(if cifrata { ErroreArchivio::PasswordSbagliata } else { ErroreArchivio::Rovinato }),
    }
}

fn estrai_zip(
    archivio: &Path,
    password: Option<&[u8]>,
    tetti: &TettiArchivi,
    liberi: Option<u64>,
    uscita: &mut Uscita,
) -> Result<(), ErroreArchivio> {
    let mut zip = apri_zip(archivio, tetti, uscita.conto.av())?;
    // Quanto pesa estratto lo dice la directory: basta per fermarsi prima di scrivere e per la
    // barra dell'avanzamento. Non ci si fida: mentre si estrae contano i byte veri.
    let dichiarati = (0..zip.len()).filter_map(|i| zip.by_index_data(i).ok()).map(|voce| voce.size()).fold(0u64, u64::saturating_add);
    // Coi posti che le voci occupano, cartelle e file vuoti compresi.
    let previsti = dichiarati.saturating_add((zip.len() as u64).saturating_mul(COSTO_DI_UN_POSTO));
    if let Some(errore) = uscita.conto.limiti().superato(previsti) {
        return Err(errore);
    }
    if liberi.is_some_and(|liberi| !ci_sta(liberi, previsti)) {
        return Err(ErroreArchivio::SpazioFinito);
    }
    let av = uscita.conto.av();
    av.totali(zip.len() as u64, dichiarati);
    for i in 0..zip.len() {
        if av.annullato() {
            return Err(ErroreArchivio::Annullato);
        }
        let aperta = match password {
            Some(password) => zip.by_index_decrypt(i, password),
            None => zip.by_index(i),
        };
        let mut voce = aperta.map_err(errore_della_voce_zip)?;
        let nome = voce.name().map(|n| n.into_owned()).unwrap_or_else(|_| String::from_utf8_lossy(voce.name_raw()).into_owned());
        if voce.is_symlink() {
            uscita.salta(&nome, Saltata::Collegamento);
        } else if voce.is_dir() {
            uscita.cartella(&nome)?;
        } else {
            let (modificato, cifrata) = (data_della_voce_zip(&voce), voce.encrypted());
            uscita.file(&nome, &mut uscita.conto.sorveglia(&mut voce), modificato, cifrata)?;
        }
        uscita.voce_fatta();
    }
    Ok(())
}

/// Quando è stata modificata una voce di uno zip: i secondi UTC del campo in più che scrivono
/// Info-ZIP e 7-Zip, se c'è; altrimenti la data e l'ora locali di ogni zip.
fn data_della_voce_zip<R: Read>(voce: &zip::read::ZipFile<'_, R>) -> Option<SystemTime> {
    let estesa = voce.extra_data_fields().find_map(|campo| match campo {
        zip::ExtraField::ExtendedTimestamp(tempi) => tempi.mod_time(),
        _ => None,
    });
    match estesa {
        Some(secondi) => UNIX_EPOCH.checked_add(Duration::from_secs(u64::from(secondi))),
        None => {
            let data = voce.last_modified()?;
            da_locale((
                i32::from(data.year()),
                u32::from(data.month()),
                u32::from(data.day()),
                u32::from(data.hour()),
                u32::from(data.minute()),
                u32::from(data.second()),
            ))
        }
    }
}

fn estrai_tar(archivio: &Path, compresso: bool, tetti: &TettiArchivi, uscita: &mut Uscita) -> Result<(), ErroreArchivio> {
    let file = BufReader::new(File::open(archivio)?);
    let flusso: Box<dyn Read> = if compresso { Box::new(flate2::bufread::MultiGzDecoder::new(file)) } else { Box::new(file) };
    let conto = uscita.conto;
    per_ogni_voce_tar(conto.sorveglia(flusso), tetti.voci, |voce, dati| {
        match voce.genere {
            // Un nome più lungo di un percorso del telefono arriva tagliato: non si scrive.
            GenereTar::Cartella | GenereTar::File if voce.tagliato => uscita.salta(voce.nome, Saltata::NomePericoloso),
            GenereTar::Cartella => uscita.cartella(voce.nome)?,
            GenereTar::File => uscita.file(voce.nome, dati, voce.modificato, false)?,
            GenereTar::Collegamento => uscita.salta(voce.nome, Saltata::Collegamento),
            GenereTar::Speciale => uscita.salta(voce.nome, Saltata::Speciale),
        }
        uscita.voce_fatta();
        Ok(())
    })
    .map_err(|errore| conto.motivo(errore))
}

/// Un `.gz` è un file solo: si decomprime in un file a metà e alla fine gli si dà il suo nome,
/// libero, senza sostituire niente.
fn estrai_gz(archivio: &Path, dove: &Path, conto: &Conto) -> Result<Estratto, ErroreArchivio> {
    let mut gz = flate2::bufread::MultiGzDecoder::new(BufReader::new(File::open(archivio)?));
    let intestazione = gz.header();
    let nome = nome_del_gz(archivio, intestazione.and_then(|i| i.filename()));
    let modificato = intestazione.and_then(|i| i.mtime_as_datetime());
    // Un pezzo solo, pulito; se dal nome non resta niente, un nome qualsiasi.
    let nome = nome_sicuro(&nome).and_then(|n| n.file_name().and_then(|u| u.to_str()).map(str::to_owned)).unwrap_or_else(|| "estratto".to_owned());
    conto.av().totali(1, 0);
    conto.av().voce(&nome);
    let a_meta = dove.join(nome_parziale());
    let scritto = File::create_new(&a_meta)?;
    let guardia = AMeta::nuova(&a_meta);
    copia_a_pezzi(conto.sorveglia(&mut gz), &scritto, conto.av(), u64::MAX).map_err(|errore| errore_di_copia(errore, conto, false))?;
    if let Some(quando) = modificato {
        let _ = scritto.set_modified(quando);
    }
    for _ in 0..TENTATIVI {
        let arrivo = nome_libero_esatto(dove, &nome, false, false);
        match sposta_senza_sostituire(&a_meta, &arrivo) {
            Ok(()) => {
                guardia.finita();
                conto.av().voce_fatta();
                return Ok(Estratto { dove: arrivo, file: 1, saltate: Vec::new(), saltate_in_piu: 0 });
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(ErroreArchivio::Io(io::ErrorKind::AlreadyExists))
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::archivi::date::da_locale;
    use crate::archivi::prova::{gz_di, intestazione_tar, tar_con, zip_coi_nomi, zip_con};
    use crate::archivi::{TETTI_ARCHIVI, elenca};
    use crate::prova::{albero, cartella_di_prova, scrivi};
    use std::io::Write;
    use zip::unstable::write::FileOptionsExt;

    fn tanto(_: &Path) -> io::Result<u64> {
        Ok(u64::MAX)
    }

    /// Una prova: la cartella `zona`, dove si estrae, dentro una cartella che deve restare vuota
    /// (una voce che esce dalla zona finirebbe lì).
    fn zona(nome: &str) -> PathBuf {
        let zona = cartella_di_prova(nome).join("zona");
        fs::create_dir_all(&zona).unwrap();
        zona
    }

    fn estrai_qui(archivio: &Path) -> Result<Estratto, ErroreArchivio> {
        estrai(archivio, archivio.parent().unwrap(), None, &TETTI_ARCHIVI, &tanto, &Avanzamento::nuovo())
    }

    /// Un tar con una cartella, due file e una sottocartella.
    fn tar_dei_referti() -> Vec<u8> {
        let mut t = tar::Builder::new(Vec::new());
        t.append(&intestazione_tar("Referti/", 0, tar::EntryType::Directory), &b""[..]).unwrap();
        t.append(&intestazione_tar("Referti/esame.pdf", 5, tar::EntryType::Regular), &b"esame"[..]).unwrap();
        t.append(&intestazione_tar("Referti/2026/lastra.jpg", 6, tar::EntryType::Regular), &b"lastra"[..]).unwrap();
        t.append(&intestazione_tar("vuota/", 0, tar::EntryType::Directory), &b""[..]).unwrap();
        t.into_inner().unwrap()
    }

    const REFERTI: [&str; 5] = ["Referti/", "Referti/2026/", "Referti/2026/lastra.jpg", "Referti/esame.pdf", "vuota/"];

    #[test]
    fn estrae_in_una_cartella_nuova_col_nome_dell_archivio() {
        let zona = zona("archivi-estrai-zip");
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opzioni = zip::write::SimpleFileOptions::default();
        z.add_directory("Referti/", opzioni).unwrap();
        z.start_file("Referti/esame.pdf", opzioni).unwrap();
        z.write_all(b"esame").unwrap();
        z.start_file("Referti/2026/lastra.jpg", opzioni).unwrap();
        z.write_all(b"lastra").unwrap();
        z.add_directory("vuota/", opzioni).unwrap();
        let archivio = scrivi(&zona.join("Analisi di maggio.zip"), &z.finish().unwrap().into_inner());
        let estratto = estrai_qui(&archivio).unwrap();
        assert_eq!(estratto, Estratto { dove: zona.join("Analisi di maggio"), file: 2, saltate: Vec::new(), saltate_in_piu: 0 });
        assert_eq!(albero(&estratto.dove), REFERTI);
        assert_eq!(fs::read(estratto.dove.join("Referti/2026/lastra.jpg")).unwrap(), b"lastra");
        assert_eq!(albero(&zona).len(), 2 + REFERTI.len(), "la cartella nuova e l'archivio, che resta: niente a metà");
        assert!(archivio.exists());
    }

    #[test]
    fn la_cartella_che_c_e_gia_non_si_tocca() {
        let zona = zona("archivi-estrai-c-e-gia");
        let archivio = scrivi(&zona.join("Referti.zip"), &zip_con(&[("esame.pdf", b"nuovo")]));
        scrivi(&zona.join("Referti/esame.pdf"), b"vecchio");
        assert_eq!(estrai_qui(&archivio).unwrap().dove, zona.join("Referti (2)"));
        assert_eq!(fs::read(zona.join("Referti/esame.pdf")).unwrap(), b"vecchio");
        assert_eq!(fs::read(zona.join("Referti (2)/esame.pdf")).unwrap(), b"nuovo");
        assert_eq!(estrai_qui(&archivio).unwrap().dove, zona.join("Referti (3)"));
        // Anche quando il nome è preso da un file, o l'archivio non ha estensione.
        let senza = scrivi(&zona.join("archivio"), &zip_con(&[("a.txt", b"a")]));
        assert_eq!(estrai_qui(&senza).unwrap().dove, zona.join("archivio (2)"));
        let tgz = scrivi(&zona.join("copia.tar.gz"), &gz_di(&tar_dei_referti(), None));
        assert_eq!(estrai_qui(&tgz).unwrap().dove, zona.join("copia"));
    }

    const CATTIVI: [&str; 6] = ["../fuori.txt", "/assoluto.txt", "a/../../fuori.txt", "..\\fuori.txt", "C:\\fuori.txt", "dentro/../../../fuori.txt"];

    #[test]
    fn zip_slip_si_salta_e_si_dice() {
        let zona = zona("archivi-estrai-zip-slip");
        let mut voci: Vec<(&str, &[u8])> = vec![("buono.txt", b"buono")];
        voci.extend(CATTIVI.iter().map(|nome| (*nome, &b"cattivo"[..])));
        voci.push(("cartella/buono.txt", b"buono anche lui"));
        for (nome, archivio) in [("a.zip", zip_coi_nomi(&voci)), ("b.tar", tar_con(&voci)), ("c.tar.gz", gz_di(&tar_con(&voci), None))] {
            let archivio = scrivi(&zona.join(nome), &archivio);
            assert_eq!(elenca(&archivio, &TETTI_ARCHIVI, &Avanzamento::nuovo()).unwrap().len(), voci.len(), "{nome}: i nomi cattivi ci sono davvero");
            let estratto = estrai_qui(&archivio).unwrap();
            assert_eq!(albero(&estratto.dove), ["buono.txt", "cartella/", "cartella/buono.txt"], "{nome}");
            assert_eq!(estratto.file, 2, "{nome}");
            let saltate: Vec<(&str, Saltata)> = estratto.saltate.iter().map(|(n, s)| (n.as_str(), *s)).collect();
            assert_eq!(saltate, CATTIVI.map(|nome| (nome, Saltata::NomePericoloso)), "{nome}");
        }
        let fuori: Vec<String> = albero(zona.parent().unwrap()).into_iter().filter(|v| !v.starts_with("zona/")).collect();
        assert_eq!(fuori, [""; 0], "niente è uscito dalla zona");
        assert!(!Path::new("/assoluto.txt").exists());
    }

    #[test]
    fn i_collegamenti_non_si_creano() {
        let zona = zona("archivi-estrai-collegamenti");
        let bersaglio = zona.parent().unwrap().join("bersaglio");
        fs::create_dir_all(&bersaglio).unwrap();
        // Il trucco: prima un collegamento verso fuori, poi un file «dentro» il collegamento.
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opzioni = zip::write::SimpleFileOptions::default();
        z.add_symlink("porta", bersaglio.to_str().unwrap(), opzioni).unwrap();
        z.start_file("porta/piantato.txt", opzioni).unwrap();
        z.write_all(b"piantato").unwrap();
        let zip = z.finish().unwrap().into_inner();
        let mut t = tar::Builder::new(Vec::new());
        for tipo in [tar::EntryType::Symlink, tar::EntryType::Link] {
            let mut h = intestazione_tar(if tipo == tar::EntryType::Symlink { "porta" } else { "porta-vera" }, 0, tipo);
            // Dalla cartella dell'estrazione, due livelli su: accanto alla zona.
            h.set_link_name("../../bersaglio").unwrap();
            h.set_cksum();
            t.append(&h, &b""[..]).unwrap();
        }
        t.append(&intestazione_tar("coda", 0, tar::EntryType::Fifo), &b""[..]).unwrap();
        t.append(&intestazione_tar("porta/piantato.txt", 8, tar::EntryType::Regular), &b"piantato"[..]).unwrap();
        let tar = t.into_inner().unwrap();

        let estratto = estrai_qui(&scrivi(&zona.join("a.zip"), &zip)).unwrap();
        assert_eq!(estratto.saltate, [("porta".to_owned(), Saltata::Collegamento)]);
        assert_eq!(albero(&estratto.dove), ["porta/", "porta/piantato.txt"], "«porta» è una cartella vera, dentro la zona");
        let estratto = estrai_qui(&scrivi(&zona.join("b.tar"), &tar)).unwrap();
        assert_eq!(
            estratto.saltate,
            [("porta".to_owned(), Saltata::Collegamento), ("porta-vera".to_owned(), Saltata::Collegamento), ("coda".to_owned(), Saltata::Speciale)]
        );
        assert_eq!(albero(&estratto.dove), ["porta/", "porta/piantato.txt"]);
        assert!(fs::symlink_metadata(estratto.dove.join("porta")).unwrap().is_dir());
        assert_eq!(albero(&bersaglio), [""; 0], "fuori non è arrivato niente");
    }

    /// Un tar.gz di pochi KB con dentro `mega` MB di zeri e un file dopo.
    fn bomba(mega: u64) -> Vec<u8> {
        let mut t = tar::Builder::new(Vec::new());
        t.append(&intestazione_tar("zeri.bin", mega << 20, tar::EntryType::Regular), std::io::repeat(0).take(mega << 20)).unwrap();
        t.append(&intestazione_tar("dopo.txt", 1, tar::EntryType::Regular), &b"x"[..]).unwrap();
        gz_di(&t.into_inner().unwrap(), None)
    }

    #[test]
    fn una_bomba_si_ferma_al_tetto() {
        let zona = zona("archivi-estrai-bomba");
        let av = Avanzamento::nuovo();
        let stretti = TettiArchivi { totale: 10 << 20, ..TETTI_ARCHIVI };
        let targz = scrivi(&zona.join("zeri.tar.gz"), &bomba(50));
        assert_eq!(estrai(&targz, &zona, None, &stretti, &tanto, &av), Err(ErroreArchivio::TroppoGrande));
        // Lo zip dice quanto pesa estratto: si ferma prima di scrivere.
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file("zeri.bin", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::copy(&mut std::io::repeat(0).take(50 << 20), &mut z).unwrap();
        let zip = scrivi(&zona.join("zeri.zip"), &z.finish().unwrap().into_inner());
        assert_eq!(estrai(&zip, &zona, None, &stretti, &tanto, &av), Err(ErroreArchivio::TroppoGrande));
        // Un gzip solo.
        let gz = scrivi(&zona.join("zeri.bin.gz"), &gz_di(&vec![0u8; 50 << 20], None));
        assert_eq!(estrai(&gz, &zona, None, &stretti, &tanto, &av), Err(ErroreArchivio::TroppoGrande));
        assert_eq!(albero(&zona), ["zeri.bin.gz", "zeri.tar.gz", "zeri.zip"], "niente a metà");
        // Sotto il tetto si estrae.
        let larghi = TettiArchivi { totale: 60 << 20, ..TETTI_ARCHIVI };
        assert_eq!(estrai(&targz, &zona, None, &larghi, &tanto, &av).unwrap().file, 2);
    }

    #[test]
    fn un_rapporto_sospetto_si_ferma() {
        let zona = zona("archivi-estrai-sospetto");
        let av = Avanzamento::nuovo();
        let sospettosi = TettiArchivi { rapporto: 100, rapporto_da: 1 << 20, ..TETTI_ARCHIVI };
        for (nome, archivio) in [("zeri.tar.gz", bomba(30)), ("zeri.bin.gz", gz_di(&vec![0u8; 30 << 20], None))] {
            let archivio = scrivi(&zona.join(nome), &archivio);
            assert_eq!(estrai(&archivio, &zona, None, &sospettosi, &tanto, &av), Err(ErroreArchivio::Sospetto), "{nome}");
        }
        assert_eq!(albero(&zona), ["zeri.bin.gz", "zeri.tar.gz"]);
        // Un file piccolo tutto di zeri è normale: sotto la soglia il rapporto non conta.
        let piccolo = scrivi(&zona.join("piccolo.gz"), &gz_di(&vec![0u8; 500_000], None));
        assert_eq!(estrai(&piccolo, &zona, None, &sospettosi, &tanto, &av).unwrap().file, 1);
    }

    #[test]
    fn lo_spazio_che_non_basta_ferma_prima() {
        let zona = zona("archivi-estrai-spazio");
        let av = Avanzamento::nuovo();
        const MB: u64 = 1 << 20;
        let zip = scrivi(&zona.join("a.zip"), &zip_con(&[("a.bin", &vec![7u8; 3 << 20])]));
        let targz = scrivi(&zona.join("b.tar.gz"), &gz_di(&tar_con(&[("a.bin", &vec![7u8; 3 << 20])]), None));
        // 202 MB liberi: tolto il margine ne restano 2, il file ne vuole 3.
        let poco = |_: &Path| Ok(202 * MB);
        for archivio in [&zip, &targz] {
            assert_eq!(estrai(archivio, &zona, None, &TETTI_ARCHIVI, &poco, &av), Err(ErroreArchivio::SpazioFinito), "{}", archivio.display());
        }
        assert_eq!(albero(&zona), ["a.zip", "b.tar.gz"]);
        let abbastanza = |_: &Path| Ok(204 * MB);
        assert_eq!(estrai(&zip, &zona, None, &TETTI_ARCHIVI, &abbastanza, &av).unwrap().file, 1);
        // Se lo spazio non si riesce a sapere si prova lo stesso.
        let non_si_sa = |_: &Path| Err(io::Error::other("non si sa"));
        assert_eq!(estrai(&targz, &zona, None, &TETTI_ARCHIVI, &non_si_sa, &av).unwrap().file, 1);
    }

    #[test]
    fn annullata_non_lascia_niente() {
        let zona = zona("archivi-estrai-annullata");
        let nomi: Vec<String> = (0..20).map(|i| format!("cartella/{i}.txt")).collect();
        let voci: Vec<(&str, &[u8])> = nomi.iter().map(|n| (n.as_str(), &b"contenuto"[..])).collect();
        let archivi = [
            scrivi(&zona.join("a.zip"), &zip_con(&voci)),
            scrivi(&zona.join("b.tar.gz"), &gz_di(&tar_con(&voci), None)),
            scrivi(&zona.join("c.gz"), &gz_di(b"x", None)),
        ];
        for archivio in &archivi {
            // Prima di cominciare.
            let av = Avanzamento::nuovo();
            av.annulla();
            assert_eq!(estrai(archivio, &zona, None, &TETTI_ARCHIVI, &tanto, &av), Err(ErroreArchivio::Annullato), "{}", archivio.display());
            assert_eq!(albero(&zona), ["a.zip", "b.tar.gz", "c.gz"]);
        }
        for archivio in &archivi[..2] {
            // A metà: dopo la settima voce.
            let av = Avanzamento::nuovo();
            let spia = |fatte: u64| {
                if fatte == 7 {
                    av.annulla();
                }
            };
            assert_eq!(
                estrai_con(archivio, &zona, None, &TETTI_ARCHIVI, &tanto, &av, &spia),
                Err(ErroreArchivio::Annullato),
                "{}",
                archivio.display()
            );
            assert_eq!(albero(&zona), ["a.zip", "b.tar.gz", "c.gz"], "le sette voci già estratte sono state tolte");
        }
    }

    #[test]
    fn una_voce_rovinata_a_meta_non_lascia_niente() {
        let zona = zona("archivi-estrai-rovinata");
        // Uno zip senza compressione: un byte cambiato nel secondo file non torna più col suo CRC.
        let mut zip = zip_coi_nomi(&[("primo.txt", b"il primo file"), ("secondo.txt", b"il secondo file")]);
        let posto = zip.windows(15).position(|w| w == b"il secondo file").unwrap();
        zip[posto + 3] ^= 0xFF;
        assert_eq!(estrai_qui(&scrivi(&zona.join("a.zip"), &zip)), Err(ErroreArchivio::Rovinato));
        // Un tar.gz tagliato a metà: il primo file c'è tutto, il secondo no.
        let targz = gz_di(&tar_con(&[("primo.bin", &[1u8; 4000]), ("secondo.bin", &vec![2u8; 400_000])]), None);
        let tar = tar_con(&[("primo.bin", &[1u8; 4000]), ("secondo.bin", &vec![2u8; 400_000])]);
        assert_eq!(estrai_qui(&scrivi(&zona.join("b.tar.gz"), &targz[..targz.len() - 20])), Err(ErroreArchivio::Rovinato));
        assert_eq!(estrai_qui(&scrivi(&zona.join("c.tar"), &tar[..tar.len() / 2])), Err(ErroreArchivio::Rovinato));
        let gz = gz_di(&vec![3u8; 400_000], None);
        assert_eq!(estrai_qui(&scrivi(&zona.join("d.bin.gz"), &gz[..gz.len() - 4])), Err(ErroreArchivio::Rovinato));
        assert_eq!(albero(&zona), ["a.zip", "b.tar.gz", "c.tar", "d.bin.gz"], "niente a metà");
    }

    #[test]
    fn uno_zip_cifrato_chiede_la_password() {
        let zona = zona("archivi-estrai-password");
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opzioni = zip::write::SimpleFileOptions::default();
        z.start_file("in chiaro.txt", opzioni).unwrap();
        z.write_all(b"in chiaro").unwrap();
        z.start_file("segreto.txt", opzioni.with_deprecated_encryption(b"apriti sesamo").unwrap()).unwrap();
        z.write_all(b"il segreto").unwrap();
        let archivio = scrivi(&zona.join("a.zip"), &z.finish().unwrap().into_inner());
        let av = Avanzamento::nuovo();
        assert_eq!(estrai(&archivio, &zona, None, &TETTI_ARCHIVI, &tanto, &av), Err(ErroreArchivio::Cifrato));
        assert_eq!(albero(&zona), ["a.zip"], "il file in chiaro estratto prima di accorgersene è stato tolto");
        // La password sbagliata si dice, qualunque sia (una su 256 passa il primo controllo dello
        // zip vecchio, e allora la ferma il CRC).
        for sbagliata in ["sesamo", "apriti sesamo ", "", "1", "2", "3", "4", "5"] {
            assert_eq!(
                estrai(&archivio, &zona, Some(sbagliata.as_bytes()), &TETTI_ARCHIVI, &tanto, &av),
                Err(ErroreArchivio::PasswordSbagliata),
                "{sbagliata:?}"
            );
        }
        assert_eq!(albero(&zona), ["a.zip"]);
        let estratto = estrai(&archivio, &zona, Some(b"apriti sesamo"), &TETTI_ARCHIVI, &tanto, &av).unwrap();
        assert_eq!(fs::read(estratto.dove.join("segreto.txt")).unwrap(), b"il segreto");
        assert_eq!(fs::read(estratto.dove.join("in chiaro.txt")).unwrap(), b"in chiaro");
        // Una password data a un archivio che non ne ha non fa danni.
        let libero = scrivi(&zona.join("libero.zip"), &zip_con(&[("a.txt", b"a")]));
        assert_eq!(estrai(&libero, &zona, Some(b"inutile"), &TETTI_ARCHIVI, &tanto, &av).unwrap().file, 1);
    }

    #[test]
    fn un_gz_diventa_il_file_senza_gz() {
        let zona = zona("archivi-estrai-gz");
        let archivio = scrivi(&zona.join("referto.pdf.gz"), &gz_di(b"%PDF il referto", Some("altro-nome.pdf")));
        let estratto = estrai_qui(&archivio).unwrap();
        assert_eq!(estratto, Estratto { dove: zona.join("referto.pdf"), file: 1, saltate: Vec::new(), saltate_in_piu: 0 });
        assert_eq!(fs::read(zona.join("referto.pdf")).unwrap(), b"%PDF il referto");
        // Il nome è preso: il numero, non la sostituzione.
        assert_eq!(estrai_qui(&archivio).unwrap().dove, zona.join("referto (2).pdf"));
        // Senza «.gz» nel nome vale quello scritto dentro, ma mai fuori dalla cartella.
        let scaricato = scrivi(&zona.join("scaricato"), &gz_di(b"x", Some("../../../fuori.txt")));
        assert_eq!(estrai_qui(&scaricato).unwrap().dove, zona.join("fuori.txt"));
        assert_eq!(albero(&zona), ["fuori.txt", "referto (2).pdf", "referto.pdf", "referto.pdf.gz", "scaricato"]);
        // Due gzip in fila: un file solo, con tutti e due i pezzi.
        let doppio = scrivi(&zona.join("doppio.txt.gz"), &[gz_di(b"prima ", None), gz_di(b"e dopo", None)].concat());
        assert_eq!(fs::read(estrai_qui(&doppio).unwrap().dove).unwrap(), b"prima e dopo");
    }

    #[test]
    fn un_tar_gz_con_le_sottocartelle() {
        let zona = zona("archivi-estrai-tar-gz");
        for (nome, byte) in [("a.tar", tar_dei_referti()), ("b.tar.gz", gz_di(&tar_dei_referti(), None)), ("c.tgz", gz_di(&tar_dei_referti(), None))]
        {
            let estratto = estrai_qui(&scrivi(&zona.join(nome), &byte)).unwrap();
            assert_eq!(estratto.dove, zona.join(&nome[..1]));
            assert_eq!((estratto.file, estratto.saltate.len()), (2, 0), "{nome}");
            assert_eq!(albero(&estratto.dove), REFERTI, "{nome}");
            assert_eq!(fs::read(estratto.dove.join("Referti/esame.pdf")).unwrap(), b"esame");
        }
    }

    #[test]
    fn le_date_dei_file_vengono_dall_archivio() {
        let zona = zona("archivi-estrai-date");
        let modificato = |file: &Path| fs::metadata(file).unwrap().modified().unwrap();
        // Il tar scrive i secondi UTC (qui 1.700.000.000, da `intestazione_tar`).
        let estratto = estrai_qui(&scrivi(&zona.join("a.tar"), &tar_con(&[("a.txt", b"a")]))).unwrap();
        assert_eq!(modificato(&estratto.dove.join("a.txt")), UNIX_EPOCH + Duration::from_secs(1_700_000_000));
        // Lo zip scrive data e ora locali.
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let data = zip::DateTime::from_date_and_time(2024, 5, 17, 10, 30, 0).unwrap();
        z.start_file("a.txt", zip::write::SimpleFileOptions::default().last_modified_time(data)).unwrap();
        z.write_all(b"a").unwrap();
        let estratto = estrai_qui(&scrivi(&zona.join("b.zip"), &z.finish().unwrap().into_inner())).unwrap();
        assert_eq!(Some(modificato(&estratto.dove.join("a.txt"))), da_locale((2024, 5, 17, 10, 30, 0)));
        // Il gzip può dire i secondi UTC nella sua intestazione.
        let mut gz = flate2::GzBuilder::new().mtime(1_600_000_000).write(Vec::new(), flate2::Compression::default());
        gz.write_all(b"a").unwrap();
        let estratto = estrai_qui(&scrivi(&zona.join("c.txt.gz"), &gz.finish().unwrap())).unwrap();
        assert_eq!(modificato(&estratto.dove), UNIX_EPOCH + Duration::from_secs(1_600_000_000));
    }

    #[test]
    fn nomi_doppi_dentro_l_archivio_non_si_sostituiscono() {
        let zona = zona("archivi-estrai-doppi");
        // In un tar lo stesso nome può stare due volte (chi aggiunge una versione nuova in coda).
        let voci: [(&str, &[u8]); 5] = [
            ("a.txt", b"la prima"),
            ("a.txt", b"la seconda"),
            ("cartella/a.txt", b"x"),
            ("cartella/a.txt", b"y"),
            ("cartella/a.txt/sotto.txt", b"z"),
        ];
        let estratto = estrai_qui(&scrivi(&zona.join("a.tar"), &tar_con(&voci))).unwrap();
        assert_eq!(albero(&estratto.dove), ["a (2).txt", "a.txt", "cartella/", "cartella/a (2).txt", "cartella/a.txt"]);
        assert_eq!(fs::read(estratto.dove.join("a.txt")).unwrap(), b"la prima");
        assert_eq!(fs::read(estratto.dove.join("a (2).txt")).unwrap(), b"la seconda");
        // Un file dove servirebbe una cartella: quella voce si salta, e si dice.
        assert_eq!(estratto.saltate, [("cartella/a.txt/sotto.txt".to_owned(), Saltata::NomePericoloso)]);
        assert_eq!(estratto.file, 4);
    }

    #[test]
    fn l_avanzamento_dice_voci_e_byte() {
        let zona = zona("archivi-estrai-avanzamento");
        let archivio = scrivi(&zona.join("a.zip"), &zip_con(&[("uno.bin", &[1; 10]), ("due.bin", &[2; 20])]));
        let av = Avanzamento::nuovo();
        estrai(&archivio, &zona, None, &TETTI_ARCHIVI, &tanto, &av).unwrap();
        let c = av.conteggi();
        assert_eq!((c.voci_fatte, c.voci_totali, c.byte_fatti, c.byte_totali), (2, 2, 30, 30));
    }

    /// Numeri che sembrano a caso ma sono sempre gli stessi: una prova che fallisce si rifà uguale.
    struct Dadi(u64);

    impl Dadi {
        fn tira(&mut self, facce: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % facce as u64) as usize
        }
    }

    /// Duemila zip, duemila tar.gz, mille tar e mille gz rovinati (da uno a tre byte cambiati in
    /// posti sempre uguali, e uno su otto anche tagliato): guardarli ed estrarli può riuscire o no,
    /// ma non deve mai fare danni. Nessun panico, niente fuori dalla zona, niente a metà.
    #[test]
    fn archivi_rovinati_non_fanno_danni() {
        let zona = zona("archivi-estrai-rovinati");
        let nomi: Vec<String> = (0..6).map(|i| format!("Cartella {}/file numero {i}.txt", i % 2)).collect();
        let testi: Vec<Vec<u8>> = (0..6).map(|i| format!("contenuto del file {i} ").repeat(40 + i * 30).into_bytes()).collect();
        let voci: Vec<(&str, &[u8])> = nomi.iter().zip(&testi).map(|(nome, testo)| (nome.as_str(), testo.as_slice())).collect();
        let tar = tar_con(&voci);
        let buoni = [("zip", zip_con(&voci), 2000), ("tar.gz", gz_di(&tar, None), 2000), ("tar", tar, 1000), ("gz", gz_di(&testi[5], None), 1000)];
        let stretti = TettiArchivi { voci: 1000, totale: 50 << 20, ..TETTI_ARCHIVI };
        let av = Avanzamento::nuovo();
        let mut dadi = Dadi(0x2026_1211_0BAD_F00D);
        let (mut riusciti, mut falliti) = (0u32, 0u32);
        for (estensione, buono, quanti) in &buoni {
            let archivio = zona.join(format!("rovinato.{estensione}"));
            for giro in 0..*quanti {
                let mut byte = buono.clone();
                for _ in 0..=dadi.tira(3) {
                    let posto = dadi.tira(byte.len());
                    byte[posto] = if dadi.tira(4) == 0 { 0xFF } else { byte[posto] ^ (1 << dadi.tira(8)) };
                }
                if dadi.tira(8) == 0 {
                    byte.truncate(dadi.tira(byte.len()));
                }
                fs::write(&archivio, &byte).unwrap();
                let _ = elenca(&archivio, &stretti, &av);
                match estrai(&archivio, &zona, None, &stretti, &tanto, &av) {
                    Ok(estratto) => {
                        riusciti += 1;
                        assert!(estratto.dove.starts_with(&zona), "{estensione} {giro}: {}", estratto.dove.display());
                        if estratto.dove.is_dir() { fs::remove_dir_all(&estratto.dove).unwrap() } else { fs::remove_file(&estratto.dove).unwrap() }
                    }
                    Err(_) => falliti += 1,
                }
                let rimasti = albero(&zona);
                assert_eq!(rimasti, [format!("rovinato.{estensione}")], "{estensione} {giro}: qualcosa è rimasto");
            }
            fs::remove_file(&archivio).unwrap();
        }
        let fuori: Vec<String> = albero(zona.parent().unwrap()).into_iter().filter(|v| !v.starts_with("zona/")).collect();
        assert_eq!(fuori, [""; 0], "niente è uscito dalla zona");
        // La prova prova davvero tutte e due le strade.
        assert!(riusciti > 100 && falliti > 1000, "riusciti {riusciti}, falliti {falliti}");
    }

    #[test]
    fn quello_che_non_si_estrae_si_dice_e_non_lascia_niente() {
        let zona = zona("archivi-estrai-errori");
        let con_firma = |firma: &[u8]| [firma, &[0u8; 600][..]].concat();
        assert_eq!(
            estrai_qui(&scrivi(&zona.join("a.7z"), &con_firma(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]))),
            Err(ErroreArchivio::FormatoNonGestito)
        );
        assert_eq!(estrai_qui(&scrivi(&zona.join("testo.zip"), b"non sono un archivio")), Err(ErroreArchivio::NonValido));
        assert_eq!(estrai_qui(&zona.join("non-c-e.zip")), Err(ErroreArchivio::Io(io::ErrorKind::NotFound)));
        let buono = scrivi(&zona.join("buono.zip"), &zip_con(&[("a.txt", b"a")]));
        let av = Avanzamento::nuovo();
        assert_eq!(estrai(&buono, &zona.join("non-c-e"), None, &TETTI_ARCHIVI, &tanto, &av), Err(ErroreArchivio::Io(io::ErrorKind::NotFound)));
        assert_eq!(estrai(&buono, &zona, None, &TettiArchivi { voci: 0, ..TETTI_ARCHIVI }, &tanto, &av), Err(ErroreArchivio::TroppeVoci));
        assert_eq!(albero(&zona), ["a.7z", "buono.zip", "testo.zip"]);
    }

    /// Revisione dell'11/12, A1: le cartelle non contavano nei tetti. Un tar.gz di mezzo MB fatto
    /// solo di cartelle vuote e profonde ne creava milioni, fino a riempire il telefono (ognuna
    /// occupa un blocco, circa 4 KiB), senza che nessun tetto scattasse: nessun file ha byte.
    #[test]
    fn le_cartelle_vuote_contano_nei_tetti() {
        let zona = zona("archivi-estrai-tante-cartelle");
        // 1.000 voci di 40 livelli: 40.000 cartelle nuove e nessun byte di file. Sul telefono
        // sono 160 MB.
        let profondo = ["a"; 39].join("/");
        let nomi: Vec<String> = (0..1_000).map(|i| format!("{i}/{profondo}/")).collect();
        let mut t = tar::Builder::new(Vec::new());
        for nome in &nomi {
            t.append(&intestazione_tar(nome, 0, tar::EntryType::Directory), &b""[..]).unwrap();
        }
        let tgz = scrivi(&zona.join("cartelle.tar.gz"), &gz_di(&t.into_inner().unwrap(), None));
        // 210 MB liberi: tolto il margine ne restano 10, meno di quanto costano le cartelle.
        let poco = |_: &Path| Ok(210 << 20);
        let esito = estrai(&tgz, &zona, None, &TETTI_ARCHIVI, &poco, &Avanzamento::nuovo());
        assert_eq!(esito, Err(ErroreArchivio::SpazioFinito));
        assert_eq!(albero(&zona), ["cartelle.tar.gz"]);
        // Con tutto lo spazio che si vuole, le cartelle create hanno comunque un tetto: quello
        // delle voci. Qui 20 voci di 10 livelli, 200 cartelle, con un tetto di 100.
        let nomi: Vec<String> = (0..20).map(|i| format!("{i}/{}/", ["b"; 9].join("/"))).collect();
        let mut t = tar::Builder::new(Vec::new());
        for nome in &nomi {
            t.append(&intestazione_tar(nome, 0, tar::EntryType::Directory), &b""[..]).unwrap();
        }
        let tar = scrivi(&zona.join("poche-voci.tar"), &t.into_inner().unwrap());
        let stretti = TettiArchivi { voci: 100, ..TETTI_ARCHIVI };
        assert_eq!(estrai(&tar, &zona, None, &stretti, &tanto, &Avanzamento::nuovo()), Err(ErroreArchivio::TroppeVoci));
        // Anche le cartelle che nascono dal percorso di un file contano.
        let nomi: Vec<String> = (0..20).map(|i| format!("{i}/{}/x.txt", ["c"; 9].join("/"))).collect();
        let voci: Vec<(&str, &[u8])> = nomi.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
        let zip = scrivi(&zona.join("file-profondi.zip"), &zip_con(&voci));
        assert_eq!(estrai(&zip, &zona, None, &stretti, &tanto, &Avanzamento::nuovo()), Err(ErroreArchivio::TroppeVoci));
        assert_eq!(albero(&zona), ["cartelle.tar.gz", "file-profondi.zip", "poche-voci.tar"]);
    }

    /// Revisione dell'11/12, M2: una data scritta in base 256 (primo byte 0x80) vale fino a
    /// 2^64 - 1 secondi, e sommarla all'epoca era un panico, in «Guarda dentro» e in «Estrai».
    #[test]
    fn una_data_enorme_in_un_tar_non_fa_panico() {
        let zona = zona("archivi-estrai-data-enorme");
        let mut h = intestazione_tar("a.txt", 1, tar::EntryType::Regular);
        h.as_old_mut().mtime = [0x80, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
        h.set_cksum();
        let mut t = tar::Builder::new(Vec::new());
        t.append(&h, &b"x"[..]).unwrap();
        let archivio = scrivi(&zona.join("data.tar"), &t.into_inner().unwrap());
        assert_eq!(elenca(&archivio, &TETTI_ARCHIVI, &Avanzamento::nuovo()).unwrap().len(), 1);
        let estratto = estrai_qui(&archivio).unwrap();
        assert_eq!(fs::read(estratto.dove.join("a.txt")).unwrap(), b"x");
        assert_eq!(albero(&zona), ["data.tar", "data/", "data/a.txt"], "niente a metà");
    }

    /// Revisione dell'11/12, M2: se l'estrazione esce in un modo non previsto (un panico), la
    /// cartella a metà non resta nella cartella dell'utente.
    #[test]
    fn un_panico_a_meta_non_lascia_la_cartella_a_meta() {
        let zona = zona("archivi-estrai-panico");
        let tar = scrivi(&zona.join("referti.tar"), &tar_dei_referti());
        let av = Avanzamento::nuovo();
        let esito = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            estrai_con(&tar, &zona, None, &TETTI_ARCHIVI, &tanto, &av, &|fatte| {
                if fatte == 2 {
                    std::panic::resume_unwind(Box::new("prova"));
                }
            })
        }));
        assert!(esito.is_err(), "la spia doveva interrompere l'estrazione");
        assert_eq!(albero(&zona), ["referti.tar"]);
        // Lo stesso per un .gz, che è un file solo.
        let gz = scrivi(&zona.join("nota.txt.gz"), &gz_di(b"nota", None));
        let rotto = Avanzamento::nuovo();
        rotto.annulla();
        assert_eq!(estrai(&gz, &zona, None, &TETTI_ARCHIVI, &tanto, &rotto), Err(ErroreArchivio::Annullato));
        assert_eq!(albero(&zona), ["nota.txt.gz", "referti.tar"]);
    }

    /// Revisione dell'11/12, B1: tante voci con lo stesso nome. Prima ogni doppione ricominciava
    /// a cercare il nome libero da «(2)» (un lavoro che cresceva col quadrato), e al numero 10.001
    /// tutta l'estrazione falliva. Ora ogni doppione costa un tentativo, e oltre i 100 doppioni
    /// dello stesso nome le voci si saltano e si dice.
    #[test]
    fn tante_voci_omonime_non_fanno_un_lavoro_quadratico() {
        let zona = zona("archivi-estrai-omonimi");
        let voci: Vec<(&str, &[u8])> = (0..10_001).map(|_| ("a.txt", &b""[..])).collect();
        let tar = scrivi(&zona.join("omonimi.tar"), &tar_con(&voci));
        let inizio = std::time::Instant::now();
        let estratto = estrai_qui(&tar).unwrap();
        assert!(inizio.elapsed() < Duration::from_secs(10), "{:?}", inizio.elapsed());
        assert_eq!(estratto.file, 100);
        assert!(estratto.dove.join("a.txt").exists() && estratto.dove.join("a (100).txt").exists() && !estratto.dove.join("a (101).txt").exists());
        assert_eq!(estratto.saltate.len() as u64 + estratto.saltate_in_piu, 9_901);
        assert!(estratto.saltate.iter().all(|(nome, perche)| nome == "a.txt" && *perche == Saltata::Doppione));
    }

    /// Revisione dell'11/12, B2 (regola 2): con un nome doppio la prova del timestamp prende lo
    /// stesso nome nuovo del suo file. Prima usciva «x (2).pdf» con «x.pdf (2).ots».
    #[test]
    fn la_prova_segue_il_suo_file_anche_con_i_nomi_doppi() {
        let zona = zona("archivi-estrai-prova-doppia");
        let voci: [(&str, &[u8]); 4] = [("x.pdf", b"1"), ("x.pdf.ots", b"p1"), ("x.pdf", b"2"), ("x.pdf.ots", b"p2")];
        let estratto = estrai_qui(&scrivi(&zona.join("a.tar"), &tar_con(&voci))).unwrap();
        assert_eq!(fs::read(estratto.dove.join("x (2).pdf")).unwrap(), b"2");
        assert_eq!(fs::read(estratto.dove.join("x (2).pdf.ots")).unwrap(), b"p2");
        // Anche quando nell'archivio la prova viene prima del suo file, e dentro una cartella.
        let voci: [(&str, &[u8]); 4] = [("c/y.pdf.ots", b"p1"), ("c/y.pdf", b"1"), ("c/y.pdf.ots", b"p2"), ("c/y.pdf", b"2")];
        let estratto = estrai_qui(&scrivi(&zona.join("b.tar"), &tar_con(&voci))).unwrap();
        assert_eq!(fs::read(estratto.dove.join("c/y (2).pdf")).unwrap(), b"2");
        assert_eq!(fs::read(estratto.dove.join("c/y (2).pdf.ots")).unwrap(), b"p2");
        assert_eq!(fs::read(estratto.dove.join("c/y.pdf.ots")).unwrap(), b"p1");
    }

    /// Revisione dell'11/12, B7: un archivio che si chiama come un file a metà di un altro
    /// processo dava una cartella con quel nome, che un'ora dopo `togli_i_resti` avrebbe
    /// cancellato con tutto quello che c'era dentro.
    #[test]
    fn un_archivio_col_nome_di_un_resto_non_si_cancella_dopo() {
        let zona = zona("archivi-estrai-nome-riservato");
        let archivio = scrivi(&zona.join(".tascabile-1-1.parziale.zip"), &zip_con(&[("referto.pdf", b"referto")]));
        let estratto = estrai_qui(&archivio).unwrap();
        let fra_due_ore = SystemTime::now() + Duration::from_secs(2 * 60 * 60);
        crate::lavoro::togli_i_resti(std::slice::from_ref(&zona), fra_due_ore);
        assert!(estratto.dove.join("referto.pdf").exists());
    }

    /// Revisione dell'11/12, M3: le voci saltate non si tengono tutte in memoria, e non col nome
    /// intero: al più mille, col nome accorciato; le altre si contano.
    #[test]
    fn le_voci_saltate_non_riempiono_la_memoria() {
        let zona = zona("archivi-estrai-tante-saltate");
        let mut t = tar::Builder::new(Vec::new());
        for i in 0..1_500u32 {
            let mut nome = vec![b'n'; 3_000];
            nome.extend_from_slice(format!("{i:08}").as_bytes());
            t.append(&intestazione_tar("././@LongLink", nome.len() as u64, tar::EntryType::GNULongName), nome.as_slice()).unwrap();
            t.append(&intestazione_tar("x", 0, tar::EntryType::Symlink), &b""[..]).unwrap();
        }
        t.append(&intestazione_tar("buono.txt", 2, tar::EntryType::Regular), &b"si"[..]).unwrap();
        let estratto = estrai_qui(&scrivi(&zona.join("saltate.tar"), &t.into_inner().unwrap())).unwrap();
        assert_eq!(estratto.file, 1);
        assert_eq!(estratto.saltate.len(), 1_000);
        assert_eq!(estratto.saltate_in_piu, 500);
        assert!(estratto.saltate.iter().all(|(nome, perche)| nome.chars().count() <= 255 && *perche == Saltata::Collegamento));
    }

    /// Revisione dell'11/12: la prova degli archivi rovinati cambiava byte a caso, e in un tar
    /// quasi ogni cambio in un'intestazione rompe la somma di controllo: `tar` si fermava lì e le
    /// intestazioni ostili ma valide non arrivavano mai al nostro codice (non ha trovato la data
    /// enorme). Qui si cambiano i byte delle intestazioni e poi si rifà la somma.
    #[test]
    fn tar_con_le_intestazioni_rovinate_e_la_somma_giusta_non_fanno_danni() {
        let zona = zona("archivi-estrai-intestazioni-rovinate");
        let mut t = tar::Builder::new(Vec::new());
        t.append(&intestazione_tar("Cartella/", 0, tar::EntryType::Directory), &b""[..]).unwrap();
        for i in 0..5 {
            let testo = format!("contenuto del file {i} ").repeat(30 + i * 20).into_bytes();
            t.append(&intestazione_tar(&format!("Cartella/file numero {i}.txt"), testo.len() as u64, tar::EntryType::Regular), testo.as_slice())
                .unwrap();
        }
        let buono = t.into_inner().unwrap();
        let intestazioni: Vec<usize> = (0..buono.len() / 512).map(|b| b * 512).filter(|i| &buono[i + 257..i + 262] == b"ustar").collect();
        assert_eq!(intestazioni.len(), 6);
        let stretti = TettiArchivi { voci: 1000, totale: 50 << 20, ..TETTI_ARCHIVI };
        let av = Avanzamento::nuovo();
        let mut dadi = Dadi(0x2026_1212_0BAD_F00D);
        let (mut riusciti, mut falliti) = (0u32, 0u32);
        let archivio = zona.join("rovinato.tar");
        for giro in 0..4000 {
            let mut byte = buono.clone();
            let inizio = intestazioni[dadi.tira(intestazioni.len())];
            for _ in 0..=dadi.tira(3) {
                let posto = inizio + dadi.tira(512);
                byte[posto] = match dadi.tira(4) {
                    0 => 0xFF,
                    1 => 0x80,
                    _ => byte[posto] ^ (1 << dadi.tira(8)),
                };
            }
            // La somma di controllo rifatta: gli otto byte del suo campo contano come spazi.
            byte[inizio + 148..inizio + 156].fill(b' ');
            let somma: u32 = byte[inizio..inizio + 512].iter().map(|b| u32::from(*b)).sum();
            byte[inizio + 148..inizio + 156].copy_from_slice(format!("{somma:06o}\0 ").as_bytes());
            fs::write(&archivio, &byte).unwrap();
            let _ = elenca(&archivio, &stretti, &av);
            match estrai(&archivio, &zona, None, &stretti, &tanto, &av) {
                Ok(estratto) => {
                    riusciti += 1;
                    assert!(estratto.dove.starts_with(&zona), "{giro}: {}", estratto.dove.display());
                    fs::remove_dir_all(&estratto.dove).unwrap();
                }
                Err(_) => falliti += 1,
            }
            assert_eq!(albero(&zona), ["rovinato.tar"], "{giro}: qualcosa è rimasto");
        }
        let fuori: Vec<String> = albero(zona.parent().unwrap()).into_iter().filter(|v| !v.starts_with("zona/")).collect();
        assert_eq!(fuori, [""; 0], "niente è uscito dalla zona");
        assert!(riusciti > 500 && falliti > 100, "riusciti {riusciti}, falliti {falliti}");
    }
}
