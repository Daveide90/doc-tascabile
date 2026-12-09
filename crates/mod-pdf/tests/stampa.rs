//! Stampa e «Ritaglia e ingrandisci» col motore vero (0.10.2, piano del 9/12/2026, compiti 2-4):
//! il PDF stampato, il ritaglio che diventa un foglio, il comando del thread del motore e il
//! riquadro della parte stampata di una pagina.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tascabile_pdf::apertura::{Misura, Pdf};
use tascabile_pdf::motore::{Evento, Motore, Scrittura};
use tascabile_pdf::prova::{Pagina, pdf};
use tascabile_pdf::stampa::{Foglio, Lavoro, riquadro_inchiostrato};

/// Una pagina A4 con un quadrato nero di 40 pt (x 60-100, dall'alto 80-120: nel PDF y 722-762),
/// la parola «Dentro» sul quadrato e «Fuori dal riquadro» a metà pagina.
const CONTENUTO: &str = "0 g 60 722 40 40 re f BT /F1 8 Tf 62 740 Td (Dentro) Tj ET BT /F1 14 Tf 70 400 Td (Fuori dal riquadro) Tj ET";

/// Il riquadro attorno al quadrato, in pt come si vede (asse che scende).
const ATTORNO: [f32; 4] = [55.0, 75.0, 105.0, 125.0];

