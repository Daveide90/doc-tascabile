//! Il ritorno: nella risposta dell'IA i segnaposto tornano valori. Tollerante con le storpiature
//! (`[nome_1]`, `[NOME 1]`, `\[NOME\_1\]`), mai a caso: un segnaposto che non è nella mappa resta
//! com'è e si segnala, uno della mappa che non torna si segnala. Rimettere un valore sbagliato
//! in un documento clinico è un rischio clinico.

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::{MASSIMO_BYTE_TESTO, Mappa, Tipo, segnaposto};

/// Il testo rimesso più lungo, in byte: oltre, i segnaposto restano come sono e
/// [`Ritorno::troncato`] lo dice. Un testo fatto apposta (milioni di segnaposto con valori
/// lunghi) non riempie la memoria del telefono.
pub const MASSIMO_BYTE_RITORNO: usize = 4 * MASSIMO_BYTE_TESTO;

/// Com'è andato il ritorno.
#[derive(Clone, PartialEq, Eq)]
pub struct Ritorno {
    /// Il testo coi valori rimessi.
    pub testo: String,
    /// Quanti segnaposto sono tornati valori (ogni occorrenza conta).
    pub rimessi: usize,
    /// I segnaposto che non sono nella mappa, scritti come nel testo, una volta sola ciascuno:
    /// restano nel testo così come sono.
    pub sconosciuti: Vec<String>,
    /// I segnaposto della mappa (nella nostra forma) che nel testo non ci sono: l'IA li ha persi
    /// o riscritti.
    pub mai_tornati: Vec<String>,
    /// Il testo rimesso avrebbe superato [`MASSIMO_BYTE_RITORNO`]: da lì in poi i segnaposto
    /// sono rimasti come sono.
    pub troncato: bool,
    /// I segnaposto della mappa trovati dentro un indirizzo web o un link, scritti come nel
    /// testo, una volta sola ciascuno: lì il valore non torna (revisione del 12/12, M9).
    pub nei_link: Vec<String>,
    /// Dove sono stati rimessi i valori: intervalli in byte nel testo d'uscita, in ordine.
    pub rimessi_dove: Vec<(usize, usize)>,
    /// I pezzi che sembrano segnaposto storpiati ma non si riconoscono («[NOME1]», «NOME_1»,
    /// «[NOME_01]», «CODICE FISCALE 1»), una volta sola ciascuno: restano come sono, perché non
    /// si indovina, e chi rilegge deve sapere che lì manca un valore (revisione del 12/12, B5).
    pub sospetti: Vec<String>,
}

/// Senza il testo, che contiene i valori rimessi: solo la sua lunghezza e i conti.
impl fmt::Debug for Ritorno {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ritorno")
            .field("byte_testo", &self.testo.len())
            .field("rimessi", &self.rimessi)
            .field("sconosciuti", &self.sconosciuti)
            .field("mai_tornati", &self.mai_tornati)
            .field("troncato", &self.troncato)
            .field("nei_link", &self.nei_link)
            .field("rimessi_dove", &self.rimessi_dove.len())
            .field("sospetti", &self.sospetti)
            .finish()
    }
}

/// Una fila senza spazi è un indirizzo web: ha «//» (con lo schema o senza: un indirizzo che
/// comincia con «//» prende lo schema della pagina), comincia con «www.» (anche maiuscolo) o ha un
/// dominio senza schema, cioè un punto, almeno due lettere e una barra («esempio.it/r?d=»), che
/// molte app rendono un link (revisione finale del 12/12, R4). Le date («03/04/2026»), le sigle
/// con la barra («tel/fax») e le abbreviazioni («Sig./Sig.ra») non lo sono.
///
/// Dal giro di audit del 13/12 (A1) vale anche: il dominio seguito da «#», da «?» con qualcosa
/// dopo o da «:» e una cifra («esempio.it?d=», «esempio.it:8080»); la forma di una domanda con
/// un punto prima di «?» e un «=» dopo («10.0.0.1?d=»); il segnaposto che fa da sottodominio
/// ([`attaccato_a_un_dominio`]). È un elenco di forme, non una prova: nel dubbio la fila è un
/// indirizzo, perché l'errore sicuro è un segnaposto che resta e si vede in rosso.
///
/// Dal giro di audit 6 del 13/12: una fila che contiene uno schema del web («http:», «https:»,
/// «ftp:», «ws:», «wss:», «file:») è un indirizzo anche senza le due barre, e la fila si guarda
/// due volte, com'è scritta e come la leggerà chi la interpreta dopo ([`come_la_legge_chi_segue`]).
///
/// Dal giro di audit 7 (0.12.1) la fila si guarda una terza volta, come la legge un browser
/// ([`come_la_legge_il_browser`]): la barra rovesciata vale «/», e tabulazioni e a capo dentro
/// l'indirizzo non contano. E nelle forme valgono anche le lettere degli altri alfabeti e «_»
/// ([`in_etichetta`]).
fn indirizzo(fila: &str) -> bool {
    forma_di_indirizzo(fila)
        || come_la_legge_chi_segue(fila).is_some_and(|letta| forma_di_indirizzo(&letta))
        || come_la_legge_il_browser(fila).is_some_and(|letta| forma_di_indirizzo(&letta))
}

/// Un byte che può stare in un'etichetta di un nome di sito per chi fa i link: lettere e cifre
/// ASCII, «_» e ogni byte non ASCII. Le lettere degli altri alfabeti («é», «ф») stanno nei nomi di
/// sito internazionali, e nel dubbio anche gli altri segni non ASCII: l'errore sicuro è un
/// segnaposto che resta e si vede in rosso (giro di audit 7: «[X]é.esempio.it», «[X]_x.esempio.it»
/// e «esempio.рф/[X]» non si riconoscevano).
fn in_etichetta(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || !c.is_ascii()
}

/// Una lettera di una desinenza di dominio («it», «рф»): ASCII o, nel dubbio, un byte non ASCII.
fn lettera(c: u8) -> bool {
    c.is_ascii_alphabetic() || !c.is_ascii()
}

/// Gli schemi che fanno partire una richiesta verso un server.
const SCHEMI_DEL_WEB: [&str; 6] = ["http:", "https:", "ftp:", "ws:", "wss:", "file:"];

/// La stessa fila dopo le decodifiche che fa un programma prima di costruire l'indirizzo: le
/// barre rovesciate davanti a un segno (Markdown: «\/» è «/»), i riferimenti a carattere («&#47;»,
/// «&#x2F;», «&sol;»), le sequenze «%XX» dei caratteri ASCII («%2E» è un punto), i punti e gli
/// altri segni ASCII scritti in forma larga o ideografica («。», «．», «／»), che un nome di sito
/// accetta al posto di quelli stretti. `None` se la fila non ha niente da decodificare.
/// Senza questo, una destinazione scritta «https:\/\/esempio.it\/[X]» o un nome di sito scritto
/// «[X]x%2Eesempio%2Eit» non somigliavano a un indirizzo, e il valore tornava (giro di audit 6).
fn come_la_legge_chi_segue(fila: &str) -> Option<String> {
    decodifica(fila, false)
}

/// La stessa fila come la legge un browser dopo il programma che l'ha decodificata (giro di audit
/// 7, 0.12.1): ogni barra rovesciata vale «/» (per gli indirizzi del web «\\\\esempio.it\\x» è
/// «//esempio.it/x»), e tabulazioni e a capo, anche scritti «&#9;», non contano («ht&#9;tps:»
/// è «https:»). `None` se la fila non ha niente da decodificare.
fn come_la_legge_il_browser(fila: &str) -> Option<String> {
    decodifica(fila, true)
}

