//! Le prove di robustezza: qualche migliaio di testi strani da un generatore deterministico
//! (niente crate in più), con le invarianti di tutte le funzioni pubbliche; e i tempi su un mega
//! di testo, anche di testi fatti apposta per far crescere i costi.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::prove_referto::REFERTO;
use crate::revisione::chiave;
use crate::{Mappa, Pseudonimizzato, Revisione, Tipo, Trovato, cerca, residui, residui_con_la_mappa, rimetti};

/// Un generatore xorshift64*: sempre gli stessi numeri, quindi sempre gli stessi testi.
struct Casuale(u64);

impl Casuale {
    fn prossimo(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn fino_a(&mut self, n: usize) -> usize {
        (self.prossimo() % n as u64) as usize
    }
}

/// I pezzi dei testi strani: dati veri (inventati), indizi, segnaposto e loro storpiature,
/// spazi di ogni tipo, NUL, emoji, accenti combinati, scritture da destra a sinistra, lettere
/// il cui minuscolo cambia lunghezza.
const PEZZI: &[&str] = &[
    "Paziente ",
    "paziente ",
    "Sig. ",
    "Dott.ssa ",
    "Mario ",
    "Rossi",
    "ROSSI ",
    "De Luca",
    "D'Angelo",
    "nato il ",
    "nata a Roma il ",
    "01/01/1980",
    "3 marzo 1950",
    "C.F. ",
    "RSSMRA80A01H501U",
    "RSSMRA80A01H501X",
    "VRDGLI85P63A944W",
    "P.IVA ",
    "01234567897",
    "IBAN ",
    "IT60X0542811101000000123456",
    "IT60 X054 2811 1010 0000 0123 456",
    "80380 00050 00123 45678",
    "tel. ",
    "335 1234567",
    "+39 06 1234567",
    "+44 20 7946 0958",
    "mario.rossi@esempio.it",
    "@",
    "Via ",
    "via ",
    "Roma 12",
    ", 00184 Roma (RM)",
    "per via orale",
    "residente a ",
    "Milano",
    "cartella clinica n. ",
    "2026/012345",
    "Hb 13,5 g/dL",
    "PLT 250.000/mm3",
    "12/03/2026",
    "ore 08:30",
    "[NOME_1]",
    "[nome 2]",
    "[ DATO-3 ]",
    r"\[NOME\_1\]",
    "**[TELEFONO_1]**",
    "[NOME_99]",
    "[",
    "]",
    "\\",
    " ",
    "  ",
    "\n",
    "\r\n",
    "\t",
    "\u{a0}",
    "\0",
    ".",
    ",",
    ":",
    "-",
    "/",
    "'",
    "’",
    "😀",
    "👩\u{200d}⚕️",
    "e\u{301}",
    "Nicolò",
    "مرحبا بالعالم",
    "שלום",
    "東京",
    "İstanbul",
    "ß",
    "ﬁ",
    "\u{212a}",
    "\u{feff}",
    "\u{202e}",
    "0",
    "39",
    "8",
    "a",
    "Z",
    "€",
    "=",
    ")",
    "\u{2013}",
    "\u{202f}",
    "Sant'",
    "G. ",
    "1° ",
];

/// I pezzi che aprono un link (revisione del 12/12, M9): più rari degli altri, perché un
/// segnaposto che cade in un link non torna valore e il testo non torna uguale.
const PEZZI_DEI_LINK: &[&str] = &["](", "://", "https://esempio.invalid/", "www.", "href=\"", "src='"];

/// Un testo strano.
fn testo_strano(c: &mut Casuale) -> String {
    let n = c.fino_a(50);
    let mut s = String::new();
    for _ in 0..n {
        if c.fino_a(8) == 0 {
            // Un carattere qualsiasi di Unicode.
            if let Some(ch) = char::from_u32((c.prossimo() % 0x11_0000) as u32) {
                s.push(ch);
            }
        } else if c.fino_a(60) == 0 {
            s.push_str(PEZZI_DEI_LINK[c.fino_a(PEZZI_DEI_LINK.len())]);
        } else {
            s.push_str(PEZZI[c.fino_a(PEZZI.len())]);
        }
    }
    s
}

/// I trovati sono in ordine, mai sovrapposti, non vuoti, dentro il testo e su confini di
/// carattere.
fn controlla(testo: &str, trovati: &[Trovato]) {
    for t in trovati {
        assert!(t.da < t.a && t.a <= testo.len(), "{t:?} su {} byte", testo.len());
        assert!(testo.is_char_boundary(t.da) && testo.is_char_boundary(t.a), "{t:?}");
    }
    for w in trovati.windows(2) {
        assert!(w[0].a <= w[1].da, "{:?} {:?}", w[0], w[1]);
    }
}

/// Il testo che il ritorno deve ridare, e quanti segnaposto restano nei link: quello di partenza
/// con ogni scelta scritta come il valore della voce che il testo pronto ha in quel punto (per
/// i valori non nomi la prima occorrenza del valore; per i nomi la forma più lunga della persona,
/// D1), tranne le scelte il cui segnaposto nel testo pronto cade dentro un indirizzo web o un
/// link, che restano segnaposto (revisione del 12/12, M9). Controlla anche che in ogni punto ci
/// sia un segnaposto del tipo della scelta, e che per i valori non nomi la voce sia quella del
/// valore. È esattamente il testo di partenza quando ogni valore e ogni persona sono scritti
/// sempre allo stesso modo e nessun segnaposto cade in un link.
fn atteso(r: &Revisione, p: &Pseudonimizzato) -> (String, usize) {
    let testo = r.testo();
    let voci: HashMap<(Tipo, u32), &str> = p.mappa.voci().iter().map(|v| ((v.tipo(), v.numero()), v.valore())).collect();
    let zone = crate::ritorno::zone_dei_link(&p.testo);
    let mut prima: HashMap<(Tipo, String), &str> = HashMap::new();
    let mut uscita = String::new();
    let mut fatto = 0;
    let mut nel_pronto = 0;
    let mut nei_link = 0;
    for s in r.scelte() {
        let valore = &testo[s.da..s.a];
        let prima_scrittura = *prima.entry((s.tipo, chiave(s.tipo, valore))).or_insert(valore);
        uscita.push_str(&testo[fatto..s.da]);
        nel_pronto += s.da - fatto;
        let fine = p.testo[nel_pronto..].find(']').map_or(p.testo.len(), |k| nel_pronto + k + 1);
        let segnaposto = &p.testo[nel_pronto..fine];
        let letto = crate::segnaposto::leggi_esatto(segnaposto);
        assert_eq!(letto.map(|(tipo, _)| tipo), Some(s.tipo), "{segnaposto:?} per un {:?}", s.tipo);
        let rimesso = letto.and_then(|k| voci.get(&k).copied()).unwrap_or("");
        if s.tipo != Tipo::Nome {
            assert_eq!(rimesso, prima_scrittura);
        }
        if crate::ritorno::nel_link(&zone, nel_pronto, fine) {
            uscita.push_str(segnaposto);
            nei_link += 1;
        } else {
            uscita.push_str(rimesso);
        }
        nel_pronto = fine;
        fatto = s.a;
    }
    uscita.push_str(&testo[fatto..]);
    (uscita, nei_link)
}

/// Tutte le invarianti su una revisione: scelte in regola, ritorno che ridà il testo, mappa che
/// va e torna dal JSON.
fn controlla_revisione(r: &Revisione, adesso: u64) -> Pseudonimizzato {
    controlla(r.testo(), r.scelte());
    let p = r.pseudonimizza(adesso);
    let ritorno = rimetti(&p.testo, &p.mappa);
    let (testo_atteso, nei_link) = atteso(r, &p);
    assert_eq!(ritorno.testo, testo_atteso, "testo {:?}", r.testo());
    assert_eq!(ritorno.rimessi + nei_link, r.scelte().len());
    assert!(ritorno.sconosciuti.is_empty(), "{:?} in {:?}", ritorno.sconosciuti, p.testo);
    assert!(ritorno.mai_tornati.is_empty());
    assert_eq!(Mappa::da_json(&p.mappa.in_json()).as_ref(), Ok(&p.mappa));
    controlla(&p.testo, &residui(&p.testo));
    controlla(&p.testo, &residui_con_la_mappa(&p.testo, &p.mappa));
    p
}

#[test]
fn migliaia_di_testi_strani_rispettano_le_invarianti() {
    let _turno = una_alla_volta();
    let mut c = Casuale(0x5EED_1234_ABCD_0042);
    for _ in 0..3000 {
        let testo = testo_strano(&mut c);
        controlla(&testo, &cerca(&testo));
        controlla(&testo, &residui(&testo));
        let mut r = Revisione::nuova(&testo).expect("testo corto");
        controlla_revisione(&r, c.prossimo());
        // Tocchi e selezioni a caso, anche fuori dal testo e in mezzo ai caratteri.
        for _ in 0..4 {
            let n = testo.len() + 3;
            match c.fino_a(5) {
                0 => r.tocca(c.fino_a(n)),
                1 => r.tocca(usize::MAX),
                2 => r.aggiungi(c.fino_a(n), c.fino_a(n), Tipo::TUTTI[c.fino_a(Tipo::TUTTI.len())]),
                3 => r.aggiungi(usize::MAX, 0, Tipo::Altro),
                _ => {
                    let da = c.fino_a(n);
                    r.aggiungi(da, da + c.fino_a(40), Tipo::Nome);
                }
            }
            controlla_revisione(&r, 0);
        }
    }
}

#[test]
fn quando_ogni_valore_e_scritto_allo_stesso_modo_il_ritorno_e_esatto() {
    let mut c = Casuale(7);
    let mut esatti = 0;
    for _ in 0..1000 {
        let testo = testo_strano(&mut c);
        let r = Revisione::nuova(&testo).expect("testo corto");
        // Uniforme: ogni valore è scritto sempre allo stesso modo, e (D1) ogni persona sempre nella
        // sua forma più lunga, cioè ogni scelta è scritta come il valore della sua voce.
        let p = r.pseudonimizza(0);
        let (rifatto, nei_link) = atteso(&r, &p);
        if rifatto == testo && nei_link == 0 {
            assert_eq!(rimetti(&p.testo, &p.mappa).testo, testo);
            esatti += 1;
        }
    }
    assert!(esatti > 500, "{esatti}");
}

#[test]
fn testi_limite_non_mandano_in_panico() {
    let righe_lunghe = ["a".repeat(100_000), "1".repeat(100_000), "😀".repeat(30_000), "e\u{301}".repeat(30_000), "\0".repeat(10_000)];
    let corti = [
        "",
        " ",
        "   \n\t ",
        "\0",
        "[",
        "]",
        "[]",
        "[_1]",
        "\\[",
        "@",
        "@@",
        ".@.",
        "+",
        "++39",
        "Via",
        "Paziente",
        "Paziente ",
        "nato il",
        "C.F.",
        "€€=",
        "€€=\"[NOME_1]\"",
        "href=",
        "src='",
        "](",
        "](\n)",
        "://",
        "www.",
        "€://[NOME_1]",
    ];
    for testo in corti.iter().copied().chain(righe_lunghe.iter().map(String::as_str)) {
        controlla(testo, &cerca(testo));
        controlla(testo, &residui(testo));
        let mut r = Revisione::nuova(testo).expect("testo corto");
        controlla_revisione(&r, 0);
        for byte in [0, 1, 2, 3, testo.len() / 2, testo.len().saturating_sub(1), testo.len(), usize::MAX] {
            r.tocca(byte);
            r.aggiungi(byte, byte.saturating_add(7), Tipo::Altro);
        }
        controlla_revisione(&r, 0);
    }
}

// --- Tempi ---
//
// Revisione del 12/12, B6: niente soglie assolute di tempo. Il PC delle prove è condiviso, e col
// portatile caldo o in risparmio energetico ogni operazione costa di più anche in tempo di CPU.
// Si confronta la stessa operazione su un testo e su uno quattro volte più lungo: in tempo
// lineare costa circa quattro volte, un costo quadratico sedici; la prova si ferma sopra otto,
// con tre tentativi contro i picchi di carico. I tempi assoluti misurati stanno nel rapporto.

/// Il tempo di CPU di questo thread, dove Linux lo dice (`/proc/thread-self/schedstat`, in
/// nanosecondi). Il PC delle prove è condiviso con altri lavori: col tempo dell'orologio, a
/// macchina carica, la stessa prova costa il doppio o il triplo da un giro all'altro.
fn cpu_del_thread() -> Option<Duration> {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    s.split_whitespace().next()?.parse().ok().map(Duration::from_nanos)
}

/// Il tempo di un giro: di CPU del thread se si può, se no dell'orologio.
fn un_giro<T>(f: impl FnOnce() -> T) -> Duration {
    let (cpu, orologio) = (cpu_del_thread(), Instant::now());
    std::hint::black_box(f());
    match (cpu, cpu_del_thread()) {
        (Some(prima), Some(dopo)) => dopo.saturating_sub(prima),
        _ => orologio.elapsed(),
    }
}

/// Il tempo più piccolo che si confronta: sotto, le misure sono rumore.
const TEMPO_MINIMO: Duration = Duration::from_millis(30);

/// `f` costa in tempo lineare: su `grande` (quattro volte `piccolo`) meno di otto volte che su
/// `piccolo`, in almeno uno di tre tentativi. L'errore ha i tempi di tutti i tentativi.
fn lineare(piccolo: &str, grande: &str, f: impl Fn(&str)) -> Result<(), Vec<(Duration, Duration)>> {
    let mut tempi = Vec::new();
    for _ in 0..3 {
        let t_piccolo = un_giro(|| f(piccolo)).max(TEMPO_MINIMO);
        let t_grande = un_giro(|| f(grande));
        tempi.push((t_piccolo, t_grande));
        if t_grande < t_piccolo * 8 {
            return Ok(());
        }
    }
    Err(tempi)
}

/// Le prove pesanti (tempi, migliaia di testi) una alla volta: girano su più thread, e più prove
/// pesanti insieme si rubano la CPU anche nel tempo del singolo thread.
static PESANTI: Mutex<()> = Mutex::new(());

fn una_alla_volta() -> MutexGuard<'static, ()> {
    PESANTI.lock().unwrap_or_else(|avvelenato| avvelenato.into_inner())
}

