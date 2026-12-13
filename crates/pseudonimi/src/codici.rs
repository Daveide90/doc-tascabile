//! I codici con un controllo: codice fiscale (anche omocodico), partita IVA, IBAN; e la tessera
//! sanitaria, che si riconosce dal prefisso.

use crate::parole::{Etichette, Testo, di_parola, spazio};
use crate::{Fonte, Tipo, Trovato};

/// Il valore dei caratteri in posizione dispari (la prima, la terza...) nel controllo del codice
/// fiscale: A..Z, e per le cifre 0..9 gli stessi valori di A..J.
const DISPARI: [u8; 26] = [1, 0, 5, 7, 9, 13, 15, 17, 19, 21, 2, 4, 18, 20, 11, 3, 6, 8, 12, 14, 16, 10, 22, 25, 24, 23];

/// Le lettere che prendono il posto delle cifre 0..9 nei codici fiscali omocodici.
const OMOCODIA: &[u8; 10] = b"LMNPQRSTUV";

/// Le lettere dei mesi nel codice fiscale, da gennaio a dicembre.
const MESI_CF: &[u8; 12] = b"ABCDEHLMPRST";

/// Il carattere di controllo del codice fiscale torna (tabelle dei caratteri in posizione pari
/// e dispari). `cf` sono 16 byte ASCII, maiuscole o minuscole.
pub(crate) fn controllo_cf(cf: &[u8]) -> bool {
    if cf.len() != 16 || !cf.iter().all(u8::is_ascii_alphanumeric) {
        return false;
    }
    let mut somma = 0u32;
    for (i, &c) in cf[..15].iter().enumerate() {
        let c = c.to_ascii_uppercase();
        let indice = if c.is_ascii_digit() { c - b'0' } else { c - b'A' };
        somma += u32::from(if i % 2 == 0 { DISPARI[usize::from(indice)] } else { indice });
    }
    cf[15].to_ascii_uppercase() == b'A' + (somma % 26) as u8
}

/// La cifra in una posizione numerica del codice fiscale, anche scritta con la lettera
/// dell'omocodia.
fn cifra_cf(c: u8) -> Option<u8> {
    let c = c.to_ascii_uppercase();
    if c.is_ascii_digit() { Some(c - b'0') } else { OMOCODIA.iter().position(|&o| o == c).map(|p| p as u8) }
}

/// Il codice fiscale ha la forma giusta: 6 lettere, anno, mese, giorno (anche +40 per le
/// donne), comune, controllo; le cifre possono essere le lettere dell'omocodia.
pub(crate) fn forma_cf(cf: &[u8]) -> bool {
    if cf.len() != 16 {
        return false;
    }
    let lettera = |i: usize| cf[i].is_ascii_alphabetic();
    let cifra = |i: usize| cifra_cf(cf[i]);
    let lettere = [0, 1, 2, 3, 4, 5, 8, 11, 15].into_iter().all(lettera);
    let cifre = [6, 7, 9, 10, 12, 13, 14].into_iter().all(|i| cifra(i).is_some());
    if !lettere || !cifre || !MESI_CF.contains(&cf[8].to_ascii_uppercase()) {
        return false;
    }
    let giorno = cifra(9).unwrap_or(0) * 10 + cifra(10).unwrap_or(0);
    (1..=31).contains(&giorno) || (41..=71).contains(&giorno)
}

/// La cifra di controllo della partita IVA torna (Luhn nella variante italiana). `cifre` sono
/// 11 cifre ASCII.
pub(crate) fn controllo_piva(cifre: &[u8]) -> bool {
    if cifre.len() != 11 || !cifre.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let mut somma = 0u32;
    for (i, &c) in cifre[..10].iter().enumerate() {
        let mut d = u32::from(c - b'0');
        if i % 2 == 1 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        somma += d;
    }
    u32::from(cifre[10] - b'0') == (10 - somma % 10) % 10
}

