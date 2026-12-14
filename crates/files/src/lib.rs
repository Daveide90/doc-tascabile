//! File di Tascabile: il tipo di un file dal suo nome, le cartelle del telefono, i recenti, i
//! nomi per i file nuovi, dove si era arrivati a leggere i PDF, le foto senza i dati nascosti e il
//! controllo degli archivi zip prima dei motori.
//! Rust puro, senza JNI e senza motori: si prova tutto su Linux.

pub mod archivi;
pub mod archivio;
mod cartelle;
mod cestino;
mod lavoro;
mod metadati;
mod nomi;
mod operazioni;
mod posizioni;
mod recenti;
mod ritrova;
mod spazio;
pub mod temporanei;

pub use cartelle::{
    Chiave, Ordine, Scorciatoia, Voce, cartella_dell_omonimo, cartella_tascabile, elenca, elenca_tutto, nome_contiene, ordina, ordina_con,
    scorciatoie,
};
pub use cestino::{Buttato, Cestino, GIORNI_NEL_CESTINO, cartella_del_cestino};
pub use lavoro::{Avanzamento, Conteggi, ErroreCopia, Esito, Motivo, PEZZO, copia_a_pezzi, togli_i_resti};
pub use metadati::senza_metadati;
pub use nomi::{ErroreRinomina, MASSIMO_CARATTERI_NOME, NOME_DI_RIPIEGO, nome_libero, nome_pulito, rinomina, sposta_senza_sostituire};
pub use operazioni::{ContoFile, Regole, conta_i_file, copia, duplica, nuova_cartella, prova_accanto, sposta, tocca_una_protetta};
pub use posizioni::{MASSIMO_POSIZIONI, Posizione, Posizioni, impronta};
pub use recenti::{MASSIMO_RECENTI, Recente, Recenti};
pub use ritrova::{ImprontaFile, cerca_per_impronta};
pub use spazio::{MARGINE_SPAZIO, ci_sta, spazio_libero};

use serde::{Deserialize, Serialize};

/// Che cosa c'è in un file: decide l'icona e il modulo che lo apre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tipo {
    Documento,
    Pdf,
    Presentazione,
    /// Un foglio di calcolo (in sola lettura, dalla 0.9.0).
    Foglio,
    /// Un archivio compresso (zip, tar, gz, 7z...; piano del gestore dei file, compito 17): il
    /// gestore ci guarda dentro e lo estrae. Che archivio è davvero lo dice il contenuto
    /// (`archivi::formato`). Una versione vecchia dell'app lo legge come `Altro`.
    Archivio,
    /// Tutto il resto, cartelle comprese. Nei recenti salvati vale anche per un tipo scritto da
    /// una versione più nuova dell'app, così la lista non va persa.
    #[serde(other)]
    Altro,
}

/// Estensioni dei documenti: tutte le apre il motore di WordCraft (lo controlla una prova in
/// tascabile-word, contro `wordcraft_engine::io::OPEN_EXTS`).
pub const ESTENSIONI_DOCUMENTO: &[&str] = &["docx", "docm", "dotx", "dotm", "doc", "dot", "odt", "rtf", "txt", "md", "markdown", "html", "htm"];

/// Estensioni dei PDF.
pub const ESTENSIONI_PDF: &[&str] = &["pdf"];

/// Estensioni delle presentazioni: quelle che apre DeckCraft (pptx, potx, ppsx) più i formati
/// vecchi e di LibreOffice, che restano presentazioni anche se il motore non li apre.
pub const ESTENSIONI_PRESENTAZIONE: &[&str] = &["pptx", "potx", "ppsx", "ppt", "odp"];

/// Estensioni dei fogli di calcolo: quelle che leggono i lettori di GridCraft (Excel, il binario
/// di Excel, LibreOffice, il testo separato da virgole o da tabulazioni).
pub const ESTENSIONI_FOGLIO: &[&str] = &["xlsx", "xlsm", "xltx", "xltm", "xls", "xlt", "xlsb", "ods", "csv", "tsv"];

/// Il tipo di un file dalla sua estensione, senza guardare maiuscole e minuscole. Conta solo
/// l'ultima estensione («Verbale.docx.zip» è un archivio); un nome che è solo un'estensione
/// («.docx») non ne ha.
pub fn tipo_da_nome(nome: &str) -> Tipo {
    let Some(estensione) = estensione_di(nome) else {
        return Tipo::Altro;
    };
    let e = estensione.as_str();
    if ESTENSIONI_DOCUMENTO.contains(&e) {
        Tipo::Documento
    } else if ESTENSIONI_PDF.contains(&e) {
        Tipo::Pdf
    } else if ESTENSIONI_PRESENTAZIONE.contains(&e) {
        Tipo::Presentazione
    } else if ESTENSIONI_FOGLIO.contains(&e) {
        Tipo::Foglio
    } else if archivi::ESTENSIONI_ARCHIVIO.contains(&e) {
        Tipo::Archivio
    } else {
        Tipo::Altro
    }
}

