//! Gli indirizzi: odonimo (via, viale, piazza...), nome, numero civico, CAP, comune, provincia;
//! e il comune dopo «residente a», «domiciliata in», «abita in».
//!
//! La parola «via» ha un senso clinico frequente («per via orale», «via endovenosa», «vie
//! aeree», «in via di guarigione», «e così via»): dopo l'odonimo serve una parola con l'iniziale
//! maiuscola che non sia una via di somministrazione, oppure una parola minuscola seguita dal
//! numero civico.

use crate::parole::{Elenco, Filtro, Testo, colla_di_etichetta};
use crate::segnaposto::Segnaposto;
use crate::{Fonte, Tipo, Trovato};

/// Un odonimo: le sue parole, se ammette un nome tutto minuscolo seguito dal civico («via roma
/// 12»; non «corso», «largo», «strada», che sono anche parole comuni), se è un'abbreviazione (le
/// parole unite da un punto, e il punto ammesso dopo) e se vuole la maiuscola («Loc.», non
/// «anestesia loc.»).
struct Odonimo {
    parole: &'static [&'static str],
    minuscolo: bool,
    abbreviato: bool,
    maiuscola: bool,
}

const fn od(parole: &'static [&'static str], minuscolo: bool, abbreviato: bool, maiuscola: bool) -> Odonimo {
    Odonimo { parole, minuscolo, abbreviato, maiuscola }
}

const ODONIMI: &[Odonimo] = &[
    od(&["via"], true, false, false),
    od(&["viale"], true, false, false),
    od(&["v", "le"], true, true, false),
    od(&["vle"], true, true, false),
    od(&["piazza"], true, false, false),
    od(&["p", "zza"], true, true, false),
    od(&["p", "za"], true, true, false),
    od(&["pza"], true, true, false),
    od(&["piazzale"], true, false, false),
    od(&["p", "le"], true, true, false),
    od(&["corso"], false, false, false),
    od(&["c", "so"], true, true, false),
    od(&["largo"], false, false, false),
    od(&["l", "go"], true, true, false),
    od(&["vicolo"], true, false, false),
    od(&["v", "lo"], true, true, false),
    od(&["strada"], false, false, false),
    od(&["localita"], true, false, false),
    od(&["loc"], true, true, true),
    od(&["contrada"], true, false, false),
    od(&["c", "da"], true, true, false),
    od(&["frazione"], true, false, false),
    od(&["fraz"], true, true, true),
    od(&["calle"], false, false, false),
    od(&["avenida"], false, false, false),
    od(&["avda"], false, true, false),
    od(&["plaza"], false, false, false),
    od(&["paseo"], false, false, false),
    od(&["lungomare"], false, false, false),
    od(&["lungotevere"], false, false, false),
];

/// Gli indizi del comune di residenza.
const RESIDENZA: &[&[&str]] = &[
    &["residente", "in"],
    &["residente", "a"],
    &["residente", "ad"],
    &["residenti", "a"],
    &["residenti", "in"],
    &["domiciliato", "in"],
    &["domiciliato", "a"],
    &["domiciliata", "in"],
    &["domiciliata", "a"],
    &["domiciliato", "a", "in"],
    &["domiciliato", "a", "a"],
    &["domiciliati", "a"],
    &["domiciliati", "in"],
    &["abita", "in"],
    &["abita", "a"],
    &["abitante", "in"],
    &["abitante", "a"],
    &["residenza"],
    &["domicilio"],
    &["indirizzo"],
    &["direccion"],
    &["address"],
    &["residencia"],
];

/// Le particelle dei nomi di via e di comune, valide solo se seguite da una parola maiuscola
/// («della Repubblica», «dell'Ospedale», «nell'Emilia»).
const PARTICELLE: &[&str] = &[
    "di", "del", "della", "dello", "dei", "degli", "delle", "d", "dell", "da", "dal", "dalla", "dai", "al", "alla", "ai", "agli", "alle", "sul",
    "sulla", "lo", "la", "le", "de", "nell", "nella", "nel",
];

