//! La revisione: il testo con le scelte (quello che diventerà segnaposto), che l'utente cambia
//! con un tocco; poi la pseudonimizzazione, che scrive i segnaposto e la mappa.
//!
//! Lo stesso valore prende sempre lo stesso segnaposto, con un confronto normalizzato:
//! maiuscole e spazi per nomi, email, codici, indirizzi; il giorno per le date di nascita
//! («03/12/1950», «3.12.1950», «3 dicembre 1950»); solo le cifre per telefoni (senza il prefisso
//! +39) e tessere; senza spazi per l'IBAN. Il valore nella mappa è quello della prima
//! occorrenza, scritto com'era: al ritorno le altre forme («MARIO ROSSI», «+39 335...») tornano
//! scritte come la prima.

use std::collections::{HashMap, HashSet};
use std::fmt;

use unicode_segmentation::UnicodeSegmentation;

use crate::mappa::Voce;
use crate::parole::{Testo, confine_dopo, confine_prima, occorrenze, spazi_ridotti};
use crate::{Fonte, MASSIMO_BYTE_TESTO, MASSIMO_BYTE_VALORE, MASSIMO_VOCI, Mappa, Tipo, Trovato, propaga, scelta, segnaposto};

/// Il testo supera [`crate::MASSIMO_BYTE_TESTO`]: non si pseudonimizza, perché una parte non
/// analizzata andrebbe all'IA coi dati in chiaro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestoTroppoLungo;

impl fmt::Display for TestoTroppoLungo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("testo troppo lungo per la pseudonimizzazione")
    }
}

impl std::error::Error for TestoTroppoLungo {}

/// Il testo e le scelte della revisione: ordinate, mai sovrapposte, su confini di carattere.
#[derive(Clone)]
pub struct Revisione {
    testo: String,
    scelte: Vec<Trovato>,
    /// Quanti valori diversi al più (di solito [`MASSIMO_VOCI`]).
    tetto: usize,
    /// Quanti valori diversi sono rimasti fuori per il tetto.
    fuori: usize,
    /// Le forme (`persone::forma`) di tutti i nomi trovati nel testo, anche di quelli che poi si
    /// lasciano in chiaro con un tocco: servono a dire se una parte di un nome sta in una persona
    /// sola (revisione finale del 12/12, R1).
    nomi_noti: Vec<Vec<String>>,
}

/// Senza il testo: solo la sua lunghezza e le scelte (posizioni e tipi).
impl fmt::Debug for Revisione {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Revisione")
            .field("byte_testo", &self.testo.len())
            .field("scelte", &self.scelte)
            .field("valori_fuori_dal_tetto", &self.fuori)
            .finish()
    }
}

/// Il testo coi segnaposto, da mandare all'IA, e la mappa per il ritorno.
#[derive(Clone, PartialEq, Eq)]
pub struct Pseudonimizzato {
    /// Il testo coi segnaposto al posto dei valori scelti.
    pub testo: String,
    /// La mappa segnaposto → valore: resta sul telefono, mai all'IA.
    pub mappa: Mappa,
}

/// Senza il testo né i valori: lunghezza del testo e mappa (tipi, numeri, lunghezze).
impl fmt::Debug for Pseudonimizzato {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pseudonimizzato").field("byte_testo", &self.testo.len()).field("mappa", &self.mappa).finish()
    }
}

/// La chiave con cui due valori dello stesso tipo sono «lo stesso valore».
pub(crate) fn chiave(tipo: Tipo, valore: &str) -> String {
    match tipo {
        Tipo::Telefono => {
            let cifre: String = valore.chars().filter(char::is_ascii_digit).collect();
            let col_piu = valore.trim_start_matches(['(', ' ']).starts_with('+');
            match (col_piu, cifre.strip_prefix("39"), cifre.strip_prefix("0039")) {
                (true, Some(nazionale), _) | (_, _, Some(nazionale)) => nazionale.to_string(),
                _ => cifre,
            }
        }
        Tipo::TesseraSanitaria => valore.chars().filter(char::is_ascii_digit).collect(),
        Tipo::Iban => valore.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase(),
        Tipo::DataDiNascita => crate::date::chiave_della_data(valore).unwrap_or_else(|| spazi_ridotti(valore).to_lowercase()),
        _ => spazi_ridotti(valore).to_lowercase(),
    }
}

impl Revisione {
    /// La revisione di `testo`, con le scelte di [`crate::cerca`]. Sopra
    /// [`crate::MASSIMO_BYTE_TESTO`] il testo si rifiuta. Se i valori diversi sono più di
    /// [`MASSIMO_VOCI`] (un testo fatto apposta), quelli in più restano fuori dalle scelte, e la
    /// revisione li mostra non evidenziati.
    pub fn nuova(testo: &str) -> Result<Revisione, TestoTroppoLungo> {
        Revisione::nuova_con_tetto(testo, MASSIMO_VOCI)
    }

    /// Come [`Revisione::nuova`], con un tetto di valori diversi scelto da chi chiama (le prove
    /// non costruiscono cinquantamila valori).
    pub(crate) fn nuova_con_tetto(testo: &str, tetto: usize) -> Result<Revisione, TestoTroppoLungo> {
        if testo.len() > MASSIMO_BYTE_TESTO {
            return Err(TestoTroppoLungo);
        }
        let mut valori: HashSet<(Tipo, String)> = HashSet::new();
        let mut esclusi: HashSet<(Tipo, String)> = HashSet::new();
        let mut scelte = crate::cerca(testo);
        let mut nomi_noti: Vec<Vec<String>> =
            scelte.iter().filter(|s| s.tipo == Tipo::Nome).map(|s| crate::persone::forma(&testo[s.da..s.a])).filter(|f| f.len() >= 2).collect();
        nomi_noti.sort_unstable();
        nomi_noti.dedup();
        scelte.retain(|s| {
            let k = (s.tipo, chiave(s.tipo, &testo[s.da..s.a]));
            let tenuto = valori.contains(&k) || (valori.len() < tetto && valori.insert(k.clone()));
            if !tenuto {
                esclusi.insert(k);
            }
            tenuto
        });
        Ok(Revisione { testo: testo.to_string(), scelte, tetto, fuori: esclusi.len(), nomi_noti })
    }

