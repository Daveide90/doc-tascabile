//! Nomi e cognomi: dopo un indizio («paziente», «sig.ra», «dott.», «cognome:», «Mr»), da una a
//! quattro parole con l'iniziale maiuscola o tutte maiuscole, con particelle, apostrofi e
//! trattini. Le altre occorrenze dei nomi trovati le cerca la propagazione (`propaga.rs`).

use crate::parole::{Elenco, Filtro, Testo};
use crate::segnaposto::Segnaposto;
use crate::{Fonte, Tipo, Trovato};

/// Un indizio di nome: le sue parole (chiavi), se vuole «:» dopo («cognome:», non «il cognome
/// è») e se vuole il punto («inf.», non «inf» di «inferiore»).
struct Indizio {
    parole: &'static [&'static str],
    due_punti: bool,
    punto: bool,
}

const fn ind(parole: &'static [&'static str]) -> Indizio {
    Indizio { parole, due_punti: false, punto: false }
}

const fn con_due_punti(parole: &'static [&'static str]) -> Indizio {
    Indizio { parole, due_punti: true, punto: false }
}

const INDIZI: &[Indizio] = &[
    ind(&["paziente"]),
    ind(&["pz"]),
    ind(&["patient"]),
    ind(&["paciente"]),
    ind(&["sig"]),
    ind(&["sig", "ra"]),
    ind(&["sig", "na"]),
    ind(&["sigra"]),
    ind(&["sigg"]),
    ind(&["signor"]),
    ind(&["signore"]),
    ind(&["signora"]),
    ind(&["signorina"]),
    ind(&["dott"]),
    ind(&["dott", "ssa"]),
    ind(&["dottor"]),
    ind(&["dottore"]),
    ind(&["dottoressa"]),
    ind(&["dr"]),
    ind(&["dr", "ssa"]),
    ind(&["dra"]),
    ind(&["prof"]),
    ind(&["prof", "ssa"]),
    ind(&["professor"]),
    ind(&["professore"]),
    ind(&["professoressa"]),
    Indizio { parole: &["inf"], due_punti: false, punto: true },
    con_due_punti(&["cognome"]),
    con_due_punti(&["nome"]),
    con_due_punti(&["cognome", "e", "nome"]),
    con_due_punti(&["nome", "e", "cognome"]),
    con_due_punti(&["cognome", "nome"]),
    con_due_punti(&["nominativo"]),
    con_due_punti(&["apellidos"]),
    con_due_punti(&["apellido"]),
    con_due_punti(&["nombre"]),
    con_due_punti(&["surname"]),
    con_due_punti(&["name"]),
    ind(&["sottoscritto"]),
    ind(&["sottoscritta"]),
    ind(&["sottoscritto", "a"]),
    ind(&["assistito"]),
    ind(&["assistita"]),
    ind(&["assistito", "a"]),
    // I familiari: anche i loro nomi sono dati personali, e fanno riconoscere il paziente.
    ind(&["moglie"]),
    ind(&["marito"]),
    ind(&["figlio"]),
    ind(&["figlia"]),
    ind(&["madre"]),
    ind(&["padre"]),
    ind(&["fratello"]),
    ind(&["sorella"]),
    ind(&["coniuge"]),
    ind(&["nipote"]),
    ind(&["compagno"]),
    ind(&["compagna"]),
    ind(&["caregiver"]),
    ind(&["tutore"]),
    ind(&["tutrice"]),
    ind(&["amministratore", "di", "sostegno"]),
    ind(&["familiare"]),
    ind(&["mamma"]),
    ind(&["papa"]),
    ind(&["genero"]),
    ind(&["nuora"]),
    ind(&["suocero"]),
    ind(&["suocera"]),
    ind(&["cognato"]),
    ind(&["cognata"]),
    ind(&["nonno"]),
    ind(&["nonna"]),
    ind(&["zio"]),
    ind(&["zia"]),
    ind(&["convivente"]),
    ind(&["badante"]),
    // Nelle RSA e nei servizi (revisione del 12/12, B8).
    ind(&["ospite"]),
    ind(&["utente"]),
    ind(&["degente"]),
];

/// Le prime parole degli indizi, per scartare in fretta le altre.
pub(crate) const PRIME: Filtro = Filtro::da_parole(&[
    "paziente",
    "pz",
    "patient",
    "paciente",
    "sig",
    "sigra",
    "sigg",
    "signor",
    "signore",
    "signora",
    "signorina",
    "dott",
    "dottor",
    "dottore",
    "dottoressa",
    "dr",
    "dra",
    "prof",
    "professor",
    "professore",
    "professoressa",
    "inf",
    "cognome",
    "nome",
    "nominativo",
    "apellidos",
    "apellido",
    "nombre",
    "surname",
    "name",
    "sottoscritto",
    "sottoscritta",
    "assistito",
    "assistita",
    "moglie",
    "marito",
    "figlio",
    "figlia",
    "madre",
    "padre",
    "fratello",
    "sorella",
    "coniuge",
    "nipote",
    "compagno",
    "compagna",
    "caregiver",
    "tutore",
    "tutrice",
    "amministratore",
    "familiare",
    "mamma",
    "papa",
    "genero",
    "nuora",
    "suocero",
    "suocera",
    "cognato",
    "cognata",
    "nonno",
    "nonna",
    "zio",
    "zia",
    "convivente",
    "badante",
    "ospite",
    "utente",
    "degente",
    "mr",
    "mrs",
    "ms",
    "miss",
    "sr",
    "sra",
    "srta",
]);

