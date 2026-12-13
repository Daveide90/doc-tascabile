//! Le date di nascita: solo le date con un indizio di nascita poco prima («nato il», «data di
//! nascita», «DOB», «nacida el»). Tutte le altre date (esami, ricoveri, dimissioni) restano:
//! servono all'IA per capire il decorso.

use crate::parole::{Filtro, Testo, colla_di_etichetta};
use crate::{Fonte, Tipo, Trovato};

/// Gli indizi seguiti subito dalla data (con in mezzo solo «:», spazi, al più un a capo).
const DIRETTI: &[&[&str]] = &[
    &["nato", "il"],
    &["nata", "il"],
    &["nati", "il"],
    &["nato", "a", "il"],
    &["nata", "o", "il"],
    &["nato", "in", "data"],
    &["nata", "in", "data"],
    &["nato", "a", "in", "data"],
    &["nascita"],
    &["d", "d", "n"],
    &["ddn"],
    &["n", "il"],
    &["born", "on"],
    &["born"],
    &["birth"],
    &["dob"],
    &["d", "o", "b"],
    &["nacido", "el"],
    &["nacida", "el"],
    &["nacido", "a", "el"],
    &["nacimiento"],
    &["f", "nac"],
    // Revisione del 12/12, B8: «Data nasc.», «Nasc.», «D.N.».
    &["nasc"],
    &["d", "n"],
];

/// Gli indizi seguiti dal luogo di nascita e poi da «il», «el», «on» e la data.
const LUOGO: &[&[&str]] = &[
    &["nato", "a"],
    &["nata", "a"],
    &["nato", "ad"],
    &["nata", "ad"],
    &["nato", "a", "a"],
    &["nato", "a", "ad"],
    &["born", "in"],
    &["nacido", "en"],
    &["nacida", "en"],
    &["nacido", "a", "en"],
];

/// La parola fra il luogo e la data.
const PRIMA_DELLA_DATA: &[&str] = &["il", "el", "on"];

/// Quante parole al più ha il luogo di nascita.
const PAROLE_DEL_LUOGO: usize = 6;
/// Il numero del mese da una chiave: italiano, inglese, spagnolo, interi e abbreviati.
pub(crate) fn numero_del_mese(chiave: &str) -> Option<u32> {
    let n = match chiave {
        "gennaio" | "gen" | "january" | "jan" | "enero" | "ene" => 1,
        "febbraio" | "feb" | "february" | "febrero" => 2,
        "marzo" | "mar" | "march" => 3,
        "aprile" | "apr" | "april" | "abril" | "abr" => 4,
        "maggio" | "mag" | "may" | "mayo" => 5,
        "giugno" | "giu" | "june" | "jun" | "junio" => 6,
        "luglio" | "lug" | "july" | "jul" | "julio" => 7,
        "agosto" | "ago" | "august" | "aug" => 8,
        "settembre" | "set" | "september" | "sep" | "sept" | "septiembre" | "setiembre" => 9,
        "ottobre" | "ott" | "october" | "oct" | "octubre" => 10,
        "novembre" | "nov" | "november" | "noviembre" => 11,
        "dicembre" | "dic" | "december" | "dec" | "diciembre" => 12,
        _ => return None,
    };
    Some(n)
}

/// I mesi scritti per esteso in italiano, per le scritture equivalenti.
const MESI_ITALIANI: [&str; 12] =
    ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"];

/// Gli anni di un anno scritto: quattro cifre danno quello, due cifre i due secoli possibili.
fn anni(s: &str) -> Vec<u32> {
    match s.len() {
        4 => vec![valore(s)],
        2 => vec![1900 + valore(s), 2000 + valore(s)],
        _ => Vec::new(),
    }
}

/// Giorno, mese e anni possibili di una data scritta in una delle forme di [`cerca`].
fn giorno_mese_anni(data: &str) -> Option<(u32, u32, Vec<u32>)> {
    let t = Testo::nuovo(data);
    let n = t.quante();
    let (g, m, a) = if n == 3 && (0..3).all(|i| t.cifre(i)) {
        let (x, y, z) = (t.parola(0), t.parola(1), t.parola(2));
        if x.len() == 4 { (valore(z), valore(y), anni(x)) } else { (valore(x), valore(y), anni(z)) }
    } else {
        let m = (0..n).find_map(|i| numero_del_mese(t.chiave(i)))?;
        let giorno = (0..n).map(|i| t.parola(i)).find_map(|p| {
            let cifre = p.strip_suffix('º').unwrap_or(p);
            ((1..=2).contains(&cifre.len()) && cifre.bytes().all(|b| b.is_ascii_digit())).then(|| valore(cifre))
        })?;
        let anno = (0..n).map(|i| t.parola(i)).find(|p| p.len() == 4 && p.bytes().all(|b| b.is_ascii_digit()))?;
        (giorno, m, anni(anno))
    };
    ((1..=31).contains(&g) && (1..=12).contains(&m) && !a.is_empty()).then_some((g, m, a))
}

