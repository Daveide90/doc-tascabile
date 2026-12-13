//! La mappa segnaposto → valore: tiene i dati tolti dal testo per rimetterli quando l'IA
//! risponde. È il documento originale in un'altra forma: scade dopo [`GIORNI_DELLA_MAPPA`]
//! giorni, non stampa mai i valori (`Debug` mostra solo tipo, numero e lunghezze) e rilegge un
//! file manomesso o enorme senza danni.

use std::fmt;

use crate::Tipo;

/// Dopo quanti giorni la mappa scade: poi i valori non si rimettono più (ricerca del 9/12/2026,
/// sezione 2, passo 6).
pub const GIORNI_DELLA_MAPPA: u64 = 7;

/// Quante voci al più ha una mappa (e quanti segnaposto già presenti nel testo di partenza).
pub const MASSIMO_VOCI: usize = 50_000;

/// Quanti byte al più ha un valore: un nome, un indirizzo, una frase scelta a mano.
pub const MASSIMO_BYTE_VALORE: usize = 1024;

/// Quanti byte al più ha una mappa in JSON: oltre, [`Mappa::da_json`] non la legge nemmeno.
pub const MASSIMO_BYTE_MAPPA: usize = 32 * 1024 * 1024;

/// Una voce della mappa: il segnaposto (`[NOME_1]`), il suo tipo e numero, il valore tolto
/// (scritto come la sua prima occorrenza nel testo).
#[derive(Clone, PartialEq, Eq)]
pub struct Voce {
    segnaposto: String,
    tipo: Tipo,
    numero: u32,
    valore: String,
}

impl Voce {
    pub(crate) fn nuova(tipo: Tipo, numero: u32, valore: String) -> Voce {
        Voce { segnaposto: crate::segnaposto::scrivi(tipo, numero), tipo, numero, valore }
    }

    /// Il segnaposto, nella nostra forma: `[NOME_1]`.
    pub fn segnaposto(&self) -> &str {
        &self.segnaposto
    }

    /// Il tipo del dato.
    pub fn tipo(&self) -> Tipo {
        self.tipo
    }

    /// Il numero del segnaposto (da 1, per ogni tipo).
    pub fn numero(&self) -> u32 {
        self.numero
    }

    /// Il valore tolto dal testo.
    pub fn valore(&self) -> &str {
        &self.valore
    }
}

/// Senza il valore: solo segnaposto, tipo e lunghezza. Un `{:?}` finito in un log non fa
/// uscire dati.
impl fmt::Debug for Voce {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Voce").field("tipo", &self.tipo).field("numero", &self.numero).field("byte_valore", &self.valore.len()).finish()
    }
}

/// La mappa di una pseudonimizzazione.
#[derive(Clone, PartialEq, Eq)]
pub struct Mappa {
    creata: u64,
    voci: Vec<Voce>,
    /// I segnaposto che c'erano già nel testo di partenza: al ritorno restano come sono.
    preesistenti: Vec<(Tipo, u32)>,
}

/// Senza i valori: quando è stata creata, quante voci e, per ognuna, tipo, numero, lunghezza.
impl fmt::Debug for Mappa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mappa").field("creata", &self.creata).field("voci", &self.voci).field("preesistenti", &self.preesistenti.len()).finish()
    }
}

/// Perché una mappa salvata non si rilegge. Nessuna variante porta con sé un pezzo del file:
/// il messaggio non fa uscire dati.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErroreMappa {
    /// Il file supera [`MASSIMO_BYTE_MAPPA`].
    TroppoGrande,
    /// Non è il JSON di una mappa.
    NonValida,
    /// Una versione del formato che questa app non conosce.
    Versione,
    /// Più di [`MASSIMO_VOCI`] voci o segnaposto preesistenti.
    TroppeVoci,
    /// Un segnaposto che non ha la nostra forma (`[NOME_1]`).
    Segnaposto,
    /// Un valore vuoto o più lungo di [`MASSIMO_BYTE_VALORE`].
    Valore,
    /// Lo stesso segnaposto due volte.
    Doppione,
}

impl fmt::Display for ErroreMappa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            ErroreMappa::TroppoGrande => "mappa troppo grande",
            ErroreMappa::NonValida => "mappa non valida",
            ErroreMappa::Versione => "versione della mappa sconosciuta",
            ErroreMappa::TroppeVoci => "troppe voci nella mappa",
            ErroreMappa::Segnaposto => "segnaposto non valido nella mappa",
            ErroreMappa::Valore => "valore vuoto o troppo lungo nella mappa",
            ErroreMappa::Doppione => "segnaposto ripetuto nella mappa",
        };
        f.write_str(s)
    }
}

impl std::error::Error for ErroreMappa {}

impl Mappa {
    pub(crate) fn nuova(creata: u64, voci: Vec<Voce>, preesistenti: Vec<(Tipo, u32)>) -> Mappa {
        Mappa { creata, voci, preesistenti }
    }

    /// Le voci, nell'ordine in cui i valori compaiono nel testo.
    pub fn voci(&self) -> &[Voce] {
        &self.voci
    }

