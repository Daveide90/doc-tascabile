//! I segnaposto: la forma che scriviamo (`[NOME_1]`) e quelle storpiate che l'IA restituisce
//! (`[nome_1]`, `[ NOME 1 ]`, `[NOME-1]`, `\[NOME\_1\]`). Un riconoscitore solo, usato sia per
//! rimettere i valori sia per riservare i numeri dei segnaposto già presenti nel testo di
//! partenza: così quello che il ritorno riconoscerà è esattamente quello che la partenza ha
//! messo da parte.

use crate::Tipo;

/// Un segnaposto trovato in un testo: `da..a` in byte (barra rovescia del Markdown compresa).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Segnaposto {
    pub da: usize,
    pub a: usize,
    pub tipo: Tipo,
    pub numero: u32,
}

/// La forma che scriviamo: `[ETICHETTA_N]`.
pub(crate) fn scrivi(tipo: Tipo, numero: u32) -> String {
    format!("[{}_{}]", tipo.etichetta(), numero)
}

/// Il numero più alto di un segnaposto: 9 cifre. Più cifre non si riconoscono.
const CIFRE_NUMERO: usize = 9;

/// Quanti byte al più fra le parentesi di un segnaposto storpiato (`[ CODICE FISCALE 123 ]`).
const MASSIMO_CONTENUTO: usize = 48;

/// Il numero di un segnaposto: da 1 a 9 cifre ASCII, senza zeri davanti.
fn numero(cifre: &str) -> Option<u32> {
    if cifre.is_empty() || cifre.len() > CIFRE_NUMERO || cifre.starts_with('0') || !cifre.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    cifre.parse().ok()
}

/// Il tipo e il numero di un segnaposto scritto esattamente nella nostra forma, senza
/// tolleranze: serve alla mappa salvata, che scriviamo solo noi.
pub(crate) fn leggi_esatto(s: &str) -> Option<(Tipo, u32)> {
    let dentro = s.strip_prefix('[')?.strip_suffix(']')?;
    let (etichetta, cifre) = dentro.rsplit_once('_')?;
    Some((Tipo::da_etichetta(etichetta)?, numero(cifre)?))
}

/// I separatori ammessi dentro un segnaposto storpiato: trattino basso (anche scritto `\_` dal
/// Markdown), spazio, trattino.
fn separatore(c: char) -> bool {
    matches!(c, '_' | ' ' | '-' | '\\' | '\t' | '\u{a0}')
}

/// Il tipo e il numero di quello che sta fra le parentesi, con le tolleranze: maiuscole o
/// minuscole, spazi ai lati, separatori diversi. Niente di più: non si indovina.
fn leggi_contenuto(contenuto: &str) -> Option<(Tipo, u32)> {
    let mut pezzi: Vec<&str> = contenuto.split(separatore).filter(|p| !p.is_empty()).collect();
    let cifre = pezzi.pop()?;
    if pezzi.is_empty() || !pezzi.iter().all(|p| p.bytes().all(|b| b.is_ascii_alphabetic())) {
        return None;
    }
    let etichetta = pezzi.join("_").to_ascii_uppercase();
    Some((Tipo::da_etichetta(&etichetta)?, numero(cifre)?))
}

/// Il segnaposto che comincia con la parentesi quadra in `p`, se c'è.
fn leggi_a(testo: &str, p: usize) -> Option<Segnaposto> {
    let byte = testo.as_bytes();
    let dopo = &byte[p + 1..];
    let lunghezza = dopo.iter().take(MASSIMO_CONTENUTO + 1).position(|&b| matches!(b, b']' | b'[' | b'\n' | b'\r'))?;
    if dopo[lunghezza] != b']' {
        return None;
    }
    let contenuto = &testo[p + 1..p + 1 + lunghezza];
    let (tipo, numero) = leggi_contenuto(contenuto)?;
    // `\[NOME\_1\]` del Markdown: la barra davanti è nostra solo se anche la chiusa è `\]`.
    let da = if p > 0 && byte[p - 1] == b'\\' && contenuto.ends_with('\\') { p - 1 } else { p };
    Some(Segnaposto { da, a: p + 1 + lunghezza + 1, tipo, numero })
}