/// La chiave di una data: lo stesso giorno scritto in modi diversi dà la stessa chiave (l'anno
/// conta per le ultime due cifre, così «3/12/50» e «03/12/1950» sono la stessa data). `None`
/// se non è una data che si sa leggere.
pub(crate) fn chiave_della_data(data: &str) -> Option<String> {
    let (g, m, anni) = giorno_mese_anni(data)?;
    Some(format!("{:02}-{m:02}-{g:02}", anni[0] % 100))
}

/// Le scritture della stessa data: gg/mm/aaaa, g/m/aa, coi punti e coi trattini, con e senza
/// zeri davanti, aaaa-mm-gg, «3 dicembre 1950»; e quella di partenza. Servono alla
/// propagazione: la data di nascita del piè di pagina è spesso scritta in un altro modo.
pub(crate) fn scritture_equivalenti(data: &str) -> Vec<String> {
    let mut v = vec![data.to_string()];
    if let Some((g, m, anni)) = giorno_mese_anni(data) {
        for anno in anni {
            for separatore in ['/', '.', '-'] {
                for giorno in [format!("{g}"), format!("{g:02}")] {
                    for mese in [format!("{m}"), format!("{m:02}")] {
                        v.push(format!("{giorno}{separatore}{mese}{separatore}{anno}"));
                        v.push(format!("{giorno}{separatore}{mese}{separatore}{:02}", anno % 100));
                    }
                }
            }
            v.push(format!("{anno}-{m:02}-{g:02}"));
            v.push(format!("{g} {} {anno}", MESI_ITALIANI[(m - 1) as usize]));
        }
    }
    v.sort_unstable();
    v.dedup();
    v
}

/// Le prime parole degli indizi, per scartare in fretta le altre.
pub(crate) const PRIME: Filtro =
    Filtro::da_parole(&["nato", "nata", "nati", "nascita", "d", "ddn", "n", "born", "birth", "dob", "nacido", "nacida", "nacimiento", "f", "nasc"]);

/// Le date di nascita del testo.
#[cfg(test)]
pub(crate) fn cerca(t: &Testo, out: &mut Vec<Trovato>) {
    cerca_in(t, &t.indici(&PRIME), out);
}

/// Come `cerca`, sulle parole che [`PRIME`] ammette, calcolate una volta per tutti gli scanner.
pub(crate) fn cerca_in(t: &Testo, indici: &[usize], out: &mut Vec<Trovato>) {
    for &i in indici {
        let chiave = t.chiave(i);
        for indizio in DIRETTI.iter().filter(|s| s[0] == chiave) {
            if let Some(k) = t.segue(i, indizio)
                && let Some(fine) = data_dopo(t, k)
                && !(*indizio == ["nascita"] && punteggio_alla_nascita(t, i, k + 1, fine))
            {
                out.push(Trovato { da: t.parole[k + 1].da, a: t.parole[fine].a, tipo: Tipo::DataDiNascita, fonte: Fonte::Indizio });
            }
        }
        for indizio in LUOGO.iter().filter(|s| s[0] == chiave) {
            if let Some(k) = t.segue(i, indizio)
                && let Some(il) = dopo_il_luogo(t, k)
                && let Some(fine) = data_dopo(t, il)
            {
                out.push(Trovato { da: t.parole[il + 1].da, a: t.parole[fine].a, tipo: Tipo::DataDiNascita, fonte: Fonte::Indizio });
            }
        }
    }
}

/// Dopo «nascita» da sola (alla parola `i`) la «data» dalla parola `da` alla parola `fine` è un
/// punteggio, non una data di nascita (revisione del 12/12, B7): «Indice di Apgar alla nascita
/// 8-9-10». Prima c'è «Apgar» o «indice», oppure c'è «alla nascita» e la data ha l'anno di due
/// cifre e il giorno di una.
fn punteggio_alla_nascita(t: &Testo, i: usize, da: usize, fine: usize) -> bool {
    let prima = |k: usize| i >= k && matches!(t.chiave(i - k), "apgar" | "indice" | "punteggio");
    let alla = i >= 1 && t.chiave(i - 1) == "alla";
    let corta = t.parola(da).len() == 1 && t.parola(fine).len() == 2;
    prima(1) || prima(2) || prima(3) || (alla && corta)
}

