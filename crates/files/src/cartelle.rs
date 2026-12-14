//! Le cartelle del telefono: che cosa c'è dentro, e le scorciatoie della Home.

use std::cmp::Ordering;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::iter::Peekable;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::{Genere, Tipo, genere_da_nome, tipo_da_nome};

/// Una riga del navigatore: una cartella o un file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voce {
    /// Il nome da mostrare (se non è UTF-8 valido, con i caratteri sostitutivi).
    pub nome: String,
    /// Il percorso vero, da aprire o da visitare.
    pub percorso: PathBuf,
    pub cartella: bool,
    /// Sempre `Tipo::Altro` per le cartelle, anche se il nome finisce con «.docx».
    pub tipo: Tipo,
    pub modificato: Option<SystemTime>,
    /// La misura del file; 0 per le cartelle.
    pub byte: u64,
}

impl Voce {
    /// Il genere del file, per l'icona e il filtro della sezione «File»; una cartella è `Altro`,
    /// come per il tipo.
    pub fn genere(&self) -> Genere {
        if self.cartella { Genere::Altro } else { genere_da_nome(&self.nome) }
    }
}

/// Che cosa guarda l'ordine dei file di una cartella (richiesta dell'autore del 13/12: «gli
/// strumenti più utili, come ultimo utilizzo (default), tipo ecc.»). Ogni chiave ha il suo verso
/// solito; `Ordine::inverso` lo gira.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Chiave {
    /// Dall'usato più di recente: la data più vicina fra l'ultima modifica e l'ultima apertura
    /// in Tascabile (vedi `ordina_con`). A parità, per nome.
    #[default]
    Uso,
    /// Per nome, come `elenca`.
    Nome,
    /// Dal più grande; a parità, per nome.
    Misura,
    /// Per genere (documenti, PDF, fogli, slide, immagini, video, audio, archivi, il resto), poi
    /// per estensione, poi per nome.
    Genere,
}

/// L'ordine dei file in una cartella del navigatore: la chiave e il verso. Fino alla 0.11.0 le
/// scelte erano due, «ultima modifica» (il default, richiesta dell'autore del 10/11) e «nome».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ordine {
    pub chiave: Chiave,
    /// Al contrario del verso solito della chiave: dal meno recente, dalla Z, dal più piccolo.
    pub inverso: bool,
}

impl Ordine {
    /// L'ordine per `chiave`, nel suo verso solito.
    pub fn per(chiave: Chiave) -> Self {
        Ordine { chiave, inverso: false }
    }

    /// Le parole con cui si scrive nel file delle scelte: la chiave e, se serve, «inverso».
    pub fn testo(self) -> String {
        let chiave = match self.chiave {
            Chiave::Uso => "uso",
            Chiave::Nome => "nome",
            Chiave::Misura => "misura",
            Chiave::Genere => "genere",
        };
        if self.inverso { format!("{chiave} inverso") } else { chiave.to_string() }
    }

    /// L'ordine scritto in `testo`. Una chiave che non si conosce è l'ultimo utilizzo: lo è anche
    /// «modifica», la parola scritta fino alla 0.11.0.
    pub fn da_testo(testo: &str) -> Self {
        let mut parole = testo.split_whitespace();
        let chiave = match parole.next() {
            Some("nome") => Chiave::Nome,
            Some("misura") => Chiave::Misura,
            Some("genere") => Chiave::Genere,
            _ => Chiave::Uso,
        };
        Ordine { chiave, inverso: parole.next() == Some("inverso") }
    }
}

/// Mette `voci` nell'ordine `ordine`, senza sapere quali file sono stati aperti in Tascabile:
/// per l'ultimo utilizzo conta solo l'ultima modifica. Vedi `ordina_con`.
pub fn ordina(voci: &mut [Voce], ordine: Ordine) {
    ordina_con(voci, ordine, |_| None);
}

