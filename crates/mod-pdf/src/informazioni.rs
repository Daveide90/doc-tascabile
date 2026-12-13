//! «Informazioni sul documento»: pagine, misura del file, titolo e autore se il PDF li dice, e le
//! firme digitali che il motore ha trovato e controllato all'apertura (`Document::signatures`,
//! ricerca PDFCraft, sezione 9). Titolo, autore e firmatari sono testo del documento: sullo
//! schermo sì, nella diagnosi mai.

use pdfcraft_engine::sign::Modification;
use pdfcraft_engine::{SignatureInfo, SignatureStatus};

use crate::apertura::Pdf;

/// Le firme digitali di un PDF: quante ci sono, e come le ha trovate il motore. Senza certificati
/// fidati sul telefono una firma integra resta «non verificata» (`Status::Unknown`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Firme {
    /// I campi firma che hanno una firma (o una marca temporale del documento).
    pub firmate: usize,
    /// Integre e di qualcuno di fidato.
    pub valide: usize,
    /// Rovinate: i byte firmati sono cambiati, la firma non torna, o le modifiche dopo non erano
    /// permesse.
    pub non_valide: usize,
    /// Integre, ma il documento è cambiato dopo la firma, in modi che la firma permette (un
    /// modulo compilato, un commento): quello che si legge non è tutto quello che è stato firmato.
    pub modificate_dopo: usize,
    /// Che il motore non ha potuto controllare (per esempio un algoritmo che non conosce): non si
    /// sa se sono integre.
    pub non_controllate: usize,
}

/// Come il motore ha trovato una firma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatoFirma {
    /// Integra e di qualcuno di fidato.
    Valida,
    /// Integra, di qualcuno che il telefono non conosce.
    NonVerificata,
    /// Integra, ma il documento è cambiato dopo, in modi permessi.
    ModificatoDopo,
    /// Non si è potuta controllare.
    NonControllabile,
    NonValida,
}

/// Le frasi con cui il motore dice che ha controllato e che dopo la firma (o la marca temporale)
/// il documento non è cambiato.
const INTATTO: [&str; 2] = [
    "This document has not been modified since this signature was applied.",
    "This document has not been modified since this timestamp was applied.",
];

/// Le frasi con cui dice che è cambiato, in modi permessi.
const MODIFICATO: [&str; 2] = [
    "The document has been modified since this signature was applied, but the changes are permitted ({}).",
    "The document has been modified since this timestamp was applied, but the changes are permitted ({}).",
];

/// Lo stato di una firma, da quello che il motore ha controllato (audit del 27/11, C2). Il motore
/// dà tre verdetti (valida, non valida, «non si sa»), e in «non si sa» finiscono tre cose diverse:
/// una firma integra di qualcuno che il telefono non conosce, una col documento cambiato dopo, e
/// una che non ha potuto controllare. Si distinguono dalle frasi che il motore aggiunge quando ha
/// controllato: «non è stato modificato dopo la firma» o «è stato modificato, in modi permessi».
/// Senza nessuna delle due, la firma non è stata controllata.
pub fn stato_della_firma(firma: &SignatureInfo) -> StatoFirma {
    let detto = |frasi: &[&str]| firma.details.iter().any(|d| frasi.contains(&d.pattern));
    let modificato = matches!(firma.modification, Modification::Allowed(_)) || detto(&MODIFICATO);
    // Dopo la firma sono arrivate solo altre firme, i dati per verificarle nel tempo o i
    // metadati: quello che si legge è ancora quello che è stato firmato (revisione dell'11/12:
    // una controfirma faceva dire «firmato, poi modificato» della prima firma).
    let solo_altre_firme =
        matches!(&firma.modification, Modification::Allowed(tipi) if !tipi.is_empty() && tipi.iter().all(|tipo| NON_TOCCANO_IL_TESTO.contains(tipo)));
    match firma.status {
        SignatureStatus::Invalid => StatoFirma::NonValida,
        _ if modificato && !solo_altre_firme => StatoFirma::ModificatoDopo,
        _ if !modificato && !detto(&INTATTO) => StatoFirma::NonControllabile,
        SignatureStatus::Valid => StatoFirma::Valida,
        SignatureStatus::Unknown => StatoFirma::NonVerificata,
    }
}

/// I cambiamenti dopo una firma che non toccano quello che si legge, nelle parole del motore:
/// un'altra firma (una controfirma, una marca temporale), i dati aggiunti per verificarla anche
/// fra anni (PAdES B-LT, comune nelle firme digitali italiane), i metadati.
const NON_TOCCANO_IL_TESTO: [&str; 3] =
    [pdfcraft_engine::sign::kind::SIGNATURE, pdfcraft_engine::sign::kind::SECURITY_STORE, pdfcraft_engine::sign::kind::METADATA];

