//! Stampa e «Ritaglia e ingrandisci» (0.10.2, progetto del 9/12/2026): le impostazioni per la
//! stampa del motore (`pdfcraft_print`, che il motore riesporta come `pdfcraft_engine::print`).
//!
//! La stampa del motore fa un PDF nuovo «pronto da stampare»: ogni pagina diventa un Form XObject
//! messo sul foglio con una matrice e un ritaglio, quindi resta vettoriale. `Layout::Label` taglia
//! ogni pagina al suo riquadro (`Settings::crops`), la gira dritta se serve e la adatta al foglio con
//! 8 pt di margine: è il ritaglio che si ingrandisce.
//!
//! Due spazi diversi per i riquadri. Lo schermo e Oscura lavorano in pt della pagina come si vede,
//! dall'angolo in alto a sinistra con l'asse verticale che SCENDE. Il motore vuole i riquadri nello
//! «spazio della pagina come si vede» con l'asse che SALE (`view_matrix_for` del modello di PDFCraft;
//! lo dice anche la sua interfaccia, `print_ui.rs`: «Image rows run down from the top; display space
//! runs up»). [`crop_del_riquadro`] passa dall'uno all'altro.

use std::sync::Arc;

use pdfcraft_engine::EditError;
use pdfcraft_engine::print::{self, Content, Crop, Layout, Orientation, Settings, SizeMode};
use pdfcraft_render::{PageRenderer, RenderConfig, RenderRequest, RequestKind};

use crate::apertura::{Misura, Pdf};
use crate::modifica::Modifica;

/// I fogli del ritaglio (scelta dell'autore del 9/12: A4, A3, A5 e il 10×15 cm delle stampanti
/// termiche per le spedizioni).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Foglio {
    #[default]
    A4,
    A3,
    A5,
    /// 10×15 cm (4×6 pollici), l'etichetta di spedizione.
    Etichetta,
}

impl Foglio {
    pub const TUTTI: [Foglio; 4] = [Foglio::A4, Foglio::A3, Foglio::A5, Foglio::Etichetta];

    /// Larghezza e altezza in pt, in verticale, dalla tabella dei fogli del motore.
    pub fn misura(self) -> (f64, f64) {
        let nome = match self {
            Foglio::A4 => "A4",
            Foglio::A3 => "A3",
            Foglio::A5 => "A5",
            Foglio::Etichetta => return print::PAPERS[print::LABEL_PAPER].1,
        };
        print::PAPERS.iter().find(|(n, _)| *n == nome).map_or(A4, |(_, m)| *m)
    }

    /// Il nome sul pulsante e nel nome del file (uguale in tutte le lingue).
    pub fn nome(self) -> &'static str {
        match self {
            Foglio::A4 => "A4",
            Foglio::A3 => "A3",
            Foglio::A5 => "A5",
            Foglio::Etichetta => "10×15 cm",
        }
    }
}

/// «Tutte le pagine» del ritaglio si fa fino a tante pagine: oltre, una copia del documento, un
/// oscuramento per pagina e il PDF nuovo terrebbero fermo il motore a lungo (controllo di Neon del
/// 9/12, punto 4).
pub const MASSIMO_PAGINE_RITAGLIO: usize = 200;

/// L'A4 in pt, il foglio di ripiego.
const A4: (f64, f64) = (595.28, 841.89);

/// Il lato più piccolo di un foglio per la stampa del motore (un pollice): sotto, rifiuta.
const LATO_MINIMO: f64 = 72.0;

/// Mezzo punto di tolleranza, come `print::matching_paper`: le misure in millimetri arrotondate.
const TOLLERANZA: f64 = 0.5;