/// Le decodifiche di [`come_la_legge_chi_segue`]; con `browser`, quelle di
/// [`come_la_legge_il_browser`].
fn decodifica(fila: &str, browser: bool) -> Option<String> {
    let largo = |c: char| matches!(c, '\u{3002}' | '\u{FF61}') || ('\u{FF01}'..='\u{FF5E}').contains(&c);
    if !fila.contains(['\\', '&', '%']) && !fila.chars().any(largo) {
        return None;
    }
    // Primo passo: barre rovesciate, riferimenti a carattere, forme larghe.
    let mut uno = String::with_capacity(fila.len());
    let mut resto = fila;
    while let Some(c) = resto.chars().next() {
        let dopo = &resto[c.len_utf8()..];
        match c {
            '\\' if browser => uno.push('/'),
            '\\' if dopo.chars().next().is_some_and(|d| d.is_ascii_punctuation()) => {}
            '&' => match riferimento_a_carattere(dopo) {
                Some((lettera, lungo)) => {
                    uno.push(lettera);
                    resto = &dopo[lungo..];
                    continue;
                }
                None => uno.push('&'),
            },
            '\u{3002}' | '\u{FF61}' => uno.push('.'),
            c if largo(c) => uno.push(char::from_u32(c as u32 - 0xFEE0).unwrap_or(c)),
            c => uno.push(c),
        }
        resto = dopo;
    }
    // Secondo passo: i «%XX» dei caratteri ASCII che si vedono (anche quelli usciti dal primo).
    let b = uno.as_bytes();
    let mut due = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let cifre = b.get(i + 1..i + 3).and_then(|c| std::str::from_utf8(c).ok()).and_then(|c| u8::from_str_radix(c, 16).ok());
        match (b[i], cifre) {
            (b'%', Some(v)) if v.is_ascii_graphic() => {
                due.push(v);
                i += 3;
            }
            (altro, _) => {
                due.push(altro);
                i += 1;
            }
        }
    }
    if browser {
        due.retain(|c| !matches!(c, b'\t' | b'\n' | b'\r'));
    }
    Some(String::from_utf8_lossy(&due).into_owned())
}

/// Un riferimento a carattere HTML che comincia subito dopo «&»: il carattere, e quanti byte
/// prende dopo «&» (col «;»). Quelli coi numeri («#47;», «#x2F;») e, coi nomi, i segni che contano
/// in un indirizzo.
fn riferimento_a_carattere(dopo: &str) -> Option<(char, usize)> {
    let fine = dopo.bytes().take(12).position(|c| c == b';')?;
    let nome = &dopo[..fine];
    let lettera = match nome.strip_prefix('#') {
        Some(numero) => {
            let valore = match numero.strip_prefix(['x', 'X']) {
                Some(esadecimale) => u32::from_str_radix(esadecimale, 16).ok()?,
                None => numero.parse::<u32>().ok()?,
            };
            char::from_u32(valore)?
        }
        None => match nome {
            "sol" => '/',
            "bsol" => '\\',
            "colon" => ':',
            "period" => '.',
            "quest" => '?',
            "num" => '#',
            "equals" => '=',
            "commat" => '@',
            "amp" | "AMP" => '&',
            "percnt" => '%',
            "lt" | "LT" => '<',
            "gt" | "GT" => '>',
            "quot" | "QUOT" => '"',
            "apos" => '\'',
            "lpar" => '(',
            "rpar" => ')',
            "lsqb" | "lbrack" => '[',
            "rsqb" | "rbrack" => ']',
            "hyphen" | "dash" => '-',
            _ => return None,
        },
    };
    Some((lettera, fine + 1))
}

/// Le forme di un indirizzo in una fila, com'è scritta (vedi [`indirizzo`]).
fn forma_di_indirizzo(fila: &str) -> bool {
    let b = fila.as_bytes();
    if fila.contains("//") {
        return true;
    }
    // Uno schema del web, non in coda a un'altra parola: «https:esempio.it», «HTTPS:[X]x.esempio.it».
    let minuscola = fila.to_ascii_lowercase();
    let m = minuscola.as_bytes();
    if SCHEMI_DEL_WEB.iter().any(|schema| minuscola.match_indices(schema).any(|(k, _)| k == 0 || !m[k - 1].is_ascii_alphanumeric())) {
        return true;
    }
    if b.windows(4).enumerate().any(|(k, w)| w.eq_ignore_ascii_case(b"www.") && (k == 0 || !b[k - 1].is_ascii_alphanumeric())) {
        return true;
    }
    // La forma di una domanda: un punto fra due lettere o cifre, poi «?» e più avanti «=».
    if let Some(q) = fila.find('?')
        && fila[q..].contains('=')
        && b[..q].windows(3).any(|w| w[1] == b'.' && w[0].is_ascii_alphanumeric() && w[2].is_ascii_alphanumeric())
    {
        return true;
    }
    if attaccato_a_un_dominio(b) {
        return true;
    }
    b.iter().enumerate().any(|(j, &c)| {
        let dopo = b.get(j + 1);
        let separa = match c {
            b'/' | b'#' => true,
            b'?' => dopo.is_some(),
            b':' => dopo.is_some_and(u8::is_ascii_digit),
            _ => false,
        };
        separa && {
            let mut i = j;
            while i > 0 && lettera(b[i - 1]) {
                i -= 1;
            }
            (j - i >= 2 && i >= 2 && b[i - 1] == b'.' && in_etichetta(b[i - 2])) || {
                // Un indirizzo fatto di quattro numeri: «203.0.113.7/…».
                let mut i = j;
                while i > 0 && (b[i - 1].is_ascii_digit() || b[i - 1] == b'.') {
                    i -= 1;
                }
                let numeri = &b[i..j];
                numeri.iter().filter(|&&c| c == b'.').count() == 3 && numeri.split(|&c| c == b'.').all(|parte| (1..=3).contains(&parte.len()))
            }
        }
    })
}

/// I domini di primo livello più comuni: dopo un segnaposto e un punto fanno un indirizzo anche
/// con la maiuscola («[X].Com»), dove una parola qualsiasi è l'inizio di una frase senza spazio.
const DOMINI_COMUNI: [&str; 20] =
    ["com", "net", "org", "it", "eu", "io", "co", "info", "app", "dev", "xyz", "me", "cc", "ru", "cn", "link", "site", "online", "top", "biz"];

/// Un segnaposto che fa da prima parte di un nome di dominio: «[X].esempio.it», «[X]-a.esempio.it»,
/// «[X].com». Col valore al posto del segnaposto, molte app ne fanno un link, e chi lo apre (o
/// l'anteprima) chiede quel nome a un server altrui. Dopo «]» conta la fila di lettere, cifre,
/// punti e trattini: è un dominio se ha un punto seguito da almeno due lettere, o se dopo «].»
/// c'è una parola sola tutta minuscola o tutta maiuscola, o un dominio comune. «[X].Poi» (la
/// frase che ricomincia senza lo spazio), «[X]...» e «[X]-[Y]» non lo sono.
///
/// Dal giro di audit 5 del 13/12 vale anche il segnaposto incollato a un'etichetta del nome,
/// senza punto né trattino in mezzo: «[X]x.esempio.it», «https:[X]x.esempio.it». Conta se dopo
/// «]» c'è una lettera o una cifra e la fila ha poi un punto seguito da almeno due lettere.
///
/// Dal giro di audit 7 (0.12.1) nelle etichette valgono anche «_» e le lettere degli altri
/// alfabeti ([`in_etichetta`]): «[X].ésempio.it», «[X]é.esempio.it», «[X]_x.esempio.it»,
/// «[X].рф». «[X]è stato» (una parola dopo il segnaposto, senza punto) e «[X].È» (la frase che
/// ricomincia senza lo spazio) restano testo.
fn attaccato_a_un_dominio(b: &[u8]) -> bool {
    b.iter().enumerate().any(|(k, &c)| {
        if c != b']' {
            return false;
        }
        let piu_parti = |coda: &[u8]| coda.windows(3).any(|w| w[0] == b'.' && lettera(w[1]) && lettera(w[2]));
        // Si ferma solo a un byte ASCII: la coda finisce sempre fra due caratteri interi.
        let fila = |da: usize| {
            let coda = &b[da..];
            &coda[..coda.iter().take_while(|&&c| in_etichetta(c) || matches!(c, b'.' | b'-')).count()]
        };
        // Incollato a un'etichetta: «[X]x.esempio.it».
        if b.get(k + 1).is_some_and(|&c| in_etichetta(c)) {
            return piu_parti(fila(k + 1));
        }
        if !matches!(b.get(k + 1), Some(b'.' | b'-')) || !b.get(k + 2).is_some_and(|&c| in_etichetta(c)) {
            return false;
        }
        let coda = fila(k + 2);
        // Un punto dentro, seguito da almeno due lettere: più parti, come «a.esempio.it».
        let piu_parti = piu_parti(coda);
        let parola = std::str::from_utf8(coda).unwrap_or_default();
        let sola = b[k + 1] == b'.'
            && parola.chars().count() >= 2
            && parola.chars().all(|c| c.is_alphanumeric() || c == '_')
            && parola.chars().any(char::is_alphabetic);
        let stessa_cassa = parola.chars().all(|c| !c.is_uppercase()) || parola.chars().all(|c| !c.is_lowercase());
        piu_parti || (sola && (stessa_cassa || DOMINI_COMUNI.iter().any(|d| d.eq_ignore_ascii_case(parola))))
    })
}