    /// Quanti valori diversi sono rimasti fuori dalle scelte per il tetto di [`MASSIMO_VOCI`]
    /// (revisione del 12/12, B3): quelli trovati da [`Revisione::nuova`] e quelli nuovi che un
    /// tocco, una selezione o la propagazione di un nome aggiunto a mano non hanno potuto
    /// aggiungere. Con zero non è rimasto fuori niente; sopra zero lo schermo lo deve dire, perché
    /// quei valori andrebbero all'IA in chiaro.
    pub fn valori_fuori_dal_tetto(&self) -> usize {
        self.fuori
    }

    /// Il testo di partenza.
    pub fn testo(&self) -> &str {
        &self.testo
    }

    /// Le scelte: ordinate, mai sovrapposte.
    pub fn scelte(&self) -> &[Trovato] {
        &self.scelte
    }

    /// Un tocco in `byte` (in mezzo a un carattere vale il carattere; fuori dal testo non fa
    /// niente). Su una scelta trovata per regola, per indizio o a mano: la toglie, con tutte le
    /// scelte dello stesso valore. Su una scelta [`Fonte::Propagato`]: toglie solo le scelte
    /// propagate di quel valore, e quelle trovate per regola, indizio o a mano restano (revisione
    /// del 12/12, M3: lasciare in chiaro «Gentile Collega» non deve scoprire «il sig. Gentile»).
    /// Su una parola libera (confini di Unicode): la aggiunge come [`Tipo::Altro`], con tutte le
    /// sue occorrenze (parola intera, senza badare alle maiuscole) che non toccano altre scelte. Su
    /// spazi e punteggiatura non fa niente.
    pub fn tocca(&mut self, byte: usize) {
        if byte >= self.testo.len() {
            return;
        }
        let byte = confine_prima(&self.testo, byte);
        if let Some(s) = self.scelte.iter().find(|s| s.da <= byte && byte < s.a).copied() {
            let k = chiave(s.tipo, &self.testo[s.da..s.a]);
            let solo_propagate = s.fonte == Fonte::Propagato;
            let testo = &self.testo;
            self.scelte.retain(|x| {
                let stesso_valore = x.tipo == s.tipo && chiave(x.tipo, &testo[x.da..x.a]) == k;
                !stesso_valore || (solo_propagate && x.fonte != Fonte::Propagato)
            });
            return;
        }
        let parola = self.testo.split_word_bound_indices().find(|(da, p)| *da <= byte && byte < da + p.len());
        if let Some((da, p)) = parola
            && p.chars().any(char::is_alphanumeric)
        {
            self.aggiungi_occorrenze(da, da + p.len(), Tipo::Altro, false);
        }
    }

    /// Una selezione a mano `da..a` (in byte; fuori dal testo si taglia, in mezzo a un carattere
    /// si allarga al confine, gli spazi ai lati si tolgono; vuota o più lunga di
    /// [`MASSIMO_BYTE_VALORE`] non fa niente) diventa una scelta di tipo `tipo`. Se tocca altre
    /// scelte si allarga alla loro unione, che prende il loro posto. Anche tutte le sue
    /// occorrenze (senza badare a maiuscole e accenti, intere, con gli spazi elastici) diventano
    /// scelte, al posto delle scelte che contengono. Con [`Tipo::Nome`] si propaga come i nomi
    /// trovati: il nome intero in ogni ordine e le parti da sole con la maiuscola, dove non c'è
    /// già una scelta.
    pub fn aggiungi(&mut self, da: usize, a: usize, tipo: Tipo) {
        let n = self.testo.len();
        let (da, a) = (confine_prima(&self.testo, da.min(n)), confine_dopo(&self.testo, a.min(n)));
        if da >= a {
            return;
        }
        let pezzo = &self.testo[da..a];
        let da = da + (pezzo.len() - pezzo.trim_start().len());
        let a = a - (pezzo.len() - pezzo.trim_end().len());
        if da >= a {
            return;
        }
        // La selezione si allarga all'unione con le scelte che tocca (revisione del 12/12, B9):
        // una maniglia imprecisa sul telefono non deve scoprire metà di un nome già scelto.
        let toccate = self.scelte.iter().filter(|s| s.da < a && da < s.a);
        let (unione_da, unione_a) = toccate.fold((da, a), |(x, y), s| (x.min(s.da), y.max(s.a)));
        let (da, a) = if unione_a - unione_da <= MASSIMO_BYTE_VALORE { (unione_da, unione_a) } else { (da, a) };
        self.aggiungi_occorrenze(da, a, tipo, true);
        if tipo == Tipo::Nome && self.scelte.iter().any(|s| (s.da, s.a) == (da, a)) {
            self.propaga_nome(da, a);
        }
    }

