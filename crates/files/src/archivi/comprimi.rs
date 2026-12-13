//! Creare un archivio `.zip` da file e cartelle: tutto o niente (compito 9).
//!
//! Si crea solo lo zip: si apre su ogni telefono e su ogni PC senza programmi in più.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::date::a_locale;
use super::{ErroreArchivio, TETTI_ARCHIVI};
use crate::lavoro::{Avanzamento, ErroreCopia, Motivo, copia_a_pezzi, nome_parziale};
use crate::nomi::{nome_libero, ripulita, sposta_senza_sostituire};
use crate::operazioni::{motivo_di_lettura, nome_numerato, prova_accanto, senza_le_prove_dei_loro_file, senza_maiuscole, veri, vero};
use crate::spazio::ci_sta;

/// Com'è andata la creazione di un archivio.
#[derive(Clone, PartialEq, Eq)]
pub struct Compresso {
    pub archivio: PathBuf,
    /// Quanti file ci sono dentro.
    pub file: u64,
    /// Quello che non c'è entrato (un collegamento, un file che non si legge), e perché.
    pub saltati: Vec<(PathBuf, Motivo)>,
}

/// Senza i nomi, fuori dalle prove di questo crate: vedi [`crate::lavoro::NOMI_NEL_DEBUG`].
impl std::fmt::Debug for Compresso {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut scritto = f.debug_struct("Compresso");
        if crate::lavoro::NOMI_NEL_DEBUG {
            scritto.field("archivio", &self.archivio).field("file", &self.file).field("saltati", &self.saltati);
        } else {
            scritto.field("file", &self.file).field("saltati", &self.saltati.iter().map(|(_, motivo)| *motivo).collect::<Vec<_>>());
        }
        scritto.finish()
    }
}

/// Crea in `dove` l'archivio `nome`.zip con `voci` (file e cartelle, con tutto quello che hanno
/// dentro). Se il nome c'è già, il numero: «Referti (2).zip». La prova del timestamp di un file
/// entra con lui. I collegamenti non entrano. Tutto o niente: si scrive un file a metà, nascosto,
/// che prende il suo nome solo alla fine; con un errore, o con «Annulla», non resta niente.
/// `password`: per ora deve essere `None` (lo zip con password arriva con la fase 4). `salta`: le
/// cartelle che non entrano mai in un archivio, nemmeno dentro un'altra scelta (nell'app il
/// cestino: revisione del 12/12, A1); si saltano in silenzio, confrontando i percorsi veri.
pub fn comprimi(
    voci: &[PathBuf],
    dove: &Path,
    nome: &str,
    password: Option<&[u8]>,
    spazio: &dyn Fn(&Path) -> io::Result<u64>,
    salta: &[PathBuf],
    av: &Avanzamento,
) -> Result<Compresso, ErroreArchivio> {
    comprimi_con(voci, dove, nome, password, spazio, salta, av, &|_| ())
}

