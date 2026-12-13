//! La propagazione: un dato trovato una volta (con un indizio, una regola, o scelto a mano) si
//! cerca in tutto il testo, perché intestazioni e piè di pagina ripetono nome, data di nascita e
//! nosologico su ogni pagina senza l'etichetta (revisione del 12/12, A2).
//!
//! I nomi si cercano interi in ogni ordine delle loro parti (senza badare alle maiuscole) e parte
//! per parte (con la maiuscola); le date di nascita in tutte le scritture dello stesso giorno; gli
//! altri valori così come sono, con maiuscole e spazi elastici. Sempre parole intere.
//!
//! Gli aghi si indicizzano per la sequenza intera delle chiavi delle loro parole: in ogni punto
//! del testo si guardano solo gli aghi con quelle parole, quindi il costo resta lineare anche con
//! decine di migliaia di nomi che cominciano con la stessa parola (revisione, M8).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::nomi::PARTICELLE;
use crate::parole::{Filtro, Testo, combacia, combinante, di_parola, piega};
use crate::{Fonte, Tipo, Trovato, date};

/// Le parole cliniche che sono anche cognomi (revisione del 12/12, M4): organi e parti del corpo
/// («VII COSTA DESTRA», «TC TESTA», «colonna vertebrale», «vena giugulare», «sacco lacrimale»),
/// esami del sangue («Ferro sierico», «Sodio 140»), luoghi del reparto («sala operatoria», «posto
/// letto») e le parole delle lettere («Gentile Collega»). Da sole, cioè come parte di un nome o
/// come nome di una parola, si propagano solo se dopo viene un verbo che dice che è la persona
/// («Ferro riferisce stanchezza»); nel dubbio no: la persona resta coperta dal nome intero e
/// dagli indizi, e il contenuto clinico non si rovina («non togliere troppo»). Non ci sono i
/// cognomi più diffusi che sono anche aggettivi (Rossi, Bianchi): li copre la regola di
/// «globuli», e toglierli dalla propagazione scoprirebbe troppi pazienti.
const COGNOMI_CLINICI: &[&str] = &[
    "costa", "coste", "testa", "collo", "colonna", "spina", "gamba", "spalla", "braccio", "mano", "piede", "polso", "fianco", "calcagno", "bocca",
    "naso", "gola", "lingua", "seno", "petto", "cuore", "vena", "arco", "sacco", "coda", "ferro", "rame", "zinco", "sodio", "calcio", "potassio",
    "magnesio", "fosforo", "cloro", "litio", "piombo", "sala", "letto", "gentile", "grasso", "grassi",
];

/// I verbi che, subito dopo una parola di [`COGNOMI_CLINICI`], dicono che è la persona.
pub(crate) const PERSONA_DOPO: &[&str] = &[
    "riferisce",
    "riferiva",
    "lamenta",
    "lamentava",
    "nega",
    "negava",
    "presenta",
    "presentava",
    "dichiara",
    "chiede",
    "accetta",
    "rifiuta",
    "firma",
    "sta",
    "stava",
    "ha",
    "aveva",
    "era",
    "viene",
    "veniva",
    "giunge",
    "giungeva",
    "dice",
    "racconta",
    "segnala",
    "afferma",
    "vive",
    "abita",
    "parla",
    "risponde",
    "collabora",
    "deambula",
    "assume",
];

/// Le righe del testo tutte in maiuscolo (almeno tre lettere, nessuna minuscola): l'inizio di
/// ogni riga e se è in maiuscolo. In queste righe le parti da sole dei nomi non si propagano
/// (revisione del 12/12, M4): nei referti di radiologia tutto è maiuscolo, e «COSTA» è l'organo.
struct Righe(Vec<(usize, bool)>);