/// Tutti i segnaposto di `testo`, anche storpiati, in ordine e mai sovrapposti.
pub(crate) fn trova(testo: &str) -> Vec<Segnaposto> {
    let mut trovati = Vec::new();
    let byte = testo.as_bytes();
    let mut i = 0;
    while let Some(k) = byte[i..].iter().position(|&b| b == b'[') {
        let p = i + k;
        match leggi_a(testo, p) {
            Some(s) => {
                i = s.a;
                trovati.push(s);
            }
            None => i = p + 1,
        }
    }
    trovati
}

/// I pezzi di `testo` che sembrano segnaposto storpiati ma non si riconoscono (revisione del
/// 12/12, B5): una nostra etichetta scritta in maiuscolo (anche con spazi o trattini al posto
/// dei trattini bassi), al più un separatore, poi da 1 a 9 cifre anche con zeri davanti; con le
/// parentesi intorno se ci sono. «[NOME1]», «NOME_1», «[NOME_01]», «CODICE FISCALE 1». In
/// minuscolo no: «nome 1» nel testo normale è prosa. Mai sopra un segnaposto riconosciuto
/// (`esatti`, quelli di [`trova`]). In ordine, mai sovrapposti.
pub(crate) fn sospetti(testo: &str, esatti: &[Segnaposto]) -> Vec<(usize, usize)> {
    let byte = testo.as_bytes();
    let parola = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut trovati: Vec<(usize, usize)> = Vec::new();
    for tipo in Tipo::TUTTI {
        let etichetta = tipo.etichetta();
        let mut forme = vec![etichetta.to_string()];
        if etichetta.contains('_') {
            forme.push(etichetta.replace('_', " "));
            forme.push(etichetta.replace('_', "-"));
        }
        for forma in &forme {
            for (p, _) in testo.match_indices(forma.as_str()) {
                if p > 0 && parola(byte[p - 1]) {
                    continue;
                }
                let mut q = p + forma.len();
                if q < byte.len() && matches!(byte[q], b'_' | b' ' | b'-') {
                    q += 1;
                }
                let cifre = byte[q..].iter().take_while(|b| b.is_ascii_digit()).count();
                let fine = q + cifre;
                if !(1..=9).contains(&cifre) || (fine < byte.len() && parola(byte[fine])) {
                    continue;
                }
                let (da, a) = if p > 0 && byte[p - 1] == b'[' && byte.get(fine) == Some(&b']') { (p - 1, fine + 1) } else { (p, fine) };
                let k = esatti.partition_point(|s| s.a <= da);
                if esatti.get(k).is_some_and(|s| s.da < a) {
                    continue;
                }
                trovati.push((da, a));
            }
        }
    }
    trovati.sort_unstable();
    let mut v: Vec<(usize, usize)> = Vec::with_capacity(trovati.len());
    for (da, a) in trovati {
        if v.last().is_none_or(|&(_, fine)| fine <= da) {
            v.push((da, a));
        }
    }
    v
}

/// `testo` coi segnaposto coperti da spazi (stessa lunghezza in byte): le posizioni restano
/// quelle del testo, e gli scanner non vedono i segnaposto.
pub(crate) fn coperto(testo: &str, segnaposti: &[Segnaposto]) -> String {
    let mut byte = testo.as_bytes().to_vec();
    for s in segnaposti {
        for b in &mut byte[s.da..s.a] {
            *b = b' ';
        }
    }
    String::from_utf8(byte).unwrap_or_else(|_| " ".repeat(testo.len()))
}

#[cfg(test)]
mod test {
    use super::*;

