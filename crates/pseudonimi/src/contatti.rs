//! Email e numeri di telefono.
//!
//! Il telefono è il dato più facile da confondere con un valore di laboratorio, una data o un
//! protocollo: senza etichetta si prende solo una forma tipica (cellulare italiano di 9-10 cifre
//! che comincia con 3, fisso di 6-11 cifre che comincia con 0 e non con 00, prefisso +39 o
//! 0039, numero estero col +) e solo se le cifre non continuano in un numero più lungo, non
//! hanno virgola o punto decimale, non sono una data, non sono migliaia separate da punti o
//! spazi, non hanno un'unità di misura dopo e non vengono dopo «prot.», «codice», «lotto».

use crate::parole::{Etichette, Testo, di_parola, spazio, trattino};
use crate::{Fonte, Tipo, Trovato};

/// Email e telefoni del testo.
pub(crate) fn cerca(t: &Testo, out: &mut Vec<Trovato>) {
    email(t.s, out);
    telefoni(t, out);
}

/// Per i residui: file di 9 o più cifre attaccate, che sembrano un telefono o un codice.
pub(crate) fn cifre_lunghe(t: &Testo) -> Vec<Trovato> {
    (0..t.quante())
        .filter(|&i| t.parole[i].a - t.parole[i].da >= 9 && t.cifre(i))
        .map(|i| Trovato { da: t.parole[i].da, a: t.parole[i].a, tipo: Tipo::Altro, fonte: Fonte::Indizio })
        .collect()
}

// --- Email ---