/// Le parole che non fanno parte di un indirizzo anche con la maiuscola: articoli e parole
/// d'inizio frase, etichette, le vie di somministrazione e le vie anatomiche, i giorni.
static FERMA: Elenco = Elenco::nuovo(&[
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
    "cioe",
    "dove",
    "the",
    "of",
    "and",
    "el",
    "los",
    "las",
    "y",
    "en",
    "del",
    "tel",
    "telefono",
    "cell",
    "cellulare",
    "fax",
    "email",
    "mail",
    "pec",
    "cap",
    "codice",
    "cf",
    "nato",
    "nata",
    "data",
    "ore",
    "paziente",
    "reparto",
    "terapia",
    "diagnosi",
    "esame",
    "esami",
    "referto",
    "clinico",
    "rsa",
    "ricovero",
    "dimissione",
    "anamnesi",
    "note",
    "via",
    "vie",
    "orale",
    "os",
    "endovenosa",
    "endovena",
    "venosa",
    "intravenosa",
    "ev",
    "sottocutanea",
    "sottocute",
    "sc",
    "intramuscolare",
    "im",
    "inalatoria",
    "aerosol",
    "rettale",
    "sublinguale",
    "transdermica",
    "cutanea",
    "topica",
    "enterale",
    "parenterale",
    "nasale",
    "intranasale",
    "intratecale",
    "epidurale",
    "intradermica",
    "intravitreale",
    "intraarticolare",
    "intraossea",
    "oftalmica",
    "auricolare",
    "vaginale",
    "buccale",
    "aerea",
    "aeree",
    "biliare",
    "biliari",
    "urinaria",
    "urinarie",
    "respiratoria",
    "respiratorie",
    "digestiva",
    "digestive",
    "lacrimale",
    "lacrimali",
    "ottica",
    "ottiche",
    "nervosa",
    "piramidale",
    "extrapiramidale",
    "centrale",
    "periferica",
    "arteriosa",
    "linfatica",
    "accessoria",
    "preferenziale",
    "principale",
    "alternativa",
    "naturale",
    "endoscopica",
    "chirurgica",
    "laparoscopica",
    "percutanea",
    "transfemorale",
    "transradiale",
    "femorale",
    "radiale",
    "giugulare",
    // sonde, cateteri e accessi (revisione del 12/12, M5: «via PEG 1000 ml»)
    "peg",
    "sng",
    "png",
    "pej",
    "cvc",
    "cvp",
    "picc",
    "midline",
    "port",
    "sondino",
    "sonda",
    "catetere",
    "cannula",
    "drenaggio",
    "accesso",
    "nasogastrica",
    "gastrostomica",
    "digiunale",
    "brachiale",
    "cefalica",
    "basilica",
    "ascellare",
    "eiezione",
    "accorciamento",
    "succlavia",
    "intraperitoneale",
    "infusionale",
    "lenta",
    "rapida",
    "spettro",
    "somministrazione",
    "guarigione",
    "lunedi",
    "martedi",
    "mercoledi",
    "giovedi",
    "venerdi",
    "sabato",
    "domenica",
]);

/// Quante parole al più ha il nome di una via.
const PAROLE_DEL_NOME: usize = 6;

/// Quante parole al più ha il nome di un comune.
const PAROLE_DEL_COMUNE: usize = 4;

/// Le prime parole degli odonimi e degli indizi di residenza, per scartare in fretta le altre.
pub(crate) const PRIME: Filtro = Filtro::da_parole(&[
    "via",
    "viale",
    "v",
    "vle",
    "piazza",
    "p",
    "pza",
    "piazzale",
    "corso",
    "c",
    "largo",
    "l",
    "vicolo",
    "strada",
    "localita",
    "loc",
    "contrada",
    "frazione",
    "fraz",
    "calle",
    "avenida",
    "avda",
    "plaza",
    "paseo",
    "lungomare",
    "lungotevere",
    "residente",
    "residenti",
    "domiciliato",
    "domiciliata",
    "domiciliati",
    "abita",
    "abitante",
    "residenza",
    "domicilio",
    "indirizzo",
    "direccion",
    "address",
    "residencia",
]);

/// Gli indirizzi del testo.
#[cfg(test)]
pub(crate) fn cerca(t: &Testo, out: &mut Vec<Trovato>) {
    cerca_in(t, &t.indici(&PRIME), out);
}