    fn uno(testo: &str) -> Option<(usize, usize, Tipo, u32)> {
        let v = trova(testo);
        assert!(v.len() <= 1, "più di un segnaposto in {testo:?}");
        v.first().map(|s| (s.da, s.a, s.tipo, s.numero))
    }

    #[test]
    fn la_forma_esatta_si_scrive_e_si_rilegge() {
        assert_eq!(scrivi(Tipo::CodiceFiscale, 12), "[CODICE_FISCALE_12]");
        assert_eq!(leggi_esatto("[CODICE_FISCALE_12]"), Some((Tipo::CodiceFiscale, 12)));
        assert_eq!(leggi_esatto("[DATO_1]"), Some((Tipo::Altro, 1)));
        for storto in ["[nome_1]", "[NOME 1]", "[NOME_01]", "[NOME_0]", "NOME_1", "[NOME_1", "[NOME_]", "[NAME_1]", " [NOME_1]", "[NOME_1]x"] {
            assert_eq!(leggi_esatto(storto), None, "{storto:?}");
        }
    }

    #[test]
    fn si_riconoscono_le_storpiature_dell_ia() {
        assert_eq!(uno("[NOME_1]"), Some((0, 8, Tipo::Nome, 1)));
        assert_eq!(uno("[nome_1]"), Some((0, 8, Tipo::Nome, 1)));
        assert_eq!(uno("[ NOME_1 ]"), Some((0, 10, Tipo::Nome, 1)));
        assert_eq!(uno("[NOME 1]"), Some((0, 8, Tipo::Nome, 1)));
        assert_eq!(uno("[NOME-1]"), Some((0, 8, Tipo::Nome, 1)));
        assert_eq!(uno("[Codice Fiscale 2]"), Some((0, 18, Tipo::CodiceFiscale, 2)));
        assert_eq!(uno("[DATA-NASCITA-3]"), Some((0, 16, Tipo::DataDiNascita, 3)));
    }

    #[test]
    fn il_markdown_si_riconosce_e_la_barra_rovescia_si_prende_solo_se_chiude() {
        // `\[NOME\_1\]`: tutto il pezzo, barre comprese.
        assert_eq!(uno(r"a \[NOME\_1\] b"), Some((2, 13, Tipo::Nome, 1)));
        // `\[NOME_1]`: la barra davanti non è nostra e resta.
        assert_eq!(uno(r"\[NOME_1]"), Some((1, 9, Tipo::Nome, 1)));
        // Grassetto e punto restano fuori.
        assert_eq!(uno("**[NOME_1]**."), Some((2, 10, Tipo::Nome, 1)));
    }

    #[test]
    fn quello_che_non_e_un_nostro_segnaposto_non_si_prende() {
        for testo in [
            "[NOME]",
            "[1]",
            "[NOME_01]",
            "[NOME_0]",
            "[NAME_1]",
            "[NOME_1_2]",
            "[NOME_1234567890]",
            "(NOME_1)",
            "NOME_1",
            "[NOME\n_1]",
            "[NOME_1",
            "[[NOME_]1]",
            "[NOME_x1]",
            "[nota bene]",
        ] {
            assert_eq!(uno(testo), None, "{testo:?}");
        }
    }

    #[test]
    fn piu_segnaposto_in_fila_e_parentesi_annidate() {
        let v = trova("[[NOME_1]] e [TELEFONO_2][EMAIL_3]");
        let presi: Vec<(usize, usize)> = v.iter().map(|s| (s.da, s.a)).collect();
        assert_eq!(presi, [(1, 9), (13, 25), (25, 34)]);
    }

    #[test]
    fn coperto_tiene_le_posizioni() {
        let testo = "paziente [NOME_1] Rossi";
        let c = coperto(testo, &trova(testo));
        assert_eq!(c.len(), testo.len());
        assert_eq!(c, "paziente          Rossi");
    }
}
