//! Gli archivi zip dei documenti (docx, docm, dotx, odt, pptx), guardati prima di darli ai
//! motori: un archivio gonfiato apposta non deve finire la memoria del telefono (rapporti di
//! sicurezza del 24/10, problema 2, e del 30/10, problema 1; revisione del 31/10, punto 1).
//!
//! Si conta con lo stesso lettore dei motori, la `zip` del workspace (9.2.3, la stessa dei crate dei
//! motori in vendor/), così il controllo vede le stesse voci e gli stessi byte che vedranno loro.
//! Fino alla 0.8.4 l'archivio si leggeva a mano, e un archivio fatto apposta (la misura della
//! directory a zero, byte davanti o in fondo, il campo zip64) si leggeva in un modo nel controllo e
//! in un altro nel motore.
//!
//! Prima di aprirlo si guardano le voci dichiarate: `ZipArchive` prenota memoria per quelle che la
//! fine dell'archivio dichiara, fino all'inizio dichiarato della directory centrale (qualche
//! centinaio di byte per voce). Poi le due copie di ogni voce devono coincidere: l'intestazione
//! locale davanti ai dati e la riga della directory centrale in fondo (nome, compressione, misure,
//! date), senza nomi doppi, voci sovrapposte o voci fuori dalla directory. I motori credono alla
//! directory, chi legge in fila alle intestazioni locali: se non coincidono, lo stesso file è due
//! documenti diversi (CVE-2026-115905, «zip cloaking»). Poi ogni voce si decomprime in streaming
//! contando i byte veri, senza scrivere su disco. Le voci di testo (XML: cominciano con «<», anche
//! dopo spazi o un BOM) hanno tetti più bassi di quelle binarie (immagini, video) e un tetto agli
//! elementi: un lettore ne fa un albero in memoria molte volte più grande, e milioni di paragrafi
//! vuoti stanno in pochi MB. Si guarda il contenuto, non il nome: un XML chiamato come un'immagine
//! resta testo.

use std::io::Read;

/// I tetti di un archivio: voci, byte decompressi ed elementi XML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tetti {
    /// Voci al massimo, dichiarate o vere.
    pub voci: u64,
    /// Byte decompressi al massimo in una voce di testo.
    pub voce_testo: u64,
    /// Byte decompressi al massimo in una voce binaria.
    pub voce_binaria: u64,
    /// Byte decompressi al massimo in tutte le voci di testo.
    pub totale_testo: u64,
    /// Byte decompressi al massimo in tutto l'archivio.
    pub totale: u64,
    /// Elementi XML al massimo in tutto l'archivio: i «<» seguiti da un nome, e dove la marcatura
    /// è fitta tutte le coppie di «<» e «>».
    pub elementi: u64,
    /// Attributi XML al massimo in tutto l'archivio: gli «=» seguiti da una virgoletta o da un
    /// apice, anche con degli spazi in mezzo.
    pub attributi: u64,
}

/// Perché un archivio non passa. Il genere va nella diagnosi; il messaggio sullo schermo lo
/// scrive chi controlla, coi suoi tetti.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErroreZip {
    /// Non si apre come zip: non lo apriranno nemmeno i motori, che usano lo stesso lettore.
    NonValido,
    /// Si apre, ma una voce non si legge fino in fondo.
    Rovinato,
    TroppeVoci,
    VoceTroppoGrande,
    TroppoGrande,
    TroppiElementi,
    TroppiAttributi,
    CompressioneIgnota,
    /// L'intestazione locale di una voce (davanti ai suoi dati) non dice quello che dice la
    /// directory centrale (in fondo), oppure due voci hanno lo stesso nome, si sovrappongono o una
    /// non è nella directory: lettori diversi vedrebbero archivi diversi (CVE-2026-115905, «zip
    /// cloaking»).
    Incoerente,
}

impl ErroreZip {
    pub fn genere(self) -> &'static str {
        match self {
            ErroreZip::NonValido => "zip non valido",
            ErroreZip::Rovinato => "zip con una voce che non si legge",
            ErroreZip::TroppeVoci => "zip con troppe voci",
            ErroreZip::VoceTroppoGrande => "zip con una voce troppo grande",
            ErroreZip::TroppoGrande => "zip troppo grande decompresso",
            ErroreZip::TroppiElementi => "zip con troppi elementi XML",
            ErroreZip::TroppiAttributi => "zip con troppi attributi XML",
            ErroreZip::CompressioneIgnota => "zip con una compressione non gestita",
            ErroreZip::Incoerente => "zip con intestazioni che non coincidono",
        }
    }
}

/// I byte sembrano un archivio zip: cominciano come uno zip, oppure ne hanno la fine negli ultimi
/// 64 KB (uno zip con qualcosa davanti, che i lettori dei motori accettano). Non guarda
/// l'estensione: i motori aprono per contenuto anche un .docx chiamato .txt. Un contenitore OLE
/// (un .doc, un .docx cifrato) non è uno zip anche se dentro ne porta uno, per esempio un oggetto
/// incorporato.
pub fn sembra_zip(byte: &[u8]) -> bool {
    if byte.starts_with(b"PK\x03\x04") || byte.starts_with(b"PK\x05\x06") {
        return true;
    }
    if byte.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        return false;
    }
    let da = byte.len().saturating_sub(22 + 0xFFFF);
    byte[da..].windows(4).any(|w| w == FINE)
}

fn u16_a(b: &[u8], i: usize) -> Option<u64> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as u64)
}

