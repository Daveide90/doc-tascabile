//! Che archivio è un file: si guarda il contenuto, non il nome (compito 5).

use std::io::{self, Read};
use std::path::Path;

/// Un formato di archivio o di compressione.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Formato {
    Zip,
    Tar,
    /// Un tar compresso con gzip (`.tar.gz`, `.tgz`).
    TarGz,
    /// Un file solo compresso con gzip.
    Gz,
    SetteZip,
    Xz,
    TarXz,
    Bz2,
    TarBz2,
    Zst,
    TarZst,
    Rar,
}

impl Formato {
    /// Questa versione dell'app lo apre. Gli altri si riconoscono, per dirlo con la frase giusta.
    pub fn si_apre(self) -> bool {
        matches!(self, Formato::Zip | Formato::Tar | Formato::TarGz | Formato::Gz)
    }

    /// Il nome da dire: «zip», «tar.gz», «7z».
    pub fn nome(self) -> &'static str {
        match self {
            Formato::Zip => "zip",
            Formato::Tar => "tar",
            Formato::TarGz => "tar.gz",
            Formato::Gz => "gz",
            Formato::SetteZip => "7z",
            Formato::Xz => "xz",
            Formato::TarXz => "tar.xz",
            Formato::Bz2 => "bz2",
            Formato::TarBz2 => "tar.bz2",
            Formato::Zst => "zst",
            Formato::TarZst => "tar.zst",
            Formato::Rar => "rar",
        }
    }
}

/// Le estensioni dei file che il gestore tratta da archivi (senza guardare maiuscole e minuscole).
/// I documenti Office sono zip anche loro, ma restano documenti: li apre il loro motore.
pub const ESTENSIONI_ARCHIVIO: &[&str] = &["zip", "tar", "gz", "tgz", "7z", "xz", "txz", "bz2", "tbz2", "zst", "tzst", "rar"];

/// Quanti byte dell'inizio di un file bastano a [`formato`].
pub const INIZIO_PER_IL_FORMATO: usize = 64 * 1024;

/// Il nome finisce come un archivio: decide l'icona e che cosa fa un tocco. Che archivio è
/// davvero lo dice [`formato`], dal contenuto.
pub fn e_un_archivio(nome: &str) -> bool {
    nome.rsplit_once('.').is_some_and(|(base, estensione)| !base.is_empty() && ESTENSIONI_ARCHIVIO.iter().any(|e| estensione.eq_ignore_ascii_case(e)))
}

/// Il formato dai primi byte del file (ne bastano [`INIZIO_PER_IL_FORMATO`]). Il nome serve solo
/// per i formati compressi di cui non si riesce a guardare dentro: dice se dentro c'è un tar.
pub fn formato(nome: &str, inizio: &[u8]) -> Option<Formato> {
    let con_tar = |col_tar: Formato, senza: Formato| if il_nome_dice_tar(nome) { col_tar } else { senza };
    if inizio.starts_with(b"PK\x03\x04") || inizio.starts_with(b"PK\x05\x06") {
        Some(Formato::Zip)
    } else if inizio.starts_with(&[0x1F, 0x8B]) {
        Some(match tar_dentro_il_gz(inizio) {
            Some(true) => Formato::TarGz,
            Some(false) => Formato::Gz,
            None => con_tar(Formato::TarGz, Formato::Gz),
        })
    } else if inizio.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        Some(Formato::SetteZip)
    } else if inizio.starts_with(&[0xFD, b'7', b'z', b'X', b'Z', 0x00]) {
        Some(con_tar(Formato::TarXz, Formato::Xz))
    } else if inizio.starts_with(b"BZh") && inizio.get(3).is_some_and(|livello| (b'1'..=b'9').contains(livello)) {
        Some(con_tar(Formato::TarBz2, Formato::Bz2))
    } else if inizio.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
        Some(con_tar(Formato::TarZst, Formato::Zst))
    } else if inizio.starts_with(b"Rar!\x1A\x07") {
        Some(Formato::Rar)
    } else if sembra_tar(inizio) {
        Some(Formato::Tar)
    } else {
        None
    }
}

/// Il formato di un file del disco.
pub fn formato_del_file(file: &Path) -> io::Result<Option<Formato>> {
    let mut inizio = Vec::with_capacity(INIZIO_PER_IL_FORMATO);
    std::fs::File::open(file)?.take(INIZIO_PER_IL_FORMATO as u64).read_to_end(&mut inizio)?;
    let nome = file.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    Ok(formato(&nome, &inizio))
}

/// Il nome dice che dentro il file compresso c'è un tar: «.tar.xz», «.tgz», «.tbz2»...
fn il_nome_dice_tar(nome: &str) -> bool {
    let nome = nome.to_ascii_lowercase();
    let Some((base, estensione)) = nome.rsplit_once('.') else { return false };
    base.ends_with(".tar") || matches!(estensione, "tgz" | "txz" | "tbz" | "tbz2" | "tzst")
}

