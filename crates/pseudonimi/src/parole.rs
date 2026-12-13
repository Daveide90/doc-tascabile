//! Le parole del testo: i pezzi fatti di lettere e cifre, ognuno con una chiave corta per
//! confrontarlo con gli indizi («nato», «tel», «via») senza badare a maiuscole e accenti. Tutti
//! gli scanner lavorano su queste parole, calcolate una volta sola: così un testo di un mega si
//! analizza in tempi lineari.

use std::sync::OnceLock;

/// Quanti byte ha al massimo la chiave di una parola. Una parola più lunga non ha chiave: nessun
/// indizio è così lungo.
const BYTE_CHIAVE: usize = 24;

/// Una parola: `da..a` in byte, su confini di carattere; la sua chiave sta in
/// `Testo::chiavi[chiave_da..chiave_da + lunghezza_chiave]`.
#[derive(Clone, Copy)]
pub(crate) struct Parola {
    pub da: usize,
    pub a: usize,
    chiave_da: usize,
    /// 0 quando la parola non ha chiave (troppo lunga, o con lettere fuori dall'alfabeto latino).
    lunghezza_chiave: u8,
    /// La parola è fatta solo di cifre ASCII.
    cifre: bool,
}

/// Quanti caratteri distingue il filtro: le 26 lettere minuscole e le 10 cifre.
const CARATTERI_DEL_FILTRO: usize = 36;

/// Un filtro veloce sulla prima parola degli indizi: per ogni coppia dei primi due caratteri
/// (lettere o cifre) le lunghezze possibili. Scarta in un passo quasi tutte le parole del testo
/// prima di confrontarle con decine di indizi: le prove girano senza ottimizzazioni, e un testo
/// di un mega ha 150.000 parole.
pub(crate) struct Filtro([[u32; CARATTERI_DEL_FILTRO + 1]; CARATTERI_DEL_FILTRO]);

impl Filtro {
    /// Il posto di un carattere di una chiave nella tabella.
    const fn indice(b: u8) -> Option<usize> {
        match b {
            b'a'..=b'z' => Some((b - b'a') as usize),
            b'0'..=b'9' => Some(26 + (b - b'0') as usize),
            _ => None,
        }
    }

    /// Il filtro di `parole` (chiavi: minuscole ASCII e cifre).
    pub const fn da_parole(parole: &[&str]) -> Filtro {
        let mut f = [[0u32; CARATTERI_DEL_FILTRO + 1]; CARATTERI_DEL_FILTRO];
        let mut i = 0;
        while i < parole.len() {
            if let Some((prima, seconda, bit)) = Filtro::posto(parole[i].as_bytes()) {
                f[prima][seconda] |= bit;
            }
            i += 1;
        }
        Filtro(f)
    }

    /// Il filtro delle ultime parole di `sequenze`.
    pub const fn da_ultime(sequenze: &[&[&str]]) -> Filtro {
        let mut f = [[0u32; CARATTERI_DEL_FILTRO + 1]; CARATTERI_DEL_FILTRO];
        let mut i = 0;
        while i < sequenze.len() {
            let s = sequenze[i];
            if !s.is_empty()
                && let Some((prima, seconda, bit)) = Filtro::posto(s[s.len() - 1].as_bytes())
            {
                f[prima][seconda] |= bit;
            }
            i += 1;
        }
        Filtro(f)
    }

    /// Un filtro che non ammette niente, da riempire con [`Filtro::aggiungi`].
    pub fn vuoto() -> Filtro {
        Filtro([[0u32; CARATTERI_DEL_FILTRO + 1]; CARATTERI_DEL_FILTRO])
    }

    /// Aggiunge una chiave al filtro.
    pub fn aggiungi(&mut self, chiave: &str) {
        if let Some((prima, seconda, bit)) = Filtro::posto(chiave.as_bytes()) {
            self.0[prima][seconda] |= bit;
        }
    }