/// L'IBAN (senza spazi, maiuscole o minuscole) passa il controllo mod 97: i primi quattro
/// caratteri vanno in fondo, le lettere diventano numeri (A = 10), il resto della divisione per
/// 97 è 1.
pub(crate) fn controllo_iban(iban: &[u8]) -> bool {
    if iban.len() < 5 || !iban.iter().all(u8::is_ascii_alphanumeric) {
        return false;
    }
    let mut resto = 0u32;
    for &c in iban[4..].iter().chain(&iban[..4]) {
        let c = c.to_ascii_uppercase();
        resto = if c.is_ascii_digit() { (resto * 10 + u32::from(c - b'0')) % 97 } else { (resto * 100 + u32::from(c - b'A') + 10) % 97 };
    }
    resto == 1
}

/// Le etichette del codice fiscale.
const ETICHETTE_CF: Etichette = Etichette::nuove(&[
    &["c", "f"],
    &["cf"],
    &["codice", "fiscale"],
    &["cod", "fiscale"],
    &["cod", "fisc"],
    &["c", "fiscale"],
    &["codice", "fisc"],
    &["cod", "fis"],
]);

/// Le etichette della partita IVA.
const ETICHETTE_PIVA: Etichette = Etichette::nuove(&[&["p", "iva"], &["piva"], &["partita", "iva"], &["p", "i"], &["vat"], &["vat", "number"]]);

/// Codici fiscali, partite IVA, IBAN e tessere sanitarie del testo.
pub(crate) fn cerca(t: &Testo, out: &mut Vec<Trovato>) {
    let byte = t.s.as_bytes();
    for (i, &p) in t.parole.iter().enumerate() {
        let lunghezza = p.a - p.da;
        let primo = byte[p.da];
        if lunghezza == 16 {
            codice_fiscale(t, i, out);
        }
        if lunghezza == 11 || lunghezza == 13 {
            partita_iva(t, i, out);
        }
        if lunghezza >= 4
            && primo.is_ascii_alphabetic()
            && let Some(a) = iban_da(t.s, p.da)
        {
            out.push(Trovato { da: p.da, a, tipo: Tipo::Iban, fonte: Fonte::Regola });
        }
        if lunghezza == 2
            && primo.is_ascii_alphabetic()
            && let Some(a) = iban_a_campi(t, i)
        {
            out.push(Trovato { da: p.da, a, tipo: Tipo::Iban, fonte: Fonte::Regola });
        }
        if primo == b'8'
            && let Some(a) = tessera_da(t, i)
        {
            out.push(Trovato { da: p.da, a, tipo: Tipo::TesseraSanitaria, fonte: Fonte::Regola });
        }
    }
}

/// Un codice fiscale nella parola `i` (16 byte): per regola se forma e controllo tornano, come
/// indizio se c'è l'etichetta.
fn codice_fiscale(t: &Testo, i: usize, out: &mut Vec<Trovato>) {
    let p = t.parole[i];
    let parola = t.parola(i).as_bytes();
    if parola.len() != 16 || !parola.iter().all(u8::is_ascii_alphanumeric) {
        return;
    }
    if forma_cf(parola) && controllo_cf(parola) {
        out.push(Trovato { da: p.da, a: p.a, tipo: Tipo::CodiceFiscale, fonte: Fonte::Regola });
    } else if stp_o_eni(parola)
        || (parola.iter().any(u8::is_ascii_digit) && parola.iter().any(u8::is_ascii_alphabetic) && t.etichetta_prima(i, &ETICHETTE_CF))
    {
        out.push(Trovato { da: p.da, a: p.a, tipo: Tipo::CodiceFiscale, fonte: Fonte::Indizio });
    }
}

/// Il codice STP (straniero temporaneamente presente) o ENI (europeo non iscritto) che sta al
/// posto del codice fiscale (revisione del 12/12, B8): «STP» o «ENI» e 13 cifre, 16 caratteri.
/// La forma è quella data dalla revisione, non verificata alla fonte; nessun controllo sulle
/// cifre, quindi come [`Fonte::Indizio`].
fn stp_o_eni(parola: &[u8]) -> bool {
    parola.len() == 16
        && (parola[..3].eq_ignore_ascii_case(b"STP") || parola[..3].eq_ignore_ascii_case(b"ENI"))
        && parola[3..].iter().all(u8::is_ascii_digit)
}

