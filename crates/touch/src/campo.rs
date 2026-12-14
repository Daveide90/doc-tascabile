//! Il campo di testo con la tastiera vera: quando ha il fuoco riceve lui gli stati della
//! tastiera al posto del documento. Chi lo usa (l'app) tiene il fuoco e smista gli stati.
//!
//! Dalla 0.12.0 il testo del campo si tocca (segnalazione del 13/12: in «Rinomina» il testo «non
//! si evidenzia» e non si copia): un tocco mette il cursore dove tocca il dito; un doppio tocco o
//! una pressione lunga scelgono la parola e aprono la barretta di Taglia, Copia, Incolla e Tutto
//! (quella dell'Editor), con le due maniglie per allargare la selezione. Il disegno non cambia il
//! campo: lascia un gesto ([`GestoCampo`]) nella memoria di egui, e chi tiene il fuoco (l'app) lo
//! prende con [`prendi_gesto_del_campo`], lo applica ([`CampoTesto::applica`]) e dà lo stato nuovo
//! alla tastiera, come fa per quelli che arrivano da lei.

use std::sync::atomic::{AtomicU64, Ordering};

use egui::text::CCursor;
use egui::{Color32, Context, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::barre::BarraContesto;
use crate::icone;
use crate::maniglie::{Bordo, Maniglia, Maniglie, Trascinamento};
use crate::pulsanti::PulsanteIcona;
use crate::tema::{self, Carattere};

/// Un gesto del dito sul testo di un campo, o una voce della sua barretta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestoCampo {
    /// Un tocco: il cursore va al byte del testo.
    Cursore(usize),
    /// Un doppio tocco o una pressione lunga: la parola a quel byte, e la barretta.
    Parola(usize),
    /// Una maniglia trascinata: quel capo della selezione va al byte.
    Capo {
        inizio: bool,
        a: usize,
    },
    Taglia,
    Copia,
    Incolla,
    SelezionaTutto,
}

/// Un gesto, e il campo su cui è stato fatto ([`CampoTesto::id`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RichiestaCampo {
    pub campo: u64,
    pub gesto: GestoCampo,
}

/// Che cosa ha fatto un gesto applicato al campo ([`CampoTesto::applica`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applicato {
    /// Lo stato nuovo da dare alla tastiera, se il testo o la selezione sono cambiati e il campo
    /// ha il fuoco.
    pub stato: Option<StatoCampo>,
    /// Il testo da mettere negli appunti (Taglia, Copia). Mai da un campo segreto.
    pub copiato: Option<String>,
    /// Il testo del campo è cambiato (Taglia, Incolla).
    pub cambiato: bool,
}

/// Dove sta, nella memoria di egui, il gesto dell'ultimo disegno.
const GESTO: &str = "gesto_del_campo_di_testo";

/// Le lettere che un «Incolla» mette al più in un campo: un nome, una parola da cercare, una
/// password; non un documento.
const INCOLLA_AL_MASSIMO: usize = 4096;

/// Le voci della barretta: le stesse parole di quella dell'Editor.
pub const TAGLIA: &str = "Taglia";
pub const COPIA: &str = "Copia";
pub const INCOLLA: &str = "Incolla";
pub const TUTTO: &str = "Tutto";

/// Il numero del prossimo campo.
static PROSSIMO_CAMPO: AtomicU64 = AtomicU64::new(1);

fn chiedi(ctx: &Context, campo: u64, gesto: GestoCampo) {
    ctx.data_mut(|d| d.insert_temp(Id::new(GESTO), RichiestaCampo { campo, gesto }));
    ctx.request_repaint();
}

/// Il gesto fatto su un campo nell'ultimo disegno, se c'è: lo prende chi tiene il fuoco, una
/// volta sola, e lo applica al campo che ha quel numero.
pub fn prendi_gesto_del_campo(ctx: &Context) -> Option<RichiestaCampo> {
    let id = Id::new(GESTO);
    ctx.data_mut(|d| {
        let richiesta = d.get_temp::<RichiestaCampo>(id);
        d.remove::<RichiestaCampo>(id);
        richiesta
    })
}

/// Testo e selezione da dare alla tastiera, con la selezione in unità UTF-16 come la vuole
/// Android, e la versione dello stato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatoCampo {
    pub testo: String,
    pub sel: (i32, i32),
    pub versione: i64,
}

/// Com'è andato uno stato della tastiera dato al campo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ricevuto {
    /// Il testo del campo è cambiato.
    pub cambiato: bool,
    /// La tastiera ha mandato un a capo (il tasto Invio): il campo non lo tiene, chi lo usa ne fa
    /// la sua azione (Trova: il risultato dopo).
    pub invio: bool,
    /// Lo stato da rimandare alla tastiera, quando il campo non ha tenuto tutto quello che ha
    /// mandato (l'a capo).
    pub stato: Option<StatoCampo>,
    /// Lo stato è stato scartato: senza fuoco, o costruito su un testo più vecchio.
    pub scartato: bool,
}

/// Un campo di testo di una riga (Trova, il nome di un file, la password di un PDF).
pub struct CampoTesto {
    testo: String,
    /// La selezione in byte del testo.
    sel: (usize, usize),
    /// La versione dell'ultimo stato dato alla tastiera.
    versione: i64,
    fuoco: bool,
    /// Tiene solo le cifre (il numero di una pagina).
    cifre: bool,
    /// Una password: sullo schermo punti al posto delle lettere (salvo chiedere di vederla), e il
    /// testo mai nell'accessibilità né in `{:?}`.
    segreto: bool,
    /// Gli a capo restano nel testo e non sono Invio (un campo a più righe di un modulo, una
    /// nota): si conferma con «Fatto».
    a_piu_righe: bool,
    /// Il numero del campo, diverso per ognuno: dice di chi è un gesto del dito ([`RichiestaCampo`]).
    id: u64,
    /// La barretta di Taglia, Copia e Incolla è aperta, con le maniglie della selezione.
    barra: bool,
}

impl Default for CampoTesto {
    fn default() -> Self {
        Self::fatto(false, false, false)
    }
}

/// Senza il testo, che può essere una password o una parola cercata.
impl std::fmt::Debug for CampoTesto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CampoTesto")
            .field("caratteri", &self.testo.chars().count())
            .field("versione", &self.versione)
            .field("fuoco", &self.fuoco)
            .field("cifre", &self.cifre)
            .field("segreto", &self.segreto)
            .finish()
    }
}

/// Un campo segreto che se ne va azzera i byte del suo testo (revisione del 12/12, B3).
impl Drop for CampoTesto {
    fn drop(&mut self) {
        if self.segreto {
            azzera(&mut self.testo);
        }
    }
}

/// Il punto che prende il posto di ogni lettera di una password.
pub const PUNTO_SEGRETO: char = '\u{2022}';

fn utf16_a_byte(s: &str, u: usize) -> usize {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        if n >= u {
            return i;
        }
        n += c.len_utf16();
    }
    s.len()
}

fn byte_a_utf16(s: &str, b: usize) -> usize {
    s.get(..b.min(s.len())).map_or(0, |p| p.encode_utf16().count())
}

impl CampoTesto {
    pub fn new() -> Self {
        Self::default()
    }

    /// Un campo per un numero: tiene solo le cifre da 0 a 9 e rimanda alla tastiera il testo
    /// senza il resto.
    pub fn solo_cifre() -> Self {
        Self::fatto(true, false, false)
    }

    /// Un campo per una password: vedi [`CampoTesto::mostra_segreto`]. Il testo che lascia
    /// (svuotato, sostituito da un altro stato della tastiera, o col campo che se ne va) ha i byte
    /// azzerati (revisione del 12/12, B3).
    pub fn segreto() -> Self {
        Self::fatto(false, true, false)
    }

    /// Un campo a più righe: vedi [`CampoTesto::ricevi`].
    pub fn a_piu_righe() -> Self {
        Self::fatto(false, false, true)
    }

    /// Un campo vuoto, senza fuoco, di questo genere. Coi campi scritti uno per uno: con `Drop`
    /// (l'azzeramento dei campi segreti) `..Self::default()` non si può più usare.
    fn fatto(cifre: bool, segreto: bool, a_piu_righe: bool) -> Self {
        let id = PROSSIMO_CAMPO.fetch_add(1, Ordering::Relaxed);
        Self { testo: String::new(), sel: (0, 0), versione: 0, fuoco: false, cifre, segreto, a_piu_righe, id, barra: false }
    }

    /// Lo stesso campo con dentro `testo`, tutto scelto: un nome da cambiare (il foglio di
    /// «Rinomina»). Scrivere lo sostituisce, un tocco mette il cursore e toglie la selezione.
    pub fn con_testo_scelto(mut self, testo: &str) -> Self {
        self.testo = testo.to_string();
        self.sel = (0, self.testo.len());
        self
    }