    /// Dove sta una parola nella tabella: primo carattere, secondo carattere (l'ultimo posto se
    /// non c'è o non è una lettera né una cifra), bit della lunghezza.
    const fn posto(b: &[u8]) -> Option<(usize, usize, u32)> {
        if b.is_empty() || b.len() >= 32 {
            return None;
        }
        let Some(prima) = Filtro::indice(b[0]) else { return None };
        let seconda = if b.len() > 1 {
            match Filtro::indice(b[1]) {
                Some(s) => s,
                None => CARATTERI_DEL_FILTRO,
            }
        } else {
            CARATTERI_DEL_FILTRO
        };
        Some((prima, seconda, 1 << b.len()))
    }

    /// `chiave` può essere la prima parola di un indizio.
    pub fn ammette(&self, chiave: &str) -> bool {
        match Filtro::posto(chiave.as_bytes()) {
            Some((prima, seconda, bit)) => self.0[prima][seconda] & bit != 0,
            None => false,
        }
    }
}

/// Le etichette che precedono un valore («tel.», «C.F.», «P.IVA»), sequenze di chiavi, col
/// filtro delle loro ultime parole: si cercano solo se la parola prima del valore può chiuderne
/// una.
pub(crate) struct Etichette {
    sequenze: &'static [&'static [&'static str]],
    ultime: Filtro,
}

impl Etichette {
    /// Le etichette `sequenze`, col filtro calcolato quando si compila.
    pub const fn nuove(sequenze: &'static [&'static [&'static str]]) -> Etichette {
        Etichette { sequenze, ultime: Filtro::da_ultime(sequenze) }
    }
}

/// Un elenco di chiavi lungo (centinaia di parole) in cui si cerca spesso: ordinato la prima
/// volta che serve, poi ricerca binaria.
pub(crate) struct Elenco {
    voci: &'static [&'static str],
    ordinate: OnceLock<Vec<&'static str>>,
}

impl Elenco {
    /// L'elenco di `voci`; l'ordinamento si fa alla prima ricerca.
    pub const fn nuovo(voci: &'static [&'static str]) -> Elenco {
        Elenco { voci, ordinate: OnceLock::new() }
    }

    /// `chiave` è nell'elenco.
    pub fn contiene(&self, chiave: &str) -> bool {
        let ordinate = self.ordinate.get_or_init(|| {
            let mut v = self.voci.to_vec();
            v.sort_unstable();
            v.dedup();
            v
        });
        ordinate.binary_search(&chiave).is_ok()
    }
}

/// Un carattere che fa parte di una parola: lettere, cifre e segni combinanti (l'accento scritto
/// a parte dopo la lettera).
pub(crate) fn di_parola(c: char) -> bool {
    c.is_alphanumeric() || combinante(c)
}

/// Uno spazio dentro un numero: quello normale, il non separabile (U+00A0, U+202F) e il fine
/// (U+2009) che Word mette da solo, il tab.
pub(crate) fn spazio(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\t')
}

/// Un trattino dentro un numero: quello normale e quelli tipografici (U+2010, U+2011 non
/// separabile, U+2012, U+2013 lungo, che Word mette al posto di « - »).
pub(crate) fn trattino(c: char) -> bool {
    matches!(c, '-' | '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}')
}