/// L'ultima estensione di un nome, in minuscolo; un nome che è solo un'estensione non ne ha.
fn estensione_di(nome: &str) -> Option<String> {
    let ultimo = nome.rsplit(['/', '\\']).next().unwrap_or(nome);
    let (base, estensione) = ultimo.rsplit_once('.')?;
    (!base.is_empty()).then(|| estensione.to_ascii_lowercase())
}

/// Il genere di un file: decide l'icona e il filtro della sezione «File», che dalla 0.12.0
/// mostra tutti i file e non solo quelli che l'app apre (richiesta dell'autore del 13/12). I
/// primi quattro e l'archivio sono i `Tipo` che hanno un modulo; immagini, video e audio l'app
/// non li apre, li passa a un'altra app. `Tipo` resta com'è: si scrive nei recenti, e una
/// versione vecchia dell'app deve continuare a leggerli.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Genere {
    Documento,
    Pdf,
    Foglio,
    Presentazione,
    Immagine,
    Video,
    Audio,
    Archivio,
    /// Tutto il resto, cartelle comprese.
    Altro,
}

impl Genere {
    /// Tutti i generi, nell'ordine in cui li mostra il filtro e li mette l'ordine per genere.
    pub const TUTTI: [Genere; 9] = [
        Genere::Documento,
        Genere::Pdf,
        Genere::Foglio,
        Genere::Presentazione,
        Genere::Immagine,
        Genere::Video,
        Genere::Audio,
        Genere::Archivio,
        Genere::Altro,
    ];

    /// Il posto del genere nell'ordine per genere.
    pub(crate) fn posto(self) -> usize {
        Genere::TUTTI.iter().position(|g| *g == self).unwrap_or(Genere::TUTTI.len())
    }
}

/// Estensioni delle immagini: l'app non le apre, le mostra e le passa a un'altra app.
pub const ESTENSIONI_IMMAGINE: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "heif", "avif", "tif", "tiff", "svg", "ico", "dng"];

/// Estensioni dei video.
pub const ESTENSIONI_VIDEO: &[&str] = &["mp4", "m4v", "mkv", "webm", "mov", "avi", "3gp", "3g2", "mpg", "mpeg", "wmv", "flv"];

/// Estensioni dell'audio: musica, registrazioni, messaggi vocali.
pub const ESTENSIONI_AUDIO: &[&str] = &["mp3", "m4a", "aac", "ogg", "oga", "opus", "wav", "flac", "amr", "mid", "midi", "wma", "aif", "aiff"];