/// Gli indizi inglesi e spagnoli che valgono solo scritti così, maiuscole comprese («MS» è la
/// sclerosi multipla, «SR» il ritmo sinusale), e se vogliono il punto dopo.
const ESATTI: &[(&str, bool)] = &[("Mr", false), ("Mrs", false), ("Ms", false), ("Miss", false), ("Sr", true), ("Sra", true), ("Srta", true)];

/// Le particelle dei cognomi («De Luca», «D'Angelo», «van Beethoven»): fanno parte del nome se
/// seguite da una parola maiuscola.
pub(crate) const PARTICELLE: &[&str] = &[
    "de", "di", "del", "della", "dello", "degli", "dei", "dell", "d", "lo", "la", "le", "van", "von", "der", "den", "da", "dal", "dalla", "du",
    "des", "dos", "das", "mac", "mc",
];

/// Le particelle che valgono anche in minuscolo («Ludwig van Beethoven»): non «di», «della»,
/// «da», che in minuscolo sono preposizioni («il dott. Rossi della Cardiologia»).
const PARTICELLE_MINUSCOLE: &[&str] = &["de", "van", "von", "der", "den", "du", "dos", "das", "d"];

/// Le parole che dopo un indizio non sono un nome, anche con la maiuscola: articoli e parole
/// d'inizio frase, stati clinici, eventi, sesso ed età, sezioni del referto, reparti, lati.
/// Una parola così ferma il nome; come prima parola vuol dire che il nome non c'è. Dove il
/// dubbio resta si prende: l'utente toglie con un tocco.
static NON_NOMI: Elenco = Elenco::nuovo(&[
    // articoli, preposizioni, congiunzioni, avverbi d'inizio frase
    "il",
    "lo",
    "la",
    "i",
    "gli",
    "le",
    "l",
    "un",
    "una",
    "uno",
    "e",
    "ed",
    "o",
    "od",
    "che",
    "non",
    "si",
    "ma",
    "se",
    "per",
    "con",
    "in",
    "nel",
    "nella",
    "nei",
    "negli",
    "nelle",
    "a",
    "al",
    "alla",
    "ai",
    "agli",
    "alle",
    "da",
    "dal",
    "dalla",
    "dai",
    "di",
    "del",
    "della",
    "dei",
    "degli",
    "delle",
    "su",
    "sul",
    "sulla",
    "tra",
    "fra",
    "come",
    "quando",
    "poi",
    "anche",
    "oppure",
    "ovvero",
    "dove",
    "ne",
    "ci",
    "vi",
    "gia",
    "ancora",
    "sempre",
    "mai",
    "piu",
    "molto",
    "poco",
    "bene",
    "male",
    "oggi",
    "ieri",
    "domani",
    "stamattina",
    "stasera",
    "stanotte",
    "dopo",
    "prima",
    "durante",
    "quindi",
    "pertanto",
    "inoltre",
    "mentre",
    "presso",
    "circa",
    "ore",
    "ora",
    // stati clinici
    "vigile",
    "vigili",
    "orientato",
    "orientata",
    "orientati",
    "orientate",
    "collaborante",
    "collaborativo",
    "collaborativa",
    "cosciente",
    "sveglio",
    "sveglia",
    "lucido",
    "lucida",
    "soporoso",
    "soporosa",
    "confuso",
    "confusa",
    "agitato",
    "agitata",
    "disorientato",
    "disorientata",
    "tranquillo",
    "tranquilla",
    "diabetico",
    "diabetica",
    "iperteso",
    "ipertesa",
    "allergico",
    "allergica",
    "cardiopatico",
    "cardiopatica",
    "nefropatico",
    "nefropatica",
    "broncopatico",
    "broncopatica",
    "epatopatico",
    "epatopatica",
    "vasculopatico",
    "vasculopatica",
    "obeso",
    "obesa",
    "apiretico",
    "apiretica",
    "febbrile",
    "afebbrile",
    "eupnoico",
    "eupnoica",
    "dispnoico",
    "dispnoica",
    "tachicardico",
    "tachicardica",
    "bradicardico",
    "bradicardica",
    "normoteso",
    "normotesa",
    "ipoteso",
    "ipotesa",
    "stabile",
    "stabili",
    "instabile",
    "asintomatico",
    "asintomatica",
    "sintomatico",
    "sintomatica",
    "stazionario",
    "stazionaria",
    "critico",
    "critica",
    "grave",
    "gravi",
    "intubato",
    "intubata",
    "sedato",
    "sedata",
    "emodinamicamente",
    "clinicamente",
    "allettato",
    "allettata",
    "deambulante",
    "autonomo",
    "autonoma",
    "dipendente",
    "portatore",
    "portatrice",
    "anurico",
    "oligurico",
    "idratato",
    "idratata",
    "disidratato",
    "disidratata",
    "cachettico",
    "cachettica",
    "defedato",
    "defedata",
    "pluripatologico",
    "pluripatologica",
    "politraumatizzato",
    "politraumatizzata",
    "noto",
    "nota",
    "affetto",
    "affetta",
    "disfagico",
    "disfagica",
    "afasico",
    "afasica",
    "emiplegico",
    "emiplegica",
    "emiparetico",
    "emiparetica",
    "paraplegico",
    "paraplegica",
    "tetraplegico",
    "tetraplegica",
    "demente",
    "dializzato",
    "dializzata",
    "trapiantato",
    "trapiantata",
    "tracheostomizzato",
    "tracheostomizzata",
    "stomizzato",
    "stomizzata",
    "cateterizzato",
    "cateterizzata",
    "incontinente",
    "ossigenodipendente",
    // malattie (dopo «paziente» in un'intestazione)
    "diabete",
    "ipertensione",
    "cardiopatia",
    "insufficienza",
    "scompenso",
    "frattura",
    "ictus",
    "demenza",
    "tumore",
    "neoplasia",
    "carcinoma",
    "sepsi",
    "polmonite",
    "infezione",
    "anemia",
    "obesita",
    "dispnea",
    "dolore",
    "febbre",
    // eventi
    "ricoverato",
    "ricoverata",
    "dimesso",
    "dimessa",
    "trasferito",
    "trasferita",
    "deceduto",
    "deceduta",
    "sottoposto",
    "sottoposta",
    "giunto",
    "giunta",
    "giunge",
    "arriva",
    "arrivato",
    "arrivata",
    "riferisce",
    "presenta",
    "nega",
    "lamenta",
    "viene",
    "vengono",
    "ha",
    "era",
    "sono",
    "risulta",
    "appare",
    "mostra",
    "accede",
    "operato",
    "operata",
    "trattato",
    "trattata",
    "visitato",
    "visitata",
    "seguito",
    "seguita",
    "inviato",
    "inviata",
    "condotto",
    "condotta",
    "firma",
    "firmato",
    // sesso, età
    "maschio",
    "femmina",
    "uomo",
    "donna",
    "anziano",
    "anziana",
    "adulto",
    "adulta",
    "giovane",
    "pediatrico",
    "pediatrica",
    "neonato",
    "neonata",
    "bambino",
    "bambina",
    "ragazzo",
    "ragazza",
    "anni",
    "eta",
    "sesso",
    "nato",
    "nata",
    "nascita",
    // sezioni, etichette, ruoli
    "data",
    "diagnosi",
    "anamnesi",
    "terapia",
    "terapie",
    "esame",
    "esami",
    "referto",
    "note",
    "allergie",
    "codice",
    "cf",
    "tel",
    "telefono",
    "cell",
    "fax",
    "email",
    "indirizzo",
    "via",
    "cartella",
    "id",
    "n",
    "nr",
    "numero",
    "medico",
    "ricovero",
    "dimissione",
    "motivo",
    "ingresso",
    "uscita",
    "degenza",
    "accesso",
    "visita",
    "controllo",
    "intervento",
    "paziente",
    "pazienti",
    "sig",
    "dott",
    "dottore",
    "dottoressa",
    "prof",
    "signor",
    "signora",
    "cognome",
    "nome",
    "residente",
    "domiciliato",
    "domiciliata",
    "tessera",
    "sanitaria",
    "peso",
    "altezza",
    "bmi",
    "parametri",
    "vitali",
    "obiettivita",
    "obiettivo",
    "epicrisi",
    "conclusioni",
    "decorso",
    "consulenza",
    "prescrizione",
    "follow",
    "esito",
    "anno",
    "mese",
    "giorno",
    "giorni",
    "settimane",
    "mesi",
    // reparti e strutture
    "cardiologia",
    "chirurgia",
    "medicina",
    "ortopedia",
    "neurologia",
    "pediatria",
    "ginecologia",
    "ostetricia",
    "oncologia",
    "urologia",
    "nefrologia",
    "pneumologia",
    "geriatria",
    "psichiatria",
    "radiologia",
    "rianimazione",
    "anestesia",
    "gastroenterologia",
    "ematologia",
    "endocrinologia",
    "dermatologia",
    "oculistica",
    "otorinolaringoiatria",
    "reumatologia",
    "infettivologia",
    "malattie",
    "pronto",
    "soccorso",
    "ambulatorio",
    "poliambulatorio",
    "ospedale",
    "presidio",
    "azienda",
    "policlinico",
    "clinica",
    "distretto",
    "servizio",
    "struttura",
    "unita",
    "dipartimento",
    "divisione",
    "reparto",
    "intensiva",
    // sigle cliniche
    "ps",
    "dea",
    "uo",
    "uoc",
    "uos",
    "asl",
    "asst",
    "ats",
    "aou",
    "irccs",
    "rx",
    "tc",
    "rm",
    "ecg",
    "eco",
    "pa",
    "fc",
    "fr",
    "mmg",
    "pls",
    "bpco",
    "hcv",
    "hiv",
    "hbv",
    "tao",
    "nao",
    "fa",
    "ima",
    "dm",
    "irc",
    "ira",
    "tvp",
    "sca",
    "stemi",
    "nstemi",
    "adi",
    "rsa",
    "cvc",
    "picc",
    "sng",
    "peg",
    "niv",
    "cpap",
    "uti",
    "utic",
    "ca",
    // lati
    "destro",
    "destra",
    "sinistro",
    "sinistra",
    "dx",
    "sx",
    "bilaterale",
    "superiore",
    "inferiore",
    "anteriore",
    "posteriore",
    // giorni e mesi
    "lunedi",
    "martedi",
    "mercoledi",
    "giovedi",
    "venerdi",
    "sabato",
    "domenica",
    "gennaio",
    "febbraio",
    "marzo",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "agosto",
    "settembre",
    "ottobre",
    "novembre",
    "dicembre",
    // inglese e spagnolo
    "the",
    "an",
    "of",
    "and",
    "with",
    "is",
    "was",
    "has",
    "had",
    "to",
    "on",
    "at",
    "for",
    "by",
    "from",
    "alert",
    "stable",
    "presents",
    "admitted",
    "discharged",
    "denies",
    "years",
    "old",
    "male",
    "female",
    "doctor",
    "el",
    "los",
    "las",
    "y",
    "en",
    "por",
    "para",
    "es",
    "esta",
    "varon",
    "mujer",
    "estable",
    "consciente",
    "ingresa",
    "refiere",
    "niega",
    "anos",
]);