/// Almeno `byte` di referti.
fn referti(byte: usize) -> String {
    REFERTO.repeat(byte / REFERTO.len() + 1)
}

#[test]
fn i_referti_si_analizzano_in_tempo_lineare() {
    let _turno = una_alla_volta();
    let (piccolo, grande) = (referti(128 * 1024), referti(512 * 1024));
    let esito = lineare(&piccolo, &grande, |t| {
        std::hint::black_box(cerca(t));
    });
    assert!(esito.is_ok(), "{esito:?}");
}

#[test]
fn i_referti_si_pseudonimizzano_e_rimettono_in_tempo_lineare() {
    let _turno = una_alla_volta();
    let (piccolo, grande) = (referti(128 * 1024), referti(512 * 1024));
    let (r_piccolo, r_grande) = (Revisione::nuova(&piccolo).expect("corto"), Revisione::nuova(&grande).expect("corto"));
    let pseudonimizza = |t: &str| {
        let r = if t.len() == piccolo.len() { &r_piccolo } else { &r_grande };
        std::hint::black_box(r.pseudonimizza(0));
    };
    let esito = lineare(&piccolo, &grande, pseudonimizza);
    assert!(esito.is_ok(), "pseudonimizza: {esito:?}");
    let (p_piccolo, p_grande) = (r_piccolo.pseudonimizza(0), r_grande.pseudonimizza(0));
    assert_eq!(rimetti(&p_grande.testo, &p_grande.mappa).testo, atteso(&r_grande, &p_grande).0);
    let mappa = |t: &str| if t.len() == p_piccolo.testo.len() { &p_piccolo.mappa } else { &p_grande.mappa };
    let esito = lineare(&p_piccolo.testo, &p_grande.testo, |t| {
        std::hint::black_box(rimetti(t, mappa(t)));
    });
    assert!(esito.is_ok(), "rimetti: {esito:?}");
    let esito = lineare(&p_piccolo.testo, &p_grande.testo, |t| {
        std::hint::black_box(residui_con_la_mappa(t, mappa(t)));
    });
    assert!(esito.is_ok(), "residui_con_la_mappa: {esito:?}");
}