impl Firme {
    pub fn da(firme: &[SignatureInfo]) -> Firme {
        let stati: Vec<StatoFirma> = firme.iter().filter(|s| s.signed).map(stato_della_firma).collect();
        let quante = |stato: StatoFirma| stati.iter().filter(|s| **s == stato).count();
        Firme {
            firmate: stati.len(),
            valide: quante(StatoFirma::Valida),
            non_valide: quante(StatoFirma::NonValida),
            modificate_dopo: quante(StatoFirma::ModificatoDopo),
            non_controllate: quante(StatoFirma::NonControllabile),
        }
    }

    /// Per il sottotitolo del lettore, quando una firma che conta c'è: «firmato» solo se sono
    /// tutte intatte. Una firma non valida si dice per prima, anche se ce n'è un'altra intatta
    /// (revisione dell'11/12: un documento cambiato e poi rifirmato si leggeva «firmato»).
    pub fn in_breve(&self) -> &'static str {
        if self.non_valide > 0 {
            "firma non valida"
        } else if self.non_controllate > 0 {
            "firma non controllabile"
        } else if self.modificate_dopo > 0 {
            "firmato, poi modificato"
        } else {
            "firmato"
        }
    }

    /// Per lo schermo: «Nessuna», «1 firma, non verificata», «2 firme, valide», «1 firma,
    /// modificata dopo la firma», «3 firme, 1 non valida, 2 modificate dopo la firma». Si dicono
    /// prima quelle che hanno qualcosa che non va; se non ce ne sono, se sono valide o no.
    pub fn descrizione(&self) -> String {
        use tascabile_touch::{t, tf};
        let n = self.firmate;
        if n == 0 {
            return t("Nessuna").to_string();
        }
        let quante = if n == 1 { t("1 firma").to_string() } else { tf!("{} firme", n) };
        // Quante, e come si dicono: una sola, tutte, una fra tante, alcune fra tante.
        let da_dire = [
            (self.non_valide, ["non valida", "non valide", "1 non valida", "{} non valide"]),
            (self.non_controllate, ["non controllabile", "non controllabili", "1 non controllabile", "{} non controllabili"]),
            (
                self.modificate_dopo,
                ["modificata dopo la firma", "modificate dopo la firma", "1 modificata dopo la firma", "{} modificate dopo la firma"],
            ),
        ];
        let dette: Vec<String> = da_dire
            .iter()
            .filter(|(k, _)| *k > 0)
            .map(|(k, [sola, tutte, una, alcune])| match (n, *k) {
                (1, _) => t(sola).to_string(),
                (_, k) if k == n => t(tutte).to_string(),
                (_, 1) => t(una).to_string(),
                (_, k) => tascabile_touch::lingua::tf(alcune, &[&k]),
            })
            .collect();
        let come = if !dette.is_empty() {
            dette.join(", ")
        } else if self.valide == n {
            t(if n == 1 { "valida" } else { "valide" }).to_string()
        } else {
            t(if n == 1 { "non verificata" } else { "non verificate" }).to_string()
        };
        tf!("{}, {}", quante, come)
    }
}

/// Quello che il foglio delle informazioni mostra di un PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Informazioni {
    pub pagine: usize,
    /// I byte del file com'è stato aperto.
    pub byte: usize,
    pub titolo: Option<String>,
    pub autore: Option<String>,
    pub firme: Firme,
}

/// Un testo del documento da mostrare su una riga: senza a capo né caratteri di controllo e senza
/// spazi ai lati; None se non resta niente.
fn su_una_riga(testo: Option<&str>) -> Option<String> {
    let una_riga: String = testo?.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let pulito = una_riga.split_whitespace().collect::<Vec<_>>().join(" ");
    (!pulito.is_empty()).then_some(pulito)
}