/// I segni combinanti più comuni: accenti e diacritici scritti dopo la lettera.
pub(crate) fn combinante(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

/// Il carattere della chiave: lettere latine in minuscolo senza accento, cifre. `None` per tutto
/// il resto.
fn piega_in_chiave(c: char) -> Option<u8> {
    if c.is_ascii_alphanumeric() {
        return Some(c.to_ascii_lowercase() as u8);
    }
    let b = match c {
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'À' | 'Á' | 'Â' | 'Ä' | 'Ã' | 'Å' => b'a',
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => b'e',
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => b'i',
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'Ò' | 'Ó' | 'Ô' | 'Ö' | 'Õ' => b'o',
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => b'u',
        'ñ' | 'Ñ' => b'n',
        'ç' | 'Ç' => b'c',
        '°' | 'º' => b'o',
        _ => return None,
    };
    Some(b)
}

/// La chiave di una parola sola (come [`Testo::chiave`]), senza dividere un testo: "" se la
/// parola non ne ha una.
pub(crate) fn chiave_di(parola: &str) -> String {
    let mut chiave = String::with_capacity(parola.len());
    for c in parola.chars() {
        match piega_in_chiave(c) {
            Some(b) if chiave.len() < BYTE_CHIAVE => chiave.push(char::from(b)),
            None if combinante(c) => {}
            _ => return String::new(),
        }
    }
    chiave
}

/// Un carattere in minuscolo quando il minuscolo è un carattere solo; se no resta com'è. Serve
/// ai confronti «senza badare a maiuscole» senza cambiare le posizioni in byte.
pub(crate) fn piega(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    let mut minuscole = c.to_lowercase();
    match (minuscole.next(), minuscole.next()) {
        (Some(m), None) => m,
        _ => c,
    }
}

/// L'ago `ago` sta in `s` a partire da `da`, senza badare alle maiuscole, con ogni spazio
/// dell'ago che vale uno o più spazi del testo (non gli a capo: un nome a fine riga e uno a inizio
/// della riga dopo sono di solito due cose diverse) e i due apostrofi uguali. La fine. `ago` ha
/// gli spazi già ridotti a uno (vedi [`spazi_ridotti`]).
pub(crate) fn combacia(s: &str, da: usize, ago: &str) -> Option<usize> {
    let mut senza_tetto = usize::MAX;
    combacia_contando(s, da, ago, &mut senza_tetto)
}

/// Come [`combacia`], togliendo da `passi` un passo per ogni carattere guardato: a zero si
/// ferma senza trovare.
fn combacia_contando(s: &str, da: usize, ago: &str, passi: &mut usize) -> Option<usize> {
    // I segni combinanti scritti a parte si saltano da tutte e due le parti («Nicolo\u{300}»).
    let confronto = per_confronto;
    let mut testo = s.get(da..)?.char_indices().peekable();
    for c in ago.chars().filter(|&c| !combinante(c)) {
        *passi = passi.checked_sub(1)?;
        if c == ' ' {
            let mut spazi = 0;
            while testo.next_if(|&(_, x)| x.is_whitespace() && x != '\n' && x != '\r').is_some() {
                spazi += 1;
            }
            if spazi == 0 {
                return None;
            }
        } else {
            let (_, x) = testo.next()?;
            if confronto(x) != confronto(c) {
                return None;
            }
            while testo.next_if(|&(_, x)| combinante(x)).is_some() {}
        }
    }
    Some(testo.peek().map_or(s.len(), |&(k, _)| da + k))
}

/// Un carattere come si confronta nelle occorrenze: senza maiuscole e senza accento (revisione
/// del 12/12, B2: «Nicolò» e «NICOLO»), coi due apostrofi uguali.
fn per_confronto(c: char) -> char {
    match c {
        '’' => '\'',
        c => piega_in_chiave(c).map_or_else(|| piega(c), char::from),
    }
}

/// `s` con ogni fila di spazi (anche a capo) ridotta a uno spazio solo, e senza spazi ai lati.
pub(crate) fn spazi_ridotti(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Tutte le occorrenze di `ago` in `testo`, da sinistra, mai sovrapposte: senza badare alle
/// maiuscole, con gli spazi elastici di [`combacia`], e intere (se l'ago comincia o finisce con
/// una lettera o una cifra, il testo prima o dopo non ne ha una attaccata). Il lavoro ha un tetto
/// lineare (16 passi per byte del testo): un ago lungo su un testo ripetitivo fatto apposta
/// («a a a a ...») si ferma lì, e le occorrenze oltre restano da toccare a mano.
pub(crate) fn occorrenze(testo: &str, ago: &str) -> Vec<(usize, usize)> {
    let ago = spazi_ridotti(ago);
    let Some(prima) = ago.chars().next().map(per_confronto) else { return Vec::new() };
    let inizio_di_parola = ago.chars().next().is_some_and(di_parola);
    let fine_di_parola = ago.chars().next_back().is_some_and(di_parola);
    let mut passi = testo.len().saturating_mul(16).saturating_add(100_000);
    let mut trovate = Vec::new();
    let mut da_qui = 0;
    let mut precedente: Option<char> = None;
    for (i, c) in testo.char_indices() {
        let prima_ok = !inizio_di_parola || precedente.is_none_or(|p| !di_parola(p));
        precedente = Some(c);
        if i < da_qui || per_confronto(c) != prima || !prima_ok {
            continue;
        }
        if passi == 0 {
            break;
        }
        if let Some(a) = combacia_contando(testo, i, &ago, &mut passi)
            && (!fine_di_parola || testo[a..].chars().next().is_none_or(|d| !di_parola(d)))
        {
            trovate.push((i, a));
            da_qui = a;
        }
    }
    trovate
}

/// `testo` tagliato a `massimo` byte, indietro fino a un confine di carattere.
pub(crate) fn taglia(testo: &str, massimo: usize) -> &str {
    if testo.len() <= massimo {
        return testo;
    }
    let mut fine = massimo;
    while !testo.is_char_boundary(fine) {
        fine -= 1;
    }
    &testo[..fine]
}

/// Il confine di carattere più vicino a `byte` andando indietro (e mai oltre la fine).
pub(crate) fn confine_prima(testo: &str, byte: usize) -> usize {
    let mut i = byte.min(testo.len());
    while !testo.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Il confine di carattere più vicino a `byte` andando avanti (e mai oltre la fine).
pub(crate) fn confine_dopo(testo: &str, byte: usize) -> usize {
    let mut i = byte.min(testo.len());
    while !testo.is_char_boundary(i) {
        i += 1;
    }
    i
}

/// Le parole di `testo`, in ordine, e le loro chiavi una dopo l'altra (solo lettere ASCII e
/// cifre).
fn parole(testo: &str) -> (Vec<Parola>, String) {
    let mut risultato = Vec::with_capacity(testo.len() / 6);
    let mut chiavi = String::with_capacity(testo.len());
    let byte = testo.as_bytes();
    // Il carattere in `i` e la sua lunghezza: per l'ASCII, che è quasi tutto il testo, senza
    // decodificare.
    let carattere = |i: usize| -> (char, usize) {
        if byte[i] < 0x80 {
            (char::from(byte[i]), 1)
        } else {
            let c = testo[i..].chars().next().unwrap_or(' ');
            (c, c.len_utf8())
        }
    };
    // I controlli sui byte sono confronti scritti qui e non chiamate di metodo: senza
    // ottimizzazioni ogni chiamata costa, e qui si passa da ogni byte del testo.
    let mut i = 0;
    while i < byte.len() {
        // Fuori dalle parole.
        let b = byte[i];
        if b < 0x80 {
            if !matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9') {
                i += 1;
                continue;
            }
        } else {
            let (c, lunghezza) = carattere(i);
            if !di_parola(c) {
                i += lunghezza;
                continue;
            }
        }
        // Una parola, fino al primo carattere che non ne fa parte.
        let da = i;
        let mut chiave = [0u8; BYTE_CHIAVE];
        let mut n = 0;
        let mut valida = true;
        let mut cifre = true;
        while i < byte.len() {
            let b = byte[i];
            if b < 0x80 {
                let minuscola = match b {
                    b'0'..=b'9' => b,
                    b'a'..=b'z' => {
                        cifre = false;
                        b
                    }
                    b'A'..=b'Z' => {
                        cifre = false;
                        b | 0x20
                    }
                    _ => break,
                };
                if n < BYTE_CHIAVE {
                    chiave[n] = minuscola;
                    n += 1;
                } else {
                    valida = false;
                }
                i += 1;
            } else {
                let (c, lunghezza) = carattere(i);
                if !di_parola(c) {
                    break;
                }
                cifre = false;
                match piega_in_chiave(c) {
                    Some(k) if n < BYTE_CHIAVE => {
                        chiave[n] = k;
                        n += 1;
                    }
                    None if combinante(c) => {}
                    _ => valida = false,
                }
                i += lunghezza;
            }
        }
        let chiave = if valida { std::str::from_utf8(&chiave[..n]).unwrap_or("") } else { "" };
        let chiave_da = chiavi.len();
        chiavi.push_str(chiave);
        risultato.push(Parola { da, a: i, chiave_da, lunghezza_chiave: chiave.len() as u8, cifre });
    }
    (risultato, chiavi)
}

/// Il testo con le sue parole: il contesto di tutti gli scanner.
pub(crate) struct Testo<'a> {
    pub s: &'a str,
    pub parole: Vec<Parola>,
    chiavi: String,
}

impl<'a> Testo<'a> {
    /// Il testo `s` diviso in parole, con le chiavi.
    pub fn nuovo(s: &'a str) -> Testo<'a> {
        let (parole, chiavi) = parole(s);
        Testo { s, parole, chiavi }
    }

    /// Quante parole.
    pub fn quante(&self) -> usize {
        self.parole.len()
    }

    /// Gli indici delle parole che il filtro ammette, in ordine: una passata stretta sulle
    /// chiavi, così ogni scanner guarda solo le parole che possono cominciare un suo indizio.
    pub fn indici(&self, filtro: &Filtro) -> Vec<usize> {
        let [v] = self.indici_di([filtro]);
        v
    }

    /// Come [`Testo::indici`] per più filtri in una passata sola: un indice per filtro.
    pub fn indici_di<const N: usize>(&self, filtri: [&Filtro; N]) -> [Vec<usize>; N] {
        let chiavi = self.chiavi.as_bytes();
        let mut v: [Vec<usize>; N] = std::array::from_fn(|_| Vec::new());
        for (i, p) in self.parole.iter().enumerate() {
            let n = usize::from(p.lunghezza_chiave);
            if n == 0 || n >= 32 {
                continue;
            }
            let Some(riga) = Filtro::indice(chiavi[p.chiave_da]) else { continue };
            let seconda = if n > 1 { Filtro::indice(chiavi[p.chiave_da + 1]).unwrap_or(CARATTERI_DEL_FILTRO) } else { CARATTERI_DEL_FILTRO };
            let bit = 1u32 << n;
            for (k, filtro) in filtri.iter().enumerate() {
                if filtro.0[riga][seconda] & bit != 0 {
                    v[k].push(i);
                }
            }
        }
        v
    }

    /// La chiave della parola `i`: in minuscolo e senza accenti («Località» → «localita»), ""
    /// se la parola non ha chiave o `i` è fuori.
    pub fn chiave(&self, i: usize) -> &str {
        match self.parole.get(i) {
            Some(p) => self.chiavi.get(p.chiave_da..p.chiave_da + usize::from(p.lunghezza_chiave)).unwrap_or(""),
            None => "",
        }
    }

    /// Il testo della parola `i`.
    pub fn parola(&self, i: usize) -> &'a str {
        self.parole.get(i).map(|p| &self.s[p.da..p.a]).unwrap_or("")
    }

    /// Quello che c'è fra la parola `i` e la successiva (fino alla fine del testo se è l'ultima).
    pub fn colla_dopo(&self, i: usize) -> &'a str {
        let Some(p) = self.parole.get(i) else { return "" };
        let fine = self.parole.get(i + 1).map(|q| q.da).unwrap_or(self.s.len());
        &self.s[p.a..fine]
    }

    /// Quello che c'è fra la parola precedente e la parola `i` (dall'inizio del testo se è la
    /// prima).
    pub fn colla_prima(&self, i: usize) -> &'a str {
        let Some(p) = self.parole.get(i) else { return "" };
        let inizio = if i == 0 { 0 } else { self.parole[i - 1].a };
        &self.s[inizio..p.da]
    }

    /// La parola `i` comincia con una maiuscola.
    pub fn maiuscola(&self, i: usize) -> bool {
        self.parola(i).chars().next().is_some_and(char::is_uppercase)
    }

    /// La parola `i` è fatta solo di cifre ASCII.
    pub fn cifre(&self, i: usize) -> bool {
        self.parole.get(i).is_some_and(|p| p.cifre)
    }

    /// L'indice della prima parola che comincia a `byte` o dopo.
    pub fn indice_da(&self, byte: usize) -> usize {
        self.parole.partition_point(|p| p.da < byte)
    }

    /// Le parole da `i` in poi sono `sequenza` (chiavi), unite da una colla corta senza a capo
    /// (spazi, punti, barre, apostrofi: «dott.ssa», «nato/a», «d.d.n»). L'indice dell'ultima.
    pub fn segue(&self, i: usize, sequenza: &[&str]) -> Option<usize> {
        if sequenza.is_empty() || i + sequenza.len() > self.parole.len() {
            return None;
        }
        for (k, attesa) in sequenza.iter().enumerate() {
            if self.chiave(i + k) != *attesa {
                return None;
            }
            if k > 0 && !colla_di_sequenza(self.colla_prima(i + k), self.parola(i + k - 1)) {
                return None;
            }
        }
        Some(i + sequenza.len() - 1)
    }

    /// Le parole che finiscono a `j` sono `sequenza`, con la colla di [`Testo::segue`]. L'indice
    /// della prima.
    pub fn finisce_con(&self, j: usize, sequenza: &[&str]) -> Option<usize> {
        let n = sequenza.len();
        if n == 0 || j + 1 < n || j >= self.parole.len() {
            return None;
        }
        let i = j + 1 - n;
        self.segue(i, sequenza).map(|_| i)
    }

    /// Subito prima della parola `i` c'è una delle `etichette` («C.F.:», «tel.», «P.IVA n.»):
    /// in mezzo solo la colla di un'etichetta (spazi, «:», «.», al più un a capo) e al più due
    /// riempitivi come «n.», «nr», «numero».
    pub fn etichetta_prima(&self, i: usize, etichette: &Etichette) -> bool {
        let mut j = i;
        for _ in 0..3 {
            if j == 0 || j > self.parole.len() || !colla_di_etichetta(self.colla_prima(j), 8) {
                return false;
            }
            let k = j - 1;
            let ultima = self.chiave(k);
            if etichette.ultime.ammette(ultima) && etichette.sequenze.iter().any(|e| e.last() == Some(&ultima) && self.finisce_con(k, e).is_some()) {
                return true;
            }
            if !RIEMPITIVI.contains(&ultima) {
                return false;
            }
            j = k;
        }
        false
    }
}

