//! La stessa persona ha un segnaposto solo (12/12, D1): «Zanzibar Kilimangiaro», «il sig.
//! Kilimangiaro» e «Kilimangiaro Zanzibar» diventano tutti `[NOME_1]`, così l'IA non crede che
//! siano tre persone e il testo resta comprensibile.
//!
//! Ogni nome ha una «forma»: le sue unità, senza maiuscole e accenti, in ordine alfabetico. Una
//! unità è una parola, con le particelle che ha davanti («de luca»): «Luca» non è «De Luca».
//! Le stesse unità in un altro ordine danno la stessa forma, cioè la stessa persona.
//!
//! Si unisce al nome intero solo la parte di UNA unità (il cognome da solo, il nome da solo), e
//! solo se nel testo c'è un solo nome intero che la contiene (revisione finale del 12/12, R1).
//! Due nomi interi diversi sono due persone, anche se uno sta dentro l'altro: «Maria
//! Kilimangiaro» e la figlia «Anna Maria Kilimangiaro». Nel dubbio due segnaposto: è l'errore
//! sicuro, perché l'IA vede due persone e il ritorno resta esatto. Una parte che sta in due o più
//! nomi interi («Rossi», con «Mario Rossi» e «Anna Rossi») resta per conto suo: non si sa di chi
//! è. Contano anche i nomi interi che il testo ha ma che adesso non sono scelti (il medico
//! lasciato in chiaro con un tocco): il suo cognome da solo non diventa il paziente.

use std::collections::HashMap;

use crate::parole::{Testo, chiave_di, combinante, piega};

/// La forma di un nome: le unità piegate (minuscole, senza accenti) e ordinate. Le particelle
/// dei cognomi («De», «Di», «Della», «Van»…) stanno con la parola che le segue.
pub(crate) fn forma(valore: &str) -> Vec<String> {
    let t = Testo::nuovo(valore);
    let parole: Vec<String> = (0..t.quante())
        .map(|i| {
            let chiave = chiave_di(t.parola(i));
            if chiave.is_empty() { t.parola(i).chars().filter(|&c| !combinante(c)).map(piega).collect() } else { chiave }
        })
        .collect();
    let mut unita: Vec<String> = Vec::new();
    let mut particelle = String::new();
    for (i, parola) in parole.iter().enumerate() {
        if i + 1 < parole.len() && crate::nomi::PARTICELLE.contains(&parola.as_str()) {
            particelle.push_str(parola);
            particelle.push(' ');
        } else {
            unita.push(format!("{particelle}{parola}"));
            particelle.clear();
        }
    }
    unita.sort_unstable();
    unita
}

/// In quanti nomi interi diversi sta un'unità.
#[derive(Clone, Copy)]
enum Dentro {
    /// In uno solo: quale, fra le forme scelte; `None` se è un nome che adesso non è scelto.
    Uno(Option<usize>),
    /// In due o più.
    Tanti,
}

/// Per ogni forma, il rappresentante della sua persona (un indice fra le forme diverse, uguale
/// per tutte le forme della stessa persona): la forma stessa, o per una forma di una sola unità
/// l'unico nome intero che la contiene. Le forme uguali hanno lo stesso rappresentante; una forma
/// vuota o di più unità sta per conto suo. `note`: le forme dei nomi del testo che adesso non
/// sono scelti, che contano per dire se una parte sta in un nome solo. Una passata sulle unità:
/// il costo è lineare.
pub(crate) fn persone(forme: &[Vec<String>], note: &[Vec<String>]) -> Vec<usize> {
    // Le forme diverse.
    let mut uniche: Vec<&[String]> = Vec::new();
    let mut posto: HashMap<&[String], usize> = HashMap::new();
    let indici: Vec<usize> = forme
        .iter()
        .map(|f| {
            *posto.entry(f.as_slice()).or_insert_with(|| {
                uniche.push(f.as_slice());
                uniche.len() - 1
            })
        })
        .collect();
    // I nomi interi (due o più unità) diversi: quelli scelti col loro indice, gli altri senza.
    let mut interi: HashMap<&[String], Option<usize>> = HashMap::new();
    for (u, f) in uniche.iter().enumerate().filter(|(_, f)| f.len() >= 2) {
        interi.insert(f, Some(u));
    }
    for f in note.iter().filter(|f| f.len() >= 2) {
        interi.entry(f.as_slice()).or_insert(None);
    }
    // Per ogni unità, in quanti nomi interi sta.
    let mut dentro: HashMap<&str, Dentro> = HashMap::new();
    for (f, &quale) in &interi {
        let mut viste: Vec<&str> = f.iter().map(String::as_str).collect();
        viste.dedup();
        for unita in viste {
            dentro.entry(unita).and_modify(|d| *d = Dentro::Tanti).or_insert(Dentro::Uno(quale));
        }
    }
    let rappresentante: Vec<usize> = uniche
        .iter()
        .enumerate()
        .map(|(u, f)| match f {
            [sola] => match dentro.get(sola.as_str()) {
                Some(Dentro::Uno(Some(intero))) => *intero,
                _ => u,
            },
            _ => u,
        })
        .collect();
    indici.into_iter().map(|u| rappresentante[u]).collect()
}