impl Righe {
    fn nuove(s: &str) -> Righe {
        let mut righe = Vec::new();
        let mut inizio = 0;
        for riga in s.split_inclusive('\n') {
            let mut maiuscole = 0;
            let mut minuscole = false;
            for c in riga.chars() {
                if c.is_lowercase() {
                    minuscole = true;
                    break;
                }
                if c.is_uppercase() {
                    maiuscole += 1;
                }
            }
            righe.push((inizio, !minuscole && maiuscole >= 3));
            inizio += riga.len();
        }
        Righe(righe)
    }

    /// La riga che contiene il byte `da` è tutta in maiuscolo.
    fn in_maiuscolo(&self, da: usize) -> bool {
        let k = self.0.partition_point(|&(inizio, _)| inizio <= da);
        k > 0 && self.0[k - 1].1
    }
}

/// Quante lettere e cifre almeno deve avere un valore che non è un nome né una data per
/// propagarsi: «cartella n° 12» non deve togliere tutti i 12 del testo.
const MINIMO_PER_PROPAGARE: usize = 5;

/// Un valore da cercare nel testo.
pub(crate) struct Ago {
    testo: String,
    tipo: Tipo,
    /// Una parte da sola di un nome (o un nome di una parola sola): vuole la maiuscola e ha le
    /// sue esclusioni («Globuli Rossi», «Ferro 80»).
    parte: bool,
    /// Per il secondo controllo, che segnala e non toglie: le parti si cercano anche nelle righe
    /// in maiuscolo e quando sono parole cliniche (le regole di M4 non valgono), così un
    /// cognome rimasto da solo in un referto in maiuscolo si vede.
    per_segnalare: bool,
}

/// Le parti di un nome: le parole, con le particelle attaccate alla parola che segue («De
/// Luca»), senza le iniziali.
fn parti(valore: &str) -> Vec<String> {
    let mut parti = Vec::new();
    let mut particella: Option<&str> = None;
    for parola in valore.split_whitespace() {
        let piegata: String = parola.chars().map(piega).collect();
        if parola.chars().count() == 2 && parola.ends_with('.') {
            continue;
        }
        if PARTICELLE.contains(&piegata.as_str()) && particella.is_none() {
            particella = Some(parola);
            continue;
        }
        match particella.take() {
            Some(p) => parti.push(format!("{p} {parola}")),
            None => parti.push(parola.to_string()),
        }
    }
    parti
}

/// Gli aghi di un nome: intero in ogni ordine delle parti (se ne ha almeno due), e ogni parte
/// da sola con almeno due lettere.
pub(crate) fn aghi_del_nome(valore: &str, aghi: &mut Vec<Ago>) {
    let parti = parti(valore);
    if parti.len() >= 2 {
        for giro in 0..parti.len() {
            let forma: Vec<&str> = parti[giro..].iter().chain(&parti[..giro]).map(String::as_str).collect();
            aghi.push(Ago { testo: forma.join(" "), tipo: Tipo::Nome, parte: false, per_segnalare: false });
        }
    }
    for parte in parti {
        if parte.chars().filter(|c| c.is_alphabetic()).count() >= 2 {
            aghi.push(Ago { testo: parte, tipo: Tipo::Nome, parte: true, per_segnalare: false });
        }
    }
}

/// Gli aghi di un valore che non è un nome: le date di nascita in tutte le scritture dello stesso
/// giorno, gli altri così come sono. Un valore troppo generico non si propaga (vedi
/// [`MINIMO_PER_PROPAGARE`]): un codice corto, un comune da solo.
pub(crate) fn aghi_del_valore(tipo: Tipo, valore: &str, aghi: &mut Vec<Ago>) {
    let alfanumerici = valore.chars().filter(|c| c.is_alphanumeric()).count();
    let parole = valore.split_whitespace().count();
    let generico = alfanumerici < MINIMO_PER_PROPAGARE || (tipo == Tipo::Indirizzo && parole < 2 && !valore.chars().any(|c| c.is_ascii_digit()));
    if tipo == Tipo::DataDiNascita || !generico {
        aghi_senza_guardia(tipo, valore, aghi);
    }
}