/// Che cosa si chiede alla stampa del motore.
#[derive(Debug, Clone, PartialEq)]
pub enum Lavoro {
    /// Tutto il documento com'è, coi commenti stampabili, per la stampa di sistema.
    Stampa,
    /// Il `riquadro` (pt della pagina come si vede, asse verticale che scende) di ognuna delle
    /// `pagine`, ingrandito sul `foglio`: un foglio per pagina.
    Ritaglio { pagine: Vec<usize>, riquadro: [f32; 4], foglio: Foglio },
}

/// Il riquadro dello schermo (pt della pagina come si vede, asse che scende) nello spazio del
/// motore (stessi pt, asse che sale), tenuto dentro la pagina. None se non resta un riquadro di
/// almeno un punto per lato o se un numero non è finito.
pub fn crop_del_riquadro(r: [f32; 4], misura: Misura) -> Option<[f64; 4]> {
    if !r.iter().all(|v| v.is_finite()) {
        return None;
    }
    let (w, h) = (f64::from(misura.larghezza), f64::from(misura.altezza));
    let [a, b, c, d] = r.map(f64::from);
    let (x0, x1) = (a.min(c).clamp(0.0, w), a.max(c).clamp(0.0, w));
    let (y0, y1) = (b.min(d).clamp(0.0, h), b.max(d).clamp(0.0, h));
    (x1 - x0 >= 1.0 && y1 - y0 >= 1.0).then_some([x0, h - y1, x1, h - y0])
}

/// Di quanti pt le fasce da oscurare vanno oltre il bordo visibile della pagina: più della pagina
/// più grande del motore (14.400 pt).
pub const OLTRE: f32 = 100_000.0;

/// Le fasce fuori dal riquadro `r` (pt come si vede, asse che scende): sopra e sotto a tutta
/// larghezza, a sinistra e a destra alte quanto il riquadro, e tutte ben oltre il bordo visibile
/// della pagina. Il bordo visibile è il CropBox: un PDF «ritagliato» da un'altra app può avere ancora
/// del testo fra il CropBox e la pagina vera (MediaBox), e la stampa del motore lo porterebbe nel
/// ritaglio, nascosto ma copiabile (controllo di Neon del 9/12, punto 2). Sempre quattro fasce.
pub fn fuori_dal_riquadro(r: [f32; 4], misura: Misura) -> Vec<[f32; 4]> {
    let Some(c) = crop_del_riquadro(r, misura) else { return Vec::new() };
    let (w, h, m) = (misura.larghezza, misura.altezza, OLTRE);
    // Di nuovo con l'asse che scende.
    let (x0, x1) = (c[0] as f32, c[2] as f32);
    let (y0, y1) = (h - c[3] as f32, h - c[1] as f32);
    vec![[-m, -m, w + m, y0], [-m, y1, w + m, h + m], [-m, y0, x0, y1], [x1, y0, w + m, y1]]
}

/// Il verso del foglio per un riquadro (`crop`, spazio del motore): come lo si legge. Se il testo
/// del riquadro sale dal basso in alto, larghezza e altezza si scambiano; poi largo = orizzontale.
/// Così il motore non gira niente, oppure (testo che sale) gira di un quarto e la scritta viene
/// dritta (`Layout::Label`: forme diverse fra riquadro e foglio, `text_up` = tre quarti).
pub fn orientamento(crop: [f64; 4], testo_che_sale: bool) -> Orientation {
    let (w, h) = (crop[2] - crop[0], crop[3] - crop[1]);
    let (w, h) = if testo_che_sale { (h, w) } else { (w, h) };
    if w > h { Orientation::Landscape } else { Orientation::Portrait }
}