    /// Un nome aggiunto a mano si propaga come quelli trovati (revisione del 12/12, M7): intero
    /// in ogni ordine delle parti e parte per parte con la maiuscola, come [`Fonte::AMano`], dove
    /// non c'è già una scelta.
    fn propaga_nome(&mut self, da: usize, a: usize) {
        let mut nuovi = {
            let t = Testo::nuovo(&self.testo);
            let mut aghi = Vec::new();
            propaga::aghi_del_nome(&self.testo[da..a], &mut aghi);
            propaga::trova(&t, aghi)
        };
        let testo = &self.testo;
        let tetto = self.tetto;
        let mut valori: HashSet<(Tipo, String)> = self.scelte.iter().map(|s| (s.tipo, chiave(s.tipo, &testo[s.da..s.a]))).collect();
        let mut esclusi: HashSet<(Tipo, String)> = HashSet::new();
        nuovi.retain(|n| {
            let k = (n.tipo, chiave(n.tipo, &testo[n.da..n.a]));
            let tenuto = valori.contains(&k) || (valori.len() < tetto && valori.insert(k.clone()));
            if !tenuto {
                esclusi.insert(k);
            }
            tenuto
        });
        for n in &mut nuovi {
            n.fonte = Fonte::AMano;
        }
        self.fuori += esclusi.len();
        self.scelte = scelta::scegli(nuovi, &self.scelte);
    }

    /// Aggiunge la scelta `da..a` e le sue occorrenze. Con `vince` la selezione toglie le scelte
    /// che tocca e le occorrenze quelle che contengono (anche uguali); senza, si prende solo dove
    /// non c'è niente.
    fn aggiungi_occorrenze(&mut self, da: usize, a: usize, tipo: Tipo, vince: bool) {
        if a - da > MASSIMO_BYTE_VALORE {
            return;
        }
        let testo = &self.testo;
        let k = chiave(tipo, &testo[da..a]);
        let nuovo_valore = !self.scelte.iter().any(|s| s.tipo == tipo && chiave(tipo, &testo[s.da..s.a]) == k);
        if nuovo_valore && self.valori_diversi() >= self.tetto {
            self.fuori += 1;
            return;
        }
        if vince {
            self.scelte.retain(|s| s.a <= da || a <= s.da);
        }
        // Le occorrenze (ordinate, mai sovrapposte) con la selezione stessa, che può non essere
        // una parola intera.
        let mut pezzi: Vec<(usize, usize)> =
            occorrenze(testo, &testo[da..a]).into_iter().filter(|&(o_da, o_a)| o_a - o_da <= MASSIMO_BYTE_VALORE).collect();
        pezzi.retain(|&(o_da, o_a)| (o_da, o_a) == (da, a) || o_a <= da || a <= o_da);
        if !pezzi.contains(&(da, a)) {
            let k = pezzi.partition_point(|&(o_da, _)| o_da < da);
            pezzi.insert(k, (da, a));
        }
        let mut scelte = std::mem::take(&mut self.scelte);
        if vince {
            // Le scelte contenute in un'occorrenza lasciano il posto: una passata a due indici.
            let mut j = 0;
            scelte.retain(|s| {
                while j < pezzi.len() && pezzi[j].1 <= s.da {
                    j += 1;
                }
                !pezzi.get(j).is_some_and(|&(o_da, o_a)| o_da <= s.da && s.a <= o_a)
            });
        }
        // Si aggiungono le occorrenze che non toccano nessuna scelta rimasta: un'altra passata.
        let mut aggiunte = Vec::new();
        let mut j = 0;
        for &(o_da, o_a) in &pezzi {
            while j < scelte.len() && scelte[j].a <= o_da {
                j += 1;
            }
            if !scelte.get(j).is_some_and(|s| s.da < o_a) {
                aggiunte.push(Trovato { da: o_da, a: o_a, tipo, fonte: Fonte::AMano });
            }
        }
        scelte.extend(aggiunte);
        scelte.sort_unstable_by_key(|s| s.da);
        self.scelte = scelte;
    }

    /// Quanti valori diversi hanno le scelte.
    fn valori_diversi(&self) -> usize {
        self.scelte.iter().map(|s| (s.tipo, chiave(s.tipo, &self.testo[s.da..s.a]))).collect::<HashSet<_>>().len()
    }

    /// Il testo coi segnaposto e la mappa, creata `adesso` (secondi dall'epoca). I segnaposto si
    /// numerano da 1 per ogni tipo nell'ordine in cui il valore compare; i numeri dei segnaposto
    /// che il testo di partenza contiene già (anche storpiati, come li riconosce il ritorno) si
    /// saltano e finiscono nella mappa come preesistenti, così al ritorno restano come sono.
    pub fn pseudonimizza(&self, adesso: u64) -> Pseudonimizzato {
        self.pseudonimizza_da(adesso, 0)
    }

    /// Come [`Revisione::pseudonimizza`], ma i numeri di ogni tipo cominciano dopo `dopo` (da
    /// `dopo + 1`). Serve a chi tiene più mappe insieme (revisione dello schermo del 12/12, M4):
    /// se ogni lavoro ripartisse da `[NOME_1]`, la risposta scritta per un testo, rimessa con la
    /// mappa di un altro, darebbe i dati dell'altra persona senza nessun avviso. Coi numeri che
    /// continuano, quei segnaposto non sono nella mappa sbagliata, e il ritorno li segnala. `dopo`
    /// oltre [`MASSIMO_NUMERO_DI_PARTENZA`] vale quel tetto.
    pub fn pseudonimizza_da(&self, adesso: u64, dopo: u32) -> Pseudonimizzato {
        let testo = &self.testo;
        let mut riservati: HashSet<(Tipo, u32)> = segnaposto::trova(testo).iter().map(|s| (s.tipo, s.numero)).collect();
        let mut preesistenti: Vec<(Tipo, u32)> = riservati.iter().copied().collect();
        preesistenti.sort_unstable();
        preesistenti.truncate(MASSIMO_VOCI);
        let persone = self.persone();
        let mut ultimo_numero = [dopo.min(MASSIMO_NUMERO_DI_PARTENZA); Tipo::TUTTI.len()];
        let mut assegnati: HashMap<Gruppo, usize> = HashMap::new();
        let mut voci: Vec<Voce> = Vec::new();
        let mut uscita = String::with_capacity(testo.len());
        let mut fatto = 0;
        for s in &self.scelte {
            let valore = &testo[s.da..s.a];
            let k = chiave(s.tipo, valore);
            let (gruppo, scritto) = match persone.get(&k) {
                Some(&(persona, piu_lunga)) if s.tipo == Tipo::Nome => (Gruppo::Persona(persona), piu_lunga),
                _ => (Gruppo::Valore(s.tipo, k), valore),
            };
            let indice = match assegnati.get(&gruppo) {
                Some(&i) => i,
                None => {
                    let numero = &mut ultimo_numero[s.tipo as usize];
                    *numero += 1;
                    while riservati.contains(&(s.tipo, *numero)) {
                        *numero += 1;
                    }
                    riservati.insert((s.tipo, *numero));
                    voci.push(Voce::nuova(s.tipo, *numero, scritto.to_string()));
                    assegnati.insert(gruppo, voci.len() - 1);
                    voci.len() - 1
                }
            };
            uscita.push_str(&testo[fatto..s.da]);
            uscita.push_str(voci[indice].segnaposto());
            fatto = s.a;
        }
        uscita.push_str(&testo[fatto..]);
        Pseudonimizzato { testo: uscita, mappa: Mappa::nuova(adesso, voci, preesistenti) }
    }