/// Quante parole al più ha un nome (particelle escluse).
const PAROLE_DEL_NOME: usize = 4;

/// I nomi del testo trovati dagli indizi.
#[cfg(test)]
pub(crate) fn cerca(t: &Testo, out: &mut Vec<Trovato>) {
    cerca_in(t, &t.indici(&PRIME), out);
}

/// Come `cerca`, sulle parole che [`PRIME`] ammette, calcolate una volta per tutti gli scanner.
pub(crate) fn cerca_in(t: &Testo, indici: &[usize], out: &mut Vec<Trovato>) {
    for &i in indici {
        let parola = t.parola(i);
        for &(forma, punto) in ESATTI {
            if parola == forma && colla_indizio(t.colla_dopo(i), false, punto) {
                nome_dopo(t, i, out);
            }
        }
        let chiave = t.chiave(i);
        for indizio in INDIZI.iter().filter(|ind| ind.parole[0] == chiave) {
            if let Some(k) = t.segue(i, indizio.parole)
                && colla_indizio(t.colla_dopo(k), indizio.due_punti, indizio.punto)
            {
                nome_dopo(t, k, out);
            }
        }
    }
}

/// La colla fra un indizio e il nome: al più 5 byte di spazi, «.», «:», con al più un a capo;
/// i due punti o il punto se l'indizio li vuole.
fn colla_indizio(colla: &str, due_punti: bool, punto: bool) -> bool {
    !colla.is_empty()
        && colla.len() <= 5
        && colla.chars().all(|c| matches!(c, ' ' | '\t' | '.' | ':' | '\n' | '\r' | '\u{a0}'))
        && colla.matches('\n').count() <= 1
        && (!due_punti || colla.contains(':'))
        && (!punto || colla.starts_with('.'))
}