/// Come `cerca`, sulle parole che [`PRIME`] ammette, calcolate una volta per tutti gli scanner.
pub(crate) fn cerca_in(t: &Testo, indici: &[usize], out: &mut Vec<Trovato>) {
    for &i in indici {
        // Le lettere sole («v», «p», «c», «l») servono solo alle abbreviazioni col punto
        // («v.le», «p.zza»): tutte le altre («s.c.», «e.v.», «l'») si scartano subito.
        if t.chiave(i).len() == 1 && t.colla_dopo(i) != "." {
            continue;
        }
        if let Some((k, odonimo)) = odonimo(t, i)
            && let Some(a) = dopo_odonimo(t, k, odonimo)
        {
            out.push(Trovato { da: t.parole[i].da, a, tipo: Tipo::Indirizzo, fonte: Fonte::Indizio });
        }
        let chiave = t.chiave(i);
        for indizio in RESIDENZA.iter().filter(|s| s[0] == chiave) {
            let Some(k) = t.segue(i, indizio) else { continue };
            let j = k + 1;
            if j >= t.quante() || !colla_di_etichetta(t.colla_dopo(k), 4) || odonimo(t, j).is_some() {
                continue;
            }
            if let Some((_, a)) = comune(t, j) {
                out.push(Trovato { da: t.parole[j].da, a, tipo: Tipo::Indirizzo, fonte: Fonte::Indizio });
            }
        }
    }
}

/// Per i residui: quello che segue un segnaposto di un indirizzo sulla stessa riga, se comincia
/// con una maiuscola o una cifra («`[INDIRIZZO_1]`. Verdi 12, 00184 Roma»): un pezzo di
/// indirizzo rimasto fuori. Si allunga sulla riga finché seguono maiuscole, cifre e particelle.
/// `t` è il testo coi segnaposto coperti, `originale` quello coi segnaposto.
pub(crate) fn vicini_ai_segnaposto(t: &Testo, originale: &str, segnaposti: &[Segnaposto]) -> Vec<Trovato> {
    let mut v = Vec::new();
    for s in segnaposti.iter().filter(|s| s.tipo == Tipo::Indirizzo) {
        let k = t.indice_da(s.a);
        if k >= t.quante() {
            continue;
        }
        let colla = &originale[s.a..t.parole[k].da];
        let colla_ok = colla.chars().count() <= 3 && colla.chars().all(|c| matches!(c, ' ' | '\u{a0}' | '.' | ','));
        if !colla_ok || !(t.maiuscola(k) || t.cifre(k)) {
            continue;
        }
        let mut u = k;
        while u + 1 < t.quante() && u < k + 10 {
            let c = t.colla_dopo(u);
            let colla_ok = c.chars().count() <= 3 && !c.contains(['\n', '\r', ';']);
            let parola_ok = t.maiuscola(u + 1) || t.cifre(u + 1) || PARTICELLE.contains(&t.chiave(u + 1));
            if !(colla_ok && parola_ok) {
                break;
            }
            u += 1;
        }
        let fine = t.parole[u].a + usize::from(originale[t.parole[u].a..].starts_with(')'));
        v.push(Trovato { da: t.parole[k].da, a: fine, tipo: Tipo::Indirizzo, fonte: Fonte::Indizio });
    }
    v
}

/// L'odonimo che comincia alla parola `i`: l'indice della sua ultima parola.
fn odonimo(t: &Testo, i: usize) -> Option<(usize, &'static Odonimo)> {
    let chiave = t.chiave(i);
    ODONIMI.iter().filter(|o| o.parole[0] == chiave).find_map(|o| {
        let k = t.segue(i, o.parole)?;
        let unito = (i..k).all(|j| t.colla_dopo(j) == ".");
        (unito && (!o.maiuscola || t.maiuscola(i))).then_some((k, o))
    })
}

/// La fine dell'indirizzo dopo l'odonimo che finisce alla parola `k`, se c'è.
fn dopo_odonimo(t: &Testo, k: usize, o: &Odonimo) -> Option<usize> {
    let colla = t.colla_dopo(k);
    let colla_ok = !colla.is_empty() && colla.len() <= 3 && colla.chars().all(|c| c == ' ' || c == '\u{a0}' || (o.abbreviato && c == '.'));
    if !colla_ok || k + 1 >= t.quante() {
        return None;
    }
    // «Frazione di Eiezione», «frazione di ...»: una frazione, non una località.
    if o.parole[0].starts_with("fraz") && t.chiave(k + 1) == "di" {
        return None;
    }
    let (mut ultimo, minuscolo) = nome(t, k + 1, o.minuscolo)?;
    // Un numero seguito da un'unità di misura o da «%» non è un civico ma una dose: «via PEG
    // 1000 ml», «in corso Augmentin 1 g», «Frazione di Eiezione 55%» (revisione, M5).
    if dose_dopo(t, ultimo) {
        return None;
    }
    let mut fine = t.parole[ultimo].a;
    match civico(t, ultimo) {
        Some((u, a)) => {
            ultimo = u;
            fine = a;
        }
        None if minuscolo => return None,
        None => {}
    }
    if let Some(a) = cap_e_comune(t, ultimo) {
        fine = a;
    }
    Some(fine)
}