/// Il genere di un file dalla sua estensione, con le regole di `tipo_da_nome`.
pub fn genere_da_nome(nome: &str) -> Genere {
    match tipo_da_nome(nome) {
        Tipo::Documento => Genere::Documento,
        Tipo::Pdf => Genere::Pdf,
        Tipo::Presentazione => Genere::Presentazione,
        Tipo::Foglio => Genere::Foglio,
        Tipo::Archivio => Genere::Archivio,
        Tipo::Altro => {
            let estensione = estensione_di(nome).unwrap_or_default();
            let e = estensione.as_str();
            if ESTENSIONI_IMMAGINE.contains(&e) {
                Genere::Immagine
            } else if ESTENSIONI_VIDEO.contains(&e) {
                Genere::Video
            } else if ESTENSIONI_AUDIO.contains(&e) {
                Genere::Audio
            } else {
                Genere::Altro
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    /// Il genere per l'icona e il filtro (0.12.0): i tipi che l'app apre restano loro; immagini,
    /// video e audio dalle estensioni; il resto, e i nomi senza estensione, «Altro».
    #[test]
    fn generi_dalle_estensioni() {
        for (nome, genere) in [
            ("Verbale.docx", Genere::Documento),
            ("referto.PDF", Genere::Pdf),
            ("conti.xlsx", Genere::Foglio),
            ("lezione.pptx", Genere::Presentazione),
            ("tutto.zip", Genere::Archivio),
            ("IMG_0001.JPG", Genere::Immagine),
            ("schermata.png", Genere::Immagine),
            ("foto.heic", Genere::Immagine),
            ("video.mp4", Genere::Video),
            ("VID_0001.MOV", Genere::Video),
            ("vocale.opus", Genere::Audio),
            ("canzone.mp3", Genere::Audio),
            ("app.apk", Genere::Altro),
            ("senza estensione", Genere::Altro),
            (".jpg", Genere::Altro),
            ("foto.jpg.zip", Genere::Archivio),
        ] {
            assert_eq!(genere_da_nome(nome), genere, "{nome}");
        }
        // Nessuna estensione sta in due generi.
        let tutte = [
            ESTENSIONI_DOCUMENTO,
            ESTENSIONI_PDF,
            ESTENSIONI_PRESENTAZIONE,
            ESTENSIONI_FOGLIO,
            ESTENSIONI_IMMAGINE,
            ESTENSIONI_VIDEO,
            ESTENSIONI_AUDIO,
            archivi::ESTENSIONI_ARCHIVIO,
        ];
        for (i, a) in tutte.iter().enumerate() {
            for b in &tutte[i + 1..] {
                assert!(a.iter().all(|e| !b.contains(e)), "un'estensione in due generi");
            }
        }
        assert_eq!(Genere::Documento.posto(), 0);
        assert_eq!(Genere::Altro.posto(), 8);
    }

    #[test]
    fn tipi_dalle_estensioni() {
        for nome in [
            "Verbale.docx",
            "vecchio.doc",
            "macro.docm",
            "modello.dotx",
            "modello con macro.dotm",
            "modello vecchio.dot",
            "libre.odt",
            "testo.rtf",
            "appunti.txt",
            "note.md",
            "note.markdown",
            "pagina.html",
            "pagina.htm",
        ] {
            assert_eq!(tipo_da_nome(nome), Tipo::Documento, "{nome}");
        }
        assert_eq!(tipo_da_nome("Bolletta.pdf"), Tipo::Pdf);
        for nome in ["Lezione.pptx", "modello.potx", "mostra.ppsx", "vecchia.ppt", "libre.odp"] {
            assert_eq!(tipo_da_nome(nome), Tipo::Presentazione, "{nome}");
        }
    }

    /// Piano del gestore dei file, compito 17: gli archivi hanno il loro tipo, dall'estensione,
    /// senza guardare le maiuscole; i documenti Office, che sono zip anche loro, restano documenti.
    #[test]
    fn gli_archivi_dalle_estensioni() {
        for nome in ["Referti.zip", "copia.TAR", "log.gz", "dati.tar.gz", "dati.tgz", "foto.7z", "a.xz", "a.bz2", "a.zst", "vecchio.rar"] {
            assert_eq!(tipo_da_nome(nome), Tipo::Archivio, "{nome}");
        }
        for nome in ["Verbale.docx", "Turni.xlsx", "Lezione.pptx", "libre.odt"] {
            assert_ne!(tipo_da_nome(nome), Tipo::Archivio, "{nome}");
        }
        // Scritto e riletto; una versione vecchia, che non lo conosce, lo legge come «Altro».
        assert_eq!(serde_json::to_string(&Tipo::Archivio).unwrap(), "\"Archivio\"");
        assert_eq!(serde_json::from_str::<Tipo>("\"Archivio\"").unwrap(), Tipo::Archivio);
    }

    #[test]
    fn estensione_senza_maiuscole() {
        assert_eq!(tipo_da_nome("VERBALE.DOCX"), Tipo::Documento);
        assert_eq!(tipo_da_nome("Bolletta.PdF"), Tipo::Pdf);
        assert_eq!(tipo_da_nome("Lezione.PPTX"), Tipo::Presentazione);
        for nome in ["Turni.xlsx", "Conti.XLS", "Dati.ods", "Elenco.csv"] {
            assert_eq!(tipo_da_nome(nome), Tipo::Foglio, "{nome}");
        }
    }

    #[test]
    fn conta_solo_l_ultima_estensione() {
        assert_eq!(tipo_da_nome("relazione.v2.pdf"), Tipo::Pdf);
        assert_eq!(tipo_da_nome("Verbale.docx.zip"), Tipo::Archivio);
        assert_eq!(tipo_da_nome("Verbale.docx.crdownload"), Tipo::Altro);
    }

    #[test]
    fn senza_estensione_nota_e_altro() {
        for nome in ["Verbale", "Lettera.", ".docx", "", "foto.jpg", ".zip", "cartella.docx/Verbale"] {
            assert_eq!(tipo_da_nome(nome), Tipo::Altro, "{nome:?}");
        }
    }
}

#[cfg(test)]
pub(crate) mod prova {
    use std::path::{Path, PathBuf};

    /// Cartella vuota per una prova, dentro target/ (mai in /tmp).
    pub fn cartella_di_prova(nome: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/prove-files").join(nome);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Scrive `byte` in `file`, con le cartelle che servono. Il percorso del file.
    pub fn scrivi(file: &Path, byte: &[u8]) -> PathBuf {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, byte).unwrap();
        file.to_path_buf()
    }

    /// Tutto quello che c'è sotto `cartella`, nascosti compresi: i percorsi da lì, le cartelle con
    /// la barra in fondo, in ordine. Una cartella che non c'è è vuota.
    pub fn albero(cartella: &Path) -> Vec<String> {
        fn giro(radice: &Path, cartella: &Path, voci: &mut Vec<String>) {
            let Ok(dentro) = std::fs::read_dir(cartella) else { return };
            for v in dentro.flatten() {
                let nome = v.path().strip_prefix(radice).unwrap().to_string_lossy().into_owned();
                if v.file_type().unwrap().is_dir() {
                    voci.push(format!("{nome}/"));
                    giro(radice, &v.path(), voci);
                } else {
                    voci.push(nome);
                }
            }
        }
        let mut voci = Vec::new();
        giro(cartella, cartella, &mut voci);
        voci.sort();
        voci
    }
}