/// Il lavoro di [`comprimi`], con una spia chiamata dopo ogni voce col numero delle voci fatte:
/// nelle prove chiede «Annulla» a metà.
#[allow(clippy::too_many_arguments)]
fn comprimi_con(
    voci: &[PathBuf],
    dove: &Path,
    nome: &str,
    password: Option<&[u8]>,
    spazio: &dyn Fn(&Path) -> io::Result<u64>,
    salta: &[PathBuf],
    av: &Avanzamento,
    spia: &dyn Fn(u64),
) -> Result<Compresso, ErroreArchivio> {
    if password.is_some() {
        // Meglio dire di no che fare un archivio che sembra protetto e non lo è.
        return Err(ErroreArchivio::FormatoNonGestito);
    }
    if av.annullato() {
        return Err(ErroreArchivio::Annullato);
    }
    let mut saltati = Vec::new();
    let elenco = raccogli(voci, &veri(salta), &mut saltati)?;
    if elenco.is_empty() {
        return Err(ErroreArchivio::NonValido);
    }
    // Nel caso peggiore (foto, PDF: già compressi) l'archivio pesa quanto quello che contiene.
    let byte_totali = elenco.iter().map(|voce| voce.byte).fold(0u64, u64::saturating_add);
    if spazio(dove).is_ok_and(|liberi| !ci_sta(liberi, byte_totali)) {
        return Err(ErroreArchivio::SpazioFinito);
    }
    av.totali(elenco.iter().filter(|voce| !voce.cartella).count() as u64, byte_totali);
    let a_meta = dove.join(nome_parziale());
    let scritto = File::create_new(&a_meta).map_err(ErroreArchivio::from).and_then(|file| scrivi_lo_zip(file, &elenco, av, spia, &mut saltati));
    let finito = scritto.and_then(|file| {
        let pulito = ripulita(nome);
        let base = match pulito.rsplit_once('.') {
            Some((base, estensione)) if estensione.eq_ignore_ascii_case("zip") => base.trim_end_matches(['.', ' ']),
            _ => pulito.as_str(),
        };
        let base = if base.is_empty() { NOME_DI_RIPIEGO } else { base };
        for _ in 0..TENTATIVI {
            let arrivo = nome_libero(dove, base, "zip");
            match sposta_senza_sostituire(&a_meta, &arrivo) {
                Ok(()) => return Ok(Compresso { archivio: arrivo, file, saltati: std::mem::take(&mut saltati) }),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err(ErroreArchivio::Io(io::ErrorKind::AlreadyExists))
    });
    if finito.is_err() {
        let _ = fs::remove_file(&a_meta);
    }
    finito
}

/// Il nome di un archivio a cui non ne è stato dato uno.
const NOME_DI_RIPIEGO: &str = "Archivio";

/// Quante volte si riprova un nome quando un altro lo prende fra il controllo e lo spostamento.
const TENTATIVI: usize = 5;

/// Una voce da mettere nell'archivio.
struct DaMettere {
    percorso: PathBuf,
    /// Il nome nell'archivio, con le barre; per una cartella finisce con la barra.
    nome: String,
    cartella: bool,
    byte: u64,
    modificato: Option<SystemTime>,
}

/// Tutto quello che entra nell'archivio, cartelle comprese, coi nomi che avrà dentro: quello della
/// voce scelta e, per una cartella, il percorso da lì. I collegamenti non si seguono e non
/// entrano. Le cartelle da saltare (`salta_veri`, percorsi veri) non entrano, e non si dicono
/// fra i saltati: né scelte da sole (con quello che hanno dentro), né dentro un'altra, dove il
/// percorso vero di una sottocartella è quello della cartella sopra più il suo nome (revisione
/// del 12/12, A1). Più voci di quante se ne potrebbero poi riaprire non si mettono.
fn raccogli(voci: &[PathBuf], salta_veri: &[PathBuf], saltati: &mut Vec<(PathBuf, Motivo)>) -> Result<Vec<DaMettere>, ErroreArchivio> {
    let mut elenco = Vec::new();
    let mut presi = HashSet::new();
    for voce in senza_le_prove_dei_loro_file(voci) {
        let meta = match fs::symlink_metadata(voce) {
            Ok(meta) => meta,
            Err(e) => {
                saltati.push((voce.clone(), motivo_di_lettura(&e)));
                continue;
            }
        };
        let Some(nome) = voce.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            saltati.push((voce.clone(), Motivo::NonSiLegge));
            continue;
        };
        let vera = if meta.is_symlink() { voce.clone() } else { vero(voce) };
        if !meta.is_symlink() && salta_veri.iter().any(|s| senza_maiuscole(&vera).starts_with(s)) {
            continue;
        }
        if meta.is_symlink() {
            saltati.push((voce.clone(), Motivo::Collegamento));
        } else if meta.is_file() {
            let prova = prova_accanto(voce).and_then(|prova| fs::symlink_metadata(&prova).ok().map(|meta| (prova, meta)));
            let nome = nome_non_preso(&mut presi, &nome, false, prova.is_some());
            if let Some((prova, della_prova)) = prova {
                elenco.push(DaMettere {
                    percorso: prova,
                    nome: format!("{nome}.ots"),
                    cartella: false,
                    byte: della_prova.len(),
                    modificato: della_prova.modified().ok(),
                });
            }
            elenco.push(DaMettere { percorso: voce.clone(), nome, cartella: false, byte: meta.len(), modificato: meta.modified().ok() });
        } else if meta.is_dir() {
            let mut da_vedere = vec![(voce.clone(), nome_non_preso(&mut presi, &nome, true, false), vera)];
            while let Some((cartella, nome_della_cartella, vera)) = da_vedere.pop() {
                let modificato = fs::symlink_metadata(&cartella).and_then(|m| m.modified()).ok();
                elenco.push(DaMettere { percorso: cartella.clone(), nome: format!("{nome_della_cartella}/"), cartella: true, byte: 0, modificato });
                let dentro = match fs::read_dir(&cartella) {
                    Ok(dentro) => dentro,
                    Err(e) => {
                        saltati.push((cartella, motivo_di_lettura(&e)));
                        continue;
                    }
                };
                // In ordine di nome: lo stesso archivio dalla stessa cartella.
                let mut figli: Vec<fs::DirEntry> = dentro.flatten().collect();
                figli.sort_by_key(|figlio| figlio.file_name());
                for figlio in figli {
                    let (percorso, nome) = (figlio.path(), format!("{nome_della_cartella}/{}", figlio.file_name().to_string_lossy()));
                    // `DirEntry::metadata` non segue i collegamenti.
                    match figlio.metadata() {
                        Ok(meta) if meta.is_symlink() => saltati.push((percorso, Motivo::Collegamento)),
                        Ok(meta) if meta.is_dir() => {
                            let vera_dentro = vera.join(figlio.file_name());
                            if !salta_veri.contains(&senza_maiuscole(&vera_dentro)) {
                                da_vedere.push((percorso, nome, vera_dentro));
                            }
                        }
                        Ok(meta) if meta.is_file() => {
                            elenco.push(DaMettere { percorso, nome, cartella: false, byte: meta.len(), modificato: meta.modified().ok() })
                        }
                        _ => saltati.push((percorso, Motivo::NonSiLegge)),
                    }
                }
                if elenco.len() as u64 > TETTI_ARCHIVI.voci {
                    return Err(ErroreArchivio::TroppeVoci);
                }
            }
        } else {
            saltati.push((voce.clone(), Motivo::NonSiLegge));
        }
        if elenco.len() as u64 > TETTI_ARCHIVI.voci {
            return Err(ErroreArchivio::TroppeVoci);
        }
    }
    Ok(elenco)
}

/// Il nome di una voce scelta, com'è se nessun'altra l'ha già (due file con lo stesso nome scelti
/// da due cartelle), altrimenti col numero. Senza guardare le maiuscole: chi estrae su una memoria
/// che non le distingue avrebbe due volte lo stesso file. `con_prova`: il file porta con sé la
/// sua prova del timestamp, e allora deve essere libero, e si prende, anche il nome della prova
/// (revisione dell'11/12: non si prendeva, e una prova rimasta sola con lo stesso nome dava due
/// voci uguali, che la zip rifiuta).
fn nome_non_preso(presi: &mut HashSet<String>, nome: &str, cartella: bool, con_prova: bool) -> String {
    let della_prova = |nome: &str| format!("{}.ots", nome.to_lowercase());
    let libero = |presi: &HashSet<String>, nome: &str| !presi.contains(&nome.to_lowercase()) && !(con_prova && presi.contains(&della_prova(nome)));
    let scelto = std::iter::once(nome.to_owned())
        .chain((2u32..).map(|numero| nome_numerato(nome, cartella, numero)))
        .find(|candidato| libero(presi, candidato))
        .unwrap_or_else(|| nome.to_owned());
    presi.insert(scelto.to_lowercase());
    if con_prova {
        presi.insert(della_prova(&scelto));
    }
    scelto
}

/// Le estensioni dei file già compressi: entrano così come sono, ricomprimerli costa tempo e
/// batteria e non li rende più piccoli.
const GIA_COMPRESSI: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "avif", "mp4", "m4v", "mov", "mkv", "webm", "3gp", "mp3", "m4a", "aac", "ogg", "opus",
    "flac", "zip", "7z", "rar", "gz", "tgz", "xz", "bz2", "zst", "apk", "jar", "docx", "docm", "xlsx", "xlsm", "pptx", "ppsx", "odt", "ods", "odp",
    "epub", "pdf",
];