fn u64_a(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

const FINE: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
const FINE64: [u8; 4] = [0x50, 0x4b, 0x06, 0x06];

/// Le voci dichiarate da tutte le fini d'archivio del file, anche a metà: `zip` cerca la fine in
/// tutto il file e legge il numero a 8 byte dall'inizio della fine, o a 24 e 32 in quella zip64. Un
/// numero a 0xFFFF rimanda alla fine zip64, guardata a parte. Pubblica per chi apre uno zip solo
/// per riconoscerlo (`tascabile_foglio::sembra_foglio`).
pub fn voci_dichiarate(b: &[u8], tetto: u64) -> Result<(), ErroreZip> {
    let mut da = 0;
    while let Some(p) = b[da..].iter().position(|&c| c == b'P') {
        let i = da + p;
        da = i + 1;
        let campi: &[(usize, bool)] = match b.get(i..i + 4) {
            Some(w) if w == FINE => &[(8, false), (10, false)],
            Some(w) if w == FINE64 => &[(24, true), (32, true)],
            _ => continue,
        };
        for &(k, zip64) in campi {
            let voci = if zip64 { u64_a(b, i + k) } else { u16_a(b, i + k).filter(|&v| v != 0xFFFF) };
            if voci.is_some_and(|v| v > tetto) {
                return Err(ErroreZip::TroppeVoci);
            }
        }
    }
    Ok(())
}

/// Come [`voci_dichiarate`], per un archivio che non sta in memoria (gli archivi dell'utente possono
/// pesare dei GB): lo legge una volta, a pezzi di 1 MiB. Ogni pezzo si guarda insieme alla coda di
/// quello prima, così una fine d'archivio a cavallo fra due pezzi si vede intera.
pub fn voci_dichiarate_nel_file(mut file: impl Read, tetto: u64) -> Result<(), ErroreZip> {
    const PEZZO: u64 = 1 << 20;
    // Dalla firma all'ultimo campo ci sono 40 byte: con 64 di coda ogni fine si vede intera.
    const CODA: usize = 64;
    let mut finestra = Vec::with_capacity(PEZZO as usize + CODA);
    loop {
        let letti = (&mut file).take(PEZZO).read_to_end(&mut finestra).map_err(|_| ErroreZip::Rovinato)?;
        voci_dichiarate(&finestra, tetto)?;
        if letti == 0 {
            return Ok(());
        }
        finestra.drain(..finestra.len().saturating_sub(CODA));
    }
}

/// Quanti byte iniziali bastano per dire se una voce è testo.
const INIZIO_DA_GUARDARE: usize = 4096;

/// Se i primi byte di una voce sono di testo: dopo un eventuale BOM e degli spazi, «<», in UTF-8 o
/// in UTF-16 (anche UTF-16 senza BOM, che i lettori riconoscono da «<» e uno zero); oppure
/// qualsiasi cosa che si legga come testo UTF-8 senza byte a zero, anche se non comincia con «<»
/// (audit del 27/11, D1: i lettori dei motori saltano quello che c'è prima del primo elemento, e
/// «x<p:sld>…» contava come binario). None se non si può ancora dire (sono arrivati pochi byte e
/// non è la fine). Una voce vuota, o di soli spazi, è testo: il tetto più basso. Decide solo i
/// tetti dei byte: elementi e attributi si contano in ogni voce.
fn e_testo(inizio: &[u8], tutto: bool) -> Option<bool> {
    let non_si_sa = || if tutto || inizio.len() >= INIZIO_DA_GUARDARE { Some(true) } else { None };
    if inizio.starts_with(&[0x00, b'<']) {
        return Some(true);
    }
    for (bom, be) in [([0xFE, 0xFF], true), ([0xFF, 0xFE], false)] {
        if let Some(resto) = inizio.strip_prefix(&bom[..]) {
            for coppia in resto.chunks(2) {
                let [a, b] = *coppia else { return non_si_sa() };
                let c = if be { u16::from_be_bytes([a, b]) } else { u16::from_le_bytes([a, b]) };
                if c < 0x80 && (c as u8).is_ascii_whitespace() {
                    continue;
                }
                return Some(c == u16::from(b'<'));
            }
            return non_si_sa();
        }
    }
    if inizio.len() < 3 && !tutto && [0xEF, 0xBB, 0xBF].starts_with(inizio) {
        return None;
    }
    let dopo_il_bom = inizio.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(inizio);
    match dopo_il_bom.iter().find(|c| !c.is_ascii_whitespace()) {
        Some(b'<') => Some(true),
        None => non_si_sa(),
        Some(_) if inizio.contains(&0) => Some(false),
        Some(_) => match std::str::from_utf8(inizio) {
            Ok(_) => non_si_sa(),
            // Un carattere tagliato dalla fine della finestra: fin qui è testo.
            Err(e) if e.error_len().is_none() && !tutto => non_si_sa(),
            Err(_) => Some(false),
        },
    }
}

/// I motivi dell'XML contati in una voce mentre passa, anche a cavallo fra un pezzo e l'altro.
///
/// Un elemento, nella forma solita, è «<» seguito da quello con cui comincia un nome (una
/// lettera, `_`, `:`), da `/`, `!` o `?`; in UTF-16 fra un carattere e l'altro c'è uno zero, e
/// conta anche così. Nei binari veri (immagini, video) capita di rado: in 40 MB di byte qualsiasi
/// circa 36.000 volte, contro tetti di milioni.
///
/// Ma il lettore dei motori (quick-xml) prende per elemento «<» seguito da qualunque cosa: «<1/>»
/// e «< />» fanno un nodo come gli altri (revisione dell'11/12). Contare ogni «<» non si può: i
/// byte di un'immagine ne hanno uno ogni 256, e una presentazione piena di foto supererebbe il
/// tetto. Allora la voce si guarda a finestre di 64 KiB: dove le coppie di «<» e «>» sono fitte
/// (più di una ogni 128 byte, il doppio di quello che capita nei byte qualsiasi) è marcatura, e
/// si contano tutte; altrove vale la forma solita. Un elemento vuole tutti e due i segni:
/// un'immagine tutta del grigio «<» non ne ha nessuno.
///
/// Un attributo è «=» seguito, dopo eventuali spazi (che il lettore accetta), da una virgoletta
/// o da un apice.
#[derive(Default)]
struct Motivi {
    prima: u8,
    /// Dopo un «=» e gli spazi (o gli zeri dell'UTF-16) che lo seguono: la virgoletta che arriva
    /// apre il valore di un attributo.
    dopo_uguale: bool,
    /// La finestra in corso: quanti byte, quanti «<», quanti «>», quanti elementi nella forma solita.
    byte: u64,
    aperti: u64,
    chiusi: u64,
    soliti: u64,
}

/// Quanti byte ha una finestra del conto degli elementi.
const FINESTRA_DEI_MOTIVI: u64 = 64 * 1024;
/// In una finestra con più di una coppia «<», «>» ogni tanti byte si contano tutte le coppie.
const BYTE_PER_COPPIA: u64 = 128;

impl Motivi {
    /// Gli elementi delle finestre che si chiudono in `pezzo` e gli attributi che cominciano in
    /// `pezzo` (o a cavallo con quello di prima).
    fn conta(&mut self, pezzo: &[u8]) -> (u64, u64) {
        let (mut elementi, mut attributi) = (0u64, 0u64);
        for &c in pezzo {
            if self.prima == b'<' && (c.is_ascii_alphabetic() || matches!(c, b'_' | b':' | b'/' | b'!' | b'?' | 0)) {
                self.soliti += 1;
            }
            match c {
                b'<' => self.aperti += 1,
                b'>' => self.chiusi += 1,
                _ => {}
            }
            if c == b'=' {
                self.dopo_uguale = true;
            } else if self.dopo_uguale {
                if matches!(c, b'"' | b'\'') {
                    attributi += 1;
                    self.dopo_uguale = false;
                } else if !(c.is_ascii_whitespace() || c == 0) {
                    self.dopo_uguale = false;
                }
            }
            self.prima = c;
            self.byte += 1;
            if self.byte == FINESTRA_DEI_MOTIVI {
                elementi += self.chiudi_la_finestra();
            }
        }
        (elementi, attributi)
    }

    /// Gli elementi della finestra in corso, che si chiude qui: alla fine di una finestra piena e
    /// alla fine della voce.
    fn chiudi_la_finestra(&mut self) -> u64 {
        let coppie = self.aperti.min(self.chiusi);
        let elementi = if coppie * BYTE_PER_COPPIA > self.byte { coppie.max(self.soliti) } else { self.soliti };
        (self.byte, self.aperti, self.chiusi, self.soliti) = (0, 0, 0, 0);
        elementi
    }
}

/// Controlla un archivio zip prima di un motore: le voci dichiarate, poi, con lo stesso lettore dei
/// motori, che le due intestazioni di ogni voce coincidano, i byte veri di ogni voce nei tetti del
/// suo genere e in quelli di tutto l'archivio, e gli elementi XML.
pub fn controlla(b: &[u8], tetti: &Tetti) -> Result<(), ErroreZip> {
    voci_dichiarate(b, tetti.voci)?;
    let mut archivio = zip::ZipArchive::new(std::io::Cursor::new(b)).map_err(|_| ErroreZip::NonValido)?;
    if archivio.len() as u64 > tetti.voci {
        return Err(ErroreZip::TroppeVoci);
    }
    // CVE-2026-115905: la verifica che zip aggiunge dalla 9.0.5 e che `ZipArchive` non fa da sé.
    // Legge solo le intestazioni (e cerca intestazioni locali negli spazi fra le voci), non
    // decomprime niente: va prima del conto.
    archivio.validate_header_consistency().map_err(|e| match e {
        zip::result::ZipError::Io(_) => ErroreZip::Rovinato,
        _ => ErroreZip::Incoerente,
    })?;
    let mut conto = Conto::default();
    for i in 0..archivio.len() {
        let voce = archivio.by_index(i).map_err(|e| match e {
            zip::result::ZipError::UnsupportedArchive(_) => ErroreZip::CompressioneIgnota,
            _ => ErroreZip::Rovinato,
        })?;
        conto.voce(voce, tetti)?;
    }
    Ok(())
}

/// Quello che si è contato finora in un archivio.
#[derive(Default)]
struct Conto {
    totale: u64,
    di_testo: u64,
    elementi: u64,
    attributi: u64,
}

impl Conto {
    /// Decomprime una voce in streaming, contando byte, elementi e attributi; si ferma appena un
    /// tetto è superato. Elementi e attributi si contano in ogni voce, anche in quelle che dai
    /// primi byte sembrano binarie (audit del 27/11, D1): che cosa leggere come XML lo decidono i
    /// motori dalle relazioni del pacchetto, non da come comincia la voce né dal suo nome.
    fn voce(&mut self, mut voce: impl Read, tetti: &Tetti) -> Result<(), ErroreZip> {
        let mut buffer = vec![0u8; 64 * 1024];
        let mut inizio: Vec<u8> = Vec::new();
        let mut testo: Option<bool> = None;
        let mut motivi = Motivi::default();
        let mut n = 0u64;
        loop {
            let k = match voce.read(&mut buffer) {
                Ok(0) => break,
                Ok(k) => k,
                Err(_) => return Err(ErroreZip::Rovinato),
            };
            let letti = &buffer[..k];
            if testo.is_none() {
                inizio.extend_from_slice(&letti[..k.min(INIZIO_DA_GUARDARE.saturating_sub(inizio.len()))]);
                testo = e_testo(&inizio, false);
            }
            n += k as u64;
            // Finché non si sa, vale il testo: il tetto più basso.
            let genere = testo.unwrap_or(true);
            let (elementi, attributi) = motivi.conta(letti);
            self.elementi += elementi;
            self.attributi += attributi;
            self.oltre(n, genere, tetti)?;
        }
        let genere = testo.or_else(|| e_testo(&inizio, true)).unwrap_or(true);
        // L'ultima finestra, che non è arrivata a riempirsi.
        self.elementi += motivi.chiudi_la_finestra();
        self.oltre(n, genere, tetti)?;
        self.totale += n;
        if genere {
            self.di_testo += n;
        }
        Ok(())
    }

    /// Una voce di `n` byte del genere dato, sopra quello già contato, supera un tetto?
    fn oltre(&self, n: u64, testo: bool, tetti: &Tetti) -> Result<(), ErroreZip> {
        if n > if testo { tetti.voce_testo } else { tetti.voce_binaria } {
            return Err(ErroreZip::VoceTroppoGrande);
        }
        if self.totale + n > tetti.totale || (testo && self.di_testo + n > tetti.totale_testo) {
            return Err(ErroreZip::TroppoGrande);
        }
        if self.elementi > tetti.elementi {
            return Err(ErroreZip::TroppiElementi);
        }
        if self.attributi > tetti.attributi {
            return Err(ErroreZip::TroppiAttributi);
        }
        Ok(())
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::io::Write;

    const MB: u64 = 1024 * 1024;
    /// I tetti dei documenti Word: tutte le voci come testo.
    const WORD: Tetti = Tetti {
        voci: 2_000,
        voce_testo: 32 * MB,
        voce_binaria: 32 * MB,
        totale_testo: 64 * MB,
        totale: 64 * MB,
        elementi: 2_000_000,
        attributi: 4_000_000,
    };
    /// I tetti delle presentazioni: le immagini e i video possono essere grandi, il testo no.
    const SLIDE: Tetti = Tetti {
        voci: 10_000,
        voce_testo: 32 * MB,
        voce_binaria: 256 * MB,
        totale_testo: 96 * MB,
        totale: 320 * MB,
        elementi: 2_000_000,
        attributi: 4_000_000,
    };
    const CENTRALE: [u8; 4] = [0x50, 0x4b, 0x01, 0x02];

    /// Un archivio con queste voci, compresse.
    fn archivio(voci: &[(&str, &[u8])]) -> Vec<u8> {
        archivio_con(voci, zip::CompressionMethod::Deflated)
    }

    fn archivio_con(voci: &[(&str, &[u8])], metodo: zip::CompressionMethod) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (nome, byte) in voci {
            let opzioni = zip::write::SimpleFileOptions::default().compression_method(metodo).large_file(byte.len() as u64 >= 0xFFFF_FFFF);
            z.start_file(*nome, opzioni).unwrap();
            z.write_all(byte).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    /// `n` byte di testo XML: «<» e poi spazi.
    fn xml(n: usize) -> Vec<u8> {
        let mut v = vec![b' '; n];
        v[0] = b'<';
        v
    }

    #[test]
    fn un_archivio_normale_passa() {
        let b = archivio(&[("a.xml", b"<a/>"), ("b.xml", &[b'x'; 10_000])]);
        assert_eq!(controlla(&b, &WORD), Ok(()));
        assert!(sembra_zip(&b));
    }

    #[test]
    fn troppe_voci_dichiarate() {
        let mut b = archivio(&[("a.xml", b"<a/>")]);
        // Fine dell'archivio che dichiara 60000 voci (e la directory centrale com'è).
        let n = b.len();
        b[n - 22 + 8..n - 22 + 12].copy_from_slice(&[0x60, 0xEA, 0x60, 0xEA]);
        assert_eq!(controlla(&b, &WORD), Err(ErroreZip::TroppeVoci));
        assert_eq!(controlla(&b, &SLIDE), Err(ErroreZip::TroppeVoci));
    }

    #[test]
    fn le_voci_dichiarate_si_contano_anche_a_pezzi() {
        const MIB: usize = 1 << 20;
        // Una fine d'archivio zip64 che dichiara 5.000 voci, messa a cavallo del confine fra il
        // primo e il secondo pezzo, in ogni posizione.
        for prima_del_confine in (0..=70).chain([MIB - 1, MIB]) {
            let mut b = vec![b'x'; 3 * MIB];
            let p = MIB - prima_del_confine;
            b[p..p + 4].copy_from_slice(&FINE64);
            b[p + 24..p + 32].copy_from_slice(&5_000u64.to_le_bytes());
            b[p + 32..p + 40].copy_from_slice(&5_000u64.to_le_bytes());
            assert_eq!(voci_dichiarate(&b, 2_000), Err(ErroreZip::TroppeVoci));
            assert_eq!(voci_dichiarate_nel_file(b.as_slice(), 2_000), Err(ErroreZip::TroppeVoci), "a {prima_del_confine} byte dal confine");
            assert_eq!(voci_dichiarate_nel_file(b.as_slice(), 10_000), Ok(()), "a {prima_del_confine} byte dal confine");
        }
        // Tagliata dalla fine del file: i campi che non ci sono non contano, come nel file intero.
        let mut b = vec![b'x'; MIB + 30];
        b[MIB..MIB + 4].copy_from_slice(&FINE64);
        assert_eq!(voci_dichiarate_nel_file(b.as_slice(), 2_000), voci_dichiarate(&b, 2_000));
        assert_eq!(voci_dichiarate_nel_file(&b""[..], 2_000), Ok(()));
        // Un archivio vero, con le voci dichiarate dalla fine normale.
        let voci: Vec<(String, &[u8])> = (0..30).map(|i| (format!("{i}.txt"), &b"x"[..])).collect();
        let voci: Vec<(&str, &[u8])> = voci.iter().map(|(n, b)| (n.as_str(), *b)).collect();
        let b = archivio(&voci);
        assert_eq!(voci_dichiarate_nel_file(b.as_slice(), 29), Err(ErroreZip::TroppeVoci));
        assert_eq!(voci_dichiarate_nel_file(b.as_slice(), 30), Ok(()));
    }

    #[test]
    fn troppe_voci_vere() {
        let nomi: Vec<String> = (0..2_001).map(|i| format!("v{i}")).collect();
        let voci: Vec<(&str, &[u8])> = nomi.iter().map(|n| (n.as_str(), &b""[..])).collect();
        assert_eq!(controlla(&archivio(&voci), &WORD), Err(ErroreZip::TroppeVoci));
        assert_eq!(controlla(&archivio(&voci[..2_000]), &WORD), Ok(()));
        assert_eq!(controlla(&archivio(&voci), &SLIDE), Ok(()));
    }

    #[test]
    fn una_voce_che_si_gonfia() {
        let zeri = vec![0u8; 33 * 1024 * 1024];
        let b = archivio(&[("word/document.xml", &zeri)]);
        assert!(b.len() < 1024 * 1024, "compressa è piccola: {}", b.len());
        assert_eq!(controlla(&b, &WORD), Err(ErroreZip::VoceTroppoGrande));
    }

    #[test]
    fn tante_voci_che_si_gonfiano() {
        let zeri = vec![0u8; 30 * 1024 * 1024];
        let b = archivio(&[("a", &zeri), ("b", &zeri), ("c", &zeri)]);
        assert_eq!(controlla(&b, &WORD), Err(ErroreZip::TroppoGrande));
    }

    /// Una voce che dichiara 10 byte ma ne dà 33 MB non passa. Se lo dice solo la directory, le due
    /// intestazioni non coincidono; se lo dicono tutte e due, zip 9 si ferma ai byte dichiarati con
    /// un errore, e così i motori.
    #[test]
    fn la_misura_dichiarata_non_conta() {
        let zeri = vec![0u8; 33 * 1024 * 1024];
        let mut b = archivio(&[("a", &zeri)]);
        let cd = b.windows(4).rposition(|w| w == CENTRALE).unwrap();
        b[cd + 24..cd + 28].copy_from_slice(&10u32.to_le_bytes());
        assert!(il_motore_la_apre(&b));
        assert_eq!(controlla(&b, &WORD), Err(ErroreZip::Incoerente));
        b[22..26].copy_from_slice(&10u32.to_le_bytes());
        assert!(il_motore_la_apre(&b));
        assert_eq!(controlla(&b, &WORD), Err(ErroreZip::Rovinato));
    }

    /// Un archivio che decompresso fa 33 MB di XML: oltre i tetti di una voce di testo di Word e
    /// delle presentazioni.
    fn bomba() -> Vec<u8> {
        archivio(&[("word/document.xml", &xml(33 * 1024 * 1024))])
    }

    fn il_motore_la_apre(b: &[u8]) -> bool {
        zip::ZipArchive::new(std::io::Cursor::new(b)).is_ok()
    }

    // Revisione del 31/10 (un documento interno di lavoro, punto 1): il controllo e il
    // lettore dei motori devono vedere lo stesso archivio.

    /// La misura della directory centrale (nella fine dell'archivio) a zero: zip non la usa.
    #[test]
    fn la_misura_della_directory_a_zero_non_salta_il_conto() {
        let mut b = bomba();
        let n = b.len();
        b[n - 22 + 12..n - 22 + 16].copy_from_slice(&0u32.to_le_bytes());
        assert!(il_motore_la_apre(&b));
        assert_eq!(controlla(&b, &WORD), Err(ErroreZip::VoceTroppoGrande));
        assert_eq!(controlla(&b, &SLIDE), Err(ErroreZip::VoceTroppoGrande));
    }

    /// Byte davanti all'archivio: zip trova da solo dove comincia.
    #[test]
    fn i_byte_davanti_non_saltano_il_conto() {
        let mut b = b"PK\x07\x08 qualcosa davanti".to_vec();
        b.extend(bomba());
        assert!(il_motore_la_apre(&b));
        assert_eq!(controlla(&b, &WORD), Err(ErroreZip::VoceTroppoGrande));
        assert_eq!(controlla(&b, &SLIDE), Err(ErroreZip::VoceTroppoGrande));
    }

    /// Byte dopo la fine dell'archivio, più dei 64 KB di un commento: se zip lo apre, si conta.
    #[test]
    fn i_byte_in_fondo_non_saltano_il_conto() {
        let mut b = bomba();
        b.extend(vec![b'x'; 70_000]);
        let atteso = if il_motore_la_apre(&b) { ErroreZip::VoceTroppoGrande } else { ErroreZip::NonValido };
        assert_eq!(controlla(&b, &WORD), Err(atteso));
    }

    /// zip legge il numero di voci a 8 byte dalla fine dell'archivio, non solo a 10.
    #[test]
    fn le_voci_dichiarate_si_leggono_dove_le_legge_zip() {
        let mut b = archivio(&[("a.xml", b"<a/>")]);
        let n = b.len();
        b[n - 22 + 8..n - 22 + 10].copy_from_slice(&60_000u16.to_le_bytes());
        assert_eq!(controlla(&b, &WORD), Err(ErroreZip::TroppeVoci));
    }

    const LOCALE: [u8; 4] = [0x50, 0x4b, 0x03, 0x04];

    fn u16_in(b: &[u8], i: usize) -> usize {
        u16::from_le_bytes([b[i], b[i + 1]]) as usize
    }

    fn u32_in(b: &[u8], i: usize) -> usize {
        u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize
    }

    /// Le voci della directory centrale di un archivio senza commento, dove le dice la fine
    /// dell'archivio: il primo byte e quello dopo l'ultimo di ognuna.
    fn voci_centrali(b: &[u8]) -> Vec<std::ops::Range<usize>> {
        let mut p = u32_in(b, b.len() - 22 + 16);
        let mut voci = Vec::new();
        while b[p..p + 4] == CENTRALE {
            let n = 46 + u16_in(b, p + 28) + u16_in(b, p + 30) + u16_in(b, p + 32);
            voci.push(p..p + n);
            p += n;
        }
        voci
    }

    /// Dove comincia l'intestazione locale della voce centrale `v`.
    fn locale(b: &[u8], v: &std::ops::Range<usize>) -> usize {
        let p = u32_in(b, v.start + 42);
        assert_eq!(b[p..p + 4], LOCALE);
        p
    }

    /// CVE-2026-115905 («zip cloaking», corretta in zip 9.0.5): ogni voce è scritta due volte,
    /// nell'intestazione locale davanti ai dati e nella directory centrale in fondo. `ZipArchive`,
    /// quello dei motori e del controllo, crede alla directory; chi legge l'archivio in fila (un
    /// antivirus, un'altra app a cui il documento si manda) crede alle intestazioni locali. Se le
    /// due non coincidono, lo stesso file è due documenti diversi. Tutti questi archivi il lettore
    /// dei motori li apre: il controllo li deve fermare prima.
    #[test]
    fn le_intestazioni_che_non_coincidono_non_passano() {
        let xml = b"<w:document><w:body>Dose 10 mg</w:body></w:document>";
        let normale = archivio_con(&[("word/document.xml", xml), ("word/settings.xml", b"<w:settings/>")], zip::CompressionMethod::Stored);
        assert_eq!(controlla(&normale, &WORD), Ok(()));
        let voci = voci_centrali(&normale);
        let (prima, seconda) = (&voci[0], &voci[1]);
        let mut casi: Vec<(&str, Vec<u8>)> = Vec::new();

        // Il nome nella directory dice una cosa, quello locale un'altra (lo stesso numero di byte,
        // così i dati restano dove sono).
        let mut b = normale.clone();
        let p = locale(&b, prima);
        b[p + 30..p + 30 + 17].copy_from_slice(b"word/malevolo.xml");
        casi.push(("nome locale diverso", b));
        let mut b = normale.clone();
        b[prima.start + 46..prima.start + 46 + 17].copy_from_slice(b"word/malevolo.xml");
        casi.push(("nome centrale diverso", b));

        // Il metodo di compressione e le misure: chi legge in fila decomprimerebbe altri byte.
        let mut b = normale.clone();
        let p = locale(&b, prima);
        b[p + 8..p + 10].copy_from_slice(&8u16.to_le_bytes());
        casi.push(("compressione locale diversa", b));
        let mut b = normale.clone();
        let p = locale(&b, prima);
        let corta = (u32_in(&b, p + 18) - 10) as u32;
        b[p + 18..p + 22].copy_from_slice(&corta.to_le_bytes());
        b[p + 22..p + 26].copy_from_slice(&corta.to_le_bytes());
        casi.push(("misura locale diversa", b));

        // Due voci con lo stesso nome, in tutte e due le intestazioni: `ZipArchive` ne tiene una.
        let mut b = normale.clone();
        let p = locale(&b, seconda);
        b[p + 30..p + 30 + 17].copy_from_slice(b"word/document.xml");
        b[seconda.start + 46..seconda.start + 46 + 17].copy_from_slice(b"word/document.xml");
        casi.push(("nome doppio", b));

        // Una voce che c'è nel file ma non nella directory: si toglie la sua riga dalla directory e
        // la fine dell'archivio conta una voce in meno.
        let mut b = normale.clone();
        let n = seconda.len();
        b.drain(seconda.clone());
        let fine = b.len() - 22;
        b[fine + 8..fine + 10].copy_from_slice(&1u16.to_le_bytes());
        b[fine + 10..fine + 12].copy_from_slice(&1u16.to_le_bytes());
        let misura = (u32_in(&b, fine + 12) - n) as u32;
        b[fine + 12..fine + 16].copy_from_slice(&misura.to_le_bytes());
        casi.push(("voce fuori dalla directory", b));

        let mut passano = Vec::new();
        for (caso, b) in &casi {
            assert!(il_motore_la_apre(b), "{caso}: il lettore dei motori non la apre");
            let (word, slide) = (controlla(b, &WORD), controlla(b, &SLIDE));
            if word != Err(ErroreZip::Incoerente) || slide != Err(ErroreZip::Incoerente) {
                passano.push(format!("{caso}: {word:?}, {slide:?}"));
            }
        }
        assert!(passano.is_empty(), "il controllo non le ferma: {passano:#?}");
    }

    /// Milioni di paragrafi vuoti stanno in pochi MB e in memoria diventano gigabyte.
    #[test]
    fn troppi_elementi() {
        let pochi = b"<p/>".repeat(1_000_000);
        assert_eq!(controlla(&archivio(&[("word/document.xml", &pochi)]), &WORD), Ok(()));
        let troppi = b"<p/>".repeat(2_000_001);
        assert_eq!(controlla(&archivio(&[("word/document.xml", &troppi)]), &WORD), Err(ErroreZip::TroppiElementi));
    }

    #[test]
    fn spazzatura_non_e_un_archivio() {
        assert_eq!(controlla(b"PK\x03\x04 niente", &WORD), Err(ErroreZip::NonValido));
        assert_eq!(controlla(&[], &WORD), Err(ErroreZip::NonValido));
        assert!(!sembra_zip(b"niente"));
    }

    /// Nelle presentazioni un'immagine o un video grandi passano, il testo grande no: un XML si
    /// riconosce dal contenuto, anche chiamato come un'immagine, anche non compresso.
    #[test]
    fn testo_e_binario_hanno_tetti_diversi() {
        let video = vec![0u8; 40 * 1024 * 1024];
        assert_eq!(controlla(&archivio(&[("ppt/media/media1.mp4", &video)]), &SLIDE), Ok(()));
        let grande = xml(33 * 1024 * 1024);
        assert_eq!(controlla(&archivio(&[("ppt/slides/slide1.xml", &grande)]), &SLIDE), Err(ErroreZip::VoceTroppoGrande));
        assert_eq!(controlla(&archivio(&[("ppt/media/image1.png", &grande)]), &SLIDE), Err(ErroreZip::VoceTroppoGrande));
        assert_eq!(
            controlla(&archivio_con(&[("ppt/media/image2.png", &grande)], zip::CompressionMethod::Stored), &SLIDE),
            Err(ErroreZip::VoceTroppoGrande)
        );
        // Quattro parti di testo da 30 MB: ognuna va, tutte insieme superano i 96 MB.
        let trenta = xml(30 * 1024 * 1024);
        let quattro: Vec<(String, &[u8])> = (0..4).map(|i| (format!("ppt/slides/slide{i}.xml"), trenta.as_slice())).collect();
        let quattro: Vec<(&str, &[u8])> = quattro.iter().map(|(n, b)| (n.as_str(), *b)).collect();
        assert_eq!(controlla(&archivio(&quattro), &SLIDE), Err(ErroreZip::TroppoGrande));
        assert_eq!(controlla(&archivio(&quattro[..3]), &SLIDE), Ok(()));
    }

    /// Audit del 27/11, D1: i tetti dell'XML valgono per come i motori leggono, non per come
    /// comincia la voce. I loro lettori saltano quello che c'è prima del primo elemento e non
    /// guardano che cosa dice il nome: una voce che cominciava con una lettera, o con la firma di
    /// un'immagine, contava come binaria (tetti alti, elementi non contati) e poi si leggeva come
    /// XML. E gli attributi non si contavano affatto: un elemento solo con milioni di attributi
    /// passava.
    #[test]
    fn audit_d1_l_xml_si_conta_comunque_cominci_e_con_gli_attributi() {
        let di = |nome: &str, byte: &[u8]| controlla(&archivio(&[(nome, byte)]), &SLIDE);
        let tre_milioni = "<p/>".repeat(3_000_000);
        // Una lettera prima dell'elemento radice.
        let dopo_una_lettera = [b"x<p:sld>".as_slice(), tre_milioni.as_bytes()].concat();
        assert_eq!(di("ppt/slides/slide1.xml", &dopo_una_lettera), Err(ErroreZip::TroppiElementi));
        // La firma di un'immagine davanti, e il nome di un'immagine.
        let dopo_una_firma = [b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice(), tre_milioni.as_bytes()].concat();
        assert_eq!(di("ppt/media/image1.png", &dopo_una_firma), Err(ErroreZip::TroppiElementi));
        // In UTF-16 gli elementi si contano lo stesso.
        let in_utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("<a>".repeat(2_500_000).encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(di("ppt/slides/slide1.xml", &in_utf16), Err(ErroreZip::TroppiElementi));
        // Un elemento solo, con cinque milioni di attributi (25 MB): con le virgolette e con gli apici.
        for attributo in [" a=\"\"", " a=''"] {
            let attributi = [b"<p:sld".as_slice(), attributo.repeat(5_000_000).as_bytes(), b"/>"].concat();
            assert_eq!(di("ppt/slides/slide1.xml", &attributi), Err(ErroreZip::TroppiAttributi), "{attributo}");
        }
        let attributi_in_utf16: Vec<u8> =
            [0xFF, 0xFE].into_iter().chain(format!("<a{}/>", " b=\"\"".repeat(4_100_000)).encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert!(attributi_in_utf16.len() < 96 * MB as usize);
        let in_tre_voci: Vec<(String, &[u8])> =
            attributi_in_utf16.chunks(30 * MB as usize).enumerate().map(|(i, b)| (format!("ppt/slides/slide{i}.xml"), b)).collect();
        let in_tre_voci: Vec<(&str, &[u8])> = in_tre_voci.iter().map(|(n, b)| (n.as_str(), *b)).collect();
        assert_eq!(controlla(&archivio(&in_tre_voci), &SLIDE), Err(ErroreZip::TroppiAttributi));
        // Del testo che non comincia con «<» ha il tetto del testo, non quello dei binari.
        assert_eq!(di("ppt/media/media1.bin", &vec![b'x'; 33 * MB as usize]), Err(ErroreZip::VoceTroppoGrande));

        // Revisione dell'11/12: il lettore dei motori (quick-xml) prende per elemento «<» seguito
        // da qualunque cosa, anche da una cifra o da uno spazio, e accetta gli spazi attorno
        // all'uguale di un attributo. Il conto guardava solo le forme solite, e così «<1/>» e
        // « a= ""» passavano a milioni. Anche con due byte davanti che fanno sembrare la voce
        // un binario.
        for elemento in ["<1/>", "< />", "<é/>"] {
            let strani = elemento.repeat(3_000_000);
            assert_eq!(di("ppt/slides/slide1.xml", strani.as_bytes()), Err(ErroreZip::TroppiElementi), "{elemento}");
            let dopo_uno_zero = [b"x\0".as_slice(), strani.as_bytes()].concat();
            assert_eq!(di("ppt/slides/slide1.xml", &dopo_uno_zero), Err(ErroreZip::TroppiElementi), "{elemento} dopo uno zero");
        }
        for attributo in [" a= \"\"", " a =\t''", " a\n=\n\"\""] {
            let attributi = [b"x\0<p:sld".as_slice(), attributo.repeat(4_100_000).as_bytes(), b"/>"].concat();
            assert_eq!(di("ppt/slides/slide1.xml", &attributi), Err(ErroreZip::TroppiAttributi), "{attributo:?}");
        }

        // I binari veri passano come prima. Byte vari (un video, un'immagine compressa): i motivi
        // dell'XML ci capitano di rado.
        let mut seme = 0x9E37_79B9u32;
        let vari: Vec<u8> = (0..40 * MB as usize)
            .map(|_| {
                seme ^= seme << 13;
                seme ^= seme >> 17;
                seme ^= seme << 5;
                (seme >> 8) as u8
            })
            .collect();
        let senza_compressione = |nome: &str, byte: &[u8]| controlla(&archivio_con(&[(nome, byte)], zip::CompressionMethod::Stored), &SLIDE);
        assert_eq!(senza_compressione("ppt/media/media1.mp4", &vari), Ok(()));
        // Un'immagine non compressa tutta dello stesso grigio, che è il byte «<»: nessun elemento.
        let grigia = [b"BM\0\0".as_slice(), &vec![b'<'; 40 * MB as usize]].concat();
        assert_eq!(senza_compressione("ppt/media/image1.bmp", &grigia), Ok(()));
        // E un documento grande vero: 650.000 elementi e 440.000 attributi, il massimo trovato
        // fra 817 documenti veri (misura dell'11/12/2026).
        let grande = format!("<w:document>{}{}</w:document>", "<w:p w:a=\"1\"/>".repeat(440_000), "<w:r/>".repeat(210_000));
        assert_eq!(controlla(&archivio(&[("word/document.xml", grande.as_bytes())]), &WORD), Ok(()));
    }

    #[test]
    fn il_testo_si_riconosce_dai_primi_byte() {
        assert_eq!(e_testo(b"<?xml version", false), Some(true));
        assert_eq!(e_testo(b"  \r\n\t<a/>", false), Some(true));
        assert_eq!(e_testo(&[0xEF, 0xBB, 0xBF, b'<'], false), Some(true));
        assert_eq!(e_testo(&[0xFE, 0xFF, 0x00, b'<'], false), Some(true));
        assert_eq!(e_testo(&[0xFF, 0xFE, b' ', 0x00, b'<', 0x00], false), Some(true));
        assert_eq!(e_testo(&[0x00, b'<', 0x00, b'?'], false), Some(true));
        // Un audio che comincia come un BOM UTF-16 ma poi non ha «<».
        assert_eq!(e_testo(&[0xFF, 0xFE, 0x12, 0x34], false), Some(false));
        assert_eq!(e_testo(&[0xFF, 0xFE, 0x20], false), None);
        assert_eq!(e_testo(&[0x89, b'P', b'N', b'G'], false), Some(false));
        assert_eq!(e_testo(&[0xFF, 0xD8, 0xFF], false), Some(false));
        // Pochi byte che potrebbero essere l'inizio di un BOM, o soli spazi: non si sa ancora.
        assert_eq!(e_testo(&[0xEF, 0xBB], false), None);
        assert_eq!(e_testo(b"   ", false), None);
        assert_eq!(e_testo(b"   ", true), Some(true));
        assert_eq!(e_testo(b"", true), Some(true));
        // Audit del 27/11, D1: testo che non comincia con «<» (i lettori dei motori saltano
        // quello che c'è prima del primo elemento).
        assert_eq!(e_testo(b"x<p:sld>", true), Some(true));
        assert_eq!(e_testo(b"x<p:sld>", false), None, "pochi byte: potrebbe arrivare altro");
        assert_eq!(e_testo(&[b'x'; INIZIO_DA_GUARDARE], false), Some(true));
        assert_eq!(e_testo("application/vnd.oasis.opendocument.text".as_bytes(), true), Some(true));
        assert_eq!(e_testo("perché <a/>".as_bytes(), true), Some(true));
        // Un carattere tagliato dalla fine della finestra è ancora testo; uno sbagliato no.
        let mut tagliato = vec![b'x'; INIZIO_DA_GUARDARE - 1];
        tagliato.push(0xC3);
        assert_eq!(e_testo(&tagliato, false), Some(true));
        assert_eq!(e_testo(&[b'x', 0xC3], true), Some(false));
        assert_eq!(e_testo(&[b'x', 0xFF, b'<'], true), Some(false));
        assert_eq!(e_testo(b"BM\0\0<<<<", true), Some(false), "un byte a zero: binario");
    }

    /// Il conto di un testo dato in questi pezzi, con l'ultima finestra chiusa.
    fn motivi_di(pezzi: &[&[u8]]) -> (u64, u64) {
        let mut m = Motivi::default();
        let (mut elementi, mut attributi) = (0, 0);
        for pezzo in pezzi {
            let (e, a) = m.conta(pezzo);
            elementi += e;
            attributi += a;
        }
        (elementi + m.chiudi_la_finestra(), attributi)
    }

    #[test]
    fn i_motivi_dell_xml_si_contano_anche_a_cavallo_dei_pezzi() {
        let testo = "<a b=\"1\" c='2'><d/></a><!-- e --><?f?> 3 < 4 = \"5\"";
        let tutto = motivi_di(&[testo.as_bytes()]);
        assert_eq!(tutto, (5, 3), "cinque elementi (sei «<», ma «< 4» non ha il suo «>»); tre attributi, anche «= \"5\"» con lo spazio");
        // Spezzato in ogni punto, e un byte alla volta: lo stesso conto.
        for taglio in 0..testo.len() {
            assert_eq!(motivi_di(&[&testo.as_bytes()[..taglio], &testo.as_bytes()[taglio..]]), tutto, "tagliato a {taglio}");
        }
        let uno_alla_volta: Vec<&[u8]> = testo.as_bytes().chunks(1).collect();
        assert_eq!(motivi_di(&uno_alla_volta), tutto);
        // In UTF-16 fra un carattere e l'altro c'è uno zero: lì conta ogni «<» (anche «< 4», che
        // in un XML vero non può esserci), per prudenza.
        let utf16: Vec<u8> = testo.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(motivi_di(&[&utf16]), (6, 3));
        let utf16: Vec<u8> = testo.encode_utf16().flat_map(u16::to_be_bytes).collect();
        assert_eq!(motivi_di(&[&utf16]), (6, 3));
        // La marcatura rada si conta nella forma solita; quella fitta tutta, anche se strana; i
        // soli «<», senza «>», non sono elementi.
        let rada = format!("<a>{}</a>", "x".repeat(4_000));
        assert_eq!(motivi_di(&[rada.as_bytes()]).0, 2);
        assert_eq!(motivi_di(&["<1/>< />".repeat(1_000).as_bytes()]).0, 2_000);
        assert_eq!(motivi_di(&[&[b'<'; 100_000]]).0, 0);
        // A cavallo di due finestre il conto non perde niente.
        let lungo = "<p/>".repeat(40_000);
        assert_eq!(motivi_di(&[lungo.as_bytes()]).0, 40_000);
    }
}
