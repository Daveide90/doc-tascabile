//! Gli archivi compressi dell'utente (zip, tar, gz e gli altri): riconoscerli dai primi byte,
//! guardarci dentro, estrarli e creare uno zip (piano del gestore dei file del 10/12, compiti
//! 5-10). Altra cosa da `archivio.rs`, che controlla gli zip dei documenti Office prima dei motori.
//!
//! Un archivio arriva da fuori: da WhatsApp, da una mail, da un sito. Per questo:
//!
//! - niente si estrae fuori dalla cartella scelta: i nomi delle voci passano da [`nome_sicuro`], e
//!   i collegamenti simbolici non si creano mai;
//! - niente si sostituisce: si estrae in una cartella nuova, a metà e nascosta, che prende il suo
//!   nome solo alla fine; se qualcosa va storto, o con «Annulla», sparisce;
//! - un archivio che si gonfia si ferma: ci sono un tetto ai byte, uno al rapporto fra i byte
//!   estratti e quelli dell'archivio, e lo spazio libero del telefono;
//! - la memoria resta poca: tutto si legge e si scrive a pezzi, mai un archivio intero in memoria.

mod comprimi;
mod date;
mod elenca;
mod estrai;
mod formato;
mod lettori;
mod nomi;
mod sorveglia;

pub use comprimi::{Compresso, comprimi};
pub use elenca::elenca;
pub use estrai::{Estratto, MASSIMO_SALTATE, Saltata, estrai};
pub use formato::{ESTENSIONI_ARCHIVIO, Formato, INIZIO_PER_IL_FORMATO, e_un_archivio, formato, formato_del_file};
pub use nomi::nome_sicuro;

use std::io;

/// Una voce di un archivio, come la mostra «Guarda dentro».
#[derive(Clone, PartialEq, Eq)]
pub struct VoceArchivio {
    /// Il nome scritto nell'archivio, col suo percorso: da mostrare, mai da usare per scrivere.
    pub nome: String,
    /// I byte una volta estratta, se l'archivio li dice.
    pub byte: Option<u64>,
    pub cartella: bool,
    /// Serve la password.
    pub cifrata: bool,
    /// Un collegamento: non si estrae.
    pub collegamento: bool,
}

/// Senza il nome, fuori dalle prove di questo crate: vedi [`crate::lavoro::NOMI_NEL_DEBUG`].
impl std::fmt::Debug for VoceArchivio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut scritto = f.debug_struct("VoceArchivio");
        if crate::lavoro::NOMI_NEL_DEBUG {
            scritto.field("nome", &self.nome);
        }
        scritto
            .field("byte", &self.byte)
            .field("cartella", &self.cartella)
            .field("cifrata", &self.cifrata)
            .field("collegamento", &self.collegamento)
            .finish()
    }
}

/// I tetti per un archivio dell'utente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TettiArchivi {
    /// Voci al massimo.
    pub voci: u64,
    /// Byte estratti al massimo, in tutto.
    pub totale: u64,
    /// Quante volte più grandi dell'archivio possono essere i byte estratti...
    pub rapporto: u64,
    /// ...ma solo oltre questi byte estratti: un file piccolo tutto di zeri è normale.
    pub rapporto_da: u64,
    /// Byte al massimo della directory di uno zip (i nomi, i campi in più e i commenti di tutte le
    /// voci): la libreria zip la tiene tutta in memoria.
    pub directory: u64,
}

/// 100.000 voci; 20 GiB estratti; oltre i primi 100 MiB, non più di 1000 volte l'archivio (la
/// compressione più usata, deflate, non arriva a 1033 volte: sopra i 1000 c'è solo un file fatto
/// di zeri, o fatto apposta).
pub const TETTI_ARCHIVI: TettiArchivi = TettiArchivi { voci: 100_000, totale: 20 << 30, rapporto: 1000, rapporto_da: 100 << 20, directory: 64 << 20 };

/// Perché un archivio non si apre, non si estrae o non si crea. Il genere va nella diagnosi (mai
/// i nomi dei file); la frase sullo schermo la scrive l'app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErroreArchivio {
    /// Non è un archivio che si riconosce.
    NonValido,
    /// Uno zip con le due intestazioni di una voce che non coincidono, o con nomi doppi: lettori
    /// diversi vedrebbero archivi diversi.
    Incoerente,
    /// Una voce non si legge fino in fondo.
    Rovinato,
    /// Serve la password.
    Cifrato,
    PasswordSbagliata,
    /// Una compressione o una cifratura che questa versione non conosce.
    CompressioneIgnota,
    TroppeVoci,
    /// Estratto supererebbe il tetto dei byte.
    TroppoGrande,
    /// Si gonfia troppo rispetto a quanto è piccolo: un archivio fatto per riempire il telefono.
    Sospetto,
    SpazioFinito,
    Annullato,
    /// Un formato che si riconosce ma che questa versione non apre (7z, xz, bz2, zst, rar).
    FormatoNonGestito,
    Io(io::ErrorKind),
}