    /// Quando è stata creata, in secondi dall'epoca.
    pub fn creata(&self) -> u64 {
        self.creata
    }

    /// La mappa è scaduta: sono passati [`GIORNI_DELLA_MAPPA`] giorni, oppure dice di essere
    /// stata creata più di un giorno nel futuro (orologio spostato o file manomesso: una mappa
    /// così non scadrebbe mai).
    pub fn scaduta(&self, adesso: u64) -> bool {
        adesso >= self.creata.saturating_add(GIORNI_DELLA_MAPPA * GIORNO) || self.creata > adesso.saturating_add(GIORNO)
    }

    /// Il segnaposto `tipo`/`numero` c'era già nel testo di partenza.
    #[cfg(test)]
    pub(crate) fn preesistente(&self, tipo: Tipo, numero: u32) -> bool {
        self.preesistenti.contains(&(tipo, numero))
    }

    /// I segnaposto che c'erano già nel testo di partenza.
    pub(crate) fn preesistenti(&self) -> &[(Tipo, u32)] {
        &self.preesistenti
    }

    /// La mappa in JSON, per salvarla (cifrata, a cura di chi la salva).
    pub fn in_json(&self) -> String {
        let json = MappaJson {
            versione: VERSIONE,
            creata: self.creata,
            voci: self.voci.iter().map(|v| VoceJson { segnaposto: v.segnaposto.clone(), valore: v.valore.clone() }).collect(),
            preesistenti: self.preesistenti.iter().map(|&(tipo, numero)| crate::segnaposto::scrivi(tipo, numero)).collect(),
        };
        serde_json::to_string(&json).unwrap_or_default()
    }

    /// La mappa da un JSON scritto da [`Mappa::in_json`]. Un file manomesso o enorme non fa
    /// danni: tetto ai byte prima di leggerlo, tetti alle voci e ai valori, segnaposto solo
    /// della nostra forma, niente doppioni.
    pub fn da_json(testo: &str) -> Result<Mappa, ErroreMappa> {
        if testo.len() > MASSIMO_BYTE_MAPPA {
            return Err(ErroreMappa::TroppoGrande);
        }
        // L'errore di serde_json non si tiene: può citare un pezzo del file.
        let json: MappaJson = serde_json::from_str(testo).map_err(|_| ErroreMappa::NonValida)?;
        if json.versione != VERSIONE {
            return Err(ErroreMappa::Versione);
        }
        if json.voci.len() > MASSIMO_VOCI || json.preesistenti.len() > MASSIMO_VOCI {
            return Err(ErroreMappa::TroppeVoci);
        }
        let mut visti = std::collections::HashSet::new();
        let mut voci = Vec::with_capacity(json.voci.len());
        for v in json.voci {
            let (tipo, numero) = crate::segnaposto::leggi_esatto(&v.segnaposto).ok_or(ErroreMappa::Segnaposto)?;
            if v.valore.is_empty() || v.valore.len() > MASSIMO_BYTE_VALORE {
                return Err(ErroreMappa::Valore);
            }
            if !visti.insert((tipo, numero)) {
                return Err(ErroreMappa::Doppione);
            }
            voci.push(Voce { segnaposto: v.segnaposto, tipo, numero, valore: v.valore });
        }
        let mut preesistenti = Vec::with_capacity(json.preesistenti.len());
        for s in json.preesistenti {
            let chiave = crate::segnaposto::leggi_esatto(&s).ok_or(ErroreMappa::Segnaposto)?;
            if !visti.insert(chiave) {
                return Err(ErroreMappa::Doppione);
            }
            preesistenti.push(chiave);
        }
        Ok(Mappa { creata: json.creata, voci, preesistenti })
    }
}

/// Un giorno in secondi.
const GIORNO: u64 = 86_400;

/// La versione del formato JSON della mappa.
const VERSIONE: u32 = 1;

/// La mappa come sta nel file: il tipo e il numero si ricavano dal segnaposto, così non possono
/// contraddirlo.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct MappaJson {
    versione: u32,
    creata: u64,
    voci: Vec<VoceJson>,
    preesistenti: Vec<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct VoceJson {
    segnaposto: String,
    valore: String,
}

#[cfg(test)]
mod test {
    use super::*;

    fn esempio() -> Mappa {
        Mappa::nuova(
            1_765_400_000,
            vec![
                Voce::nuova(Tipo::Nome, 1, "Mario Rossi".into()),
                Voce::nuova(Tipo::Telefono, 1, "335 1234567".into()),
                Voce::nuova(Tipo::Nome, 2, "Rossi".into()),
            ],
            vec![(Tipo::Nome, 3)],
        )
    }

    #[test]
    fn la_mappa_va_e_torna_dal_json() {
        let m = esempio();
        let json = m.in_json();
        assert_eq!(Mappa::da_json(&json), Ok(m));
    }

    #[test]
    fn le_voci_hanno_segnaposto_tipo_numero_e_valore() {
        let m = esempio();
        let v = &m.voci()[1];
        assert_eq!((v.segnaposto(), v.tipo(), v.numero(), v.valore()), ("[TELEFONO_1]", Tipo::Telefono, 1, "335 1234567"));
        assert!(m.preesistente(Tipo::Nome, 3));
        assert!(!m.preesistente(Tipo::Nome, 1));
    }