/// Le impostazioni della stampa del motore per `lavoro`, con le misure delle pagine e, per il
/// ritaglio, per ogni pagina se il suo testo sale (`Engine::print_text_up`; mancante = no).
/// None se non resta niente da stampare (nessuna pagina, riquadro vuoto).
pub fn impostazioni(lavoro: &Lavoro, misure: &[Misura], testo_che_sale: &[bool]) -> Option<Settings> {
    if misure.is_empty() {
        return None;
    }
    match lavoro {
        Lavoro::Stampa => Some(stampa_intera(misure)),
        Lavoro::Ritaglio { pagine, riquadro, foglio } => {
            let pagine: Vec<usize> = pagine.iter().copied().filter(|p| *p < misure.len()).collect();
            let sale = |p: usize| testo_che_sale.get(p).copied().unwrap_or(false);
            let mut crops = vec![None; misure.len()];
            for &p in &pagine {
                crops[p] = Some(Crop { rect: crop_del_riquadro(*riquadro, misure[p])?, text_up: sale(p) });
            }
            let primo = crops[*pagine.first()?]?;
            Some(Settings {
                pages: pagine,
                paper: foglio.misura(),
                orientation: orientamento(primo.rect, primo.text_up),
                layout: Layout::Label { flip: false },
                content: Content::DocumentAndMarkups,
                crops,
                raster: None,
            })
        }
    }
}

/// Tutto il documento: il foglio è quello della prima pagina (un foglio noto se lo è), e ogni
/// pagina ci va a misura vera, girata se è orizzontale; la stampa di sistema poi la adatta alla
/// carta della stampante. «Fit» del motore lascerebbe sempre 18 pt di margine e rimpicciolirebbe
/// del 6% anche un A4 su A4: si usa solo se una pagina non sta nel foglio della prima.
fn stampa_intera(misure: &[Misura]) -> Settings {
    let lati = |m: &Misura| {
        let (a, b) = (f64::from(m.larghezza), f64::from(m.altezza));
        (a.min(b), a.max(b))
    };
    let (corto, lungo) = lati(&misure[0]);
    let foglio = match print::matching_paper((corto, lungo)) {
        Some(i) => print::PAPERS[i].1,
        None if corto.is_finite() && corto >= LATO_MINIMO && lungo.is_finite() => (corto, lungo),
        None => A4,
    };
    let stanno = misure.iter().map(lati).all(|(c, l)| c <= foglio.0 + TOLLERANZA && l <= foglio.1 + TOLLERANZA);
    Settings {
        pages: (0..misure.len()).collect(),
        paper: foglio,
        orientation: Orientation::Auto,
        layout: Layout::Size(if stanno { SizeMode::Actual } else { SizeMode::Fit }),
        content: Content::DocumentAndMarkups,
        crops: Vec::new(),
        raster: None,
    }
}

impl Pdf {
    /// Il PDF «pronto da stampare» per `lavoro`, dal documento com'è adesso (modifiche non salvate
    /// comprese), senza toccarlo. Gli errori del motore escono come sono: il permesso di stampa
    /// negato è `NotPermitted` (genere «permessi del PDF»).
    ///
    /// Il ritaglio si fa su una copia: prima si tolgono davvero le fasce fuori dal riquadro (lo
    /// stesso oscuramento di Oscura), poi la stampa del motore taglia e ingrandisce. Senza il primo
    /// passo il resto della pagina resterebbe nel file, nascosto dal ritaglio ma copiabile.
    pub fn stampato(&self, lavoro: &Lavoro) -> Result<Vec<u8>, EditError> {
        let vuoto = || EditError::Print("niente da stampare".into());
        match lavoro {
            Lavoro::Stampa => {
                let impostazioni = impostazioni(lavoro, &self.misure(), &[]).ok_or_else(vuoto)?;
                self.sessione.print_pdf(self.id, &impostazioni)
            }
            Lavoro::Ritaglio { pagine, riquadro, .. } => {
                // Prima del lavoro sulla copia. Una stampa vietata non va oltre; il ritaglio è anche
                // una modifica (si oscura il resto), quindi serve anche quel permesso, anche quando
                // il riquadro è tutta la pagina (controllo di Neon del 9/12, punto 8).
                if !self.documento().allows_printing() {
                    return Err(EditError::NotPermitted("printing"));
                }
                if !self.documento().allows_modification() {
                    return Err(EditError::NotPermitted("modifying"));
                }
                if pagine.len() > MASSIMO_PAGINE_RITAGLIO {
                    return Err(EditError::Print("troppe pagine per il ritaglio".into()));
                }
                let misure = self.misure();
                impostazioni(lavoro, &misure, &[]).ok_or_else(vuoto)?;
                let byte = self.sessione.save_bytes(self.id)?;
                let password = self.documento().password.clone();
                let mut copia = Pdf::apri_condiviso(byte, password.as_deref()).map_err(|_| EditError::Reopen("la copia non si riapre".into()))?;
                let geometrie = copia.documento().info.pages.clone();
                for &p in pagine.iter().filter(|p| **p < misure.len()) {
                    let Some(info) = geometrie.get(p) else { continue };
                    if let Some(m) = Modifica::oscura(p, info, &fuori_dal_riquadro(*riquadro, misure[p])) {
                        copia.sessione.apply(copia.id, m.edit)?;
                    }
                }
                let sale = copia.sessione.print_text_up(copia.id, pagine);
                let impostazioni = impostazioni(lavoro, &copia.misure(), &sale).ok_or_else(vuoto)?;
                copia.sessione.print_pdf(copia.id, &impostazioni)
            }
        }
    }
}

