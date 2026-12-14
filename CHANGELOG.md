# Changelog

**[English](#english)** · **[Italiano](#italiano)**

## English

### 0.12.1 · 14 December 2026

Rename a document by tapping its title, delete files also from Home and from an open document, always with two questions, and the filters of «Files» on one line.

- **Rename from the title.** In Word documents, PDFs (scans included), slides and spreadsheets, the name at the top can be tapped: it opens «Rename» with the name selected. A small pencil after the name says so, when it fits without cutting the name. «Rename» is also in the menu of PDFs and slides. A document that came from another app is not renamed, as before; while a PDF is being saved, rename and delete ask you to try again in a moment. Reported by a user: scans could not be renamed from the title.
- **Delete, asked twice.** «Delete» is now also in the menu of recent files and of found files on Home, and at the bottom of the menu of an open Word document, PDF or slide show, in red. Every deletion, also from «Files», asks twice: the first question says where the file goes (the Tascabile trash, for 30 days); the second, «Confirm deletion?», says it again, and its «Confirm» button stays grey for two seconds, the time to read it. An open document is closed without saving (the first question says so when there are unsaved changes), its recovery copy is removed, and the file goes to the trash. A document that came from another app, or a file outside the phone's storage, is not deleted from here. Reported by a user: files could not be deleted outside «Files».
- **Filters on one line.** In «Files», the two views, the order and the type filter are on one line that scrolls sideways with a finger, instead of two lines. Where the line goes on, it fades out and a small arrow says so; a tap on the arrow scrolls it. Reported by a user: the filters wrapped and took too much screen.
- **Hide personal data.** The two limits declared in 0.12.0 are fixed in the forms described then (rarer variants of the second remain, see Known limits). A real value no longer returns glued to the name of a site written with accented or non-Latin letters or with an underscore, or in the path of a site whose ending is not in Latin letters. Nor inside a Markdown reference definition placed in a numbered list, with its label on two lines or with an escaped bracket, when the address is written with backslashes in place of slashes or with tabs inside «https»: the address is now also read the way a browser reads it. The protection of links in the AI's reply remains best effort: check the links before pasting elsewhere.
- **Audit of the new parts.** A security review of this version before release (scoped to the changes of 0.12.1) confirmed no defect. Every deletion goes through the two questions, «Confirm» answers only after its two seconds, and the question is dropped if the screen or the open document changes. The first limit declared in 0.12.0 (site names with accented or non-Latin letters) is closed.
- **Known limits.** The review left four leads open, all for 0.12.2. Renaming an open PDF exactly while it is being saved (possible only if a file arrives from another app while «Rename» is open, and you tap «Save» and then «Done» before the save ends) can leave the saved edits under the old name: do not rename a PDF while it is being saved. Deleting from Home or from the open document checks that the file is in the phone's storage when the question opens, not again when the trash moves it; this matters only if another app could create a link in shared storage, which Android is believed not to allow. In «Hide personal data», two rarer spellings of a Markdown reference definition (lines ending with a lone carriage return or a very long label, and a destination in angle brackets with a space and a scheme written as a character reference) can still get the real value back. Read the AI's reply before you copy it and check the links before pasting elsewhere.

### 0.12.0 · 14 December 2026

«Files» now shows every kind of file, with the usual tools of a file manager; what the app does not read opens in another app; the text in the fields can be selected and copied.

- **All files.** The «Files» section shows every file of a folder, not only the ones the app opens: photos, videos, audio and everything else, each with its icon. The line «N files aren't shown here» is gone.
- **Open with another app.** A tap on a file that Doc Tascabile does not open hands it to the phone's usual app for that type. «Open with another app», in the menu of every file, lets you choose the app, also for a PDF or a Word file. The other app receives the file read-only and for that opening only; the app asks for no new permission. App packages (.apk) are not handed over: nothing is installed from here.
- **Sort.** Four orders, from a button that says the current one: Last used (the default), Name, Size, Type; «Reverse the order» turns it around. «Last used» is the most recent between the last change of the file and the last time you opened it in Doc Tascabile.
- **Filter by type.** A second button shows one type of file only: Documents, PDF, Sheets, Slides, Images, Videos, Audio, Archives, Other. It works in both views and in the search.
- **Text fields.** In «Rename», in the searches and in every other field, a tap puts the cursor where you touch; a double tap or a long press select the word and open Cut, Copy, Paste and All, with two handles to widen the selection. «Rename» opens with the whole name selected. A password field offers Paste only. Reported by a user: in «Rename» the name could not be selected or copied.
- **Security.** Three fixes from the audit of 13 December, which 0.11.0 had declared as limits. A mail link written «mailto://…» is no longer offered: its confirmation did not show an address that a mail app could take as a recipient. A mail link with a huge number of recipients no longer freezes the screen. In «Hide personal data», real values no longer return inside a `<style>` disguised as the destination of a link, nor when a placeholder is glued to the name of a site.
- **Audit of the new parts.** A security review of this version before release, with these fixes. «Open with another app» goes through the same gate as sharing and printing: nothing leaves while the app is locked. «Open with» from other apps refuses the addresses of Doc Tascabile's own file providers. Pasting into a password field no longer writes the length of the pasted text in the diagnostics, and a pasted text loses control characters and the characters that reverse the reading direction. In «Hide personal data», more spellings of a link in the AI's reply are recognised: slashes written as escapes or character references, dots written as `%2E` or as wide dots, reference definitions. The protection of links in the AI's reply remains best effort: check the links before pasting elsewhere.
- **Known limits.** A second review, on the fixes above, confirmed no defect and left two leads open. Both are in «Hide personal data» and both are for 0.12.1. A real value can still return glued to the name of a site written with accented or non-Latin letters or with an underscore (`[CODE].ésempio.it`), or in the path of a site whose ending is not in Latin letters. It can also return inside the destination of a Markdown reference definition placed in a numbered list, or with its label on two lines, when the address is written with backslashes in place of slashes or with tabs inside «https». Whether another app turns such a text into a link, or loads it by itself, depends on that app and was not observed. Until then, read the AI's reply before you copy it and check the links before pasting elsewhere.

### 0.11.0 · 13 December 2026

A «Files» section with a trash and archives, a tool that hides personal data before a text goes to an AI assistant, and the fixes from the second security audit.

- **Files.** A «Files» section in the bottom bar, next to Home, shows the phone's folders. The three dots of a file or a folder open a menu: Open, Rename, Move, Copy, Duplicate, Compress, Share, Details, Delete; «New folder» is the first line of every folder. A long press starts a selection, to move, copy, delete, share or compress several files together. Nothing ever replaces a file that is already there: if the name is taken, the new file gets a number, like «Minutes (2).docx». A timestamp proof (`.ots`) follows its file, the recents follow the files that move, and the document you have open cannot be moved or deleted.
- **Trash.** What you delete goes to the app's own Trash, at the bottom of the folders, and stays there for 30 days: from there you restore it or delete it forever.
- **Long jobs.** Copying, moving, compressing and extracting run one at a time, show how far they are and have «Cancel». A cancelled or interrupted job leaves no half-written file. At the end a message says how many files were done and, with «Show», which ones were skipped and why.
- **Archives.** A tap on a .zip, .tar, .tar.gz or .gz shows what is inside; «Extract here» and «Extract to…» open it in a new folder, without touching what is already there. A zip with a classic password asks for it. «Compress» creates a .zip, without a password. A name inside an archive can never write outside the chosen folder, and an archive that would become enormous once extracted, or would fill the phone, is stopped. 7z, rar, xz, bz2 and zst archives and AES-encrypted zips are not opened yet.
- **Hide personal data.** In the menu of a Word document or of a PDF, and in «New» on Home for a pasted text. The app finds the data that identify a person directly (names, tax code, health card, record number, phone, email, address, IBAN, date of birth) and shows them highlighted, each with its type: a tap on one leaves it as it is, a tap on any other word hides it wherever it appears. The text then comes out with placeholders such as [NOME_1] in their place, ready to copy or share with an AI assistant; what still looks like personal data is marked in red before it leaves. The removed data stay only on the phone, in the app's private storage, for 7 days: «Put the data back» puts them into the assistant's answer, and «Delete hidden data» in Settings removes them at once. A surname or a first name written alone gets the placeholder of the full name, when the text has only one person it can be. A new text numbers its placeholders after those already used, so an answer put back into the wrong text shows its placeholders in red instead of taking that text's data. With data still in red, «Copy» and «Share» ask first; after «Paste a text» the clipboard no longer holds the original. In the answer, placeholders inside a link are not replaced. This is not anonymisation, and the app says so before the first use: tests, diagnoses, drugs and dates of stay are left as they are, names are found only next to an Italian clue word such as «paziente» or «sig.», and the rest of the text can still identify the person. The original document does not change.
- **App lock.** The time away is now measured even while the phone sleeps. Nothing leaves the app while it is locked: a share or a print that becomes ready in the background waits for you, and is dropped if the app locks in the meantime. «My signatures» and turning off private mode ask for the fingerprint or PIN; the fingerprint given for a signature no longer opens anything else. Secret fields are emptied when the app locks, and an external screen follows private mode.
- **Links in PDFs.** The confirmation shows the real site a link goes to, on its own line; links that disguise their destination (a name and password before the site, look-alike characters) are refused.
- **Digital signatures.** A PDF is called «signed» only when the engine checked the signature and found the document unchanged. «Signed, then modified», «signature not checkable» and «signature not valid» are now told apart; a second signature or long-term validation data added later no longer count as a modification.
- **«Open with» and recents.** A file that arrives from another app no longer takes the place of an identical file on the phone. A recent that was found again elsewhere is saved as a copy, and «Save» never overwrites a file that another app changed in the meantime.
- **Hostile documents.** Word, slide and spreadsheet files with millions of XML elements or attributes are refused before the engine reads them, whatever form the markup takes. Fonts embedded in slides and in Word files are never loaded into the app.
- **Clipboard.** Copied text is cleared after 2 minutes even when the app is in the background or was closed.
- **Print and crop.** The system print reads and deletes only the file the app prepared; cancelling a print stops the copy. A prepared file that never leaves is removed at once. Looking for the printed part of a page runs one at a time.
- **Recovery.** If the app was closed while Word was writing its recovery copy, the same work is no longer offered twice at the next start.
- **Build.** The Gradle wrapper is the official 8.14.6 one and its fingerprint is checked before every build.
- **Security.** Three libraries updated after a new advisory: p521 0.14.1, with ecdsa 0.17.1 and elliptic-curve 0.14.3 (signing with the P-521 curve could leak the private key; the app uses this library only to check signatures and never holds a private key).
- **Audit of 13 December.** Fixes from a new security audit, made before release. In «Hide personal data», real values are no longer put back inside a link in the AI's reply or right after one: a well-formed link is recognised as a whole, and after anything doubtful (a badly written link, an HTML tag, CSS) the data stay as placeholders, marked in red, until the end of the paragraph. This is a best-effort protection, not a guarantee: an unusual link form may still escape it, so check where the links go before you paste the result elsewhere. A specially crafted zip can no longer get past the cap on its directory. The trash records the name an item really arrived with, so «Restore» brings back your file even if another app put one with the same name there. A recent found again elsewhere opens only if its bytes still match its fingerprint. The confirmation of a mail link also shows recipients hidden with percent signs. Known limit: a mail link written as «mailto://…» can still carry an address that the confirmation does not list, so check the recipients in your mail app before you send.
- **Privacy and donations.** A privacy policy (`PRIVACY.md`) and a «Data safety» table in the README. In Settings › Informazioni, «Privacy» and «Dona» open those pages in the browser: the app itself does not go online for them. Donations help cover the costs; they don't buy features or support.

### 0.10.2 · 9 December 2026

Print with one tap, and crop a small label into a full sheet.

- **Print.** A printer button in the PDF top bar, and «Print» in the menu of PDFs, Word documents and slides and in the PDF Tools. The app prepares a PDF of the document as it is now, unsaved changes and comments included, and opens Android's print window, where you choose printer, copies, pages, paper and colour. A PDF that opens with a password asks first, because the copy sent to the printer has no password. A PDF whose author does not allow printing is not printed, and the app says so. Spreadsheets cannot be printed yet.
- **Crop and enlarge.** In the PDF menu and in Tools: a box appears on the page, already around the printed part (a small shipping label, for example). Move it with a finger or resize it from its two dots, then «Enlarge»: choose the sheet (A4, A3, A5 or a 10×15 cm label), this page or all pages with the same box, and «Create». A new PDF is saved in Documents/Tascabile with only the box, enlarged to fill the sheet; the original stays as it is. Text, lines and barcodes stay sharp at any size, because the page is not turned into a picture; a photo inside the PDF is enlarged with its own pixels. What was outside the box, including text hidden beyond the visible edge of the page, is removed from the new file, not just hidden. A PDF that opens with a password asks first, because the crop has none; «all pages» works up to 200 pages. The «Crop ready» window has «Print» and «Share».
- **Security.** Two libraries updated after new advisories: serde_json 1.0.157 (a specially crafted JSON file could crash the app) and curve25519-dalek 5.1.0 (the affected code runs only on PC processors, not on phones).

### 0.10.1 · 27 November 2026

Safer blockchain timestamps, after the first security audit.

- **Timestamps.** Cancel really stops the job and closes the network. A proof in Documents/Tascabile counts only if it belongs to this file. Proof files that would use too much memory are refused. Both block explorers must agree, and the work required grows with the block height. Answers from the timestamp servers are checked before they are saved.

### 0.10.0 · 26 November 2026

Dark theme, three languages, and rotating PDFs straight from the menu.

- **Dark theme.** In Settings, «Appearance and language», «Theme»: «Same as phone» (the default, it follows the phone even when it switches in the evening), «Light» or «Dark». Bars, menus, sheets and Home turn dark; the pages of documents, PDFs, slides and signatures stay white, as they will be printed or sent. The phone's system bars and the window background follow the theme, and with the phone in dark mode the app starts dark.
- **Italian, English and Spanish.** The app reads the phone's language: Italian or Spanish if the phone is in one of them, English for every other language. In Settings, «Language» offers «Same as phone», Italiano, English and Español. Dates on Home, the names of some new files (scans, compressed copies, final copies) and the templates of new documents (minutes, report, letter, lesson) follow the language. Spell check still knows only Italian, spreadsheets still show numbers and dates the Italian way, and the diagnostic log stays in Italian.
- **Rotate pages from the menu.** PDFs that arrive crooked can be straightened without selecting pages: in the PDF menu and in Tools, «Rotate pages» turns this page or all pages to the right or to the left. The sheet stays open, so two taps turn a page upside down, and Undo puts it back. «Organize pages» still turns only the pages you select.

### 0.9.10 · 10 November 2026

Three saves instead of four, a redaction you can shape, and the most recent files first.

- **Three saves, one under the other, and the one that cannot be edited afterwards is red.** In the PDF menu: «Salva», «Salva una copia» (it can still be edited) and, in red, «Copia definitiva» (it can no longer be edited). «Salva pulito» is gone: «Salva» already rewrites the whole file without the earlier versions, so it was a duplicate. The sheet of the definitive copy now starts, in red, with what the copy loses: filled forms, notes, highlights, drawings and signatures become part of the page and can no longer be changed or removed there. Your PDF stays as it is.
- **«Oscura»: pinch to zoom, draw with one finger, then adjust.** With two fingers the page zooms and no rectangle starts; before, the first finger of a pinch began one. The rectangle you have just drawn is selected, with two handles (top left and bottom right): drag it to move it, pull a handle to resize it, «Togli» removes it. A tap on another rectangle selects that one, a tap outside leaves it.
- **Nothing leaves the app half redacted.** Rectangles that are drawn but not applied are only on the screen: the text is still in the file. While there are any, «Salva», «Salva una copia», «Condividi», «Esporta in Word», «Copia definitiva», «Unisci», «Dividi» and «Comprimi» stop and say why. After «Applica» the text is gone from the saved file, from the definitive copy and from what you share: the tests look for it in the bytes and in the extracted text, and the file has a single revision.
- **Files sorted by last change.** In a folder the files are listed from the most recently changed, with the folders on top. «Ordina per» has «Ultima modifica» and «Nome»; it also applies to «Tutti i file» and to the search, and the choice is remembered.

### 0.9.9 · 10 November 2026

Copies you can tell apart, share at once and find again.

- **The three "copies" say what they are.** In the PDF menu, «Salva una copia», «Salva pulito» and «Copia definitiva» each have a line underneath: another file, the same as this one; this file, without the removed data; a file to send, with everything fixed in the page. The «Salva pulito» dialog says that the file stays this one, and points to «Copia definitiva» for a copy to send.
- **Share right after making a copy.** When a definitive copy is ready, a dialog stays on the screen, says where the file is and has «Condividi». The messages after «Salva pulito», «Salva una copia», an extracted PDF and a document saved as a copy (Word and PDF) have «Condividi» too, and so does the dialog of the compressed copy.
- **Files are where the app says, under the name every file manager shows.** The folder is `Documents/Tascabile` in the phone's storage. The app called it «Documenti/Tascabile», a name that no file manager shows; messages, the Home and the guide now use the real one. When you leave the app it tells Android about the new files in that folder, so that apps which look for documents through the phone's index find them too (on the author's phone 7 files out of 22 were missing from it).

### 0.9.8 · 10 November 2026

Fixes from a review of the whole app.

- **A saved file is still found after another app moves it.** After "Salva" and "Salva una copia" (Word and PDF) the recent takes the fingerprint of the saved bytes. It kept the one from opening, so a file saved and then moved was not found, or an older copy opened in its place.
- **The timestamp follows a renamed file.** Renaming a file also renames its `.ots` proof, never over another file, and the message says so. A new proof is written without ever replacing a file that is already there.
- **"Open with" for more files.** The app is now offered for `.rtf` files, for Word and Excel templates and macro-enabled documents, and for documents another app sends without saying their type (only by file extension, never for any file). If the document cannot be handed to the app, a message says so.
- **Small fixes.** On narrow phones the five filter chips of the Home fit the screen and the track-changes switch shows its whole name («Traccia le modifiche»). Renaming never replaces a file created at the same moment. A slide the engine cannot draw no longer stops the others. A new test opens about 13,000 damaged documents, spreadsheets, slides and PDFs: none stops the app.

### 0.9.7 · 7 November 2026

- **"Open with" from Telegram and WhatsApp no longer freezes on a white screen.** When the other app went through Android's chooser asking for a result, Android ignored the app's single window and opened a second one inside the other app, in the same process: it never drew and the app stayed stuck until removed from recents (found in the phone's system log). "Open with" now reaches a small activity without a screen that hands the document to the app's window and closes.
- **A signature can go on top of another one.** With a signature waiting for "Tap where to put it", a tap on an existing signature, mark or field selected it and the new one was not placed; now the tap always places it. PDF Information also shows "Firme a mano" (hand signatures), counted apart from digital signatures.
- **My signatures.** Up to 6 signatures and 6 sets of initials saved, all listed in the signature sheet. "Le mie firme", from the signature sheet and from Settings, shows them with "Delete" for each (with confirmation) and "Delete all". A new signature is added next to the saved ones after asking; the signature saved before this version stays the first.

### 0.9.6 · 7 November 2026

- **Word documents open without freezing the screen.** Reading, opening and the first layout run on a background thread, also for files sent with "Open with": the screen shows «Apro il documento» and Back cancels. The Italian dictionary starts loading at the same moment, so a document is laid out once instead of twice.
- **Recents that moved are found again.** Each recent remembers a fingerprint of its bytes (SHA-256), kept only in the app's list of recents on the phone. If another app moved or renamed the file, the app looks for the same bytes in the phone's storage, reopens it and updates the recent. When a file cannot be found, the message says whether file access is off or the file is gone.
- **Rename.** From the ⋮ menu of recents and of files in folders, and from the editor menu: same folder, same extension. A document received with "Open with" belongs to the other app and is not renamed; a copy can be saved instead.
- **Smoother scrolling in long documents.** Each strip of the page now draws only what it shows: in a 6000-paragraph test document a strip went from about 1000 ms to 9 ms on a PC.

### 0.9.5 · 6 November 2026

- **The app's own licence in the app.** Impostazioni › Caratteri, icone e librerie now opens with «Licenza di Doc Tascabile»: the PolyForm Noncommercial License 1.0.0 with its «Required Notice», which the licence asks to pass on with the software. Fix from an independent review of the publication.

### 0.9.4 · 6 November 2026

- **Third-party licences complete in the app.** Impostazioni › Caratteri, icone e librerie now also lists the PDFCraft and DeckCraft engines, the slide fonts (Carlito, Caladea, Inter, Liberation, with their OFL texts), every Rust library compiled into the app (479 crates, with copyright lines, licence texts and NOTICE files, BSD, ISC and Unicode included) and the Android libraries (AndroidX, GameActivity, Kotlin with its NOTICE and the ThreeTen BSD licence). The Rust list is generated from `Cargo.lock` by `app/licenze/genera.py`, and a release build stops if it is out of date.

### 0.9.3 · 3 November 2026

- **App lock and private mode.** Turning on the app lock also turns on private mode, so screenshots, recordings and the preview in the recent apps are black. Private mode can still be turned off on its own.
- **Recovery copies of protected PDFs.** The recovery copy of a PDF opened with a password stays encrypted like the file; a new automated test checks it.
- **Security policy.** New `SECURITY.md`: private reporting, response times, how the app is checked and its known limits.
- **Build.** `android/build.sh` writes the APK to `android/uscita/` and no longer copies it to personal folders.
- **Code.** Comments and tests no longer contain personal names; this changelog is new.

### 0.9.2 · 3 November 2026

- **One zip library, version 9.2.3.** The archive check and the readers of the three engines now read with the same zip 9.2.3, which fixes CVE-2026-115905, CVE-2026-115906, CVE-2026-115909 and four RustSec advisories. The engine crates that used zip 3 are patched copies in `vendor/`, each with its notes.
- **"Cloaked" archives are refused.** Before counting bytes, the check makes sure that the two copies of each entry in an archive say the same thing; an archive that reads in two different ways does not reach the engines.
- **Nothing changes for real documents.** 885 real Office files open as before.

### 0.9.1 · 3 November 2026

- **Security.** Ten of the eleven points of a general security review fixed.
- **Correctness.** Twenty defects fixed: scan correction no longer erases nearby text, form lines or table rules; spreadsheet fixes; "All files" and search on a background thread; "Done" always on screen; and more.
- **Scan page format and Home.** In "Fix the edges" the page format of a scan can be chosen (Automatic at first). In the Home folders open, search works inside a folder, files the app cannot open are hidden, and a finger laid down to scroll no longer highlights an item.
- **Wider text box.** While editing a PDF paragraph, a handle on the right edge widens or narrows it up to the page edge.

### 0.9.0 · 3 November 2026

- **Spreadsheets, read only.** Excel (.xlsx, .xlsm, .xltx, .xltm, .xls, .xlsb), LibreOffice (.ods), .csv and .tsv, from folders, recents and "Open with". Scroll, pinch to zoom, frozen rows and columns, sheet tabs.
- **Cells as in Excel.** Saved values without recalculation, Carlito font, colours, borders, alignment, merged cells, text overflowing into empty cells, "#" for numbers that do not fit.
- **Italian dates and numbers.** Day/month/year, decimal comma, Italian TRUE/FALSE and error names.
- **Tap a cell** to see its address, full text and formula.

### 0.8.9 · 3 November 2026

- **Scanning.** A light sheet on a dark background is now found from its brightness; each side has a middle point to straighten bent pages and lens distortion; new Eraser tool for stains.
- **Scan correction.** Whole words are taken even when the OCR box is off; new letters are blurred like the scan.
- **Order.** PDFs come first in the Home chips, in "New" and in the guide.

### 0.8.8 · 3 November 2026

- **Scan correction in the scan's own typeface.** Only the changed words are redrawn into the image, in the closest of 16 fonts, with the real ink colour; the old text leaves the image and the file.
- **Edit on the page.** PDF paragraphs and texts are edited where they are, with a cursor that follows the finger.
- **WhatsApp files.** Shortcuts to received and sent documents; a file from "Open with" that is already in a phone folder opens from there, so Save writes to the real file.

### 0.8.7 · 3 November 2026

- **Scanned text can be corrected.** In a scanned and recognised PDF, a line can be rewritten; the old text is removed from the image too, not just covered.
- **Engine fix.** Replacing or removing an image no longer leaves the old image inside the saved file.

### 0.8.6 · 3 November 2026

- **"Security and privacy" in Settings.** App lock with fingerprint or PIN (off by default); fingerprint or PIN before placing the saved signature (on by default); these protections turn off only with the fingerprint; private mode against screenshots and recordings.
- **Network only with consent.** The network stays closed and opens only for a timestamp you have confirmed; it can be turned off completely.
- **Clearer messages.** A warning when "Open with" refuses a file; recents are no longer removed by mistake after an update.

### 0.8.5 · 31 October 2026

- **Hostile documents.** The archive check counts with the same zip reader as the engines; deeply nested Word files no longer crash the app; a crafted XFA form no longer keeps the CPU busy (CVE-2026-92987).
- **Saved signature.** Asks before replacing an existing saved signature.
- **Clipboard and network.** Copied text leaves the clipboard after two minutes; paste takes only text; the network bridge talks only to the timestamp servers, with time and request limits.
- **Build and texts.** Release builds stop if `cargo audit` does not answer; Gradle 8.14.6; temporary files and half-written copies are removed at start.

### 0.8.4 · 30 October 2026

- **Hostile presentations** go through the same size checks as Word files; a fake embedded font can no longer change other presentations.
- **App data stay on the phone.** No cloud backup and no phone-to-phone transfer.
- **"Open with"** accepts only files passed by other apps with permission; shared copies are removed after an hour.
- **Build.** Signature schemes v2 and v3, Gradle download checked by hash, release stops with a different Rust version or a new security advisory.
- **How it is made.** A line in the guide and in Settings on the use of AI in development.

### 0.8.3 · 29 October 2026

- **Scan from the gallery,** up to 30 photos at once, each through "Fix the edges".
- **Narrow phones.** The scan screen is redone so every button fits at 360 dp and in landscape; screenshots of the whole app are now also taken at 372 dp.
- **Photo requests.** Each request to Android has its own number and folder, so a photo can no longer land in the wrong place.

### 0.8.2 · 28 October 2026

- **Names.** "Timestamp con blockchain", "Controlla il timestamp" and "Copia definitiva", with a sheet that explains it.
- **Finger signature.** Fountain pen, pen or marker, black or blue; the stroke follows the speed of the finger.
- **Scanning.** "Fix the edges" with a magnifier; Document, Greys, Black and white or Original look; pages under 1 MB, always rebuilt from the photo.

### 0.8.1 · 28 October 2026

- **Timestamp.** A free public OpenTimestamps proof that a file existed at a given moment, saved next to the file (`.ots`) and checked later from the same menu. Only a salted hash of the file goes online, never the document.

### 0.8.0 · 28 October 2026

- **Beta.** Word, PDF and slides in one app. Fixes for Italian Word styles, scans, replaced photos, links on text, text recognition and export to Word of scans; slides reviewed; a quick guide in Settings.

## Italiano

### 0.12.1 · 14 dicembre 2026

Rinominare un documento toccando il titolo, eliminare i file anche dalla Home e dal documento aperto, sempre con due domande, e i filtri di «File» su una riga.

- **Rinomina dal titolo.** Nei documenti Word, nei PDF (anche le scansioni), nelle slide e nei fogli di calcolo il nome in alto si tocca: apre «Rinomina» col nome già scelto. Una piccola matita dopo il nome lo dice, quando ci sta senza tagliare il nome. «Rinomina» c'è anche nel menu dei PDF e delle slide. Un documento arrivato da un'altra app non si rinomina, come prima; mentre un PDF si sta salvando, rinomina ed elimina chiedono di riprovare fra un momento. Segnalazione di un utente: le scansioni non si potevano rinominare dal titolo.
- **Elimina, con due domande.** «Elimina» c'è ora anche nel menu dei recenti e dei file trovati della Home, e in fondo al menu di un documento Word, di un PDF o di una presentazione aperti, in rosso. Ogni eliminazione, anche da «File», chiede due volte: la prima domanda dice dove va il file (nel cestino di Tascabile, per 30 giorni); la seconda, «Confermi l'eliminazione?», lo ripete, e il suo pulsante «Conferma» resta grigio per due secondi, il tempo di leggerla. Un documento aperto si chiude senza salvare (la prima domanda lo dice, se ci sono modifiche non salvate), la sua copia di recupero se ne va e il file va nel cestino. Un documento arrivato da un'altra app, o un file fuori dalla memoria del telefono, da qui non si elimina. Segnalazione di un utente: i file non si potevano eliminare fuori da «File».
- **Filtri su una riga.** In «File» le due viste, l'ordine e il filtro per tipo stanno su una riga che scorre di lato col dito, invece che su due righe. Dove la riga continua sfuma, e una freccetta lo dice; un tocco sulla freccetta la fa scorrere. Segnalazione di un utente: i filtri andavano a capo e prendevano troppo schermo.
- **Nascondi i dati personali.** Corretti i due limiti dichiarati nella 0.12.0, nelle forme descritte allora (del secondo restano varianti più rare, vedi Limiti dichiarati). Un dato vero non torna più attaccato al nome di un sito scritto con lettere accentate o non latine o con un trattino basso, né nel percorso di un sito con la desinenza non in lettere latine. E nemmeno dentro una definizione di riferimento del Markdown in un elenco numerato, con l'etichetta su due righe o con una parentesi protetta, quando l'indirizzo è scritto con le barre rovesciate al posto delle barre o con le tabulazioni dentro «https»: l'indirizzo ora si legge anche come lo legge un browser. La protezione dei link nella risposta dell'IA resta «al meglio»: controlla i link prima di incollare altrove.
- **Controllo delle parti nuove.** Un controllo di sicurezza di questa versione prima del rilascio (limitato alle novità della 0.12.1) non ha confermato difetti. Ogni eliminazione passa dalle due domande, «Conferma» risponde solo dopo i suoi due secondi, e la domanda se ne va se cambia la schermata o il documento aperto. Il primo limite dichiarato nella 0.12.0 (nomi di sito con lettere accentate o non latine) è chiuso.
- **Limiti dichiarati.** Il controllo ha lasciato aperte quattro piste, tutte per la 0.12.2. Rinominare un PDF aperto proprio mentre si salva (succede solo se arriva un file da un'altra app mentre «Rinomina» è aperto, e tocchi «Salva» e poi «Fatto» prima che il salvataggio finisca) può lasciare le modifiche salvate sotto il nome vecchio: non rinominare un PDF mentre si salva. Eliminare dalla Home o dal documento aperto controlla che il file stia nella memoria del telefono quando parte la domanda, non di nuovo quando il cestino lo sposta; conta solo se un'altra app potesse creare un collegamento nella memoria condivisa, cosa che Android si ritiene non permetta. In «Nascondi i dati personali» due scritture più rare di una definizione di riferimento del Markdown (righe chiuse dal solo ritorno a capo o un'etichetta molto lunga, e una destinazione fra parentesi angolari con uno spazio e lo schema scritto come entità) possono ancora far tornare il dato vero. Leggi la risposta dell'IA prima di copiarla e controlla i link prima di incollare altrove.

### 0.12.0 · 14 dicembre 2026

«File» mostra ogni tipo di file, con gli strumenti soliti di un gestore di file; quello che l'app non legge si apre in un'altra app; il testo dei campi si sceglie e si copia.

- **Tutti i file.** La sezione «File» mostra tutti i file di una cartella, non solo quelli che l'app apre: foto, video, audio e il resto, ognuno con la sua icona. La riga «N file che qui non si vedono» non c'è più.
- **Apri con un'altra app.** Un tocco su un file che Doc Tascabile non apre lo dà all'app solita del telefono per quel tipo. «Apri con un'altra app», nel menu di ogni file, fa scegliere l'app, anche per un PDF o un file Word. L'altra app riceve il file in sola lettura e solo per quell'apertura; l'app non chiede nessun permesso nuovo. I pacchetti di app (.apk) non si danno a nessuno: da qui non si installa niente.
- **Ordine.** Quattro ordini, da un pulsante che dice quello di adesso: Ultimo utilizzo (il default), Nome, Dimensione, Tipo; «Inverti l'ordine» lo gira. «Ultimo utilizzo» è la data più recente fra l'ultima modifica del file e l'ultima volta che l'hai aperto in Doc Tascabile.
- **Filtro per tipo.** Un secondo pulsante mostra un solo tipo di file: Documenti, PDF, Fogli, Slide, Immagini, Video, Audio, Archivi, Altro. Vale nelle due viste e nella ricerca.
- **Campi di testo.** In «Rinomina», nelle ricerche e in ogni altro campo, un tocco mette il cursore dove tocchi; un doppio tocco o una pressione lunga scelgono la parola e aprono Taglia, Copia, Incolla e Tutto, con due maniglie per allargare la selezione. «Rinomina» si apre col nome tutto scelto. Un campo di password offre solo Incolla. Segnalato da chi usa l'app: in «Rinomina» il nome non si poteva scegliere né copiare.
- **Sicurezza.** Tre correzioni dal controllo del 13 dicembre, che la 0.11.0 aveva dichiarato come limiti. Un link di posta scritto «mailto://…» non si propone più: la sua conferma non mostrava un indirizzo che un programma di posta poteva prendere per un destinatario. Un link di posta con moltissimi destinatari non blocca più lo schermo. In «Nascondi i dati personali» i valori veri non tornano più dentro un `<style>` travestito da destinazione di un link, né quando un segnaposto è incollato al nome di un sito.
- **Controllo delle parti nuove.** Un controllo di sicurezza di questa versione prima del rilascio, con queste correzioni. «Apri con un'altra app» passa dallo stesso cancello di condivisione e stampa: con l'app bloccata non esce niente. «Apri con» dalle altre app rifiuta gli indirizzi dei fornitori di file di Doc Tascabile. Incollare in un campo di password non scrive più nella diagnosi quanto era lungo il testo, e un testo incollato perde i caratteri di controllo e quelli che girano il verso della lettura. In «Nascondi i dati personali» si riconoscono altre scritture di un link nella risposta dell'IA: barre scritte come sequenze di escape o riferimenti a carattere, punti scritti `%2E` o larghi, definizioni di riferimento. La protezione dei link nella risposta dell'IA resta «al meglio»: controlla i link prima di incollare altrove.
- **Limiti dichiarati.** Un secondo controllo, sulle correzioni qui sopra, non ha confermato nessun difetto e ha lasciato aperte due piste. Sono tutte e due in «Nascondi i dati personali» e tutte e due per la 0.12.1. Un valore vero può ancora tornare incollato al nome di un sito scritto con lettere accentate o non latine o con un trattino basso (`[CODICE].ésempio.it`), oppure nel percorso di un sito con la desinenza non in lettere latine. Può tornare anche nella destinazione di una definizione di riferimento Markdown messa in un elenco numerato, o con l'etichetta su due righe, quando l'indirizzo è scritto con le barre rovesciate al posto delle barre o con delle tabulazioni dentro «https». Se un'altra app trasformi un testo così in un link, o lo carichi da sola, dipende da quell'app e non è stato osservato. Fino ad allora leggi la risposta dell'IA prima di copiarla e controlla i link prima di incollare altrove.

### 0.11.0 · 13 dicembre 2026

Una sezione «File» con il cestino e gli archivi, uno strumento che nasconde i dati personali prima di mandare un testo a un assistente di IA, e le correzioni del secondo controllo di sicurezza.

- **File.** Una sezione «File» nella barra in basso, accanto a Inizio, mostra le cartelle del telefono. I tre puntini di un file o di una cartella aprono il menu: Apri, Rinomina, Sposta, Copia, Duplica, Comprimi, Condividi, Dettagli, Elimina; «Nuova cartella» è la prima riga di ogni cartella. Una pressione lunga comincia la selezione, per spostare, copiare, eliminare, condividere o comprimere più file insieme. Niente sostituisce mai un file che c'è già: se il nome è preso, il file nuovo prende un numero, come «Verbale (2).docx». La prova della marca temporale (`.ots`) segue il suo file, i recenti seguono i file che si spostano, e il documento aperto non si può spostare né eliminare.
- **Cestino.** Quello che elimini va nel Cestino dell'app, in fondo alle cartelle, e ci resta 30 giorni: da lì si ripristina o si elimina per sempre.
- **Lavori lunghi.** Copie, spostamenti, compressioni ed estrazioni girano uno alla volta, mostrano a che punto sono e hanno «Annulla». Un lavoro annullato o interrotto non lascia file a metà. Alla fine un avviso dice quanti file sono stati fatti e, con «Vedi», quali sono stati saltati e perché.
- **Archivi.** Un tocco su un .zip, .tar, .tar.gz o .gz mostra che cosa c'è dentro; «Estrai qui» ed «Estrai in…» lo aprono in una cartella nuova, senza toccare quello che c'è. Uno zip con la password classica la chiede. «Comprimi» crea un .zip, senza password. Un nome scritto dentro un archivio non può mai scrivere fuori dalla cartella scelta, e un archivio che una volta estratto diventerebbe enorme, o che riempirebbe il telefono, si ferma. Gli archivi 7z, rar, xz, bz2 e zst e gli zip cifrati con AES non si aprono ancora.
- **Nascondi i dati personali.** Nel menu di un documento Word o di un PDF, e nel «Nuovo» della Home per un testo incollato. L'app trova i dati che identificano direttamente una persona (nomi, codice fiscale, tessera sanitaria, numero di cartella, telefono, email, indirizzo, IBAN, data di nascita) e li mostra evidenziati, ognuno col suo tipo: un tocco su un dato lo lascia com'è, un tocco su un'altra parola la nasconde ovunque compaia. Il testo esce poi con dei segnaposto come [NOME_1] al loro posto, pronto da copiare o condividere con un assistente di IA; quello che sembra ancora un dato personale è segnato in rosso prima che esca. I dati tolti restano solo sul telefono, nella memoria privata dell'app, per 7 giorni: «Rimetti i dati» li rimette nella risposta dell'assistente, e «Cancella i dati nascosti» nelle Impostazioni li toglie subito. Un cognome o un nome scritti da soli prendono il segnaposto del nome intero, quando nel testo c'è una sola persona che può essere. Un testo nuovo numera i segnaposto dopo quelli già usati: una risposta rimessa nel testo sbagliato si vede in rosso, invece di prendere i dati di quel testo. Coi dati ancora in rosso «Copia» e «Condividi» chiedono prima; dopo «Incolla un testo» negli appunti non resta l'originale. Nella risposta i segnaposto dentro un link non si sostituiscono. Non è un'anonimizzazione, e l'app lo dice prima del primo uso: esami, diagnosi, farmaci e date dei ricoveri restano come sono, i nomi si trovano solo accanto a un indizio come «paziente» o «sig.», e il resto del testo può ancora far riconoscere la persona. Il documento di partenza non cambia.
- **Blocco dell'app.** Il tempo fuori dall'app si conta anche mentre il telefono dorme. Con l'app bloccata non esce niente: una condivisione o una stampa che diventa pronta in sottofondo ti aspetta, e si butta se intanto l'app si blocca. «Le mie firme» e lo spegnimento della modalità riservata chiedono l'impronta o il PIN; l'impronta data per una firma non apre più nient'altro. I campi segreti si svuotano quando l'app si blocca, e uno schermo esterno segue la modalità riservata.
- **Link nei PDF.** La conferma mostra il sito vero dove porta un link, su una riga sua; i link che nascondono la destinazione (un nome e una password prima del sito, caratteri che ne imitano altri) si rifiutano.
- **Firme digitali.** Un PDF si dice «firmato» solo quando il motore ha controllato la firma e ha trovato il documento com'era. «Firmato, poi modificato», «firma non controllabile» e «firma non valida» ora si distinguono; una seconda firma o i dati di verifica aggiunti dopo non contano più come una modifica.
- **«Apri con» e recenti.** Un file che arriva da un'altra app non prende più il posto di un file uguale del telefono. Un recente ritrovato altrove si salva in una copia, e «Salva» non scrive mai sopra un file che un'altra app ha cambiato nel frattempo.
- **Documenti ostili.** I file Word, le presentazioni e i fogli con milioni di elementi o di attributi XML si rifiutano prima che il motore li legga, in qualunque forma sia scritta la marcatura. I caratteri incorporati nelle presentazioni e nei Word non si caricano mai nell'app.
- **Appunti.** Il testo copiato si cancella dopo 2 minuti anche con l'app in sottofondo o chiusa.
- **Stampa e ritaglio.** La stampa di sistema legge e cancella solo il file preparato dall'app; annullare una stampa ferma la copia. Un file preparato che non esce si toglie subito. La ricerca della parte stampata di una pagina gira una alla volta.
- **Recupero.** Se l'app si chiudeva mentre Word scriveva la sua copia di recupero, all'avvio dopo lo stesso lavoro non si propone più due volte.
- **Build.** Il wrapper di Gradle è quello ufficiale della 8.14.6 e la sua impronta si controlla prima di ogni build.
- **Sicurezza.** Tre librerie aggiornate dopo un avviso nuovo: p521 0.14.1, con ecdsa 0.17.1 ed elliptic-curve 0.14.3 (firmando con la curva P-521 poteva uscire la chiave privata; l'app usa questa libreria solo per controllare le firme e non tiene mai una chiave privata).
- **Audit del 13 dicembre.** Correzioni da un nuovo audit di sicurezza, fatte prima del rilascio. In «Nascondi i dati personali» i valori veri non tornano più dentro un link della risposta dell'IA né subito dopo: un link scritto in regola si riconosce per intero, e dopo qualcosa di dubbio (un link scritto male, un tag HTML, i CSS) i dati restano segnaposto, segnati in rosso, fino alla fine del capoverso. È una protezione al meglio, non una garanzia: una forma insolita di link può ancora sfuggire, quindi controlla dove portano i link prima di incollare il risultato altrove. Uno zip costruito apposta non aggira più il tetto sulla sua directory. Il cestino ricorda il nome con cui una voce è arrivata davvero, così «Ripristina» riporta il tuo file anche se un'altra app ne ha messo lì uno con lo stesso nome. Un recente ritrovato altrove si apre solo se i suoi byte hanno ancora la sua impronta. La conferma di un link di posta mostra anche i destinatari nascosti col segno di percento. Limite noto: un link di posta scritto come «mailto://…» può ancora portare un indirizzo che la conferma non elenca, quindi controlla i destinatari nel programma di posta prima di inviare.
- **Privacy e donazioni.** L'informativa sulla privacy (`PRIVACY.md`) e la tabella «Sicurezza dei dati» nel README. In Impostazioni › Informazioni, «Privacy» e «Dona» aprono quelle pagine nel browser: per aprirle l'app non va in rete da sola. Le donazioni aiutano a coprire i costi; non comprano funzioni né assistenza.

### 0.10.2 · 9 dicembre 2026

Stampa con un tocco, e un'etichetta piccola che diventa un foglio intero.

- **Stampa.** Un pulsante con la stampante nella barra in alto dei PDF, e «Stampa» nel menu dei PDF, dei documenti Word e delle slide e negli Strumenti dei PDF. L'app prepara un PDF del documento com'è adesso, con le modifiche non salvate e i commenti, e apre la finestra di stampa di Android: lì si scelgono stampante, copie, pagine, carta e colore. Un PDF che si apre con una password chiede prima, perché la copia che va alla stampante non ha la password. Un PDF che chi l'ha creato non lascia stampare non si stampa, e l'app lo dice. I fogli di calcolo non si possono ancora stampare.
- **Ritaglia e ingrandisci.** Nel menu dei PDF e negli Strumenti: sulla pagina compare un riquadro, già attorno alla parte stampata (per esempio una piccola etichetta di spedizione). Si sposta col dito e si misura dai due pallini; poi «Ingrandisci»: si sceglie il foglio (A4, A3, A5 o etichetta 10×15 cm), solo questa pagina o tutte con lo stesso riquadro, e «Crea». In Documents/Tascabile nasce un PDF nuovo con dentro solo il riquadro, ingrandito fino a riempire il foglio; l'originale resta com'è. Testo, linee e codici a barre restano nitidi a ogni misura, perché la pagina non diventa un'immagine; una foto dentro il PDF si ingrandisce con i suoi pixel. Quello che stava fuori dal riquadro, compreso il testo nascosto oltre il bordo visibile della pagina, viene tolto dal file nuovo, non solo nascosto. Un PDF che si apre con una password chiede prima, perché il ritaglio non l'avrà; «tutte le pagine» va fino a 200 pagine. La finestra «Ritaglio pronto» ha «Stampa» e «Condividi».
- **Sicurezza.** Due librerie aggiornate dopo avvisi nuovi: serde_json 1.0.157 (un file JSON preparato apposta poteva far chiudere l'app) e curve25519-dalek 5.1.0 (il codice difettoso gira solo sui processori dei PC, non sui telefoni).

### 0.10.1 · 27 novembre 2026

Timestamp con blockchain più sicuri, dopo il primo controllo di sicurezza.

- **Timestamp.** «Annulla» ferma davvero il lavoro e chiude la rete. Una prova in Documents/Tascabile vale solo se è di questo file. Le prove che occuperebbero troppa memoria si rifiutano. I due esploratori dei blocchi devono concordare, e il lavoro richiesto cresce con l'altezza del blocco. Le risposte dei server del timestamp si controllano prima di salvarle.

### 0.10.0 · 26 novembre 2026

Il tema scuro, tre lingue e i PDF che si girano direttamente dal menu.

- **Tema scuro.** Nelle Impostazioni, «Aspetto e lingua», «Tema»: «Come il telefono» (la scelta di partenza, che segue il telefono anche quando la sera passa allo scuro), «Chiaro» o «Scuro». Barre, menu, pannelli e Home diventano scuri; le pagine dei documenti, dei PDF, delle slide e delle firme restano bianche, come verranno stampate o mandate. Le barre di sistema del telefono e il fondo della finestra seguono il tema, e col telefono in modalità scura l'app parte già scura.
- **Italiano, inglese e spagnolo.** L'app legge la lingua del telefono: italiano o spagnolo se il telefono è in una di queste lingue, inglese per tutte le altre. Nelle Impostazioni, «Lingua» propone «Come il telefono», Italiano, English ed Español. Seguono la lingua anche le date della Home, i nomi di alcuni file nuovi (scansioni, copie compresse, copie definitive) e i modelli dei documenti nuovi (verbale, relazione, lettera, lezione). Il controllo ortografico conosce ancora solo l'italiano, i fogli di calcolo mostrano ancora numeri e date all'italiana e il registro della diagnosi resta in italiano.
- **Ruotare le pagine dal menu.** I PDF che arrivano storti si raddrizzano senza scegliere le pagine: nel menu del PDF e negli Strumenti, «Ruota le pagine» gira questa pagina o tutte, a destra o a sinistra. Il pannello resta aperto, così due tocchi capovolgono la pagina, e Annulla la rimette com'era. «Organizza pagine» continua a girare solo le pagine che scegli.

### 0.9.10 · 10 novembre 2026

Tre salvataggi invece di quattro, un oscuramento che si modella, e i file più recenti in cima.

- **Tre salvataggi, uno sotto l'altro, e quello che dopo non si modifica più è rosso.** Nel menu del PDF: «Salva», «Salva una copia» (si può ancora modificare) e, in rosso, «Copia definitiva» (non si può più modificare). «Salva pulito» non c'è più: «Salva» riscrive già tutto il file senza le versioni di prima, quindi era un doppione. Il foglio della copia definitiva comincia, in rosso, da quello che nella copia si perde: moduli compilati, note, evidenziazioni, disegni e firme diventano parte della pagina e lì non si modificano e non si tolgono più. Il tuo PDF resta com'è.
- **«Oscura»: il pizzico ingrandisce, un dito disegna, poi si sistema.** Con due dita la pagina si ingrandisce e non comincia nessun rettangolo; prima, il primo dito del pizzico ne cominciava uno. Il rettangolo appena disegnato è scelto, con due maniglie (in alto a sinistra e in basso a destra): col dito dentro si sposta, da una maniglia si misura, «Togli» lo toglie. Un tocco su un altro rettangolo sceglie quello, un tocco fuori lo lascia.
- **Niente esce dall'app oscurato a metà.** I rettangoli disegnati e non applicati sono soltanto sullo schermo: nel file il testo c'è ancora. Finché ce ne sono, «Salva», «Salva una copia», «Condividi», «Esporta in Word», «Copia definitiva», «Unisci», «Dividi» e «Comprimi» si fermano e dicono perché. Dopo «Applica» il testo non c'è più nel file salvato, nella copia definitiva e in quello che si condivide: le prove lo cercano nei byte e nel testo estratto, e il file ha una revisione sola.
- **I file in ordine di ultima modifica.** In una cartella i file stanno dal modificato più di recente, con le cartelle in cima. «Ordina per» ha «Ultima modifica» e «Nome»; vale anche per «Tutti i file» e per la ricerca, e la scelta resta.

### 0.9.9 · 10 novembre 2026

Copie che si distinguono, si condividono subito e si ritrovano.

- **Le tre «copie» dicono che cosa sono.** Nel menu del PDF «Salva una copia», «Salva pulito» e «Copia definitiva» hanno sotto una riga: un altro file, uguale a questo; questo file, senza i dati tolti; un file da mandare, con tutto fissato nella pagina. Il dialogo di «Salva pulito» dice che il file resta questo, e rimanda a «Copia definitiva» per una copia da mandare.
- **Condividi subito dopo una copia.** Quando la copia definitiva è pronta un dialogo resta sullo schermo, dice dov'è il file e ha «Condividi». Anche gli avvisi dopo «Salva pulito», «Salva una copia», un PDF estratto e un documento salvato in una copia (Word e PDF) hanno «Condividi», e così il dialogo della copia compressa.
- **I file sono dove dice l'app, col nome che mostra ogni gestore di file.** La cartella è `Documents/Tascabile`, nella memoria del telefono. L'app la chiamava «Documenti/Tascabile», un nome che nessun gestore di file mostra; gli avvisi, la Home e la guida ora usano quello vero. Uscendo dall'app i file nuovi di quella cartella vengono detti ad Android, così li trovano anche le app che cercano i documenti passando dall'indice del telefono (sul telefono dell'autore ne mancavano 7 su 22).

### 0.9.8 · 10 novembre 2026

Correzioni da una revisione di tutta l'app.

- **Un file salvato si ritrova anche se un'altra app lo sposta.** Dopo «Salva» e «Salva una copia» (Word e PDF) il recente prende l'impronta dei byte salvati. Teneva quella dell'apertura: un file salvato e poi spostato non si ritrovava, o al suo posto si apriva una copia più vecchia.
- **Il timestamp segue il file rinominato.** Rinominando un file prende il nome nuovo anche la sua prova `.ots`, mai sopra un altro file, e il messaggio lo dice. Una prova nuova si scrive senza mai sostituire un file che c'è già.
- **«Apri con» per più file.** L'app ora si offre per i file `.rtf`, per i modelli e i documenti con macro di Word e di Excel, e per i documenti che un'altra app manda senza dirne il tipo (solo in base all'estensione, mai per un file qualunque). Se il documento non riesce ad arrivare all'app, un messaggio lo dice.
- **Piccole correzioni.** Sui telefoni stretti i cinque chip della Home stanno nello schermo e l'interruttore delle revisioni mostra il nome intero («Traccia le modifiche»). Il rinomina non sostituisce mai un file creato nello stesso momento. Una slide che il motore non riesce a disegnare non ferma più le altre. Una prova nuova apre circa 13.000 documenti, fogli, slide e PDF rovinati: nessuno ferma l'app.

### 0.9.7 · 7 novembre 2026

- **L'«Apri con» da Telegram e WhatsApp non si blocca più su schermo bianco.** Quando l'altra app passava dal selettore di Android chiedendo un risultato, Android ignorava la finestra unica dell'app e ne apriva una seconda dentro l'altra app, nello stesso processo: non disegnava mai e l'app restava ferma finché non la si toglieva dalle recenti (trovato nel registro di sistema del telefono). Ora l'«Apri con» arriva a una piccola attività senza schermo che passa il documento alla finestra dell'app e si chiude.
- **Una firma si mette anche sopra un'altra.** Con una firma in attesa di «Tocca dove mettere la firma», il tocco su una firma, un segno o un campo già presenti li sceglieva e la nuova non si posava; ora il tocco la posa sempre. Nelle Informazioni del PDF c'è anche «Firme a mano», contate a parte dalle firme digitali.
- **Le mie firme.** Fino a 6 firme e 6 iniziali salvate, tutte nel foglio della firma. «Le mie firme», dal foglio della firma e dalle Impostazioni, le mostra con «Elimina» per ognuna (con conferma) ed «Elimina tutte». Una firma nuova si aggiunge accanto a quelle salvate dopo una domanda; quella salvata prima di questa versione resta la prima.

### 0.9.6 · 7 novembre 2026

- **I documenti Word si aprono senza fermare lo schermo.** Lettura, apertura e prima impaginazione vanno su un thread a parte, anche per i file mandati con «Apri con»: lo schermo mostra «Apro il documento» e Indietro annulla. Il dizionario italiano parte nello stesso momento, così il documento si impagina una volta sola invece di due.
- **I recenti spostati si ritrovano.** Ogni recente ricorda un'impronta dei suoi byte (SHA-256), tenuta solo nell'elenco dei recenti dell'app, sul telefono. Se un'altra app ha spostato o rinominato il file, l'app cerca gli stessi byte nella memoria del telefono, lo riapre e aggiorna il recente. Quando un file non si trova, il messaggio dice se è spento l'accesso ai file o se il file non c'è più.
- **Rinomina.** Dal menu ⋮ dei recenti e dei file nelle cartelle, e dal menu dell'Editor: stessa cartella, stessa estensione. Un documento arrivato con «Apri con» è dell'altra app e non si rinomina; se ne può salvare una copia.
- **Scorrimento più fluido nei documenti lunghi.** Ogni fascia della pagina ora disegna solo quello che mostra: in un documento di prova da 6000 paragrafi una fascia è passata da circa 1000 ms a 9 ms su PC.

### 0.9.5 · 6 novembre 2026

- **La licenza dell'app dentro l'app.** Impostazioni › Caratteri, icone e librerie ora comincia con «Licenza di Doc Tascabile»: la PolyForm Noncommercial License 1.0.0 con la sua «Required Notice», che la licenza chiede di passare insieme al software. Correzione da una revisione indipendente della pubblicazione.

### 0.9.4 · 6 novembre 2026

- **Licenze di terzi complete nell'app.** In Impostazioni › Caratteri, icone e librerie ci sono anche i motori PDFCraft e DeckCraft, i caratteri delle slide (Carlito, Caladea, Inter, Liberation, con i testi OFL), tutte le librerie Rust compilate nell'app (479 crate, con le righe di copyright, i testi delle licenze e i file NOTICE, comprese BSD, ISC e Unicode) e le librerie Android (AndroidX, GameActivity, Kotlin con il suo NOTICE e la licenza BSD di ThreeTen). L'elenco Rust lo genera `app/licenze/genera.py` da `Cargo.lock`, e la build di rilascio si ferma se non è aggiornato.

### 0.9.3 · 3 novembre 2026

- **Blocco dell'app e modalità riservata.** Accendendo il blocco dell'app si accende anche la modalità riservata: screenshot, registrazioni e anteprima fra le app recenti sono neri. La modalità riservata si può ancora spegnere a parte.
- **Copie di recupero dei PDF protetti.** La copia di recupero di un PDF aperto con la password resta cifrata come il file; lo controlla una prova automatica nuova.
- **Regole di sicurezza.** Nuovo `SECURITY.md`: segnalazione privata, tempi di risposta, come si controlla l'app e i suoi limiti noti.
- **Build.** `android/build.sh` scrive l'APK in `android/uscita/` e non lo copia più in cartelle personali.
- **Codice.** Nei commenti e nelle prove non ci sono più nomi di persone; questo registro delle modifiche è nuovo.

### 0.9.2 · 3 novembre 2026

- **Una sola libreria zip, la 9.2.3.** Il controllo degli archivi e i lettori dei tre motori leggono con la stessa zip 9.2.3, che chiude CVE-2026-115905, CVE-2026-115906, CVE-2026-115909 e quattro avvisi RustSec. I crate dei motori che usavano zip 3 sono copie corrette in `vendor/`, ognuna con le sue note.
- **Gli archivi «mascherati» si rifiutano.** Prima di contare i byte, il controllo verifica che le due copie di ogni voce di un archivio dicano la stessa cosa; un archivio che si legge in due modi diversi non arriva ai motori.
- **Per i documenti veri non cambia niente.** 885 file di Office veri si aprono come prima.

### 0.9.1 · 3 novembre 2026

- **Sicurezza.** Corretti dieci degli undici punti di una revisione generale di sicurezza.
- **Correttezza.** Corretti venti difetti: la correzione delle scansioni non cancella più il testo vicino, le linee dei moduli e i fili delle tabelle; correzioni ai fogli di calcolo; «Tutti i file» e la ricerca su un thread a parte; «Fatto» sempre nello schermo; e altro.
- **Formato delle scansioni e Home.** In «Sistema i bordi» si sceglie il formato della pagina (all'inizio Automatico). Nella Home le cartelle si aprono, si cerca dentro una cartella, i file che l'app non apre non si vedono, e il dito appoggiato per scorrere non accende più la voce.
- **Riquadro più largo.** Mentre si scrive in un paragrafo del PDF, una presa sul bordo destro lo allarga o lo stringe fino al bordo della pagina.

### 0.9.0 · 3 novembre 2026

- **Fogli di calcolo in sola lettura.** Excel (.xlsx, .xlsm, .xltx, .xltm, .xls, .xlsb), LibreOffice (.ods), .csv e .tsv, dalle cartelle, dai recenti e con «Apri con». Si scorre, si ingrandisce col pizzico, righe e colonne bloccate, schede dei fogli.
- **Celle come in Excel.** Valori salvati senza ricalcolo, carattere Carlito, colori, bordi, allineamento, celle unite, testo che sborda nelle celle vuote, «#» per i numeri che non stanno.
- **Date e numeri all'italiana.** Giorno/mese/anno, virgola decimale, VERO e FALSO e gli errori in italiano.
- **Un tocco su una cella** mostra dove sta, il testo intero e la formula.

### 0.8.9 · 3 novembre 2026

- **Scansione.** Un foglio chiaro su un fondo scuro ora si trova dalla sua luce; ogni lato ha un punto in mezzo per stendere i fogli piegati e le distorsioni della lente; nuovo strumento Gomma per le macchie.
- **Correzione delle scansioni.** Le parole si prendono intere anche quando il riquadro dell'OCR è spostato; le lettere nuove sono sfocate come la scansione.
- **Ordine.** I PDF vengono prima nei chip della Home, in «Nuovo» e nella Guida.

### 0.8.8 · 3 novembre 2026

- **Le scansioni si correggono nel loro carattere.** Solo le parole cambiate si ridisegnano nella foto, nel più simile di 16 caratteri, col colore dell'inchiostro vero; la scritta di prima esce dalla foto e dal file.
- **Si scrive sulla pagina.** Paragrafi e testi del PDF si modificano dove sono, con un cursore che segue il dito.
- **I file di WhatsApp.** Scorciatoie ai documenti ricevuti e mandati; un file arrivato con «Apri con» che sta già in una cartella del telefono si apre da lì, così Salva scrive nel file vero.

### 0.8.7 · 3 novembre 2026

- **Il testo delle scansioni si corregge.** In un PDF scansionato e riconosciuto una riga si riscrive; la scritta di prima si toglie anche dalla foto, non solo si copre.
- **Correzione nel motore.** Sostituire o togliere un'immagine non lascia più l'immagine di prima nel file salvato.

### 0.8.6 · 3 novembre 2026

- **«Sicurezza e privacy» nelle Impostazioni.** Blocco dell'app con impronta o PIN (spento di base); impronta o PIN prima di mettere la firma salvata (acceso di base); queste protezioni si spengono solo con l'impronta; modalità riservata contro screenshot e registrazioni.
- **Rete solo col consenso.** La rete resta chiusa e si apre solo per un timestamp confermato; si può spegnere del tutto.
- **Messaggi più chiari.** Un avviso quando «Apri con» rifiuta un file; i recenti non si tolgono più per sbaglio dopo un aggiornamento.

### 0.8.5 · 31 ottobre 2026

- **Documenti ostili.** Il controllo degli archivi conta con lo stesso lettore zip dei motori; i Word annidati non fanno più chiudere l'app; un modulo XFA costruito apposta non tiene più occupata la CPU (CVE-2026-92987).
- **Firma salvata.** Prima di sostituire una firma salvata si chiede.
- **Appunti e rete.** Il testo copiato lascia gli appunti dopo due minuti; Incolla prende solo testo; il ponte di rete parla solo coi server del timestamp, con limiti di tempo e di richieste.
- **Build e testi.** Il rilascio si ferma se `cargo audit` non risponde; Gradle 8.14.6; all'avvio se ne vanno i temporanei e le copie a metà.

### 0.8.4 · 30 ottobre 2026

- **Presentazioni ostili** passano dagli stessi controlli di misura dei Word; un font incorporato falso non cambia più le altre presentazioni.
- **I dati dell'app restano nel telefono.** Niente backup nel cloud e niente trasferimento da telefono a telefono.
- **«Apri con»** accetta solo i file passati da altre app col permesso; le copie condivise se ne vanno dopo un'ora.
- **Build.** Firma con gli schemi v2 e v3, download di Gradle controllato con l'impronta, rilascio che si ferma con un'altra versione di Rust o un avviso di sicurezza nuovo.
- **Come è fatta.** Una riga nella Guida e nelle Impostazioni sull'uso dell'IA nello sviluppo.

### 0.8.3 · 29 ottobre 2026

- **Scansione dalla galleria,** fino a 30 foto insieme, ognuna da «Sistema i bordi».
- **Telefoni stretti.** La scansione è rifatta perché ogni pulsante stia a 360 dp e col telefono girato; le schermate di tutta l'app si fanno anche a 372 dp.
- **Foto chieste ad Android.** Ogni richiesta ha il suo numero e la sua cartella, e una foto non finisce più nel posto sbagliato.

### 0.8.2 · 28 ottobre 2026

- **I nomi.** «Timestamp con blockchain», «Controlla il timestamp» e «Copia definitiva», con un foglio che la spiega.
- **Firma col dito.** Stilografica, penna o pennarello, nero o blu; il tratto segue la velocità del dito.
- **Scansione.** «Sistema i bordi» con la lente; aspetto Documento, Grigi, Bianco e nero o Originale; pagine sotto 1 MB, rifatte sempre dalla foto.

### 0.8.1 · 28 ottobre 2026

- **Timestamp.** Una prova pubblica e gratuita OpenTimestamps che un file esisteva in un certo momento, salvata accanto al file (`.ots`) e controllata dopo dallo stesso menu. In rete va solo un'impronta del file mescolata con un numero a caso, mai il documento.

### 0.8.0 · 28 ottobre 2026

- **Beta.** Word, PDF e slide nella stessa app. Correzioni agli stili del Word italiano, alle scansioni, alle foto sostituite, ai link sul testo, al riconoscimento del testo e all'esportazione in Word delle scansioni; slide ripassate; una Guida rapida nelle Impostazioni.