    /// Le persone dei nomi scelti (D1, 12/12): per ogni chiave di un nome, il rappresentante della
    /// sua persona (vedi `persone.rs`) e la scrittura più lunga di quella persona (in caratteri;
    /// a parità, quella che compare per prima), che diventa il valore della voce.
    fn persone(&self) -> HashMap<String, (usize, &str)> {
        let testo = &self.testo;
        let mut chiavi: Vec<String> = Vec::new();
        let mut prima_scrittura: HashMap<String, &str> = HashMap::new();
        for s in self.scelte.iter().filter(|s| s.tipo == Tipo::Nome) {
            let valore = &testo[s.da..s.a];
            let k = chiave(Tipo::Nome, valore);
            if let std::collections::hash_map::Entry::Vacant(posto) = prima_scrittura.entry(k.clone()) {
                posto.insert(valore);
                chiavi.push(k);
            }
        }
        let forme: Vec<Vec<String>> = chiavi.iter().map(|k| crate::persone::forma(prima_scrittura[k])).collect();
        let rappresentanti = crate::persone::persone(&forme, &self.nomi_noti);
        let mut piu_lunga: HashMap<usize, &str> = HashMap::new();
        for (k, &r) in chiavi.iter().zip(&rappresentanti) {
            let scritto = prima_scrittura[k];
            let attuale = piu_lunga.entry(r).or_insert(scritto);
            if scritto.chars().count() > attuale.chars().count() {
                *attuale = scritto;
            }
        }
        chiavi.into_iter().zip(rappresentanti).map(|(k, r)| (k, (r, piu_lunga[&r]))).collect()
    }
}

/// Il numero più alto da cui [`Revisione::pseudonimizza_da`] accetta di ripartire: lascia posto a
/// tutte le voci di una mappa dentro le nove cifre che il ritorno riconosce.
pub const MASSIMO_NUMERO_DI_PARTENZA: u32 = 100_000_000;

/// A chi va un segnaposto: a una persona (i nomi, D1) o a un valore (tutti gli altri tipi).
#[derive(PartialEq, Eq, Hash)]
enum Gruppo {
    Persona(usize),
    Valore(Tipo, String),
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::{Fonte, MASSIMO_BYTE_TESTO, rimetti};

    fn revisione(testo: &str) -> Revisione {
        Revisione::nuova(testo).expect("testo corto")
    }

    fn scelti(r: &Revisione) -> Vec<(&str, Tipo)> {
        r.scelte().iter().map(|s| (&r.testo()[s.da..s.a], s.tipo)).collect()
    }

    fn voci(p: &Pseudonimizzato) -> Vec<(&str, &str)> {
        p.mappa.voci().iter().map(|v| (v.segnaposto(), v.valore())).collect()
    }

    #[test]
    fn la_revisione_parte_dalle_scelte_di_cerca() {
        let testo = "Paziente Mario Rossi, tel. 335 1234567.";
        assert_eq!(revisione(testo).scelte(), crate::cerca(testo).as_slice());
    }

    #[test]
    fn un_testo_troppo_lungo_si_rifiuta() {
        assert_eq!(Revisione::nuova(&"a".repeat(MASSIMO_BYTE_TESTO + 1)).unwrap_err(), TestoTroppoLungo);
        assert!(Revisione::nuova(&"a".repeat(MASSIMO_BYTE_TESTO)).is_ok());
    }

    #[test]
    fn i_segnaposto_si_numerano_per_tipo_nell_ordine_del_testo() {
        let p = revisione("Paziente Mario Rossi, tel. 335 1234567. Rossi sta bene. Dott. Luca Bianchi, tel. 06 87654321.").pseudonimizza(7);
        // D1 (12/12): «Rossi» è una parte del solo «Mario Rossi», quindi la stessa persona.
        assert_eq!(p.testo, "Paziente [NOME_1], tel. [TELEFONO_1]. [NOME_1] sta bene. Dott. [NOME_2], tel. [TELEFONO_2].");
        assert_eq!(
            voci(&p),
            [("[NOME_1]", "Mario Rossi"), ("[TELEFONO_1]", "335 1234567"), ("[NOME_2]", "Luca Bianchi"), ("[TELEFONO_2]", "06 87654321")]
        );
        assert_eq!(p.mappa.creata(), 7);
    }