/// Il lato lungo, in pixel, della pagina disegnata per trovarne la parte stampata (come
/// l'interfaccia di PDFCraft per le etichette, `read_label_crops`).
const LATO_INCHIOSTRO: f32 = 1000.0;
/// Un pixel è inchiostro se copre (alfa almeno metà) e un suo colore è sotto questo.
const CHIARO: u8 = 235;
/// Il margine attorno alla parte stampata, in pt: mezzo millimetro.
const MARGINE_INCHIOSTRO: f32 = 1.5;

/// Il riquadro della parte stampata della pagina `pagina` (pt della pagina come si vede, asse che
/// scende), con [`MARGINE_INCHIOSTRO`] attorno e tenuto nella pagina: il riquadro di partenza di
/// «Ritaglia e ingrandisci». None per una pagina bianca o che non si disegna. Lavoro di qualche
/// decina di millisecondi: fuori dal thread dello schermo.
pub fn riquadro_inchiostrato(display: Arc<Vec<u8>>, configurazione: RenderConfig, pagina: usize, misura: Misura) -> Option<[f32; 4]> {
    let (w, h) = (misura.larghezza, misura.altezza);
    if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()) {
        return None;
    }
    let mut motore = PageRenderer::new(display, configurazione);
    if pagina >= motore.page_count() {
        return None;
    }
    // Niente minimo: con una pagina enorme il disegno resta di LATO_INCHIOSTRO px (controllo di
    // Neon del 9/12, punto 3).
    let scala = (LATO_INCHIOSTRO / w.max(h)).min(4.0);
    if !(scala.is_finite() && scala > 0.0) {
        return None;
    }
    let r = motore.render(RenderRequest { page: pagina, kind: RequestKind::Pixels, tile: None, scale: scala, tag: 0, preview: false });
    let immagine = crate::disegno::immagine(r).ok()?;
    let [larghezza, altezza] = immagine.size;
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for (i, c) in immagine.pixels.iter().enumerate() {
        let [rosso, verde, blu, alfa] = c.to_array();
        if alfa >= 128 && rosso.min(verde).min(blu) < CHIARO {
            let (x, y) = (i % larghezza, i / larghezza);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
        }
    }
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let (sx, sy) = (w / larghezza as f32, h / altezza as f32);
    let m = MARGINE_INCHIOSTRO;
    Some([(x0 as f32 * sx - m).max(0.0), (y0 as f32 * sy - m).max(0.0), (x1 as f32 * sx + m).min(w), (y1 as f32 * sy + m).min(h)])
}