/// Gli aghi di un valore che non è un nome, senza guardare se è generico.
fn aghi_senza_guardia(tipo: Tipo, valore: &str, aghi: &mut Vec<Ago>) {
    if tipo == Tipo::DataDiNascita {
        for testo in date::scritture_equivalenti(valore) {
            aghi.push(Ago { testo, tipo, parte: false, per_segnalare: false });
        }
    } else {
        aghi.push(Ago { testo: crate::parole::spazi_ridotti(valore), tipo, parte: false, per_segnalare: false });
    }
}

/// Quante lettere e cifre almeno deve avere un valore della mappa perché il secondo controllo
/// lo cerchi: meno di così darebbe solo rumore.
const MINIMO_PER_I_RESIDUI: usize = 3;

/// Gli aghi di tutti i valori di una mappa, per il secondo controllo: i nomi interi e parte per
/// parte, le date in ogni scrittura, gli altri valori di almeno [`MINIMO_PER_I_RESIDUI`] lettere
/// o cifre (anche un comune da solo: qui si segnala, non si toglie).
pub(crate) fn aghi_della_mappa(mappa: &crate::Mappa) -> Vec<Ago> {
    let mut aghi = Vec::new();
    for v in mappa.voci() {
        if v.tipo() == Tipo::Nome {
            aghi_del_nome(v.valore(), &mut aghi);
        } else if v.tipo() == Tipo::DataDiNascita || v.valore().chars().filter(|c| c.is_alphanumeric()).count() >= MINIMO_PER_I_RESIDUI {
            aghi_senza_guardia(v.tipo(), v.valore(), &mut aghi);
        }
    }
    for ago in &mut aghi {
        ago.per_segnalare = true;
    }
    aghi
}

/// Le altre occorrenze dei valori `scelti` nel testo, come [`Fonte::Propagato`].
pub(crate) fn propaga(t: &Testo, scelti: &[Trovato]) -> Vec<Trovato> {
    let mut valori: Vec<(Tipo, &str)> = scelti.iter().map(|s| (s.tipo, &t.s[s.da..s.a])).collect();
    valori.sort_unstable();
    valori.dedup();
    let mut aghi = Vec::new();
    for (tipo, valore) in valori {
        if tipo == Tipo::Nome {
            aghi_del_nome(valore, &mut aghi);
        } else {
            aghi_del_valore(tipo, valore, &mut aghi);
        }
    }
    trova(t, aghi)
}

/// La chiave della parola `i` per l'indice: la sua chiave, o il suo minuscolo senza segni
/// combinanti se non ne ha (lettere fuori dall'alfabeto latino, parole lunghissime).
fn chiave_o_minuscolo<'a>(t: &'a Testo, i: usize) -> Cow<'a, str> {
    let chiave = t.chiave(i);
    if chiave.is_empty() { Cow::Owned(t.parola(i).chars().filter(|&c| !combinante(c)).map(piega).collect()) } else { Cow::Borrowed(chiave) }
}