/// Le parole che possono stare fra un'etichetta e il suo valore («tel. n. 335...», «P.IVA IT
/// 0123...», «cartella nº 12»).
const RIEMPITIVI: &[&str] = &["n", "nr", "num", "numero", "no", "it"];

/// La colla fra le parole di un indizio fatto di più parole: al più 3 byte di spazi, punti,
/// barre e apostrofi, senza a capo. Un punto seguito da uno spazio vale solo dopo
/// un'abbreviazione di al più tre lettere («Cod. Fisc.», «P. IVA»): dopo una parola intera è la
/// fine di una frase («è nato. Il 3/12 ...» non è «nato il»).
fn colla_di_sequenza(colla: &str, parola_prima: &str) -> bool {
    let ammessa = !colla.is_empty() && colla.len() <= 3 && colla.chars().all(|c| matches!(c, ' ' | '\t' | '.' | '/' | '\'' | '’' | '\u{a0}'));
    let fine_frase = colla.contains('.') && colla.contains([' ', '\t', '\u{a0}']) && parola_prima.chars().count() > 3;
    ammessa && !fine_frase
}

/// La colla fra un indizio e il valore che segue: spazi e segni come «:», «.», «=», «n°», al
/// più `massimo` byte e al più un a capo.
pub(crate) fn colla_di_etichetta(colla: &str, massimo: usize) -> bool {
    colla.len() <= massimo
        && colla.chars().filter(|&c| c == '\n').count() <= 1
        && colla.chars().all(|c| matches!(c, ' ' | '\t' | '\r' | '\n' | '\u{a0}' | ':' | '.' | '=' | '-' | '#' | '°' | 'º' | '(' | ')' | '/' | '+'))
}