/// Un testo fatto apposta per far crescere i costi, lungo almeno `byte`.
fn fatto_apposta(tipo: usize, byte: usize) -> String {
    let ripeti = |pezzo: &str| pezzo.repeat(byte / pezzo.len() + 1);
    match tipo {
        0 => {
            // Migliaia di nomi tutti diversi: migliaia di aghi da propagare.
            let mut c = Casuale(99);
            let mut testo = String::new();
            while testo.len() < byte {
                let nome: String = (0..8).map(|k| char::from(if k == 0 { b'A' } else { b'a' } + c.fino_a(26) as u8)).collect();
                testo.push_str("Paziente ");
                testo.push_str(&nome);
                testo.push_str(". ");
            }
            testo
        }
        1 => ripeti("["),
        2 => ripeti("[NOME_1]"),
        3 => ripeti("a@"),
        4 => ripeti("1 "),
        5 => ripeti("0612345678 "),
        6 => ripeti("Via Roma "),
        7 => ripeti("Paziente Rossi "),
        8 => ripeti("a "),
        9 => ripeti("a"),
        10 => ripeti("nato il 01/01/1980 "),
        11 => ripeti("https://esempio.invalid/[NOME_1] ](x"),
        _ => ripeti("\0"),
    }
}

/// Tutto il giro su un testo: ricerca, revisione con due tocchi, pseudonimizzazione, residui con
/// la mappa, ritorno.
fn giro_completo(testo: &str) {
    let mut r = Revisione::nuova(testo).expect("sotto il tetto");
    r.tocca(testo.len() / 2);
    r.tocca(testo.len() / 3);
    let p = r.pseudonimizza(0);
    std::hint::black_box(residui_con_la_mappa(&p.testo, &p.mappa));
    std::hint::black_box(rimetti(&p.testo, &p.mappa));
}