/// Dentro il gzip c'è un tar: si decomprime il primo blocco. `None` se dai byte che ci sono non
/// si riesce a decomprimerlo.
fn tar_dentro_il_gz(inizio: &[u8]) -> Option<bool> {
    let mut blocco = Vec::with_capacity(BLOCCO);
    match flate2::read::GzDecoder::new(inizio).take(BLOCCO as u64).read_to_end(&mut blocco) {
        Ok(_) => Some(sembra_tar(&blocco)),
        // Un errore dopo un blocco intero non cambia la risposta; prima, non si sa.
        Err(_) if blocco.len() == BLOCCO => Some(sembra_tar(&blocco)),
        Err(_) => None,
    }
}

/// Un blocco di un tar.
const BLOCCO: usize = 512;

/// I byte cominciano con l'intestazione di una voce tar: c'è la firma «ustar», oppure (i tar più
/// vecchi non ce l'hanno) torna la somma di controllo dell'intestazione.
fn sembra_tar(inizio: &[u8]) -> bool {
    let Some(blocco) = inizio.get(..BLOCCO) else { return false };
    if blocco[0] == 0 {
        return false;
    }
    if &blocco[257..262] == b"ustar" {
        return true;
    }
    // La somma: tutti i byte dell'intestazione, col campo della somma contato come otto spazi; è
    // scritta in ottale, fra spazi e zeri.
    let scritta = blocco[148..156]
        .iter()
        .filter(|c| c.is_ascii_digit())
        .try_fold(0u32, |somma, c| if *c < b'8' { Some(somma * 8 + u32::from(c - b'0')) } else { None });
    let cifre = blocco[148..156].iter().all(|c| c.is_ascii_digit() || *c == b' ' || *c == 0);
    let vera: u32 = blocco.iter().enumerate().map(|(i, c)| if (148..156).contains(&i) { 32 } else { u32::from(*c) }).sum();
    cifre && scritta == Some(vera)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::archivi::prova::{gz_di, tar_con, zip_con};
    use crate::prova::{cartella_di_prova, scrivi};

    #[test]
    fn riconosce_i_formati_dai_primi_byte() {
        let tar = tar_con(&[("a.txt", b"ciao")]);
        assert_eq!(formato("x", &zip_con(&[("a.txt", b"ciao")])), Some(Formato::Zip));
        assert_eq!(formato("x", &zip_con(&[])), Some(Formato::Zip), "uno zip vuoto");
        assert_eq!(formato("x", &tar), Some(Formato::Tar));
        assert_eq!(formato("x", &gz_di(b"ciao", None)), Some(Formato::Gz));
        assert_eq!(formato("x", &gz_di(&tar, None)), Some(Formato::TarGz));
        // Gli altri dalle loro firme.
        let con_firma = |firma: &[u8]| [firma, &[0u8; 600][..]].concat();
        assert_eq!(formato("x", &con_firma(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C])), Some(Formato::SetteZip));
        assert_eq!(formato("x", &con_firma(&[0xFD, b'7', b'z', b'X', b'Z', 0x00])), Some(Formato::Xz));
        assert_eq!(formato("x", &con_firma(b"BZh9")), Some(Formato::Bz2));
        assert_eq!(formato("x", &con_firma(&[0x28, 0xB5, 0x2F, 0xFD])), Some(Formato::Zst));
        assert_eq!(formato("x", &con_firma(b"Rar!\x1A\x07\x00")), Some(Formato::Rar));
        assert_eq!(formato("x", &con_firma(b"Rar!\x1A\x07\x01\x00")), Some(Formato::Rar), "il rar dalla versione 5");
    }

    #[test]
    fn un_gz_con_dentro_un_tar_e_un_tar_gz() {
        let tar = tar_con(&[("Referti/esame.pdf", &[7u8; 5000])]);
        // Conta quello che c'è dentro, comunque si chiami.
        assert_eq!(formato("referti.gz", &gz_di(&tar, None)), Some(Formato::TarGz));
        assert_eq!(formato("appunti.tar.gz", &gz_di(b"solo testo", None)), Some(Formato::Gz));
        assert_eq!(formato("vuoto.tgz", &gz_di(b"", None)), Some(Formato::Gz));
        // Un gz di cui si vede solo l'inizio, troppo poco per decomprimere: vale il nome.
        let inizio = &gz_di(&tar, None)[..12];
        assert_eq!(formato("referti.tar.gz", inizio), Some(Formato::TarGz));
        assert_eq!(formato("referti.TGZ", inizio), Some(Formato::TarGz));
        assert_eq!(formato("referti.gz", inizio), Some(Formato::Gz));
    }

    #[test]
    fn conta_il_contenuto_non_il_nome() {
        let zip = zip_con(&[("a.txt", b"ciao")]);
        assert_eq!(formato("archivio.7z", &zip), Some(Formato::Zip));
        assert_eq!(formato("archivio.tar.gz", &zip), Some(Formato::Zip));
        assert_eq!(formato("bolletta.zip", b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n1 0 obj"), None, "un PDF chiamato .zip");
        assert_eq!(formato("appunti.zip", b"solo testo"), None);
        assert_eq!(formato("vuoto.zip", b""), None);
        assert_eq!(formato("corto.tar", &[0u8; 100]), None);
        assert_eq!(formato("zeri.tar", &[0u8; 2048]), None, "blocchi di zeri non sono un tar");
        assert_eq!(formato("BZh", b"BZhx e poi altro"), None);
    }

    #[test]
    fn un_tar_vecchio_senza_ustar_si_riconosce_dalla_somma() {
        let mut h = tar::Header::new_old();
        h.set_path("appunti.txt").unwrap();
        h.set_size(4);
        h.set_mode(0o644);
        h.set_cksum();
        let mut tar = tar::Builder::new(Vec::new());
        tar.append(&h, &b"ciao"[..]).unwrap();
        let tar = tar.into_inner().unwrap();
        assert_ne!(&tar[257..262], b"ustar");
        assert_eq!(formato("vecchio", &tar), Some(Formato::Tar));
        // Con un byte cambiato la somma non torna più.
        let mut rotto = tar.clone();
        rotto[0] ^= 0x20;
        assert_eq!(formato("vecchio.tar", &rotto), None);
    }

    #[test]
    fn i_formati_della_fase_4_si_riconoscono_ma_non_si_aprono_ancora() {
        let con_firma = |firma: &[u8]| [firma, &[0u8; 600][..]].concat();
        let (xz, bz2, zst) = (con_firma(&[0xFD, b'7', b'z', b'X', b'Z', 0x00]), con_firma(b"BZh9"), con_firma(&[0x28, 0xB5, 0x2F, 0xFD]));
        // Che dentro ci sia un tar, per ora lo dice il nome.
        for (nome, byte, atteso) in [
            ("a.tar.xz", &xz, Formato::TarXz),
            ("a.txz", &xz, Formato::TarXz),
            ("a.xz", &xz, Formato::Xz),
            ("a.tar.bz2", &bz2, Formato::TarBz2),
            ("a.TBZ2", &bz2, Formato::TarBz2),
            ("a.bz2", &bz2, Formato::Bz2),
            ("a.tar.zst", &zst, Formato::TarZst),
            ("a.tzst", &zst, Formato::TarZst),
            ("a.zst", &zst, Formato::Zst),
        ] {
            assert_eq!(formato(nome, byte), Some(atteso), "{nome}");
            assert!(!atteso.si_apre(), "{nome}");
        }
        assert!(!Formato::SetteZip.si_apre() && !Formato::Rar.si_apre());
        for f in [Formato::Zip, Formato::Tar, Formato::TarGz, Formato::Gz] {
            assert!(f.si_apre(), "{}", f.nome());
        }
    }

    #[test]
    fn gli_archivi_dal_nome() {
        for nome in [
            "a.zip",
            "A.ZIP",
            "a.tar",
            "a.tar.gz",
            "a.tgz",
            "a.7z",
            "a.xz",
            "a.txz",
            "a.bz2",
            "a.tbz2",
            "a.zst",
            "a.tzst",
            "a.rar",
            "Referti 2026.Zip",
        ] {
            assert!(e_un_archivio(nome), "{nome}");
        }
        // I documenti Office sono zip, ma restano documenti; un nome che è solo l'estensione no.
        for nome in ["a.docx", "a.xlsx", "a.pptx", "a.odt", "a.pdf", "zip", ".zip", "a.zip.pdf", "a", ""] {
            assert!(!e_un_archivio(nome), "{nome}");
        }
        for estensione in ESTENSIONI_ARCHIVIO {
            assert_eq!(crate::tipo_da_nome(&format!("a.{estensione}")), crate::Tipo::Archivio, "{estensione}: non è un documento");
        }
    }

    #[test]
    fn il_formato_di_un_file_del_disco() {
        let d = cartella_di_prova("archivi-formato-del-file");
        let grande = [gz_di(&tar_con(&[("a.bin", &[1u8; 300_000])]), None), vec![0u8; 100_000]].concat();
        assert_eq!(formato_del_file(&scrivi(&d.join("grande.tgz"), &grande)).unwrap(), Some(Formato::TarGz));
        assert_eq!(formato_del_file(&scrivi(&d.join("a.zip"), &zip_con(&[("a", b"a")]))).unwrap(), Some(Formato::Zip));
        assert_eq!(formato_del_file(&scrivi(&d.join("testo.zip"), b"ciao")).unwrap(), None);
        assert_eq!(formato_del_file(&d.join("non-c-e.zip")).unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