    #[test]
    fn lo_stesso_valore_prende_lo_stesso_segnaposto_e_torna_come_la_prima_occorrenza() {
        let p = revisione("Sig. Mario Rossi. Firma: sig. MARIO  ROSSI. Tel. 335 1234567 o +39 335-123-4567.").pseudonimizza(0);
        assert_eq!(p.testo, "Sig. [NOME_1]. Firma: sig. [NOME_1]. Tel. [TELEFONO_1] o [TELEFONO_1].");
        assert_eq!(voci(&p), [("[NOME_1]", "Mario Rossi"), ("[TELEFONO_1]", "335 1234567")]);
        assert_eq!(rimetti(&p.testo, &p.mappa).testo, "Sig. Mario Rossi. Firma: sig. Mario Rossi. Tel. 335 1234567 o 335 1234567.");
    }

    #[test]
    fn l_iban_si_confronta_senza_spazi() {
        let p = revisione("IBAN IT60 X054 2811 1010 0000 0123 456; ripeto: it60x0542811101000000123456").pseudonimizza(0);
        assert_eq!(p.testo, "IBAN [IBAN_1]; ripeto: [IBAN_1]");
    }

    #[test]
    fn i_segnaposto_gia_presenti_nel_testo_non_si_confondono() {
        let testo = "Nota: il modello usa [NOME_1] e [nome 2]. Il paziente Mario Rossi sta bene.";
        let p = revisione(testo).pseudonimizza(0);
        assert_eq!(p.testo, "Nota: il modello usa [NOME_1] e [nome 2]. Il paziente [NOME_3] sta bene.");
        assert_eq!(voci(&p), [("[NOME_3]", "Mario Rossi")]);
        let r = rimetti(&p.testo, &p.mappa);
        assert_eq!(r.testo, testo);
        assert!(r.sconosciuti.is_empty() && r.mai_tornati.is_empty());
        // L'IA inventa [NOME_2] scritto in un altro modo: c'era già, resta com'è e non si segnala.
        assert_eq!(rimetti("[NOME_2] e [NOME_3]", &p.mappa).testo, "[NOME_2] e Mario Rossi");
    }

    #[test]
    fn un_tocco_su_una_scelta_la_toglie_con_tutte_le_occorrenze_dello_stesso_valore() {
        let testo = "Paziente Mario Rossi. Rossi riferisce. ROSSI firma.";
        let mut r = revisione(testo);
        r.tocca(testo.find("Rossi riferisce").unwrap() + 2);
        assert_eq!(scelti(&r), [("Mario Rossi", Tipo::Nome)]);
    }

    #[test]
    fn un_tocco_su_una_parola_libera_la_aggiunge_con_tutte_le_occorrenze() {
        let testo = "Ospedale San Matteo. Il MATTEO risponde; Matteotti no; matteo sì.";
        let mut r = revisione(testo);
        r.tocca(testo.find("Matteo").unwrap());
        assert_eq!(scelti(&r), [("Matteo", Tipo::Altro), ("MATTEO", Tipo::Altro), ("matteo", Tipo::Altro)]);
        assert!(r.scelte().iter().all(|s| s.fonte == Fonte::AMano));
        let p = r.pseudonimizza(0);
        assert_eq!(p.testo, "Ospedale San [DATO_1]. Il [DATO_1] risponde; Matteotti no; [DATO_1] sì.");
    }

    #[test]
    fn un_tocco_fuori_da_una_parola_o_fuori_dal_testo_non_fa_niente() {
        let testo = "Paziente Mario Rossi, è qui.";
        let mut r = revisione(testo);
        let prima = r.scelte().to_vec();
        for byte in [testo.find(',').unwrap(), testo.find(' ').unwrap(), testo.len(), testo.len() + 10, usize::MAX] {
            r.tocca(byte);
            assert_eq!(r.scelte(), prima.as_slice(), "{byte}");
        }
        // In mezzo alla «è» (due byte): si prende la parola che la contiene.
        r.tocca(testo.find('è').unwrap() + 1);
        assert_eq!(scelti(&r), [("Mario Rossi", Tipo::Nome), ("è", Tipo::Altro)]);
    }

    #[test]
    fn aggiungi_prende_la_selezione_e_tutte_le_sue_occorrenze() {
        let testo = "Reparto di Cardiologia, piano 3. Il reparto  di cardiologia chiude.";
        let mut r = revisione(testo);
        let da = 0;
        let a = "Reparto di Cardiologia".len();
        r.aggiungi(da, a, Tipo::Altro);
        assert_eq!(scelti(&r), [("Reparto di Cardiologia", Tipo::Altro), ("reparto  di cardiologia", Tipo::Altro)]);
    }

    #[test]
    fn aggiungi_vince_sulle_scelte_che_tocca() {
        let testo = "Paziente Mario Rossi Bianchi. Mario Rossi Bianchi è qui.";
        let mut r = revisione(testo);
        let da = testo.find("Mario").unwrap();
        r.aggiungi(da, da + "Mario Rossi Bianchi".len(), Tipo::Nome);
        assert_eq!(scelti(&r), [("Mario Rossi Bianchi", Tipo::Nome), ("Mario Rossi Bianchi", Tipo::Nome)]);
        assert!(r.scelte().iter().all(|s| s.fonte == Fonte::AMano));
    }

    #[test]
    fn aggiungi_con_posizioni_sbagliate_non_va_in_panico() {
        let testo = "Città di Mèrano";
        let mut r = revisione(testo);
        r.aggiungi(10, 5, Tipo::Altro);
        r.aggiungi(0, 0, Tipo::Altro);
        r.aggiungi(usize::MAX - 1, usize::MAX, Tipo::Altro);
        assert!(r.scelte().is_empty());
        // «Città»: la «à» è di due byte; 5 cade in mezzo e si allarga al confine.
        r.aggiungi(0, 5, Tipo::Altro);
        assert_eq!(scelti(&r), [("Città", Tipo::Altro)]);
        // Spazi ai lati: si tolgono.
        r.aggiungi(testo.find(" Mè").unwrap(), testo.len() + 100, Tipo::Altro);
        assert_eq!(scelti(&r), [("Città", Tipo::Altro), ("Mèrano", Tipo::Altro)]);
    }

