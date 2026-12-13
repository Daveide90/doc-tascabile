//! Il numero di cartella clinica, il nosologico, la SDO, l'ID del paziente: solo dopo il loro
//! indizio, e solo il codice che segue (cifre, lettere, «/», «-»), mai le parole.

use crate::parole::{Filtro, Testo, colla_di_etichetta, di_parola};
use crate::{Fonte, Tipo, Trovato};

/// Gli indizi, e se vogliono «n.» prima del codice («episodio n. 3», ma non «episodio di
/// dispnea»; «cartella n° 5», ma non «la cartella 3»).
const INDIZI: &[(&[&str], bool)] = &[
    (&["cartella", "clinica"], false),
    (&["cartella"], true),
    (&["n", "cartella"], false),
    (&["numero", "cartella"], false),
    (&["numero", "di", "cartella"], false),
    (&["num", "cartella"], false),
    (&["nosologico"], false),
    (&["sdo"], false),
    (&["id", "paziente"], false),
    (&["codice", "paziente"], false),
    (&["cod", "paziente"], false),
    (&["patient", "id"], false),
    (&["id", "paciente"], false),
    (&["episodio"], true),
    (&["mrn"], false),
    (&["historia", "clinica"], false),
    (&["nhc"], false),
];

/// Le parole che possono stare fra l'indizio e il codice: «n.», «n°», «nº», «nr.», «numero».
const RIEMPITIVI: &[&str] = &["n", "nr", "num", "numero", "no", "o"];

/// Quanti byte al più ha un codice.
const MASSIMO_CODICE: usize = 40;

/// Le prime parole degli indizi, per scartare in fretta le altre.
pub(crate) const PRIME: Filtro = Filtro::da_parole(&[
    "cartella",
    "n",
    "numero",
    "num",
    "nosologico",
    "sdo",
    "id",
    "codice",
    "cod",
    "patient",
    "episodio",
    "mrn",
    "historia",
    "nhc",
]);

/// I numeri di cartella del testo.
#[cfg(test)]
pub(crate) fn cerca(t: &Testo, out: &mut Vec<Trovato>) {
    cerca_in(t, &t.indici(&PRIME), out);
}

/// Come `cerca`, sulle parole che [`PRIME`] ammette, calcolate una volta per tutti gli scanner.
pub(crate) fn cerca_in(t: &Testo, indici: &[usize], out: &mut Vec<Trovato>) {
    for &i in indici {
        let chiave = t.chiave(i);
        for &(indizio, serve_n) in INDIZI.iter().filter(|(s, _)| s[0] == chiave) {
            let Some(k) = t.segue(i, indizio) else { continue };
            let mut j = k + 1;
            let mut con_n = false;
            while j < t.quante() && RIEMPITIVI.contains(&t.chiave(j)) && colla_di_etichetta(t.colla_prima(j), 8) {
                con_n = true;
                j += 1;
            }
            if j >= t.quante() || (serve_n && !con_n) || !colla_di_etichetta(t.colla_prima(j), 8) {
                continue;
            }
            if let Some(a) = codice_da(t.s, t.parole[j].da) {
                out.push(Trovato { da: t.parole[j].da, a, tipo: Tipo::Cartella, fonte: Fonte::Indizio });
            }
        }
    }
}

/// La fine del codice che comincia in `da`: lettere e cifre ASCII, «/» e «-», almeno una cifra,
/// senza «/» e «-» in fondo, e attaccato a nessun'altra lettera.
fn codice_da(s: &str, da: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut a = da;
    while a < b.len() && a - da < MASSIMO_CODICE && (b[a].is_ascii_alphanumeric() || matches!(b[a], b'/' | b'-')) {
        a += 1;
    }
    while a > da && matches!(b[a - 1], b'/' | b'-') {
        a -= 1;
    }
    let codice = &b[da..a];
    let staccato = s[a..].chars().next().is_none_or(|c| !di_parola(c));
    (codice.iter().any(u8::is_ascii_digit) && staccato).then_some(a)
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
        assert!(v.iter().all(|x| x.tipo == Tipo::Cartella && x.fonte == Fonte::Indizio));
        v.into_iter().map(|x| &testo[x.da..x.a]).collect()
    }

    #[test]
    fn il_codice_dopo_l_indizio_si_prende() {
        for (testo, codice) in [
            ("Cartella clinica n. 2026/012345 del 12/03/2026", "2026/012345"),
            ("Cartella clinica 2026/012345", "2026/012345"),
            ("cartella n° 12345", "12345"),
            ("cartella nº 12345", "12345"),
            ("N. cartella: AB-1234", "AB-1234"),
            ("numero di cartella 778899", "778899"),
            ("Nosologico 2026012345", "2026012345"),
            ("n. nosologico: 2026012345", "2026012345"),
            ("SDO n. 2026/12345.", "2026/12345"),
            ("ID paziente: PZ-00123", "PZ-00123"),
            ("codice paziente 998877", "998877"),
            ("Episodio n. 456789", "456789"),
            ("MRN: 12345678", "12345678"),
            ("Patient ID 12345678", "12345678"),
            ("historia clínica n.º 445566", "445566"),
            ("cartella clinica n. 2026/012345-", "2026/012345"),
        ] {
            assert_eq!(valori(testo), [codice], "{testo:?}");
        }
    }

    #[test]
    fn le_parole_dopo_l_indizio_restano() {
        for testo in [
            "cartella clinica allegata",
            "cartella clinica del paziente",
            "episodio di dispnea",
            "episodio 2",
            "nosologico: vedi sopra",
            "la cartella 3 è nell'armadio",
            "cartella clinica n. A12è",
        ] {
            assert!(valori(testo).is_empty(), "{testo:?} -> {:?}", valori(testo));
        }
    }
}