/// Mette `voci` nell'ordine `ordine`. Le cartelle restano prima, per nome (dalla Z solo con
/// l'ordine per nome girato). I file secondo la chiave; `aperto` dice quando un file è stato
/// aperto l'ultima volta in Tascabile (dai recenti), e per l'ultimo utilizzo conta la data più
/// vicina fra quella e l'ultima modifica: Android non dice in modo affidabile quando un file è
/// stato letto da un'altra app. Un file senza data va in fondo, in tutti e due i versi.
pub fn ordina_con(voci: &mut [Voce], ordine: Ordine, aperto: impl Fn(&Path) -> Option<SystemTime>) {
    let per_nome = |a: &Voce, b: &Voce| confronta_nomi(&a.nome, &b.nome, !a.cartella);
    let verso = |o: Ordering| if ordine.inverso { o.reverse() } else { o };
    let uso = |v: &Voce| v.modificato.max(aperto(&v.percorso));
    voci.sort_by(|a, b| {
        b.cartella.cmp(&a.cartella).then_with(|| match ordine.chiave {
            Chiave::Nome => verso(per_nome(a, b)),
            _ if a.cartella => per_nome(a, b),
            Chiave::Uso => match (uso(a), uso(b)) {
                (Some(x), Some(y)) => verso(y.cmp(&x)),
                (x, y) => y.is_some().cmp(&x.is_some()),
            }
            .then_with(|| per_nome(a, b)),
            Chiave::Misura => verso(b.byte.cmp(&a.byte)).then_with(|| per_nome(a, b)),
            Chiave::Genere => verso(a.genere().posto().cmp(&b.genere().posto()).then_with(|| naturale(dividi(&a.nome).1, dividi(&b.nome).1)))
                .then_with(|| per_nome(a, b)),
        })
    });
}

/// Che cosa c'è in `cartella`: prima le cartelle, poi i file, in ordine di nome senza maiuscole
/// né accenti e coi numeri per valore (`confronta_nomi`). Niente nascosti (il nome comincia col
/// punto) e niente collegamenti rotti. Un errore nel leggere la cartella, anche a metà, torna a
/// chi chiama: mai un elenco a metà. Legge il disco: va chiamata quando si entra in una
/// cartella, non a ogni frame.
pub fn elenca(cartella: &Path) -> io::Result<Vec<Voce>> {
    raccogli(fs::read_dir(cartella)?.map(|voce| voce.map(|v| (v.file_name(), v.path()))))
}

/// Le voci che `elenca_tutto` guarda al più: una radice con centinaia di migliaia di foto non
/// deve girare per minuti.
const VOCI_VISTE: usize = 200_000;

/// Tutti i file di `cartella` e delle sue sottocartelle che passano `tiene` (fino a sei livelli,
/// senza le nascoste), i più recenti prima, al più `massimo`: la vista «Tutti i file» di una
/// cartella e la sua ricerca. Il tetto conta solo quelli che passano e tiene i più recenti, non i
/// primi trovati: in WhatsApp le foto riempivano il tetto prima dei documenti (revisione del
/// 3/11). Una sottocartella che non si legge si salta. I collegamenti a cartelle non si seguono:
/// un giro tornerebbe su se stesso. Legge il disco a lungo: va chiamata su un thread.
pub fn elenca_tutto(cartella: &Path, massimo: usize, tiene: impl Fn(&Voce) -> bool) -> Vec<Voce> {
    let ordine = |a: &Voce, b: &Voce| b.modificato.cmp(&a.modificato).then_with(|| confronta_nomi(&a.nome, &b.nome, true));
    let mut file = Vec::new();
    let mut viste = 0usize;
    let mut da_vedere = vec![(cartella.to_path_buf(), 0usize)];
    'giro: while let Some((c, livello)) = da_vedere.pop() {
        let Ok(voci) = elenca(&c) else { continue };
        for v in voci {
            viste += 1;
            if viste > VOCI_VISTE {
                break 'giro;
            }
            if v.cartella {
                let collegamento = fs::symlink_metadata(&v.percorso).is_ok_and(|m| m.file_type().is_symlink());
                if livello < 6 && !collegamento {
                    da_vedere.push((v.percorso, livello + 1));
                }
            } else if tiene(&v) {
                file.push(v);
                // I più recenti: ogni tanto si ordina e si taglia, così la memoria resta poca.
                if file.len() >= 2 * massimo.max(1) {
                    file.sort_by(ordine);
                    file.truncate(massimo);
                }
            }
        }
    }
    file.sort_by(ordine);
    file.truncate(massimo);
    file
}

/// Il lavoro di `elenca` su quello che dà `read_dir`: nome e percorso di ogni voce, oppure un
/// errore della lettura. Sta a parte perché in una prova quell'errore non si ottiene da un disco
/// vero.
fn raccogli(lette: impl IntoIterator<Item = io::Result<(OsString, PathBuf)>>) -> io::Result<Vec<Voce>> {
    let mut voci = Vec::new();
    for voce in lette {
        // L'errore della lettura è della cartella, non di una voce: dopo, read_dir non dà più
        // niente, e un elenco a metà sembrerebbe intero.
        let (nome, percorso) = voce?;
        let nome = nome.to_string_lossy().into_owned();
        if nome.starts_with('.') {
            continue;
        }
        // Un collegamento rotto, o una voce di cui non si leggono le informazioni, non si apre e
        // non si visita.
        let Ok(info) = fs::metadata(&percorso) else { continue };
        let cartella = info.is_dir();
        voci.push(Voce {
            tipo: if cartella { Tipo::Altro } else { tipo_da_nome(&nome) },
            modificato: info.modified().ok(),
            byte: if cartella { 0 } else { info.len() },
            nome,
            percorso,
            cartella,
        });
    }
    voci.sort_by(|a, b| b.cartella.cmp(&a.cartella).then_with(|| confronta_nomi(&a.nome, &b.nome, !a.cartella)));
    Ok(voci)
}

