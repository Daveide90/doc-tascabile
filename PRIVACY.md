# Privacy policy / Informativa sulla privacy

**[English](#english)** · **[Italiano](#italiano)**

Last updated / Ultimo aggiornamento: 13 December 2026, version 0.11.0.

## English

**Who.** Doc Tascabile is developed by a hobbyist (GitHub: [Daveide90](https://github.com/Daveide90)). The author receives no data from the app: there is no account, no server of the author, no advertising, no usage statistics, no crash reports.

**What stays on the phone.** Your documents, the list of recent files, the saved signatures, the settings, the recovery copies of unsaved work and the timestamp proofs (`.ots` files next to the document) stay on the phone. Most of them are in the app's private folder, which is excluded from backups and from phone-to-phone transfer. The app's trash is a hidden folder among your documents, `Documents/Tascabile/.cestino`, not in the private folder: each time the app starts it removes what has been there for more than 30 days. The copy made to print a document is deleted when printing ends; the copies made to share one are deleted at the next start of the app, once they are more than an hour old. The diagnostic log holds times and taps, never texts or file names; it lives only in memory and leaves the phone only if you share it yourself.

**What leaves the phone, and only when you ask.**

| When | What is sent | To whom |
|---|---|---|
| You create or check a timestamp, after the app asks every time | A fingerprint of the file mixed with a random number, never the document; like any website, the servers see the phone's Internet address | The public OpenTimestamps calendars (opentimestamps.org, eternitywall.com, catallaxy.com) and the blockchain explorers blockstream.info and mempool.space |
| You share, print or open a file with another app | The file you chose | The app or print service you choose in Android's window |
| You tap «Donate» | Nothing from the app: it opens the PayPal page in the browser | PayPal, under its own privacy policy |

Timestamps can be switched off for good in the settings (Sicurezza e privacy).

**Hide personal data.** «Nascondi i dati personali» works entirely on the phone. The replaced data (the map from placeholders like `[NOME_1]` back to the original values) is kept in the app's private folder for 7 days: after that the app no longer uses it and deletes it the next time it starts; it can be deleted sooner from the settings. The app never sends the text anywhere: if you paste it into an AI service, that is your choice and that service's policy applies. It reduces the data in a text, but it is not full anonymisation.

**Clipboard.** Texts copied by the app are marked as sensitive and cleared after 2 minutes; after «Incolla un testo» the app clears the clipboard and says so.

**Permissions.** Access to all files (to show and open documents in the phone's folders), Internet (only for the timestamp, after asking), biometrics (app lock and signature: Android checks the fingerprint, the app only receives yes or no), hide overlay windows (stops other apps from drawing over Doc Tascabile).

**Security.** The timestamp connection uses HTTPS only towards a fixed list of servers, with Certificate Transparency where Android supports it. The recovery copy of a PDF opened with a password stays encrypted like the file.

**Deleting data.** Uninstalling the app deletes its private folder. Documents you saved yourself stay where you saved them, and so does the trash: empty it from the app before uninstalling, or delete the folder `Documents/Tascabile/.cestino` afterwards. The maps of hidden data can be deleted from the app.

**Questions.** Open an issue on [this repository](https://github.com/Daveide90/doc-tascabile/issues), without personal data. Security problems: private report (Security tab › Report a vulnerability), as described in [SECURITY.md](SECURITY.md).

**Changes.** This page changes with the app; every change is in the repository history.

## Italiano

**Chi.** Doc Tascabile è sviluppata da un appassionato (GitHub: [Daveide90](https://github.com/Daveide90)). All'autore non arriva nessun dato dall'app: non ci sono account, server dell'autore, pubblicità, statistiche d'uso né rapporti sugli arresti.

**Cosa resta sul telefono.** I tuoi documenti, l'elenco dei recenti, le firme salvate, le impostazioni, le copie di recupero del lavoro non salvato e le prove del timestamp (file `.ots` accanto al documento) restano sul telefono. Quasi tutto sta nella cartella privata dell'app, esclusa dai backup e dal trasferimento da telefono a telefono. Il cestino dell'app è una cartella nascosta fra i tuoi documenti, `Documents/Tascabile/.cestino`, non nella cartella privata: a ogni avvio l'app toglie quello che è lì da più di 30 giorni. La copia fatta per stampare un documento si cancella quando la stampa finisce; quelle fatte per condividerlo si cancellano alla prima apertura dell'app dopo un'ora. Il registro della diagnosi contiene orari e tocchi, mai testi o nomi di file; sta solo in memoria ed esce dal telefono solo se lo condividi tu.

**Cosa esce dal telefono, e solo quando lo chiedi tu.**

| Quando | Cosa parte | Verso chi |
|---|---|---|
| Crei o controlli un timestamp, dopo che l'app lo chiede ogni volta | Un'impronta del file mescolata a un numero a caso, mai il documento; come ogni sito, i server vedono l'indirizzo internet del telefono | I calendari pubblici di OpenTimestamps (opentimestamps.org, eternitywall.com, catallaxy.com) e gli esploratori della blockchain blockstream.info e mempool.space |
| Condividi, stampi o apri un file con un'altra app | Il file che hai scelto | L'app o il servizio di stampa che scegli nella finestra di Android |
| Tocchi «Dona» | Niente dall'app: si apre la pagina di PayPal nel browser | PayPal, con la sua informativa |

Il timestamp si può spegnere per sempre nelle Impostazioni, in «Sicurezza e privacy».

**Nascondi i dati personali.** Lavora tutta sul telefono. I dati tolti (la mappa che dai segnaposto come `[NOME_1]` riporta ai valori veri) restano nella cartella privata dell'app per 7 giorni: dopo, l'app non li usa più e li cancella alla prima apertura; si possono cancellare prima dalle Impostazioni. L'app non manda il testo da nessuna parte: se lo incolli in un servizio di intelligenza artificiale, è una tua scelta e vale l'informativa di quel servizio. Riduce i dati di un testo, ma non è un'anonimizzazione completa.

**Appunti.** I testi copiati dall'app sono segnati come sensibili e si svuotano dopo 2 minuti; dopo «Incolla un testo» l'app svuota gli appunti e lo dice.

**Permessi.** Accesso a tutti i file (per mostrare e aprire i documenti nelle cartelle del telefono), Internet (solo per il timestamp, dopo averlo chiesto), biometria (blocco dell'app e firma: l'impronta la controlla Android, l'app riceve solo sì o no), nascondere le finestre sovrapposte (impedisce ad altre app di disegnare sopra Doc Tascabile).

**Sicurezza.** Il collegamento del timestamp usa HTTPS solo verso un elenco fisso di server, con la Certificate Transparency dove Android la permette. La copia di recupero di un PDF aperto con una password resta cifrata come il file.

**Cancellare i dati.** Disinstallare l'app cancella la sua cartella privata. I documenti che hai salvato tu restano dove li hai salvati, e così il cestino: svuotalo dall'app prima di disinstallarla, oppure cancella dopo la cartella `Documents/Tascabile/.cestino`. Le mappe dei dati nascosti si cancellano dall'app.

**Domande.** Apri una issue su [questo repository](https://github.com/Daveide90/doc-tascabile/issues), senza dati personali. Problemi di sicurezza: segnalazione privata (scheda Security › Report a vulnerability), come spiega [SECURITY.md](SECURITY.md).

**Modifiche.** Questa pagina cambia con l'app; ogni modifica resta nella storia del repository.