    #[test]
    fn la_mappa_scade_dopo_sette_giorni() {
        let m = esempio();
        let creata = m.creata();
        assert!(!m.scaduta(creata));
        assert!(!m.scaduta(creata + 7 * GIORNO - 1));
        assert!(m.scaduta(creata + 7 * GIORNO));
        assert!(m.scaduta(u64::MAX));
    }

    #[test]
    fn una_mappa_che_viene_dal_futuro_e_scaduta() {
        let m = esempio();
        assert!(!m.scaduta(m.creata() - GIORNO), "un giorno di tolleranza per l'orologio");
        assert!(m.scaduta(m.creata() - GIORNO - 1));
        assert!(m.scaduta(0));
    }

    #[test]
    fn il_debug_non_stampa_i_valori() {
        let m = esempio();
        let stampa = format!("{m:?} {:?} {m:#?}", m.voci()[0]);
        for valore in ["Mario", "Rossi", "335", "1234567"] {
            assert!(!stampa.contains(valore), "{stampa}");
        }
        assert!(stampa.contains("Nome") && stampa.contains("byte_valore: 11"), "{stampa}");
    }

    #[test]
    fn un_file_troppo_grande_non_si_legge_nemmeno() {
        let enorme = " ".repeat(MASSIMO_BYTE_MAPPA + 1);
        assert_eq!(Mappa::da_json(&enorme), Err(ErroreMappa::TroppoGrande));
    }

    #[test]
    fn un_file_manomesso_si_rifiuta_senza_danni() {
        let casi = [
            ("", ErroreMappa::NonValida),
            ("{", ErroreMappa::NonValida),
            ("[]", ErroreMappa::NonValida),
            (r#"{"versione":1,"creata":-5,"voci":[],"preesistenti":[]}"#, ErroreMappa::NonValida),
            (r#"{"versione":1,"creata":0,"voci":[],"preesistenti":[],"altro":1}"#, ErroreMappa::NonValida),
            (r#"{"versione":2,"creata":0,"voci":[],"preesistenti":[]}"#, ErroreMappa::Versione),
            (r#"{"versione":1,"creata":0,"voci":[{"segnaposto":"[nome_1]","valore":"x"}],"preesistenti":[]}"#, ErroreMappa::Segnaposto),
            (r#"{"versione":1,"creata":0,"voci":[{"segnaposto":"[NAME_1]","valore":"x"}],"preesistenti":[]}"#, ErroreMappa::Segnaposto),
            (r#"{"versione":1,"creata":0,"voci":[{"segnaposto":"[NOME_0]","valore":"x"}],"preesistenti":[]}"#, ErroreMappa::Segnaposto),
            (r#"{"versione":1,"creata":0,"voci":[],"preesistenti":["NOME_1"]}"#, ErroreMappa::Segnaposto),
            (r#"{"versione":1,"creata":0,"voci":[{"segnaposto":"[NOME_1]","valore":""}],"preesistenti":[]}"#, ErroreMappa::Valore),
            (
                r#"{"versione":1,"creata":0,"voci":[{"segnaposto":"[NOME_1]","valore":"a"},{"segnaposto":"[NOME_1]","valore":"b"}],"preesistenti":[]}"#,
                ErroreMappa::Doppione,
            ),
            (r#"{"versione":1,"creata":0,"voci":[{"segnaposto":"[NOME_1]","valore":"a"}],"preesistenti":["[NOME_1]"]}"#, ErroreMappa::Doppione),
        ];
        for (json, errore) in casi {
            assert_eq!(Mappa::da_json(json), Err(errore), "{json}");
        }
    }

    #[test]
    fn un_valore_troppo_lungo_si_rifiuta() {
        let valore = "x".repeat(MASSIMO_BYTE_VALORE + 1);
        let json = format!(r#"{{"versione":1,"creata":0,"voci":[{{"segnaposto":"[DATO_1]","valore":"{valore}"}}],"preesistenti":[]}}"#);
        assert_eq!(Mappa::da_json(&json), Err(ErroreMappa::Valore));
    }

    #[test]
    fn troppe_voci_si_rifiutano() {
        let voci: Vec<String> = (1..=MASSIMO_VOCI + 1).map(|n| format!(r#"{{"segnaposto":"[DATO_{n}]","valore":"x"}}"#)).collect();
        let json = format!(r#"{{"versione":1,"creata":0,"voci":[{}],"preesistenti":[]}}"#, voci.join(","));
        assert_eq!(Mappa::da_json(&json), Err(ErroreMappa::TroppeVoci));
    }

    #[test]
    fn i_messaggi_di_errore_non_contengono_il_file() {
        let json = r#"{"versione":1,"creata":"Mario Rossi","voci":[],"preesistenti":[]}"#;
        let errore = Mappa::da_json(json).unwrap_err();
        assert!(!format!("{errore} {errore:?}").contains("Mario"));
    }
}