/// L'ordine dei nomi nel navigatore: senza maiuscole né accenti, con i numeri per valore
/// («Verbale (2)» prima di «Verbale (10)») e, per i file, prima il nome e poi l'estensione
/// («Verbale.docx» prima di «Verbale (2).docx»). A parità, i caratteri così come sono, così due
/// nomi diversi non sono mai pari e l'ordine è sempre lo stesso.
fn confronta_nomi(a: &str, b: &str, file: bool) -> Ordering {
    let (base_a, estensione_a) = if file { dividi(a) } else { (a, "") };
    let (base_b, estensione_b) = if file { dividi(b) } else { (b, "") };
    naturale(base_a, base_b).then_with(|| naturale(estensione_a, estensione_b)).then_with(|| a.cmp(b))
}

/// Nome ed estensione: «.docx» e «Verbale» non hanno estensione.
fn dividi(nome: &str) -> (&str, &str) {
    match nome.rsplit_once('.') {
        Some((base, estensione)) if !base.is_empty() => (base, estensione),
        _ => (nome, ""),
    }
}

/// Confronto senza maiuscole né accenti, con le cifre di seguito lette come un solo numero.
fn naturale(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (piegati(a), piegati(b));
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let (n, m) = (numero(&mut x), numero(&mut y));
                // Senza zeri davanti, più cifre vuol dire numero più grande; a pari cifre conta
                // l'ordine delle cifre. Va bene anche per numeri più lunghi di un u64.
                let o = n.len().cmp(&m.len()).then_with(|| n.cmp(&m));
                if o.is_ne() {
                    return o;
                }
            }
            (Some(c), Some(d)) if c != d => return c.cmp(&d),
            _ => {
                x.next();
                y.next();
            }
        }
    }
}

/// I caratteri di `testo` in minuscolo e senza accenti.
fn piegati(testo: &str) -> Peekable<impl Iterator<Item = char> + '_> {
    testo.chars().flat_map(char::to_lowercase).map(senza_accento).peekable()
}

/// Le cifre che seguono, senza gli zeri davanti.
fn numero(cifre: &mut Peekable<impl Iterator<Item = char>>) -> String {
    let mut n = String::new();
    while let Some(c) = cifre.next_if(char::is_ascii_digit) {
        if !(n.is_empty() && c == '0') {
            n.push(c);
        }
    }
    n
}

/// La lettera senza accento, per le lettere minuscole dell'italiano e delle lingue vicine.
fn senza_accento(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        _ => c,
    }
}

/// Il nome contiene tutte le parole di `cercato`, in qualunque ordine, senza guardare maiuscole e
/// accenti (come l'ordine dei nomi). Senza parole, ogni nome va bene.
pub fn nome_contiene(nome: &str, cercato: &str) -> bool {
    let nome: String = piegati(nome).collect();
    cercato.split_whitespace().all(|parola| nome.contains(&piegati(parola).collect::<String>()))
}

/// Una cartella da raggiungere con un tocco dalla Home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scorciatoia {
    /// Il nome da mostrare, in italiano.
    pub nome: String,
    pub percorso: PathBuf,
}

/// Le scorciatoie che esistono sotto `radice` (la memoria condivisa del telefono), in
/// quest'ordine: Download, Documents, Documents/Tascabile, allegati di WhatsApp, Telegram.
/// Legge il disco: va chiamata quando si apre la Home, non a ogni frame.
pub fn scorciatoie(radice: &Path) -> Vec<Scorciatoia> {
    // La cartella di WhatsApp senza le sue due dentro, solo se il WhatsApp del telefono non le ha.
    let divisa = radice.join(WHATSAPP).join("Private").is_dir();
    SCORCIATOIE
        .iter()
        .filter(|(nome, _)| !(divisa && *nome == "WhatsApp"))
        .map(|(nome, dove)| Scorciatoia { nome: (*nome).to_owned(), percorso: radice.join(dove) })
        .filter(|s| s.percorso.is_dir())
        .collect()
}

/// I documenti di WhatsApp, in Android/media da quando c'è la memoria a compartimenti.
const WHATSAPP: &str = "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Documents";