/// Una partita IVA nella parola `i`: 11 cifre (anche con «IT» attaccato davanti) col controllo
/// che torna e l'etichetta subito prima. Dopo «C.F.» le stesse 11 cifre sono il codice fiscale
/// numerico di una ditta o di un ente.
fn partita_iva(t: &Testo, i: usize, out: &mut Vec<Trovato>) {
    let parola = t.parola(i).as_bytes();
    let cifre = match parola.len() {
        11 => parola,
        13 if parola[..2].eq_ignore_ascii_case(b"IT") => &parola[2..],
        _ => return,
    };
    if !controllo_piva(cifre) {
        return;
    }
    let p = t.parole[i];
    let tipo = if t.etichetta_prima(i, &ETICHETTE_PIVA) {
        Tipo::PartitaIva
    } else if t.etichetta_prima(i, &ETICHETTE_CF) {
        Tipo::CodiceFiscale
    } else {
        return;
    };
    let fonte = if tipo == Tipo::PartitaIva { Fonte::Regola } else { Fonte::Indizio };
    out.push(Trovato { da: p.da, a: p.a, tipo, fonte });
}

/// La fine dell'IBAN che comincia in `da` (inizio di una parola), se c'è: due lettere, due
/// cifre, poi lettere e cifre, anche a gruppi di 4 separati da uno spazio; da 15 a 34 caratteri,
/// 27 se italiano; il più lungo che passa il controllo e finisce dove finisce una parola.
fn iban_da(s: &str, da: usize) -> Option<usize> {
    let b = s.as_bytes();
    if b.len() < da + 15
        || !(b[da].is_ascii_alphabetic() && b[da + 1].is_ascii_alphabetic() && b[da + 2].is_ascii_digit() && b[da + 3].is_ascii_digit())
    {
        return None;
    }
    let italiano = b[da..da + 2].eq_ignore_ascii_case(b"IT");
    let mut caratteri: Vec<u8> = Vec::with_capacity(34);
    let mut tagli: Vec<(usize, usize)> = Vec::new();
    let mut i = da;
    loop {
        while i < b.len() && b[i].is_ascii_alphanumeric() && caratteri.len() <= 34 {
            caratteri.push(b[i]);
            i += 1;
        }
        if caratteri.len() > 34 {
            break;
        }
        let fine_parola = s[i..].chars().next().is_none_or(|c| !di_parola(c));
        if !fine_parola {
            break;
        }
        tagli.push((caratteri.len(), i));
        // Un altro gruppo di 4 dopo uno spazio solo, anche non separabile o fine (revisione, M2).
        let separatore = s[i..].chars().next().filter(|&c| spazio(c) && c != '\t').map_or(0, char::len_utf8);
        let altro_gruppo = separatore > 0 && b.get(i + separatore).is_some_and(u8::is_ascii_alphanumeric) && caratteri.len().is_multiple_of(4);
        if !altro_gruppo {
            break;
        }
        i += separatore;
    }
    tagli
        .into_iter()
        .rev()
        .find(|&(n, _)| (if italiano { n == 27 } else { (15..=34).contains(&n) }) && controllo_iban(&caratteri[..n]))
        .map(|(_, fine)| fine)
}

/// La fine della tessera sanitaria che comincia alla parola `i`: 20 cifre che cominciano con
/// 80380, tutte attaccate o a gruppi separati da uno spazio. Nessun controllo sulle cifre: non
/// ne conosciamo uno documentato.
fn tessera_da(t: &Testo, i: usize) -> Option<usize> {
    if !t.parola(i).starts_with('8') || !t.cifre(i) {
        return None;
    }
    let mut cifre = String::new();
    let mut j = i;
    loop {
        cifre.push_str(t.parola(j));
        if cifre.len() >= 20 {
            break;
        }
        if !uno_spazio(t.colla_dopo(j)) || !t.cifre(j + 1) {
            return None;
        }
        j += 1;
    }
    (cifre.len() == 20 && cifre.starts_with("80380")).then(|| t.parole[j].a)
}

/// Le etichette dell'IBAN.
const ETICHETTE_IBAN: Etichette = Etichette::nuove(&[&["iban"], &["codice", "iban"], &["cod", "iban"]]);