fn a4(contenuto: &'static str) -> Pagina<'static> {
    Pagina { larghezza: 595.0, altezza: 842.0, rotazione: 0, contenuto }
}

fn testo(p: &Pdf, pagina: usize) -> String {
    p.testo(pagina).map(|t| t.glyphs.iter().map(|g| g.text.as_str()).collect()).unwrap_or_default()
}

fn misure(p: &Pdf) -> Vec<Misura> {
    p.istantanea().misure
}

/// Il riquadro dei pixel scuri della pagina `pagina` del PDF `byte`.
fn inchiostro(byte: &[u8], pagina: usize) -> Option<[f32; 4]> {
    let p = Pdf::apri(byte.to_vec(), None).expect("il PDF stampato si apre");
    let i = p.istantanea();
    riquadro_inchiostrato(i.display.clone(), i.configurazione.clone(), pagina, i.misure[pagina])
}

/// Un PDF di una pagina che si apre senza password ma non si può stampare.
fn senza_stampa() -> Vec<u8> {
    let mut s = pdfcraft_engine::Session::new();
    let id = s.open("prova.pdf", None, Arc::new(pdf(&[a4(CONTENUTO)])), None).expect("si apre");
    let protezione = pdfcraft_engine::Protection {
        permissions_password: Some("proprietario".into()),
        printing: pdfcraft_engine::Printing::None,
        ..Default::default()
    };
    s.apply(id, pdfcraft_engine::Edit::Protect(protezione)).expect("il motore lo protegge");
    s.save_bytes(id).expect("si salva").to_vec()
}

// ---- Compito 2: Pdf::stampato ----

#[test]
fn la_stampa_da_un_foglio_per_pagina_senza_password() {
    let byte = tascabile_pdf::prova::cifrato("segreta");
    let p = Pdf::apri(byte, Some("segreta")).expect("si apre con la password");
    let stampato = p.stampato(&Lavoro::Stampa).expect("si stampa");
    assert!(stampato.starts_with(b"%PDF"));
    let s = Pdf::apri(stampato, None).expect("il PDF stampato si apre senza password");
    assert_eq!(misure(&s).len(), 1);
    assert!(testo(&s, 0).contains("Pagina protetta"), "{}", testo(&s, 0));
    // A misura vera: un A4 su un A4, non rimpicciolito.
    let m = misure(&s)[0];
    assert!((m.larghezza - 595.28).abs() < 0.5 && (m.altezza - 841.89).abs() < 0.5, "{m:?}");
}

#[test]
fn un_pdf_che_vieta_la_stampa_non_si_stampa_ne_si_ritaglia() {
    let p = Pdf::apri(senza_stampa(), None).expect("si apre");
    let e = p.stampato(&Lavoro::Stampa).expect_err("la stampa è vietata");
    assert_eq!(tascabile_pdf::motore::genere_dell_errore(&e), "permessi del PDF", "{e:?}");
    let ritaglio = Lavoro::Ritaglio { pagine: vec![0], riquadro: ATTORNO, foglio: Foglio::A4 };
    assert!(p.stampato(&ritaglio).is_err());
}

#[test]
fn il_ritaglio_diventa_un_foglio_a4_che_il_quadrato_riempie() {
    let p = Pdf::apri(pdf(&[a4(CONTENUTO)]), None).unwrap();
    let ritaglio = Lavoro::Ritaglio { pagine: vec![0], riquadro: ATTORNO, foglio: Foglio::A4 };
    let byte = p.stampato(&ritaglio).expect("il ritaglio si fa");
    let s = Pdf::apri(byte.clone(), None).unwrap();
    let m = misure(&s);
    assert_eq!(m.len(), 1);
    // Un riquadro quadrato va su un foglio verticale: un A4.
    assert!((m[0].larghezza - 595.28).abs() < 0.5 && (m[0].altezza - 841.89).abs() < 0.5, "{m:?}");
    // Il quadrato (40 pt su un riquadro di 50) ingrandito: occupa più dell'80% della larghezza
    // utile. Con l'asse capovolto male il riquadro sarebbe in fondo alla pagina, dove non c'è
    // niente, e il foglio resterebbe bianco.
    let r = inchiostro(&byte, 0).expect("il foglio non è bianco");
    assert!(r[2] - r[0] > 0.8 * (595.28 - 16.0) * 40.0 / 50.0, "{r:?}");
}

#[test]
fn il_ritaglio_toglie_il_testo_fuori_dal_riquadro() {
    let p = Pdf::apri(pdf(&[a4(CONTENUTO)]), None).unwrap();
    assert!(testo(&p, 0).contains("Fuori dal riquadro"));
    let ritaglio = Lavoro::Ritaglio { pagine: vec![0], riquadro: ATTORNO, foglio: Foglio::A4 };
    let s = Pdf::apri(p.stampato(&ritaglio).unwrap(), None).unwrap();
    let t = testo(&s, 0);
    assert!(t.contains("Dentro"), "{t}");
    assert!(!t.contains("Fuori"), "il testo fuori dal riquadro è rimasto nel file: {t}");
    // Il documento aperto non cambia.
    assert!(testo(&p, 0).contains("Fuori dal riquadro"));
    assert!(!p.istantanea().modificato);
}

#[test]
fn il_ritaglio_resta_vettoriale() {
    let p = Pdf::apri(pdf(&[a4(CONTENUTO)]), None).unwrap();
    let ritaglio = Lavoro::Ritaglio { pagine: vec![0], riquadro: ATTORNO, foglio: Foglio::A3 };
    let byte = p.stampato(&ritaglio).unwrap();
    let dentro = String::from_utf8_lossy(&byte);
    assert!(!dentro.contains("/Image"), "nel ritaglio c'è un'immagine: il motore ha disegnato la pagina in pixel");
    let m = misure(&Pdf::apri(byte, None).unwrap())[0];
    assert!((m.larghezza - 841.89).abs() < 0.5 && (m.altezza - 1190.55).abs() < 0.5, "A3: {m:?}");
}

#[test]
fn un_riquadro_largo_va_su_un_foglio_orizzontale_e_l_etichetta_e_10x15() {
    let p = Pdf::apri(pdf(&[a4(CONTENUTO)]), None).unwrap();
    let largo = [40.0, 60.0, 400.0, 140.0];
    let s = Pdf::apri(p.stampato(&Lavoro::Ritaglio { pagine: vec![0], riquadro: largo, foglio: Foglio::A4 }).unwrap(), None).unwrap();
    let m = prima_misura(&s);
    assert!(m.larghezza > m.altezza, "{m:?}");
    let s = Pdf::apri(p.stampato(&Lavoro::Ritaglio { pagine: vec![0], riquadro: ATTORNO, foglio: Foglio::Etichetta }).unwrap(), None).unwrap();
    let m = prima_misura(&s);
    assert!((m.larghezza - 288.0).abs() < 0.5 && (m.altezza - 432.0).abs() < 0.5, "{m:?}");
}

fn prima_misura(p: &Pdf) -> Misura {
    misure(p)[0]
}

#[test]
fn tutte_le_pagine_col_ritaglio_danno_un_foglio_per_pagina() {
    let p = Pdf::apri(pdf(&[a4(CONTENUTO), a4(CONTENUTO), a4(CONTENUTO)]), None).unwrap();
    let ritaglio = Lavoro::Ritaglio { pagine: vec![0, 1, 2], riquadro: ATTORNO, foglio: Foglio::A5 };
    let s = Pdf::apri(p.stampato(&ritaglio).unwrap(), None).unwrap();
    assert_eq!(misure(&s).len(), 3);
    for i in 0..3 {
        assert!(!testo(&s, i).contains("Fuori"), "pagina {i}");
    }
}

#[test]
fn un_riquadro_vuoto_non_fa_niente() {
    let p = Pdf::apri(pdf(&[a4(CONTENUTO)]), None).unwrap();
    let vuoto = Lavoro::Ritaglio { pagine: vec![0], riquadro: [10.0, 10.0, 10.2, 10.2], foglio: Foglio::A4 };
    assert!(p.stampato(&vuoto).is_err());
}

// ---- Compito 3: il comando del thread del motore ----

type Esito = Result<usize, String>;

fn in_memoria(dove: &Arc<Mutex<Vec<u8>>>) -> Scrittura<Esito> {
    let dove = dove.clone();
    Box::new(move |byte: &Arc<Vec<u8>>| {
        *dove.lock().unwrap() = byte.to_vec();
        Ok(byte.len())
    })
}

#[test]
fn la_stampa_passa_dal_thread_del_motore_e_non_tocca_il_documento() {
    let mut m: Motore<Esito> = Motore::avvia(Pdf::apri(pdf(&[a4(CONTENUTO), a4(CONTENUTO)]), None).unwrap(), Arc::new(|| {})).unwrap();
    let dove = Arc::new(Mutex::new(Vec::new()));
    assert!(m.stampa(Lavoro::Stampa, in_memoria(&dove)));
    assert!(m.scrive());
    let fatti = m.aspetta(Duration::from_secs(30));
    assert!(matches!(&fatti[..], [f] if matches!(f.evento, Evento::Scritta { segnata: false, esito: Ok(_), .. })), "{}", fatti.len());
    assert!(!m.scrive() && !m.stato().modificato && !m.stato().annulla);
    let byte = dove.lock().unwrap().clone();
    assert_eq!(misure(&Pdf::apri(byte, None).unwrap()).len(), 2);
}

#[test]
fn una_stampa_vietata_torna_non_scritta() {
    let mut m: Motore<Esito> = Motore::avvia(Pdf::apri(senza_stampa(), None).unwrap(), Arc::new(|| {})).unwrap();
    let dove = Arc::new(Mutex::new(Vec::new()));
    assert!(m.stampa(Lavoro::Stampa, in_memoria(&dove)));
    let fatti = m.aspetta(Duration::from_secs(30));
    assert!(matches!(&fatti[..], [f] if matches!(f.evento, Evento::NonScritta { errore: "permessi del PDF" })));
    assert!(dove.lock().unwrap().is_empty());
}

// ---- Compito 4: il riquadro della parte stampata ----

#[test]
fn una_pagina_bianca_non_ha_riquadro() {
    assert_eq!(inchiostro(&pdf(&[Pagina::bianca(595.0, 842.0)]), 0), None);
}

#[test]
fn il_riquadro_inchiostrato_abbraccia_il_quadrato() {
    let r = inchiostro(&pdf(&[a4("0 g 60 722 40 40 re f")]), 0).expect("c'è il quadrato");
    let atteso = [60.0 - 1.5, 80.0 - 1.5, 100.0 + 1.5, 120.0 + 1.5];
    for (a, b) in r.iter().zip(atteso) {
        assert!((a - b).abs() < 3.0, "{r:?} contro {atteso:?}");
    }
}

// ---- Correzioni dopo il controllo di Neon (9/12/2026) ----

/// Un PDF «ritagliato» da un'altra app: la pagina vera è A4, quella visibile (CropBox) finisce a
/// 780 pt, e sopra c'è una scritta che non si vede. Il quadrato e «Dentro» stanno in alto.
fn ritagliato_da_altri() -> Vec<u8> {
    let contenuto = "0 g 60 722 40 40 re f BT /F1 8 Tf 62 740 Td (Dentro) Tj ET BT /F1 10 Tf 60 805 Td (Oltre il bordo) Tj ET";
    let mut s = pdfcraft_engine::Session::new();
    let id = s.open("prova.pdf", None, Arc::new(pdf(&[a4(contenuto)])), None).expect("si apre");
    let edit = pdfcraft_engine::Edit::SetPageBox {
        pages: vec![0],
        which: pdfcraft_engine::PageBox::Crop,
        spec: pdfcraft_engine::BoxSpec::Rect([0.0, 0.0, 595.0, 780.0]),
    };
    s.apply(id, edit).expect("il motore mette il CropBox");
    s.save_bytes(id).expect("si salva").to_vec()
}

#[test]
fn il_ritaglio_toglie_anche_il_testo_oltre_il_bordo_visibile() {
    let p = Pdf::apri(ritagliato_da_altri(), None).unwrap();
    assert!((misure(&p)[0].altezza - 780.0).abs() < 0.5, "il CropBox non c'è: {:?}", misure(&p));
    // Il quadrato, nella pagina visibile alta 780: dall'alto 18-58.
    let ritaglio = Lavoro::Ritaglio { pagine: vec![0], riquadro: [55.0, 13.0, 105.0, 63.0], foglio: Foglio::A4 };
    let s = Pdf::apri(p.stampato(&ritaglio).unwrap(), None).unwrap();
    let t = testo(&s, 0);
    assert!(t.contains("Dentro"), "{t}");
    assert!(!t.contains("Oltre"), "il testo oltre il bordo visibile è rimasto nel file: {t}");
    let tutto = p.stampato(&Lavoro::Ritaglio { pagine: vec![0], riquadro: [0.0, 0.0, 595.0, 780.0], foglio: Foglio::A4 }).unwrap();
    let t = testo(&Pdf::apri(tutto, None).unwrap(), 0);
    assert!(!t.contains("Oltre"), "col riquadro a tutta pagina il testo oltre il bordo è rimasto: {t}");
}

#[test]
fn un_pdf_che_vieta_le_modifiche_si_stampa_ma_non_si_ritaglia() {
    let mut s = pdfcraft_engine::Session::new();
    let id = s.open("prova.pdf", None, Arc::new(pdf(&[a4(CONTENUTO)])), None).expect("si apre");
    let protezione = pdfcraft_engine::Protection {
        permissions_password: Some("proprietario".into()),
        changes: pdfcraft_engine::Changes::None,
        ..Default::default()
    };
    s.apply(id, pdfcraft_engine::Edit::Protect(protezione)).expect("il motore lo protegge");
    let p = Pdf::apri(s.save_bytes(id).expect("si salva").to_vec(), None).unwrap();
    assert!(p.stampato(&Lavoro::Stampa).is_ok());
    // Anche col riquadro a tutta pagina, dove non ci sarebbe niente da oscurare.
    let tutto = Lavoro::Ritaglio { pagine: vec![0], riquadro: [0.0, 0.0, 595.0, 842.0], foglio: Foglio::A4 };
    let e = p.stampato(&tutto).expect_err("il ritaglio di un PDF che vieta le modifiche");
    assert_eq!(tascabile_pdf::motore::genere_dell_errore(&e), "permessi del PDF", "{e:?}");
}

#[test]
fn oltre_il_tetto_di_pagine_il_ritaglio_di_tutte_non_si_fa() {
    use tascabile_pdf::stampa::MASSIMO_PAGINE_RITAGLIO;
    let n = MASSIMO_PAGINE_RITAGLIO + 1;
    let p = Pdf::apri(pdf(&vec![Pagina::bianca(300.0, 300.0); n]), None).unwrap();
    let tutte = Lavoro::Ritaglio { pagine: (0..n).collect(), riquadro: [10.0, 10.0, 200.0, 200.0], foglio: Foglio::A5 };
    assert!(p.stampato(&tutte).is_err());
    let al_tetto =
        Lavoro::Ritaglio { pagine: (0..MASSIMO_PAGINE_RITAGLIO.min(3)).collect(), riquadro: [10.0, 10.0, 200.0, 200.0], foglio: Foglio::A5 };
    assert!(p.stampato(&al_tetto).is_ok());
}

#[test]
fn una_pagina_enorme_non_fa_un_disegno_enorme() {
    // 14.400 pt per lato, il massimo del motore: il riquadro si cerca su un disegno di 1000 px.
    let r = inchiostro(&pdf(&[Pagina { larghezza: 14_400.0, altezza: 14_400.0, rotazione: 0, contenuto: "0 g 1000 1000 4000 4000 re f" }]), 0);
    let r = r.expect("c'è il quadrato");
    assert!((r[0] - 1000.0).abs() < 40.0 && (r[3] - 13_400.0).abs() < 40.0, "{r:?}");
}
