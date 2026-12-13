//! Le prove dei falsi positivi su un referto inventato e realistico: dopo la pseudonimizzazione
//! esami, farmaci, dosi, codici, date ed ore di esami e ricoveri, reparto e ospedale sono
//! IDENTICI a prima; spariscono solo nome, codice fiscale, tessera, data di nascita, indirizzo,
//! telefono, email, numero di cartella. Tutti i dati sono inventati (il codice fiscale è
//! calcolato per una persona che non esiste).

use crate::{Revisione, Tipo, residui, rimetti};

/// Una lettera di dimissione inventata.
pub(crate) const REFERTO: &str = "AZIENDA OSPEDALIERA SAN MATTEO DEGLI INVENTATI
U.O.C. Medicina Interna - Reparto Medicina 2
Lettera di dimissione

Paziente: ROSSI MARIO
Nato a Roma il 01/01/1980
Codice fiscale: RSSMRA80A01H501U
Tessera sanitaria: 80380 00050 00123 45678
Residente in Via Giuseppe Verdi 12, 00184 Roma (RM)
Tel. 335 1234567 - email mario.rossi@esempio.it
Cartella clinica n. 2026/012345 - Nosologico 2026001234

Ricoverato il 12/03/2026 alle ore 08:30 dal Pronto Soccorso per dispnea ingravescente.
Il paziente Mario Rossi, di anni 46, sesso maschile, giunge vigile e orientato.
Anamnesi: diabete mellito tipo 2 (ICD-9 250.00), ipertensione arteriosa. DRG 127.
Esami ematochimici del 12/03/2026: Hb 13,5 g/dL, PLT 250.000/mm3, GB 7.500/mm3,
glicemia 98 mg/dl, creatinina 1,02 mg/dl, INR 2,5, PCR 0,8 mg/dl, Na 140 mEq/L, K 4,2 mEq/L.
Globuli Rossi 4.500.000/mm3.
Parametri: PA 130/80 mmHg, FC 72 bpm, SpO2 98% in aria ambiente, TC 36,8 °C.
Terapia: paracetamolo 1000 mg x 3 per via orale, enoxaparina 4000 UI s.c. alle ore 20:00,
furosemide 20 mg e.v., ceftriaxone 2 g per via endovenosa; in corso di valutazione.
Decorso regolare, vie aeree pervie. Rossi riferisce miglioramento. Dimesso il 18/03/2026.
Controllo ambulatoriale il 02/04/2026 ore 10:15 presso l'Ospedale San Matteo, Reparto di Cardiologia.
Medico curante: Dott.ssa Giulia Verdi (tel. 06 87654321).
Il medico di reparto
Dott. Luca Bianchi
";

/// Lo stesso referto dopo la pseudonimizzazione, scritto a mano.
const ATTESO: &str = "AZIENDA OSPEDALIERA SAN MATTEO DEGLI INVENTATI
U.O.C. Medicina Interna - Reparto Medicina 2
Lettera di dimissione

Paziente: [NOME_1]
Nato a Roma il [DATA_NASCITA_1]
Codice fiscale: [CODICE_FISCALE_1]
Tessera sanitaria: [TESSERA_1]
Residente in [INDIRIZZO_1]
Tel. [TELEFONO_1] - email [EMAIL_1]
Cartella clinica n. [CARTELLA_1] - Nosologico [CARTELLA_2]

Ricoverato il 12/03/2026 alle ore 08:30 dal Pronto Soccorso per dispnea ingravescente.
Il paziente [NOME_1], di anni 46, sesso maschile, giunge vigile e orientato.
Anamnesi: diabete mellito tipo 2 (ICD-9 250.00), ipertensione arteriosa. DRG 127.
Esami ematochimici del 12/03/2026: Hb 13,5 g/dL, PLT 250.000/mm3, GB 7.500/mm3,
glicemia 98 mg/dl, creatinina 1,02 mg/dl, INR 2,5, PCR 0,8 mg/dl, Na 140 mEq/L, K 4,2 mEq/L.
Globuli Rossi 4.500.000/mm3.
Parametri: PA 130/80 mmHg, FC 72 bpm, SpO2 98% in aria ambiente, TC 36,8 °C.
Terapia: paracetamolo 1000 mg x 3 per via orale, enoxaparina 4000 UI s.c. alle ore 20:00,
furosemide 20 mg e.v., ceftriaxone 2 g per via endovenosa; in corso di valutazione.
Decorso regolare, vie aeree pervie. [NOME_1] riferisce miglioramento. Dimesso il 18/03/2026.
Controllo ambulatoriale il 02/04/2026 ore 10:15 presso l'Ospedale San Matteo, Reparto di Cardiologia.
Medico curante: Dott.ssa [NOME_2] (tel. [TELEFONO_2]).
Il medico di reparto
Dott. [NOME_3]
";

#[test]
fn nel_referto_spariscono_solo_i_dati_che_identificano() {
    let p = Revisione::nuova(REFERTO).expect("referto corto").pseudonimizza(0);
    assert_eq!(p.testo, ATTESO);
}