    /// Il numero del campo: quello dei gesti fatti su di lui ([`RichiestaCampo::campo`]).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// La barretta di Taglia, Copia e Incolla è aperta.
    pub fn barra_aperta(&self) -> bool {
        self.barra
    }

    /// Lo stesso campo con dentro `testo` e il cursore in fondo: un valore da cambiare (il campo
    /// di un modulo PDF già compilato).
    pub fn con_testo(mut self, testo: &str) -> Self {
        self.testo = testo.to_string();
        self.sel = (self.testo.len(), self.testo.len());
        self
    }

    /// Il campo tiene una password.
    pub fn e_segreto(&self) -> bool {
        self.segreto
    }

    pub fn testo(&self) -> &str {
        &self.testo
    }

    pub fn ha_il_fuoco(&self) -> bool {
        self.fuoco
    }

    /// La versione dell'ultimo stato dato alla tastiera: il documento, quando riprende il fuoco,
    /// deve partire da qui, così uno stato del campo in ritardo non entra nel documento.
    pub fn versione(&self) -> i64 {
        self.versione
    }

    /// Il campo prende il fuoco: lo stato da dare alla tastiera, con una versione più nuova di
    /// `dopo` (l'ultima data alla tastiera da chi l'aveva prima) e di quelle del campo.
    pub fn prendi_fuoco(&mut self, dopo: i64) -> StatoCampo {
        self.fuoco = true;
        self.versione = self.versione.max(dopo) + 1;
        self.stato()
    }

    /// Il fuoco passa ad altri: gli stati che arrivano dopo non sono più del campo.
    pub fn lascia_fuoco(&mut self) {
        self.fuoco = false;
        self.barra = false;
    }

    fn stato(&self) -> StatoCampo {
        let (a, b) = self.sel;
        StatoCampo {
            testo: self.testo.clone(),
            sel: (byte_a_utf16(&self.testo, a) as i32, byte_a_utf16(&self.testo, b) as i32),
            versione: self.versione,
        }
    }

    /// Uno stato della tastiera. Si scarta senza il fuoco o se è costruito su un testo più
    /// vecchio dell'ultimo dato alla tastiera. Di solito il campo è di una riga: gli a capo escono
    /// dal testo, con lo stato da rimandare alla tastiera, e uno nuovo, battuto ora, è il tasto
    /// Invio e torna come `invio`. Quelli che il campo aveva già (un valore su più righe di un
    /// altro programma) non sono Invio. Un campo [`a_piu_righe`](Self::a_piu_righe) li tiene
    /// tutti, e Invio non c'è.
    pub fn ricevi(&mut self, testo: &str, sel: (i32, i32), versione: i64) -> Ricevuto {
        if !self.fuoco || versione < self.versione {
            return Ricevuto { scartato: true, ..Ricevuto::default() };
        }
        let a = utf16_a_byte(testo, sel.0.max(0) as usize);
        let b = utf16_a_byte(testo, sel.1.max(0) as usize);
        let a_capo = |t: &str| t.chars().filter(|c| matches!(c, '\n' | '\r')).count();
        let invio = !self.a_piu_righe && a_capo(testo) > a_capo(&self.testo);
        // Fuori gli a capo (in un campo di una riga) e, in un campo di cifre, tutto quello che
        // non è una cifra.
        let via = |c: char| (!self.a_piu_righe && matches!(c, '\n' | '\r')) || (self.cifre && !c.is_ascii_digit());
        let tolti = testo.chars().any(via);
        // Le posizioni dopo i caratteri tolti arretrano dei loro byte.
        let senza = |p: usize| p - testo[..p].chars().filter(|c| via(*c)).map(char::len_utf8).sum::<usize>();
        let nuovo: String = testo.chars().filter(|c| !via(*c)).collect();
        let (a, b) = (senza(a), senza(b));
        self.sel = (a.min(b), a.max(b));
        let cambiato = nuovo != self.testo;
        if cambiato {
            // Si scrive: la barretta si chiude.
            self.barra = false;
        }
        if self.segreto {
            azzera(&mut self.testo);
        }
        self.testo = nuovo;
        let stato = tolti.then(|| {
            self.versione += 1;
            self.stato()
        });
        Ricevuto { cambiato, invio, stato, scartato: false }
    }

    /// La selezione, in byte del testo: inizio e fine. Il cursore sta alla fine.
    pub fn selezione(&self) -> (usize, usize) {
        self.sel
    }

    /// Il cursore al byte `b` del testo (all'inizio della lettera, se cade dentro): dove il dito
    /// ha toccato il testo. Con il fuoco e se il cursore si è mosso, lo stato nuovo da dare alla
    /// tastiera, che scrive da lì.
    pub fn metti_cursore(&mut self, b: usize) -> Option<StatoCampo> {
        let mut b = b.min(self.testo.len());
        while !self.testo.is_char_boundary(b) {
            b -= 1;
        }
        if self.sel == (b, b) {
            return None;
        }
        self.sel = (b, b);
        self.barra = false;
        if !self.fuoco {
            return None;
        }
        self.versione += 1;
        Some(self.stato())
    }

    /// Il byte `b` dentro il testo e all'inizio di una lettera.
    fn confine(&self, b: usize) -> usize {
        let mut b = b.min(self.testo.len());
        while !self.testo.is_char_boundary(b) {
            b -= 1;
        }
        b
    }

    /// La parola al byte `b`: le lettere e le cifre di seguito intorno a lui (anche se il byte è
    /// subito dopo la parola); su uno spazio o un segno, quel carattere solo. In fondo al testo,
    /// dopo uno spazio o un segno, niente: resta il cursore lì, per incollare. Vuoto se il campo
    /// è vuoto.
    fn parola_a(&self, b: usize) -> (usize, usize) {
        let t = &self.testo;
        let b = self.confine(b);
        let e_lettera = |c: char| c.is_alphanumeric() || matches!(c, '_' | '\'' | '’');
        let (qui, prima) = (t[b..].chars().next(), t[..b].chars().next_back());
        if !qui.is_some_and(e_lettera) && !prima.is_some_and(e_lettera) {
            return match (qui, prima) {
                (Some(c), _) => (b, b + c.len_utf8()),
                (None, _) => (b, b),
            };
        }
        let (mut a, mut z) = (b, b);
        while let Some(c) = t[..a].chars().next_back().filter(|c| e_lettera(*c)) {
            a -= c.len_utf8();
        }
        while let Some(c) = t[z..].chars().next().filter(|c| e_lettera(*c)) {
            z += c.len_utf8();
        }
        (a, z)
    }

    /// Il testo scelto; niente se la selezione è vuota o il campo è segreto (una password non si
    /// copia e non si taglia).
    fn scelto(&self) -> Option<&str> {
        if self.segreto || self.sel.0 == self.sel.1 { None } else { self.testo.get(self.sel.0..self.sel.1) }
    }

    /// Mette `con` al posto del testo scelto (o al cursore), col cursore dopo. In un campo segreto
    /// i byte del testo di prima si azzerano.
    fn sostituisci(&mut self, con: &str) {
        let (a, z) = self.sel;
        let mut nuovo = String::with_capacity(self.testo.len() - (z - a) + con.len());
        nuovo.push_str(&self.testo[..a]);
        nuovo.push_str(con);
        nuovo.push_str(&self.testo[z..]);
        if self.segreto {
            azzera(&mut self.testo);
        }
        self.testo = nuovo;
        self.sel = (a + con.len(), a + con.len());
    }