/// Nome da mostrare e percorso dalla radice. Sul telefono le cartelle comuni hanno il nome
/// inglese (`Environment.DIRECTORY_DOCUMENTS` è «Documents», `DIRECTORY_DOWNLOADS` «Download»),
/// e l'app le chiama così: è il nome che mostra qualsiasi gestore di file. Un tempo diceva
/// «Documenti», e chi cercava i suoi file con un altro gestore cercava una cartella che non c'è
/// (segnalazione dell'autore del 10/11).
/// WhatsApp oggi tiene i documenti ricevuti in «Private» e quelli mandati in «Sent», e nella
/// cartella sopra niente: la Home diceva «WhatsApp · Nessun file» (segnalazione dell'autore del 3/11).
const SCORCIATOIE: &[(&str, &str)] = &[
    ("Download", "Download"),
    ("Documents", "Documents"),
    ("Documents/Tascabile", "Documents/Tascabile"),
    ("WhatsApp ricevuti", "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Documents/Private"),
    ("WhatsApp mandati", "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Documents/Sent"),
    ("WhatsApp", WHATSAPP),
    ("Telegram", "Download/Telegram"),
];

/// La cartella delle scorciatoie (il nome da mostrare) dove c'è un file che si chiama `nome`, il
/// più recente se sono più d'uno: per dirlo quando un documento arrivato con «Apri con» non si
/// apre più. Solo da dire, mai da aprire: lo stesso nome può essere un altro documento, il
/// referto di un altro paziente (revisione del 3/11, M3). E nemmeno un file coi byte uguali è
/// per questo «lo stesso file» da cui aprire e su cui salvare: un'altra app può averlo messo lì
/// apposta (audit del 27/11, C3; fino alla 0.10.2 lo cercava `lo_stesso_file`).
pub fn cartella_dell_omonimo(radice: &Path, nome: &str) -> Option<&'static str> {
    if nome.is_empty() || Path::new(nome).file_name().is_none_or(|f| f != nome) {
        return None;
    }
    SCORCIATOIE
        .iter()
        .filter_map(|(etichetta, dove)| {
            fs::metadata(radice.join(dove).join(nome)).ok().filter(|m| m.is_file()).map(|m| (m.modified().ok(), *etichetta))
        })
        .max_by_key(|(quando, _)| *quando)
        .map(|(_, etichetta)| etichetta)
}

