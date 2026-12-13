//! Chi vince fra due trovati sovrapposti: prima i dati controllati e inconfondibili (codice
//! fiscale, IBAN, tessera sanitaria, email), poi gli altri, per ultimi i propagati; a parità il
//! più lungo, poi il primo nel testo. Il risultato non dipende dall'ordine in cui arrivano i
//! candidati.

use crate::{Fonte, Tipo, Trovato};

/// Il gruppo di un trovato: più basso, più forte.
fn gruppo(t: &Trovato) -> u8 {
    match (t.tipo, t.fonte) {
        (Tipo::CodiceFiscale | Tipo::Iban | Tipo::TesseraSanitaria | Tipo::Email, _) => 0,
        (_, Fonte::Propagato) => 2,
        _ => 1,
    }
}

fn rango_fonte(f: Fonte) -> u8 {
    match f {
        Fonte::Regola => 0,
        Fonte::AMano => 1,
        Fonte::Indizio => 2,
        Fonte::Propagato => 3,
    }
}

/// L'ordine di precedenza in un numero solo (un confronto di tuple costa troppo nelle prove
/// senza ottimizzazioni): gruppo, lunghezza al contrario, posizione, tipo, fonte.
fn ordine(c: &Trovato) -> u128 {
    let lunghezza = u32::try_from(c.a - c.da).unwrap_or(u32::MAX);
    (u128::from(gruppo(c)) << 112)
        | (u128::from(u32::MAX - lunghezza) << 80)
        | (u128::from(c.da as u64) << 16)
        | (u128::from(c.tipo as u8) << 8)
        | u128::from(rango_fonte(c.fonte))
}

/// I `fissi` (già scelti, ordinati e non sovrapposti) più i `candidati` che non si sovrappongono
/// né a loro né a un candidato più forte; tutti ordinati per posizione. I candidati vuoti
/// (`da >= a`) si scartano. Un byte per posizione dice se è già preso: il costo è la somma delle
/// lunghezze dei candidati, che sono corti (un nome, un codice, un indirizzo).
pub(crate) fn scegli(mut candidati: Vec<Trovato>, fissi: &[Trovato]) -> Vec<Trovato> {
    candidati.retain(|c| c.da < c.a);
    candidati.sort_by_cached_key(ordine);
    candidati.dedup();
    let fine = candidati.iter().chain(fissi).map(|c| c.a).max().unwrap_or(0);
    // Byte e non bool: `contains` su un byte usa la ricerca ottimizzata della libreria.
    let mut preso = vec![0u8; fine];
    let mut presi: Vec<Trovato> = Vec::with_capacity(fissi.len() + candidati.len());
    for f in fissi {
        preso[f.da..f.a].fill(1);
        presi.push(*f);
    }
    for c in candidati {
        if !preso[c.da..c.a].contains(&1) {
            preso[c.da..c.a].fill(1);
            presi.push(c);
        }
    }
    presi.sort_unstable_by_key(|p| p.da);
    presi
}

#[cfg(test)]
mod test {
    use super::*;

    fn t(da: usize, a: usize, tipo: Tipo, fonte: Fonte) -> Trovato {
        Trovato { da, a, tipo, fonte }
    }

    #[test]
    fn il_codice_fiscale_vince_su_un_trovato_piu_lungo() {
        let cf = t(10, 26, Tipo::CodiceFiscale, Fonte::Regola);
        let nome = t(0, 30, Tipo::Nome, Fonte::Indizio);
        assert_eq!(scegli(vec![nome, cf], &[]), vec![cf]);
    }

    #[test]
    fn a_parita_di_gruppo_vince_il_piu_lungo() {
        let corto = t(0, 5, Tipo::Nome, Fonte::Indizio);
        let lungo = t(3, 20, Tipo::Indirizzo, Fonte::Indizio);
        assert_eq!(scegli(vec![corto, lungo], &[]), vec![lungo]);
    }

    #[test]
    fn i_propagati_cedono_a_tutti() {
        let prop = t(0, 40, Tipo::Nome, Fonte::Propagato);
        let tel = t(30, 40, Tipo::Telefono, Fonte::Regola);
        assert_eq!(scegli(vec![prop, tel], &[]), vec![tel]);
    }

    #[test]
    fn il_risultato_non_dipende_dall_ordine() {
        let a = t(0, 5, Tipo::Nome, Fonte::Indizio);
        let b = t(0, 5, Tipo::Indirizzo, Fonte::Indizio);
        let c = t(5, 9, Tipo::Telefono, Fonte::Regola);
        let uno = scegli(vec![a, b, c], &[]);
        let due = scegli(vec![c, b, a], &[]);
        assert_eq!(uno, due);
        assert_eq!(uno, vec![a, c], "a parità di tutto vince il tipo che viene prima");
    }

    #[test]
    fn i_fissi_restano_e_i_candidati_sovrapposti_si_scartano() {
        let fisso = t(10, 20, Tipo::Nome, Fonte::Indizio);
        let dentro = t(12, 15, Tipo::Nome, Fonte::Propagato);
        let accanto = t(20, 25, Tipo::Nome, Fonte::Propagato);
        let vuoto = t(30, 30, Tipo::Nome, Fonte::Propagato);
        assert_eq!(scegli(vec![dentro, accanto, vuoto], &[fisso]), vec![fisso, accanto]);
    }
}
