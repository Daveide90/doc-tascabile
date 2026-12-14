//! La Guida rapida (tappa I, I8): che cosa fa l'app, le cose da sapere per Word, PDF e Slide, dove
//! vanno i file, i limiti di questa versione e che cosa fare se qualcosa non va. Testi fissi, in
//! un foglio che sale dalle Impostazioni.

use eframe::egui::{self, RichText};
use tascabile_touch::tema::{self, Carattere};

/// Il nome della voce nelle Impostazioni e il titolo del foglio.
pub(crate) const GUIDA: &str = "Guida rapida";
/// La riga sotto la voce.
pub(crate) const SOTTO: &str = "Che cosa fa l'app e come si usa, in due minuti";

/// Come è fatta l'app, nella Guida e nelle Impostazioni (0.8.4): una scelta di trasparenza. L'AI
/// Act (art. 50) chiede di dirlo ai sistemi di intelligenza artificiale che parlano con le persone
/// o che generano contenuti, non ai programmi scritti col loro aiuto. Dentro l'app l'intelligenza
/// artificiale c'è solo nel riconoscimento del testo, due reti neurali che girano sul telefono
/// (revisione del 31/10, punto 11).
pub(crate) const SVILUPPO_CON_IA: &str = "Doc Tascabile è stato sviluppato con l'ausilio di intelligenza artificiale (Claude, di \
     Anthropic) e controllato con prove automatiche e sul telefono. Dentro l'app l'intelligenza artificiale c'è in un punto \
     solo: il riconoscimento del testo, fatto da due modelli che girano sul telefono, senza rete. Il testo riconosciuto può \
     avere errori: va riletto.";

/// La parte di «Nascondi i dati personali» (piano del 11/12/2026): che cosa fa, che cosa non fa
/// (l'avviso della sezione 10 dell'analisi), dove stanno i dati tolti e per quanto.
pub(crate) const NASCONDERE: &str = "Nel menu di un documento Word o di un PDF, e nel «Nuovo» della Home con un testo incollato. \
     Sostituisce con segnaposto come [NOME_1] i dati che identificano direttamente una persona: nomi, codice fiscale, tessera \
     sanitaria, numero di cartella, telefono, email, indirizzo, IBAN, data di nascita. I nomi si trovano quando hanno accanto \
     un indizio, come «paziente», «sig.» o «dott.»: gli altri si toccano a mano. Esami, diagnosi, farmaci, date dei \
     ricoveri e reparto restano come sono. Da un documento Word entra il corpo del testo, senza intestazioni, piè di pagina, \
     note e commenti; da un PDF il testo delle pagine, senza le note e i campi dei moduli. Prima di copiare il testo lo si \
     controlla: un tocco su un dato lo lascia com'è, un tocco su una parola la nasconde. Questa funzione non anonimizza il \
     documento: il resto del testo può ancora far riconoscere la persona, e per i dati dei pazienti valgono le regole della \
     tua struttura. I dati tolti restano solo sul telefono, nella memoria privata dell'app, per 7 giorni: servono a rimetterli \
     nella risposta dell'IA con «Rimetti i dati»; poi si cancellano da soli, e «Cancella i dati nascosti» nelle Impostazioni \
     li toglie subito. Il documento di partenza non cambia.";