/// Il nome dopo l'indizio che finisce alla parola `k`, se c'è.
fn nome_dopo(t: &Testo, k: usize, out: &mut Vec<Trovato>) {
    if let Some((da, a)) = nome_da(t, k + 1) {
        out.push(Trovato { da, a, tipo: Tipo::Nome, fonte: Fonte::Indizio });
    }
}

/// Un pezzo del nome: una parola maiuscola (anche composta con apostrofo o trattino: «D'Angelo»,
/// «Gian-Luca»), una particella con la sua parola («De Luca», «van Beethoven») o un'iniziale
/// col punto («M.»).
#[derive(Clone, Copy)]
struct Pezzo {
    ultimo: usize,
    fine: usize,
    iniziale: bool,
}

/// La parola `i` è fatta di lettere e comincia con la maiuscola.
fn maiuscola(t: &Testo, i: usize) -> bool {
    let p = t.parola(i);
    let mut c = p.chars();
    c.next().is_some_and(char::is_uppercase) && p.chars().all(|c| c.is_alphabetic() || crate::parole::combinante(c))
}

/// Le parole dell'elenco dei «non nomi» che sono anche nomi o cognomi diffusi (revisione del
/// 12/12, M1): Domenica e Sabato fra le pazienti anziane, Durante, Noto, Stabile, Giunta, Medico,
/// Giovane, Bene, Mai, i mesi che sono cognomi. Valgono dopo un altro pezzo del nome («ROSSI
/// DOMENICA», «Mario Durante») e come primo pezzo se ne segue un altro («DOMENICA ROSSI»); da
/// sole dopo l'indizio restano parole («Paziente Stabile»).
pub(crate) const NOMI_ANCHE: &[&str] =
    &["domenica", "sabato", "durante", "noto", "stabile", "giunta", "medico", "giovane", "bene", "mai", "aprile", "maggio", "marzo", "agosto"];