    #[test]
    fn il_debug_non_stampa_ne_il_testo_ne_i_valori() {
        let r = revisione("Paziente Mario Rossi");
        let p = r.pseudonimizza(0);
        let stampa = format!("{r:?} {p:?}");
        assert!(!stampa.contains("Mario") && !stampa.contains("Paziente"), "{stampa}");
    }

    #[test]
    fn rimetti_ridà_il_testo_di_partenza() {
        let testo = "Paziente: ROSSI MARIO, nato il 01/01/1980, CF RSSMRA80A01H501U, tel. 335 1234567, mario.rossi@esempio.it.";
        let p = revisione(testo).pseudonimizza(0);
        let r = rimetti(&p.testo, &p.mappa);
        assert_eq!(r.testo, testo);
        assert_eq!(r.rimessi, p.mappa.voci().len());
    }

    /// Revisione del 12/12, A2: i dati trovati con un indizio si cercano in tutto il testo.
    #[test]
    fn la_data_di_nascita_e_il_nosologico_ripetuti_senza_indizio_spariscono_ovunque() {
        let testo = "Paziente: ROSSI MARIO, nato il 03/12/1950. Nosologico 2026/012345.\n\
                     Esami del 12/03/2026: Hb 13,5 g/dL.\n\
                     ROSSI MARIO (03/12/1950) - Nos. 2026/012345 - pagina 2 di 2\n\
                     Firma del 3.12.1950 e del 3 dicembre 1950.";
        let p = revisione(testo).pseudonimizza(0);
        assert!(!p.testo.contains("03/12/1950"), "{}", p.testo);
        assert!(!p.testo.contains("2026/012345"), "{}", p.testo);
        assert!(!p.testo.contains("3.12.1950") && !p.testo.contains("3 dicembre 1950"), "{}", p.testo);
        assert!(p.testo.contains("Esami del 12/03/2026"), "le altre date restano: {}", p.testo);
        assert!(p.testo.contains("pagina 2 di 2"), "{}", p.testo);
        // Tutte le scritture della stessa data prendono lo stesso segnaposto, e tornano come la prima.
        assert_eq!(p.mappa.voci().iter().filter(|v| v.tipo() == Tipo::DataDiNascita).count(), 1);
        let s = revisione(testo).scelte().iter().filter(|s| s.fonte == Fonte::Propagato && s.tipo == Tipo::Cartella).count();
        assert_eq!(s, 1);
    }

    /// Revisione del 12/12, M3: un tocco su una scelta propagata toglie solo le propagate. (Il
    /// caso del rapporto, «Gentile Collega», con M4 non si propaga più: si controlla che resti
    /// senza tocchi, e il tocco si prova su «Ospedale San Giuseppe».)
    #[test]
    fn lasciare_in_chiaro_un_falso_positivo_non_scopre_il_nome_trovato_con_l_indizio() {
        let testo = "Gentile Collega,\nle invio il sig. Mario Gentile, 70 anni. Il sig. Gentile riferisce dolore.";
        let p = revisione(testo).pseudonimizza(0);
        assert!(p.testo.starts_with("Gentile Collega"), "{}", p.testo);
        assert!(!p.testo.contains("sig. Gentile riferisce"), "{}", p.testo);

        let testo = "Ricoverato presso l'Ospedale San Giuseppe.\nPaziente: Verdi Giuseppe, 70 anni. Il sig. Giuseppe riferisce dolore.";
        let mut r = revisione(testo);
        let ospedale = testo.find("Giuseppe").unwrap_or(0);
        assert!(r.scelte().iter().any(|s| s.da == ospedale && s.fonte == Fonte::Propagato));
        r.tocca(ospedale);
        let p = r.pseudonimizza(0);
        assert!(p.testo.contains("Ospedale San Giuseppe."), "{}", p.testo);
        assert!(!p.testo.contains("sig. Giuseppe riferisce"), "{}", p.testo);
    }

    #[test]
    fn un_tocco_su_una_scelta_trovata_toglie_il_valore_dappertutto() {
        // Su una scelta trovata con l'indizio il tocco toglie il valore ovunque, come prima.
        let testo = "Il sig. Gentile. Gentile riferisce dolore.";
        let mut r = revisione(testo);
        r.tocca(testo.find("Gentile").unwrap_or(0));
        assert!(r.scelte().is_empty(), "{:?}", r.scelte());
    }

    /// Revisione del 12/12, M6: il cognome dopo un a capo o dopo tre spazi.
    #[test]
    fn il_cognome_dopo_un_a_capo_o_tre_spazi_non_resta_in_chiaro_senza_avviso() {
        for (testo, cognome) in
            [("Paziente: Mario\nRossi, 75 anni. Rossi riferisce dolore.", "Rossi"), ("Paziente: ROSSI   MARIO, 75 anni.", "MARIO")]
        {
            let p = revisione(testo).pseudonimizza(0);
            let segnalato = crate::residui(&p.testo).iter().any(|t| &p.testo[t.da..t.a] == cognome);
            assert!(!p.testo.contains(cognome) || segnalato, "{}", p.testo);
        }
        // E il secondo controllo segnala un nome rimasto dopo un a capo.
        assert!(!crate::residui("Paziente: [NOME_1]\nRossi, 75 anni.").is_empty());
    }