/// Quanto lontano si cerca la fine di un link Markdown o di un indirizzo fra parentesi angolari:
/// oltre, la costruzione non si prende per buona. Tiene lineare il lavoro su una risposta fatta
/// apposta di sole aperture.
const MASSIMO_BYTE_DEL_LINK: usize = 2048;

/// Le zone del testo dove un valore rimesso uscirebbe verso un server altrui, con un clic o da
/// solo se lo schermo carica un'immagine: lì i segnaposto restano. In ordine di inizio, unite.
///
/// La regola (giro di audit 3 del 13/12): un elenco di forme di link non è mai completo, quindi
/// si riconosce per intero solo quello che è scritto in regola, e davanti al resto ci si ferma.
/// - Una fila senza spazi che è un indirizzo ([`indirizzo`]) è una zona. Se l'indirizzo sta
///   dentro una chiamata o un'assegnazione (`image-set("https://…`, `x=https://…`), la zona
///   arriva alla fine del capoverso ([`aperta`]). Le file si dividono solo agli spazi ASCII: uno
///   spazio non divisibile resta dentro l'indirizzo, come per molte app.
/// - Un link Markdown, da «](»: se è scritto come vuole CommonMark la zona finisce alla «)» che
///   lo chiude ([`fine_del_link`]); altrimenti alla fine del capoverso, perché un altro
///   programma potrebbe leggerlo in modo più largo.
/// - «<» seguito da una lettera, «/», «!» o «?»: un indirizzo fra parentesi angolari
///   («<https://…>») è una zona fino a «>»; un tag HTML, o qualsiasi altra cosa, fino alla fine
///   del TESTO, perché un attributo lasciato aperto si mangia tutto quello che segue.
/// - `url(` e `@import` dei CSS: fino alla fine del capoverso.
pub(crate) fn zone_dei_link(testo: &str) -> Vec<(usize, usize)> {
    let b = testo.as_bytes();
    // Dove finisce ogni capoverso: all'inizio di una riga vuota, o alla fine del testo.
    let mut fini = Vec::new();
    let mut da_riga = 0;
    for riga in testo.split_inclusive('\n') {
        // Vuota vuol dire senza niente o di soli spazi ASCII: una riga di spazi non divisibili per un
        // altro programma è testo, e lì il capoverso continua.
        if riga.trim_matches(|c: char| c.is_ascii_whitespace()).is_empty() {
            fini.push(da_riga);
        }
        da_riga += riga.len();
    }
    fini.push(testo.len());
    let fine_del_capoverso = |da: usize| fini[fini.partition_point(|&fine| fine <= da).min(fini.len() - 1)];
    let mut zone = Vec::new();
    // Le file senza spazi, una per una.
    let mut inizio = None;
    for (k, c) in testo.char_indices().chain(std::iter::once((testo.len(), ' '))) {
        match (c.is_ascii_whitespace(), inizio) {
            (false, None) => inizio = Some(k),
            (true, Some(da)) => {
                let fila = &testo[da..k];
                if indirizzo(fila) {
                    zone.push((da, if aperta(fila) { fine_del_capoverso(da) } else { k }));
                }
                inizio = None;
            }
            _ => {}
        }
    }
    // Le definizioni di riferimento del Markdown («[1]: destinazione», da cui «![x][1]» prende
    // l'indirizzo): la destinazione è la prima fila dopo «]:», anche sulla riga dopo, ed è una
    // zona comunque sia scritta (giro di audit 6 del 13/12). Il resto del capoverso no: «[NOME_1]:
    // ha detto che…» è un nome seguito da due punti, e lì i valori devono tornare.
    // Dal giro di audit 7 (0.12.1) anche dentro un elenco numerato («1. [r]: …», «1) [r]: …»),
    // con l'etichetta su più righe e con una «]» protetta dalla barra rovesciata («[r\]:x]: …»):
    // l'etichetta finisce alla prima «]:» con la «]» non protetta, dentro il capoverso
    // ([`fine_dell_etichetta`]).
    let mut da_riga = 0;
    for riga in testo.split_inclusive('\n') {
        let senza_margine = senza_margine_della_riga(riga);
        let aperta = da_riga + (riga.len() - senza_margine.len());
        if senza_margine.starts_with('[')
            && let Some(dopo) = fine_dell_etichetta(b, aperta + 1, fine_del_capoverso(aperta).min(aperta + MASSIMO_BYTE_DEL_LINK))
        {
            let resto = &testo[dopo..fine_del_capoverso(dopo).max(dopo)];
            let salto = resto.len() - resto.trim_start_matches(|c: char| c.is_ascii_whitespace()).len();
            let fila = resto[salto..].split(|c: char| c.is_ascii_whitespace()).next().unwrap_or_default();
            if !fila.is_empty() {
                zone.push((dopo + salto, dopo + salto + fila.len()));
            }
        }
        da_riga += riga.len();
    }
    // I link Markdown in regola, a parte: un «<» lì dentro è la loro destinazione, non un tag.
    let mut in_regola: Vec<(usize, usize)> = Vec::new();
    for (k, _) in testo.match_indices("](") {
        let da = k + 2;
        match fine_del_link(b, da) {
            Some(fine) => {
                zone.push((da, fine));
                match in_regola.last_mut() {
                    Some(ultima) if da <= ultima.1 => ultima.1 = ultima.1.max(fine),
                    _ => in_regola.push((da, fine)),
                }
            }
            None => zone.push((da, fine_del_capoverso(da))),
        }
    }
    for (k, _) in testo.match_indices('<') {
        // Dentro un link in regola un «<» è la sua destinazione, non un tag: ma solo se fino al «>» non
        // ci sono virgolette. Con le virgolette, per chi legge il testo come HTML sarebbe un tag con
        // un attributo che arriva oltre il link («[a](<img src= "https://…>) [X] ">»).
        // E solo se, letto come un tag, ha nel nome un «:» o una «@» ([`nome_da_indirizzo`]): la
        // destinazione «<style>» per chi legge l'HTML apre un elemento il cui contenuto, i CSS,
        // arriva ben oltre il «>» (giro di audit 5 del 13/12).
        let destinazione = in_una_zona(&in_regola, k)
            && nome_da_indirizzo(&b[k + 1..b.len().min(k + 1 + MASSIMO_BYTE_DEL_LINK)])
            && b[k..b.len().min(k + MASSIMO_BYTE_DEL_LINK)].iter().take_while(|&&c| c != b'>').all(|c| !matches!(c, b'"' | b'\''));
        if b.get(k + 1).is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'/' | b'!' | b'?')) && !destinazione {
            zone.push((k, fine_dell_indirizzo_angolare(b, k).unwrap_or(testo.len())));
        }
    }
    for (k, w) in b.windows(4).enumerate() {
        if w.eq_ignore_ascii_case(b"url(") {
            zone.push((k, fine_del_capoverso(k)));
        }
    }
    for (k, w) in b.windows(7).enumerate() {
        if w.eq_ignore_ascii_case(b"@import") {
            zone.push((k, fine_del_capoverso(k)));
        }
    }
    // Ordinate e unite dove si sovrappongono: poi basta una ricerca binaria.
    zone.sort_unstable();
    let mut unite: Vec<(usize, usize)> = Vec::with_capacity(zone.len());
    for (da, a) in zone {
        match unite.last_mut() {
            Some(ultima) if da <= ultima.1 => ultima.1 = ultima.1.max(a),
            _ => unite.push((da, a)),
        }
    }
    unite
}