/// Una parola del nome dalla parola `i`, con le parti unite da apostrofo o trattino. Con `anche`
/// valgono le parole di [`NOMI_ANCHE`].
fn parola_nome(t: &Testo, i: usize, anche: bool) -> Option<(usize, usize)> {
    if i >= t.quante() || !maiuscola(t, i) {
        return None;
    }
    let mut u = i;
    while u + 1 < t.quante() && matches!(t.colla_dopo(u), "'" | "’" | "-") && maiuscola(t, u + 1) {
        u += 1;
    }
    let composta = u > i;
    let chiave = t.chiave(i);
    let non_nome = NON_NOMI.contiene(chiave) && !(anche && NOMI_ANCHE.contains(&chiave));
    if !composta && (t.parola(i).chars().count() < 2 || non_nome) {
        return None;
    }
    Some((u, t.parole[u].a))
}

/// Il pezzo del nome che comincia alla parola `i`. Con `anche` valgono le parole di
/// [`NOMI_ANCHE`].
fn pezzo(t: &Testo, i: usize, anche: bool) -> Option<Pezzo> {
    let p = t.parola(i);
    let chiave = t.chiave(i);
    if p.chars().count() == 1 && maiuscola(t, i) && t.colla_dopo(i).starts_with('.') {
        return Some(Pezzo { ultimo: i, fine: t.parole[i].a + 1, iniziale: true });
    }
    let particella = PARTICELLE.contains(&chiave) && (maiuscola(t, i) || PARTICELLE_MINUSCOLE.contains(&chiave));
    if particella
        && matches!(t.colla_dopo(i), " " | "'" | "’")
        && let Some((ultimo, fine)) = parola_nome(t, i + 1, anche)
    {
        return Some(Pezzo { ultimo, fine, iniziale: false });
    }
    parola_nome(t, i, anche).map(|(ultimo, fine)| Pezzo { ultimo, fine, iniziale: false })
}

/// Fra due pezzi del nome sulla stessa riga: da uno a otto spazi (un testo impaginato ne mette
/// più di uno, revisione del 12/12, M6). Non una tabulazione: divide le celle di una tabella e le
/// colonne, non le parti di un nome (revisione finale del 12/12, R2: in Word le celle di una riga
/// arrivano unite da un tab, e la cella dopo, «Triage», entrava nel nome).
fn spazi(s: &str) -> bool {
    !s.is_empty() && s.len() <= 8 && s.chars().all(|c| matches!(c, ' ' | '\u{a0}'))
}

/// Una parola di [`NOMI_ANCHE`] dopo un altro pezzo è del nome solo se lo chiude: dopo viene la
/// fine della riga o della cella, una virgola, un punto, una parentesi o un verbo di persona
/// («ROSSI DOMENICA, anni 88», «Mario Durante riferisce»). Non prima dei due punti né di altre
/// parole: «Kilimangiaro Medico curante:», «ROSSI MARIO NOTO PER IPERTENSIONE» (revisione finale
/// del 12/12, R2).
fn anche_chiude(t: &Testo, p: &Pezzo) -> bool {
    let dopo = t.s[p.fine..].trim_start_matches([' ', '\u{a0}']);
    if dopo.is_empty() || dopo.starts_with(['\n', '\r', '\t', ',', ';', '.', '(']) {
        return true;
    }
    let k = p.ultimo + 1;
    k < t.quante() && crate::propaga::PERSONA_DOPO.contains(&t.chiave(k))
}

/// Il pezzo `p`, andato a capo, chiude il nome: dopo viene la fine della riga, una
/// punteggiatura o un verbo di persona («Rossi, 75 anni», «Rossi riferisce»), non un valore
/// («Ferro 80 mcg/dL») né altre parole («Ferro sierico»).
fn chiude_il_nome(t: &Testo, p: &Pezzo) -> bool {
    let dopo = t.s[p.fine..].trim_start_matches([' ', '\t', '\u{a0}']);
    if dopo.is_empty() || dopo.starts_with(['\n', '\r', ',', ';', '.', ':', '(']) {
        return true;
    }
    let k = p.ultimo + 1;
    k < t.quante() && crate::propaga::PERSONA_DOPO.contains(&t.chiave(k))
}