#[test]
fn esami_farmaci_dosi_codici_date_e_reparto_restano_identici() {
    let p = Revisione::nuova(REFERTO).expect("referto corto").pseudonimizza(0);
    for pezzo in [
        "Hb 13,5 g/dL",
        "PLT 250.000/mm3",
        "GB 7.500/mm3",
        "glicemia 98 mg/dl",
        "creatinina 1,02",
        "INR 2,5",
        "PCR 0,8 mg/dl",
        "Na 140 mEq/L",
        "K 4,2 mEq/L",
        "Globuli Rossi 4.500.000/mm3",
        "PA 130/80 mmHg",
        "FC 72 bpm",
        "SpO2 98%",
        "TC 36,8 °C",
        "paracetamolo 1000 mg x 3 per via orale",
        "enoxaparina 4000 UI s.c.",
        "furosemide 20 mg e.v.",
        "ceftriaxone 2 g per via endovenosa",
        "in corso di valutazione",
        "vie aeree pervie",
        "ICD-9 250.00",
        "DRG 127",
        "diabete mellito tipo 2",
        "Ricoverato il 12/03/2026 alle ore 08:30",
        "Esami ematochimici del 12/03/2026",
        "Dimesso il 18/03/2026",
        "il 02/04/2026 ore 10:15",
        "alle ore 20:00",
        "di anni 46, sesso maschile",
        "Ospedale San Matteo, Reparto di Cardiologia",
        "U.O.C. Medicina Interna - Reparto Medicina 2",
        "Nato a Roma il",
    ] {
        assert!(p.testo.contains(pezzo), "{pezzo:?} è cambiato");
    }
}

#[test]
fn nel_referto_ogni_dato_ha_il_suo_tipo() {
    let p = Revisione::nuova(REFERTO).expect("referto corto").pseudonimizza(0);
    let voci: Vec<(Tipo, &str)> = p.mappa.voci().iter().map(|v| (v.tipo(), v.valore())).collect();
    assert_eq!(
        voci,
        [
            (Tipo::Nome, "ROSSI MARIO"),
            (Tipo::DataDiNascita, "01/01/1980"),
            (Tipo::CodiceFiscale, "RSSMRA80A01H501U"),
            (Tipo::TesseraSanitaria, "80380 00050 00123 45678"),
            (Tipo::Indirizzo, "Via Giuseppe Verdi 12, 00184 Roma (RM)"),
            (Tipo::Telefono, "335 1234567"),
            (Tipo::Email, "mario.rossi@esempio.it"),
            (Tipo::Cartella, "2026/012345"),
            (Tipo::Cartella, "2026001234"),
            (Tipo::Nome, "Giulia Verdi"),
            (Tipo::Telefono, "06 87654321"),
            (Tipo::Nome, "Luca Bianchi"),
        ]
    );
}

#[test]
fn il_referto_torna_con_ogni_persona_scritta_per_intero_e_senza_residui() {
    let p = Revisione::nuova(REFERTO).expect("referto corto").pseudonimizza(0);
    let r = rimetti(&p.testo, &p.mappa);
    // D1 (12/12): la stessa persona ha un segnaposto solo, e torna nella sua forma più lunga
    // (a parità, la prima): «Mario Rossi» e «Rossi» tornano «ROSSI MARIO».
    let atteso = REFERTO.replace("Il paziente Mario Rossi", "Il paziente ROSSI MARIO").replace("Rossi riferisce", "ROSSI MARIO riferisce");
    assert_eq!(r.testo, atteso);
    assert!(r.sconosciuti.is_empty() && r.mai_tornati.is_empty() && !r.troncato);
    let resti: Vec<&str> = residui(&p.testo).iter().map(|t| &p.testo[t.da..t.a]).collect();
    assert!(resti.is_empty(), "{resti:?}");
}

/// Revisione del 12/12, M4: nei referti in maiuscolo la propagazione non toglie l'organo o
/// l'esame che si scrive come il cognome.
#[test]
fn nel_referto_in_maiuscolo_l_organo_uguale_al_cognome_resta() {
    let testo = "PAZIENTE: COSTA MARIO\nRX TORACE: FRATTURA DELLA VII COSTA DESTRA.\nSig. Ferro Luca\nFerro sierico 45 mcg/dL\n\
                 Sig.ra Testa Anna\nTC TESTA: NEGATIVA. Testa e collo: nella norma.\nFIRMA: COSTA MARIO";
    let p = Revisione::nuova(testo).expect("referto corto").pseudonimizza(0);
    assert!(p.testo.contains("VII COSTA DESTRA"), "{}", p.testo);
    assert!(p.testo.contains("Ferro sierico 45"), "{}", p.testo);
    assert!(p.testo.contains("TC TESTA: NEGATIVA") && p.testo.contains("Testa e collo"), "{}", p.testo);
    // Il nome intero si propaga anche nelle righe in maiuscolo.
    assert!(p.testo.ends_with("FIRMA: [NOME_1]"), "{}", p.testo);
}