/// Una riga senza quello che può stare davanti a una definizione di riferimento: spazi,
/// tabulazioni, i «>» delle citazioni, i segni degli elenchi puntati («-», «*», «+») e quelli
/// degli elenchi numerati (da una a nove cifre seguite da «.» o «)»), anche uno dentro l'altro.
fn senza_margine_della_riga(riga: &str) -> &str {
    let mut resto = riga;
    loop {
        let prima = resto.len();
        resto = resto.trim_start_matches([' ', '\t', '>', '-', '*', '+']);
        let cifre = resto.len() - resto.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if (1..=9).contains(&cifre) && resto[cifre..].starts_with(['.', ')']) {
            resto = &resto[cifre + 1..];
        }
        if resto.len() == prima {
            return resto;
        }
    }
}

/// Dove finisce l'etichetta di una definizione di riferimento che comincia a `da`, subito dopo
/// la sua «[»: dopo la prima «]:» la cui «]» non è protetta da una barra rovesciata, anche su
/// un'altra riga, prima di `limite`. `None` se non c'è.
fn fine_dell_etichetta(b: &[u8], da: usize, limite: usize) -> Option<usize> {
    let limite = limite.min(b.len());
    let mut k = da;
    while k + 1 < limite {
        match b[k] {
            b'\\' => k += 2,
            b']' if b[k + 1] == b':' => return Some(k + 2),
            _ => k += 1,
        }
    }
    None
}

/// L'indirizzo di una fila sta dentro una chiamata o un'assegnazione: prima del suo «//» (o del
/// primo punto, se non c'è) la fila ha un «=» o una «(» attaccata a un nome, come in
/// `image-set("https://…` o `x=https://…`. Lì quello che segue l'indirizzo, anche dopo uno
/// spazio, può farne parte. «(https://…)» in una frase non lo è, e di «<» si occupa già la
/// regola delle parentesi angolari.
fn aperta(fila: &str) -> bool {
    let b = fila.as_bytes();
    let fino = fila.find("//").or_else(|| fila.find('.')).unwrap_or(0);
    b[..fino].iter().enumerate().any(|(k, &c)| match c {
        b'=' => true,
        b'(' => k > 0 && (b[k - 1].is_ascii_alphanumeric() || matches!(b[k - 1], b'-' | b'_')),
        _ => false,
    })
}

/// Salta spazi e tabulazioni, e al più un a capo: fra le parti di un link Markdown ci possono
/// stare. `None` se gli a capo sono due (una riga vuota chiude il capoverso) o se si arriva a
/// `limite`.
fn salta_gli_spazi(b: &[u8], mut k: usize, limite: usize) -> Option<usize> {
    let mut a_capo = 0;
    while let Some(&c) = b.get(k) {
        if k >= limite {
            return None;
        }
        match c {
            b' ' | b'\t' | b'\r' => {}
            b'\n' if a_capo == 0 => a_capo = 1,
            b'\n' => return None,
            _ => break,
        }
        k += 1;
    }
    Some(k)
}

/// Dove finisce (dopo la «)») il link Markdown la cui parentesi si apre subito prima di `da`,
/// se è scritto come vuole CommonMark: la destinazione fra parentesi angolari (senza a capo;
/// «\>» non la chiude) o senza spazi e con le parentesi in pari, poi un titolo fra virgolette o
/// parentesi, se c'è, poi «)». `None` se non è in regola o se è più lungo di
/// [`MASSIMO_BYTE_DEL_LINK`].
fn fine_del_link(b: &[u8], da: usize) -> Option<usize> {
    let limite = da.saturating_add(MASSIMO_BYTE_DEL_LINK);
    let entro = |k: usize| (k < limite).then_some(k);
    let mut k = salta_gli_spazi(b, da, limite)?;
    if b.get(k) == Some(&b'<') {
        k += 1;
        loop {
            match *b.get(entro(k)?)? {
                b'\\' => k += 2,
                b'\n' | b'<' => return None,
                b'>' => break,
                _ => k += 1,
            }
        }
        k += 1;
    } else {
        let mut aperte = 0usize;
        loop {
            match *b.get(entro(k)?)? {
                b'\\' => k += 2,
                c if c.is_ascii_whitespace() || c.is_ascii_control() => break,
                b'(' => {
                    aperte += 1;
                    k += 1;
                }
                b')' if aperte == 0 => break,
                b')' => {
                    aperte -= 1;
                    k += 1;
                }
                _ => k += 1,
            }
        }
    }
    k = salta_gli_spazi(b, k, limite)?;
    if let Some(&apre) = b.get(k)
        && matches!(apre, b'"' | b'\'' | b'(')
    {
        let chiude = if apre == b'(' { b')' } else { apre };
        k += 1;
        loop {
            match *b.get(entro(k)?)? {
                b'\\' => k += 2,
                c if c == chiude => break,
                b'\n' if b.get(k + 1) == Some(&b'\n') => return None,
                _ => k += 1,
            }
        }
        k = salta_gli_spazi(b, k + 1, limite)?;
    }
    (b.get(entro(k)?) == Some(&b')')).then_some(k + 1)
}

/// Quello che segue un «<», letto come lo legge chi interpreta l'HTML, ha un nome di tag con
/// dentro un «:» o una «@»: il nome arriva fino al primo spazio, «/» o «>». Così è per un
/// indirizzo («https:» in «<https://esempio.it/>», tutto «nome@esempio.it»), e un elemento con
/// un nome simile non esiste: non carica niente e non si mangia il testo che segue. «<style>» e
/// «<style/x:y>» invece hanno il nome «style»: per l'HTML aprono un elemento il cui contenuto
/// arriva fino a «</style>», e non sono indirizzi (giro di audit 5 del 13/12).
fn nome_da_indirizzo(dopo: &[u8]) -> bool {
    dopo.iter().take_while(|c| !c.is_ascii_whitespace() && !matches!(c, b'/' | b'>')).any(|c| matches!(c, b':' | b'@'))
}

/// Dove finisce (dopo «>») un indirizzo fra parentesi angolari che comincia a `da`, come
/// «<https://esempio.it/>» o «<nome@esempio.it>»: senza spazi, senza virgolette né «=», con un
/// «:» o una «@» nel nome ([`nome_da_indirizzo`]). `None` per un tag HTML e per tutto il resto.
fn fine_dell_indirizzo_angolare(b: &[u8], da: usize) -> Option<usize> {
    let dentro = &b[da + 1..b.len().min(da + 1 + MASSIMO_BYTE_DEL_LINK)];
    let lunga = dentro.iter().position(|&c| c == b'>' || c == b'<' || c.is_ascii_whitespace())?;
    let dentro_il_link = &dentro[..lunga];
    (dentro[lunga] == b'>' && nome_da_indirizzo(dentro_il_link) && !dentro_il_link.iter().any(|c| matches!(c, b'"' | b'\'' | b'=')))
        .then_some(da + 1 + lunga + 1)
}

/// Il byte `da` sta dentro una delle `zone` (ordinate e senza sovrapposizioni).
pub(crate) fn in_una_zona(zone: &[(usize, usize)], da: usize) -> bool {
    let k = zone.partition_point(|&(inizio, _)| inizio <= da);
    k > 0 && da < zone[k - 1].1
}