/// Le parti della guida: il titolo e il testo.
pub(crate) const PARTI: [(&str, &str); 13] = [
    (
        "Che cosa fa",
        "Doc Tascabile apre, scrive e firma i documenti sul telefono: PDF, Word (.docx, e anche .doc, .odt, .rtf, .txt) e \
         presentazioni (.pptx, .ppsx, .potx); legge i fogli di calcolo (.xlsx, .xls, .ods, .csv). I file si aprono dalla Home, dalle cartelle o con «Apri con» da un'altra app, \
         come WhatsApp o la posta. I documenti restano sul telefono: l'app va in rete solo quando crei o controlli un \
         «Timestamp con blockchain», dopo avertelo chiesto, e manda un'impronta del file mescolata con un numero a caso, mai il \
         documento. Come ogni sito, i server vedono l'indirizzo internet del telefono.",
    ),
    (
        "PDF",
        "Si legge scorrendo, col pizzico e col doppio tocco; la lente cerca. In fondo i modi: Compila riempie i moduli e firma \
         col dito, Annota evidenzia, sottolinea, scrive note e disegna, Modifica cambia i testi, aggiunge testo e immagini e \
         oscura per sempre quello che non si deve leggere: in Oscura il rettangolo si disegna con un dito (con due la \
         pagina si ingrandisce), poi si sposta, si tira dai due pallini blu o si toglie, e con Applica quello che c'è sotto se ne \
         va dal file. In una scansione riconosciuta, Modifica corregge anche il testo \
         (un nome, una data): le parole cambiate si ridisegnano nella foto, nel carattere più simile a quello stampato, \
         e la scritta di prima esce dal file. Strumenti ha il resto: le pagine (ordine, rotazione, unione, \
         divisione), la password, i numeri di pagina, la filigrana, Riconosci testo (il testo delle scansioni), Esporta in \
         Word e Scansiona, che fa un PDF dalle foto dei fogli, fatte lì o scelte dalla galleria (anche più d'una): per ogni \
         foto si sistemano i bordi del foglio, trascinando i quattro angoli (e i punti in mezzo ai lati, per un foglio \
         piegato), con Aspetto si sceglie come viene la pagina (Documento, Grigi, Bianco e nero, Originale) e la Gomma \
         sbianca col dito macchie e ombre. Nel menu i salvataggi sono tre: Salva, Salva una copia (un altro file, che si \
         può ancora modificare) e, in rosso, Copia definitiva: una copia da mandare dove moduli, note e firme diventano \
         parte della pagina e non si modificano più; il tuo PDF resta com'è. La firma col dito ha tre tratti, stilografica, \
         penna e pennarello, nero o blu. Stampa (la stampante in alto, o nel menu) apre la stampa del telefono. Ritaglia e \
         ingrandisci (nel menu e in Strumenti) fa di un riquadro della pagina, per esempio un'etichetta, un PDF nuovo grande \
         quanto un foglio A4, A3, A5 o 10×15 cm.",
    ),
    (
        "Word",
        "Tocca il testo e scrivi con la tastiera del telefono. Nella barra sopra la tastiera «Aa» cambia lo stile (Titolo 1, \
         2, 3) e il formato, poi grassetto, corsivo, sottolineato ed elenchi; «+» inserisce una tabella, un'immagine, la data, \
         un salto pagina. Nel menu (i tre puntini) Salva, Salva una copia, Esporta in PDF, Condividi, Trova, la pagina coi \
         numeri e le revisioni. «Nuovo» nella Home crea un documento vuoto o da un modello: verbale, relazione, lettera, \
         lezione.",
    ),
    (
        "Slide",
        "Le slide si leggono una sotto l'altra, con le miniature e le note. Presenta va a tutto schermo: un tocco a destra o \
         il volume giù va avanti, a sinistra o il volume su torna indietro; un tocco in fondo apre la barra con la penna, lo \
         schermo nero, le note e la griglia delle slide. Con un cavo HDMI o col Miracast del telefono le slide vanno sul \
         televisore o sul proiettore, e le note restano sul telefono. Nel menu Presenta dall'inizio, Condividi e il PDF delle \
         slide, anche con le note.",
    ),
    (
        "Fogli di calcolo",
        "I fogli di Excel (.xlsx, .xls), di LibreOffice (.ods) e i .csv si leggono, per ora senza modificarli: col dito si \
         scorre, col pizzico si ingrandisce, in fondo le schede dei fogli. Le righe e le colonne bloccate nel file restano \
         ferme. Un tocco su una cella mostra il suo contenuto intero e la formula. Date e numeri si leggono all'italiana; i \
         valori sono quelli salvati da Excel, senza ricalcolo. I file protetti da password non si aprono ancora.",
    ),
    (
        "Il timestamp con blockchain",
        "Nel menu di un documento salvato, «Timestamp con blockchain» crea una prova pubblica e gratuita che il file esisteva in \
         quel momento, così com'è: il timestamp si salva accanto al file, col suo nome e «.ots». Dopo qualche ora «Controlla il \
         timestamp», dallo stesso menu, lo conferma e dice da quando il file esiste. Per crearlo e controllarlo l'app parla con \
         server pubblici (OpenTimestamps, blockstream.info, mempool.space): ricevono un'impronta, mai il documento. Prima \
         l'app te lo chiede ogni volta; con «Rete per il timestamp» spenta nelle Impostazioni non va mai in rete. Non è una \
         firma e non è la marca temporale con valore legale.",
    ),
    (
        "Sicurezza e privacy",
        "Nelle Impostazioni. Il blocco dell'app chiede l'impronta o il PIN del telefono all'apertura e quando torni dopo 2 \
         minuti fuori dall'app. L'impronta per la firma fa mettere la firma salvata solo dopo l'impronta o il PIN, e poi per 5 \
         minuti non la richiede. La modalità riservata rende nero lo schermo negli screenshot, nelle registrazioni e nelle \
         videochiamate. Accendendo il blocco si accende anche la modalità riservata; la si può spegnere a parte. Blocco e impronta per la firma si spengono solo con l'impronta, e funzionano se nel telefono c'è un \
         blocco dello schermo: PIN, sequenza o impronta.",
    ),
    (crate::pseudonimi::NASCONDI, NASCONDERE),
    (
        "Dove vanno i file",
        "Le copie, i PDF esportati, i file Word fatti dai PDF e le scansioni vanno nella memoria del telefono, nella cartella \
         Documents/Tascabile: è il nome che vedi con qualsiasi gestore di file (Memoria interna, poi Documents, poi \
         Tascabile). Nella Home è la cartella «Tascabile». Un documento che salvi sul suo file resta dov'era. Dopo una copia \
         l'app dice dove l'ha messa e ha «Condividi» per mandarla subito. Se l'app si chiude all'improvviso, alla riapertura \
         il lavoro non salvato si può recuperare.",
    ),
    (
        "File e archivi",
        "La sezione File, in basso accanto a Inizio, mostra le cartelle del telefono. I tre puntini di un file o di una cartella aprono il menu: Apri, Rinomina, Sposta, Copia, Duplica, Comprimi, Condividi, Dettagli, Elimina. Il nome di un documento aperto si cambia anche toccando il titolo in alto. Una pressione lunga comincia la selezione di più file, per spostarli, copiarli, eliminarli, condividerli o comprimerli insieme. La sezione mostra tutti i file, anche foto, video e audio: quelli che Doc Tascabile non apre vanno, con un tocco, a un'altra app del telefono, che li riceve in sola lettura; «Apri con un'altra app» nel menu fa scegliere quale. Accanto alle due viste, sulla stessa riga che scorre col dito, un pulsante sceglie l'ordine (Ultimo utilizzo, Nome, Dimensione, Tipo, e il verso) e uno il tipo di file da mostrare; la freccetta sul bordo dice che la riga continua. Nei campi di testo, come quello di Rinomina, un tocco mette il cursore, e un doppio tocco o una pressione lunga scelgono la parola e aprono Taglia, Copia, Incolla e Tutto. Niente sostituisce mai un file che c'è già: se il nome è preso, il file nuovo prende un numero, come «Verbale (2).docx». Quello che elimini, dalla sezione File, dai recenti della Home o dal menu del documento aperto, va nel Cestino dell'app, in fondo alle cartelle, e ci resta 30 giorni: da lì si ripristina o si elimina per sempre. Prima l'app chiede due volte, e il secondo «Conferma» resta grigio per due secondi. I lavori lunghi mostrano a che punto sono e hanno Annulla: un lavoro annullato o interrotto non lascia file a metà. Un tocco su un archivio (.zip, .tar, .tar.gz, .gz) mostra che cosa c'è dentro; Estrai lo apre in una cartella nuova, senza toccare quello che c'è. Comprimi crea un .zip, senza password. Un archivio che una volta estratto diventerebbe enorme, o che riempirebbe il telefono, non si apre: è fatto apposta per bloccarlo. Gli archivi 7z, rar, xz, bz2 e zst e gli zip cifrati con AES non si aprono ancora.",
    ),
    (
        "I limiti di questa versione",
        "Apri documenti tuoi o di persone che conosci: l'app non è fatta per file sconosciuti presi da internet. Le slide si \
         leggono e si presentano, ma non si modificano; video e audio delle slide non partono e le animazioni vanno a scatti. \
         Il testo delle scansioni si riconosce in italiano, e una pagina già riconosciuta non si riconosce di nuovo: se il \
         foglio è storto, giralo con Ruota prima di Crea PDF. Una correzione usa il carattere più simile fra quelli \
         dell'app (come Calibri, Arial, Times, Cambria): uno raro o la scrittura a mano non vengono uguali; le scansioni \
         salvate come fax, JBIG2 o JPEG 2000 non si correggono. L'app parla italiano, inglese e spagnolo, ma il controllo ortografico conosce solo l'italiano.",
    ),
    (
        "Se qualcosa non va",
        "Nelle Impostazioni, «Condividi la diagnosi» apre la condivisione del telefono: scegli tu a chi mandare il registro \
         degli eventi (tempi, tocchi e conti, mai i testi o i nomi dei file). Da solo non parte niente, e il registro sta solo in \
         memoria: sparisce quando l'app si chiude del tutto.",
    ),
    ("Come è fatta", SVILUPPO_CON_IA),
];