/// La fine dell'IBAN scritto a campi alla parola `i` («IBAN IT 60 X 05428 11101 000000123456»,
/// la forma dei moduli italiani; revisione del 12/12, B4): solo subito dopo l'etichetta, perché
/// una fila qualsiasi di parole e numeri passa il mod 97 una volta su 97. Due lettere del paese,
/// poi campi di lettere e cifre separati da uno spazio solo, 27 caratteri se italiano, da 15 a
/// 34 altrimenti, controllo mod 97; il più lungo che torna.
fn iban_a_campi(t: &Testo, i: usize) -> Option<usize> {
    if !t.etichetta_prima(i, &ETICHETTE_IBAN) || !t.parola(i).bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let italiano = t.parola(i).eq_ignore_ascii_case("IT");
    let mut caratteri: Vec<u8> = t.parola(i).bytes().collect();
    let mut fine = None;
    let mut j = i;
    while j + 1 < t.quante() && uno_spazio(t.colla_dopo(j)) && t.parola(j + 1).bytes().all(|b| b.is_ascii_alphanumeric()) {
        j += 1;
        caratteri.extend(t.parola(j).bytes());
        if caratteri.len() > 34 {
            break;
        }
        let n = caratteri.len();
        let lunghezza_ok = if italiano { n == 27 } else { (15..=34).contains(&n) };
        if lunghezza_ok && caratteri[2..4].iter().all(u8::is_ascii_digit) && controllo_iban(&caratteri) {
            fine = Some(t.parole[j].a);
        }
    }
    fine
}

/// La colla è uno spazio solo, anche non separabile o fine.
fn uno_spazio(colla: &str) -> bool {
    let mut c = colla.chars();
    matches!((c.next(), c.next()), (Some(x), None) if spazio(x) && x != '\t')
}

/// Per i residui: le parole con la forma di un codice fiscale ma col controllo sbagliato.
pub(crate) fn sospetti(t: &Testo) -> Vec<Trovato> {
    let mut v = Vec::new();
    for p in t.parole.iter().filter(|p| p.a - p.da == 16) {
        let parola = &t.s.as_bytes()[p.da..p.a];
        if parola.iter().all(u8::is_ascii_alphanumeric) && forma_cf(parola) && !controllo_cf(parola) {
            v.push(Trovato { da: p.da, a: p.a, tipo: Tipo::CodiceFiscale, fonte: Fonte::Indizio });
        }
    }
    v
}

#[cfg(test)]
mod test {
    use super::*;

    fn trovati(testo: &str) -> Vec<(&str, Tipo, Fonte)> {
        let t = Testo::nuovo(testo);
        let mut v = Vec::new();
        cerca(&t, &mut v);
        v.sort_by_key(|x| x.da);
        v.into_iter().map(|x| (&testo[x.da..x.a], x.tipo, x.fonte)).collect()
    }

    #[test]
    fn il_controllo_del_codice_fiscale_torna_sui_codici_calcolati_a_mano() {
        assert!(controllo_cf(b"RSSMRA80A01H501U"));
        assert!(controllo_cf(b"VRDGLI85P63A944W"));
        assert!(controllo_cf(b"vrdgli85p63a944w"));
        assert!(!controllo_cf(b"RSSMRA80A01H501X"));
        assert!(!controllo_cf(b"RSSMRA80A01H501"));
    }

    #[test]
    fn la_forma_del_codice_fiscale_ammette_l_omocodia_e_il_giorno_delle_donne() {
        assert!(forma_cf(b"RSSMRA80A01H501U"));
        assert!(forma_cf(b"VRDGLI85P63A944W"));
        assert!(forma_cf(b"RSSMRA80A01H50MM"));
        assert!(!forma_cf(b"RSSMRA80Z01H501U"), "Z non è un mese");
        assert!(!forma_cf(b"RSSMRA80A32H501U"), "32 non è un giorno");
        assert!(!forma_cf(b"RSSMRA80A00H501U"), "00 non è un giorno");
        assert!(!forma_cf(b"1SSMRA80A01H501U"));
        assert!(!forma_cf(b"ABCDEFGHIJKLMNOP"));
    }