    /// Un gesto del dito, o una voce della barretta, applicato al campo. `appunti` è il testo
    /// degli appunti, che serve solo a «Incolla»: entra senza gli a capo (in un campo di una
    /// riga) e, in un campo di cifre, con le sole cifre, come quello che arriva dalla tastiera,
    /// senza caratteri di controllo, e non più di [`INCOLLA_AL_MASSIMO`] lettere. Da un campo segreto non si copia e non si taglia,
    /// e la «parola» è tutto il testo: i punti non dicono dove finiscono le parole. Torna quello
    /// che chi tiene il fuoco deve fare: lo stato per la tastiera, il testo per gli appunti.
    pub fn applica(&mut self, gesto: GestoCampo, appunti: Option<&str>) -> Applicato {
        let mut esito = Applicato::default();
        let (sel_di_prima, fine) = (self.sel, self.testo.len());
        match gesto {
            GestoCampo::Cursore(b) => {
                let b = self.confine(b);
                self.sel = (b, b);
                self.barra = false;
            }
            GestoCampo::Parola(b) => {
                self.sel = if self.segreto { (0, fine) } else { self.parola_a(b) };
                self.barra = true;
            }
            GestoCampo::Capo { inizio, a } => {
                // Un capo non scavalca l'altro: resta scelta almeno una lettera.
                let (s, e) = self.sel;
                let a = self.confine(a);
                if inizio {
                    let ultima = self.testo[..e].chars().next_back().map_or(e, |c| e - c.len_utf8());
                    self.sel = (a.min(ultima), e);
                } else {
                    let prima = self.testo[s..].chars().next().map_or(s, |c| s + c.len_utf8());
                    self.sel = (s, a.max(prima));
                }
                self.barra = true;
            }
            GestoCampo::SelezionaTutto => {
                self.sel = (0, fine);
                self.barra = true;
            }
            GestoCampo::Copia => {
                esito.copiato = self.scelto().map(str::to_string);
                self.barra = false;
            }
            GestoCampo::Taglia => {
                esito.copiato = self.scelto().map(str::to_string);
                if esito.copiato.is_some() {
                    self.sostituisci("");
                    esito.cambiato = true;
                }
                self.barra = false;
            }
            GestoCampo::Incolla => {
                // Come dalla tastiera: niente a capo in un campo di una riga, solo cifre in un campo
                // di cifre. In più, niente caratteri di controllo (un testo copiato altrove può
                // averne, e in un nome di file o in una ricerca non servono): restano solo gli a
                // capo, dove il campo li tiene. E niente caratteri che girano il verso del testo
                // (U+202A-202E, U+2066-2069): in un nome di file fanno leggere un'estensione per
                // un'altra (giro di audit 6 del 13/12).
                let a_capo = |c: char| matches!(c, '\n' | '\r');
                let gira_il_verso = |c: char| matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
                let via = |c: char| {
                    (!self.a_piu_righe && a_capo(c)) || (c.is_control() && !a_capo(c)) || gira_il_verso(c) || (self.cifre && !c.is_ascii_digit())
                };
                let mut pulito: Option<String> = appunti.map(|t| t.chars().filter(|c| !via(*c)).take(INCOLLA_AL_MASSIMO).collect());
                if let Some(testo) = pulito.as_deref().filter(|p| !p.is_empty()) {
                    self.sostituisci(testo);
                    esito.cambiato = true;
                }
                // In un campo segreto la copia filtrata del testo incollato non resta in memoria.
                if self.segreto
                    && let Some(testo) = pulito.as_mut()
                {
                    azzera(testo);
                }
                self.barra = false;
            }
        }
        if self.fuoco && (esito.cambiato || self.sel != sel_di_prima) {
            self.versione += 1;
            esito.stato = Some(self.stato());
        }
        esito
    }

    /// Svuota il campo (in un campo segreto coi byte azzerati); con il fuoco, lo stato nuovo da dare
    /// alla tastiera.
    pub fn svuota(&mut self) -> Option<StatoCampo> {
        if self.segreto {
            azzera(&mut self.testo);
        } else {
            self.testo.clear();
        }
        self.sel = (0, 0);
        self.barra = false;
        if !self.fuoco {
            return None;
        }
        self.versione += 1;
        Some(self.stato())
    }

    /// Disegna il campo, largo quanto lo spazio che resta e alto 48 dp, col testo e, con il
    /// fuoco, il cursore; `vuoto` è il testo grigio da mostrare quando non c'è niente. Un tocco
    /// è un `clicked` della risposta: chi lo usa dà il fuoco al campo.
    pub fn mostra(&self, ui: &mut Ui, vuoto: &str) -> Response {
        let vuoto = crate::lingua::t(vuoto);
        let (rect, risposta) = ui.allocate_exact_size(vec2(ui.available_width().max(48.0), 48.0), Sense::click());
        let v = ui.visuals();
        let bordo = if self.fuoco { v.selection.stroke } else { v.widgets.inactive.bg_stroke };
        ui.painter().rect(rect, 4.0, v.extreme_bg_color, Stroke::new(bordo.width.max(1.0), bordo.color), StrokeKind::Inside);
        let font = egui::TextStyle::Body.resolve(ui.style());
        let (testo, vuoto_colore, cursore) = (v.text_color(), v.weak_text_color(), v.selection.stroke.color);
        self.dipingi_testo(ui, &risposta, rect.shrink2(vec2(10.0, 0.0)), font, [testo, vuoto_colore, cursore], vuoto);
        self.info(&risposta, vuoto);
        risposta
    }

    /// Il campo della ricerca della Home (`.cerca`): una pillola bianca alta 52 dp con l'ombra, la
    /// lente grigia a sinistra e, quando c'è del testo, la X per svuotarlo. La X non conta come
    /// tocco sul campo: chi lo usa, se `svuota`, chiama [`CampoTesto::svuota`].
    pub fn mostra_ricerca(&self, ui: &mut Ui, vuoto: &str) -> RispostaRicerca {
        let vuoto = crate::lingua::t(vuoto);
        let (rect, campo) = ui.allocate_exact_size(vec2(ui.available_width().max(52.0), 52.0), Sense::click());
        let sinistra = pillola(ui, rect, 18.0);
        let con_x = !self.testo.is_empty();
        let destra = if con_x { rect.right() - 4.0 - tema::PULSANTE } else { rect.right() - 18.0 };
        let dentro = Rect::from_min_max(egui::pos2(sinistra, rect.top()), egui::pos2(destra, rect.bottom()));
        let font = Carattere::Testo.font(ui.ctx(), 16.0);
        self.dipingi_testo(ui, &campo, dentro, font, [tema::inchiostro(), tema::matita(), tema::blu()], vuoto);
        self.info(&campo, vuoto);
        let svuota = con_x && {
            let posto = Rect::from_min_size(egui::pos2(destra, rect.center().y - tema::PULSANTE / 2.0), egui::Vec2::splat(tema::PULSANTE));
            PulsanteIcona::new(icone::CLOSE, "Svuota la ricerca").colore(tema::matita()).mostra_in(ui, posto, (tema::PULSANTE / 2.0) as u8).clicked()
        };
        RispostaRicerca { campo, svuota }
    }