fn gia_compresso(nome: &str) -> bool {
    nome.rsplit_once('.').is_some_and(|(_, estensione)| GIA_COMPRESSI.iter().any(|e| estensione.eq_ignore_ascii_case(e)))
}

/// Un errore di `zip` mentre scrive, detto coi nostri.
fn errore_di_scrittura(e: zip::result::ZipError) -> ErroreArchivio {
    match e {
        zip::result::ZipError::Io(e) => e.into(),
        _ => ErroreArchivio::Io(io::ErrorKind::InvalidData),
    }
}

/// Scrive lo zip in `file`. Quanti file ci sono entrati.
fn scrivi_lo_zip(
    file: File,
    elenco: &[DaMettere],
    av: &Avanzamento,
    spia: &dyn Fn(u64),
    saltati: &mut Vec<(PathBuf, Motivo)>,
) -> Result<u64, ErroreArchivio> {
    let mut zip = zip::ZipWriter::new(BufWriter::new(file)).set_auto_large_file();
    let mut entrati = 0u64;
    for (fatte, voce) in elenco.iter().enumerate() {
        if av.annullato() {
            return Err(ErroreArchivio::Annullato);
        }
        let mut opzioni = zip::write::SimpleFileOptions::default();
        // Lo zip scrive data e ora locali, dal 1980 al 2107: fuori da lì, la data di oggi.
        let data = voce.modificato.and_then(a_locale).and_then(|(anno, mese, giorno, ora, minuti, secondi)| {
            zip::DateTime::from_date_and_time(u16::try_from(anno).ok()?, mese as u8, giorno as u8, ora as u8, minuti as u8, secondi as u8).ok()
        });
        if let Some(data) = data {
            opzioni = opzioni.last_modified_time(data);
        }
        if voce.cartella {
            zip.add_directory(voce.nome.as_str(), opzioni).map_err(errore_di_scrittura)?;
        } else if let Ok(sorgente) = File::open(&voce.percorso) {
            let metodo = if gia_compresso(&voce.nome) { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
            let opzioni = opzioni.compression_method(metodo).large_file(voce.byte >= zip::ZIP64_BYTES_THR);
            zip.start_file(voce.nome.as_str(), opzioni).map_err(errore_di_scrittura)?;
            av.voce(voce.nome.rsplit('/').next().unwrap_or(&voce.nome));
            match copia_a_pezzi(sorgente, &mut zip, av, u64::MAX) {
                Ok(_) => {
                    entrati += 1;
                    av.voce_fatta();
                }
                // Il file non si legge fino in fondo: la sua voce a metà esce dall'archivio.
                Err(ErroreCopia::Lettura(_)) => {
                    zip.abort_file().map_err(errore_di_scrittura)?;
                    saltati.push((voce.percorso.clone(), Motivo::NonSiLegge));
                }
                Err(ErroreCopia::Annullata) => return Err(ErroreArchivio::Annullato),
                Err(ErroreCopia::Scrittura(e)) => return Err(e.into()),
                Err(ErroreCopia::OltreIlTetto) => return Err(ErroreArchivio::TroppoGrande),
            }
        } else {
            saltati.push((voce.percorso.clone(), Motivo::NonSiLegge));
        }
        spia(fatte as u64 + 1);
    }
    let file = zip.finish().map_err(errore_di_scrittura)?.into_inner().map_err(|e| ErroreArchivio::from(e.into_error()))?;
    // Sul disco prima di prendere il suo nome: un archivio col nome giusto è un archivio intero.
    file.sync_all()?;
    Ok(entrati)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::archivi::date::da_locale;
    use crate::archivi::{elenca, estrai};
    use crate::prova::{albero, cartella_di_prova, scrivi};
    use std::os::unix::fs::PermissionsExt;

    fn tanto(_: &Path) -> io::Result<u64> {
        Ok(u64::MAX)
    }

    /// Una prova: `da` coi file da comprimere e `a`, dove nasce l'archivio.
    fn due_cartelle(nome: &str) -> (PathBuf, PathBuf) {
        let d = cartella_di_prova(nome);
        let (da, a) = (d.join("da"), d.join("a"));
        fs::create_dir_all(&da).unwrap();
        fs::create_dir_all(&a).unwrap();
        (da, a)
    }

    fn comprimi_in(voci: &[PathBuf], dove: &Path, nome: &str) -> Result<Compresso, ErroreArchivio> {
        comprimi(voci, dove, nome, None, &tanto, &[], &Avanzamento::nuovo())
    }

    fn nomi_dentro(archivio: &Path) -> Vec<String> {
        let mut nomi: Vec<String> = elenca(archivio, &TETTI_ARCHIVI, &Avanzamento::nuovo()).unwrap().into_iter().map(|v| v.nome).collect();
        nomi.sort();
        nomi
    }

    fn riestratto(archivio: &Path) -> PathBuf {
        estrai(archivio, archivio.parent().unwrap(), None, &TETTI_ARCHIVI, &tanto, &Avanzamento::nuovo()).unwrap().dove
    }

    /// Byte che non si comprimono in poco e non si ripetono: un errore di un byte si vede.
    fn byte_vari(n: usize) -> Vec<u8> {
        let mut x = 0x9E37_79B9u32;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x >> 8) as u8
            })
            .collect()
    }

    #[test]
    fn comprime_e_si_riestrae_uguale() {
        let (da, a) = due_cartelle("archivi-comprimi-va-e-torna");
        let grande = byte_vari(3_000_000);
        let (verbale, foto, vuoto) =
            (scrivi(&da.join("Verbale.docx"), b"il verbale"), scrivi(&da.join("foto.bin"), &grande), scrivi(&da.join("vuoto.txt"), b""));
        let compresso = comprimi_in(&[verbale, foto, vuoto], &a, "Documenti di maggio").unwrap();
        assert_eq!(compresso, Compresso { archivio: a.join("Documenti di maggio.zip"), file: 3, saltati: Vec::new() });
        assert_eq!(albero(&a), ["Documenti di maggio.zip"], "niente a metà");
        let fuori = riestratto(&compresso.archivio);
        assert_eq!(albero(&fuori), ["Verbale.docx", "foto.bin", "vuoto.txt"]);
        assert_eq!(fs::read(fuori.join("Verbale.docx")).unwrap(), b"il verbale");
        assert!(fs::read(fuori.join("foto.bin")).unwrap() == grande, "i byte non sono quelli di partenza");
        assert_eq!(fs::read(fuori.join("vuoto.txt")).unwrap(), b"");
        assert_eq!(albero(&da).len(), 3, "gli originali restano");
    }

    #[test]
    fn comprime_una_cartella_con_le_sottocartelle() {
        let (da, a) = due_cartelle("archivi-comprimi-cartella");
        let c = da.join("Referti");
        scrivi(&c.join("esame.pdf"), b"esame");
        scrivi(&c.join("2026/lastra.jpg"), b"lastra");
        scrivi(&c.join(".nascosto"), b"n");
        fs::create_dir_all(c.join("vuota")).unwrap();
        let sola = scrivi(&da.join("sola.txt"), b"sola");
        let compresso = comprimi_in(&[c.clone(), sola], &a, "Tutto").unwrap();
        assert_eq!(compresso.file, 4);
        assert_eq!(
            nomi_dentro(&compresso.archivio),
            ["Referti/", "Referti/.nascosto", "Referti/2026/", "Referti/2026/lastra.jpg", "Referti/esame.pdf", "Referti/vuota/", "sola.txt"]
        );
        let fuori = riestratto(&compresso.archivio);
        assert_eq!(albero(&fuori.join("Referti")), albero(&c), "anche la cartella vuota e il file nascosto");
        assert_eq!(fs::read(fuori.join("Referti/2026/lastra.jpg")).unwrap(), b"lastra");
    }

    #[test]
    fn l_archivio_non_contiene_se_stesso() {
        let (da, _) = due_cartelle("archivi-comprimi-se-stesso");
        let c = da.join("Referti");
        scrivi(&c.join("esame.pdf"), b"esame");
        // L'archivio nasce dentro la cartella che si comprime.
        let compresso = comprimi_in(std::slice::from_ref(&c), &c, "Referti").unwrap();
        assert_eq!(compresso.archivio, c.join("Referti.zip"));
        assert_eq!(nomi_dentro(&compresso.archivio), ["Referti/", "Referti/esame.pdf"], "né l'archivio né il suo file a metà");
        // Un archivio che c'era già è un file come gli altri.
        let compresso = comprimi_in(std::slice::from_ref(&c), &c, "Referti").unwrap();
        assert_eq!(compresso.archivio, c.join("Referti (2).zip"));
        assert_eq!(nomi_dentro(&compresso.archivio), ["Referti/", "Referti/Referti.zip", "Referti/esame.pdf"]);
    }

    #[test]
    fn il_nome_c_e_gia_e_si_usa_il_nome_libero() {
        let (da, a) = due_cartelle("archivi-comprimi-nome");
        let file = scrivi(&da.join("a.txt"), b"a");
        scrivi(&a.join("Referti.zip"), b"quello che c'era");
        assert_eq!(comprimi_in(std::slice::from_ref(&file), &a, "Referti").unwrap().archivio, a.join("Referti (2).zip"));
        assert_eq!(fs::read(a.join("Referti.zip")).unwrap(), b"quello che c'era");
        // Il nome è nuovo: passa dalla pulizia dei nomi dei file, e «.zip» non si raddoppia.
        assert_eq!(comprimi_in(std::slice::from_ref(&file), &a, "../fuori/a:b").unwrap().archivio, a.join("fuori a b.zip"));
        assert_eq!(comprimi_in(std::slice::from_ref(&file), &a, "Con estensione.zip").unwrap().archivio, a.join("Con estensione.zip"));
        assert_eq!(comprimi_in(std::slice::from_ref(&file), &a, "  ").unwrap().archivio, a.join("Archivio.zip"));
        assert!(!a.parent().unwrap().join("fuori").exists());
    }

    #[test]
    fn annullata_non_lascia_un_archivio_a_meta() {
        let (da, a) = due_cartelle("archivi-comprimi-annullata");
        let file: Vec<PathBuf> = (0..20).map(|i| scrivi(&da.join(format!("{i}.txt")), b"contenuto")).collect();
        let av = Avanzamento::nuovo();
        av.annulla();
        assert_eq!(comprimi(&file, &a, "Tutto", None, &tanto, &[], &av), Err(ErroreArchivio::Annullato));
        let av = Avanzamento::nuovo();
        let spia = |fatte: u64| {
            if fatte == 7 {
                av.annulla();
            }
        };
        assert_eq!(comprimi_con(&file, &a, "Tutto", None, &tanto, &[], &av, &spia), Err(ErroreArchivio::Annullato));
        assert_eq!(albero(&a), [""; 0], "niente a metà");
        assert_eq!(albero(&da).len(), 20);
    }

    #[test]
    fn i_nomi_con_gli_accenti_restano_leggibili() {
        let (da, a) = due_cartelle("archivi-comprimi-accenti");
        let nomi = ["Perché così.txt", "Übergabe – «bozza».docx", "due  spazi.txt", "日本語.txt"];
        let file: Vec<PathBuf> = nomi.iter().map(|n| scrivi(&da.join("Cartella è").join(n), n.as_bytes())).collect();
        let compresso = comprimi_in(&[da.join("Cartella è")], &a, "Accenti").unwrap();
        let fuori = riestratto(&compresso.archivio);
        for (nome, originale) in nomi.iter().zip(&file) {
            assert_eq!(fs::read(fuori.join("Cartella è").join(nome)).unwrap(), fs::read(originale).unwrap(), "{nome}");
        }
    }

    #[test]
    fn le_foto_entrano_senza_ricompressione() {
        let (da, a) = due_cartelle("archivi-comprimi-foto");
        let testo = vec![b'a'; 100_000];
        let file: Vec<PathBuf> = ["foto.JPG", "video.mp4", "documento.docx", "referto.pdf", "appunti.txt", "dati.csv"]
            .iter()
            .map(|n| scrivi(&da.join(n), &testo))
            .collect();
        let compresso = comprimi_in(&file, &a, "Misto").unwrap();
        let mut zip = zip::ZipArchive::new(File::open(&compresso.archivio).unwrap()).unwrap();
        for (nome, atteso) in [("foto.JPG", 100_000), ("video.mp4", 100_000), ("documento.docx", 100_000), ("referto.pdf", 100_000)] {
            assert_eq!(zip.by_name(nome).unwrap().compressed_size(), atteso, "{nome}: già compresso, entra com'è");
        }
        for nome in ["appunti.txt", "dati.csv"] {
            assert!(zip.by_name(nome).unwrap().compressed_size() < 2_000, "{nome}: il testo si comprime");
        }
    }

    #[test]
    fn la_prova_del_timestamp_entra_con_il_suo_file() {
        let (da, a) = due_cartelle("archivi-comprimi-prova");
        let file = scrivi(&da.join("Verbale.docx"), b"documento");
        let prova = scrivi(&da.join("Verbale.docx.ots"), b"prova");
        let compresso = comprimi_in(std::slice::from_ref(&file), &a, "Uno").unwrap();
        assert_eq!(nomi_dentro(&compresso.archivio), ["Verbale.docx", "Verbale.docx.ots"]);
        assert_eq!(compresso.file, 2);
        // Scelta insieme al suo file, non entra due volte.
        let compresso = comprimi_in(&[prova, file], &a, "Due").unwrap();
        assert_eq!(nomi_dentro(&compresso.archivio), ["Verbale.docx", "Verbale.docx.ots"]);
    }

    #[test]
    fn due_voci_con_lo_stesso_nome_stanno_tutte_e_due() {
        let (da, a) = due_cartelle("archivi-comprimi-stesso-nome");
        let (uno, due) = (scrivi(&da.join("uno/Verbale.docx"), b"di uno"), scrivi(&da.join("due/Verbale.docx"), b"di due"));
        scrivi(&da.join("due/Verbale.docx.ots"), b"prova di due");
        let compresso = comprimi_in(&[uno, due], &a, "Verbali").unwrap();
        assert_eq!(nomi_dentro(&compresso.archivio), ["Verbale (2).docx", "Verbale (2).docx.ots", "Verbale.docx"]);
        let fuori = riestratto(&compresso.archivio);
        assert_eq!(fs::read(fuori.join("Verbale.docx")).unwrap(), b"di uno");
        assert_eq!(fs::read(fuori.join("Verbale (2).docx")).unwrap(), b"di due");
    }

    #[test]
    fn i_collegamenti_e_i_file_che_non_si_leggono_non_entrano() {
        let (da, a) = due_cartelle("archivi-comprimi-saltati");
        let segreto = scrivi(&da.parent().unwrap().join("segreto.txt"), b"segreto");
        let c = da.join("Cartella");
        let buono = scrivi(&c.join("buono.txt"), b"buono");
        let (verso_fuori, dentro) = (da.join("verso-fuori"), c.join("verso-il-segreto"));
        std::os::unix::fs::symlink(&segreto, &verso_fuori).unwrap();
        std::os::unix::fs::symlink(&segreto, &dentro).unwrap();
        let chiuso = scrivi(&c.join("chiuso.txt"), b"chiuso");
        fs::set_permissions(&chiuso, fs::Permissions::from_mode(0o000)).unwrap();
        let root = File::open(&chiuso).is_ok();
        let sparito = da.join("sparito.txt");
        let compresso = comprimi_in(&[verso_fuori.clone(), c.clone(), sparito.clone()], &a, "Con i salti").unwrap();
        fs::set_permissions(&chiuso, fs::Permissions::from_mode(0o644)).unwrap();
        if root {
            return; // Chi fa girare le prove è root: legge tutto.
        }
        assert_eq!(nomi_dentro(&compresso.archivio), ["Cartella/", "Cartella/buono.txt"]);
        assert_eq!(compresso.file, 1);
        let mut saltati = compresso.saltati.clone();
        saltati.sort_by(|a, b| a.0.cmp(&b.0));
        let mut attesi =
            vec![(verso_fuori, Motivo::Collegamento), (dentro, Motivo::Collegamento), (chiuso, Motivo::NonSiLegge), (sparito, Motivo::Sparito)];
        attesi.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(saltati, attesi);
        assert_eq!(fs::read(riestratto(&compresso.archivio).join("Cartella/buono.txt")).unwrap(), fs::read(buono).unwrap());
    }

    #[test]
    fn quello_che_non_si_comprime_si_dice_e_non_lascia_niente() {
        let (da, a) = due_cartelle("archivi-comprimi-errori");
        let file = scrivi(&da.join("a.bin"), &vec![7u8; 3 << 20]);
        let av = Avanzamento::nuovo();
        // La password arriva con la fase 4: per ora non si finge di proteggere.
        assert_eq!(comprimi(std::slice::from_ref(&file), &a, "Segreto", Some(b"password"), &tanto, &[], &av), Err(ErroreArchivio::FormatoNonGestito));
        // Lo spazio: 202 MB liberi, tolto il margine ne restano 2, il file ne pesa 3.
        let poco = |_: &Path| Ok(202u64 << 20);
        assert_eq!(comprimi(std::slice::from_ref(&file), &a, "Grande", None, &poco, &[], &av), Err(ErroreArchivio::SpazioFinito));
        // Niente da comprimere.
        assert_eq!(comprimi(&[], &a, "Vuoto", None, &tanto, &[], &av), Err(ErroreArchivio::NonValido));
        assert_eq!(comprimi(&[da.join("non-c-e.txt")], &a, "Vuoto", None, &tanto, &[], &av), Err(ErroreArchivio::NonValido));
        assert_eq!(
            comprimi(std::slice::from_ref(&file), &a.join("non-c-e"), "x", None, &tanto, &[], &av),
            Err(ErroreArchivio::Io(io::ErrorKind::NotFound))
        );
        assert_eq!(albero(&a), [""; 0]);
    }

    #[test]
    fn le_date_dei_file_restano() {
        let (da, a) = due_cartelle("archivi-comprimi-date");
        let quando = da_locale((2024, 5, 17, 10, 30, 0)).unwrap();
        let file = scrivi(&da.join("a.txt"), b"a");
        File::options().write(true).open(&file).unwrap().set_modified(quando).unwrap();
        let compresso = comprimi_in(&[file], &a, "Date").unwrap();
        assert_eq!(fs::metadata(riestratto(&compresso.archivio).join("a.txt")).unwrap().modified().unwrap(), quando);
    }

    #[test]
    fn l_avanzamento_conta_i_file_e_i_byte() {
        let (da, a) = due_cartelle("archivi-comprimi-avanzamento");
        let c = da.join("Cartella");
        scrivi(&c.join("uno.bin"), &[1; 10]);
        scrivi(&c.join("sotto/due.bin"), &[2; 20]);
        let av = Avanzamento::nuovo();
        comprimi(&[c], &a, "Conti", None, &tanto, &[], &av).unwrap();
        let conti = av.conteggi();
        assert_eq!((conti.voci_fatte, conti.voci_totali, conti.byte_fatti, conti.byte_totali), (2, 2, 30, 30));
    }

    /// Revisione del 12/12, A1: comprimere la cartella dell'app (o una sopra) metteva nello zip
    /// anche il cestino, coi file eliminati e le schede che dicono da dove venivano. Ora le
    /// cartelle da saltare non entrano, né dentro un'altra né scelte da sole, anche dette con un
    /// collegamento; e lo zip non le conta fra i saltati.
    #[test]
    fn le_cartelle_da_saltare_non_entrano_nell_archivio() {
        let (da, a) = due_cartelle("archivi-comprimi-salta");
        let app = da.join("Tascabile");
        scrivi(&app.join("Lettera.docx"), b"lettera");
        scrivi(&app.join(".cestino/1-0/dentro/Referto Zanzibar.pdf"), b"referto");
        scrivi(&app.join(".cestino/1-0/scheda.json"), b"{}");
        let collegamento = da.parent().unwrap().join("verso-l-app");
        std::os::unix::fs::symlink(&app, &collegamento).unwrap();
        let salta = [collegamento.join(".cestino")];
        let compresso = comprimi(&[da.clone(), app.join(".cestino")], &a, "Tutto", None, &tanto, &salta, &Avanzamento::nuovo()).unwrap();
        assert_eq!(nomi_dentro(&compresso.archivio), ["da/", "da/Tascabile/", "da/Tascabile/Lettera.docx"]);
        assert_eq!((compresso.file, compresso.saltati.len()), (1, 0));
        // Solo il cestino: niente da comprimere.
        let solo = comprimi(&[app.join(".cestino")], &a, "Niente", None, &tanto, &salta, &Avanzamento::nuovo());
        assert_eq!(solo, Err(ErroreArchivio::NonValido));
    }

    /// Revisione dell'11/12, B3: un file con la sua prova e, da un'altra cartella, una prova
    /// rimasta sola con lo stesso nome. Il nome della prova che entra col suo file non veniva
    /// segnato come preso: due voci uguali, la zip diceva di no e l'archivio non nasceva.
    #[test]
    fn una_prova_rimasta_sola_non_fa_fallire_l_archivio() {
        let (da, a) = due_cartelle("comprimi-prova-sola");
        let file = scrivi(&da.join("uno/Referto.pdf"), b"referto");
        scrivi(&da.join("uno/Referto.pdf.ots"), b"prova");
        let sola = scrivi(&da.join("due/Referto.pdf.ots"), b"prova rimasta sola");
        let compresso = comprimi_in(&[file.clone(), sola.clone()], &a, "Referti").unwrap();
        assert_eq!(nomi_dentro(&compresso.archivio), ["Referto (2).pdf.ots", "Referto.pdf", "Referto.pdf.ots"]);
        // Anche nell'altro ordine: il file che arriva dopo non prende il nome la cui prova è già presa.
        let compresso = comprimi_in(&[sola, file], &a, "Referti").unwrap();
        assert_eq!(nomi_dentro(&compresso.archivio), ["Referto (2).pdf", "Referto (2).pdf.ots", "Referto.pdf.ots"]);
    }
}