#[cfg(test)]
mod test {
    use super::*;

    fn misura(larghezza: f32, altezza: f32) -> Misura {
        Misura { larghezza, altezza }
    }

    fn vicini(a: [f64; 4], b: [f64; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
    }

    #[test]
    fn il_riquadro_si_capovolge_in_verticale() {
        let c = crop_del_riquadro([100.0, 50.0, 300.0, 150.0], misura(600.0, 800.0)).unwrap();
        assert!(vicini(c, [100.0, 650.0, 300.0, 750.0]), "{c:?}");
        // Gli angoli scambiati danno lo stesso riquadro.
        assert_eq!(crop_del_riquadro([300.0, 150.0, 100.0, 50.0], misura(600.0, 800.0)), Some(c));
    }

    #[test]
    fn il_riquadro_resta_dentro_la_pagina_e_un_riquadro_vuoto_non_vale() {
        let c = crop_del_riquadro([-20.0, -20.0, 900.0, 900.0], misura(600.0, 800.0)).unwrap();
        assert!(vicini(c, [0.0, 0.0, 600.0, 800.0]), "{c:?}");
        assert_eq!(crop_del_riquadro([10.0, 10.0, 10.5, 300.0], misura(600.0, 800.0)), None);
        assert_eq!(crop_del_riquadro([f32::NAN, 10.0, 100.0, 300.0], misura(600.0, 800.0)), None);
        assert_eq!(crop_del_riquadro([700.0, 10.0, 900.0, 300.0], misura(600.0, 800.0)), None);
    }

    #[test]
    fn le_fasce_fuori_dal_riquadro_vanno_oltre_il_bordo_della_pagina() {
        let m = misura(600.0, 800.0);
        let o = OLTRE;
        let fasce = fuori_dal_riquadro([100.0, 50.0, 300.0, 150.0], m);
        assert_eq!(
            fasce,
            vec![[-o, -o, 600.0 + o, 50.0], [-o, 150.0, 600.0 + o, 800.0 + o], [-o, 50.0, 100.0, 150.0], [300.0, 50.0, 600.0 + o, 150.0]]
        );
        // Anche col riquadro grande quanto la pagina visibile restano quattro fasce, tutte fuori.
        let tutta = fuori_dal_riquadro([0.0, 0.0, 600.0, 800.0], m);
        assert_eq!(tutta.len(), 4);
        assert!(tutta.iter().all(|f| f[3] <= 0.0 || f[1] >= 800.0 || f[2] <= 0.0 || f[0] >= 600.0), "{tutta:?}");
        assert!(fuori_dal_riquadro([10.0, 10.0, 10.5, 300.0], m).is_empty());
    }

    #[test]
    fn l_orientamento_segue_il_riquadro_come_si_legge() {
        assert_eq!(orientamento([0.0, 0.0, 300.0, 100.0], false), Orientation::Landscape);
        assert_eq!(orientamento([0.0, 0.0, 100.0, 300.0], false), Orientation::Portrait);
        assert_eq!(orientamento([0.0, 0.0, 300.0, 100.0], true), Orientation::Portrait);
        assert_eq!(orientamento([0.0, 0.0, 100.0, 100.0], false), Orientation::Portrait);
    }

    #[test]
    fn i_fogli_hanno_le_misure_del_motore() {
        assert_eq!(Foglio::A4.misura(), (595.28, 841.89));
        assert_eq!(Foglio::A3.misura(), (841.89, 1190.55));
        assert_eq!(Foglio::A5.misura(), (419.53, 595.28));
        assert_eq!(Foglio::Etichetta.misura(), (288.0, 432.0));
        assert_eq!(Foglio::default(), Foglio::A4);
    }

    #[test]
    fn la_stampa_tiene_la_misura_vera_se_le_pagine_stanno_nel_foglio_della_prima() {
        let s = impostazioni(&Lavoro::Stampa, &[misura(595.0, 842.0), misura(842.0, 595.0)], &[]).unwrap();
        assert_eq!(s.pages, vec![0, 1]);
        assert_eq!(s.paper, Foglio::A4.misura());
        assert_eq!(s.orientation, Orientation::Auto);
        assert_eq!(s.layout, Layout::Size(SizeMode::Actual));
        assert_eq!(s.content, Content::DocumentAndMarkups);
        assert!(s.crops.is_empty() && s.raster.is_none());
    }

    #[test]
    fn la_stampa_adatta_le_pagine_che_non_stanno_nel_foglio_della_prima() {
        let s = impostazioni(&Lavoro::Stampa, &[misura(595.0, 842.0), misura(842.0, 1191.0)], &[]).unwrap();
        assert_eq!(s.paper, Foglio::A4.misura());
        assert_eq!(s.layout, Layout::Size(SizeMode::Fit));
    }

    #[test]
    fn una_prima_pagina_fuori_misura_fa_il_suo_foglio_e_una_minuscola_va_su_a4() {
        let s = impostazioni(&Lavoro::Stampa, &[misura(600.0, 200.0)], &[]).unwrap();
        assert_eq!(s.paper, (200.0, 600.0));
        assert_eq!(s.layout, Layout::Size(SizeMode::Actual));
        let s = impostazioni(&Lavoro::Stampa, &[misura(30.0, 40.0)], &[]).unwrap();
        assert_eq!(s.paper, Foglio::A4.misura());
        assert!(impostazioni(&Lavoro::Stampa, &[], &[]).is_none());
    }

    #[test]
    fn il_ritaglio_ha_un_crop_per_ogni_pagina_scelta() {
        let m = [misura(600.0, 800.0); 3];
        let lavoro = Lavoro::Ritaglio { pagine: vec![1], riquadro: [100.0, 50.0, 300.0, 150.0], foglio: Foglio::A5 };
        let s = impostazioni(&lavoro, &m, &[false, false, false]).unwrap();
        assert_eq!(s.pages, vec![1]);
        assert_eq!(s.paper, Foglio::A5.misura());
        assert_eq!(s.layout, Layout::Label { flip: false });
        assert_eq!(s.orientation, Orientation::Landscape);
        assert_eq!(s.crops.len(), 3);
        assert!(s.crops[0].is_none() && s.crops[2].is_none());
        let c = s.crops[1].unwrap();
        assert!(vicini(c.rect, [100.0, 650.0, 300.0, 750.0]) && !c.text_up);
    }

    #[test]
    fn il_ritaglio_col_testo_che_sale_gira_il_foglio_e_tutte_le_pagine_hanno_il_crop() {
        let m = [misura(600.0, 800.0); 2];
        let lavoro = Lavoro::Ritaglio { pagine: vec![0, 1, 7], riquadro: [100.0, 50.0, 300.0, 150.0], foglio: Foglio::A4 };
        let s = impostazioni(&lavoro, &m, &[true]).unwrap();
        assert_eq!(s.pages, vec![0, 1], "la pagina 7 non c'è");
        assert_eq!(s.orientation, Orientation::Portrait);
        assert!(s.crops[0].unwrap().text_up && !s.crops[1].unwrap().text_up);
    }

    #[test]
    fn un_ritaglio_vuoto_o_senza_pagine_non_si_fa() {
        let m = [misura(600.0, 800.0)];
        let vuoto = Lavoro::Ritaglio { pagine: vec![0], riquadro: [10.0, 10.0, 10.5, 300.0], foglio: Foglio::A4 };
        assert!(impostazioni(&vuoto, &m, &[]).is_none());
        let niente = Lavoro::Ritaglio { pagine: vec![3], riquadro: [10.0, 10.0, 100.0, 300.0], foglio: Foglio::A4 };
        assert!(impostazioni(&niente, &m, &[]).is_none());
    }
}