/// Fra un segnaposto di un nome e la parola vicina, per i residui: spazi, anche tanti, o un a
/// capo (revisione del 12/12, M6: «`[NOME_1]`\nRossi»).
fn vicino(s: &str) -> bool {
    spazi(s) || a_capo(s)
}

/// Fra due pezzi del nome, andando a capo: spazi e un a capo solo («Mario\nRossi»).
fn a_capo(s: &str) -> bool {
    s.len() <= 10 && s.matches('\n').count() == 1 && s.chars().all(|c| matches!(c, ' ' | '\t' | '\u{a0}' | '\n' | '\r'))
}

/// Il nome che comincia alla parola `j`: da uno a quattro pezzi separati da spazi; le iniziali
/// solo se dopo viene una parola («M. Rossi», non «Rossi C.F.»); mai una sigla da sola («BPCO»).
fn nome_da(t: &Testo, j: usize) -> Option<(usize, usize)> {
    let mut pezzi: Vec<Pezzo> = Vec::new();
    let mut i = j;
    while pezzi.len() < PAROLE_DEL_NOME && i < t.quante() {
        if let Some(ultimo) = pezzi.last() {
            let colla = &t.s[ultimo.fine.min(t.parole[i].da)..t.parole[i].da];
            if !spazi(colla) {
                // Dopo il primo pezzo il nome può andare a capo («Mario\nRossi»): un pezzo solo,
                // che non sia una parola dell'elenco dei «non nomi», e lì finisce.
                if pezzi.len() == 1
                    && !ultimo.iniziale
                    && a_capo(colla)
                    && let Some(p) = pezzo(t, i, false).filter(|p| !p.iniziale && chiude_il_nome(t, p))
                {
                    pezzi.push(p);
                }
                break;
            }
        }
        // Dopo un altro pezzo, una parola che è anche un nome vale solo se chiude il nome.
        let di_troppo = |p: &Pezzo| {
            !pezzi.is_empty() && p.ultimo == i && NOMI_ANCHE.contains(&t.chiave(i)) && NON_NOMI.contiene(t.chiave(i)) && !anche_chiude(t, p)
        };
        match pezzo(t, i, !pezzi.is_empty()).filter(|p| !di_troppo(p)) {
            Some(p) => {
                pezzi.push(p);
                i = p.ultimo + 1;
            }
            None => {
                // Come primo pezzo, una parola che è anche un nome vale solo se ne segue un altro.
                let primo = if pezzi.is_empty() { pezzo(t, i, true) } else { None };
                match primo {
                    Some(p)
                        if p.ultimo + 1 < t.quante()
                            && spazi(&t.s[p.fine.min(t.parole[p.ultimo + 1].da)..t.parole[p.ultimo + 1].da])
                            && pezzo(t, p.ultimo + 1, false).is_some_and(|q| !q.iniziale) =>
                    {
                        pezzi.push(p);
                        i = p.ultimo + 1;
                    }
                    _ => break,
                }
            }
        }
    }
    while pezzi.last().is_some_and(|p| p.iniziale) {
        pezzi.pop();
    }
    let ultimo = pezzi.last()?;
    let (da, a) = (t.parole[j].da, ultimo.fine);
    let valore = &t.s[da..a];
    let sigla = pezzi.len() == 1 && valore.chars().count() <= 4 && valore.chars().all(|c| !c.is_lowercase());
    (!sigla).then_some((da, a))
}

