# Doc Tascabile

**[English](#english)** · **[Italiano](#italiano)**

The office in your pocket: documents, PDFs, slides and spreadsheets on the phone, offline. · L'ufficio in tasca: documenti, PDF, slide e fogli di calcolo sul telefono, senza rete.

Version 0.12.1 beta · Android 11 or later · not on Google Play: test builds are shared by hand.

<p align="center">
  <a href="https://github.com/Daveide90/doc-tascabile/releases/latest/download/DocTascabile.apk"><img src="docs/pulsante-download.svg" width="340" alt="Download APK · Scarica l'APK"></a>
  <a href="https://paypal.me/DavideParisse"><img src="docs/pulsante-dona.svg" width="340" alt="Donate · Dona"></a>
</p>
<p align="center"><sub><a href="https://github.com/Daveide90/doc-tascabile/releases">All versions, notes and SHA-256 · Tutte le versioni, note e SHA-256</a></sub></p>
<p align="center"><sub>Donations help cover the costs; they don't buy features or support. · Le donazioni aiutano a coprire i costi; non comprano funzioni né assistenza.</sub></p>

<table>
<tr><td align="center" width="25%"><img src="docs/schermate/01_cartelle.png" width="190" alt="Browsing the phone's folders / Le cartelle del telefono"></td><td align="center" width="25%"><img src="docs/schermate/02_editor.png" width="190" alt="Writing a .docx document / Scrittura di un documento .docx"></td><td align="center" width="25%"><img src="docs/schermate/03_formato.png" width="190" alt="Styles, text and paragraphs / Stili, testo e paragrafi"></td><td align="center" width="25%"><img src="docs/schermate/04_ortografia.png" width="190" alt="Italian spell check / Controllo ortografico italiano"></td></tr>
<tr><td align="center"><b>Folders</b> · Cartelle</td><td align="center"><b>Writing</b> · Scrittura</td><td align="center"><b>Format</b> · Formato</td><td align="center"><b>Spelling</b> · Ortografia</td></tr>
<tr><td align="center" width="25%"><img src="docs/schermate/05_modello-verbale.png" width="190" alt="New minutes from a template / Verbale nuovo da modello"></td><td align="center" width="25%"><img src="docs/schermate/06_pdf-organizza.png" width="190" alt="Reordering PDF pages / Riordino delle pagine di un PDF"></td><td align="center" width="25%"><img src="docs/schermate/07_pdf-testo-riconosciuto.png" width="190" alt="Searching recognised text / Ricerca nel testo riconosciuto"></td><td align="center" width="25%"><img src="docs/schermate/08_pdf-annota.png" width="190" alt="Highlighting, underlining and striking out / Evidenziare, sottolineare e barrare"></td></tr>
<tr><td align="center"><b>Templates</b> · Modelli</td><td align="center"><b>PDF pages</b> · Pagine PDF</td><td align="center"><b>Text recognition</b> · Testo riconosciuto</td><td align="center"><b>Annotate</b> · Annota</td></tr>
<tr><td align="center" width="25%"><img src="docs/schermate/09_scansione-bordi.png" width="190" alt="Adjusting the sheet edges / Sistemare i bordi del foglio"></td><td align="center" width="25%"><img src="docs/schermate/10_scansione-aspetto.png" width="190" alt="Choosing the page look / Scelta dell'aspetto della pagina"></td><td align="center" width="25%"><img src="docs/schermate/11_scansione-corretta.png" width="190" alt="Correcting text in a scan / Correzione del testo di una scansione"></td><td align="center" width="25%"><img src="docs/schermate/12_slide.png" width="190" alt="Reading a presentation / Lettura di una presentazione"></td></tr>
<tr><td align="center"><b>Scan edges</b> · Bordi</td><td align="center"><b>Scan look</b> · Aspetto</td><td align="center"><b>Fix a scan</b> · Correggere</td><td align="center"><b>Slides</b> · Slide</td></tr>
<tr><td align="center" width="25%"><img src="docs/schermate/13_foglio-di-calcolo.png" width="190" alt="Read-only spreadsheet / Foglio di calcolo in sola lettura"></td><td align="center" width="25%"><img src="docs/schermate/14_timestamp.png" width="190" alt="OpenTimestamps proof created / Prova OpenTimestamps creata"></td><td align="center" width="25%"><img src="docs/schermate/15_app-bloccata.png" width="190" alt="Locked app, opens with fingerprint or PIN / App bloccata, si apre con impronta o PIN"></td><td align="center" width="25%"><img src="docs/schermate/16_impostazioni.png" width="190" alt="Security and privacy settings / Impostazioni di sicurezza e privacy"></td></tr>
<tr><td align="center"><b>Spreadsheets</b> · Fogli di calcolo</td><td align="center"><b>Timestamp</b> · Timestamp</td><td align="center"><b>App lock</b> · Blocco</td><td align="center"><b>Settings</b> · Impostazioni</td></tr>
</table>

<sub>Screens drawn by the app itself in its tests (`app/tests/schermata.rs`), with made-up documents; the screens are in Italian (the app also speaks English and Spanish) and the latest version may differ in small details. · Schermate disegnate dall'app nei suoi test, con documenti inventati; l'ultima versione può differire in piccoli dettagli.</sub>

---

## English

Doc Tascabile opens, writes and signs documents on an Android phone, with controls placed for the thumb. It is written in Rust on top of open-source document engines, works without an account and without the Internet, and keeps the files on the phone.

### What it does

| Area | What you can do |
|---|---|
| **Text documents** | Open and write .docx files (and open .doc, .odt, .rtf, .txt). Styles, bold, italic, underline, lists, tables, images, date, page break, track changes, page view with numbers, find, Italian spell check. Save, save a copy, export to PDF, share. New documents blank or from a template (minutes, report, letter, lesson). |
| **PDF** | Read with scrolling, pinch and search. Fill in forms, also where there is no field. Sign with the finger (three pen styles, black or blue) or from a photo of a signature on paper. Highlight, underline, notes, freehand drawing. Edit text in place, add text and images, redact permanently. Pages: reorder, rotate, merge, split; password, page numbers, watermark, compression, export to Word. «Copia definitiva» makes a flattened copy to send. Print from the phone, and «Crop and enlarge» turns a box of a page (a small label, for example) into a new PDF as big as an A4, A3, A5 or 10×15 cm sheet, still sharp. |
| **Scans** | Scan sheets with the camera or from the gallery: edges found automatically, adjustable by dragging corners and side points (also for folded sheets), four looks, an eraser for stains and shadows; the page keeps the sheet's real proportions or the paper size you choose. Text recognition on the phone; in a recognised scan a name or a date can be corrected, redrawn in the photo in the closest typeface. |
| **Slides** | Read .pptx, .ppsx, .potx with thumbnails and notes. Present full screen: tap or volume keys to move, pen, black screen, slide grid. With HDMI or Miracast the slides go to the projector and the notes stay on the phone. PDF of the slides, with notes too. |
| **Spreadsheets** | Read .xlsx, .xlsm, .xls, .xlsb, .ods, .csv, .tsv: grid, sheets, frozen rows and columns, zoom. Values are those saved in the file, without recalculation. Read only. |
| **Timestamp** | Optional proof that a saved file existed at a given moment, made with OpenTimestamps and saved next to the file as `.ots`. |
| **Files and archives** | A «Files» section with the phone's folders and every kind of file, sorted by last use, name, size or type and filtered by type; what the app does not read opens in another app, read-only. Open, rename, move, copy, duplicate, compress, share and delete, also several files at once; an open document is renamed by tapping its title. Nothing ever replaces a file that is already there; every deletion asks twice, and the app's own trash keeps deleted files for 30 days. Look inside .zip, .tar, .tar.gz and .gz archives and extract them; create .zip files. |
| **Hide personal data** | Before a text goes to an AI assistant: names, codes, contacts, address and date of birth become placeholders such as [NOME_1], after you have checked them one by one. The removed data stay on the phone for 7 days and can be put back into the assistant's answer. |
| **Languages and theme** | Italian, English and Spanish: the app follows the phone's language (English for any other) or the one chosen in Settings; dates and new-document templates follow it too. Light or dark theme, or the same as the phone; document pages always stay white. |
| **Safety nets** | App lock with fingerprint or PIN, fingerprint before placing the saved signature, private mode that blacks out screenshots and screen sharing, recovery of unsaved work after a crash. |

### Limits

Open your own documents or documents from people you know: the app is not built for unknown files from the Internet. Slides are read and presented but not edited; spreadsheets are read only. Text recognition is tuned for Italian and spell check knows only Italian. Scans saved as fax, JBIG2 or JPEG 2000 cannot be corrected. 7z, rar, xz, bz2 and zst archives and AES-encrypted zips are not opened yet.

«Hide personal data» is not anonymisation: it replaces the data that identify a person directly, names are found only next to an Italian clue word such as «paziente» or «sig.», and the rest of the text can still identify the person. Check the text before sending it; for patient data the rules of your organisation apply.

A signature drawn with the finger is a simple electronic signature, not a qualified one. The OpenTimestamps timestamp is a public proof, not a qualified electronic time stamp under the eIDAS regulation, and it is not a signature. Recognised text can contain errors and must be read again.

### Privacy and permissions

Documents stay on the phone. There is no account, no advertising, no usage statistics. The app goes online only to create or check a timestamp, after asking every time (it can be switched off for good in the settings): the public servers (OpenTimestamps, blockstream.info, mempool.space) receive a fingerprint of the file mixed with a random number, never the document, and like any website they see the phone's Internet address. The diagnostic log holds times and taps, never texts or file names; it lives only in memory and leaves the phone only if you share it yourself.

| Permission | Why |
|---|---|
| Access to all files | To show and open the documents in the phone's folders (Download, Documents, WhatsApp, Telegram). |
| Internet | Only for the timestamp, after asking. |
| Biometrics | For the app lock and the signature. |
| Hide overlay windows | Stops other apps from drawing over Doc Tascabile. |

**Data safety**, with the same items as the label on Google Play. Full text: [privacy policy](PRIVACY.md).

| Item | Doc Tascabile |
|---|---|
| Data collected by the author | None: no account, no server of the author, no statistics, no crash reports |
| Data shared with third parties | None by the app. Only on your request: the timestamp sends a fingerprint of the file (never the document) to public servers; sharing and printing go to the app you choose |
| Data encrypted in transit | Yes: HTTPS only, towards a fixed list of servers |
| Data deletion | Everything is on the phone: uninstalling deletes the app's private data. The trash is a hidden folder among your documents: at each start the app removes what is older than 30 days, and uninstalling does not delete it (empty it first). The maps of hidden data are deleted after 7 days, at the next start |
| Advertising, tracking, third-party analytics | None |
| Code downloaded after installation | None |

### How I approached security

**Secure by design.** Written in Rust, a memory-safe language. Offline by default: the app goes online only for the optional timestamp, after asking each time, and only to a short list of allowed servers. Documents are opened without running anything: Word macros never run, and linked images or templates are never downloaded. No account, no ads, no analytics; the diagnostic log never contains texts or file names and stays in memory.

**Hardened as far as I could.** Limits against zip bombs and gigantic or deeply nested files, documents read away from the screen thread, patched copies of third-party components with known weaknesses, Certificate Transparency on the timestamp connection where Android supports it, app lock and fingerprint before placing a saved signature, a private mode against screenshots, the clipboard cleared after 2 minutes, release builds signed with schemes v2 and v3. Of the 53 defences in the security plan, 38 are in place, 1 in part and 14 planned.

**Tested with automated attacks by AI, in several rounds.** Between 24 October and 3 November 2026 five security reviews by AI agents attacked the app: crafted archives that slip past the checks, files built to freeze or crash the reader, active or remote content, leaks through logs and the network. In the last round every finding had to survive a second agent trying to disprove it, and the components were checked for known vulnerabilities (CVE). The attacks that worked were first reproduced by automated tests that failed, then fixed until the tests passed. The APK was also scanned with MobSF.

**Limits.** Not an independent professional audit. Fuzzing (thousands of random malformed files) is still to do, and the app is meant for your own documents or those of people you know, not unknown files from the Internet. Report weaknesses privately (Security tab › Report a vulnerability).

### Install

Tap **Download APK** at the top of this page on an Android phone (Android 11 or later), open the file and, when Android asks, allow installation from your browser or file manager. The app is not on Google Play yet. The SHA-256 fingerprint of each APK is in the release notes, to check that the file is the original.

### About the author

I am not a professional software developer: I am an enthusiast and I build apps in my spare time. Doc Tascabile was written with the help of AI tools (Claude, by Anthropic), and I played an active role in its architecture, features, project direction, design and technical review. It was checked with automated tests and on real phones, as carefully as I can. Inside the app, artificial intelligence is used in one place only: text recognition, done by two models that run on the phone, without the network. The app is offered free of charge, as is, without any warranty (see the [LICENSE](LICENSE)). If you find a problem, please report it.

### Build

You need Rust (the version written in `rust-toolchain.toml`), the Android SDK with NDK 28.2, Java 21 and `cargo-ndk`.

```bash
cd android
./build.sh            # test APK, debug key
./build.sh rilascio   # release APK, needs the release key (not in the repository)
```

### Licences

Doc Tascabile's own code is released under the [PolyForm Noncommercial License 1.0.0](LICENSE): anyone may read it, use it, change it and share it for noncommercial purposes. Commercial use requires a separate licence from the author, who keeps all other rights, including the name Doc Tascabile. The components it includes keep their own licences, with the licence file next to each of them in the repository:

| Component | Licence |
|---|---|
| WordCraft, PDFCraft and DeckCraft engines ([storytold](https://github.com/storytold)) | Apache 2.0 / MIT |
| PP-OCRv6 text recognition model (PaddlePaddle) | Apache 2.0 |
| Text detection model of [ocrs](https://github.com/robertknight/ocrs) by Robert Knight; ocrs and RTen code | CC BY-SA 4.0; code MIT / Apache 2.0 |
| Italian Hunspell dictionary (LibreItalia), unmodified | GPL 3.0 |
| Material Symbols icons | Apache 2.0 |
| Fonts: Fraunces and Atkinson Hyperlegible Next for the interface; Carlito, Caladea, Inter, Liberation Sans and Serif for slides and spreadsheets | SIL Open Font License |
| The other Rust libraries (481 crates) and the Android libraries (AndroidX, GameActivity, Kotlin) | MIT, Apache 2.0, BSD, ISC, Unicode, Zlib and others |

The full list, with authors, licence texts and NOTICE files, is in the app (Impostazioni › Caratteri, icone e librerie) and in [app/licenze/](app/licenze/); `app/licenze/genera.py` rebuilds the Rust list from `Cargo.lock`.

Microsoft Word, Excel and PowerPoint are trademarks of Microsoft; WhatsApp and Telegram belong to their owners. Doc Tascabile is not affiliated with any of them and names them only to say which files it opens.

### Feedback

Problems and ideas: open an issue on this repository. For security problems use GitHub's private reporting (Security tab › Report a vulnerability), not a public issue. Security policy: [SECURITY.md](SECURITY.md).

---

## Italiano

Doc Tascabile apre, scrive e firma i documenti su un telefono Android, con i comandi a portata di pollice. È scritto in Rust sopra motori di documenti open source, funziona senza account e senza Internet, e tiene i file sul telefono.

### Cosa fa

| Area | Cosa si può fare |
|---|---|
| **Documenti di testo** | Aprire e scrivere file .docx (e aprire .doc, .odt, .rtf, .txt). Stili, grassetto, corsivo, sottolineato, elenchi, tabelle, immagini, data, salto pagina, revisioni, vista pagina coi numeri, trova, controllo ortografico in italiano. Salva, salva una copia, esporta in PDF, condividi. Documenti nuovi vuoti o da un modello (verbale, relazione, lettera, lezione). |
| **PDF** | Leggere scorrendo, col pizzico e con la ricerca. Compilare i moduli, anche dove non c'è un campo. Firmare col dito (tre tratti, nero o blu) o dalla foto di una firma su carta. Evidenziare, sottolineare, note, disegno a mano libera. Modificare il testo sul posto, aggiungere testo e immagini, oscurare per sempre. Pagine: ordine, rotazione, unione, divisione; password, numeri di pagina, filigrana, compressione, esportazione in Word. «Copia definitiva» fa una copia da mandare con tutto fissato nella pagina. Stampa dal telefono, e «Ritaglia e ingrandisci» fa di un riquadro della pagina (per esempio una piccola etichetta) un PDF nuovo grande quanto un foglio A4, A3, A5 o 10×15 cm, sempre nitido. |
| **Scansioni** | Scansionare i fogli con la fotocamera o dalla galleria: bordi trovati da soli, da sistemare trascinando gli angoli e i punti sui lati (anche per i fogli piegati), quattro aspetti, una gomma per macchie e ombre; la pagina tiene le proporzioni vere del foglio o il formato scelto. Riconoscimento del testo sul telefono; in una scansione riconosciuta si corregge un nome o una data, ridisegnati nella foto nel carattere più simile. |
| **Slide** | Leggere .pptx, .ppsx, .potx con miniature e note. Presentare a tutto schermo: tocco o tasti del volume per andare avanti, penna, schermo nero, griglia delle slide. Con HDMI o Miracast le slide vanno sul proiettore e le note restano sul telefono. PDF delle slide, anche con le note. |
| **Fogli di calcolo** | Leggere .xlsx, .xlsm, .xls, .xlsb, .ods, .csv, .tsv: griglia, fogli, righe e colonne bloccate, zoom. I valori sono quelli salvati nel file, senza ricalcolo. Sola lettura. |
| **Timestamp** | Prova facoltativa che un file salvato esisteva in un certo momento, fatta con OpenTimestamps e salvata accanto al file come `.ots`. |
| **File e archivi** | Una sezione «File» con le cartelle del telefono e ogni tipo di file, in ordine di ultimo utilizzo, nome, dimensione o tipo e col filtro per tipo; quello che l'app non legge si apre in un'altra app, in sola lettura. Aprire, rinominare, spostare, copiare, duplicare, comprimere, condividere ed eliminare, anche più file insieme. Niente sostituisce mai un file che c'è già, e il cestino dell'app tiene i file eliminati per 30 giorni. Guardare dentro gli archivi .zip, .tar, .tar.gz e .gz ed estrarli; creare file .zip. |
| **Nascondi i dati personali** | Prima di mandare un testo a un assistente di IA: nomi, codici, contatti, indirizzo e data di nascita diventano segnaposto come [NOME_1], dopo averli controllati uno per uno. I dati tolti restano sul telefono per 7 giorni e si possono rimettere nella risposta dell'assistente. |
| **Lingue e tema** | Italiano, inglese e spagnolo: l'app segue la lingua del telefono (l'inglese per tutte le altre) o quella scelta nelle Impostazioni; anche le date e i modelli dei documenti nuovi. Tema chiaro, scuro o come il telefono; le pagine dei documenti restano sempre bianche. |
| **Reti di sicurezza** | Blocco dell'app con impronta o PIN, impronta prima di mettere la firma salvata, modalità riservata che oscura screenshot e condivisione dello schermo, recupero del lavoro non salvato dopo una chiusura improvvisa. |

### Limiti

Aprire documenti propri o di persone che si conoscono: l'app non è fatta per file sconosciuti presi da Internet. Le slide si leggono e si presentano ma non si modificano; i fogli di calcolo sono in sola lettura. Il riconoscimento del testo è pensato per l'italiano e il controllo ortografico conosce solo l'italiano. Le scansioni salvate come fax, JBIG2 o JPEG 2000 non si correggono. Gli archivi 7z, rar, xz, bz2 e zst e gli zip cifrati con AES non si aprono ancora.

«Nascondi i dati personali» non è un'anonimizzazione: sostituisce i dati che identificano direttamente una persona, i nomi si trovano solo accanto a un indizio come «paziente» o «sig.», e il resto del testo può ancora far riconoscere la persona. Il testo va controllato prima di mandarlo; per i dati dei pazienti valgono le regole della propria struttura.

La firma fatta col dito è una firma elettronica semplice, non qualificata. Il timestamp di OpenTimestamps è una prova pubblica, non una validazione temporale elettronica qualificata secondo il regolamento eIDAS, e non è una firma. Il testo riconosciuto può avere errori e va riletto.

### Privacy e permessi

I documenti restano sul telefono. Niente account, pubblicità o statistiche d'uso. L'app va in rete solo per creare o controllare un timestamp, dopo averlo chiesto ogni volta (si può spegnere del tutto nelle Impostazioni): i server pubblici (OpenTimestamps, blockstream.info, mempool.space) ricevono un'impronta del file mescolata con un numero a caso, mai il documento, e come ogni sito vedono l'indirizzo internet del telefono. Il registro della diagnosi tiene tempi e tocchi, mai testi o nomi di file; sta solo in memoria ed esce dal telefono solo se lo condividi tu.

| Permesso | Perché |
|---|---|
| Accesso a tutti i file | Per mostrare e aprire i documenti nelle cartelle del telefono (Download, Documenti, WhatsApp, Telegram). |
| Internet | Solo per il timestamp, dopo averlo chiesto. |
| Biometria | Per il blocco dell'app e per la firma. |
| Nascondere le finestre sovrapposte | Impedisce ad altre app di disegnare sopra Doc Tascabile. |

**Sicurezza dei dati**, con le stesse voci della scheda di Google Play. Testo completo: [informativa sulla privacy](PRIVACY.md).

| Voce | Doc Tascabile |
|---|---|
| Dati raccolti dall'autore | Nessuno: niente account, server dell'autore, statistiche, rapporti sugli arresti |
| Dati condivisi con terzi | Nessuno da parte dell'app. Solo se lo chiedi tu: il timestamp manda un'impronta del file (mai il documento) a server pubblici; condivisione e stampa vanno all'app che scegli |
| Dati cifrati durante l'invio | Sì: solo HTTPS, verso un elenco fisso di server |
| Cancellazione dei dati | Tutto è sul telefono: disinstallare cancella i dati privati dell'app. Il cestino è una cartella nascosta fra i tuoi documenti: a ogni avvio l'app toglie quello che ha più di 30 giorni, e la disinstallazione non lo cancella (svuotalo prima). Le mappe dei dati nascosti si cancellano dopo 7 giorni, al primo avvio |
| Pubblicità, tracciamento, statistiche di terzi | Nessuno |
| Codice scaricato dopo l'installazione | Nessuno |

### Come ho affrontato la sicurezza

**Sicura fin dal progetto.** Scritta in Rust, un linguaggio che protegge la memoria. Senza rete di base: l'app va in rete solo per il timestamp facoltativo, dopo averlo chiesto ogni volta, e solo verso un breve elenco di server ammessi. I documenti si aprono senza eseguire niente: le macro di Word non partono mai, e immagini o modelli collegati a indirizzi internet non si scaricano mai. Niente account, pubblicità o statistiche; il registro della diagnosi non contiene mai testi o nomi di file e sta solo in memoria.

**Rinforzata finché ho potuto.** Limiti contro le «zip bomb» e i file giganti o annidati all'infinito, documenti letti lontano dal thread dello schermo, copie corrette di componenti di terzi con debolezze note, Certificate Transparency sul collegamento del timestamp dove Android lo permette, blocco dell'app e impronta prima di mettere la firma salvata, modalità riservata contro gli screenshot, appunti svuotati dopo 2 minuti, build di rilascio firmate con gli schemi v2 e v3. Delle 53 difese del piano di sicurezza, 38 sono fatte, 1 in parte e 14 previste.

**Messa alla prova con attacchi automatici di un'IA, in più cicli.** Fra il 24 ottobre e il 3 novembre 2026 cinque revisioni di sicurezza di agenti di intelligenza artificiale hanno attaccato l'app: archivi costruiti per scavalcare i controlli, file fatti per bloccare o far chiudere il lettore, contenuti attivi o remoti, fughe attraverso i log e la rete. Nell'ultimo giro ogni rilievo doveva resistere a un secondo agente che provava a smentirlo, e i componenti sono stati controllati per le vulnerabilità note (CVE). Gli attacchi riusciti sono stati prima riprodotti da prove automatiche che fallivano, poi corretti finché le prove passavano. L'APK è stato anche analizzato con MobSF.

**Limiti.** Non è una revisione professionale indipendente. Il fuzzing (migliaia di file malformati a caso) è ancora da fare, e l'app è pensata per documenti propri o di persone che si conoscono, non per file sconosciuti presi da Internet. Le debolezze si segnalano in privato (scheda Security › Report a vulnerability).

### Installare

Tocca **Download APK** in cima a questa pagina da un telefono Android (Android 11 o successivo), apri il file e, quando Android lo chiede, consenti l'installazione dal browser o dal gestore dei file. L'app non è ancora su Google Play. L'impronta SHA-256 di ogni APK è nelle note della release, per controllare che il file sia l'originale.

### Chi la sviluppa

Non sono un programmatore professionista ma un appassionato, che sviluppa app nel tempo libero. Doc Tascabile è stato scritto con l'aiuto di strumenti di intelligenza artificiale (Claude, di Anthropic), e io ho svolto un ruolo attivo nell'architettura, nelle funzionalità, nella direzione del progetto, nel design e nel controllo tecnico. È stato controllato con prove automatiche e su telefoni veri, con tutta la cura che posso. Dentro l'app l'intelligenza artificiale c'è in un punto solo: il riconoscimento del testo, fatto da due modelli che girano sul telefono, senza rete. L'app è offerta gratis, così com'è, senza garanzie di alcun tipo (vedi la [LICENSE](LICENSE)). Se trovi un problema, segnalalo.

### Compilare

Servono Rust (la versione scritta in `rust-toolchain.toml`), l'SDK Android con l'NDK 28.2, Java 21 e `cargo-ndk`.

```bash
cd android
./build.sh            # APK di prova, chiave di debug
./build.sh rilascio   # APK di rilascio, serve la chiave vera (non sta nel repository)
```

### Licenze

Il codice di Doc Tascabile è distribuito con la [PolyForm Noncommercial License 1.0.0](LICENSE): chiunque può leggerlo, usarlo, modificarlo e condividerlo per scopi non commerciali. L'uso commerciale richiede una licenza separata dall'autore, che si tiene tutti gli altri diritti, compreso il nome Doc Tascabile. I componenti inclusi tengono le loro licenze, col file della licenza accanto a ciascuno nel repository:

| Componente | Licenza |
|---|---|
| Motori WordCraft, PDFCraft e DeckCraft ([storytold](https://github.com/storytold)) | Apache 2.0 / MIT |
| Modello PP-OCRv6 per il riconoscimento del testo (PaddlePaddle) | Apache 2.0 |
| Modello di rilevamento del testo di [ocrs](https://github.com/robertknight/ocrs), di Robert Knight; codice di ocrs e RTen | CC BY-SA 4.0; codice MIT / Apache 2.0 |
| Dizionario italiano Hunspell (LibreItalia), non modificato | GPL 3.0 |
| Icone Material Symbols | Apache 2.0 |
| Caratteri: Fraunces e Atkinson Hyperlegible Next per l'interfaccia; Carlito, Caladea, Inter, Liberation Sans e Serif per slide e fogli di calcolo | SIL Open Font License |
| Le altre librerie Rust (481 crate) e le librerie Android (AndroidX, GameActivity, Kotlin) | MIT, Apache 2.0, BSD, ISC, Unicode, Zlib e altre |

L'elenco completo, con autori, testi delle licenze e file NOTICE, è nell'app (Impostazioni › Caratteri, icone e librerie) e in [app/licenze/](app/licenze/); `app/licenze/genera.py` rifà l'elenco Rust da `Cargo.lock`.

Microsoft Word, Excel e PowerPoint sono marchi di Microsoft; WhatsApp e Telegram appartengono ai loro titolari. Doc Tascabile non è collegato a nessuno di loro e li nomina solo per dire quali file apre.

### Segnalazioni

Problemi e idee: apri una issue su questo repository. Per i problemi di sicurezza usa la segnalazione privata di GitHub (scheda Security › Report a vulnerability), non una issue pubblica. Regole per le segnalazioni di sicurezza: [SECURITY.md](SECURITY.md).