/// Le parti della guida una sotto l'altra, nel foglio che scorre.
pub(crate) fn mostra(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    for (i, (titolo, testo)) in PARTI.iter().enumerate() {
        if i > 0 {
            ui.add_space(16.0);
        }
        ui.label(RichText::new(tascabile_touch::t(titolo)).font(Carattere::Grassetto.font(&ctx, 17.0)).color(tema::inchiostro()));
        ui.add_space(4.0);
        ui.label(RichText::new(tascabile_touch::t(testo)).font(Carattere::Testo.font(&ctx, 15.0)).color(tema::inchiostro()));
    }
    ui.add_space(8.0);
}

#[cfg(test)]
mod test {
    use super::*;

    /// Segnalazione dell'autore del 10/11: «non si capisce bene dove finiscono le cose create o
    /// salvate dall'app, deve essere trovabile se uno usa un file manager di terze parti». La
    /// guida dice la cartella col nome vero, come si arriva lì da un altro gestore di file e
    /// dalla Home, e che un file salvato sul suo file resta dov'era.
    /// Piano del gestore dei file, compito 18: la guida dice le tre cose che non si vedono da
    /// sole. Dove va quello che si elimina, che cosa vuol dire che un lavoro finisce tutto o non
    /// lascia niente, e perché un archivio troppo grande non si apre.
    #[test]
    fn la_guida_dice_come_funzionano_file_e_archivi() {
        let (_, testo) = PARTI.iter().find(|(titolo, _)| *titolo == "File e archivi").expect("manca «File e archivi»");
        for pezzo in
            ["Cestino", "30 giorni", "sostituisce", "«Verbale (2).docx»", "a metà", "Annulla", ".zip", ".tar.gz", "riempirebbe il telefono", "7z"]
        {
            assert!(testo.contains(pezzo), "manca «{pezzo}» in: {testo}");
        }
        // 0.12.0: tutti i file, «Apri con un'altra app», l'ordine e il filtro, il testo che si sceglie.
        for pezzo in [
            "tutti i file",
            "«Apri con un'altra app»",
            "sola lettura",
            "Ultimo utilizzo",
            "Dimensione",
            "tipo di file",
            "Taglia, Copia, Incolla e Tutto",
            // 0.12.1: il titolo che si tocca, la doppia domanda, la riga dei filtri che scorre.
            "toccando il titolo",
            "chiede due volte",
            "grigio per due secondi",
            "stessa riga che scorre",
        ] {
            assert!(testo.contains(pezzo), "manca «{pezzo}» in: {testo}");
        }
        // Tutta la guida ha la sua traduzione: nessuna parte resta in italiano nelle altre lingue.
        for (titolo, testo) in PARTI {
            for scritto in [titolo, testo] {
                assert!(tascabile_touch::lingua::tradotto(scritto), "senza traduzione: {}…", scritto.chars().take(60).collect::<String>());
            }
        }
    }

    #[test]
    fn la_guida_dice_dove_vanno_i_file_col_nome_vero_della_cartella() {
        let (_, testo) = PARTI.iter().find(|(titolo, _)| *titolo == "Dove vanno i file").expect("manca «Dove vanno i file»");
        for pezzo in ["Documents/Tascabile", "memoria del telefono", "gestore di file", "«Tascabile»", "resta dov'era", "«Condividi»"] {
            assert!(testo.contains(pezzo), "manca «{pezzo}» in: {testo}");
        }
    }
}