#[cfg(test)]
mod test {
    use super::*;

    fn gruppi(nomi: &[&str]) -> Vec<usize> {
        let forme: Vec<Vec<String>> = nomi.iter().map(|n| forma(n)).collect();
        persone(&forme, &[])
    }

    #[test]
    fn la_forma_non_bada_a_ordine_maiuscole_e_accenti() {
        assert_eq!(forma("Rossì MARIO"), forma("mario Rossi"));
        // La particella sta col cognome: «De Luca» è una cosa sola.
        assert_eq!(forma("Maria De Luca"), ["de luca", "maria"]);
        assert_eq!(forma("Dell'Orto Anna"), ["anna", "dell orto"]);
        assert_eq!(forma("De Luca"), ["de luca"]);
    }

    #[test]
    fn le_parti_vanno_col_solo_nome_che_le_contiene() {
        // 0 e 2 sono la stessa persona in due ordini, 1 è una sua parte, 3 è un'altra persona
        // (rappresentata dalla sua forma, la terza diversa).
        assert_eq!(gruppi(&["Mario Rossi", "Rossi", "Rossi Mario", "Luca Bianchi"]), [0, 0, 0, 2]);
        // «Rossi» sta in due persone: resta per conto suo.
        assert_eq!(gruppi(&["Mario Rossi", "Anna Rossi", "Rossi"]), [0, 1, 2]);
        // Una forma vuota non si attacca a niente.
        assert_eq!(gruppi(&["...", "Mario Rossi"]), [0, 1]);
    }

    /// Revisione finale del 12/12, R1: due nomi interi diversi sono due persone, anche se uno sta
    /// dentro l'altro; e una parte che sta in tutti e due resta per conto suo.
    #[test]
    fn due_nomi_interi_diversi_sono_due_persone() {
        assert_eq!(gruppi(&["Maria Kilimangiaro", "Anna Maria Kilimangiaro"]), [0, 1]);
        assert_eq!(gruppi(&["Rossi", "Mario Rossi", "Mario Rossi Bianchi"]), [0, 1, 2]);
        // Il cognome con la particella va col suo nome intero; «Luca» da solo no.
        assert_eq!(gruppi(&["Mario De Luca", "Luca", "De Luca"]), [0, 1, 0]);
    }

    /// Revisione finale del 12/12, R1: un nome intero del testo che adesso non è scelto (il medico
    /// lasciato in chiaro) conta lo stesso: il suo cognome da solo non diventa il paziente.
    #[test]
    fn i_nomi_non_scelti_contano_per_le_parti() {
        let forme = [forma("Timbuctù"), forma("Ottavio Timbuctù")];
        assert_eq!(persone(&forme, &[]), [1, 1]);
        assert_eq!(persone(&forme, &[forma("Luca Timbuctù")]), [0, 1]);
        // Lo stesso nome fra le note e fra le scelte è un nome solo.
        assert_eq!(persone(&forme, &[forma("Timbuctù Ottavio")]), [1, 1]);
    }
}