/// Un carattere della parte prima della chiocciola.
fn locale(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

/// Un carattere del dominio.
fn dominio(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

/// Il dominio ha la forma giusta: almeno due parti separate da punti, nessuna vuota o che
/// comincia o finisce con un trattino, l'ultima di sole lettere e lunga almeno 2.
fn dominio_valido(d: &str) -> bool {
    let parti: Vec<&str> = d.split('.').collect();
    parti.len() >= 2
        && parti.iter().all(|p| !p.is_empty() && !p.starts_with('-') && !p.ends_with('-'))
        && parti.last().is_some_and(|tld| tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic()))
}

/// Le email: attorno a ogni chiocciola, la parte locale e il dominio; punti e trattini in fondo
/// (fine frase) restano fuori.
fn email(s: &str, out: &mut Vec<Trovato>) {
    let b = s.as_bytes();
    let mut cerca_da = 0;
    while let Some(k) = s[cerca_da..].find('@') {
        let at = cerca_da + k;
        cerca_da = at + 1;
        let mut da = at;
        while da > 0 && locale(b[da - 1]) {
            da -= 1;
        }
        while da < at && b[da] == b'.' {
            da += 1;
        }
        let mut a = at + 1;
        while a < b.len() && dominio(b[a]) {
            a += 1;
        }
        while a > at + 1 && matches!(b[a - 1], b'.' | b'-') {
            a -= 1;
        }
        if da == at || b[at - 1] == b'.' || !dominio_valido(&s[at + 1..a]) {
            continue;
        }
        let prima_ok = s[..da].chars().next_back().is_none_or(|c| !di_parola(c));
        let dopo_ok = s[a..].chars().next().is_none_or(|c| !di_parola(c));
        if prima_ok && dopo_ok {
            out.push(Trovato { da, a, tipo: Tipo::Email, fonte: Fonte::Regola });
        }
    }
}

// --- Telefono ---

/// Le etichette dei telefoni: con una di queste subito prima basta meno.
const ETICHETTE_TEL: Etichette = Etichette::nuove(&[
    &["tel"],
    &["telefono"],
    &["telef"],
    &["telefonico"],
    &["cell"],
    &["cellulare"],
    &["cel"],
    &["fax"],
    &["mobile"],
    &["phone"],
    &["ph"],
    &["telephone"],
    &["tfno"],
    &["tlf"],
    &["movil"],
    &["recapito"],
    &["recapiti"],
    &["whatsapp"],
]);

/// Le etichette dopo cui un numero non è un telefono ma un protocollo, un codice, un conto.
const NON_TELEFONO: Etichette = Etichette::nuove(&[
    &["prot"],
    &["protocollo"],
    &["pratica"],
    &["rif"],
    &["riferimento"],
    &["fattura"],
    &["ordine"],
    &["lotto"],
    &["lot"],
    &["cod"],
    &["codice"],
    &["id"],
    &["nosologico"],
    &["cartella"],
    &["clinica"],
    &["matricola"],
    &["sdo"],
    &["mrn"],
    &["ricetta"],
    &["nre"],
    &["impegnativa"],
    &["cup"],
    &["ref"],
    &["episodio"],
    &["referto"],
    &["richiesta"],
    &["accettazione"],
    &["campione"],
    &["provetta"],
    &["iban"],
    &["conto"],
    &["tessera"],
    &["fiscale"],
    &["aic"],
    &["minsan"],
    &["batch"],
    &["barre"],
]);

/// Le unità di misura: un numero seguito da una di queste è una misura, non un telefono.
const UNITA: &[&str] = &[
    "mg", "g", "kg", "mcg", "ug", "ng", "pg", "ml", "l", "dl", "cl", "ui", "u", "iu", "mui", "mmol", "mol", "meq", "mmhg", "mm", "cm", "m", "km",
    "ufc", "cfu", "cp", "cpr", "cps", "fl", "gtt", "kcal", "cal", "bpm", "h", "min", "sec", "gg", "mm3", "copie",
];

/// Quanti gruppi di cifre al più in una fila: oltre, non è un telefono.
const MASSIMO_GRUPPI: usize = 12;

/// Una fila di gruppi di cifre uniti da separatori corti, con il «+» o la parentesi davanti.
struct Fila {
    /// La prima parola (gruppo) della fila.
    prima: usize,
    /// I gruppi di cifre, in byte.
    gruppi: Vec<(usize, usize)>,
    /// Quello che c'è fra un gruppo e il successivo, con gli spazi e i trattini tipografici
    /// scritti come quelli normali (vedi [`normale`]).
    connettori: Vec<String>,
    /// Dove comincia il primo gruppo, col «+» e la parentesi se ci sono.
    da: usize,
    piu: bool,
}

/// Quello che può stare fra due gruppi di cifre di un telefono: al più 3 caratteri fra spazi (al
/// più due, anche non separabili o fini), un solo punto, trattino (anche tipografico) o barra,
/// una parentesi aperta e una chiusa.
fn connettore(c: &str) -> bool {
    if c.is_empty() || c.chars().count() > 3 {
        return false;
    }
    let (mut segni, mut spazi, mut aperte, mut chiuse) = (0, 0, 0, 0);
    for ch in c.chars() {
        match ch {
            '.' | '/' => segni += 1,
            '(' => aperte += 1,
            ')' => chiuse += 1,
            ch if trattino(ch) => segni += 1,
            ch if spazio(ch) && ch != '\t' => spazi += 1,
            _ => return false,
        }
    }
    segni <= 1 && spazi <= 2 && aperte <= 1 && chiuse <= 1
}

/// Il connettore con gli spazi tipografici scritti « » e i trattini «-»: i confronti con le
/// date e le migliaia vedono così la stessa cosa, e le posizioni in byte restano quelle del
/// testo.
fn normale(c: &str) -> String {
    c.chars()
        .map(|ch| {
            if spazio(ch) {
                ' '
            } else if trattino(ch) {
                '-'
            } else {
                ch
            }
        })
        .collect()
}

/// Fra due telefoni di seguito il taglio va dove il connettore ha uno spazio.
fn si_taglia(c: &str) -> bool {
    c.chars().any(spazio)
}

/// Il numero nazionale italiano ha la forma di un cellulare (3, 9-10 cifre) o di un fisso (0 non
/// seguito da 0, 6-11 cifre).
fn italiano(c: &str) -> bool {
    (c.starts_with('3') && (9..=10).contains(&c.len())) || (c.starts_with('0') && !c.starts_with("00") && (6..=11).contains(&c.len()))
}

/// I gruppi sono una data: g/m/a (anno di 2 o 4 cifre), a-m-g, m/a.
fn data(gruppi: &[&str], connettori: &[String]) -> bool {
    let valore = |g: &str| g.parse::<u32>().unwrap_or(0);
    let stesso = connettori.windows(2).all(|w| w[0] == w[1]);
    let giorno = |g: &str| g.len() <= 2 && (1..=31).contains(&valore(g));
    let mese = |g: &str| g.len() <= 2 && (1..=12).contains(&valore(g));
    let anno4 = |g: &str| g.len() == 4 && (g.starts_with("19") || g.starts_with("20"));
    match gruppi {
        [g, m, a] => stesso && ((giorno(g) && mese(m) && (a.len() == 2 || anno4(a))) || (anno4(g) && mese(m) && giorno(a))),
        [m, a] => mese(m) && anno4(a) && connettori.iter().all(|c| !c.contains(' ')),
        // Un intervallo (revisione del 12/12, B1): «08.00-20.00», «07.30 - 19.30»,
        // «01/02-05/02».
        [a, b, c, d] => {
            let a_coppie = connettori[0] == connettori[2] && matches!(connettori[0].as_str(), "." | "/") && connettori[1].trim() == "-";
            let ora = |h: &str, m: &str| h.len() <= 2 && valore(h) <= 23 && m.len() == 2 && valore(m) <= 59;
            a_coppie && ((ora(a, b) && ora(c, d)) || (giorno(a) && mese(b) && giorno(c) && mese(d)))
        }
        _ => false,
    }
}

/// Un gruppo solo di 6 o 8 cifre che è una data valida: «010226», «01022026» (revisione del
/// 12/12, B1). Senza etichetta non è un telefono.
fn data_compatta(gruppi: &[&str]) -> bool {
    let [g] = gruppi else { return false };
    let numero = |a: usize, b: usize| g.get(a..b).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let (giorno, mese) = (numero(0, 2), numero(2, 4));
    let anno_ok = match g.len() {
        6 => true,
        8 => (1900..=2099).contains(&numero(4, 8)),
        _ => false,
    };
    anno_ok && (1..=31).contains(&giorno) && (1..=12).contains(&mese)
}

/// I gruppi sono un numero con le migliaia separate («350.000.000», «300 000 000»): il primo di
/// 1-3 cifre, gli altri di 3, tutti uniti dallo stesso punto o spazio.
fn migliaia(gruppi: &[&str], connettori: &[String]) -> bool {
    gruppi.len() >= 2
        && (1..=3).contains(&gruppi[0].len())
        && gruppi[1..].iter().all(|g| g.len() == 3)
        && (connettori.iter().all(|c| c == ".") || connettori.iter().all(|c| c == " "))
}

/// Dopo `a` (saltato al più uno spazio) c'è un'unità di misura, un «%» o una barra con lettere.
pub(crate) fn unita_dopo(s: &str, a: usize) -> bool {
    let resto = s[a..].strip_prefix(' ').unwrap_or(&s[a..]);
    if resto.starts_with(['%', '‰', '/', '°']) {
        return true;
    }
    let fine = resto.find(|c: char| !c.is_alphanumeric()).unwrap_or(resto.len());
    let parola = &resto[..fine];
    parola == "µg" || UNITA.iter().any(|u| u.eq_ignore_ascii_case(parola))
}

/// Le file di cifre del testo, ognuna valutata a parte.
fn telefoni(t: &Testo, out: &mut Vec<Trovato>) {
    let mut i = 0;
    while i < t.quante() {
        if !t.cifre(i) {
            i += 1;
            continue;
        }
        // Prima l'estensione e il conto delle cifre, senza allocare: quasi tutti i numeri di un
        // referto (valori, dosi, ore) hanno meno di 6 cifre e si scartano qui.
        let mut j = i;
        let mut cifre = t.parole[i].a - t.parole[i].da;
        while j + 1 < t.quante() && j + 1 - i < MASSIMO_GRUPPI && t.cifre(j + 1) && connettore(t.colla_dopo(j)) {
            j += 1;
            cifre += t.parole[j].a - t.parole[j].da;
        }
        // Senza etichetta, un pezzo con la forma tipica comincia col «+» o con 0 o 3, all'inizio
        // della fila o dopo un connettore con lo spazio: se non ce n'è nessuno (date, valori,
        // migliaia: quasi tutte le file), senza etichetta si scarta subito, prima di allocare.
        let byte = t.s.as_bytes();
        let puo_cominciare = |k: usize| matches!(byte[t.parole[k].da], b'0' | b'3') && (k == i || si_taglia(t.colla_dopo(k - 1)));
        let possibile = t.s[..t.parole[i].da].ends_with('+') || (i..=j).any(puo_cominciare);
        if cifre >= 6 && (possibile || t.etichetta_prima(i, &ETICHETTE_TEL)) {
            valuta_fila(t, &fila_da(t, i, j), out);
        }
        i = j + 1;
    }
}

/// La fila di cifre dalla parola `i` alla parola `j`.
fn fila_da(t: &Testo, i: usize, j: usize) -> Fila {
    let gruppi: Vec<(usize, usize)> = (i..=j).map(|k| (t.parole[k].da, t.parole[k].a)).collect();
    let connettori: Vec<String> = (i..j).map(|k| normale(t.colla_dopo(k))).collect();
    let prima = &t.s[..t.parole[i].da];
    let mut da = t.parole[i].da;
    let piu = prima.ends_with('+');
    if piu {
        da -= 1;
    }
    let chiusa = connettori.first().is_some_and(|c| c.contains(')'));
    if chiusa && t.s[..da].ends_with('(') {
        da -= 1;
    }
    Fila { prima: i, gruppi, connettori, da, piu }
}

/// Il confine a sinistra della fila: non attaccata a una parola, a un codice («ICD-», «A/») o a
/// un numero con la virgola.
fn confine_sinistro(s: &str, da: usize) -> bool {
    let mut prima = s[..da].chars().rev();
    let (c1, c2) = (prima.next(), prima.next());
    match (c1, c2) {
        (Some(c), _) if di_parola(c) => false,
        (Some('-' | '/'), Some(c)) if di_parola(c) => false,
        (Some(',' | '.'), Some(c)) if c.is_ascii_digit() => false,
        _ => true,
    }
}

/// Dopo la fila non c'è una parte decimale («,5»).
fn confine_destro(s: &str, a: usize) -> bool {
    let mut dopo = s[a..].chars();
    !matches!((dopo.next(), dopo.next()), (Some(',' | '.'), Some(c)) if c.is_ascii_digit())
}

/// Sceglie i telefoni dentro una fila: senza etichetta i pezzi con la forma tipica, tagliati
/// solo dove il connettore ha uno spazio; con l'etichetta, se nessun pezzo ha la forma tipica,
/// la fila intera da 6 a 15 cifre.
fn valuta_fila(t: &Testo, fila: &Fila, out: &mut Vec<Trovato>) {
    let n = fila.gruppi.len();
    let fine = fila.gruppi[n - 1].1;
    let cifre: usize = fila.gruppi.iter().map(|&(da, a)| a - da).sum();
    if cifre < 6 || !confine_sinistro(t.s, fila.da) || !confine_destro(t.s, fine) {
        return;
    }
    let testi: Vec<&str> = fila.gruppi.iter().map(|&(da, a)| &t.s[da..a]).collect();
    // Prima la forma tipica senza etichetta; le etichette (che costano) solo se servono.
    let mut presi = pezzi(t, fila, &testi, false);
    let etichetta = if presi.is_empty() {
        if !t.etichetta_prima(fila.prima, &ETICHETTE_TEL) {
            return;
        }
        presi = pezzi(t, fila, &testi, true);
        if presi.is_empty() && (6..=15).contains(&cifre) && !data(&testi, &fila.connettori) {
            presi.push((fila.da, fine));
        }
        true
    } else {
        t.etichetta_prima(fila.prima, &ETICHETTE_TEL)
    };
    if presi.is_empty() || t.etichetta_prima(fila.prima, &NON_TELEFONO) {
        return;
    }
    let fonte = if etichetta { Fonte::Indizio } else { Fonte::Regola };
    out.extend(presi.into_iter().map(|(da, a)| Trovato { da, a, tipo: Tipo::Telefono, fonte }));
}

/// I pezzi della fila con la forma tipica, tagliati solo dove il connettore ha uno spazio, il
/// più lungo per primo. Con `etichetta` valgono anche migliaia e unità di misura dopo.
fn pezzi(t: &Testo, fila: &Fila, testi: &[&str], etichetta: bool) -> Vec<(usize, usize)> {
    let n = testi.len();
    let mut presi = Vec::new();
    let mut a = 0;
    while a < n {
        if a > 0 && !si_taglia(&fila.connettori[a - 1]) {
            a += 1;
            continue;
        }
        // Un telefono ha al più 15 cifre (0039 e 11 cifre, o un numero estero): i pezzi più lunghi
        // non si provano nemmeno.
        let mut ultimo = a + 1;
        let mut cifre = testi[a].len();
        while ultimo < n && cifre + testi[ultimo].len() <= 15 {
            cifre += testi[ultimo].len();
            ultimo += 1;
        }
        let presa = (a + 1..=ultimo).rev().find(|&b| (b == n || si_taglia(&fila.connettori[b - 1])) && forma_tipica(t, fila, testi, a, b, etichetta));
        match presa {
            Some(b) => {
                let da = if a == 0 { fila.da } else { fila.gruppi[a].0 };
                presi.push((da, fila.gruppi[b - 1].1));
                a = b;
            }
            None => a += 1,
        }
    }
    presi
}

/// I gruppi `a..b` della fila hanno la forma tipica di un telefono.
fn forma_tipica(t: &Testo, fila: &Fila, testi: &[&str], a: usize, b: usize, etichetta: bool) -> bool {
    let gruppi = &testi[a..b];
    let connettori = &fila.connettori[a..b - 1];
    let piu = fila.piu && a == 0;
    if data(gruppi, connettori) {
        return false;
    }
    if !etichetta && !piu && (migliaia(gruppi, connettori) || data_compatta(gruppi) || (b == testi.len() && unita_dopo(t.s, fila.gruppi[b - 1].1))) {
        return false;
    }
    let cifre: String = gruppi.concat();
    if piu {
        match cifre.strip_prefix("39") {
            Some(nazionale) => italiano(nazionale),
            None => !cifre.starts_with('0') && (8..=15).contains(&cifre.len()),
        }
    } else if let Some(nazionale) = cifre.strip_prefix("0039") {
        italiano(nazionale)
    } else {
        italiano(&cifre)
    }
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

    fn valori(testo: &str) -> Vec<&str> {
        trovati(testo).into_iter().map(|(v, _, _)| v).collect()
    }

    #[test]
    fn l_email_si_prende_senza_la_punteggiatura_di_fine_frase() {
        assert_eq!(trovati("scrivere a mario.rossi@asl.example.it."), [("mario.rossi@asl.example.it", Tipo::Email, Fonte::Regola)]);
        assert_eq!(valori("<anna_b+tag@ospedale.example.org>, grazie"), ["anna_b+tag@ospedale.example.org"]);
        assert_eq!(valori("Mario.Rossi@Example.COM;"), ["Mario.Rossi@Example.COM"]);
        assert_eq!(valori("(info@studio-medico.example.it)"), ["info@studio-medico.example.it"]);
    }

    #[test]
    fn quello_che_non_ha_la_forma_di_un_email_non_si_prende() {
        for testo in ["x@y", "@home", "a@.it", "a@b.", "mario@", "@", "a@b.c", "a@-b.it", "1@2.34"] {
            assert!(valori(testo).is_empty(), "{testo:?}");
        }
    }

    #[test]
    fn i_cellulari_italiani_con_e_senza_prefisso() {
        for numero in [
            "+39 335 1234567",
            "+39-335-1234567",
            "+39.335.1234567",
            "0039 335 1234567",
            "(+39) 335 1234567",
            "335 1234567",
            "335-123-4567",
            "335.123.4567",
            "335/1234567",
            "3351234567",
            "+393351234567",
        ] {
            let testo = format!("chiamare {numero}, grazie");
            assert_eq!(trovati(&testo), [(numero, Tipo::Telefono, Fonte::Regola)], "{testo:?}");
        }
    }

    #[test]
    fn i_fissi_italiani_con_e_senza_prefisso() {
        for numero in ["06 12345678", "02/1234567", "0471 123456", "(02) 1234567", "+39 06 1234567", "0039 02 12345678", "06-1234-5678"] {
            let testo = format!("Ambulatorio: {numero}.");
            assert_eq!(valori(&testo), [numero], "{testo:?}");
        }
    }

    #[test]
    fn i_numeri_esteri_col_piu() {
        assert_eq!(valori("London +44 20 7946 0958 ok"), ["+44 20 7946 0958"]);
        assert_eq!(valori("NY +1 (212) 555-1234"), ["+1 (212) 555-1234"]);
        assert_eq!(valori("Madrid +34 912 345 678"), ["+34 912 345 678"]);
    }

    #[test]
    fn con_l_etichetta_basta_meno() {
        assert_eq!(trovati("tel. 800 123456"), [("800 123456", Tipo::Telefono, Fonte::Indizio)]);
        assert_eq!(valori("Fax: 1234567"), ["1234567"]);
        assert_eq!(valori("Teléfono: 912345678"), ["912345678"]);
        assert_eq!(valori("cell.:3351234567"), ["3351234567"]);
        assert!(valori("tel. 12345").is_empty(), "cinque cifre sono troppo poche anche con l'etichetta");
        assert!(valori("tel. 12/03/2026").is_empty(), "una data resta una data");
    }

    #[test]
    fn due_telefoni_di_seguito_restano_due() {
        assert_eq!(valori("tel. 06 12345678 - 06 87654321"), ["06 12345678", "06 87654321"]);
        assert_eq!(valori("tel. 0612345678, 3351234567"), ["0612345678", "3351234567"]);
        assert_eq!(valori("chiamare il 335 1234567 3 volte"), ["335 1234567"]);
    }

    #[test]
    fn esami_dosi_date_e_ore_non_sono_telefoni() {
        for testo in [
            "PLT 250.000/mm3",
            "Hb 13,5 g/dL",
            "glicemia 98 mg/dl",
            "creatinina 1,02",
            "PA 130/80 mmHg",
            "FC 72 bpm",
            "SpO2 98%",
            "INR 2,5",
            "paracetamolo 1000 mg x 3",
            "enoxaparina 4000 UI s.c.",
            "ICD-9 250.00",
            "DRG 127",
            "ricoverato il 12/03/2026",
            "il 03/12/2026",
            "il 03.12.2026",
            "il 03-12-2026",
            "il 03 12 2026",
            "il 2026-03-12",
            "dal 03/2026",
            "ore 08:30",
            "ore 08.30",
            "0,5 mg",
            "carica 350.000.000 UFC/ml",
            "carica 300 000 000 UFC",
            "CAP 00184 Roma",
            "06100 Perugia",
            "0612345678,5",
            "3,0612345678",
            "0612345678 mg",
            "1234567890123",
            "0123456789012",
            "leucociti 3.500.000",
        ] {
            assert!(valori(testo).is_empty(), "{testo:?} -> {:?}", valori(testo));
        }
    }

    #[test]
    fn protocolli_e_codici_lunghi_non_sono_telefoni() {
        for testo in [
            "prot. n. 0612345678",
            "Protocollo 3351234567",
            "codice 0612345678",
            "lotto 0612345678",
            "nosologico 0312345678",
            "cartella clinica n. 0312345678",
            "rif. 0612345678",
            "pratica n° 3351234567",
            "ICD-0612345678",
            "A/0612345678",
            "x0612345678",
        ] {
            assert!(valori(testo).is_empty(), "{testo:?} -> {:?}", valori(testo));
        }
    }

    #[test]
    fn i_residui_segnalano_le_file_lunghe_di_cifre() {
        let testo = "id 123456789 e 12345678 e 1234567890123";
        let t = Testo::nuovo(testo);
        let v: Vec<&str> = cifre_lunghe(&t).iter().map(|x| &testo[x.da..x.a]).collect();
        assert_eq!(v, ["123456789", "1234567890123"]);
    }

    /// Revisione del 12/12, B1: orari, intervalli di date, date compatte e codici AIC.
    #[test]
    fn orari_intervalli_di_date_e_codici_aic_non_sono_telefoni() {
        for testo in [
            "Terapia infusionale 08.00-20.00",
            "turno 07.30 - 19.30",
            "ossigeno 02.00-06.00",
            "antibiotico dal 01/02-05/02",
            "ricoverato il 01022026",
            "Data prelievo 010226",
            "Tachipirina 1000 mg (AIC 012745093)",
            "Codice AIC 012745093",
            "minsan 012745093",
        ] {
            assert!(valori(testo).is_empty(), "{testo:?} -> {:?}", valori(testo));
        }
        // I telefoni veri restano.
        assert_eq!(valori("chiamare 06123456"), ["06123456"]);
        assert_eq!(valori("chiamare 0612345678"), ["0612345678"]);
    }

    /// Revisione del 12/12, M2: gli spazi non separabili e i trattini tipografici dei documenti
    /// Word.
    #[test]
    fn telefono_tessera_e_iban_con_spazi_e_trattini_tipografici_si_prendono() {
        for (testo, numero) in [
            ("tel. 335\u{a0}1234567", "335\u{a0}1234567"),
            ("chiamare 335\u{a0}1234567", "335\u{a0}1234567"),
            ("cell. +39\u{a0}335\u{a0}1234567", "+39\u{a0}335\u{a0}1234567"),
            ("Cell.: 335\u{202f}1234567", "335\u{202f}1234567"),
            ("Tel. 335 \u{2013} 1234567", "335 \u{2013} 1234567"),
            ("Tel. 335\u{2011}1234567", "335\u{2011}1234567"),
            ("Tel. 06\u{2009}1234\u{2009}5678", "06\u{2009}1234\u{2009}5678"),
        ] {
            assert_eq!(valori(testo), [numero], "{testo:?}");
        }
        // Le migliaia separate da uno spazio fine restano un valore.
        assert!(valori("carica 350\u{202f}000\u{202f}000 UFC").is_empty());
        assert!(crate::cerca("TS 80380\u{a0}00050\u{a0}00123\u{a0}45678").iter().any(|t| t.tipo == Tipo::TesseraSanitaria));
        assert!(crate::cerca("IBAN IT60\u{a0}X054\u{a0}2811\u{a0}1010\u{a0}0000\u{a0}0123\u{a0}456").iter().any(|t| t.tipo == Tipo::Iban));
    }
}