    /// Il campo di Trova nella barra in alto: la pillola della ricerca alta 48 dp, con la lente e,
    /// a destra, `conteggio` in grigio («2 di 5», «Nessun risultato»; vuoto, niente). Un tocco è
    /// un `clicked` della risposta, come in [`CampoTesto::mostra`].
    pub fn mostra_trova(&self, ui: &mut Ui, vuoto: &str, conteggio: &str) -> Response {
        let vuoto = crate::lingua::t(vuoto);
        let (rect, campo) = ui.allocate_exact_size(vec2(ui.available_width().max(tema::PULSANTE), tema::PULSANTE), Sense::click());
        let sinistra = pillola(ui, rect, 14.0);
        let ctx = ui.ctx().clone();
        let mut destra = rect.right() - 16.0;
        if !conteggio.is_empty() {
            let g = ui.painter().layout_no_wrap(conteggio.to_owned(), Carattere::Testo.font(&ctx, 14.0), tema::matita());
            let posto = Rect::from_min_size(egui::pos2(destra - g.size().x, rect.center().y - g.size().y / 2.0), g.size());
            ui.painter().galley(posto.min, g, tema::matita());
            let r = ui.interact(posto, ui.id().with(("conteggio", rect.min.x as i32)), Sense::hover());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, conteggio));
            destra = posto.left() - 8.0;
        }
        let dentro = Rect::from_min_max(egui::pos2(sinistra, rect.top()), egui::pos2(destra.max(sinistra), rect.bottom()));
        self.dipingi_testo(ui, &campo, dentro, Carattere::Testo.font(&ctx, 16.0), [tema::inchiostro(), tema::matita(), tema::blu()], vuoto);
        self.info(&campo, vuoto);
        campo
    }

    /// Il campo «Sostituisci con» sotto Trova: la stessa pillola di [`CampoTesto::mostra_trova`],
    /// con la matita al posto della lente e senza conteggio. Un tocco è un `clicked` della risposta.
    pub fn mostra_sostituisci(&self, ui: &mut Ui, vuoto: &str) -> Response {
        let vuoto = crate::lingua::t(vuoto);
        let (rect, campo) = ui.allocate_exact_size(vec2(ui.available_width().max(tema::PULSANTE), tema::PULSANTE), Sense::click());
        let sinistra = pillola_con(ui, rect, 14.0, icone::EDIT);
        let dentro = Rect::from_min_max(egui::pos2(sinistra, rect.top()), egui::pos2((rect.right() - 16.0).max(sinistra), rect.bottom()));
        let font = Carattere::Testo.font(ui.ctx(), 16.0);
        self.dipingi_testo(ui, &campo, dentro, font, [tema::inchiostro(), tema::matita(), tema::blu()], vuoto);
        self.info(&campo, vuoto);
        campo
    }

    /// Il campo di una password (`CampoTesto::segreto`), alto 52 dp, bianco con gli angoli tondi e
    /// il bordo (blu col fuoco): punti al posto delle lettere, o le lettere con `visibile`; a destra
    /// l'occhio che le mostra o le nasconde. Un tocco sul campo è `campo.clicked()`, l'occhio è
    /// `occhio`.
    pub fn mostra_segreto(&self, ui: &mut Ui, vuoto: &str, visibile: bool) -> RispostaSegreto {
        let vuoto = crate::lingua::t(vuoto);
        let (rect, campo) = ui.allocate_exact_size(vec2(ui.available_width().max(tema::PULSANTE), 52.0), Sense::click());
        let bordo = if self.fuoco { Stroke::new(2.0, tema::blu()) } else { Stroke::new(1.0, tema::lineetta()) };
        ui.painter().rect(rect, 12.0, tema::foglio(), bordo, StrokeKind::Inside);
        let occhio = Rect::from_min_size(
            egui::pos2(rect.right() - 2.0 - tema::PULSANTE, rect.center().y - tema::PULSANTE / 2.0),
            egui::Vec2::splat(tema::PULSANTE),
        );
        let dentro = Rect::from_min_max(egui::pos2(rect.left() + 16.0, rect.top()), egui::pos2(occhio.left(), rect.bottom()));
        let mostrato = if visibile { self.testo.clone() } else { self.testo.chars().map(|_| PUNTO_SEGRETO).collect() };
        // Il cursore e la selezione dopo lo stesso numero di caratteri anche fra i punti: lo
        // fa `dipingi_come`, che conta le lettere.
        let colori = [tema::inchiostro(), tema::matita(), tema::blu()];
        let font = Carattere::Testo.font(ui.ctx(), 17.0);
        self.dipingi_come(ui, &campo, dentro, font, colori, vuoto, &mostrato);
        self.info(&campo, vuoto);
        let (icona, etichetta) = if visibile { (icone::VISIBILITY_OFF, NASCONDI) } else { (icone::VISIBILITY, MOSTRA) };
        let occhio = PulsanteIcona::new(icona, etichetta).colore(tema::matita()).mostra_in(ui, occhio, (tema::PULSANTE / 2.0) as u8).clicked();
        RispostaSegreto { campo, occhio }
    }

    /// Il testo (o `vuoto`, se non c'è) in `dentro`, centrato in altezza, e col fuoco il cursore o
    /// la selezione. `colori`: testo, testo vuoto, cursore. `risposta` è quella del campo: i tocchi
    /// sul testo diventano gesti ([`GestoCampo`]).
    fn dipingi_testo(&self, ui: &mut Ui, risposta: &Response, dentro: Rect, font: egui::FontId, colori: [Color32; 3], vuoto: &str) {
        self.dipingi_come(ui, risposta, dentro, font, colori, vuoto, &self.testo);
    }

    /// Come `dipingi_testo`, mostrando `mostrato`: il testo, o un punto per ogni sua lettera (una
    /// password). Il cursore e la selezione stanno dopo lo stesso numero di lettere.
    ///
    /// Un testo più largo del campo scorre: senza il fuoco resta a vista la fine; col fuoco, il
    /// cursore, dovunque sia (prima si vedeva sempre la fine, e il cursore stava solo lì).
    #[allow(clippy::too_many_arguments)]
    fn dipingi_come(&self, ui: &mut Ui, risposta: &Response, dentro: Rect, font: egui::FontId, colori: [Color32; 3], vuoto: &str, mostrato: &str) {
        let [colore_testo, colore_vuoto, colore_cursore] = colori;
        let (testo, colore) = if mostrato.is_empty() { (vuoto, colore_vuoto) } else { (mostrato, colore_testo) };
        let galley = ui.painter().layout_no_wrap(testo.to_string(), font, colore);
        // Le lettere prima di un byte del testo vero, e la x del bordo prima di quella lettera.
        let lettere = |b: usize| self.testo.get(..b).unwrap_or(&self.testo).chars().count();
        let x_di = |lettera: usize| if mostrato.is_empty() { 0.0 } else { galley.pos_from_cursor(CCursor::new(lettera)).left() };
        let (x_inizio, x_fine) = (x_di(lettere(self.sel.0)), x_di(lettere(self.sel.1)));
        let largo = if mostrato.is_empty() { 0.0 } else { galley.size().x };
        let massimo = (largo - dentro.width()).max(0.0);
        let id_scorri = risposta.id.with("scorrimento del campo");
        let mut scorri = if self.fuoco { ui.data(|d| d.get_temp::<f32>(id_scorri)).unwrap_or(massimo) } else { massimo };
        if self.fuoco {
            if x_fine - scorri > dentro.width() {
                scorri = x_fine - dentro.width();
            }
            if x_fine - scorri < 0.0 {
                scorri = x_fine;
            }
        }
        let scorri = scorri.clamp(0.0, massimo);
        ui.data_mut(|d| d.insert_temp(id_scorri, scorri));
        let origine = pos2(dentro.min.x - scorri, dentro.center().y - galley.size().y / 2.0);
        let painter = ui.painter_at(dentro.expand2(vec2(2.0, 0.0)));
        let alto = galley.size().y.max(20.0);
        let (cima, fondo) = (dentro.center().y - alto / 2.0, dentro.center().y + alto / 2.0);
        let scelto = self.fuoco && self.sel.0 != self.sel.1 && !mostrato.is_empty();
        if scelto {
            let fascia = Rect::from_min_max(pos2(origine.x + x_inizio, cima), pos2(origine.x + x_fine, fondo));
            painter.rect_filled(fascia, 2.0, colore_cursore.gamma_multiply(0.28));
        }
        painter.galley(origine, galley.clone(), colore);
        if self.fuoco && !scelto {
            let x = origine.x + x_fine;
            painter.rect_filled(Rect::from_min_max(pos2(x - 1.0, cima), pos2(x + 1.0, fondo)), 0.0, colore_cursore);
        }
        // I gesti del dito sul testo. Il byte del testo vero sotto un punto dello schermo.
        let al_dito = |p: Pos2| -> usize {
            if mostrato.is_empty() {
                return 0;
            }
            let lettera = galley.cursor_from_pos(p - origine).index.0;
            self.testo.char_indices().nth(lettera).map_or(self.testo.len(), |(b, _)| b)
        };
        let ctx = ui.ctx().clone();
        let dito = risposta.interact_pointer_pos();
        if risposta.double_clicked() || risposta.secondary_clicked() {
            chiedi(&ctx, self.id, GestoCampo::Parola(dito.map_or(self.sel.1, al_dito)));
        } else if risposta.clicked()
            && let Some(p) = dito
        {
            chiedi(&ctx, self.id, GestoCampo::Cursore(al_dito(p)));
        }
        if !(self.fuoco && self.barra) {
            return;
        }
        // Le maniglie ai due capi della selezione, da trascinare; quale è presa lo ricorda egui.
        if scelto {
            let bordo = |x: f32| Bordo { x: (origine.x + x).clamp(dentro.left(), dentro.right()), cima, fondo };
            let id = risposta.id.with("maniglie del campo");
            let mut maniglie = ui.data(|d| d.get_temp::<Maniglie>(id)).unwrap_or_default();
            if let Some(Trascinamento::Sposta { maniglia, punto, .. }) = maniglie.mostra(ui, id, bordo(x_inizio), bordo(x_fine), colore_cursore) {
                chiedi(&ctx, self.id, GestoCampo::Capo { inizio: maniglia == Maniglia::Inizio, a: al_dito(punto) });
            }
            ui.data_mut(|d| d.insert_temp(id, maniglie));
        }
        if let Some(gesto) = self.barretta(&ctx, risposta.rect) {
            chiedi(&ctx, self.id, gesto);
        }
    }

    /// La barretta sopra il campo (sotto, se sopra non c'è posto): Taglia e Copia se c'è del
    /// testo scelto, Incolla, e Tutto se non è già scelto tutto. In un campo segreto solo
    /// Incolla. Dice la voce toccata.
    fn barretta(&self, ctx: &Context, campo: Rect) -> Option<GestoCampo> {
        let mut voci: Vec<(&str, &str, GestoCampo)> = Vec::new();
        if self.scelto().is_some() {
            voci.push((icone::CONTENT_CUT, TAGLIA, GestoCampo::Taglia));
            voci.push((icone::CONTENT_COPY, COPIA, GestoCampo::Copia));
        }
        voci.push((icone::CONTENT_PASTE, INCOLLA, GestoCampo::Incolla));
        if !self.segreto && !self.testo.is_empty() && self.sel != (0, self.testo.len()) {
            voci.push((icone::SELECT_ALL, TUTTO, GestoCampo::SelezionaTutto));
        }
        let barra = voci.iter().fold(BarraContesto::new(), |b, (icona, etichetta, _)| b.azione(icona, etichetta));
        let scelta = barra.mostra_sopra_tutto(ctx, Id::new(("barretta del campo", self.id)), campo, ctx.content_rect())?;
        voci.get(scelta).map(|v| v.2)
    }

    /// Per l'accessibilità (e le prove): il campo è un campo di testo con quello che contiene; una
    /// password coi punti.
    fn info(&self, risposta: &Response, vuoto: &str) {
        let etichetta = match () {
            _ if self.testo.is_empty() => vuoto.to_string(),
            _ if self.segreto => self.testo.chars().map(|_| PUNTO_SEGRETO).collect(),
            _ => self.testo.clone(),
        };
        risposta.widget_info(|| egui::WidgetInfo::text_edit(true, String::new(), etichetta.clone(), vuoto));
    }
}