/// Testi fatti apposta: il giro completo resta lineare.
#[test]
fn i_testi_fatti_apposta_restano_lineari() {
    let _turno = una_alla_volta();
    for tipo in 0..13 {
        let (piccolo, grande) = (fatto_apposta(tipo, 32 * 1024), fatto_apposta(tipo, 128 * 1024));
        let esito = lineare(&piccolo, &grande, giro_completo);
        let inizio: String = grande.chars().take(20).collect();
        assert!(esito.is_ok(), "{esito:?} su {inizio:?}...");
    }
}

/// Revisione del 12/12, M8: tanti nomi diversi con la stessa prima parola («Mario X1», «Mario
/// X2»...) non rendono la propagazione quadratica.
#[test]
fn tanti_nomi_con_la_stessa_prima_parola_restano_lineari() {
    let _turno = una_alla_volta();
    let fatto = |byte: usize| {
        let mut c = Casuale(5);
        let mut s = String::new();
        while s.len() < byte {
            let cognome: String = (0..8).map(|k| char::from(if k == 0 { b'A' } else { b'a' } + c.fino_a(26) as u8)).collect();
            s.push_str("Paziente Mario ");
            s.push_str(&cognome);
            s.push_str(". ");
        }
        s
    };
    let (piccolo, grande) = (fatto(25_000), fatto(100_000));
    let esito = lineare(&piccolo, &grande, |t| {
        std::hint::black_box(cerca(t));
    });
    assert!(esito.is_ok(), "{esito:?}");
}