/// Dopo la parola `u` (con uno spazio o una virgola) viene un numero seguito da un'unità di
/// misura o da «%»: una dose, non un civico. L'unità non è seguita da un apostrofo («12
/// L'Aquila» è un comune).
fn dose_dopo(t: &Testo, u: usize) -> bool {
    let j = u + 1;
    if j >= t.quante() || !matches!(t.colla_dopo(u), " " | ", " | ",") || !t.parola(j).starts_with(|c: char| c.is_ascii_digit()) {
        return false;
    }
    let fine = t.parole[j].a;
    let resto = t.s[fine..].trim_start_matches(' ');
    let dopo_unita = resto.trim_start_matches(|c: char| c.is_alphanumeric());
    // «3/A», «12/1»: la barra seguita da poche maiuscole o cifre è il resto del civico.
    let barra_del_civico = t.s[fine..].strip_prefix('/').is_some_and(|dopo| {
        let pezzo: String = dopo.chars().take_while(|c| c.is_alphanumeric()).collect();
        (1..=3).contains(&pezzo.chars().count()) && pezzo.chars().all(|c| c.is_uppercase() || c.is_ascii_digit())
    });
    crate::contatti::unita_dopo(t.s, fine) && !barra_del_civico && !dopo_unita.starts_with(['\'', '’'])
}

/// La parola `i` ha la maiuscola e non è fra quelle che fermano un indirizzo.
fn maiuscola_ok(t: &Testo, i: usize) -> bool {
    i < t.quante() && t.maiuscola(i) && !FERMA.contiene(t.chiave(i))
}

/// La parola `i` è tutta di lettere, minuscola, e non è una particella né una parola che ferma.
fn minuscola_ok(t: &Testo, i: usize) -> bool {
    let p = t.parola(i);
    let chiave = t.chiave(i);
    i < t.quante()
        && !chiave.is_empty()
        && p.chars().all(char::is_alphabetic)
        && p.chars().next().is_some_and(char::is_lowercase)
        && !FERMA.contiene(chiave)
        && !PARTICELLE.contains(&chiave)
}

/// La parola `i` è un'iniziale col punto seguita da altro («G.» di «Via G. Verdi»), anche se la
/// lettera da sola sarebbe un articolo («A.», «E.», «I.», «O.»).
fn iniziale(t: &Testo, i: usize) -> bool {
    i + 1 < t.quante() && t.parola(i).chars().count() == 1 && t.maiuscola(i) && matches!(t.colla_dopo(i), ". " | "." | ".\u{a0}")
}

/// Dopo la parola `i` c'è un apostrofo che la unisce alla parola dopo: «Sant'Anna», «L'Aquila»;
/// con lo spazio dopo solo per le parole corte («Ca' Rossa»).
fn apostrofo_dopo(t: &Testo, i: usize) -> bool {
    match t.colla_dopo(i) {
        "'" | "’" => true,
        "' " | "’ " => t.parola(i).chars().count() <= 3,
        _ => false,
    }
}

/// Una parola del nome alla parola `i`: maiuscola, o particella seguita da una maiuscola, o
/// iniziali col punto seguite da una parola vera («G. B. Vico»), o parola unita da un apostrofo
/// a una maiuscola («Sant'Anna»). L'indice dell'ultima parola presa.
fn parola_nome(t: &Testo, i: usize) -> Option<usize> {
    if i >= t.quante() {
        return None;
    }
    if iniziale(t, i) {
        let mut j = i;
        while iniziale(t, j) {
            j += 1;
        }
        // Dopo le iniziali ci vuole una parola di almeno due lettere: «Via E.V.» e «via E. coli»
        // non sono vie.
        return if t.parola(j).chars().count() >= 2 { parola_nome(t, j) } else { None };
    }
    if PARTICELLE.contains(&t.chiave(i)) && matches!(t.colla_dopo(i), " " | "'" | "’") && maiuscola_ok(t, i + 1) {
        return Some(con_apostrofo(t, i + 1));
    }
    if t.maiuscola(i) && !t.cifre(i) && apostrofo_dopo(t, i) && maiuscola_ok(t, i + 1) {
        return Some(con_apostrofo(t, i + 1));
    }
    (maiuscola_ok(t, i) && !t.cifre(i)).then(|| con_apostrofo(t, i))
}