/// La data che comincia alla parola dopo `k`, con in mezzo la colla di un'etichetta: l'indice
/// della sua ultima parola.
fn data_dopo(t: &Testo, k: usize) -> Option<usize> {
    let inizio = k + 1;
    if inizio >= t.quante() || !colla_di_etichetta(t.colla_dopo(k), 6) {
        return None;
    }
    numerica(t, inizio).or_else(|| giorno_mese_anno(t, inizio)).or_else(|| mese_giorno_anno(t, inizio))
}

/// Dopo l'indizio `k` («nato a»): al più sei parole di luogo, poi «il»; l'indice di «il».
fn dopo_il_luogo(t: &Testo, k: usize) -> Option<usize> {
    for j in k + 1..(k + 2 + PAROLE_DEL_LUOGO).min(t.quante()) {
        if !colla_del_luogo(t.colla_prima(j), t.parola(j - 1)) {
            return None;
        }
        if j > k + 1 && PRIMA_DELLA_DATA.contains(&t.chiave(j)) {
            return Some(j);
        }
    }
    None
}

/// La colla fra le parole di un luogo: spazi, apostrofi, parentesi, virgola, trattino; il punto
/// solo dopo un'abbreviazione di una o due lettere («S. Giovanni»).
fn colla_del_luogo(colla: &str, parola_prima: &str) -> bool {
    let ammessa = !colla.is_empty() && colla.len() <= 4 && colla.chars().all(|c| matches!(c, ' ' | '\'' | '’' | '(' | ')' | ',' | '-' | '.'));
    ammessa && (!colla.contains('.') || parola_prima.chars().count() <= 2)
}

fn valore(s: &str) -> u32 {
    s.parse().unwrap_or(0)
}

fn giorno(s: &str) -> bool {
    (1..=2).contains(&s.len()) && (1..=31).contains(&valore(s))
}

fn mese(s: &str) -> bool {
    (1..=2).contains(&s.len()) && (1..=12).contains(&valore(s))
}

fn anno(s: &str) -> bool {
    s.len() == 2 || (s.len() == 4 && (1800..=2100).contains(&valore(s)))
}

/// gg/mm/aaaa, gg-mm-aa, gg.mm.aaaa (stesso separatore) o aaaa-mm-gg.
fn numerica(t: &Testo, k: usize) -> Option<usize> {
    if k + 2 >= t.quante() || !(t.cifre(k) && t.cifre(k + 1) && t.cifre(k + 2)) {
        return None;
    }
    let (s1, s2) = (t.colla_dopo(k), t.colla_dopo(k + 1));
    if s1 != s2 || !matches!(s1, "/" | "-" | ".") {
        return None;
    }
    let (a, b, c) = (t.parola(k), t.parola(k + 1), t.parola(k + 2));
    let gma = giorno(a) && mese(b) && anno(c);
    let amg = a.len() == 4 && anno(a) && mese(b) && giorno(c);
    (gma || amg).then_some(k + 2)
}

/// Il giorno scritto con le cifre, anche «1º».
fn giorno_scritto(t: &Testo, k: usize) -> bool {
    let p = t.parola(k);
    giorno(p.strip_suffix('º').unwrap_or(p))
}

/// «3 marzo 1950», «1° marzo 1950», «3 mar. 1950», «3 de marzo de 1950».
fn giorno_mese_anno(t: &Testo, k: usize) -> Option<usize> {
    if !giorno_scritto(t, k) || !matches!(t.colla_dopo(k), " " | "° " | "º ") {
        return None;
    }
    let mut m = k + 1;
    if t.chiave(m) == "de" && t.colla_dopo(m) == " " {
        m += 1;
    }
    numero_del_mese(t.chiave(m))?;
    let mut y = m + 1;
    if t.chiave(y) == "de" && matches!(t.colla_dopo(m), " ") && t.colla_dopo(y) == " " {
        y += 1;
    } else if !matches!(t.colla_dopo(m), " " | ". " | ", ") {
        return None;
    }
    (t.cifre(y) && t.parola(y).len() == 4 && anno(t.parola(y))).then_some(y)
}