    /// Revisione del 12/12, M7: un nome aggiunto a mano si propaga come quelli trovati.
    #[test]
    fn un_nome_aggiunto_a_mano_si_propaga_come_quelli_trovati() {
        let testo = "Visto Mario Bianchi in ambulatorio. Bianchi riferisce dolore. Bianchi Mario firma.";
        let mut r = revisione(testo);
        let da = testo.find("Mario Bianchi").unwrap_or(0);
        r.aggiungi(da, da + "Mario Bianchi".len(), Tipo::Nome);
        let p = r.pseudonimizza(0);
        assert!(!p.testo.contains("Bianchi"), "{}", p.testo);
        assert!(r.scelte().iter().all(|s| s.fonte == Fonte::AMano), "{:?}", r.scelte());
    }

    /// Revisione del 12/12, B2: la propagazione non bada agli accenti (né all'accento scritto con
    /// l'apostrofo o come segno a parte).
    #[test]
    fn la_propagazione_non_bada_agli_accenti() {
        let testo = "Paziente: Nicolò Rossi.\nROSSI NICOLO' - pag. 2\nNicolo\u{300} riferisce.";
        let p = revisione(testo).pseudonimizza(0);
        assert!(!p.testo.contains("NICOLO") && !p.testo.contains("Nicolo\u{300}"), "{}", p.testo);
    }

    /// Revisione dello schermo del 12/12, M4: i numeri di un lavoro possono cominciare dopo quelli
    /// di un altro, così la risposta scritta per il primo testo non trova i suoi segnaposto nella
    /// mappa del secondo, e il ritorno lo dice invece di mettere i dati dell'altra persona.
    #[test]
    fn i_numeri_possono_cominciare_dopo_quelli_di_un_altro_lavoro() {
        let primo = revisione("Paziente Mario Rossi, nato il 03/04/1950.").pseudonimizza(0);
        assert_eq!(primo.testo, "Paziente [NOME_1], nato il [DATA_NASCITA_1].");
        let secondo = revisione("Paziente Anna Bianchi, nata il 05/06/1948, tel. 335 1234567.").pseudonimizza_da(0, 1);
        assert_eq!(secondo.testo, "Paziente [NOME_2], nata il [DATA_NASCITA_2], tel. [TELEFONO_2].");
        // La risposta al primo testo, rimessa con la mappa del secondo: niente torna, tutto si segnala.
        let r = crate::rimetti("Sintesi per [NOME_1], nato il [DATA_NASCITA_1].", &secondo.mappa);
        assert_eq!((r.rimessi, r.sconosciuti.len()), (0, 2), "{r:?}");
        assert!(!r.testo.contains("Bianchi") && !r.testo.contains("1948"), "sono usciti i dati dell'altra persona");
        // Con la sua mappa torna tutto.
        assert_eq!(crate::rimetti(&secondo.testo, &secondo.mappa).testo, "Paziente Anna Bianchi, nata il 05/06/1948, tel. 335 1234567.");
        // Un numero di partenza fuori misura non manda in panico.
        let lontano = revisione("Paziente Mario Rossi.").pseudonimizza_da(0, u32::MAX);
        assert_eq!(lontano.testo, format!("Paziente [NOME_{}].", MASSIMO_NUMERO_DI_PARTENZA + 1));
    }

    /// Revisione finale del 12/12, R1: due persone diverse, scritte tutte e due per intero, non
    /// prendono lo stesso segnaposto (un nome composto dentro l'altro: la paziente e la figlia), e
    /// lasciare in chiaro il nome intero del medico non attacca il suo cognome al paziente. Si
    /// uniscono solo le parti di una parola sola (o di un cognome con la sua particella), quando
    /// stanno in un solo nome intero del testo.
    #[test]
    fn due_persone_scritte_per_intero_restano_due() {
        let testo = "Paziente: Maria Kilimangiaro, 85 anni. Caregiver: la figlia Anna Maria Kilimangiaro.";
        let p = revisione(testo).pseudonimizza(0);
        assert_eq!(p.testo, "Paziente: [NOME_1], 85 anni. Caregiver: la figlia [NOME_2].");
        assert_eq!(crate::rimetti(&p.testo, &p.mappa).testo, testo);

        let testo =
            "Paziente: Ottavio Timbuctù, 70 anni.\nVisto dal Dott. Luca Timbuctù, cardiologo. Il Dott. Timbuctù consiglia un ecocardiogramma.";
        let mut r = revisione(testo);
        r.tocca(testo.find("Luca").unwrap_or(0));
        let p = r.pseudonimizza(0);
        assert!(p.testo.contains("Dott. Luca Timbuctù"), "il medico non è rimasto in chiaro: {}", p.testo);
        let tornato = crate::rimetti(&p.testo, &p.mappa).testo;
        assert!(!tornato.contains("Dott. Ottavio Timbuctù"), "il consiglio del medico torna col nome del paziente: {tornato}");

        // Il cognome con la particella è una cosa sola: «Luca» (il figlio) non è «De Luca».
        let testo = "Paziente: Mario De Luca, 80 anni. Il figlio Luca chiede la dimissione. Il sig. De Luca rifiuta.";
        let p = revisione(testo).pseudonimizza(0);
        let tornato = crate::rimetti(&p.testo, &p.mappa).testo;
        assert!(tornato.contains("Il figlio Luca chiede"), "{tornato}");
        assert!(tornato.contains("Il sig. Mario De Luca rifiuta"), "{tornato}");
    }