/// Dalla parola `u`, le parole unite da un apostrofo a una maiuscola che seguono: l'ultima.
fn con_apostrofo(t: &Testo, mut u: usize) -> usize {
    while apostrofo_dopo(t, u) && maiuscola_ok(t, u + 1) {
        u += 1;
    }
    u
}

/// La parola `j` è un numero di una o due cifre, anche ordinale: «20», «1°» (il segno sta nella
/// colla), «1º» (il segno sta nella parola).
fn numero_della_via(t: &Testo, j: usize) -> bool {
    let p = t.parola(j);
    let cifre = p.strip_suffix('º').unwrap_or(p);
    (1..=2).contains(&cifre.len()) && cifre.bytes().all(|b| b.is_ascii_digit()) && matches!(t.colla_dopo(j), " " | "° " | "º ")
}

/// Il nome della via dalla parola `j`: parole maiuscole con le particelle, anche dopo un numero
/// («20 Settembre»); oppure, se l'odonimo lo ammette, una-tre parole minuscole (che allora
/// vogliono il civico). L'indice dell'ultima parola e se il nome è minuscolo.
fn nome(t: &Testo, j: usize, minuscolo_ammesso: bool) -> Option<(usize, bool)> {
    let mut ultimo = if let Some(u) = parola_nome(t, j) {
        u
    } else if numero_della_via(t, j) && maiuscola_ok(t, j + 1) && !t.cifre(j + 1) {
        con_apostrofo(t, j + 1)
    } else if minuscolo_ammesso && minuscola_ok(t, j) {
        let mut u = j;
        while u < j + 2 && t.colla_dopo(u) == " " && minuscola_ok(t, u + 1) {
            u += 1;
        }
        return Some((u, true));
    } else {
        return None;
    };
    let mut parole = 1;
    while parole < PAROLE_DEL_NOME && t.colla_dopo(ultimo) == " " {
        match parola_nome(t, ultimo + 1) {
            Some(u) => {
                ultimo = u;
                parole += 1;
            }
            None => break,
        }
    }
    Some((ultimo, false))
}

/// Il numero civico dopo la parola `u`: «12», «12/A», «12bis», «12 bis», «n. 45», «snc».
/// L'indice dell'ultima parola e la fine in byte.
fn civico(t: &Testo, u: usize) -> Option<(usize, usize)> {
    if !matches!(t.colla_dopo(u), " " | ", " | "," | " , ") {
        return None;
    }
    let mut j = u + 1;
    if matches!(t.chiave(j), "n" | "nr" | "civ" | "no" | "numero") && matches!(t.colla_dopo(j), " " | ". " | "." | "° " | "°") {
        j += 1;
    }
    if j >= t.quante() {
        return None;
    }
    if matches!(t.chiave(j), "snc" | "sn") {
        return Some((j, t.parole[j].a));
    }
    if let Some(c) = t.segue(j, &["s", "n", "c"]) {
        let fine = t.parole[c].a + usize::from(t.s[t.parole[c].a..].starts_with('.'));
        return Some((c, fine));
    }
    let p = t.parola(j);
    let cifre = p.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=4).contains(&cifre) || p.len() > 7 || !p.bytes().skip(cifre).all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    if t.colla_dopo(j) == "/" && j + 1 < t.quante() && t.parola(j + 1).len() <= 3 {
        return Some((j + 1, t.parole[j + 1].a));
    }
    if t.colla_dopo(j) == " " && matches!(t.chiave(j + 1), "bis" | "ter" | "quater") {
        return Some((j + 1, t.parole[j + 1].a));
    }
    Some((j, t.parole[j].a))
}

/// CAP e comune dopo la parola `u` («, 20100 Milano (MI)», « - 00184 ROMA», «, Milano»): la
/// fine in byte.
fn cap_e_comune(t: &Testo, u: usize) -> Option<usize> {
    if !matches!(t.colla_dopo(u), " " | ", " | " - " | " – " | ",") {
        return None;
    }
    let mut j = u + 1;
    let mut fine = None;
    if t.cifre(j) && t.parola(j).len() == 5 {
        fine = Some(t.parole[j].a);
        if t.colla_dopo(j) != " " {
            return fine;
        }
        j += 1;
    }
    comune(t, j).map(|(_, a)| a).or(fine)
}