/// «March 3, 1950».
fn mese_giorno_anno(t: &Testo, k: usize) -> Option<usize> {
    if numero_del_mese(t.chiave(k)).is_none() || !matches!(t.colla_dopo(k), " " | ". ") || !t.cifre(k + 1) || !giorno(t.parola(k + 1)) {
        return None;
    }
    let y = k + 2;
    (matches!(t.colla_dopo(k + 1), " " | ", ") && t.cifre(y) && t.parola(y).len() == 4 && anno(t.parola(y))).then_some(y)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::{Fonte, Tipo};

    fn valori(testo: &str) -> Vec<&str> {
        let t = Testo::nuovo(testo);
        let mut v = Vec::new();
        cerca(&t, &mut v);
        v.sort_by_key(|x| x.da);
        v.dedup();
        assert!(v.iter().all(|x| x.tipo == Tipo::DataDiNascita && x.fonte == Fonte::Indizio));
        v.into_iter().map(|x| &testo[x.da..x.a]).collect()
    }

    #[test]
    fn le_date_dopo_un_indizio_di_nascita_si_prendono() {
        for (testo, data) in [
            ("nato il 03/12/1950, ricoverato", "03/12/1950"),
            ("nata il 3-12-1950", "3-12-1950"),
            ("nato/a il 03.12.50", "03.12.50"),
            ("Nato il 1950-12-03", "1950-12-03"),
            ("data di nascita: 03/12/1950", "03/12/1950"),
            ("Data nascita 03/12/1950", "03/12/1950"),
            ("D.d.N. 03/12/1950", "03/12/1950"),
            ("DDN: 03/12/1950", "03/12/1950"),
            ("Rossi Mario n. il 03/12/1950", "03/12/1950"),
            ("Date of birth: 03/12/1950", "03/12/1950"),
            ("DOB 1950-12-03", "1950-12-03"),
            ("born on 3 March 1950", "3 March 1950"),
            ("born on March 3, 1950", "March 3, 1950"),
            ("nacida el 03/12/1950", "03/12/1950"),
            ("nacido el 3 de marzo de 1950", "3 de marzo de 1950"),
            ("fecha de nacimiento: 3 de marzo de 1950", "3 de marzo de 1950"),
            ("nato il 3 marzo 1950", "3 marzo 1950"),
            ("nato il 1° marzo 1950", "1° marzo 1950"),
            ("nata il 1º dicembre 1950", "1º dicembre 1950"),
            ("nato il 3 mar. 1950", "3 mar. 1950"),
            ("data di nascita:\n03/12/1950", "03/12/1950"),
        ] {
            assert_eq!(valori(testo), [data], "{testo:?}");
        }
    }

    #[test]
    fn nato_a_un_luogo_il_si_prende() {
        assert_eq!(valori("nato a Roma il 03/12/1950"), ["03/12/1950"]);
        assert_eq!(valori("nata a San Donato Milanese (MI) il 15/06/1975"), ["15/06/1975"]);
        assert_eq!(valori("nato/a a Reggio nell'Emilia il 3 marzo 1950"), ["3 marzo 1950"]);
        assert_eq!(valori("nato a S. Giovanni Rotondo il 03/12/1950"), ["03/12/1950"]);
        assert_eq!(valori("born in Madrid on 03/12/1950"), ["03/12/1950"]);
        assert_eq!(valori("nacida en Sevilla el 03/12/1950"), ["03/12/1950"]);
    }

    /// Revisione del 12/12, B8: «Data nasc.» e «D.N.».
    #[test]
    fn data_nasc_e_d_n_sono_indizi_di_nascita() {
        assert_eq!(valori("Data nasc.: 03/12/1950"), ["03/12/1950"]);
        assert_eq!(valori("D.N. 03/12/1950"), ["03/12/1950"]);
        assert_eq!(valori("Nasc. 03/12/1950"), ["03/12/1950"]);
    }

    /// Revisione del 12/12, B7: l'indice di Apgar alla nascita non è una data di nascita.
    #[test]
    fn l_apgar_alla_nascita_non_e_una_data() {
        for testo in ["Indice di Apgar alla nascita 8-9-10", "Apgar alla nascita: 7-8-9", "punteggio alla nascita 8-9-10"] {
            assert!(valori(testo).is_empty(), "{testo:?} -> {:?}", valori(testo));
        }
        assert_eq!(valori("data di nascita: 8-9-50"), ["8-9-50"]);
        assert_eq!(valori("nascita: 8-9-1950"), ["8-9-1950"]);
    }

    #[test]
    fn le_altre_date_restano() {
        for testo in [
            "ricoverato il 12/03/2026",
            "esame del 03/12/2026",
            "data del ricovero: 12/03/2026",
            "dimesso il 3 marzo 2026",
            "nato a Roma. Il 03/12/2026 ricoverato",
            "nato a termine; il 03/12/2026 vaccinato",
            "peso alla nascita 3/4 kg",
            "nato il giorno 3",
            "nato il 32/13/1950",
            "nato il 31/12",
            "il paziente è nato. Il 03/12/2026",
        ] {
            assert!(valori(testo).is_empty(), "{testo:?} -> {:?}", valori(testo));
        }
    }
}