    /// Revisione finale del 12/12, R2: la cella dopo il nome (in Word le celle di una riga arrivano
    /// unite da un tab) e una parola che è anche un nome, seguita da altro, non entrano nel nome:
    /// non tornano in ogni segnaposto della persona e non spariscono dal resto del testo.
    #[test]
    fn la_cella_dopo_il_nome_non_diventa_la_persona() {
        let testo = "Paziente: Zanzibar Kilimangiaro\tTriage: giallo\nTriage rivalutato alle 10. Il sig. Kilimangiaro sta meglio.";
        let p = revisione(testo).pseudonimizza(0);
        assert!(p.testo.contains("Triage rivalutato"), "{}", p.testo);
        assert_eq!(crate::rimetti(&p.testo, &p.mappa).testo, testo.replace("sig. Kilimangiaro", "sig. Zanzibar Kilimangiaro"));
        let p =
            revisione("Paziente: Zanzibar Kilimangiaro\tMedico curante: Dott. Timbuctù Ottavio\nMedico di guardia avvisato alle 3.").pseudonimizza(0);
        assert!(p.testo.contains("\tMedico curante") && p.testo.contains("Medico di guardia"), "{}", p.testo);
        let p = revisione("PZ ROSSI MARIO NOTO PER IPERTENSIONE.\nIl sig. Mario Rossi riferisce dolore. Noto anche per BPCO.").pseudonimizza(0);
        assert!(p.testo.contains("NOTO PER") && p.testo.contains("Noto anche per BPCO"), "{}", p.testo);
        // Un cognome che è anche una parola: il nome si prende, la parola da sola nel testo resta.
        let p = revisione("Paziente: Mario Noto, 70 anni.\nNoto anche per BPCO. Il sig. Noto riferisce dolore.").pseudonimizza(0);
        assert!(p.testo.starts_with("Paziente: [NOME_1], 70 anni.\nNoto anche per BPCO."), "{}", p.testo);
        assert!(!p.testo.contains("sig. Noto"), "{}", p.testo);
    }

    /// Revisione del 12/12, B3: chi chiama sa se e quanti valori sono rimasti fuori dal tetto.
    #[test]
    fn i_valori_rimasti_fuori_dal_tetto_si_contano() {
        let testo = "Sig. Mario Rossi, tel. 335 1234567, scrive da mario@esempio.it";
        assert_eq!(revisione(testo).valori_fuori_dal_tetto(), 0);
        let mut r = Revisione::nuova_con_tetto(testo, 2).expect("testo corto");
        assert_eq!(r.scelte().len(), 2);
        assert_eq!(r.valori_fuori_dal_tetto(), 1);
        // Una scelta a mano di un valore nuovo oltre il tetto non entra, e si conta.
        r.aggiungi(testo.find("scrive").unwrap_or(0), testo.find(" da").unwrap_or(0), Tipo::Altro);
        assert_eq!(r.scelte().len(), 2);
        assert_eq!(r.valori_fuori_dal_tetto(), 2);
    }

    /// Revisione del 12/12, B9: una selezione che tocca una scelta si allarga all'unione.
    #[test]
    fn una_selezione_che_tocca_una_scelta_non_scopre_il_resto() {
        let testo = "Paziente Mario Rossi\nBianchi, 70 anni";
        let mut r = revisione(testo);
        r.aggiungi(testo.find("Rossi").unwrap_or(0), testo.find(',').unwrap_or(0), Tipo::Nome);
        let p = r.pseudonimizza(0);
        assert!(!p.testo.contains("Mario") && !p.testo.contains("Bianchi"), "{}", p.testo);
        assert_eq!(scelti(&r), [("Mario Rossi\nBianchi", Tipo::Nome)]);
    }

    /// D1 (12/12): la stessa persona ha un segnaposto solo, così l'IA non crede che siano due.
    #[test]
    fn la_stessa_persona_ha_un_segnaposto_solo() {
        let testo = "Paziente: Zanzibar Kilimangiaro, 70 anni. Il sig. Kilimangiaro riferisce dolore. Kilimangiaro Zanzibar firma.";
        let p = revisione(testo).pseudonimizza(0);
        assert_eq!(p.testo, "Paziente: [NOME_1], 70 anni. Il sig. [NOME_1] riferisce dolore. [NOME_1] firma.");
        assert_eq!(voci(&p), [("[NOME_1]", "Zanzibar Kilimangiaro")]);
        // Non dipende dall'ordine: prima la parte, poi il nome intero; il valore è la forma più
        // lunga, e senza badare agli accenti.
        let p = revisione("La sig.ra Rossi è arrivata. Paziente: Anna Rossì, 80 anni.").pseudonimizza(0);
        assert_eq!(p.testo, "La sig.ra [NOME_1] è arrivata. Paziente: [NOME_1], 80 anni.");
        assert_eq!(voci(&p), [("[NOME_1]", "Anna Rossì")]);
        // Una parte di due persone diverse resta per conto suo.
        let p = revisione("Paziente Mario Rossi. La moglie Anna Rossi. Il sig. Rossi firma.").pseudonimizza(0);
        assert_eq!(p.testo, "Paziente [NOME_1]. La moglie [NOME_2]. Il sig. [NOME_3] firma.");
        // Gli altri tipi e i numeri senza buchi: due persone, due telefoni.
        let p = revisione("Sig. Mario Rossi tel. 335 1234567. Rossi chiama. Dott. Luca Bianchi tel. 06 87654321.").pseudonimizza(0);
        let segnaposti: Vec<&str> = p.mappa.voci().iter().map(|v| v.segnaposto()).collect();
        assert_eq!(segnaposti, ["[NOME_1]", "[TELEFONO_1]", "[NOME_2]", "[TELEFONO_2]"]);
    }

    #[test]
    fn un_codice_corto_non_si_propaga_su_tutti_i_numeri() {
        let testo = "Cartella n° 12. Letto 12, piano 12.";
        let p = revisione(testo).pseudonimizza(0);
        assert_eq!(p.testo, "Cartella n° [CARTELLA_1]. Letto 12, piano 12.");
    }
}