#[cfg(test)]
mod test {
    use super::*;

    fn testi(t: &Testo) -> Vec<String> {
        (0..t.quante()).map(|i| t.parola(i).to_string()).collect()
    }

    #[test]
    fn le_parole_sono_lettere_e_cifre() {
        let t = Testo::nuovo("Il sig. D'Angelo, 75 anni: SpO2 98%.");
        assert_eq!(testi(&t), ["Il", "sig", "D", "Angelo", "75", "anni", "SpO2", "98"]);
    }

    #[test]
    fn la_chiave_non_bada_a_maiuscole_e_accenti() {
        let t = Testo::nuovo("LOCALITÀ Teléfono Nicolo\u{300} 東京");
        assert_eq!(t.chiave(0), "localita");
        assert_eq!(t.chiave(1), "telefono");
        assert_eq!(t.chiave(2), "nicolo");
        assert_eq!(t.chiave(3), "");
    }

    #[test]
    fn chiave_di_da_la_stessa_chiave_delle_parole() {
        for parola in ["LOCALITÀ", "Teléfono", "Nicolo\u{300}", "東京", "abc123", &"a".repeat(30), ""] {
            let t = Testo::nuovo(parola);
            assert_eq!(chiave_di(parola), t.chiave(0), "{parola:?}");
        }
    }