    #[test]
    fn un_codice_fiscale_valido_si_prende_per_regola() {
        assert_eq!(trovati("CF RSSMRA80A01H501U."), [("RSSMRA80A01H501U", Tipo::CodiceFiscale, Fonte::Regola)]);
        assert_eq!(trovati("codice vrdgli85p63a944w"), [("vrdgli85p63a944w", Tipo::CodiceFiscale, Fonte::Regola)]);
    }

    #[test]
    fn un_codice_fiscale_omocodico_si_prende() {
        assert_eq!(trovati("RSSMRA80A01H50MM"), [("RSSMRA80A01H50MM", Tipo::CodiceFiscale, Fonte::Regola)]);
    }

    #[test]
    fn un_codice_fiscale_col_controllo_sbagliato_non_si_prende() {
        assert!(trovati("il codice RSSMRA80A01H501X non torna").is_empty());
    }

    #[test]
    fn col_controllo_sbagliato_ma_con_l_etichetta_si_prende_come_indizio() {
        for testo in ["C.F.: RSSMRA80A01H501X", "codice fiscale RSSMRA80A01H501X", "Cod. Fisc. RSSMRA80A01H501X", "CF:\nRSSMRA80A01H501X"] {
            assert_eq!(trovati(testo), [("RSSMRA80A01H501X", Tipo::CodiceFiscale, Fonte::Indizio)], "{testo:?}");
        }
    }

    #[test]
    fn un_codice_fiscale_dentro_una_parola_piu_lunga_non_si_prende() {
        assert!(trovati("XRSSMRA80A01H501U").is_empty());
        assert!(trovati("RSSMRA80A01H501U9").is_empty());
    }

    #[test]
    fn il_controllo_della_partita_iva() {
        assert!(controllo_piva(b"01234567897"));
        assert!(controllo_piva(b"12345678903"));
        assert!(!controllo_piva(b"01234567890"));
    }

    #[test]
    fn la_partita_iva_si_prende_solo_con_l_etichetta_e_il_controllo() {
        assert_eq!(trovati("P.IVA 01234567897"), [("01234567897", Tipo::PartitaIva, Fonte::Regola)]);
        assert_eq!(trovati("partita IVA n. 12345678903"), [("12345678903", Tipo::PartitaIva, Fonte::Regola)]);
        assert_eq!(trovati("C.F. e P.IVA: IT01234567897"), [("IT01234567897", Tipo::PartitaIva, Fonte::Regola)]);
        assert_eq!(trovati("P. IVA IT 01234567897"), [("01234567897", Tipo::PartitaIva, Fonte::Regola)]);
        assert!(trovati("01234567897").is_empty(), "senza etichetta resta");
        assert!(trovati("P.IVA 01234567890").is_empty(), "controllo sbagliato");
        assert!(trovati("referto n. 01234567897").is_empty());
    }

    #[test]
    fn undici_cifre_col_controllo_dopo_c_f_sono_un_codice_fiscale_numerico() {
        assert_eq!(trovati("C.F. 01234567897"), [("01234567897", Tipo::CodiceFiscale, Fonte::Indizio)]);
    }

    #[test]
    fn il_controllo_dell_iban() {
        assert!(controllo_iban(b"IT60X0542811101000000123456"));
        assert!(controllo_iban(b"it60x0542811101000000123456"));
        assert!(controllo_iban(b"DE89370400440532013000"));
        assert!(controllo_iban(b"GB82WEST12345698765432"));
        assert!(!controllo_iban(b"IT61X0542811101000000123456"));
        assert!(!controllo_iban(b"IT6"));
    }

    #[test]
    fn l_iban_si_prende_con_e_senza_spazi() {
        assert_eq!(trovati("IBAN: IT60X0542811101000000123456."), [("IT60X0542811101000000123456", Tipo::Iban, Fonte::Regola)]);
        assert_eq!(trovati("IBAN IT60 X054 2811 1010 0000 0123 456 intestato"), [("IT60 X054 2811 1010 0000 0123 456", Tipo::Iban, Fonte::Regola)]);
        assert_eq!(trovati("conto DE89 3704 0044 0532 0130 00"), [("DE89 3704 0044 0532 0130 00", Tipo::Iban, Fonte::Regola)]);
        assert_eq!(trovati("GB82WEST12345698765432"), [("GB82WEST12345698765432", Tipo::Iban, Fonte::Regola)]);
    }