/// Le occorrenze degli `aghi` nel testo, come [`Fonte::Propagato`], non ancora scelte fra loro.
pub(crate) fn trova(t: &Testo, aghi: Vec<Ago>) -> Vec<Trovato> {
    // Gli aghi uguali si cercano una volta.
    let mut visti: HashSet<(Tipo, String, bool)> = HashSet::new();
    let aghi: Vec<Ago> = aghi.into_iter().filter(|a| visti.insert((a.tipo, a.testo.chars().map(piega).collect(), a.parte))).collect();
    // L'indice: per la sequenza delle chiavi delle parole, e per la prima chiave le lunghezze
    // (in parole) degli aghi che comincia.
    let mut per_chiavi: HashMap<String, Vec<usize>> = HashMap::new();
    let mut lunghezze: HashMap<String, Vec<usize>> = HashMap::new();
    let mut filtro = Filtro::vuoto();
    let mut senza_chiave = false;
    for (k, ago) in aghi.iter().enumerate() {
        let ta = Testo::nuovo(&ago.testo);
        if ta.quante() == 0 {
            continue;
        }
        let chiavi: Vec<Cow<str>> = (0..ta.quante()).map(|i| chiave_o_minuscolo(&ta, i)).collect();
        if ta.chiave(0).is_empty() {
            senza_chiave = true;
        } else {
            filtro.aggiungi(&chiavi[0]);
        }
        let l = lunghezze.entry(chiavi[0].to_string()).or_default();
        if !l.contains(&chiavi.len()) {
            l.push(chiavi.len());
        }
        per_chiavi.entry(chiavi.join("\u{1}")).or_default().push(k);
    }
    let mut candidati = t.indici(&filtro);
    if senza_chiave {
        candidati.extend((0..t.quante()).filter(|&i| t.chiave(i).is_empty()));
    }
    let righe = if aghi.iter().any(|a| a.parte) { Righe::nuove(t.s) } else { Righe(Vec::new()) };
    let mut trovati = Vec::new();
    for i in candidati {
        let Some(ls) = lunghezze.get(chiave_o_minuscolo(t, i).as_ref()) else { continue };
        for &l in ls {
            if i + l > t.quante() {
                continue;
            }
            let chiave: Vec<Cow<str>> = (i..i + l).map(|j| chiave_o_minuscolo(t, j)).collect();
            let Some(indici) = per_chiavi.get(&chiave.join("\u{1}")) else { continue };
            for &k in indici {
                if let Some(a) = occorrenza(t, i, &aghi[k], &righe) {
                    trovati.push(Trovato { da: t.parole[i].da, a, tipo: aghi[k].tipo, fonte: Fonte::Propagato });
                }
            }
        }
    }
    trovati
}

/// L'ago sta davvero alla parola `i` (stessa scrittura a parte maiuscole e spazi, parola
/// intera, maiuscola per le parti, senza le esclusioni): la fine.
fn occorrenza(t: &Testo, i: usize, ago: &Ago, righe: &Righe) -> Option<usize> {
    let da = t.parole[i].da;
    let a = combacia(t.s, da, &ago.testo)?;
    let fine_di_parola = ago.testo.chars().next_back().is_some_and(di_parola);
    if fine_di_parola && t.s[a..].chars().next().is_some_and(di_parola) {
        return None;
    }
    if ago.parte && (!t.s[da..].chars().next().is_some_and(char::is_uppercase) || (!ago.per_segnalare && righe.in_maiuscolo(da))) {
        return None;
    }
    (!escluso(t, i, a, ago)).then_some(a)
}

/// Spazi corti, senza a capo.
fn spazi(s: &str) -> bool {
    !s.is_empty() && s.len() <= 3 && s.chars().all(|c| matches!(c, ' ' | '\t' | '\u{a0}'))
}

/// Dopo il byte `a` viene un verbo di [`PERSONA_DOPO`].
fn persona_dopo(t: &Testo, a: usize) -> bool {
    let k = t.indice_da(a);
    k < t.quante() && spazi(&t.s[a..t.parole[k].da]) && PERSONA_DOPO.contains(&t.chiave(k))
}

/// L'occorrenza alla parola `i` (fine `a`) di un nome non si prende: dopo «globuli», o una parte
/// che è anche una parola clinica senza un verbo di persona dopo.
fn escluso(t: &Testo, i: usize, a: usize, ago: &Ago) -> bool {
    if ago.tipo != Tipo::Nome {
        return false;
    }
    let dopo_globuli = i > 0 && t.chiave(i - 1) == "globuli" && spazi(t.colla_prima(i));
    // Una parola clinica uguale al cognome, o una parola che è anche un nome («Noto», «Medico»,
    // revisione finale del 12/12, R2): da sola è la persona solo prima di un verbo di persona.
    let chiave = crate::parole::chiave_di(&ago.testo);
    let parola_comune = COGNOMI_CLINICI.contains(&chiave.as_str()) || crate::nomi::NOMI_ANCHE.contains(&chiave.as_str());
    let clinica = ago.parte && !ago.per_segnalare && parola_comune && !persona_dopo(t, a);
    dopo_globuli || clinica
}