    #[test]
    fn una_parola_troppo_lunga_non_ha_chiave() {
        let lunga = "a".repeat(40);
        let t = Testo::nuovo(&lunga);
        assert_eq!(t.quante(), 1);
        assert_eq!(t.chiave(0), "");
    }

    #[test]
    fn segue_riconosce_gli_indizi_di_piu_parole() {
        let t = Testo::nuovo("la dott.ssa Bianchi, nato/a il 3/4/1950");
        assert_eq!(t.segue(1, &["dott", "ssa"]), Some(2));
        assert_eq!(t.segue(4, &["nato", "a", "il"]), Some(6));
        assert_eq!(t.finisce_con(6, &["nato", "a", "il"]), Some(4));
        assert_eq!(t.segue(0, &["la", "dott"]), Some(1));
        assert_eq!(t.segue(3, &["bianchi", "nato"]), None, "la virgola non è colla di un indizio");
    }

    #[test]
    fn il_filtro_ammette_le_prime_parole_e_quasi_nient_altro() {
        const F: Filtro = Filtro::da_parole(&["dott", "dr", "n", "nato"]);
        for sì in ["dott", "dr", "n", "nato"] {
            assert!(F.ammette(sì), "{sì}");
        }
        for no in ["dl", "da", "nota", "dottt", "", "3", "Dott", "nn"] {
            assert!(!F.ammette(no), "{no}");
        }
    }

    #[test]
    fn taglia_e_i_confini_non_spezzano_un_carattere() {
        let s = "aè";
        assert_eq!(taglia(s, 2), "a");
        assert_eq!(taglia(s, 10), s);
        assert_eq!(confine_prima(s, 2), 1);
        assert_eq!(confine_dopo(s, 2), 3);
        assert_eq!(confine_dopo(s, 99), 3);
    }
}