/// Il comune dalla parola `j`: una-quattro parole maiuscole con le particelle, poi la provincia
/// («(MI)» o «MI»). L'indice dell'ultima parola e la fine in byte.
fn comune(t: &Testo, j: usize) -> Option<(usize, usize)> {
    let mut ultimo = parola_nome(t, j)?;
    let mut parole = 1;
    while parole < PAROLE_DEL_COMUNE && t.colla_dopo(ultimo) == " " {
        match parola_nome(t, ultimo + 1) {
            Some(u) => {
                ultimo = u;
                parole += 1;
            }
            None => break,
        }
    }
    let mut fine = t.parole[ultimo].a;
    let provincia = |i: usize| i < t.quante() && t.parola(i).len() == 2 && t.parola(i).bytes().all(|b| b.is_ascii_uppercase());
    if t.colla_dopo(ultimo) == " (" && provincia(ultimo + 1) && t.colla_dopo(ultimo + 1).starts_with(')') {
        ultimo += 1;
        fine = t.parole[ultimo].a + 1;
    }
    Some((ultimo, fine))
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::{Fonte, Tipo};

    fn valori(testo: &str) -> Vec<&str> {
        let t = Testo::nuovo(testo);
        let mut v = Vec::new();
        cerca(&t, &mut v);
        let v = crate::scelta::scegli(v, &[]);
        assert!(v.iter().all(|x| x.tipo == Tipo::Indirizzo && x.fonte == Fonte::Indizio));
        v.into_iter().map(|x| &testo[x.da..x.a]).collect()
    }

    #[test]
    fn gli_indirizzi_con_odonimo_nome_civico_cap_e_comune() {
        for (testo, indirizzo) in [
            ("abita in Via Roma 12, 20100 Milano (MI).", "Via Roma 12, 20100 Milano (MI)"),
            ("Via Roma 12, Milano", "Via Roma 12, Milano"),
            ("Viale Monza 3/A", "Viale Monza 3/A"),
            ("P.zza della Repubblica 1", "P.zza della Repubblica 1"),
            ("c.so Vittorio Emanuele II n. 45", "c.so Vittorio Emanuele II n. 45"),
            ("Via XX Settembre 20", "Via XX Settembre 20"),
            ("via 20 Settembre 5", "via 20 Settembre 5"),
            ("Loc. Poggio Bianco snc", "Loc. Poggio Bianco snc"),
            ("Largo Augusto", "Largo Augusto"),
            ("via roma 12", "via roma 12"),
            ("Via dell'Ospedale 5", "Via dell'Ospedale 5"),
            ("Contrada Santa Lucia 7", "Contrada Santa Lucia 7"),
            ("vicolo Stretto 2", "vicolo Stretto 2"),
            ("V.le Europa 7", "V.le Europa 7"),
            ("p.le Loreto 1", "p.le Loreto 1"),
            ("C.da Pantano 3", "C.da Pantano 3"),
            ("Via Garibaldi, 15", "Via Garibaldi, 15"),
            ("VIA ROMA 12 - 00184 ROMA", "VIA ROMA 12 - 00184 ROMA"),
            ("Corso Buenos Aires 12bis", "Corso Buenos Aires 12bis"),
            ("Piazza San Marco 1, 30124 Venezia VE", "Piazza San Marco 1, 30124 Venezia VE"),
        ] {
            assert_eq!(valori(testo), [indirizzo], "{testo:?}");
        }
    }

    #[test]
    fn il_comune_dopo_residente_a() {
        assert_eq!(valori("residente a Milano"), ["Milano"]);
        assert_eq!(valori("domiciliata in San Donato Milanese (MI), sposata"), ["San Donato Milanese (MI)"]);
        assert_eq!(valori("Residenza: Reggio nell'Emilia"), ["Reggio nell'Emilia"]);
        assert_eq!(valori("residente in Roma, Via Appia Nuova 100"), ["Roma", "Via Appia Nuova 100"]);
        assert_eq!(valori("domiciliato/a a Bari"), ["Bari"]);
        assert_eq!(valori("abita in Via Roma 3"), ["Via Roma 3"]);
    }

    #[test]
    fn via_in_senso_clinico_non_e_un_indirizzo() {
        for testo in [
            "per via orale",
            "via endovenosa",
            "Via endovenosa lenta",
            "VIA ENDOVENOSA",
            "Via Endovenosa 2 fl",
            "via sottocutanea 1 fl/die",
            "per via inalatoria 2 volte al dì",
            "per via rettale 1 supposta",
            "somministrare per via e.v. 3 volte",
            "vie aeree pervie",
            "Vie Aeree Superiori",
            "vie biliari",
            "vie urinarie",
            "via di somministrazione",
            "Via di somministrazione: orale",
            "Via: orale",
            "in via di guarigione",
            "e così via.",
            "e così via 3 volte",
            "via via migliorando",
            "in corso di valutazione",
            "decorso regolare",
            "terapia in corso 3 giorni",
            "corso regolare 3 giorni",
            "antibiotico a largo spettro 3 volte",
            "strada facendo 2 volte",
            "Corso Clinico",
            "residente in RSA",
            "flora residente",
            "residente a domicilio",
        ] {
            assert!(valori(testo).is_empty(), "{testo:?} -> {:?}", valori(testo));
        }
    }

    #[test]
    fn l_indirizzo_finisce_dove_comincia_la_frase_dopo() {
        assert_eq!(valori("Via Roma 3. Il paziente"), ["Via Roma 3"]);
        assert_eq!(valori("Via Roma Il paziente"), ["Via Roma"]);
        assert_eq!(valori("Via Roma 3 tel. 06 1234567"), ["Via Roma 3"]);
        assert_eq!(valori("Via Roma\nMilano"), ["Via Roma"]);
    }

    /// Revisione del 12/12, M5: «via» con una sonda o un catetere e una dose, e la frazione di
    /// eiezione, non sono indirizzi.
    #[test]
    fn le_dosi_per_sonda_o_catetere_e_la_frazione_di_eiezione_non_sono_indirizzi() {
        for testo in [
            "Nutrizione enterale via PEG 1000 ml/die",
            "acqua via SNG 200 ml x 3",
            "morfina via CVC 2 mg/h",
            "furosemide via CVP 20 mg",
            "eparina via picc 500 UI",
            "via sondino 500 ml",
            "accesso via brachiale 2 tentativi",
            "Frazione di Eiezione 55%",
            "FRAZIONE DI EIEZIONE 45%",
            "terapia in corso Augmentin 1 g x 3",
        ] {
            assert!(valori(testo).is_empty(), "{testo:?} -> {:?}", valori(testo));
        }
        // Le vie vere col civico restano.
        assert_eq!(valori("Via Roma 12, Milano"), ["Via Roma 12, Milano"]);
        assert_eq!(valori("Frazione Poggio 3"), ["Frazione Poggio 3"]);
    }

    /// Revisione del 12/12, A1: l'iniziale, l'apostrofo e l'ordinale fermavano il nome della via.
    #[test]
    fn la_via_con_l_iniziale_o_l_apostrofo_si_prende_intera() {
        for (testo, atteso) in [
            ("Residente in Via G. Verdi 12, 00184 Roma (RM)", "Via G. Verdi 12, 00184 Roma (RM)"),
            ("Viale A. Gramsci 15, Milano", "Viale A. Gramsci 15, Milano"),
            ("Via E. Fermi 3, Pavia", "Via E. Fermi 3, Pavia"),
            ("Via G. B. Vico 7", "Via G. B. Vico 7"),
            ("Via Sant'Anna 3, Bari", "Via Sant'Anna 3, Bari"),
            ("Via Roma 5, L'Aquila", "Via Roma 5, L'Aquila"),
            ("Via 1° Maggio 12, Roma", "Via 1° Maggio 12, Roma"),
            ("Via 1º Maggio 12, Roma", "Via 1º Maggio 12, Roma"),
        ] {
            assert_eq!(valori(testo), [atteso], "{testo:?}");
        }
        // Un'iniziale che non è seguita da una parola non fa un indirizzo.
        for testo in ["somministrare via E.V. 3 volte", "per via E. coli", "Via E.V."] {
            assert!(valori(testo).is_empty(), "{testo:?} -> {:?}", valori(testo));
        }
        // E se una parte resta, il secondo controllo la vede.
        assert!(!crate::residui("Residente in [INDIRIZZO_1]. Verdi 12, 00184 Roma (RM)").is_empty());
    }
}