/// La pillola bianca con l'ombra (`.cerca`) in `rect` e la lente grigia a `bordo` dp dal lato
/// sinistro; restituisce dove comincia il testo, 12 dp dopo la lente.
fn pillola(ui: &Ui, rect: Rect, bordo: f32) -> f32 {
    pillola_con(ui, rect, bordo, icone::SEARCH)
}

/// Come [`pillola`], con l'icona `icona` al posto della lente.
fn pillola_con(ui: &Ui, rect: Rect, bordo: f32, icona: &str) -> f32 {
    let raggio = egui::CornerRadius::same((rect.height() / 2.0) as u8);
    tema::dipingi_ombra(ui.painter(), rect, raggio, &tema::OMBRA);
    ui.painter().rect_filled(rect, raggio, tema::foglio());
    let posto = egui::pos2(rect.left() + bordo + tema::ICONA / 2.0, rect.center().y);
    ui.painter().text(posto, egui::Align2::CENTER_CENTER, icona, Carattere::Icona.font(ui.ctx(), tema::ICONA), tema::matita());
    rect.left() + bordo + tema::ICONA + 12.0
}

/// Le etichette dell'occhio del campo di una password.
pub const MOSTRA: &str = "Mostra la password";
pub const NASCONDI: &str = "Nascondi la password";

/// Che cosa è stato toccato nel campo di una password.
#[derive(Debug)]
pub struct RispostaSegreto {
    /// Il campo: un tocco gli dà il fuoco.
    pub campo: Response,
    /// L'occhio: le lettere si mostrano o si nascondono.
    pub occhio: bool,
}

/// Che cosa è stato toccato nel campo della ricerca.
#[derive(Debug)]
pub struct RispostaRicerca {
    /// Il campo: un tocco gli dà il fuoco.
    pub campo: Response,
    /// La X: il testo va svuotato.
    pub svuota: bool,
}

/// Azzera i byte di un testo segreto che non serve più: per chi, fuori dal campo, ha tenuto una
/// copia di quello che poi è entrato in un campo segreto (il testo degli appunti incollato in una
/// password; giro di audit 6 del 13/12).
pub fn azzera_il_testo(testo: &mut String) {
    azzera(testo);
}

/// Svuota `testo` dopo averne azzerato i byte, tutti, fino alla capacità (dove possono esserci
/// lettere di un testo più lungo di prima), in Rust sicuro: la stringa diventa un `Vec`, che si
/// allunga a zeri fino alla capacità (senza spostarsi) e si riempie di zeri. `black_box` impedisce
/// al compilatore di togliere la scrittura come inutile. Per i campi segreti (revisione del 12/12,
/// B3).
fn azzera(testo: &mut String) {
    let mut byte = std::mem::take(testo).into_bytes();
    let tutta = byte.capacity();
    byte.resize(tutta, 0);
    byte.fill(0);
    std::hint::black_box(&byte);
    #[cfg(test)]
    AZZERATI.with(|a| a.borrow_mut().push(byte.clone()));
}