impl ErroreArchivio {
    pub fn genere(self) -> &'static str {
        match self {
            ErroreArchivio::NonValido => "archivio non riconosciuto",
            ErroreArchivio::Incoerente => "zip con intestazioni che non coincidono",
            ErroreArchivio::Rovinato => "archivio con una voce che non si legge",
            ErroreArchivio::Cifrato => "archivio con password",
            ErroreArchivio::PasswordSbagliata => "password dell'archivio sbagliata",
            ErroreArchivio::CompressioneIgnota => "archivio con una compressione non gestita",
            ErroreArchivio::TroppeVoci => "archivio con troppe voci",
            ErroreArchivio::TroppoGrande => "archivio troppo grande da estrarre",
            ErroreArchivio::Sospetto => "archivio che si gonfia troppo",
            ErroreArchivio::SpazioFinito => "spazio finito per l'archivio",
            ErroreArchivio::Annullato => "lavoro sull'archivio annullato",
            ErroreArchivio::FormatoNonGestito => "formato di archivio non gestito",
            ErroreArchivio::Io(_) => "errore del disco sull'archivio",
        }
    }
}

impl From<io::Error> for ErroreArchivio {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::StorageFull { ErroreArchivio::SpazioFinito } else { ErroreArchivio::Io(e.kind()) }
    }
}

/// Archivi di prova, per le prove di tutto il modulo.
#[cfg(test)]
pub(crate) mod prova {
    use std::io::Write;

    /// Uno zip con queste voci, compresse.
    pub fn zip_con(voci: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (nome, byte) in voci {
            z.start_file(*nome, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(byte).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    /// Uno zip coi nomi scritti così come sono, anche pericolosi: si scrive con dei nomi finti
    /// della stessa lunghezza («0~~~», «1~~~») e poi si cambiano i byte, davanti ai dati e nella
    /// directory. I nomi sono ASCII, di almeno due byte, e i dati non contengono «~».
    pub fn zip_coi_nomi(voci: &[(&str, &[u8])]) -> Vec<u8> {
        let finti: Vec<String> = voci.iter().enumerate().map(|(i, (nome, _))| format!("{i}{}", "~".repeat(nome.len() - 1))).collect();
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (finto, (_, byte)) in finti.iter().zip(voci) {
            z.start_file(finto, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            z.write_all(byte).unwrap();
        }
        let mut b = z.finish().unwrap().into_inner();
        for (finto, (nome, _)) in finti.iter().zip(voci) {
            let posti: Vec<usize> = b.windows(finto.len()).enumerate().filter(|(_, w)| *w == finto.as_bytes()).map(|(i, _)| i).collect();
            assert_eq!(posti.len(), 2, "{finto}");
            for p in posti {
                b[p..p + nome.len()].copy_from_slice(nome.as_bytes());
            }
        }
        b
    }

    /// L'intestazione di una voce tar col nome scritto così com'è, anche se pericoloso (il
    /// costruttore di `tar` rifiuta «..» e i percorsi assoluti).
    pub fn intestazione_tar(nome: &str, byte: u64, tipo: tar::EntryType) -> tar::Header {
        let mut h = tar::Header::new_gnu();
        h.as_old_mut().name[..nome.len()].copy_from_slice(nome.as_bytes());
        h.set_size(byte);
        h.set_mode(0o644);
        h.set_mtime(1_700_000_000);
        h.set_entry_type(tipo);
        h.set_cksum();
        h
    }

    /// Un tar con queste voci (file normali), coi nomi scritti così come sono.
    pub fn tar_con(voci: &[(&str, &[u8])]) -> Vec<u8> {
        let mut t = tar::Builder::new(Vec::new());
        for (nome, byte) in voci {
            t.append(&intestazione_tar(nome, byte.len() as u64, tar::EntryType::Regular), *byte).unwrap();
        }
        t.into_inner().unwrap()
    }

    /// `byte` compressi con gzip, col nome `nome` nell'intestazione se c'è.
    pub fn gz_di(byte: &[u8], nome: Option<&str>) -> Vec<u8> {
        let mut costruttore = flate2::GzBuilder::new();
        if let Some(nome) = nome {
            costruttore = costruttore.filename(nome);
        }
        let mut gz = costruttore.write(Vec::new(), flate2::Compression::default());
        gz.write_all(byte).unwrap();
        gz.finish().unwrap()
    }
}