/// Dove vanno i documenti nuovi e le copie: «Documents/Tascabile» nella memoria condivisa del
/// telefono. Non la crea: la crea chi ci salva per primo.
pub fn cartella_tascabile(radice: &Path) -> PathBuf {
    radice.join("Documents").join("Tascabile")
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::prova::cartella_di_prova;

    fn nomi(voci: &[Voce]) -> Vec<&str> {
        voci.iter().map(|v| v.nome.as_str()).collect()
    }

    /// Crea dei file da un byte nella cartella.
    fn file(cartella: &Path, nomi: &[&str]) {
        for nome in nomi {
            fs::write(cartella.join(nome), b"x").unwrap();
        }
    }

    #[test]
    fn cartelle_prima_poi_file_senza_maiuscole() {
        let d = cartella_di_prova("elenca-ordine");
        fs::create_dir(d.join("zeta")).unwrap();
        fs::create_dir(d.join("Alfa")).unwrap();
        file(&d, &["beta.docx", "Bravo.pdf", "alfa.txt"]);
        assert_eq!(nomi(&elenca(&d).unwrap()), ["Alfa", "zeta", "alfa.txt", "beta.docx", "Bravo.pdf"]);
    }

    /// L'ordine dei file nel navigatore (richieste dell'autore del 10/11 e del 13/12): le cartelle
    /// restano prima, per nome; i file dall'usato più di recente, e a parità per nome; oppure per
    /// nome. Un file senza data va in fondo. L'ordine si scrive e si rilegge.
    #[test]
    fn i_file_si_ordinano_per_ultimo_utilizzo_o_per_nome_con_le_cartelle_prima() {
        use std::time::Duration;
        let d = cartella_di_prova("ordina");
        fs::create_dir(d.join("zeta")).unwrap();
        fs::create_dir(d.join("Alfa")).unwrap();
        file(&d, &["beta.docx", "Bravo.pdf", "alfa.txt", "carlo.pdf"]);
        for (nome, secondi) in [("beta.docx", 3_000), ("Bravo.pdf", 1_000), ("alfa.txt", 2_000), ("carlo.pdf", 2_000)] {
            fs::File::options().write(true).open(d.join(nome)).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secondi)).unwrap();
        }
        let mut voci = elenca(&d).unwrap();
        assert_eq!(Ordine::default(), Ordine::per(Chiave::Uso));
        ordina(&mut voci, Ordine::default());
        assert_eq!(nomi(&voci), ["Alfa", "zeta", "beta.docx", "alfa.txt", "carlo.pdf", "Bravo.pdf"]);
        ordina(&mut voci, Ordine::per(Chiave::Nome));
        assert_eq!(nomi(&voci), ["Alfa", "zeta", "alfa.txt", "beta.docx", "Bravo.pdf", "carlo.pdf"]);
        voci[2].modificato = None;
        ordina(&mut voci, Ordine::default());
        assert_eq!(nomi(&voci), ["Alfa", "zeta", "beta.docx", "carlo.pdf", "Bravo.pdf", "alfa.txt"]);
        // Al contrario: dal meno recente; il file senza data resta in fondo, le cartelle in testa.
        ordina(&mut voci, Ordine { chiave: Chiave::Uso, inverso: true });
        assert_eq!(nomi(&voci), ["Alfa", "zeta", "Bravo.pdf", "carlo.pdf", "beta.docx", "alfa.txt"]);
        // Per nome dalla Z: anche le cartelle.
        ordina(&mut voci, Ordine { chiave: Chiave::Nome, inverso: true });
        assert_eq!(nomi(&voci), ["zeta", "Alfa", "carlo.pdf", "Bravo.pdf", "beta.docx", "alfa.txt"]);
    }

    /// «Ultimo utilizzo» (richiesta dell'autore del 13/12): un file aperto in Tascabile dopo la
    /// sua ultima modifica sale in cima; un'apertura più vecchia della modifica non conta.
    #[test]
    fn l_ultimo_utilizzo_conta_anche_le_aperture_in_tascabile() {
        use std::time::Duration;
        let d = cartella_di_prova("ordina-uso");
        file(&d, &["vecchio.pdf", "medio.docx", "nuovo.xlsx"]);
        let alle = |secondi: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(secondi);
        for (nome, secondi) in [("vecchio.pdf", 1_000), ("medio.docx", 2_000), ("nuovo.xlsx", 3_000)] {
            fs::File::options().write(true).open(d.join(nome)).unwrap().set_modified(alle(secondi)).unwrap();
        }
        let mut voci = elenca(&d).unwrap();
        let (vecchio, medio) = (d.join("vecchio.pdf"), d.join("medio.docx"));
        let aperto = |p: &Path| {
            if p == vecchio {
                Some(alle(5_000))
            } else if p == medio {
                Some(alle(500))
            } else {
                None
            }
        };
        ordina_con(&mut voci, Ordine::default(), aperto);
        assert_eq!(nomi(&voci), ["vecchio.pdf", "nuovo.xlsx", "medio.docx"]);
        ordina(&mut voci, Ordine::default());
        assert_eq!(nomi(&voci), ["nuovo.xlsx", "medio.docx", "vecchio.pdf"]);
    }

    /// Per dimensione (dal più grande) e per genere (richiesta dell'autore del 13/12), nei due versi.
    #[test]
    fn i_file_si_ordinano_per_misura_e_per_genere() {
        let d = cartella_di_prova("ordina-misura");
        fs::create_dir(d.join("Cartella")).unwrap();
        for (nome, byte) in [("b.pdf", 30), ("a.pdf", 30), ("foto.jpg", 500), ("nota.txt", 5), ("canzone.mp3", 80), ("film.mp4", 900), ("boh.xyz", 1)]
        {
            fs::write(d.join(nome), vec![b'x'; byte]).unwrap();
        }
        let mut voci = elenca(&d).unwrap();
        ordina(&mut voci, Ordine::per(Chiave::Misura));
        assert_eq!(nomi(&voci), ["Cartella", "film.mp4", "foto.jpg", "canzone.mp3", "a.pdf", "b.pdf", "nota.txt", "boh.xyz"]);
        ordina(&mut voci, Ordine { chiave: Chiave::Misura, inverso: true });
        assert_eq!(nomi(&voci), ["Cartella", "boh.xyz", "nota.txt", "a.pdf", "b.pdf", "canzone.mp3", "foto.jpg", "film.mp4"]);
        ordina(&mut voci, Ordine::per(Chiave::Genere));
        assert_eq!(nomi(&voci), ["Cartella", "nota.txt", "a.pdf", "b.pdf", "foto.jpg", "film.mp4", "canzone.mp3", "boh.xyz"]);
        ordina(&mut voci, Ordine { chiave: Chiave::Genere, inverso: true });
        assert_eq!(nomi(&voci), ["Cartella", "boh.xyz", "canzone.mp3", "film.mp4", "foto.jpg", "a.pdf", "b.pdf", "nota.txt"]);
    }

    /// L'ordine si scrive e si rilegge; «modifica», scritto fino alla 0.11.0, è l'ultimo utilizzo.
    #[test]
    fn l_ordine_si_scrive_e_si_rilegge() {
        for chiave in [Chiave::Uso, Chiave::Nome, Chiave::Misura, Chiave::Genere] {
            for inverso in [false, true] {
                let o = Ordine { chiave, inverso };
                assert_eq!(Ordine::da_testo(&o.testo()), o);
            }
        }
        assert_eq!(Ordine::da_testo(" modifica\n"), Ordine::default());
        assert_eq!(Ordine::da_testo("boh"), Ordine::default());
        assert_eq!(Ordine::da_testo(""), Ordine::default());
        assert_eq!(Ordine::da_testo("nome\n"), Ordine::per(Chiave::Nome));
        assert_eq!(Ordine::da_testo("misura inverso"), Ordine { chiave: Chiave::Misura, inverso: true });
    }

    #[test]
    fn niente_nascosti() {
        let d = cartella_di_prova("elenca-nascosti");
        fs::create_dir(d.join(".thumbnails")).unwrap();
        file(&d, &[".nomedia", ".trashed-1729700000-Verbale.docx", "Verbale.docx"]);
        assert_eq!(nomi(&elenca(&d).unwrap()), ["Verbale.docx"]);
    }

    #[test]
    fn voce_con_tipo_misura_e_data() {
        let d = cartella_di_prova("elenca-voce");
        // Una cartella col nome di un documento resta una cartella.
        fs::create_dir(d.join("Lettere.docx")).unwrap();
        fs::write(d.join("Verbale.docx"), vec![0u8; 1234]).unwrap();
        let voci = elenca(&d).unwrap();
        let cartella = &voci[0];
        assert_eq!((cartella.nome.as_str(), cartella.cartella, cartella.tipo, cartella.byte), ("Lettere.docx", true, Tipo::Altro, 0));
        assert_eq!(cartella.percorso, d.join("Lettere.docx"));
        assert!(cartella.modificato.is_some());
        let documento = &voci[1];
        assert_eq!((documento.nome.as_str(), documento.cartella, documento.tipo, documento.byte), ("Verbale.docx", false, Tipo::Documento, 1234));
        assert_eq!(documento.percorso, d.join("Verbale.docx"));
        assert_eq!(documento.modificato, fs::metadata(d.join("Verbale.docx")).unwrap().modified().ok());
        assert_eq!(voci.len(), 2);
    }

    #[test]
    fn numeri_in_ordine_di_valore() {
        let d = cartella_di_prova("elenca-numeri");
        file(&d, &["Verbale (10).docx", "Verbale (2).docx", "Verbale.docx", "Verbale (3).pdf", "Capitolo 10.docx", "capitolo 9.docx"]);
        assert_eq!(
            nomi(&elenca(&d).unwrap()),
            ["capitolo 9.docx", "Capitolo 10.docx", "Verbale.docx", "Verbale (2).docx", "Verbale (3).pdf", "Verbale (10).docx"]
        );
    }

    #[test]
    fn lettere_accentate_insieme_a_quelle_senza() {
        let d = cartella_di_prova("elenca-accenti");
        file(&d, &["Zucca.docx", "Èlite.docx", "Esame.docx", "Cittadino.docx", "Città.docx", "Ciao.docx"]);
        assert_eq!(nomi(&elenca(&d).unwrap()), ["Ciao.docx", "Città.docx", "Cittadino.docx", "Èlite.docx", "Esame.docx", "Zucca.docx"]);
    }

    #[test]
    fn stesso_nome_stessa_estensione_prima() {
        let d = cartella_di_prova("elenca-estensioni");
        file(&d, &["Verbale.pdf", "Verbale.docx", "Verbale 2026.docx"]);
        assert_eq!(nomi(&elenca(&d).unwrap()), ["Verbale.docx", "Verbale.pdf", "Verbale 2026.docx"]);
    }

    /// I nomi in ordine, come li mette `confronta_nomi` (tutti file, o tutte cartelle).
    fn in_ordine<'a>(nomi: &[&'a str], file: bool) -> Vec<&'a str> {
        let mut v = nomi.to_vec();
        v.sort_by(|a, b| confronta_nomi(a, b, file));
        v
    }

    #[test]
    fn zeri_davanti_e_numeri_lunghissimi() {
        assert_eq!(
            in_ordine(&["Capitolo 8.docx", "Capitolo 7.docx", "Capitolo 007.docx"], true),
            ["Capitolo 007.docx", "Capitolo 7.docx", "Capitolo 8.docx"]
        );
        assert_eq!(
            in_ordine(&["Foto 123456789012345678901234567890.jpg", "Foto 99.jpg"], true),
            ["Foto 99.jpg", "Foto 123456789012345678901234567890.jpg"]
        );
        assert_eq!(in_ordine(&["0.txt", "00.txt", "1.txt"], true), ["0.txt", "00.txt", "1.txt"]);
    }

    #[test]
    fn nomi_diversi_mai_pari() {
        assert_eq!(confronta_nomi("verbale.docx", "Verbale.docx", true), Ordering::Greater);
        assert_eq!(confronta_nomi("Città", "Citta", false), Ordering::Greater);
        assert_eq!(confronta_nomi("Verbale.docx", "Verbale.docx", true), Ordering::Equal);
    }

    #[test]
    fn le_cartelle_non_hanno_estensione() {
        // Per una cartella il punto è un carattere come gli altri.
        assert_eq!(in_ordine(&["Rel.10", "Rel 2", "Rel.9"], false), ["Rel 2", "Rel.9", "Rel.10"]);
    }

    #[cfg(unix)]
    #[test]
    fn collegamenti_seguiti_e_rotti_saltati() {
        let d = cartella_di_prova("elenca-collegamenti");
        fs::create_dir(d.join("vera")).unwrap();
        std::os::unix::fs::symlink(d.join("vera"), d.join("verso la vera")).unwrap();
        std::os::unix::fs::symlink(d.join("manca.docx"), d.join("rotto.docx")).unwrap();
        let voci = elenca(&d).unwrap();
        assert_eq!(nomi(&voci), ["vera", "verso la vera"]);
        assert!(voci[1].cartella);
    }

    #[test]
    fn cartella_che_non_c_e_o_che_e_un_file() {
        let d = cartella_di_prova("elenca-errori");
        assert_eq!(elenca(&d.join("manca")).unwrap_err().kind(), io::ErrorKind::NotFound);
        file(&d, &["Verbale.docx"]);
        assert!(elenca(&d.join("Verbale.docx")).is_err());
    }

    #[test]
    fn errore_di_lettura_a_meta_elenco() {
        // Su Linux e su Android, dopo un errore read_dir non dà più niente: saltarlo darebbe un
        // elenco a metà che sembra intero. Qui la memoria condivisa, che sul telefono passa da
        // FUSE, smette di rispondere dopo la prima voce.
        let d = cartella_di_prova("elenca-errore-a-meta");
        file(&d, &["Verbale 01.docx", "Verbale 02.docx"]);
        let lette = [Ok((OsString::from("Verbale 01.docx"), d.join("Verbale 01.docx"))), Err(io::Error::from(io::ErrorKind::NotConnected))];
        assert_eq!(raccogli(lette).unwrap_err().kind(), io::ErrorKind::NotConnected);
    }

    #[test]
    fn scorciatoie_solo_quelle_che_ci_sono() {
        let r = cartella_di_prova("scorciatoie");
        let whatsapp = "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Documents";
        for c in ["Download", "Documents/Tascabile", whatsapp] {
            fs::create_dir_all(r.join(c)).unwrap();
        }
        let scorciatoia = |nome: &str, dove: &str| Scorciatoia { nome: nome.into(), percorso: r.join(dove) };
        assert_eq!(
            scorciatoie(&r),
            [
                scorciatoia("Download", "Download"),
                scorciatoia("Documents", "Documents"),
                scorciatoia("Documents/Tascabile", "Documents/Tascabile"),
                scorciatoia("WhatsApp", whatsapp),
            ]
        );
        assert_eq!(scorciatoie(&r)[2].percorso, cartella_tascabile(&r));
        fs::create_dir(r.join("Download/Telegram")).unwrap();
        assert_eq!(scorciatoie(&r).last(), Some(&scorciatoia("Telegram", "Download/Telegram")));
        assert_eq!(scorciatoie(&r).len(), 5);
        // Il WhatsApp di oggi: i ricevuti in Private e i mandati in Sent, sopra niente. Le sue
        // due cartelle al posto di quella sopra, che diceva «Nessun file».
        fs::create_dir(r.join(whatsapp).join("Private")).unwrap();
        fs::create_dir(r.join(whatsapp).join("Sent")).unwrap();
        let nomi: Vec<String> = scorciatoie(&r).into_iter().map(|s| s.nome).collect();
        assert_eq!(nomi, ["Download", "Documents", "Documents/Tascabile", "WhatsApp ricevuti", "WhatsApp mandati", "Telegram"]);
        assert_eq!(scorciatoie(&r)[3].percorso, r.join(whatsapp).join("Private"));
    }

    #[test]
    fn tutti_i_file_anche_delle_sottocartelle() {
        let d = cartella_di_prova("elenca-tutto");
        fs::create_dir_all(d.join("Lavoro/Turni")).unwrap();
        fs::create_dir_all(d.join(".nascosta")).unwrap();
        file(&d, &["Verbale.docx"]);
        file(&d.join("Lavoro"), &["Relazione.pdf"]);
        file(&d.join("Lavoro/Turni"), &["Novembre.xlsx"]);
        file(&d.join(".nascosta"), &["Segreto.pdf"]);
        let tutti = |_: &Voce| true;
        let mut nomi: Vec<String> = elenca_tutto(&d, 100, tutti).into_iter().map(|v| v.nome).collect();
        nomi.sort();
        assert_eq!(nomi, ["Novembre.xlsx", "Relazione.pdf", "Verbale.docx"]);
        assert_eq!(elenca_tutto(&d, 2, tutti).len(), 2);
        assert!(elenca_tutto(&d.join("non c'è"), 10, tutti).is_empty());
        // Il tetto conta solo quelli che passano, e tiene i più recenti: tante foto in una
        // sottocartella non nascondono il documento più nuovo (revisione del 3/11).
        let foto = d.join("Media");
        fs::create_dir_all(&foto).unwrap();
        let immagini: Vec<String> = (0..30).map(|i| format!("IMG_{i}.jpg")).collect();
        file(&foto, &immagini.iter().map(String::as_str).collect::<Vec<_>>());
        let pdf = |v: &Voce| v.tipo == Tipo::Pdf || v.tipo == Tipo::Documento;
        let nomi: Vec<String> = elenca_tutto(&d, 5, pdf).into_iter().map(|v| v.nome).collect();
        assert_eq!(nomi.len(), 2, "{nomi:?}");
        let vecchio = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
        fs::File::options().write(true).open(d.join("Verbale.docx")).unwrap().set_modified(vecchio).unwrap();
        assert_eq!(elenca_tutto(&d, 1, pdf)[0].nome, "Relazione.pdf");
    }

    #[test]
    fn la_cartella_di_un_file_con_lo_stesso_nome_si_dice_e_basta() {
        let r = cartella_di_prova("omonimo");
        let ricevuti = r.join("Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Documents/Private");
        fs::create_dir_all(&ricevuti).unwrap();
        fs::create_dir_all(r.join("Download")).unwrap();
        fs::write(ricevuti.join("Referto.pdf"), b"%PDF-1.7 il referto").unwrap();
        fs::write(r.join("Download/Referto.pdf"), b"%PDF-1.7 un altro").unwrap();
        fs::write(r.join("segreto.pdf"), b"%PDF-1.7 fuori").unwrap();
        // Senza i byte, per nome: solo la cartella, da dire.
        assert!(matches!(cartella_dell_omonimo(&r, "Referto.pdf"), Some("Download" | "WhatsApp ricevuti")));
        assert_eq!(cartella_dell_omonimo(&r, "Mai visto.pdf"), None);
        assert_eq!(cartella_dell_omonimo(&r, "../segreto.pdf"), None);
    }

    #[test]
    fn la_ricerca_trova_le_parole_senza_maiuscole_ne_accenti() {
        let nome = "Relazione del Turno di notte, perché città.docx";
        for cercato in ["turno", "RELAZIONE", "  notte ", "perche", "CITTA", "turno relazione", "", "   ", ".docx"] {
            assert!(nome_contiene(nome, cercato), "{cercato:?}");
        }
        for cercato in ["mattino", "turno mattino", "relazioni"] {
            assert!(!nome_contiene(nome, cercato), "{cercato:?}");
        }
        // Le cifre sono cifre: «Verbale 12» non è «Verbale 1».
        assert!(nome_contiene("Verbale 12.docx", "12") && !nome_contiene("Verbale 1.docx", "12"));
    }

    #[test]
    fn scorciatoie_senza_cartelle() {
        let r = cartella_di_prova("scorciatoie-vuote");
        assert!(scorciatoie(&r).is_empty());
        assert!(scorciatoie(&r.join("manca")).is_empty());
        // Un file al posto della cartella non è una scorciatoia.
        fs::write(r.join("Download"), b"x").unwrap();
        assert!(scorciatoie(&r).is_empty());
    }

    #[test]
    fn tascabile_sta_in_documents() {
        // Sul telefono le cartelle comuni hanno il nome inglese.
        assert_eq!(cartella_tascabile(Path::new("/storage/emulated/0")), Path::new("/storage/emulated/0/Documents/Tascabile"));
    }
}