    #[test]
    fn un_iban_sbagliato_o_italiano_della_lunghezza_sbagliata_non_si_prende() {
        assert!(trovati("IT61X0542811101000000123456").is_empty());
        assert!(trovati("IT60X054281110100000012345").is_empty());
        assert!(trovati("IT60X0542811101000000123456X").is_empty());
    }

    #[test]
    fn l_iban_a_gruppi_non_si_mangia_il_numero_che_segue() {
        // 28 caratteri (Albania): dopo l'ultimo gruppo di 4 c'è un altro numero di 4 cifre.
        assert_eq!(trovati("AL47 2121 1009 0000 0002 3569 8741 1234"), [("AL47 2121 1009 0000 0002 3569 8741", Tipo::Iban, Fonte::Regola)]);
    }

    /// Revisione del 12/12, B8: il codice STP o ENI degli stranieri al posto del codice fiscale.
    #[test]
    fn il_codice_stp_o_eni_si_prende() {
        assert_eq!(trovati("Codice STP0123456789012 rilasciato"), [("STP0123456789012", Tipo::CodiceFiscale, Fonte::Indizio)]);
        assert_eq!(trovati("ENI0123456789012"), [("ENI0123456789012", Tipo::CodiceFiscale, Fonte::Indizio)]);
        for testo in ["STP012345678901", "STPA123456789012", "XSTP0123456789012"] {
            assert!(trovati(testo).is_empty(), "{testo:?}");
        }
    }

    /// Revisione del 12/12, B4: l'IBAN scritto a campi (paese, controllo, CIN, ABI, CAB, conto).
    #[test]
    fn l_iban_scritto_a_campi_dopo_l_etichetta_si_prende() {
        assert_eq!(trovati("IBAN IT 60 X 05428 11101 000000123456"), [("IT 60 X 05428 11101 000000123456", Tipo::Iban, Fonte::Regola)]);
        assert_eq!(trovati("IBAN: IT 60 X 05428 11101 000000123456."), [("IT 60 X 05428 11101 000000123456", Tipo::Iban, Fonte::Regola)]);
        // Senza l'etichetta la forma a campi non si prende.
        assert!(trovati("IT 60 X 05428 11101 000000123456").is_empty());
        // Col controllo sbagliato neanche con l'etichetta.
        assert!(trovati("IBAN IT 61 X 05428 11101 000000123456").is_empty());
    }

    #[test]
    fn la_tessera_sanitaria_sono_venti_cifre_che_cominciano_con_80380() {
        assert_eq!(trovati("tessera 80380000500012345678"), [("80380000500012345678", Tipo::TesseraSanitaria, Fonte::Regola)]);
        assert_eq!(trovati("TS 80380 00050 00123 45678."), [("80380 00050 00123 45678", Tipo::TesseraSanitaria, Fonte::Regola)]);
        assert_eq!(trovati("8038 0000 5000 1234 5678"), [("8038 0000 5000 1234 5678", Tipo::TesseraSanitaria, Fonte::Regola)]);
        assert!(trovati("80390000500012345678").is_empty(), "altro prefisso");
        assert!(trovati("8038000050001234567").is_empty(), "19 cifre");
        assert!(trovati("803800005000123456789").is_empty(), "21 cifre");
        assert!(trovati("80380 00050 00123 456789").is_empty(), "21 cifre a gruppi");
    }

    #[test]
    fn i_sospetti_sono_le_forme_di_codice_fiscale_col_controllo_sbagliato() {
        let t = Testo::nuovo("RSSMRA80A01H501X e RSSMRA80A01H501U e ABCDEFGHIJKLMNOP");
        let v = sospetti(&t);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].da, v[0].a, v[0].tipo, v[0].fonte), (0, 16, Tipo::CodiceFiscale, Fonte::Indizio));
    }
}