impl Pdf {
    /// Pagine, misura, titolo, autore e firme, da quello che il motore ha letto all'apertura.
    pub fn informazioni(&self) -> Informazioni {
        let d = self.documento();
        Informazioni {
            pagine: d.info.pages.len(),
            byte: d.bytes.len(),
            titolo: su_una_riga(d.info.title.as_deref()),
            autore: su_una_riga(d.info.author.as_deref()),
            firme: Firme::da(&d.signatures),
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::prova::{Pagina, pdf, pdf_con_proprieta};
    use pdfcraft_engine::sign::{Certificate, DigitalId, Name, PrivateKey, Time};
    use pdfcraft_engine::{Session, SignOptions};
    use std::sync::Arc;

    #[test]
    fn titolo_autore_pagine_e_misura() {
        let a4 = Pagina::bianca(595.0, 842.0);
        let byte = pdf_con_proprieta(&[a4, a4], "Consenso\ninformato ", "Ambulatorio di prova");
        let misura = byte.len();
        let info = Pdf::apri(byte, None).unwrap().informazioni();
        assert_eq!(
            info,
            Informazioni {
                pagine: 2,
                byte: misura,
                titolo: Some("Consenso informato".into()),
                autore: Some("Ambulatorio di prova".into()),
                firme: Firme::default(),
            }
        );
        // Senza /Info: niente titolo né autore; un titolo di soli spazi non conta.
        let senza = Pdf::apri(pdf(&[a4]), None).unwrap().informazioni();
        assert_eq!((senza.titolo, senza.autore, senza.firme.firmate), (None, None, 0));
        assert_eq!(su_una_riga(Some("  \t ")), None);
    }

    #[test]
    fn le_firme_dette_per_lo_schermo() {
        let f = |firmate, valide, non_valide| Firme { firmate, valide, non_valide, ..Firme::default() }.descrizione();
        assert_eq!(f(0, 0, 0), "Nessuna");
        assert_eq!(f(1, 0, 0), "1 firma, non verificata");
        assert_eq!(f(1, 1, 0), "1 firma, valida");
        assert_eq!(f(1, 0, 1), "1 firma, non valida");
        assert_eq!(f(2, 0, 0), "2 firme, non verificate");
        assert_eq!(f(2, 2, 0), "2 firme, valide");
        assert_eq!(f(2, 1, 1), "2 firme, 1 non valida");
        assert_eq!(f(3, 0, 2), "3 firme, 2 non valide");
        assert_eq!(f(2, 0, 2), "2 firme, non valide");
    }

    /// Un PDF firmato con un'identità fatta qui (chiave P-256, certificato firmato da sé): il
    /// motore trova la firma, integra ma di qualcuno che il telefono non conosce.
    #[test]
    fn un_pdf_firmato_ha_una_firma_non_verificata() {
        let mut s = Session::new();
        let id = s.open("prova.pdf", None, Arc::new(pdf(&[Pagina::bianca(595.0, 842.0)])), None).unwrap();
        let chiave = PrivateKey::generate_p256().unwrap();
        let nome = Name::build("Firmatario di prova", "", "", "", "IT");
        let certificato = Certificate::self_signed(&nome, &chiave, Time::from_unix(1_792_738_800), 5, &[1, 2, 3]).unwrap();
        let identita = DigitalId { key: chiave, certificate: certificato, chain: Vec::new(), friendly_name: None };
        let firmato = s.sign(id, &identita, SignOptions::default()).unwrap();
        let info = Pdf::apri(firmato.to_vec(), None).unwrap().informazioni();
        assert_eq!(info.firme, Firme { firmate: 1, ..Firme::default() });
        assert_eq!(info.firme.descrizione(), "1 firma, non verificata");
    }
    /// Audit del 27/11, C2: una firma intatta, una col documento cambiato dopo e una che il motore
    /// non ha potuto controllare si dicono in tre modi diversi. Prima erano tutte «non verificata»
    /// nelle Informazioni e «firmato» nel lettore: chi riceveva un consenso compilato dopo la
    /// firma lo leggeva come firmato così.
    #[test]
    fn audit_c2_le_firme_si_dicono_in_tre_stati() {
        use crate::prova::{CampoDiProva, firmato, modulo_da_compilare};
        use pdfcraft_engine::{Edit, FieldValue};
        // Intatta: firmata e mai più toccata.
        let intatto = firmato(modulo_da_compilare(), None);
        let pdf = Pdf::apri(intatto.clone(), None).unwrap();
        let firma = pdf.documento().signatures.iter().find(|s| s.signed).unwrap().clone();
        assert_eq!(stato_della_firma(&firma), StatoFirma::NonVerificata);
        let firme = pdf.informazioni().firme;
        assert_eq!((firme.descrizione().as_str(), firme.in_breve()), ("1 firma, non verificata", "firmato"));
        // Un campo compilato dopo la firma, e salvato in coda: la firma resta integra, ma quello
        // che si legge non è più quello che è stato firmato.
        let mut pdf = Pdf::apri(intatto, None).unwrap();
        let compila = Edit::SetFieldValue { name: CampoDiProva::Sottoscritto.nome().to_string(), value: FieldValue::Text("Paziente B".into()) };
        pdf.sessione.apply(pdf.id, compila).unwrap();
        let compilato = pdf.sessione.save_bytes(pdf.id).unwrap().to_vec();
        let firme = Pdf::apri(compilato, None).unwrap().informazioni().firme;
        assert_eq!((firme.firmate, firme.modificate_dopo, firme.non_valide, firme.non_controllate), (1, 1, 0, 0));
        assert_eq!((firme.descrizione().as_str(), firme.in_breve()), ("1 firma, modificata dopo la firma", "firmato, poi modificato"));
        // Una firma che il motore non ha controllato non porta la frase «non è stato modificato»:
        // non si sa se è integra, e non si dice «firmato».
        let mut non_controllata = firma.clone();
        non_controllata.details.clear();
        assert_eq!(stato_della_firma(&non_controllata), StatoFirma::NonControllabile);
        let firme = Firme::da(&[non_controllata]);
        assert_eq!((firme.descrizione().as_str(), firme.in_breve()), ("1 firma, non controllabile", "firma non controllabile"));
        // Le frasi su cui ci si basa sono quelle del motore: se un aggiornamento le cambia, si vede qui.
        for frase in INTATTO.iter().chain(&MODIFICATO) {
            assert!(pdfcraft_engine::sign::WORDINGS.contains(frase), "{frase}");
        }
    }

    /// Revisione dell'11/12. Con una firma non valida e un'altra intatta il sottotitolo del
    /// lettore diceva «firmato»: chi cambiava un documento firmato e poi lo rifirmava con un
    /// certificato qualsiasi otteneva un PDF che si leggeva firmato. E una seconda firma (o i
    /// dati di verifica aggiunti dopo, o i metadati) faceva dire «firmato, poi modificato» della
    /// prima: un falso allarme di ogni giorno, che insegna a non guardare quello vero.
    #[test]
    fn una_firma_non_valida_non_si_dice_firmato_e_una_controfirma_non_e_una_modifica() {
        use crate::prova::{firmato, modulo_da_compilare};
        let base = Firme::default();
        assert_eq!(Firme { firmate: 2, non_valide: 1, ..base }.in_breve(), "firma non valida");
        assert_eq!(Firme { firmate: 3, non_valide: 1, modificate_dopo: 1, non_controllate: 1, ..base }.in_breve(), "firma non valida");
        // Due firme una dopo l'altra: la prima non è «modificata dopo».
        let due_firme = firmato(firmato(modulo_da_compilare(), None), None);
        let pdf = Pdf::apri(due_firme, None).unwrap();
        let prima = pdf.documento().signatures.iter().find(|s| s.signed).unwrap().clone();
        assert!(matches!(&prima.modification, Modification::Allowed(tipi) if !tipi.is_empty()), "la prova non dice niente: {:?}", prima.modification);
        let firme = pdf.informazioni().firme;
        assert_eq!((firme.firmate, firme.modificate_dopo, firme.non_valide, firme.non_controllate), (2, 0, 0, 0));
        assert_eq!((firme.descrizione().as_str(), firme.in_breve()), ("2 firme, non verificate", "firmato"));
        // Un cambiamento vero insieme a una firma resta una modifica.
        let mut mista = prima.clone();
        mista.modification = Modification::Allowed(vec![pdfcraft_engine::sign::kind::SIGNATURE, pdfcraft_engine::sign::kind::FORM_FILL]);
        assert_eq!(stato_della_firma(&mista), StatoFirma::ModificatoDopo);
    }

    #[test]
    fn le_firme_in_piu_stati_dette_per_lo_schermo() {
        let f = |firme: Firme| firme.descrizione();
        let base = Firme::default();
        assert_eq!(f(Firme { firmate: 1, modificate_dopo: 1, ..base }), "1 firma, modificata dopo la firma");
        assert_eq!(f(Firme { firmate: 2, modificate_dopo: 2, ..base }), "2 firme, modificate dopo la firma");
        assert_eq!(f(Firme { firmate: 1, non_controllate: 1, ..base }), "1 firma, non controllabile");
        assert_eq!(f(Firme { firmate: 2, non_controllate: 1, ..base }), "2 firme, 1 non controllabile");
        assert_eq!(f(Firme { firmate: 3, non_valide: 1, modificate_dopo: 2, ..base }), "3 firme, 1 non valida, 2 modificate dopo la firma");
        assert_eq!(
            f(Firme { firmate: 4, valide: 1, non_controllate: 2, modificate_dopo: 1, ..base }),
            "4 firme, 2 non controllabili, 1 modificata dopo la firma"
        );
    }
}
