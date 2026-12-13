//! I nomi delle voci di un archivio, resi sicuri prima di scrivere (compito 6).

use std::path::PathBuf;

/// Quanti livelli di cartelle può avere una voce.
const LIVELLI: usize = 64;

/// Il nome di file più lungo che ext4 e f2fs accettano, in byte.
const BYTE_PER_PARTE: usize = 255;

/// I caratteri che la memoria condivisa di Android (e le schede FAT) non accettano in un nome.
const VIETATI: [char; 7] = [':', '*', '?', '"', '<', '>', '|'];

/// Il percorso dove scrivere una voce, da dentro la cartella dell'estrazione, se il suo nome è
/// sicuro: fatto solo di nomi normali, senza niente che porti fuori («zip slip»).
///
/// Non passano: i percorsi assoluti (`/etc/passwd`, `\\server\x`), i dischi di Windows (`C:\x`),
/// ogni «..» (anche `a/../b`: un archivio onesto non ne ha bisogno), i nomi con uno zero dentro,
/// quelli vuoti, quelli con più di 64 livelli o con un pezzo oltre i 255 byte.
/// Si sistemano: la barra rovescia diventa una barra (gli zip fatti su Windows), «.» e le barre
/// doppie spariscono, i caratteri di controllo e quelli che Android non accetta diventano «_».
/// Diventano «_» anche i caratteri che non si vedono e quelli che invertono la direzione del testo
/// (revisione dell'11/12): con loro un `.apk` si legge come un `.pdf`, e due nomi diversi
/// sembrano uguali. Il legamento a larghezza zero resta: serve a scrivere in persiano.
pub fn nome_sicuro(nome: &str) -> Option<PathBuf> {
    if nome.contains('\0') {
        return None;
    }
    let nome = nome.replace('\\', "/");
    if nome.starts_with('/') {
        return None;
    }
    let mut sicuro = PathBuf::new();
    let mut livelli = 0;
    for (posto, parte) in nome.split('/').enumerate() {
        if parte.is_empty() || parte == "." {
            continue;
        }
        let disco = posto == 0 && parte.len() == 2 && parte.ends_with(':') && parte.as_bytes()[0].is_ascii_alphabetic();
        if parte == ".." || disco {
            return None;
        }
        let pulita: String =
            parte.chars().map(|c| if c.is_control() || VIETATI.contains(&c) || crate::nomi::invisibile(c) { '_' } else { c }).collect();
        livelli += 1;
        if pulita.len() > BYTE_PER_PARTE || livelli > LIVELLI {
            return None;
        }
        sicuro.push(pulita);
    }
    (livelli > 0).then_some(sicuro)
}

#[cfg(test)]
mod test {
    use super::*;
    use std::path::Path;

    #[test]
    fn i_nomi_normali_passano() {
        for (nome, atteso) in [
            ("a.txt", "a.txt"),
            ("a/b.txt", "a/b.txt"),
            ("Referti/2026/esame.pdf", "Referti/2026/esame.pdf"),
            ("Übergabe/è così – «bozza».docx", "Übergabe/è così – «bozza».docx"),
            (".nascosto", ".nascosto"),
            ("due  spazi.txt", "due  spazi.txt"),
            ("cartella/", "cartella"),
            ("a//b", "a/b"),
            ("./a/./b", "a/b"),
            ("a/...", "a/..."),
        ] {
            assert_eq!(nome_sicuro(nome).as_deref(), Some(Path::new(atteso)), "{nome:?}");
        }
    }

    #[test]
    fn zip_slip_non_passa() {
        for nome in [
            "../x",
            "a/../../x",
            "a/../b",
            "a/..",
            "..",
            "/etc/passwd",
            "//etc/passwd",
            "C:\\x",
            "c:/x",
            "C:",
            "\\\\server\\x",
            "\\x",
            "..\\x",
            "a\\..\\..\\x",
            "",
            "/",
            ".",
            "./",
            "\\",
        ] {
            assert_eq!(nome_sicuro(nome), None, "{nome:?}");
        }
    }

    #[test]
    fn le_barre_rovesce_diventano_barre() {
        assert_eq!(nome_sicuro("a\\b\\c.txt").as_deref(), Some(Path::new("a/b/c.txt")));
        assert_eq!(nome_sicuro("Referti\\2026/esame.pdf").as_deref(), Some(Path::new("Referti/2026/esame.pdf")));
    }

    #[test]
    fn nul_e_controlli() {
        assert_eq!(nome_sicuro("a\0b"), None);
        assert_eq!(nome_sicuro("a\0/../../x"), None);
        assert_eq!(nome_sicuro("a\x07b\x7F.txt").as_deref(), Some(Path::new("a_b_.txt")));
        assert_eq!(nome_sicuro("riga\nnuova.txt").as_deref(), Some(Path::new("riga_nuova.txt")));
        // I caratteri che la memoria condivisa di Android non accetta nei nomi: senza cambiarli,
        // un solo file così fermerebbe tutta l'estrazione.
        assert_eq!(nome_sicuro("a:b?*\"<>|.txt").as_deref(), Some(Path::new("a_b______.txt")));
        // Solo il primo pezzo può essere un disco di Windows; dopo, i due punti sono un carattere.
        assert_eq!(nome_sicuro("a/C:/x").as_deref(), Some(Path::new("a/C_/x")));
        assert_eq!(nome_sicuro("C:file.txt").as_deref(), Some(Path::new("C_file.txt")));
    }

    #[test]
    fn troppo_profondo_o_troppo_lungo_non_passa() {
        let profondo = |livelli: usize| vec!["a"; livelli].join("/");
        assert!(nome_sicuro(&profondo(64)).is_some());
        assert_eq!(nome_sicuro(&profondo(65)), None);
        assert!(nome_sicuro(&format!("a/{}", "x".repeat(255))).is_some());
        assert_eq!(nome_sicuro(&format!("a/{}", "x".repeat(256))), None);
        assert_eq!(nome_sicuro(&"è".repeat(128)), None, "256 byte, anche se sono 128 caratteri");
    }

    /// Revisione dell'11/12, B4: i caratteri che invertono la direzione del testo e quelli
    /// invisibili passavano. «Referto[U+202E]fdp.apk» sullo schermo si legge «Refertokpa.pdf»:
    /// un'app che sembra un PDF; e uno spazio largo zero fa due nomi che sembrano uguali.
    #[test]
    fn i_caratteri_di_direzione_e_invisibili_non_passano() {
        assert_eq!(nome_sicuro("Referto\u{202E}fdp.apk").as_deref(), Some(Path::new("Referto_fdp.apk")));
        assert_eq!(nome_sicuro("a\u{200B}b.txt").as_deref(), Some(Path::new("a_b.txt")));
        for invisibile in ['\u{00AD}', '\u{061C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{2066}', '\u{2069}', '\u{2060}', '\u{FEFF}'] {
            assert_eq!(nome_sicuro(&format!("a{invisibile}b")).as_deref(), Some(Path::new("a_b")), "U+{:04X}", invisibile as u32);
        }
        // Il legamento a larghezza zero resta: serve a scrivere in persiano e nelle emoji composte.
        assert_eq!(nome_sicuro("می\u{200C}خواهم.txt").as_deref(), Some(Path::new("می\u{200C}خواهم.txt")));
    }
}