/// Per i residui: le parole maiuscole attaccate (con uno o due spazi) a un segnaposto di un
/// nome, prima o dopo: «`[NOME_1]` Rossi», «Anna `[NOME_2]`». `t` è il testo coi segnaposto
/// coperti, `originale` quello coi segnaposto.
pub(crate) fn vicini_ai_segnaposto(t: &Testo, originale: &str, segnaposti: &[Segnaposto]) -> Vec<Trovato> {
    let mut v = Vec::new();
    for s in segnaposti.iter().filter(|s| s.tipo == Tipo::Nome) {
        let dopo = t.indice_da(s.a);
        if dopo < t.quante()
            && vicino(&originale[s.a..t.parole[dopo].da])
            && let Some(p) = pezzo(t, dopo, true).filter(|p| !p.iniziale)
        {
            v.push(Trovato { da: t.parole[dopo].da, a: p.fine, tipo: Tipo::Nome, fonte: Fonte::Indizio });
        }
        let prima = t.indice_da(s.da);
        if prima > 0 {
            let k = prima - 1;
            if t.parole[k].a <= s.da && vicino(&originale[t.parole[k].a..s.da]) && parola_nome(t, k, true).is_some_and(|(u, _)| u == k) {
                v.push(Trovato { da: t.parole[k].da, a: t.parole[k].a, tipo: Tipo::Nome, fonte: Fonte::Indizio });
            }
        }
    }
    v
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::{Fonte, Tipo};

    /// I nomi trovati dagli indizi, senza propagazione.
    fn nomi(testo: &str) -> Vec<&str> {
        let t = Testo::nuovo(testo);
        let mut v = Vec::new();
        cerca(&t, &mut v);
        let v = crate::scelta::scegli(v, &[]);
        assert!(v.iter().all(|x| x.tipo == Tipo::Nome && x.fonte == Fonte::Indizio));
        v.into_iter().map(|x| &testo[x.da..x.a]).collect()
    }

    /// Tutto quello che `crate::cerca` prende come nome, con la fonte.
    fn con_propagati(testo: &str) -> Vec<(&str, Fonte)> {
        crate::cerca(testo).into_iter().filter(|x| x.tipo == Tipo::Nome).map(|x| (&testo[x.da..x.a], x.fonte)).collect()
    }

    #[test]
    fn i_nomi_dopo_gli_indizi() {
        for (testo, attesi) in [
            ("Il paziente Mario Rossi, di anni 75", vec!["Mario Rossi"]),
            ("Paziente: ROSSI MARIO\nNato il 3/4/1950", vec!["ROSSI MARIO"]),
            ("Sig.ra Maria De Luca", vec!["Maria De Luca"]),
            ("visitato dalla Dott.ssa Anna D'Angelo.", vec!["Anna D'Angelo"]),
            ("Dott. M. Bianchi", vec!["M. Bianchi"]),
            ("prof. Gian-Luca Dell'Acqua", vec!["Gian-Luca Dell'Acqua"]),
            ("Cognome: ROSSI Nome: MARIO", vec!["ROSSI", "MARIO"]),
            ("Cognome e nome: Rossi Mario", vec!["Rossi Mario"]),
            ("Il sottoscritto Mario Rossi", vec!["Mario Rossi"]),
            ("Il/La sottoscritto/a Mario Rossi", vec!["Mario Rossi"]),
            ("Assistito: Bianchi Giulia", vec!["Bianchi Giulia"]),
            ("Mr John Smith", vec!["John Smith"]),
            ("Mrs. Jane Doe", vec!["Jane Doe"]),
            ("Sra. María Fernández", vec!["María Fernández"]),
            ("Dr. Gregory House", vec!["Gregory House"]),
            ("patient Anna Verdi", vec!["Anna Verdi"]),
            ("paciente José Pérez", vec!["José Pérez"]),
            ("Inf. Luca Neri", vec!["Luca Neri"]),
            ("Dott. Nicolò Fabbricò", vec!["Nicolò Fabbricò"]),
            ("sig. Ludwig van Beethoven", vec!["Ludwig van Beethoven"]),
            ("visto dal Sig. Rossi. Poi", vec!["Rossi"]),
            ("pz Rossi", vec!["Rossi"]),
            ("la moglie Anna Bianchi", vec!["Anna Bianchi"]),
            ("il genero Paolo Neri e la badante Olga", vec!["Paolo Neri", "Olga"]),
            ("Dott. Rossi C.F. 12345", vec!["Rossi"]),
            ("Sig. Mario Rossi Nato il", vec!["Mario Rossi"]),
            ("Paziente ROSSI MARIO ANNI 75", vec!["ROSSI MARIO"]),
            ("Paziente La Rosa Maria", vec!["La Rosa Maria"]),
        ] {
            assert_eq!(nomi(testo), attesi, "{testo:?}");
        }
    }

    #[test]
    fn le_parole_cliniche_dopo_l_indizio_non_sono_nomi() {
        for testo in [
            "paziente Vigile e orientato",
            "paziente Diabetico",
            "Paziente Collaborante",
            "PAZIENTE AFFETTO DA DIABETE",
            "PAZIENTE DIABETICO IPERTESO",
            "paziente La sera",
            "il paziente giunge in PS",
            "Sig. Il",
            "arto inf. Sinistro",
            "Dott. ",
            "Paziente BPCO",
            "Paziente: 75 anni",
            "Sr Sinusale",
            "MS Rossi",
            "nome del farmaco: Tachipirina",
            "Paziente Ricoverato",
            "Paziente Emodinamicamente stabile",
            "Paziente Diabete Mellito",
            "Paziente Disfagico, allettato",
            "PAZIENTE TRACHEOSTOMIZZATO",
            "Paziente Dializzato",
            "paziente Oggi",
            "Dott. C.F.",
        ] {
            assert!(nomi(testo).is_empty(), "{testo:?} -> {:?}", nomi(testo));
        }
    }

    #[test]
    fn la_propagazione_prende_le_altre_occorrenze_in_ogni_forma() {
        let testo = "Paziente Mario Rossi. Rossi riferisce dolore. Mario sta meglio. MARIO ROSSI firma. Rossi Mario.";
        assert_eq!(
            con_propagati(testo),
            [
                ("Mario Rossi", Fonte::Indizio),
                ("Rossi", Fonte::Propagato),
                ("Mario", Fonte::Propagato),
                ("MARIO ROSSI", Fonte::Propagato),
                ("Rossi Mario", Fonte::Propagato),
            ]
        );
    }

    #[test]
    fn la_propagazione_vuole_la_parola_intera_e_la_maiuscola() {
        let testo = "Dott. Bianchi. Globuli bianchi nella norma; ditta Bianchini; BIANCHI firma.";
        assert_eq!(con_propagati(testo), [("Bianchi", Fonte::Indizio), ("BIANCHI", Fonte::Propagato)]);
    }

    #[test]
    fn globuli_rossi_e_gli_esami_non_sono_il_cognome() {
        let testo = "Sig. Mario Rossi\nGlobuli Rossi 4.500.000/mm3\nSig. Ferro\nFerro 80 mcg/dL\nFerro riferisce stanchezza";
        assert_eq!(con_propagati(testo), [("Mario Rossi", Fonte::Indizio), ("Ferro", Fonte::Indizio), ("Ferro", Fonte::Propagato)]);
        let ultimo = crate::cerca(testo).into_iter().rfind(|x| x.tipo == Tipo::Nome).map(|x| x.da);
        assert_eq!(ultimo, testo.rfind("Ferro riferisce"));
    }

    #[test]
    fn i_vicini_ai_segnaposto_dei_nomi() {
        let originale = "[NOME_1] Rossi riferisce, la figlia Anna [NOME_2]. [TELEFONO_1] Bianchi";
        let segnaposti = crate::segnaposto::trova(originale);
        let coperto = crate::segnaposto::coperto(originale, &segnaposti);
        let t = Testo::nuovo(&coperto);
        let v: Vec<&str> = vicini_ai_segnaposto(&t, originale, &segnaposti).iter().map(|x| &originale[x.da..x.a]).collect();
        assert_eq!(v, ["Rossi", "Anna"]);
    }

    /// Revisione del 12/12, M6: fra i pezzi del nome anche più spazi e, dopo il primo pezzo, un
    /// a capo; mai una parola clinica dopo l'a capo, mai un terzo pezzo sulla riga dopo.
    #[test]
    fn il_nome_continua_dopo_un_a_capo_o_piu_spazi() {
        assert_eq!(nomi("Paziente: Mario\nRossi, 75 anni."), ["Mario\nRossi"]);
        assert_eq!(nomi("Paziente: ROSSI   MARIO, 75 anni."), ["ROSSI   MARIO"]);
        assert_eq!(nomi("Paziente: Mario Rossi\nVerona"), ["Mario Rossi"]);
        assert_eq!(nomi("Paziente: Rossi\nDiagnosi: diabete"), ["Rossi"]);
        assert_eq!(nomi("Sig. Rossi\nRiferisce dolore"), ["Rossi"]);
        assert_eq!(nomi("Sig. Ferro\nFerro 80 mcg/dL"), ["Ferro"]);
        assert_eq!(nomi("Paziente: Mario\nRossi riferisce dolore"), ["Mario\nRossi"]);
    }

    /// Revisione del 12/12, B8: nelle RSA e nei servizi il paziente è «ospite», «utente»,
    /// «degente».
    #[test]
    fn ospite_utente_e_degente_sono_indizi_di_nome() {
        assert_eq!(nomi("Ospite: Mario Rossi"), ["Mario Rossi"]);
        assert_eq!(nomi("Utente: Anna Bianchi, 82 anni"), ["Anna Bianchi"]);
        assert_eq!(nomi("il degente Luca Neri riferisce"), ["Luca Neri"]);
    }

    /// Revisione del 12/12, M1: nomi e cognomi uguali a parole dell'elenco dei «non nomi».
    #[test]
    fn i_nomi_uguali_a_parole_dell_elenco_non_restano_a_meta() {
        for (testo, atteso) in [
            ("Paziente: ROSSI DOMENICA, anni 88.", "ROSSI DOMENICA"),
            ("Paziente: DOMENICA ROSSI, anni 88.", "DOMENICA ROSSI"),
            ("Il paziente Mario Durante riferisce dolore.", "Mario Durante"),
            ("Sig.ra Anna Giunta, 70 anni.", "Anna Giunta"),
        ] {
            assert_eq!(nomi(testo), [atteso], "{testo:?}");
        }
        // Da sola dopo l'indizio resta una parola clinica.
        for testo in ["Paziente Stabile.", "PAZIENTE STABILE IN TERAPIA"] {
            assert!(nomi(testo).is_empty(), "{testo:?} -> {:?}", nomi(testo));
        }
        assert!(!crate::residui("[NOME_1] DOMENICA, anni 88.").is_empty());
    }
}