#[cfg(test)]
thread_local! {
    /// Nelle prove: i byte dei testi passati da `azzera`, dopo l'azzeramento.
    static AZZERATI: std::cell::RefCell<Vec<Vec<u8>>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
mod test {
    use super::*;

    /// Revisione del 12/12, B3: in un campo segreto (la password di un archivio o di un PDF) il
    /// testo di prima restava in chiaro nella memoria liberata: `svuota` faceva `clear()` e ogni
    /// stato della tastiera sostituiva la stringa senza toccarla. Ora i byte del testo che il
    /// campo lascia (svuotato, sostituito, o col campo che se ne va) si azzerano tutti, fino alla
    /// capacità; un campo normale non lo fa.
    #[test]
    fn il_campo_segreto_azzera_i_byte_del_testo_che_lascia() {
        let azzerati = || AZZERATI.with(|a| std::mem::take(&mut *a.borrow_mut()));
        azzerati();
        let mut c = CampoTesto::segreto();
        c.prendi_fuoco(0);
        c.ricevi("segre", (5, 5), 1);
        c.ricevi("segreta", (7, 7), 1);
        c.svuota();
        c.ricevi("altra", (5, 5), 2);
        drop(c);
        let lasciati: Vec<Vec<u8>> = azzerati().into_iter().filter(|b| !b.is_empty()).collect();
        assert_eq!(lasciati.len(), 3, "testi lasciati senza azzerarli: {}", 3 - lasciati.len().min(3));
        for (b, lungo) in lasciati.iter().zip([5, 7, 5]) {
            assert!(b.len() >= lungo && b.iter().all(|x| *x == 0), "byte non azzerati: {b:?}");
        }
        let mut normale = CampoTesto::new();
        normale.prendi_fuoco(0);
        normale.ricevi("cerco", (5, 5), 1);
        normale.svuota();
        drop(normale);
        assert!(azzerati().iter().all(|b| b.is_empty()), "un campo normale non ha bisogno dell'azzeramento");
    }

    /// 0.12.0, segnalazione del 13/12 («in Rinomina non mi fa evidenziare il testo, se devo fare
    /// un copia non me lo fa fare»): i gesti del dito applicati al campo. Il tocco mette il
    /// cursore; il doppio tocco sceglie la parola e apre la barretta; Tutto, Copia, Taglia e
    /// Incolla fanno il loro; lo stato va alla tastiera solo se qualcosa è cambiato.
    #[test]
    fn i_gesti_scelgono_copiano_tagliano_e_incollano() {
        let mut c = CampoTesto::new().con_testo("Verbale riunione città.docx");
        let v0 = c.prendi_fuoco(0).versione;
        // Il tocco: il cursore al byte, e lo stato nuovo alla tastiera (in unità UTF-16).
        let a = c.applica(GestoCampo::Cursore(7), None);
        assert_eq!((c.selezione(), c.barra_aperta()), ((7, 7), false));
        assert_eq!(a.stato, Some(StatoCampo { testo: c.testo().to_string(), sel: (7, 7), versione: v0 + 1 }));
        assert!(a.copiato.is_none() && !a.cambiato);
        // Lo stesso tocco di nuovo: niente da dire alla tastiera.
        assert_eq!(c.applica(GestoCampo::Cursore(7), None), Applicato::default());
        // Il doppio tocco dentro «riunione»: la parola, e la barretta.
        c.applica(GestoCampo::Parola(10), None);
        assert_eq!((c.selezione(), c.barra_aperta()), ((8, 16), true));
        // Subito dopo una parola (in fondo a «Verbale»): quella parola.
        c.applica(GestoCampo::Parola(7), None);
        assert_eq!(c.selezione(), (0, 7));
        // Su un segno: quel carattere solo. «città» ha una lettera di due byte.
        let punto = "Verbale riunione città".len();
        c.applica(GestoCampo::Parola(punto), None);
        assert_eq!(c.selezione(), (17, punto), "in fondo a «città» la parola è «città»");
        c.applica(GestoCampo::Parola(16), None);
        assert_eq!(c.selezione(), (8, 16), "sullo spazio dopo «riunione» la parola è «riunione»");
        // In fondo al testo dopo uno spazio: niente da scegliere, il cursore resta lì (per incollare).
        let mut spazio = CampoTesto::new().con_testo("Copia di ");
        spazio.applica(GestoCampo::Parola(9), None);
        assert_eq!((spazio.selezione(), spazio.barra_aperta()), ((9, 9), true));
        // In un campo vuoto lo stesso: solo la barretta.
        let mut vuoto = CampoTesto::new();
        vuoto.applica(GestoCampo::Parola(0), None);
        assert_eq!((vuoto.selezione(), vuoto.barra_aperta()), ((0, 0), true));
        // Copia: il testo scelto agli appunti, la barretta si chiude, la selezione resta.
        let a = c.applica(GestoCampo::Copia, None);
        assert_eq!((a.copiato.as_deref(), a.cambiato, a.stato.is_some()), (Some("riunione"), false, false));
        assert_eq!((c.selezione(), c.barra_aperta()), ((8, 16), false));
        // Tutto, poi Taglia: il campo si svuota e il testo va agli appunti.
        c.applica(GestoCampo::SelezionaTutto, None);
        assert_eq!((c.selezione(), c.barra_aperta()), ((0, c.testo().len()), true));
        let a = c.applica(GestoCampo::Taglia, None);
        assert_eq!((a.copiato.as_deref(), a.cambiato), (Some("Verbale riunione città.docx"), true));
        assert_eq!((c.testo(), c.selezione()), ("", (0, 0)));
        assert_eq!(a.stato.map(|s| (s.testo, s.sel)), Some((String::new(), (0, 0))));
        // Incolla: senza gli a capo, col cursore dopo; sopra una selezione, al suo posto.
        let a = c.applica(GestoCampo::Incolla, Some("Turni di\nnovembre\r\n"));
        assert_eq!((c.testo(), c.selezione(), a.cambiato), ("Turni dinovembre", (16, 16), true));
        c.applica(GestoCampo::Parola(0), None);
        c.applica(GestoCampo::Incolla, Some("Ferie"));
        assert_eq!((c.testo(), c.selezione()), ("Ferie dinovembre", (5, 5)));
        // I caratteri che girano il verso del testo non entrano in un nome: con U+202E «foto[gira]gpj.exe» si leggerebbe «fotoexe.jpg».
        let mut girato = CampoTesto::new();
        girato.applica(GestoCampo::Incolla, Some("foto\u{202E}gpj.exe\u{2066}x\u{2069}"));
        assert_eq!(girato.testo(), "fotogpj.exex");
        // I caratteri di controllo degli appunti non entrano (qui una tabulazione, un NUL e un ESC).
        let mut pulito = CampoTesto::new();
        pulito.applica(GestoCampo::Incolla, Some("Refer\tto\u{0}\u{1b}[31m 7"));
        assert_eq!(pulito.testo(), "Referto[31m 7");
        let mut righe = CampoTesto::a_piu_righe();
        righe.applica(GestoCampo::Incolla, Some("una\ndue\u{7}"));
        assert_eq!(righe.testo(), "una\ndue");
        // Niente negli appunti: non cambia niente.
        let a = c.applica(GestoCampo::Incolla, None);
        assert_eq!((a.cambiato, a.stato), (false, None));
        // Una maniglia: quel capo si sposta, senza scavalcare l'altro.
        c.applica(GestoCampo::Parola(7), None);
        assert_eq!(c.selezione(), (6, 16));
        c.applica(GestoCampo::Capo { inizio: true, a: 0 }, None);
        assert_eq!(c.selezione(), (0, 16));
        c.applica(GestoCampo::Capo { inizio: false, a: 5 }, None);
        assert_eq!(c.selezione(), (0, 5));
        c.applica(GestoCampo::Capo { inizio: true, a: 16 }, None);
        assert_eq!(c.selezione(), (4, 5), "resta scelta almeno una lettera");
        // Scrivere chiude la barretta.
        assert!(c.barra_aperta());
        let v = c.versione();
        c.ricevi("Ferie!", (6, 6), v);
        assert!(!c.barra_aperta());
        // Senza il fuoco il gesto cambia il campo ma non dà stati alla tastiera.
        c.lascia_fuoco();
        assert_eq!(c.applica(GestoCampo::SelezionaTutto, None).stato, None);
        assert_eq!(c.selezione(), (0, 6));
    }

    /// Un nome da cambiare parte tutto scelto: scrivere lo sostituisce.
    #[test]
    fn col_testo_scelto_la_selezione_e_tutto_il_testo() {
        let mut c = CampoTesto::new().con_testo_scelto("Città");
        assert_eq!(c.selezione(), (0, "Città".len()));
        assert!(!c.barra_aperta(), "la barretta si apre col dito, non da sola");
        assert_eq!(c.prendi_fuoco(0), StatoCampo { testo: "Città".into(), sel: (0, 5), versione: 1 });
    }

    /// Da un campo segreto non si copia e non si taglia, e la «parola» è tutto il testo; si
    /// incolla. Un campo di cifre incolla solo le cifre. Ogni campo ha il suo numero.
    #[test]
    fn un_campo_segreto_non_si_copia_e_un_campo_di_cifre_incolla_le_cifre() {
        let mut c = CampoTesto::segreto().con_testo("parola d'ordine");
        c.prendi_fuoco(0);
        c.applica(GestoCampo::Parola(2), None);
        assert_eq!(c.selezione(), (0, 15), "i punti non dicono dove finiscono le parole");
        for gesto in [GestoCampo::Copia, GestoCampo::Taglia] {
            let a = c.applica(gesto, None);
            assert_eq!((a.copiato, a.cambiato), (None, false), "{gesto:?} da una password");
        }
        assert_eq!(c.testo(), "parola d'ordine");
        c.applica(GestoCampo::Incolla, Some("nuova"));
        assert_eq!(c.testo(), "nuova");
        let mut n = CampoTesto::solo_cifre();
        n.prendi_fuoco(0);
        n.applica(GestoCampo::Incolla, Some("pag. 12 di 30"));
        assert_eq!(n.testo(), "1230");
        // Un «Incolla» enorme non entra tutto in un campo.
        let mut lungo = CampoTesto::new();
        lungo.applica(GestoCampo::Incolla, Some(&"x".repeat(INCOLLA_AL_MASSIMO * 3)));
        assert_eq!(lungo.testo().len(), INCOLLA_AL_MASSIMO);
        assert_ne!(c.id(), n.id());
        assert_ne!(CampoTesto::new().id(), CampoTesto::new().id());
    }

    /// Sullo schermo: un tocco sul testo lascia il gesto col byte sotto il dito; chi tiene il
    /// fuoco lo prende una volta sola. Il doppio tocco e la pressione lunga (sul PC il tasto
    /// destro) chiedono la parola. Con la selezione e la barretta aperta si vedono le voci, e
    /// toccarne una lascia il suo gesto. Un campo segreto offre solo «Incolla».
    #[test]
    fn i_tocchi_sul_testo_diventano_gesti_e_la_barretta_ha_le_sue_voci() {
        use crate::prova::{banco, tocco};
        use egui_kittest::kittest::Queryable;
        let disegna = |ui: &mut Ui, c: &mut CampoTesto| {
            ui.add_space(200.0);
            let r = ui.allocate_ui(vec2(360.0, 48.0), |ui| c.mostra(ui, "Nome del file")).inner;
            // Chi usa il campo applica i gesti, come fa l'app.
            let _ = r;
            if let Some(g) = prendi_gesto_del_campo(ui.ctx())
                && g.campo == c.id()
            {
                c.applica(g.gesto, Some("incollato"));
            }
        };
        let mut campo = CampoTesto::new().con_testo("Verbale riunione");
        campo.prendi_fuoco(0);
        let mut h = banco(disegna, campo);
        let rect = h.get_by_role(egui::accesskit::Role::TextInput).rect();
        // Un tocco a sinistra, sull'inizio del testo: il cursore va lì, non resta in fondo.
        tocco(&mut h, egui::pos2(rect.left() + 12.0, rect.center().y));
        let (a, b) = h.state().selezione();
        assert!(a == b && b <= 1, "il cursore non è andato all'inizio: {a}..{b}");
        assert!(prendi_gesto_del_campo(&h.ctx).is_none(), "il gesto si prende una volta sola");
        // Il tasto destro (la pressione lunga del dito) sulla prima parola: scelta, con la barretta.
        let pos = egui::pos2(rect.left() + 30.0, rect.center().y);
        h.event(egui::Event::PointerMoved(pos));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run_steps(3);
        assert_eq!(h.state().selezione(), (0, 7));
        assert!(h.state().barra_aperta());
        for voce in [TAGLIA, COPIA, INCOLLA, TUTTO] {
            h.get_by_label(voce);
        }
        // «Tutto»: tutto scelto, e la voce non serve più.
        h.get_by_label(TUTTO).click();
        h.run_steps(3);
        assert_eq!(h.state().selezione(), (0, 16));
        assert!(h.query_by_label(TUTTO).is_none());
        // «Incolla» sopra la selezione: il testo degli appunti al suo posto, la barretta si chiude.
        h.get_by_label(INCOLLA).click();
        h.run_steps(3);
        assert_eq!(h.state().testo(), "incollato");
        assert!(!h.state().barra_aperta() && h.query_by_label(INCOLLA).is_none());
        // Un campo segreto: solo «Incolla».
        let disegna = |ui: &mut Ui, c: &mut CampoTesto| {
            ui.add_space(200.0);
            ui.allocate_ui(vec2(360.0, 52.0), |ui| c.mostra_segreto(ui, "Password", false));
            if let Some(g) = prendi_gesto_del_campo(ui.ctx()) {
                c.applica(g.gesto, None);
            }
        };
        let mut segreto = CampoTesto::segreto().con_testo("parola d'ordine");
        segreto.prendi_fuoco(0);
        segreto.applica(GestoCampo::Parola(3), None);
        let mut h = banco(disegna, segreto);
        h.run_steps(2);
        h.get_by_label(INCOLLA);
        for voce in [TAGLIA, COPIA, TUTTO] {
            assert!(h.query_by_label(voce).is_none(), "un campo segreto offre «{voce}»");
        }
    }

    #[test]
    fn prende_il_fuoco_con_una_versione_piu_nuova() {
        let mut c = CampoTesto::new();
        assert!(!c.ha_il_fuoco());
        let st = c.prendi_fuoco(7);
        assert_eq!(st, StatoCampo { testo: String::new(), sel: (0, 0), versione: 8 });
        assert!(c.ha_il_fuoco());
        // Una seconda volta, con chi c'era prima più indietro: la versione cresce lo stesso.
        c.lascia_fuoco();
        assert_eq!(c.prendi_fuoco(3).versione, 9);
    }

    #[test]
    fn col_testo_il_cursore_sta_in_fondo() {
        let mut c = CampoTesto::new().con_testo("Città");
        assert!(!c.ha_il_fuoco());
        // In unità UTF-16, come le vuole Android: cinque lettere.
        assert_eq!(c.prendi_fuoco(0), StatoCampo { testo: "Città".into(), sel: (5, 5), versione: 1 });
        let c = CampoTesto::segreto().con_testo("x");
        assert!(c.e_segreto() && c.testo() == "x");
    }

    #[test]
    fn riceve_le_lettere_solo_col_fuoco() {
        let mut c = CampoTesto::new();
        assert!(c.ricevi("ciao", (4, 4), 0).scartato, "senza fuoco non scrive");
        assert_eq!(c.testo(), "");
        let st = c.prendi_fuoco(0);
        assert!(c.ricevi("ciao", (4, 4), st.versione).cambiato);
        assert_eq!(c.testo(), "ciao");
        // Lo stesso testo, cursore spostato: niente di nuovo da cercare.
        assert_eq!(c.ricevi("ciao", (2, 2), st.versione), Ricevuto::default());
        c.lascia_fuoco();
        assert!(c.ricevi("ciao!", (5, 5), st.versione).scartato);
        assert_eq!(c.testo(), "ciao");
    }

    #[test]
    fn un_campo_a_piu_righe_tiene_gli_a_capo_e_non_ha_invio() {
        // Analisi del 27/10, critico 9: un valore su due righe, al primo tasto, perdeva gli a capo
        // («Allergia al latticePortatore di pacemaker.») e il campo si confermava da solo.
        let valore = "Allergia al lattice\nPortatore di pacemaker";
        let mut c = CampoTesto::a_piu_righe().con_testo(valore);
        let v = c.prendi_fuoco(0).versione;
        let dopo = format!("{valore}.");
        let fine = dopo.len() as i32;
        let r = c.ricevi(&dopo, (fine, fine), v);
        assert!(r.cambiato && !r.invio && r.stato.is_none(), "{r:?}");
        assert_eq!(c.testo(), dopo);
        // Un a capo battuto è una riga nuova.
        let tre = format!("{dopo}\nIn terapia");
        let fine = tre.len() as i32;
        assert!(!c.ricevi(&tre, (fine, fine), v).invio);
        assert_eq!(c.testo(), tre);
        // In un campo di una riga un a capo che c'era già non è Invio; uno battuto sì.
        let mut c = CampoTesto::new().con_testo("a\nb");
        let v = c.prendi_fuoco(0).versione;
        let r = c.ricevi("a\nbc", (4, 4), v);
        assert!(!r.invio, "{r:?}");
        let v = r.stato.expect("senza l'a capo, da rimandare alla tastiera").versione;
        assert!(c.ricevi("abc\n", (4, 4), v).invio);
    }

    #[test]
    fn il_cursore_va_dove_si_tocca() {
        let mut c = CampoTesto::new().con_testo("città bella");
        // Senza il fuoco si sposta, ma alla tastiera non va niente.
        assert_eq!(c.metti_cursore(0), None);
        assert_eq!(c.selezione(), (0, 0));
        let st = c.prendi_fuoco(4);
        // Dentro la «à» (due byte): all'inizio della lettera, in UTF-16 per la tastiera.
        let nuovo = c.metti_cursore(5).unwrap();
        assert_eq!(c.selezione(), (4, 4));
        assert_eq!((nuovo.testo.as_str(), nuovo.sel, nuovo.versione), ("città bella", (4, 4), st.versione + 1));
        // Dove già sta: niente da mandare. Oltre la fine: in fondo.
        assert_eq!(c.metti_cursore(4), None);
        assert_eq!(c.metti_cursore(100).unwrap().sel, (11, 11));
        // La tastiera scrive da lì: uno stato costruito sulla versione nuova passa.
        let r = c.ricevi("città bellaX", (12, 12), st.versione + 2);
        assert!(r.cambiato && !r.scartato);
    }

    #[test]
    fn uno_stato_vecchio_si_scarta() {
        let mut c = CampoTesto::new();
        let st = c.prendi_fuoco(4);
        assert!(c.ricevi("vecchio", (7, 7), st.versione - 1).scartato);
        assert_eq!(c.testo(), "");
    }

    #[test]
    fn una_riga_sola_e_selezione_in_utf16() {
        let mut c = CampoTesto::new();
        let v = c.prendi_fuoco(0).versione;
        // L'Invio battuto dopo l'emoji: esce dal testo, e la tastiera riceve il testo senza.
        let r = c.ricevi("è😀\nx", (4, 4), v);
        assert_eq!(c.testo(), "è😀x");
        assert!(r.cambiato && r.invio);
        let st = r.stato.unwrap();
        assert_eq!((st.testo.as_str(), st.sel), ("è😀x", (3, 3)));
        assert!(st.versione > v);
        let v = st.versione;
        let st = c.svuota().unwrap();
        assert_eq!(c.testo(), "");
        assert!(st.versione > v);
        c.ricevi("😀a", (3, 3), st.versione);
        c.lascia_fuoco();
        let st = c.prendi_fuoco(0);
        assert_eq!(st.sel, (3, 3), "il cursore dopo l'emoji (2 unità) e la a");
    }

    #[test]
    fn un_campo_di_cifre_tiene_solo_le_cifre() {
        let mut c = CampoTesto::solo_cifre();
        let v = c.prendi_fuoco(0).versione;
        // Le cifre passano come sono, senza stato da rimandare.
        let r = c.ricevi("12", (2, 2), v);
        assert!(r.cambiato && r.stato.is_none());
        // Una lettera e uno spazio escono, e la tastiera riceve il testo senza, col cursore giusto.
        let r = c.ricevi("1a2 3", (5, 5), v);
        assert_eq!(c.testo(), "123");
        assert!(r.cambiato && !r.invio);
        let st = r.stato.unwrap();
        assert_eq!((st.testo.as_str(), st.sel), ("123", (3, 3)));
        // L'Invio resta l'Invio.
        let r = c.ricevi("123\n", (4, 4), st.versione);
        assert!(r.invio && !r.cambiato);
        assert_eq!(c.testo(), "123");
        // Un campo normale tiene le lettere.
        let mut t = CampoTesto::new();
        let v = t.prendi_fuoco(0).versione;
        assert!(t.ricevi("1a", (2, 2), v).stato.is_none());
        assert_eq!(t.testo(), "1a");
    }

    #[test]
    fn si_vede_col_testo_e_si_tocca() {
        use egui_kittest::Harness;
        use egui_kittest::kittest::Queryable;
        let mut c = CampoTesto::new();
        let v = c.prendi_fuoco(0).versione;
        c.ricevi("parola", (6, 6), v);
        assert_eq!(c.testo(), "parola");
        let mut toccato = false;
        let mut h = Harness::new_ui(|ui| {
            if c.mostra(ui, "Cerca nel documento").clicked() {
                toccato = true;
            }
        });
        h.get_by_value("parola").click();
        h.run();
        drop(h);
        assert!(toccato);
    }

    /// Lo stato della prova della ricerca: il campo e che cosa è stato toccato.
    #[derive(Default)]
    struct Ricerca {
        campo: CampoTesto,
        toccato: u32,
        svuotato: u32,
    }

    fn ricerca(ui: &mut Ui, r: &mut Ricerca) {
        ui.add_space(20.0);
        let risposta = r.campo.mostra_ricerca(ui, "Cerca nei documenti");
        if risposta.campo.clicked() {
            r.toccato += 1;
        }
        if risposta.svuota {
            r.svuotato += 1;
        }
    }

    #[test]
    fn la_ricerca_e_una_pillola_bianca_con_la_lente() {
        use crate::prova::{banco, colore_del_testo, forme, rettangolo_del_testo};
        use crate::tema;
        use egui_kittest::kittest::Queryable;
        let mut h = banco(ricerca, Ricerca::default());
        let campo = h.get_by_value("Cerca nei documenti").rect();
        assert_eq!(campo.height(), 52.0);
        let tutte = forme(&h);
        let pillola = egui::CornerRadius::same(26);
        assert!(tutte.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.fill == tema::foglio() && r.rect == campo && r.corner_radius == pillola)));
        assert_eq!(tutte.iter().filter(|s| matches!(s, egui::Shape::Rect(r) if r.blur_width > 0.0)).count(), 2, "due strati d'ombra");
        // La lente grigia a 18 dp dal bordo, il testo vuoto grigio 12 dp dopo.
        assert_eq!(colore_del_testo(&h, crate::icone::SEARCH), Some(tema::matita()));
        let lente = rettangolo_del_testo(&h, crate::icone::SEARCH).unwrap();
        let vuoto = rettangolo_del_testo(&h, "Cerca nei documenti").unwrap();
        assert!(lente.left() >= campo.left() + 18.0 && vuoto.left() >= campo.left() + 18.0 + 24.0 + 10.0, "{lente:?} {vuoto:?}");
        assert_eq!(colore_del_testo(&h, "Cerca nei documenti"), Some(tema::matita()));
        assert!(h.query_by_label("Svuota la ricerca").is_none(), "vuota, niente X");
        h.get_by_value("Cerca nei documenti").click();
        h.run_steps(2);
        assert_eq!(h.state().toccato, 1);
    }

    fn trova(ui: &mut Ui, r: &mut Ricerca) {
        ui.add_space(8.0);
        let conteggio = if r.campo.testo().is_empty() { "" } else { "2 di 5" };
        if r.campo.mostra_trova(ui, "Trova nel documento", conteggio).clicked() {
            r.toccato += 1;
        }
    }

    #[test]
    fn il_campo_di_trova_e_una_pillola_col_conteggio_a_destra() {
        use crate::prova::{banco, colore_del_testo, forme, rettangolo_del_testo};
        use crate::tema;
        use egui_kittest::kittest::Queryable;
        let mut stato = Ricerca::default();
        let v = stato.campo.prendi_fuoco(0).versione;
        stato.campo.ricevi("letto", (5, 5), v);
        let mut h = banco(trova, stato);
        let campo = h.get_by_value("letto").rect();
        assert_eq!(campo.height(), tema::PULSANTE);
        let tutte = forme(&h);
        let pillola = egui::CornerRadius::same(24);
        assert!(tutte.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.fill == tema::foglio() && r.rect == campo && r.corner_radius == pillola)));
        assert!(tutte.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.blur_width > 0.0)), "senza ombra");
        assert_eq!(colore_del_testo(&h, crate::icone::SEARCH), Some(tema::matita()));
        // Il conteggio grigio a destra, dentro la pillola, dopo il testo.
        let conteggio = h.get_by_label("2 di 5").rect();
        assert!(campo.contains_rect(conteggio), "{campo:?} {conteggio:?}");
        assert!((conteggio.right() - (campo.right() - 16.0)).abs() < 1.0, "{campo:?} {conteggio:?}");
        assert_eq!(colore_del_testo(&h, "2 di 5"), Some(tema::matita()));
        assert!(rettangolo_del_testo(&h, "letto").unwrap().right() < conteggio.left());
        // Col fuoco il cursore blu dopo il testo.
        assert!(tutte.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.fill == tema::blu() && r.rect.width() == 2.0)));
        h.get_by_value("letto").click();
        h.run_steps(2);
        assert_eq!(h.state().toccato, 1);
        // Vuoto: il testo grigio e niente conteggio.
        let h = banco(trova, Ricerca::default());
        assert_eq!(colore_del_testo(&h, "Trova nel documento"), Some(tema::matita()));
        assert!(h.query_by_label("2 di 5").is_none());
    }

    #[test]
    fn il_campo_sostituisci_e_una_pillola_con_la_matita() {
        use crate::prova::{banco, colore_del_testo, forme};
        use crate::tema;
        use egui_kittest::kittest::Queryable;
        fn sostituisci(ui: &mut Ui, r: &mut Ricerca) {
            ui.add_space(8.0);
            if r.campo.mostra_sostituisci(ui, "Sostituisci con").clicked() {
                r.toccato += 1;
            }
        }
        let mut h = banco(sostituisci, Ricerca::default());
        let campo = h.get_by_value("Sostituisci con").rect();
        assert_eq!(campo.height(), tema::PULSANTE);
        let pillola = egui::CornerRadius::same(24);
        assert!(
            forme(&h).iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.fill == tema::foglio() && r.rect == campo && r.corner_radius == pillola))
        );
        assert_eq!(colore_del_testo(&h, crate::icone::EDIT), Some(tema::matita()));
        assert_eq!(colore_del_testo(&h, crate::icone::SEARCH), None, "niente lente");
        assert_eq!(colore_del_testo(&h, "Sostituisci con"), Some(tema::matita()));
        h.get_by_value("Sostituisci con").click();
        h.run_steps(2);
        assert_eq!(h.state().toccato, 1);
    }

    /// Lo stato della prova della password: il campo, se si vede e che cosa è stato toccato.
    #[derive(Default)]
    struct Password {
        campo: CampoTesto,
        visibile: bool,
        toccato: u32,
    }

    fn password(ui: &mut Ui, p: &mut Password) {
        ui.add_space(8.0);
        let r = p.campo.mostra_segreto(ui, "Password", p.visibile);
        if r.campo.clicked() {
            p.toccato += 1;
        }
        if r.occhio {
            p.visibile = !p.visibile;
        }
    }

    #[test]
    fn la_password_si_vede_a_punti_e_l_occhio_la_mostra() {
        use crate::prova::{banco, forme};
        use crate::tema;
        use egui_kittest::kittest::Queryable;
        let mut stato = Password { campo: CampoTesto::segreto(), ..Password::default() };
        assert!(stato.campo.e_segreto());
        let v = stato.campo.prendi_fuoco(0).versione;
        stato.campo.ricevi("Zanzibar7", (9, 9), v);
        // Mai le lettere, nemmeno in `{:?}`.
        assert!(!format!("{:?}", stato.campo).contains("Zanzibar"));
        let mut h = banco(password, stato);
        let punti = "\u{2022}".repeat(9);
        let testi: Vec<String> = forme(&h)
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                _ => None,
            })
            .collect();
        assert!(testi.contains(&punti) && !testi.iter().any(|t| t.contains("Zanzibar")), "{testi:?}");
        // Nell'accessibilità i punti, col bordo blu del fuoco.
        let campo = h.get_by_value(&punti).rect();
        assert_eq!(campo.height(), 52.0);
        assert!(forme(&h).iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.stroke.color == tema::blu() && r.rect == campo)));
        // L'occhio mostra le lettere, poi le nasconde di nuovo.
        h.get_by_label(MOSTRA).click();
        h.run_steps(2);
        assert!(h.state().visibile);
        assert!(forme(&h).iter().any(|s| matches!(s, egui::Shape::Text(t) if t.galley.text() == "Zanzibar7")));
        h.get_by_label(NASCONDI).click();
        h.run_steps(2);
        assert!(!h.state().visibile);
        assert_eq!(h.state().toccato, 0, "l'occhio non è un tocco sul campo");
        h.get_by_value(&punti).click();
        h.run_steps(2);
        assert_eq!(h.state().toccato, 1);
    }

    #[test]
    fn col_testo_la_ricerca_ha_la_x_per_svuotarla() {
        use crate::prova::{banco, colore_del_testo};
        use crate::tema;
        use egui_kittest::kittest::Queryable;
        let mut stato = Ricerca::default();
        let v = stato.campo.prendi_fuoco(0).versione;
        stato.campo.ricevi("turno", (5, 5), v);
        let mut h = banco(ricerca, stato);
        assert_eq!(colore_del_testo(&h, "turno"), Some(tema::inchiostro()));
        let x = h.get_by_label("Svuota la ricerca");
        assert!(h.get_by_value("turno").rect().contains_rect(x.rect()));
        x.click();
        h.run_steps(2);
        assert_eq!((h.state().svuotato, h.state().toccato), (1, 0), "la X non è un tocco sul campo");
    }
}