/// Revisione del 12/12, M9: le zone dei link si trovano in tempo lineare anche in un testo senza
/// spazi né a capo, dove ogni link arriva fino in fondo.
#[test]
fn i_link_senza_spazi_restano_lineari() {
    let _turno = una_alla_volta();
    let mappa = Revisione::nuova("Sig. Mario Rossi").expect("corto").pseudonimizza(0).mappa;
    let fatto = |byte: usize| "https://esempio.invalid/[NOME_1]](x".repeat(byte / 35 + 1);
    let (piccolo, grande) = (fatto(128 * 1024), fatto(512 * 1024));
    let esito = lineare(&piccolo, &grande, |t| {
        std::hint::black_box(rimetti(t, &mappa));
    });
    assert!(esito.is_ok(), "{esito:?}");
}

/// Una selezione lunga su un testo ripetitivo fatto apposta: il tetto di lavoro di `occorrenze`
/// la tiene lineare.
#[test]
fn una_selezione_lunga_su_un_testo_ripetitivo_resta_lineare() {
    let _turno = una_alla_volta();
    let (piccolo, grande) = ("a ".repeat(64 * 1024), "a ".repeat(256 * 1024));
    let (r_piccolo, r_grande) = (Revisione::nuova(&piccolo).expect("corto"), Revisione::nuova(&grande).expect("corto"));
    let seleziona = |t: &str| {
        let mut r = if t.len() == piccolo.len() { r_piccolo.clone() } else { r_grande.clone() };
        r.aggiungi(0, 1000, Tipo::Altro);
        controlla(r.testo(), r.scelte());
    };
    let esito = lineare(&piccolo, &grande, seleziona);
    assert!(esito.is_ok(), "{esito:?}");
}