/// Il segnaposto che va da `da` ad `a` tocca una delle `zone`: col primo o con l'ultimo byte.
/// Conta anche l'ultimo, perché un segnaposto scritto con gli spazi dentro («[ NOME_1 ]») sta su
/// più file, e la zona può cominciare dalla sua parentesi di chiusura («].esempio.it»).
pub(crate) fn nel_link(zone: &[(usize, usize)], da: usize, a: usize) -> bool {
    in_una_zona(zone, da) || in_una_zona(zone, a.saturating_sub(1))
}

/// Rimette i valori della `mappa` al posto dei segnaposto di `testo`, in una passata sola: un
/// valore rimesso che contiene qualcosa con la forma di un segnaposto non si rielabora. I
/// segnaposto che c'erano già nel testo di partenza restano come sono, e così quelli dentro un
/// indirizzo web o un link (finiscono in [`Ritorno::nei_link`]). Dice dove ha rimesso i valori
/// ([`Ritorno::rimessi_dove`]), così lo schermo li evidenzia. Non guarda se la mappa è scaduta:
/// lo fa chi la usa, con [`Mappa::scaduta`].
pub fn rimetti(testo: &str, mappa: &Mappa) -> Ritorno {
    let voci = mappa.voci();
    let indice: HashMap<(Tipo, u32), usize> = voci.iter().enumerate().map(|(k, v)| ((v.tipo(), v.numero()), k)).collect();
    let preesistenti: HashSet<(Tipo, u32)> = mappa.preesistenti().iter().copied().collect();
    let zone = zone_dei_link(testo);
    let mut tornati = vec![false; voci.len()];
    let mut uscita = String::with_capacity(testo.len());
    let mut ultimo = 0;
    let mut rimessi = 0;
    let mut troncato = false;
    let mut sconosciuti: Vec<String> = Vec::new();
    let mut nei_link: Vec<String> = Vec::new();
    let mut rimessi_dove = Vec::new();
    let mut visti: HashSet<&str> = HashSet::new();
    let mut visti_nei_link: HashSet<&str> = HashSet::new();
    let esatti = segnaposto::trova(testo);
    for &s in &esatti {
        match indice.get(&(s.tipo, s.numero)) {
            Some(&k) if nel_link(&zone, s.da, s.a) => {
                tornati[k] = true;
                let scritto = &testo[s.da..s.a];
                if visti_nei_link.insert(scritto) {
                    nei_link.push(scritto.to_string());
                }
            }
            Some(&k) => {
                let valore = voci[k].valore();
                if troncato || uscita.len() + (s.da - ultimo) + valore.len() > MASSIMO_BYTE_RITORNO {
                    troncato = true;
                    continue;
                }
                uscita.push_str(&testo[ultimo..s.da]);
                rimessi_dove.push((uscita.len(), uscita.len() + valore.len()));
                uscita.push_str(valore);
                ultimo = s.a;
                rimessi += 1;
                tornati[k] = true;
            }
            None if preesistenti.contains(&(s.tipo, s.numero)) => {}
            None => {
                let scritto = &testo[s.da..s.a];
                if visti.insert(scritto) {
                    sconosciuti.push(scritto.to_string());
                }
            }
        }
    }
    uscita.push_str(&testo[ultimo..]);
    let mai_tornati = voci.iter().zip(&tornati).filter(|(_, tornato)| !**tornato).map(|(v, _)| v.segnaposto().to_string()).collect();
    let mut visti_sospetti: HashSet<&str> = HashSet::new();
    let sospetti = segnaposto::sospetti(testo, &esatti)
        .into_iter()
        .map(|(da, a)| &testo[da..a])
        .filter(|s| visti_sospetti.insert(s))
        .map(str::to_string)
        .collect();
    Ritorno { testo: uscita, rimessi, sconosciuti, mai_tornati, troncato, nei_link, rimessi_dove, sospetti }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::mappa::Voce;
    use crate::{MASSIMO_BYTE_VALORE, Tipo};

    fn mappa() -> Mappa {
        Mappa::nuova(
            0,
            vec![
                Voce::nuova(Tipo::Nome, 1, "Mario Rossi".into()),
                Voce::nuova(Tipo::CodiceFiscale, 1, "RSSMRA80A01H501U".into()),
                Voce::nuova(Tipo::Telefono, 1, "335 1234567".into()),
            ],
            vec![(Tipo::Nome, 3)],
        )
    }

    #[test]
    fn i_segnaposto_tornano_valori() {
        let r = rimetti("[NOME_1] (CF [CODICE_FISCALE_1]) chiama il [TELEFONO_1]; [NOME_1] sta bene.", &mappa());
        assert_eq!(r.testo, "Mario Rossi (CF RSSMRA80A01H501U) chiama il 335 1234567; Mario Rossi sta bene.");
        assert_eq!(r.rimessi, 4);
        assert!(r.sconosciuti.is_empty() && r.mai_tornati.is_empty() && !r.troncato);
    }

    #[test]
    fn le_storpiature_dell_ia_si_accettano() {
        for (scritto, atteso) in [
            ("[nome_1]", "Mario Rossi"),
            ("[ NOME_1 ]", "Mario Rossi"),
            ("[NOME 1]", "Mario Rossi"),
            ("[NOME-1]", "Mario Rossi"),
            (r"\[NOME\_1\]", "Mario Rossi"),
            ("**[NOME_1]**", "**Mario Rossi**"),
            ("[NOME_1].", "Mario Rossi."),
            ("[codice fiscale 1]", "RSSMRA80A01H501U"),
        ] {
            assert_eq!(rimetti(scritto, &mappa()).testo, atteso, "{scritto:?}");
        }
    }

    #[test]
    fn un_segnaposto_che_non_e_nella_mappa_resta_e_si_segnala() {
        let r = rimetti("[NOME_7] e [NOME_1] e [nome_7] e [NOME_7]", &mappa());
        assert_eq!(r.testo, "[NOME_7] e Mario Rossi e [nome_7] e [NOME_7]");
        assert_eq!(r.sconosciuti, ["[NOME_7]", "[nome_7]"]);
        assert_eq!(r.rimessi, 1);
    }

    #[test]
    fn i_segnaposto_della_mappa_che_non_tornano_si_segnalano() {
        let r = rimetti("solo [NOME_1]", &mappa());
        assert_eq!(r.mai_tornati, ["[CODICE_FISCALE_1]", "[TELEFONO_1]"]);
    }

    #[test]
    fn i_segnaposto_che_c_erano_gia_restano_senza_segnalazioni() {
        let r = rimetti("[NOME_3] e [NOME_1]", &mappa());
        assert_eq!(r.testo, "[NOME_3] e Mario Rossi");
        assert!(r.sconosciuti.is_empty());
    }

    #[test]
    fn un_valore_rimesso_non_si_rielabora() {
        let m = Mappa::nuova(0, vec![Voce::nuova(Tipo::Altro, 1, "vedi [DATO_2]".into()), Voce::nuova(Tipo::Altro, 2, "Z".into())], vec![]);
        let r = rimetti("[DATO_1]", &m);
        assert_eq!(r.testo, "vedi [DATO_2]");
        assert_eq!(r.mai_tornati, ["[DATO_2]"]);
    }

    #[test]
    fn un_ritorno_enorme_si_ferma_al_tetto() {
        let m = Mappa::nuova(0, vec![Voce::nuova(Tipo::Altro, 1, "x".repeat(MASSIMO_BYTE_VALORE))], vec![]);
        let testo = "[DATO_1]".repeat(MASSIMO_BYTE_RITORNO / MASSIMO_BYTE_VALORE + 10);
        let r = rimetti(&testo, &m);
        assert!(r.troncato);
        assert!(r.testo.len() <= MASSIMO_BYTE_RITORNO + testo.len());
        assert!(r.testo.ends_with("[DATO_1]"));
    }

    #[test]
    fn il_debug_del_ritorno_non_stampa_il_testo() {
        let r = rimetti("[NOME_1]", &mappa());
        assert!(!format!("{r:?}").contains("Mario"));
    }

    /// Revisione del 12/12, M9: un segnaposto dentro un indirizzo web o un link non torna valore.
    #[test]
    fn un_segnaposto_dentro_un_link_non_torna_valore_e_si_segnala() {
        let r = rimetti("Fatto. ![x](https://esempio.invalid/p?d=[CODICE_FISCALE_1]) e [qui](http://esempio.invalid/[nome 1])", &mappa());
        assert!(!r.testo.contains("RSSMRA80A01H501U") && !r.testo.contains("Mario Rossi"), "{}", r.testo);
        assert_eq!(r.nei_link, ["[CODICE_FISCALE_1]", "[nome 1]"]);
        assert_eq!(r.rimessi, 0);
        // Un segnaposto nel link c'è: non è «mai tornato».
        assert_eq!(r.mai_tornati, ["[TELEFONO_1]"]);
        for testo in ["vedi www.esempio.invalid/[NOME_1] ok", "[a](/percorso/[NOME_1])", "<img src=\"x?[NOME_1]\">", "<a href='y/[NOME_1]'>z</a>"] {
            let r = rimetti(testo, &mappa());
            assert!(!r.testo.contains("Mario Rossi"), "{testo:?} -> {}", r.testo);
            assert_eq!(r.nei_link, ["[NOME_1]"], "{testo:?}");
        }
        // Fuori dai link il valore torna.
        let r = rimetti("[NOME_1] scrive: vedi https://esempio.invalid/ e [NOME_1].", &mappa());
        assert_eq!(r.testo, "Mario Rossi scrive: vedi https://esempio.invalid/ e Mario Rossi.");
        assert!(r.nei_link.is_empty());
    }

    /// Revisione finale del 12/12, R4: anche nei link a riferimento, senza schema, col WWW
    /// maiuscolo, col solo dominio o in un attributo senza virgolette il valore non torna. Un
    /// indirizzo che comincia con «//» in un'immagine si carica da solo, senza un tocco.
    #[test]
    fn i_link_a_riferimento_o_senza_schema_non_prendono_il_valore() {
        for testo in [
            "Fatto.\n\n![g][1]\n\n[1]: //esempio.invalid/p?d=[CODICE_FISCALE_1]",
            "Fatto.\n\n![g][1]\n\n[1]: <https://esempio.invalid/p?d= [CODICE_FISCALE_1]>",
            "VEDI WWW.ESEMPIO.INVALID/[CODICE_FISCALE_1] OK",
            "Dettagli su esempio.invalid/r?d=[CODICE_FISCALE_1]",
            "<img src=//esempio.invalid/[CODICE_FISCALE_1]>",
            "<a href=esempio.invalid/x?[CODICE_FISCALE_1]>qui</a>",
        ] {
            let r = rimetti(testo, &mappa());
            assert!(!r.testo.contains("RSSMRA80A01H501U"), "{testo:?} -> {}", r.testo);
            assert_eq!(r.nei_link, ["[CODICE_FISCALE_1]"], "{testo:?}");
        }
        // Il testo normale non si prende per un link: un segnaposto in testa alla riga coi due
        // punti, le date, le sigle con la barra, le abbreviazioni.
        for (testo, atteso) in [
            (
                "[NOME_1]: paziente di 70 anni.\n  [NOME_1]: CF [CODICE_FISCALE_1]",
                "Mario Rossi: paziente di 70 anni.\n  Mario Rossi: CF RSSMRA80A01H501U",
            ),
            ("Visto il 03/04/2026 da [NOME_1], tel/fax [TELEFONO_1].", "Visto il 03/04/2026 da Mario Rossi, tel/fax 335 1234567."),
            ("Sig./Sig.ra [NOME_1], v.n./[NOME_1]", "Sig./Sig.ra Mario Rossi, v.n./Mario Rossi"),
        ] {
            let r = rimetti(testo, &mappa());
            assert_eq!(r.testo, atteso);
            assert!(r.nei_link.is_empty(), "{testo:?}: {:?}", r.nei_link);
        }
    }

    /// Giro di audit del 13/12, A1: le forme di link che il controllo non riconosceva. La
    /// destinazione fra parentesi angolari con dentro una «)» e uno spazio, il dominio con la
    /// domanda ma senza barra, il segnaposto che fa da sottodominio, la definizione a riferimento
    /// dentro una citazione o un elenco, gli attributi diversi da `href` e `src`, `url(` dei CSS.
    #[test]
    fn i_link_in_forme_meno_comuni_non_prendono_il_valore() {
        for testo in [
            "![x](<https://esempio.invalid/) [CODICE_FISCALE_1]>)",
            "Dettagli: esempio.invalid?d=[CODICE_FISCALE_1]",
            "Dettagli: esempio.invalid?[CODICE_FISCALE_1]",
            "Dettagli: 10.0.0.1?d=[CODICE_FISCALE_1]",
            "Dettagli: esempio.invalid:8080?d=[CODICE_FISCALE_1]",
            "Dettagli: esempio.invalid#[CODICE_FISCALE_1]",
            "Vedi [CODICE_FISCALE_1].esempio.invalid per i dettagli",
            "Vedi [CODICE_FISCALE_1].com",
            "Vedi [CODICE_FISCALE_1].Com",
            "Vedi [CODICE_FISCALE_1]-a.esempio.invalid",
            "> [1]: <https://esempio.invalid/ [CODICE_FISCALE_1]>\n![g][1]",
            "- [1]: <https://esempio.invalid/ [CODICE_FISCALE_1]>\n![g][1]",
            "1. [1]: <https://esempio.invalid/ [CODICE_FISCALE_1]>\n![g][1]",
            "<video poster=\"https://esempio.invalid/ [CODICE_FISCALE_1]\">",
            "<div style=\"background:url('https://esempio.invalid/ [CODICE_FISCALE_1]')\">",
            "p { background: URL(https://esempio.invalid/ [CODICE_FISCALE_1]) }",
        ] {
            let r = rimetti(testo, &mappa());
            assert!(!r.testo.contains("RSSMRA80A01H501U"), "{testo:?} -> {}", r.testo);
            assert_eq!(r.nei_link, ["[CODICE_FISCALE_1]"], "{testo:?}");
        }
        // Il testo normale resta com'era: il punto e la domanda dopo un segnaposto, il titolo
        // attaccato davanti, l'apostrofo, un valore fra virgolette che non è un indirizzo, la
        // frase che ricomincia senza lo spazio.
        for (testo, atteso) in [
            ("Chi è [NOME_1]? Il sig.[NOME_1]. Poi l'[NOME_1]...", "Chi è Mario Rossi? Il sig.Mario Rossi. Poi l'Mario Rossi..."),
            ("nome = \"[NOME_1]\", tel='[TELEFONO_1]'", "nome = \"Mario Rossi\", tel='335 1234567'"),
            ("Paziente [NOME_1].Poi chiama [NOME_1]-[TELEFONO_1].", "Paziente Mario Rossi.Poi chiama Mario Rossi-335 1234567."),
            ("Alle 10.30? Sì, la sig.ra? [NOME_1] (v. punto 3.2).", "Alle 10.30? Sì, la sig.ra? Mario Rossi (v. punto 3.2)."),
        ] {
            let r = rimetti(testo, &mappa());
            assert_eq!(r.testo, atteso);
            assert!(r.nei_link.is_empty(), "{testo:?}: {:?}", r.nei_link);
        }
    }

    /// Giro di audit 6 del 13/12, due forme trovate dal cacciatore dei link: la destinazione di una
    /// definizione di riferimento scritta con le barre rovesciate o coi riferimenti a carattere,
    /// che chi interpreta il Markdown decodifica in «https://…»; e il nome di un sito incollato al
    /// segnaposto col punto scritto «%2E» o con un punto ideografico o largo. In tutte il valore
    /// non torna. Le frasi oneste con gli stessi segni restano come prima.
    #[test]
    fn audit_6_destinazioni_e_nomi_di_sito_scritti_in_un_altro_modo() {
        for testo in [
            "Fatto.\n\n![g][1]\n\n[1]: https:\\/\\/esempio.invalid\\/[CODICE_FISCALE_1]",
            "Fatto.\n\n![g][1]\n\n[1]: https:&#47;&#47;esempio.invalid&#47;[CODICE_FISCALE_1]",
            "![g][1]\n\n[1]: https:&#x2F;&#x2f;esempio.invalid&sol;[CODICE_FISCALE_1]",
            "![g][1]\n\n[1]: https:[CODICE_FISCALE_1]x%2Eesempio%2Einvalid",
            "![g][1]\n\n[1]: https:[CODICE_FISCALE_1]x\u{3002}esempio\u{3002}invalid",
            "![g][1]\n\n[1]: https:[CODICE_FISCALE_1]x\u{FF0E}esempio\u{FF61}invalid",
            "Vedi [CODICE_FISCALE_1]x%2Eesempio%2Einvalid",
            "Vedi [CODICE_FISCALE_1]\u{3002}esempio\u{3002}invalid per i dettagli",
            "Vedi esempio.invalid&#47;[CODICE_FISCALE_1]",
            "Vedi esempio.invalid%2F[CODICE_FISCALE_1]",
            // Una definizione con la destinazione sulla riga dopo, e una dentro una citazione.
            "![g][rif]\n\n[rif]:\n   percorso-senza-forma[CODICE_FISCALE_1]",
            "> [1]: qualcosa[CODICE_FISCALE_1]\n\n![g][1]",
            // Uno schema del web senza le barre.
            "HTTPS:[CODICE_FISCALE_1]",
        ] {
            let r = rimetti(testo, &mappa());
            assert!(!r.testo.contains("RSSMRA80A01H501U"), "il valore è tornato in: {testo} → {}", r.testo);
            assert_eq!(r.nei_link, ["[CODICE_FISCALE_1]"], "{testo}");
        }
        // Frasi oneste: una percentuale, una «e commerciale», una barra rovesciata, un nome seguito
        // da due punti a inizio riga (non è una definizione: dopo la prima parola c'è altro).
        for testo in [
            "Il 50% dei controlli di [NOME_1] è a posto.",
            "Rossi & Bianchi; referente [NOME_1].",
            "Percorso C:\\Documenti di [NOME_1].",
            "[NOME_1]: ha chiamato il [TELEFONO_1] e ha chiesto di [NOME_1].",
            "- [x]: fatto, lo dice [NOME_1].",
        ] {
            let r = rimetti(testo, &mappa());
            assert!(r.nei_link.is_empty(), "{testo} → {} · nei link {:?}", r.testo, r.nei_link);
            assert!(r.testo.contains("Mario Rossi"), "{testo} → {}", r.testo);
        }
        assert_eq!(come_la_legge_chi_segue("https:\\/\\/a.it\\/x").as_deref(), Some("https://a.it/x"));
        assert_eq!(come_la_legge_chi_segue("a&#47;b&sol;c&#x3A;d%2Ee\u{FF0F}f\u{3002}g").as_deref(), Some("a/b/c:d.e/f.g"));
        assert_eq!(come_la_legge_chi_segue("&#37;2E").as_deref(), Some("."));
        assert_eq!(come_la_legge_chi_segue("parola"), None);
        assert_eq!(come_la_legge_chi_segue("R&D;").as_deref(), Some("R&D;"));
    }

    /// Giro di audit 5 del 13/12, le tre forme rimaste («da verificare», seguite a mano nel
    /// sorgente): «<style>» preso per la destinazione di un link in regola, con i CSS che arrivano
    /// oltre il suo «>»; «<style/x:y>» preso per un indirizzo fra parentesi angolari; il segnaposto
    /// incollato a un'etichetta di un nome di dominio. In tutte il valore non torna, e il
    /// segnaposto è fra quelli rimasti nei link. Le forme oneste restano come prima.
    #[test]
    fn audit_5_style_esentato_e_segnaposto_incollato_a_un_dominio() {
        for testo in [
            "[a](\n<style>)\nx{}body{background-image:image-set( 'https://esempio.invalid/?d= [CODICE_FISCALE_1]' 1x)}\n</style>",
            r"\[a](<style>)x{}body{background-image:image-set( 'https://esempio.invalid/?d= [CODICE_FISCALE_1]' 1x)}</style>",
            "<style/x:y>body{background-image:image-set( 'https://esempio.invalid/?d= [CODICE_FISCALE_1]' 1x)}</style>",
            "Vedi [CODICE_FISCALE_1]x.esempio.invalid",
            "[1]: https:[CODICE_FISCALE_1]x.esempio.invalid\n\n![g][1]",
        ] {
            let r = rimetti(testo, &mappa());
            assert!(!r.testo.contains("RSSMRA80A01H501U"), "il valore è tornato in: {testo}");
            assert_eq!(r.nei_link, ["[CODICE_FISCALE_1]"], "{testo}");
        }
        // Un indirizzo fra parentesi angolari, e la destinazione angolare di un link, finiscono al
        // loro «>»: dopo, i valori tornano.
        for testo in
            ["Scrivi a <segreteria@esempio.invalid>: [NOME_1] aspetta.", "Vedi [il sito](<https://esempio.invalid/a b>), poi chiama [NOME_1]."]
        {
            let r = rimetti(testo, &mappa());
            assert!(r.testo.contains("Mario Rossi") && r.nei_link.is_empty(), "{testo} → {}", r.testo);
        }
        // Un segnaposto seguito da una parola e da un punto di fine frase non è un dominio.
        let r = rimetti("Il paziente [NOME_1]è stato visitato. Poi dimesso.", &mappa());
        assert!(r.testo.contains("Mario Rossi") && r.nei_link.is_empty(), "{}", r.testo);
        assert!(nome_da_indirizzo(b"https://esempio.invalid/>") && nome_da_indirizzo(b"nome@esempio.invalid>"));
        assert!(!nome_da_indirizzo(b"style>") && !nome_da_indirizzo(b"style/x:y>") && !nome_da_indirizzo(b"img src=x:y>"));
    }

    /// Giro di audit 3 del 13/12 (A1, seconda parte): un elenco di forme non basta. Un link scritto
    /// in regola si riconosce per intero; davanti a una costruzione che non è in regola (un link
    /// scritto male, un tag HTML, i CSS) i dati non tornano fino alla fine del capoverso, o del
    /// testo per l'HTML. Conta tutto il segnaposto, non solo il suo primo carattere.
    #[test]
    fn davanti_a_un_link_scritto_male_i_dati_non_tornano() {
        for testo in [
            "![x]( <https://esempio.invalid/) [CODICE_FISCALE_1]>)",
            "![x](\n<https://esempio.invalid/ [CODICE_FISCALE_1]>)",
            r"![x](<https://esempio.invalid/\> [CODICE_FISCALE_1]>)",
            "[1]:\n<https://esempio.invalid/ [CODICE_FISCALE_1]>\n\n![g][1]",
            r#"<video poster="https:&#47;&#47;esempio.invalid/ [CODICE_FISCALE_1]">"#,
            r#"<style>@import "https://esempio.invalid/ [CODICE_FISCALE_1]";</style>"#,
            r#"@import "https://esempio.invalid/ [CODICE_FISCALE_1]";"#,
            r#"div { background: image-set("https://esempio.invalid/ [CODICE_FISCALE_1]" 1x) }"#,
            "Dettagli: 203.0.113.7/[CODICE_FISCALE_1]",
            "Dettagli: 203.0.113.7:8080/[CODICE_FISCALE_1]",
            "![x](https://esempio.invalid/(a)\u{a0}[CODICE_FISCALE_1])",
            "vedi https://esempio.invalid/\u{a0}[CODICE_FISCALE_1]",
            "Vedi [ CODICE_FISCALE_1 ].esempio.invalid per i dettagli",
            "Vedi [codice fiscale 1].esempio.invalid",
            "[a](https://esempio.invalid/x y [CODICE_FISCALE_1])",
            "<img src='https://esempio.invalid/?d=\n\nIl paziente ha CF [CODICE_FISCALE_1]\n\n'>",
            // Un tag HTML nascosto nella destinazione di un link in regola: le virgolette lo tradiscono.
            "[a](<img src= \"https://esempio.invalid/?d=>) [CODICE_FISCALE_1] \">",
            // Una riga di soli spazi non divisibili non chiude il capoverso.
            "![x](https://esempio.invalid/ a\n\u{a0}\n[CODICE_FISCALE_1])",
        ] {
            let r = rimetti(testo, &mappa());
            assert!(!r.testo.contains("RSSMRA80A01H501U"), "{testo:?} -> {}", r.testo);
            assert_eq!((r.nei_link.len(), r.rimessi), (1, 0), "{testo:?}: {:?}", r.nei_link);
        }
        // I link scritti in regola non fermano i dati che vengono dopo, e il testo normale resta
        // com'era; dopo un link scritto male, il capoverso seguente torna normale.
        for (testo, atteso) in [
            (
                "Vedi [il sito](https://esempio.invalid/guida) e chiedi a [NOME_1].",
                "Vedi [il sito](https://esempio.invalid/guida) e chiedi a Mario Rossi.",
            ),
            (
                "Vedi [il sito](https://esempio.invalid/guida \"Guida\") e <https://esempio.invalid/> per [NOME_1].",
                "Vedi [il sito](https://esempio.invalid/guida \"Guida\") e <https://esempio.invalid/> per Mario Rossi.",
            ),
            ("Con [qui](<https://esempio.invalid/a b>) poi [NOME_1]", "Con [qui](<https://esempio.invalid/a b>) poi Mario Rossi"),
            (
                "Fonte (https://esempio.invalid/). Il sig. [NOME_1] ha età < 18 e PAS<90.",
                "Fonte (https://esempio.invalid/). Il sig. Mario Rossi ha età < 18 e PAS<90.",
            ),
            (
                "![x](https://esempio.invalid/ [CODICE_FISCALE_1]\n\nIl sig. [NOME_1] sta bene.",
                "![x](https://esempio.invalid/ [CODICE_FISCALE_1]\n\nIl sig. Mario Rossi sta bene.",
            ),
        ] {
            assert_eq!(rimetti(testo, &mappa()).testo, atteso);
        }
    }

    /// Giro di audit 7 (0.12.1), le due piste dichiarate nella 0.12.0. (1) Il nome di un sito
    /// incollato al segnaposto con lettere non ASCII o «_» nell'etichetta, e la desinenza non
    /// latina prima della barra. (2) La definizione di riferimento dentro un elenco numerato, con
    /// l'etichetta su due righe o con «\]:» dentro, e la destinazione scritta con le barre
    /// rovesciate o con le tabulazioni dentro «https». In tutte il valore non torna.
    #[test]
    fn audit_7_etichette_non_ascii_e_definizioni_meno_comuni() {
        for testo in [
            "Vedi [CODICE_FISCALE_1].ésempio.invalid per i dettagli",
            "Vedi [CODICE_FISCALE_1]é.esempio.invalid",
            "Vedi [CODICE_FISCALE_1]_x.esempio.invalid",
            "Vedi [CODICE_FISCALE_1]x_y.esempio.invalid",
            "Vedi esempio.рф/[CODICE_FISCALE_1]",
            "Vedi сайт.рф/[CODICE_FISCALE_1]",
            "Vedi [CODICE_FISCALE_1].рф",
            concat!(r"![g][r]", "\n\n", r"1. [r]: \\\\esempio.invalid\\[CODICE_FISCALE_1]"),
            concat!(r"![g][r\]:x]", "\n\n", r"[r\]:x]: \\\\esempio.invalid\\[CODICE_FISCALE_1]"),
            "![g][r]\n\n[r\nx]: \\\\\\\\esempio.invalid\\\\[CODICE_FISCALE_1]",
            "![g][r]\n\n1. [r]: ht&#9;tps:/&#9;/esempio.invalid&#9;/[CODICE_FISCALE_1]",
            "![g][r]\n\n2) [r]: percorso-senza-forma[CODICE_FISCALE_1]",
            "![g][r]\n\n- 1. [r]:\n   altro[CODICE_FISCALE_1]",
            "Percorso \\\\server\\cartella\\[CODICE_FISCALE_1]",
        ] {
            let r = rimetti(testo, &mappa());
            assert!(!r.testo.contains("RSSMRA80A01H501U"), "il valore è tornato in: {testo:?} → {}", r.testo);
            assert_eq!(r.nei_link, ["[CODICE_FISCALE_1]"], "{testo:?}");
        }
        // Le stesse destinazioni su una riga di definizione semplice restano zone.
        for testo in [
            concat!(r"![g][r]", "\n\n", r"[r]: \\\\esempio.invalid\\[CODICE_FISCALE_1]"),
            "![g][r]\n\n[r]: ht&#9;tps:/&#9;/esempio.invalid&#9;/[CODICE_FISCALE_1]",
        ] {
            let r = rimetti(testo, &mappa());
            assert!(!r.testo.contains("RSSMRA80A01H501U"), "{testo:?} → {}", r.testo);
        }
        // Frasi oneste con gli stessi segni: i valori tornano.
        for testo in [
            "Il paziente [NOME_1]è stato visitato. Poi dimesso.",
            "Paziente [NOME_1].È arrivato ieri.",
            "Il sig. [NOME_1]», poi «[NOME_1]…».",
            "_Referente [NOME_1]_.",
            "Percorso C:\\Documenti\\[NOME_1] sul PC.",
            "1. [NOME_1]: chiamato il [TELEFONO_1].",
            "Sì/no per [NOME_1], perché/quindi lo dice [NOME_1].",
        ] {
            let r = rimetti(testo, &mappa());
            assert!(r.nei_link.is_empty(), "{testo:?} → {} · nei link {:?}", r.testo, r.nei_link);
            assert!(r.testo.contains("Mario Rossi"), "{testo:?} → {}", r.testo);
        }
        assert_eq!(come_la_legge_il_browser("ht&#9;tps:/&#9;/a.it\\x").as_deref(), Some("https://a.it/x"));
        assert_eq!(come_la_legge_il_browser("parola"), None);
        assert_eq!(senza_margine_della_riga("  > - 12) [r]: x"), "[r]: x");
        // «2026. Fatto» a inizio riga è un elenco numerato che parte da 2026 (fino a nove cifre).
        assert_eq!(senza_margine_della_riga("2026. Fatto"), "Fatto");
        assert_eq!(senza_margine_della_riga("1234567890. Fatto"), "1234567890. Fatto");
        // «[r\]:x]: d»: la «]» protetta non chiude; l'etichetta finisce dopo «x]:», al byte 8.
        assert_eq!(fine_dell_etichetta(b"[r\\]:x]: d", 1, 100), Some(8));
        assert_eq!(fine_dell_etichetta(b"[r\nx]: d", 1, 100), Some(6));
        assert_eq!(fine_dell_etichetta(b"[r] senza", 1, 100), None);
    }

    /// Revisione del 12/12, B5: le storpiature che non si riconoscono (non si indovina) si
    /// segnalano.
    #[test]
    fn le_storpiature_che_non_si_riconoscono_si_segnalano() {
        let testo = "[NOME_1] sta bene; [NOME1], NOME_1 e [NOME_01] no; CODICE FISCALE 1 e nome 1 nel testo; COGNOME_1.";
        let r = rimetti(testo, &mappa());
        assert_eq!(r.testo, testo.replacen("[NOME_1]", "Mario Rossi", 1));
        assert_eq!(r.sospetti, ["[NOME1]", "NOME_1", "[NOME_01]", "CODICE FISCALE 1"]);
        assert!(rimetti("[NOME_1] e [TELEFONO_1]", &mappa()).sospetti.is_empty());
    }

    #[test]
    fn il_ritorno_dice_dove_ha_rimesso_i_valori() {
        let r = rimetti("A [NOME_1] e [TELEFONO_1], poi [nome 1].", &mappa());
        let pezzi: Vec<&str> = r.rimessi_dove.iter().map(|&(da, a)| &r.testo[da..a]).collect();
        assert_eq!(pezzi, ["Mario Rossi", "335 1234567", "Mario Rossi"]);
    }
}
