package it.tascabile.app;

import android.app.AlarmManager;
import android.app.KeyguardManager;
import android.app.PendingIntent;
import android.app.Presentation;
import android.content.ActivityNotFoundException;
import android.content.BroadcastReceiver;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.content.res.Configuration;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.hardware.display.DisplayManager;
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.os.ParcelFileDescriptor;
import android.os.PersistableBundle;
import android.os.SystemClock;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintManager;
import java.io.FileInputStream;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.text.InputType;
import android.util.DisplayMetrics;
import android.view.Display;
import android.view.KeyEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.webkit.MimeTypeMap;
import android.widget.ImageView;
import android.widget.Toast;

import androidx.annotation.NonNull;
import androidx.core.content.FileProvider;
import androidx.core.graphics.Insets;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsAnimationCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;

import com.google.androidgamesdk.GameActivity;
import com.google.androidgamesdk.gametextinput.State;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Unica classe Java di Tascabile. Tutto il resto è Rust (libtascabile.so).
 * Qui: tastiera (stato versionato), insets, "Apri con", condivisione, appunti, la foto della
 * firma, la presentazione delle Slide, chiusura sicura.
 */
public class MainActivity extends GameActivity {
    static {
        System.loadLibrary("tascabile");
    }

    /** Autorità del FileProvider del manifest: condivide solo getCacheDir()/condivisi/. */
    private static final String AUTORITA_CONDIVISIONE = "it.tascabile.app.condivisione";
    /**
     * Autorità di ProviderApriFuori, il fornitore di «Apri con un'altra app»: conosce solo la
     * memoria condivisa del telefono (res/xml/percorsi_apri_fuori.xml), in sola lettura. È un
     * fornitore a parte perché quello della condivisione resti stretto com'era.
     */
    private static final String AUTORITA_APRI_FUORI = "it.tascabile.app.aprifuori";

    // Implementati in Rust (app/src/android_main.rs). Chiamati sul thread principale.
    private static native void nativeImeState(String text, int selStart, int selEnd,
                                              int compStart, int compEnd, long version);
    private static native void nativeInsets(int left, int top, int right, int bottom,
                                            int imeBottom, int imeVisible, int finale);
    private static native void nativeNewIntent();
    /** Una riga nel registro della diagnosi: mai testo dell'utente, nomi di file o percorsi. */
    private static native void nativeDiagnosi(String evento);
    /**
     * L'esito di una richiesta di foto: il suo numero; 1 pronta nella cartella della richiesta
     * (per più foto dalla galleria, quante), 0 annullata, -1 errore; quante ne erano state scelte.
     */
    private static native void nativeFotoFirma(int richiesta, int esito, int scelte);
    private static native void nativeImpronta(int richiesta, int esito);
    private static native void nativeSchermoEsterno(int larghezza, int altezza);

    /**
     * Le richieste di startActivityForResult per le foto (tascabileFotoFirma), una per fonte: la
     * fotocamera (fonte 0), un'immagine scelta (1), un PDF scelto da unire (2), più foto per la
     * scansione (3, RICHIESTA_IMMAGINI). Il codice meno RICHIESTA_FOTO è la fonte.
     */
    private static final int RICHIESTA_FOTO = 41;
    /**
     * Il codice dei fogli di condivisione: partono con startActivityForResult solo per poterli
     * chiudere (finishActivity) se restano aperti mentre l'app è via; l'esito non serve.
     */
    private static final int RICHIESTA_CONDIVISIONE = 90;
    /** Dopo quanto tempo fuori dallo schermo un foglio di condivisione rimasto aperto si chiude: i due minuti del blocco dell'app (BLOCCO_DOPO in blocco.rs). */
    private static final long DURATA_FUORI = 2 * 60 * 1000;
    /** Da quando l'app non è sullo schermo (onStop), sull'orologio che conta anche il sonno; 0 se c'è. Solo thread principale. */
    private long fuoriDa;
    private static final int RICHIESTA_IMMAGINE = 42;
    private static final int RICHIESTA_PDF = 43;
    /** Un'immagine scelta più grande di così non si copia: Rust la ridurrebbe comunque. */
    private static final long MASSIMO_IMMAGINE = 64L << 20;
    /** Un PDF scelto più grande di così non si copia: lo stesso tetto dei PDF da aprire. */
    private static final long MASSIMO_PDF = 200L << 20;
    /** Le foto delle pagine di una scansione scelte insieme (fonte 3), al più MASSIMO_PAGINE. */
    private static final int RICHIESTA_IMMAGINI = 44;
    private static final int MASSIMO_PAGINE = 30;
    /**
     * Le richieste di foto: il numero che manda Rust con tascabileFotoFirma, che torna con
     * l'esito, così un esito vecchio non risponde a una richiesta nuova. Per ogni fonte quello con
     * cui è partita l'ultima volta: l'esito della fotocamera torna col numero della fotocamera
     * anche se nel frattempo è partita un'altra richiesta. E l'ultimo in assoluto: una copia che
     * scopre di essere superata si ferma. Restano anche se Android toglie il processo mentre la
     * fotocamera o la galleria sono aperte. Solo thread principale, salvo richiestaFoto.
     */
    private final int[] richiestaDellaFonte = new int[4];
    private volatile int richiestaFoto = 0;
    private static final String RICHIESTA_SALVATA = "tascabile.richiestaFoto";
    private static final String RICHIESTE_SALVATE = "tascabile.richiesteDelleFonti";

    /** Versione dell'ultimo stato dato alla tastiera da Rust. Solo thread principale. */
    private long imeVersion = 0;

    /** I tipi di tastiera di tascabileTipoTastiera (TipoTastiera::codice in Rust). */
    private static final int TASTIERA_TESTO = 0;
    private static final int TASTIERA_NUMERI = 1;
    private static final int TASTIERA_PASSWORD = 2;

    /**
     * NO_PERSONALIZED_LEARNING: la tastiera non impara le parole battute qui (cognomi, termini
     * clinici, password) e non le propone in altre app. NO_ENTER_ACTION: l'Invio resta un a capo,
     * che Rust riconosce come Invio in ogni campo.
     */
    private static final int OPZIONI_TASTIERA = EditorInfo.IME_ACTION_NONE
            | EditorInfo.IME_FLAG_NO_ENTER_ACTION
            | EditorInfo.IME_FLAG_NO_FULLSCREEN
            | EditorInfo.IME_FLAG_NO_EXTRACT_UI
            | EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING;

    /**
     * L'inputType di ogni tipo. MULTI_LINE resta in tutti: GameTextInput, senza, filtra gli a capo
     * e manda l'Invio come azione dell'editor, che a Rust non arriva. Il testo ha correzioni e
     * maiuscole a inizio frase; le cifre la tastiera dei numeri; la password niente suggerimenti,
     * correzioni né maiuscole (cambierebbero la password).
     */
    private static int tipoDiInput(int tipo) {
        switch (tipo) {
            case TASTIERA_NUMERI:
                return InputType.TYPE_CLASS_NUMBER | InputType.TYPE_TEXT_FLAG_MULTI_LINE;
            case TASTIERA_PASSWORD:
                return InputType.TYPE_CLASS_TEXT
                        | InputType.TYPE_TEXT_VARIATION_PASSWORD
                        | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
                        | InputType.TYPE_TEXT_FLAG_MULTI_LINE;
            default:
                return InputType.TYPE_CLASS_TEXT
                        | InputType.TYPE_TEXT_FLAG_MULTI_LINE
                        | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT
                        | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES;
        }
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        // Editor di testo lungo. GameActivity legge questo EditorInfo dentro super.onCreate().
        EditorInfo info = getImeEditorInfo();
        info.inputType = tipoDiInput(TASTIERA_TESTO);
        info.imeOptions = OPZIONI_TASTIERA;
        info.actionId = EditorInfo.IME_ACTION_NONE;
        // Ricreata dopo che Android ha tolto il processo, o rilanciata dalle app recenti: l'Intent
        // è quello con cui era nata (un vecchio «Apri con» di WhatsApp), non una richiesta nuova,
        // e il primo take_open_request di Rust non deve riaprirlo saltando il recupero della Home.
        // Prima di super.onCreate(), che fa partire android_main; il componente resta, perché
        // GameActivity lo usa per trovare la libreria.
        if (savedInstanceState != null) {
            richiestaFoto = savedInstanceState.getInt(RICHIESTA_SALVATA, 0);
            int[] salvate = savedInstanceState.getIntArray(RICHIESTE_SALVATE);
            if (salvate != null && salvate.length == richiestaDellaFonte.length) {
                System.arraycopy(salvate, 0, richiestaDellaFonte, 0, salvate.length);
            }
        }
        Intent nata = getIntent();
        boolean dalleRecenti = nata != null && (nata.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0;
        if (nata != null && (savedInstanceState != null || dalleRecenti)) {
            Intent avvio = new Intent(Intent.ACTION_MAIN);
            avvio.setComponent(nata.getComponent());
            setIntent(avvio);
        }
        super.onCreate(savedInstanceState);

        // Nelle app recenti niente miniatura della pagina aperta (Android 13 e successivi).
        // FLAG_SECURE solo con la modalità riservata delle Impostazioni (tascabileRiservata):
        // spenta di base, perché gli screenshot servono per le prove e per mostrare un problema.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            setRecentsScreenshotEnabled(false);
        }

        // Altezza della tastiera anche durante l'animazione, per la barra di formato.
        if (mSurfaceView != null) {
            ViewCompat.setWindowInsetsAnimationCallback(mSurfaceView,
                    new WindowInsetsAnimationCompat.Callback(
                            WindowInsetsAnimationCompat.Callback.DISPATCH_MODE_CONTINUE_ON_SUBTREE) {
                        @NonNull
                        @Override
                        public WindowInsetsCompat onProgress(@NonNull WindowInsetsCompat insets,
                                @NonNull List<WindowInsetsAnimationCompat> running) {
                            sendInsets(insets, false);
                            return insets;
                        }
                    });
        }
    }

    /** La tastiera ha cambiato testo, selezione o composizione. */
    @Override
    public void stateChanged(State newState, boolean dismissed) {
        // Niente super.stateChanged: porterebbe lo stato anche ad android-activity, che lo copia
        // in un buffer da 64 KiB e lo rilegge per intero (un incolla enorme lo farebbe leggere
        // oltre la fine). winit lo ignora comunque: lo stato arriva a Rust solo da qui.
        nativeImeState(newState.text, newState.selectionStart, newState.selectionEnd,
                newState.composingRegionStart, newState.composingRegionEnd, imeVersion);
    }

    /**
     * Chiamato da Rust sul thread principale: nuovo testo per la tastiera.
     * Selezione in unità UTF-16 (indici di String Java).
     */
    public void tascabileSetIme(String text, int selStart, int selEnd, long version) {
        imeVersion = version;
        EditorInfo info = getImeEditorInfo();
        info.initialSelStart = selStart;
        info.initialSelEnd = selEnd;
        setTextInputState(new State(text, selStart, selEnd, -1, -1));
    }

    /**
     * Chiamato da Rust sul thread principale, quando il fuoco passa a un campo che vuole un'altra
     * tastiera (TipoTastiera): l'EditorInfo di GameTextInput cambia e la tastiera riparte con
     * restartInput (quello che fa InputConnection.restartInput). Un errore va nella diagnosi col
     * solo tipo dell'eccezione.
     */
    public void tascabileTipoTastiera(int tipo) {
        try {
            setImeEditorInfoFields(tipoDiInput(tipo), EditorInfo.IME_ACTION_NONE, OPZIONI_TASTIERA);
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            if (imm != null && mSurfaceView != null) {
                imm.restartInput(mSurfaceView);
            }
        } catch (RuntimeException e) {
            nativeDiagnosi("tastiera: tipo non cambiato (" + e.getClass().getSimpleName() + ")");
        }
    }

    @Override
    public WindowInsetsCompat onApplyWindowInsets(View v, WindowInsetsCompat insets) {
        WindowInsetsCompat result = super.onApplyWindowInsets(v, insets);
        sendInsets(insets, true);
        return result;
    }

    /**
     * Insets a Rust. finale: da onApplyWindowInsets, che prima di un'animazione della tastiera
     * dà già lo stato di fine animazione (documentazione di WindowInsetsAnimation.Callback
     * .onPrepare); se no è un frame dell'animazione (onProgress). La diagnosi scrive solo i primi.
     */
    private static void sendInsets(WindowInsetsCompat insets, boolean finale) {
        Insets bars = insets.getInsets(WindowInsetsCompat.Type.systemBars()
                | WindowInsetsCompat.Type.displayCutout());
        Insets ime = insets.getInsets(WindowInsetsCompat.Type.ime());
        boolean imeVisible = insets.isVisible(WindowInsetsCompat.Type.ime());
        nativeInsets(bars.left, bars.top, bars.right, bars.bottom, ime.bottom, imeVisible ? 1 : 0,
                finale ? 1 : 0);
    }

    /**
     * Chiamato da Rust sul thread di android_main: il nome vero del file di un "Apri con"
     * (OpenableColumns.DISPLAY_NAME), o null. Il nome non va mai nella diagnosi.
     */
    public String tascabileNomeUri(Uri uri) {
        if (uri == null || !"content".equals(uri.getScheme())) return null;
        String[] colonne = {OpenableColumns.DISPLAY_NAME};
        try (Cursor c = getContentResolver().query(uri, colonne, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (i >= 0 && !c.isNull(i)) return c.getString(i);
            }
        } catch (RuntimeException e) {
            nativeDiagnosi("apri con: nome del file non letto (" + e.getClass().getSimpleName() + ")");
        }
        return null;
    }

    /** Secondo "Apri con" mentre l'app è aperta (launchMode singleTask). */
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        nativeNewIntent();
    }

    /** Fino a quando sono stati segnalati i file di Documents/Tascabile, in millisecondi; 0 = mai. */
    private static volatile long segnalatiFinoA = 0;
    /** Quanti file al massimo in una segnalazione: i più recenti. */
    private static final int MASSIMO_SEGNALATI = 2000;

    /**
     * L'app lascia lo schermo (per un gestore di file, per il foglio di condivisione, per un'altra
     * app): i file nuovi di Documents/Tascabile si dicono ad Android. Dopo onPause non gira più
     * nessun frame, quindi si fa qui e non in Rust.
     */
    @Override
    protected void onPause() {
        super.onPause();
        segnalaIFileNuovi();
    }

    /** L'app non è più sullo schermo: da qui si conta quanto resta via. */
    @Override
    protected void onStop() {
        super.onStop();
        fuoriDa = SystemClock.elapsedRealtime();
    }

    /**
     * L'app torna sullo schermo. Se è stata via più di due minuti, un foglio di condivisione
     * rimasto aperto sopra di lei si chiude: col blocco acceso l'app si blocca solo quando
     * ritrova il fuoco, cioè quando quel foglio si chiude, e da lì il documento usciva ancora
     * (revisione dell'11/12). Senza un foglio aperto finishActivity non fa niente.
     */
    @Override
    protected void onStart() {
        super.onStart();
        if (fuoriDa != 0 && SystemClock.elapsedRealtime() - fuoriDa >= DURATA_FUORI) {
            finishActivity(RICHIESTA_CONDIVISIONE);
        }
        fuoriDa = 0;
    }

    /**
     * L'app torna sullo schermo. Se la copia negli appunti è scaduta mentre era via e nessuno l'ha
     * ancora svuotata (la sveglia di sistema può tardare: vedi programmaLaSvegliaDegliAppunti), si
     * svuota adesso (audit del 27/11, E5).
     */
    @Override
    protected void onResume() {
        super.onResume();
        if (appuntiDaSvuotare && SystemClock.elapsedRealtime() >= scadenzaAppunti) svuotaGliAppuntiSeSonoNostri();
    }

    /**
     * Dice ad Android i file di Documents/Tascabile scritti dall'ultima volta (la prima volta
     * tutti), perché li metta nel suo indice: senza, non tutti ci finiscono (sul telefono
     * dell'autore, il 10/11/2026, 7 su 22 mancavano) e le app che cercano i documenti passando
     * dall'indice non li trovano. La cartella si legge su un thread suo. Non si segnalano le
     * cartelle né i file nascosti, che sono i temporanei dei salvataggi. Alla diagnosi quanti
     * file, mai quali.
     */
    private void segnalaIFileNuovi() {
        final long da = segnalatiFinoA;
        final long adesso = System.currentTimeMillis();
        new Thread(() -> {
            try {
                File cartella = new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOCUMENTS), "Tascabile");
                File[] voci = cartella.listFiles();
                if (voci == null) return;
                List<File> nuovi = new ArrayList<>();
                for (File f : voci) {
                    if (f.isFile() && !f.getName().startsWith(".") && f.lastModified() > da) nuovi.add(f);
                }
                // Un minuto di margine: un file che si stava scrivendo adesso torna la prossima volta.
                segnalatiFinoA = adesso - 60_000;
                if (nuovi.isEmpty()) return;
                nuovi.sort((a, b) -> Long.compare(b.lastModified(), a.lastModified()));
                int quanti = Math.min(nuovi.size(), MASSIMO_SEGNALATI);
                String[] percorsi = new String[quanti];
                for (int i = 0; i < quanti; i++) percorsi[i] = nuovi.get(i).getAbsolutePath();
                MediaScannerConnection.scanFile(getApplicationContext(), percorsi, null, null);
                nativeDiagnosi("archivio: " + quanti + " file di Documents/Tascabile segnalati ad Android");
            } catch (RuntimeException e) {
                nativeDiagnosi("archivio: file non segnalati ad Android (" + e.getClass().getSimpleName() + ")");
            }
        }, "tascabile-indice").start();
    }

    /**
     * Chiamato da Rust sul thread principale: condivide un file col foglio di sistema.
     * Il file deve stare in getCacheDir()/condivisi/ (res/xml/percorsi_condivisi.xml).
     * Alla diagnosi va solo il tipo dell'errore: i messaggi delle eccezioni hanno il percorso.
     */
    public void tascabileCondividiFile(String percorso, String mime, String titolo) {
        try {
            Uri uri = FileProvider.getUriForFile(this, AUTORITA_CONDIVISIONE, new File(percorso));
            Intent invio = new Intent(Intent.ACTION_SEND);
            invio.setType(mime);
            invio.putExtra(Intent.EXTRA_STREAM, uri);
            // L'URI anche nel ClipData: Intent.createChooser copia ClipData e permesso nel
            // foglio di sistema, che così può leggere il file per l'anteprima, non solo l'app
            // scelta. Con il solo EXTRA_STREAM il permesso arriva soltanto a quest'ultima.
            invio.setClipData(ClipData.newRawUri(null, uri));
            invio.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            startActivityForResult(Intent.createChooser(invio, titolo), RICHIESTA_CONDIVISIONE);
        } catch (IllegalArgumentException e) {
            // Rust lo controlla già prima (righe::dentro_condivisi): se arriva qui, i due
            // controlli non vanno d'accordo.
            nativeDiagnosi("condividi file: fuori dalla cartella condivisi (IllegalArgumentException)");
        } catch (ActivityNotFoundException e) {
            nativeDiagnosi("condividi file: nessuna app per condividere (ActivityNotFoundException)");
        }
    }

    /**
     * Quanti file al più si condividono insieme: lo stesso tetto del Rust (CONDIVISI_AL_MASSIMO
     * in crates/platform/src/lib.rs), che li prepara.
     */
    private static final int MASSIMO_CONDIVISI = 50;

    /**
     * Chiamato da Rust sul thread principale: condivide più file insieme col foglio di sistema
     * (ACTION_SEND_MULTIPLE). Il Rust li ha copiati in una sottocartella nuova di
     * getCacheDir()/condivisi/; qui ognuno si ricontrolla sul percorso vero (coi collegamenti
     * risolti), come per la stampa, e se uno sta fuori non parte niente. Gli URI vanno anche nel
     * ClipData, come per un file solo: così il permesso di lettura arriva anche al foglio di
     * sistema, non solo all'app scelta. Il tipo è quello comune ai file (tipoComune). Alla
     * diagnosi solo il tipo dell'errore: i messaggi delle eccezioni hanno il percorso.
     */
    public void tascabileCondividiTanti(String[] percorsi, String titolo) {
        if (percorsi == null || percorsi.length == 0 || percorsi.length > MASSIMO_CONDIVISI) {
            nativeDiagnosi("condividi più file: numero di file fuori dal tetto, rifiutata");
            return;
        }
        try {
            File condivisi = condivisi();
            ArrayList<Uri> elenco = new ArrayList<>();
            String tipo = null;
            for (String p : percorsi) {
                File vero = dentroCondivisi(condivisi, new File(p));
                if (vero == null) {
                    nativeDiagnosi("condividi più file: fuori dalla cartella condivisi, rifiutata");
                    return;
                }
                Uri u = FileProvider.getUriForFile(this, AUTORITA_CONDIVISIONE, vero);
                elenco.add(u);
                tipo = tipoComune(tipo, getContentResolver().getType(u));
            }
            Intent invio = new Intent(Intent.ACTION_SEND_MULTIPLE);
            invio.setType(tipo);
            invio.putParcelableArrayListExtra(Intent.EXTRA_STREAM, elenco);
            ClipData clip = ClipData.newRawUri(null, elenco.get(0));
            for (int i = 1; i < elenco.size(); i++) clip.addItem(new ClipData.Item(elenco.get(i)));
            invio.setClipData(clip);
            invio.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            startActivityForResult(Intent.createChooser(invio, titolo), RICHIESTA_CONDIVISIONE);
        } catch (IllegalArgumentException e) {
            nativeDiagnosi("condividi più file: rifiutata dal FileProvider (IllegalArgumentException)");
        } catch (ActivityNotFoundException e) {
            nativeDiagnosi("condividi più file: nessuna app per condividere (ActivityNotFoundException)");
        }
    }

    /**
     * Il tipo che va bene per tutti i file condivisi insieme, aggiungendone uno di tipo `nuovo`
     * a quelli di tipo `finora` (null all'inizio): lo stesso tipo se è uguale; per due immagini
     * diverse "image/" seguito dall'asterisco; altrimenti l'asterisco da tutte e due le parti
     * della barra, cioè qualunque file. Un tipo sconosciuto conta come application/octet-stream.
     */
    private static String tipoComune(String finora, String nuovo) {
        if (nuovo == null) nuovo = "application/octet-stream";
        if (finora == null || finora.equals(nuovo)) return nuovo;
        int barra = finora.indexOf('/');
        if (barra > 0 && nuovo.startsWith(finora.substring(0, barra + 1))) return finora.substring(0, barra) + "/*";
        return "*/*";
    }

    /**
     * Chiamato da Rust (segnala_ad_android) alla fine di un lavoro sui file: i file nuovi,
     * spostati o eliminati vanno all'indice di Android, che mette i nuovi e toglie la voce di
     * quelli che non ci sono più (piano del gestore dei file, regola 4; che lo faccia anche per un
     * file eliminato è da provare sul telefono). Come segnalaIFileNuovi, su un thread suo. Quanti
     * li dice già il Rust; alla diagnosi qui solo il tipo di un errore, mai i file.
     */
    public void tascabileSegnala(String[] percorsi) {
        if (percorsi == null || percorsi.length == 0) return;
        final String[] daSegnalare = percorsi.clone();
        final Context contesto = getApplicationContext();
        new Thread(() -> {
            try {
                MediaScannerConnection.scanFile(contesto, daSegnalare, null, null);
            } catch (RuntimeException e) {
                nativeDiagnosi("segnala: non riuscito (" + e.getClass().getSimpleName() + ")");
            }
        }, "tascabile-segnala").start();
    }

    /**
     * Chiamato da Rust sul thread principale: stampa con la stampa di sistema un PDF già pronto in
     * getCacheDir()/condivisi/. Il PDF lo ha fatto il Rust (stampa del motore, Word, Slide): qui si
     * consegna e basta. Guida di Android «Print custom documents» (training/printing/custom-docs):
     * l'app produce il PDF e lo passa con PrintManager e un PrintDocumentAdapter; i metodi
     * dell'adattatore girano sul thread principale, il lavoro lungo va altrove. Il nome del lavoro
     * è il nome del documento: resta nella coda di stampa del telefono, ed è giusto così. Il file
     * si cancella a fine stampa (onFinish) o se la stampa non parte. Alla diagnosi solo il tipo
     * degli errori: i messaggi delle eccezioni possono avere il percorso.
     */
    public void tascabileStampa(String percorso, String nome) {
        // Solo i PDF preparati dal Rust in cache/condivisi/: lo controlla già il Rust, qui di nuovo
        // sui percorsi veri (collegamenti risolti), prima di leggerlo e poi cancellarlo (controllo
        // di Neon del 9/12/2026). Da qui in poi si usa solo il file vero, quello che ha passato il
        // controllo: prima si controllava il percorso vero e si cancellava quello arrivato.
        File condivisi = condivisi();
        File file = dentroCondivisi(condivisi, new File(percorso));
        if (file == null) {
            nativeDiagnosi("stampa: fuori dalla cartella condivisi, rifiutata");
            return;
        }
        try {
            PrintManager stampa = (PrintManager) getSystemService(Context.PRINT_SERVICE);
            if (stampa == null) {
                nativeDiagnosi("stampa: il telefono non ha la stampa di sistema");
                buttaIlCondiviso(file, condivisi);
                return;
            }
            stampa.print(nome, new AdattatoreStampa(file, condivisi, nome), null);
        } catch (RuntimeException e) {
            nativeDiagnosi("stampa: non partita (" + e.getClass().getSimpleName() + ")");
            buttaIlCondiviso(file, condivisi);
        }
    }

    /** getCacheDir()/condivisi/ coi collegamenti risolti, o null se non si riesce a leggerla. */
    private File condivisi() {
        try {
            return new File(getCacheDir(), "condivisi").getCanonicalFile();
        } catch (IOException e) {
            return null;
        }
    }

    /** Il file vero (coi collegamenti risolti) se sta dentro `condivisi`; se no null. */
    private static File dentroCondivisi(File condivisi, File file) {
        if (condivisi == null) return null;
        try {
            File vero = file.getCanonicalFile();
            return vero.getPath().startsWith(condivisi.getPath() + File.separator) ? vero : null;
        } catch (IOException e) {
            return null;
        }
    }

    /**
     * Toglie un file preparato in `condivisi` che non serve più, e la sua sottocartella se resta
     * vuota (delete non tocca le piene). La cartella si toglie solo se è figlia di `condivisi`:
     * mai una cartella qualunque. `file` è già quello vero (dentroCondivisi).
     */
    private static void buttaIlCondiviso(File file, File condivisi) {
        if (!file.delete() && file.exists()) {
            nativeDiagnosi("stampa: file temporaneo non cancellato, lo toglie la pulizia");
        }
        File cartella = file.getParentFile();
        if (cartella != null && condivisi.equals(cartella.getParentFile())) {
            cartella.delete();
        }
    }

    /**
     * L'adattatore della stampa di sistema per un PDF già fatto: lo copia dove la stampa lo chiede e
     * lo cancella alla fine. Le pagine scelte nella finestra di stampa le toglie il sistema: qui si
     * scrivono tutte e si risponde PageRange.ALL_PAGES. Le pagine le conta il sistema
     * (PAGE_COUNT_UNKNOWN): niente lettura del PDF sul thread principale.
     */
    private static final class AdattatoreStampa extends PrintDocumentAdapter {
        private final File file;
        private final File condivisi;
        private final String nome;
        private final Handler principale = new Handler(Looper.getMainLooper());
        /** Il thread che sta copiando il PDF verso la stampa, se c'è. Solo thread principale. */
        private Thread copia;
        /** La stampa è finita (onFinish): il thread che copia smette e non risponde più. */
        private volatile boolean finita;

        AdattatoreStampa(File file, File condivisi, String nome) {
            this.file = file;
            this.condivisi = condivisi;
            this.nome = nome;
        }

        @Override
        public void onLayout(PrintAttributes prima, PrintAttributes adesso, CancellationSignal annulla,
                             LayoutResultCallback esito, Bundle extra) {
            if (annulla.isCanceled()) {
                esito.onLayoutCancelled();
                return;
            }
            String titolo = nome.toLowerCase(java.util.Locale.ROOT).endsWith(".pdf") ? nome : nome + ".pdf";
            PrintDocumentInfo info = new PrintDocumentInfo.Builder(titolo)
                    .setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT)
                    .setPageCount(PrintDocumentInfo.PAGE_COUNT_UNKNOWN)
                    .build();
            // Il PDF è già fatto: cambia solo alla prima impaginazione, le scelte dopo (foglio,
            // verso) le adatta il sistema, e così non chiede di riscriverlo.
            esito.onLayoutFinished(info, prima == null);
        }

        @Override
        public void onWrite(PageRange[] quali, ParcelFileDescriptor destinazione, CancellationSignal annulla,
                            WriteResultCallback esito) {
            Thread lavoro = new Thread(() -> {
                // Prima si copia e si chiudono i file, poi si risponde al sistema, sul thread
                // principale. Qualunque errore diventa onWriteFailed, mai un'app che si chiude.
                String errore = null;
                boolean fermata = false;
                try (InputStream da = new FileInputStream(file);
                     OutputStream a = new FileOutputStream(destinazione.getFileDescriptor())) {
                    byte[] pezzo = new byte[64 * 1024];
                    int letti;
                    while ((letti = da.read(pezzo)) > 0) {
                        if (annulla.isCanceled() || finita || Thread.currentThread().isInterrupted()) {
                            fermata = true;
                            break;
                        }
                        a.write(pezzo, 0, letti);
                    }
                } catch (IOException | RuntimeException e) {
                    // Una copia interrotta da chi ha annullato o chiuso la stampa non è un errore.
                    if (annulla.isCanceled() || finita) {
                        fermata = true;
                    } else {
                        errore = e.getClass().getSimpleName();
                        nativeDiagnosi("stampa: file non copiato (" + errore + ")");
                    }
                }
                final String fallita = errore;
                final boolean annullata = fermata;
                principale.post(() -> {
                    if (finita) return;
                    if (fallita != null) {
                        esito.onWriteFailed(fallita);
                    } else if (annullata) {
                        esito.onWriteCancelled();
                    } else {
                        esito.onWriteFinished(new PageRange[] { PageRange.ALL_PAGES });
                    }
                });
            }, "stampa");
            copia = lavoro;
            // Chi annulla la stampa ferma la copia anche se è ferma ad aspettare: come fa la
            // stampa dei file di Android (PrintFileDocumentAdapter), che interrompe il suo thread.
            annulla.setOnCancelListener(lavoro::interrupt);
            lavoro.start();
        }

        @Override
        public void onFinish() {
            // Il thread che copia, se gira ancora, smette e non risponde più al sistema: il file
            // gli sparisce da sotto (lo aveva già aperto, quindi nessun errore).
            finita = true;
            if (copia != null) {
                copia.interrupt();
            }
            buttaIlCondiviso(file, condivisi);
        }
    }

    /**
     * Chiamato da Rust sul thread principale: «Apri con un'altra app» (0.12.0). Dà un file della
     * memoria condivisa a un'altra app, in sola lettura e solo per questa apertura
     * (FLAG_GRANT_READ_URI_PERMISSION su un indirizzo content:// di ProviderApriFuori). Con
     * scegli parte l'elenco delle app, senza Tascabile; senza, l'app solita per quel tipo di
     * file. Il percorso arriva già controllato dal Rust (file_da_aprire_fuori in
     * crates/platform/src/lib.rs); qui il controllo si ripete sul percorso vero: un file, dentro
     * la memoria condivisa, in nessuna cartella nascosta. L'altra app parte con
     * startActivityForResult e il codice dei fogli di condivisione, così si chiude anche lei se
     * l'app resta via più di due minuti. Alla diagnosi mai il nome né il percorso.
     */
    public void tascabileApriConAltraApp(String percorso, boolean scegli, String titolo, String nessunaApp) {
        try {
            File file = fileDaAprireFuori(new File(percorso));
            if (file == null) {
                nativeDiagnosi("apri fuori: rifiutato dal controllo del Java");
                return;
            }
            Uri uri = FileProvider.getUriForFile(this, AUTORITA_APRI_FUORI, file);
            String tipo = tipoDalNome(file.getName());
            Intent vista = new Intent(Intent.ACTION_VIEW);
            vista.setDataAndType(uri, tipo);
            // L'URI anche nel ClipData, come per la condivisione: l'elenco delle app riceve il
            // permesso di lettura insieme all'app scelta.
            vista.setClipData(ClipData.newRawUri(null, uri));
            vista.setFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            // Senza un tipo che Android conosce («*/*») un'app solita non c'è, e a un Intent così
            // risponde ogni app che dichiara un tipo qualsiasi, Tascabile compreso: parte l'elenco,
            // da cui Tascabile è tolto, così il file non torna a un'attività di Tascabile.
            // E se l'app solita per quel tipo fosse proprio Tascabile (un'estensione che il
            // telefono associa a un tipo dei suoi filtri), parte l'elenco lo stesso.
            if (scegli || "*/*".equals(tipo) || rispondeTascabile(vista)) {
                Intent elenco = Intent.createChooser(vista, titolo);
                elenco.putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, new ComponentName[] {
                    new ComponentName(this, MainActivity.class), new ComponentName(this, ApriConActivity.class)
                });
                startActivityForResult(elenco, RICHIESTA_CONDIVISIONE);
            } else {
                startActivityForResult(vista, RICHIESTA_CONDIVISIONE);
            }
        } catch (ActivityNotFoundException e) {
            nativeDiagnosi("apri fuori: nessuna app per aprirlo (ActivityNotFoundException)");
            Toast.makeText(this, nessunaApp, Toast.LENGTH_LONG).show();
        } catch (IllegalArgumentException e) {
            // Il fornitore non conosce il percorso: i controlli del Rust e del Java non vanno
            // d'accordo con res/xml/percorsi_apri_fuori.xml.
            nativeDiagnosi("apri fuori: fuori dalla memoria condivisa (IllegalArgumentException)");
        } catch (RuntimeException e) {
            nativeDiagnosi("apri fuori: non aperto (" + e.getClass().getSimpleName() + ")");
        }
    }

    /**
     * A questo Intent risponderebbe un'attività di Tascabile: allora si fa scegliere, senza
     * Tascabile nell'elenco. Le proprie attività l'app le vede sempre; se risponde un'altra app
     * (o Android non lo dice) la risposta è no.
     */
    private boolean rispondeTascabile(Intent vista) {
        try {
            ResolveInfo chi = getPackageManager().resolveActivity(vista, PackageManager.MATCH_DEFAULT_ONLY);
            return chi != null && chi.activityInfo != null && getPackageName().equals(chi.activityInfo.packageName);
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** Le estensioni dei pacchetti di app, come ESTENSIONI_PACCHETTO nel Rust: non si danno a un'altra app. */
    private static final String[] ESTENSIONI_PACCHETTO = {".apk", ".apks", ".apkm", ".xapk"};

    /**
     * Il file vero (coi collegamenti risolti) se si può dare a un'altra app: un file che non è
     * un collegamento, dentro la memoria condivisa del telefono, in nessuna cartella nascosta e
     * non nascosto lui, e che non è un pacchetto di app. Altrimenti null. Lo stesso controllo di
     * file_da_aprire_fuori del Rust (crates/platform/src/lib.rs), ripetuto qui perché fra quel
     * controllo e questa chiamata un'altra app può avere cambiato il file.
     */
    private static File fileDaAprireFuori(File file) {
        try {
            if (java.nio.file.Files.isSymbolicLink(file.toPath())) return null;
            File vero = file.getCanonicalFile();
            String radice = Environment.getExternalStorageDirectory().getCanonicalPath();
            String p = vero.getPath();
            if (!vero.isFile() || !p.startsWith(radice + File.separator)) return null;
            for (String pezzo : p.substring(radice.length() + 1).split(File.separator)) {
                if (pezzo.startsWith(".")) return null;
            }
            // L'estensione si guarda dopo aver tolto in fondo al nome i punti e gli spazi, come
            // nel Rust: «gioco.apk.» è un pacchetto lo stesso.
            String nome = vero.getName().toLowerCase(Locale.ROOT).replaceAll("[. ]+$", "");
            for (String estensione : ESTENSIONI_PACCHETTO) {
                if (nome.endsWith(estensione)) return null;
            }
            return vero;
        } catch (IOException | RuntimeException e) {
            return null;
        }
    }

    /** Il tipo MIME che Android dà all'estensione del nome; senza un'estensione che conosce, qualsiasi. */
    private static String tipoDalNome(String nome) {
        int punto = nome.lastIndexOf('.');
        if (punto > 0 && punto + 1 < nome.length()) {
            String tipo = MimeTypeMap.getSingleton().getMimeTypeFromExtension(nome.substring(punto + 1).toLowerCase(Locale.ROOT));
            if (tipo != null) return tipo;
        }
        return "*/*";
    }

    /**
     * Chiamato da Rust sul thread principale: apre un link esterno di un PDF (pagina web o mail,
     * già controllato e confermato in Rust) nell'app di sistema che lo sa aprire, di solito il
     * browser: la pagina la apre un'altra app (la rete di Tascabile serve solo al timestamp).
     * Solo app che si dichiarano apribili da un link (CATEGORY_BROWSABLE). Alla diagnosi mai
     * l'indirizzo.
     */
    public void tascabileApriIndirizzo(String indirizzo) {
        try {
            Intent vista = new Intent(Intent.ACTION_VIEW, Uri.parse(indirizzo));
            vista.addCategory(Intent.CATEGORY_BROWSABLE);
            startActivity(vista);
        } catch (ActivityNotFoundException e) {
            nativeDiagnosi("link esterno: nessuna app per aprirlo (ActivityNotFoundException)");
        } catch (RuntimeException e) {
            nativeDiagnosi("link esterno: non aperto (" + e.getClass().getSimpleName() + ")");
        }
    }

    /**
     * Il primo file della richiesta: getCacheDir()/foto/scelte-richiesta/pagina-1 (crate
     * platform, file_della_pagina), con la sua cartella. La fotocamera ci scrive tramite il
     * FileProvider (res/xml/percorsi_condivisi.xml); un'immagine o un PDF scelto si copia lì.
     * Rust lo legge e lo cancella.
     */
    private File fileDellaRichiesta(int richiesta) {
        File cartella = cartellaDellaRichiesta(richiesta);
        cartella.mkdirs();
        return new File(cartella, "pagina-1");
    }

    /**
     * Chiamato da Rust sul thread principale: una foto, ognuna nella cartella della sua richiesta
     * (cartellaDellaRichiesta). Fonte 0: la fotocamera di sistema (ACTION_IMAGE_CAPTURE), che
     * scrive nel primo file; Tascabile non chiede il permesso della fotocamera (senza dichiararlo,
     * l'Intent non lo vuole). Fonte 1: un'immagine scelta (ACTION_GET_CONTENT), copiata lì. Fonte
     * 2: un PDF scelto (ACTION_GET_CONTENT, application/pdf) da unire, copiato lì. Fonte 3: le
     * foto delle pagine di una scansione, anche più d'una (EXTRA_ALLOW_MULTIPLE), copiate nei file
     * pagina-1, pagina-2… nell'ordine. L'esito a Rust con nativeFotoFirma: la richiesta, l'esito
     * (per la fonte 3 quante foto) e quante ne erano state scelte; alla diagnosi solo il tipo
     * dell'errore.
     */
    public void tascabileFotoFirma(int fonte, int richiesta) {
        richiestaFoto = richiesta;
        if (fonte >= 0 && fonte < richiestaDellaFonte.length) richiestaDellaFonte[fonte] = richiesta;
        try {
            if (fonte == 0) {
                Uri uri = FileProvider.getUriForFile(this, AUTORITA_CONDIVISIONE, fileDellaRichiesta(richiesta));
                Intent scatta = new Intent(MediaStore.ACTION_IMAGE_CAPTURE);
                scatta.putExtra(MediaStore.EXTRA_OUTPUT, uri);
                // Come nella condivisione: il permesso anche dal ClipData, per l'app della foto.
                scatta.setClipData(ClipData.newRawUri(null, uri));
                scatta.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION | Intent.FLAG_GRANT_READ_URI_PERMISSION);
                startActivityForResult(scatta, RICHIESTA_FOTO);
            } else if (fonte == 2) {
                Intent scegli = new Intent(Intent.ACTION_GET_CONTENT);
                scegli.setType("application/pdf");
                scegli.addCategory(Intent.CATEGORY_OPENABLE);
                startActivityForResult(scegli, RICHIESTA_PDF);
            } else if (fonte == 3) {
                Intent scegli = new Intent(Intent.ACTION_GET_CONTENT);
                scegli.setType("image/*");
                scegli.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"image/jpeg", "image/png"});
                scegli.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                scegli.addCategory(Intent.CATEGORY_OPENABLE);
                startActivityForResult(scegli, RICHIESTA_IMMAGINI);
            } else {
                Intent scegli = new Intent(Intent.ACTION_GET_CONTENT);
                scegli.setType("image/*");
                scegli.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"image/jpeg", "image/png"});
                scegli.addCategory(Intent.CATEGORY_OPENABLE);
                startActivityForResult(scegli, RICHIESTA_IMMAGINE);
            }
        } catch (ActivityNotFoundException e) {
            nativeDiagnosi("foto della firma: nessuna app (ActivityNotFoundException)");
            cancellaCartella(cartellaDellaRichiesta(richiesta));
            nativeFotoFirma(richiesta, -1, 0);
        } catch (RuntimeException e) {
            nativeDiagnosi("foto della firma: non chiesta (" + e.getClass().getSimpleName() + ")");
            cancellaCartella(cartellaDellaRichiesta(richiesta));
            nativeFotoFirma(richiesta, -1, 0);
        }
    }

    @Override
    protected void onSaveInstanceState(@NonNull Bundle outState) {
        super.onSaveInstanceState(outState);
        outState.putInt(RICHIESTA_SALVATA, richiestaFoto);
        outState.putIntArray(RICHIESTE_SALVATE, richiestaDellaFonte.clone());
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        int fonte = requestCode - RICHIESTA_FOTO;
        if (fonte < 0 || fonte >= richiestaDellaFonte.length) return;
        // Il numero con cui è partita questa fonte, non quello di adesso: se nel frattempo è
        // partita un'altra richiesta, Rust lascia questo esito e butta la sua cartella.
        final int richiesta = richiestaDellaFonte[fonte];
        if (requestCode == RICHIESTA_FOTO) {
            boolean pronta = resultCode == RESULT_OK && fileDellaRichiesta(richiesta).length() > 0;
            if (!pronta) cancellaCartella(cartellaDellaRichiesta(richiesta));
            nativeFotoFirma(richiesta, pronta ? 1 : 0, 1);
        } else if (requestCode == RICHIESTA_IMMAGINE || requestCode == RICHIESTA_PDF) {
            Uri uri = data == null ? null : data.getData();
            if (resultCode != RESULT_OK || uri == null) {
                nativeFotoFirma(richiesta, 0, 0);
                return;
            }
            long massimo = requestCode == RICHIESTA_PDF ? MASSIMO_PDF : MASSIMO_IMMAGINE;
            // La copia su un thread suo: il file può venire da una cartella in rete.
            new Thread(() -> {
                boolean copiata = copia(uri, fileDellaRichiesta(richiesta), massimo);
                if (!copiata) cancellaCartella(cartellaDellaRichiesta(richiesta));
                nativeFotoFirma(richiesta, copiata ? 1 : -1, 1);
            }, "tascabile-foto").start();
        } else if (requestCode == RICHIESTA_IMMAGINI) {
            // Più foto scelte arrivano nel ClipData; una sola, a volte, solo in getData.
            List<Uri> scelte = new ArrayList<>();
            int tutte = 0;
            if (resultCode == RESULT_OK && data != null) {
                ClipData clip = data.getClipData();
                if (clip != null) {
                    for (int i = 0; i < clip.getItemCount(); i++) {
                        Uri u = clip.getItemAt(i).getUri();
                        if (u == null) continue;
                        tutte++;
                        if (scelte.size() < MASSIMO_PAGINE) scelte.add(u);
                    }
                } else if (data.getData() != null) {
                    scelte.add(data.getData());
                    tutte = 1;
                }
            }
            if (scelte.isEmpty()) {
                nativeFotoFirma(richiesta, 0, 0);
                return;
            }
            final int quante = tutte;
            new Thread(() -> nativeFotoFirma(richiesta, copiaPagine(scelte, richiesta), quante), "tascabile-foto").start();
        }
    }

    /**
     * L'autorità è di un fornitore di Tascabile: il nome del pacchetto, o quel nome seguito da un
     * punto e altro, senza badare alle maiuscole. Come autorita_nostra nel Rust
     * (crates/platform/src/lib.rs).
     */
    static boolean autoritaNostra(String autorita) {
        String a = autorita.toLowerCase(Locale.ROOT);
        return a.equals("it.tascabile.app") || a.startsWith("it.tascabile.app.");
    }

    /**
     * Copia il file scelto (un'immagine o un PDF) in file, fino a massimo byte: vero se è
     * riuscita; se no il file se ne va.
     */
    private boolean copia(Uri uri, File file, long massimo) {
        // Solo i content:// di altre app, come per «Apri con»: un'app scelta come galleria potrebbe
        // rispondere con un file:// o col nostro FileProvider e farci copiare un nostro file privato
        // (revisione del 31/10, punto 5). getAuthority() è già decodificata. Un'autorità con
        // l'utente davanti («0@it.tascabile.app.condivisione») è la nostra lo stesso, e Android
        // toglie l'utente prima di aprirla: un'autorità con la «@» non si accetta mai (revisione
        // del 3/11, B1).
        // Giro di audit 6 del 13/12: nostra è ogni autorità di Tascabile, non solo quella della
        // condivisione. Il fornitore di «Apri con un'altra app» arriva a tutta la memoria del
        // telefono, e l'app lo apre con la sua identità.
        String autorita = uri == null ? null : uri.getAuthority();
        if (uri == null || !"content".equals(uri.getScheme()) || autorita == null || autorita.indexOf('@') >= 0
                || autoritaNostra(autorita)) {
            file.delete();
            return false;
        }
        try (InputStream in = getContentResolver().openInputStream(uri);
             OutputStream out = new FileOutputStream(file)) {
            if (in == null) throw new IOException();
            byte[] pezzo = new byte[64 * 1024];
            long letti = 0;
            int n;
            while ((n = in.read(pezzo)) > 0) {
                letti += n;
                if (letti > massimo) throw new IOException();
                out.write(pezzo, 0, n);
            }
            return true;
        } catch (IOException | RuntimeException e) {
            nativeDiagnosi("file scelto: non copiato (" + e.getClass().getSimpleName() + ")");
            file.delete();
            return false;
        }
    }

    /**
     * La cartella delle foto della richiesta: getCacheDir()/foto/scelte-richiesta/ (crate
     * platform, cartella_delle_scelte). Una cartella per richiesta: due richieste non scrivono
     * mai sugli stessi file. Rust legge le foto e le cancella.
     */
    private File cartellaDellaRichiesta(int richiesta) {
        return new File(new File(getCacheDir(), "foto"), "scelte-" + richiesta);
    }

    /**
     * Copia le foto scelte per la scansione nei file pagina-1, pagina-2… della cartella della
     * richiesta, nell'ordine della scelta, saltando quelle che non si leggono: quante sono, o -1
     * se nessuna (e la cartella se ne va). Se nel frattempo è partita un'altra richiesta, questa
     * non serve più: si ferma e cancella quello che ha copiato.
     */
    private int copiaPagine(List<Uri> scelte, int richiesta) {
        File cartella = cartellaDellaRichiesta(richiesta);
        cartella.mkdirs();
        int copiate = 0;
        for (Uri uri : scelte) {
            if (richiesta != richiestaFoto) {
                cancellaCartella(cartella);
                return -1;
            }
            if (copia(uri, new File(cartella, "pagina-" + (copiate + 1)), MASSIMO_IMMAGINE)) copiate++;
        }
        if (copiate == 0) cancellaCartella(cartella);
        return copiate > 0 ? copiate : -1;
    }

    /** Una cartella di foto, coi suoi file. */
    private static void cancellaCartella(File cartella) {
        File[] dentro = cartella.listFiles();
        if (dentro != null) {
            for (File f : dentro) f.delete();
        }
        cartella.delete();
    }

    /** Chiamato da Rust sul thread principale: condivide un testo (per esempio la diagnosi). */
    public void tascabileCondividiTesto(String testo, String titolo) {
        Intent invio = new Intent(Intent.ACTION_SEND);
        invio.setType("text/plain");
        invio.putExtra(Intent.EXTRA_TEXT, testo);
        // Oggetto per chi la manda per posta.
        invio.putExtra(Intent.EXTRA_SUBJECT, titolo);
        try {
            startActivityForResult(Intent.createChooser(invio, titolo), RICHIESTA_CONDIVISIONE);
        } catch (ActivityNotFoundException e) {
            nativeDiagnosi("condividi testo: nessuna app per condividere (ActivityNotFoundException)");
        }
    }

    /** Appunti di sistema (egui su Android ha solo appunti interni all'app). Thread principale. */
    public void tascabileCopy(String testo) {
        ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
        if (cm == null) {
            nativeDiagnosi("appunti: servizio assente, niente copiato");
            return;
        }
        ClipData clip = ClipData.newPlainText("Tascabile", testo);
        // Contenuto sensibile: da Android 13 l'anteprima degli appunti che compare dopo la copia
        // non mostra il testo, che può essere quello di un documento clinico. È la chiave di
        // ClipDescription.EXTRA_IS_SENSITIVE (API 33), scritta per esteso perché la costante non
        // c'è prima della 13; le versioni prima della 13 la ignorano. setExtras è dell'API 24.
        PersistableBundle extra = new PersistableBundle();
        extra.putBoolean("android.content.extra.IS_SENSITIVE", true);
        segnoAppunti = new java.security.SecureRandom().nextLong();
        extra.putLong(SEGNO_APPUNTI, segnoAppunti);
        clip.getDescription().setExtras(extra);
        cm.setPrimaryClip(clip);
        appuntiDaSvuotare = true;
        processoDellaCopia = true;
        scadenzaAppunti = SystemClock.elapsedRealtime() + DURATA_APPUNTI;
        principale.removeCallbacks(svuotaAppunti);
        principale.postDelayed(svuotaAppunti, DURATA_APPUNTI);
        programmaLaSvegliaDegliAppunti();
    }

    /**
     * La copia resta negli appunti al più due minuti, il tempo di incollarla in un'altra app: poi
     * chiunque li legga (un'app in primo piano, la tastiera) vedrebbe il testo di un documento
     * (revisione del 31/10, punto 6). In primo piano si controlla che sia ancora la nostra copia;
     * in secondo piano Android non lo lascia vedere e si svuota lo stesso, come fanno i gestori di
     * password.
     *
     * Audit del 27/11, E5: a contare i due minuti sono in tre. Il timer dell'app, che vale finché
     * l'app è viva e il telefono è sveglio (il suo orologio si ferma quando il telefono dorme); una
     * sveglia di sistema, che conta anche il sonno e resta se il processo muore; e il ritorno
     * nell'app (onResume). Chi arriva per primo svuota e ferma gli altri.
     */
    private static final long DURATA_APPUNTI = 2 * 60 * 1000;
    private static final String SEGNO_APPUNTI = "it.tascabile.app.segno";
    private final Handler principale = new Handler(Looper.getMainLooper());
    private volatile long segnoAppunti;
    /** C'è una nostra copia negli appunti che nessuno ha ancora svuotato. */
    private static volatile boolean appuntiDaSvuotare;
    /** La copia l'ha fatta questo processo: se è falso, il processo è rinato dopo la copia. */
    private static volatile boolean processoDellaCopia;
    /** Quando scade la copia, sull'orologio che conta anche il sonno (SystemClock.elapsedRealtime). */
    private static volatile long scadenzaAppunti;
    private final Runnable svuotaAppunti = this::svuotaGliAppuntiSeSonoNostri;

    /**
     * Svuota gli appunti se la copia è ancora la nostra, una volta sola: una seconda svuotata, più
     * tardi, cancellerebbe quello che la persona ha copiato nel frattempo da un'altra app. Thread
     * principale.
     */
    private void svuotaGliAppuntiSeSonoNostri() {
        if (!appuntiDaSvuotare) return;
        appuntiDaSvuotare = false;
        principale.removeCallbacks(svuotaAppunti);
        fermaLaSvegliaDegliAppunti();
        ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
        if (cm == null) return;
        ClipDescription d = cm.getPrimaryClipDescription();
        if (d != null && (d.getExtras() == null || d.getExtras().getLong(SEGNO_APPUNTI, 0) != segnoAppunti)) return;
        cm.clearPrimaryClip();
    }

    /**
     * La sveglia di sistema che svuota gli appunti fra due minuti. Sull'orologio che conta anche il
     * sonno del telefono, ma senza svegliarlo: se dorme, suona appena si riaccende, e fino ad
     * allora nessuno legge gli appunti. Non è esatta, quindi non chiede permessi: Android può
     * farla tardare un poco. Una copia nuova sposta la sveglia (stesso PendingIntent).
     */
    private void programmaLaSvegliaDegliAppunti() {
        AlarmManager sveglie = (AlarmManager) getSystemService(ALARM_SERVICE);
        if (sveglie == null) return;
        PendingIntent chi = PendingIntent.getBroadcast(this, 0, new Intent(this, SvuotaAppunti.class),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        sveglie.set(AlarmManager.ELAPSED_REALTIME, SystemClock.elapsedRealtime() + DURATA_APPUNTI, chi);
    }

    /** Toglie la sveglia degli appunti, se c'è: ha già svuotato qualcun altro. */
    private void fermaLaSvegliaDegliAppunti() {
        AlarmManager sveglie = (AlarmManager) getSystemService(ALARM_SERVICE);
        if (sveglie == null) return;
        PendingIntent chi = PendingIntent.getBroadcast(this, 0, new Intent(this, SvuotaAppunti.class),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_NO_CREATE);
        if (chi != null) sveglie.cancel(chi);
    }

    /**
     * Riceve la sveglia degli appunti (non esportato: la manda solo Android per conto nostro).
     * Arriva anche con l'app in sottofondo e anche se il processo è morto dopo la copia: in quel
     * caso Android lo fa rinascere per consegnarla. Se a svuotare ci ha già pensato questo
     * processo, non fa niente. Con l'app in primo piano controlla che la copia sia nostra; in
     * sottofondo Android non lo lascia vedere e si svuota lo stesso.
     */
    public static class SvuotaAppunti extends BroadcastReceiver {
        @Override
        public void onReceive(Context contesto, Intent intento) {
            if (!appuntiDaSvuotare && processoDellaCopia) return;
            appuntiDaSvuotare = false;
            ClipboardManager cm = (ClipboardManager) contesto.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm == null) return;
            ClipDescription d = cm.getPrimaryClipDescription();
            if (d != null && (d.getExtras() == null || !d.getExtras().containsKey(SEGNO_APPUNTI))) return;
            cm.clearPrimaryClip();
        }
    }

    /** Al più tanti caratteri incollati: un testo vero, non un file. */
    private static final int MASSIMO_INCOLLA = 1_000_000;

    /**
     * Testo degli appunti, o null. Chiamato da Rust sul thread di android_main, che aspetta la
     * risposta: getPrimaryClip è una chiamata Binder e non vuole un Looper (l'Handler del
     * ClipboardManager è quello del thread principale e serve solo agli ascoltatori dei cambi).
     * Da Android 10 risponde null se l'app non ha il fuoco.
     */
    public String tascabilePaste() {
        ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
        if (cm == null) return null;
        ClipData clip = cm.getPrimaryClip();
        if (clip == null || clip.getItemCount() == 0) return null;
        // Solo il testo vero: coerceToText leggeva anche un file messo negli appunti da un'altra
        // app, senza tetto e sul thread che disegna (revisione del 31/10, punto 6).
        CharSequence t = clip.getItemAt(0).getText();
        if (t == null) return null;
        if (t.length() > MASSIMO_INCOLLA) {
            nativeDiagnosi("appunti: testo oltre il milione di caratteri, non incollato");
            return null;
        }
        return t.toString();
    }

    /** La presentazione delle Slide è accesa (lo dice Rust): i tasti del volume la comandano. */
    private volatile boolean presentazione = false;

    /**
     * Chiamato da Rust sul thread principale quando una presentazione comincia o finisce. Mentre
     * c'è: lo schermo resta acceso, le barre di sistema si nascondono (tornano per un attimo
     * scorrendo dal bordo) e i tasti del volume vanno avanti e indietro.
     */
    /**
     * L'impronta, o il PIN, la sequenza o la password del telefono, con la finestra di sistema di
     * Android (BiometricPrompt): la disegna Android, e un pezzo dell'app che fosse stato bucato non
     * la può né falsare né saltare (roadmap della sicurezza, Fase 1). L'esito a Rust con
     * nativeImpronta: 1 riuscita, 0 annullata, -2 telefono senza blocco dello schermo, -1 errore.
     */
    public void tascabileImpronta(int richiesta, String titolo, String spiegazione) {
        runOnUiThread(() -> {
            KeyguardManager blocco = (KeyguardManager) getSystemService(KEYGUARD_SERVICE);
            if (blocco == null || !blocco.isDeviceSecure()) {
                nativeImpronta(richiesta, -2);
                return;
            }
            try {
                BiometricPrompt finestra = new BiometricPrompt.Builder(this)
                        .setTitle(titolo)
                        .setDescription(spiegazione)
                        .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG
                                | BiometricManager.Authenticators.DEVICE_CREDENTIAL)
                        .build();
                finestra.authenticate(new CancellationSignal(), getMainExecutor(), new BiometricPrompt.AuthenticationCallback() {
                    @Override
                    public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult risultato) {
                        nativeImpronta(richiesta, 1);
                    }

                    @Override
                    public void onAuthenticationError(int codice, CharSequence testo) {
                        // Col PIN ammesso Android non mette il nostro pulsante «Annulla»: annullare è
                        // il gesto Indietro, o la finestra chiusa dal sistema.
                        boolean annullata = codice == BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED
                                || codice == BiometricPrompt.BIOMETRIC_ERROR_CANCELED;
                        boolean senzaBlocco = codice == BiometricPrompt.BIOMETRIC_ERROR_NO_DEVICE_CREDENTIAL;
                        nativeImpronta(richiesta, annullata ? 0 : (senzaBlocco ? -2 : -1));
                    }
                });
            } catch (RuntimeException e) {
                nativeImpronta(richiesta, -1);
            }
        });
    }

    /**
     * La modalità riservata delle Impostazioni (la dice Rust all'avvio e a ogni cambio): accesa,
     * la finestra è nera negli screenshot, nelle registrazioni dello schermo, nella condivisione
     * durante una videochiamata e, su Android 11 e 12, nella miniatura delle app recenti
     * (FLAG_SECURE); da Android 12 le finestre di altre app non stanno sopra la nostra, così non
     * fanno toccare il punto sbagliato su password e firma (setHideOverlayWindows).
     */
    public void tascabileRiservata(boolean accesa) {
        riservata = accesa;
        Window finestra = getWindow();
        riservaLaFinestra(finestra, accesa);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            finestra.setHideOverlayWindows(accesa);
        }
        // Audit del 27/11, A3: anche lo schermo esterno della presentazione, se è aperto.
        if (proiettore != null) {
            riservaLaFinestra(proiettore.getWindow(), accesa);
        }
    }

    /** La modalità riservata è accesa: vale anche per le finestre che nascono dopo (il proiettore). */
    private boolean riservata;

    /** FLAG_SECURE su una finestra, o via: nera negli screenshot e nelle registrazioni. */
    private void riservaLaFinestra(Window finestra, boolean accesa) {
        if (finestra == null) return;
        if (accesa) {
            finestra.addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        } else {
            finestra.clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
        }
    }

    /** Il telefono è in modalità scura (Impostazioni di Android, Display): per il tema «Come il telefono». */
    public boolean tascabileSistemaScuro() {
        int notte = getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        return notte == Configuration.UI_MODE_NIGHT_YES;
    }

    /** La lingua del telefono, come codice ISO 639 («it», «en», «es»): la prima delle lingue scelte. */
    public String tascabileLingua() {
        return getResources().getConfiguration().getLocales().get(0).getLanguage();
    }

    /**
     * Le barre di sistema e il fondo della finestra col tema dell'app: la carta chiara con le icone
     * scure, o la carta scura con le icone chiare (tema::CARTA delle due tavolozze). Il fondo è quello
     * che si vede prima del primo disegno e quando l'app torna dalle app recenti.
     */
    public void tascabileTema(boolean scuro) {
        Window finestra = getWindow();
        int carta = scuro ? 0xFF1A1816 : 0xFFF6F3EE;
        finestra.getDecorView().setBackgroundColor(carta);
        finestra.setStatusBarColor(carta);
        finestra.setNavigationBarColor(carta);
        WindowInsetsControllerCompat barre = WindowCompat.getInsetsController(finestra, finestra.getDecorView());
        barre.setAppearanceLightStatusBars(!scuro);
        barre.setAppearanceLightNavigationBars(!scuro);
    }

    public void tascabilePresentazione(boolean attiva) {
        presentazione = attiva;
        if (attiva) {
            ascoltaGliSchermi();
        } else {
            smettiDiAscoltare();
        }
        Window finestra = getWindow();
        WindowInsetsControllerCompat barre = WindowCompat.getInsetsController(finestra, finestra.getDecorView());
        if (attiva) {
            finestra.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            barre.setSystemBarsBehavior(WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            barre.hide(WindowInsetsCompat.Type.systemBars());
        } else {
            finestra.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            barre.show(WindowInsetsCompat.Type.systemBars());
        }
    }

    /** Lo schermo esterno della presentazione (cavo HDMI, Miracast) e l'immagine che ci si mostra. */
    private Presentation proiettore;
    private ImageView immagineProiettore;
    private DisplayManager.DisplayListener ascoltoSchermi;

    /** Mentre si presenta: uno schermo esterno attaccato riceve le slide, uno staccato si lascia. */
    private void ascoltaGliSchermi() {
        DisplayManager dm = (DisplayManager) getSystemService(DISPLAY_SERVICE);
        if (dm == null) return;
        if (ascoltoSchermi == null) {
            ascoltoSchermi = new DisplayManager.DisplayListener() {
                @Override public void onDisplayAdded(int id) { controllaSchermoEsterno(); }
                @Override public void onDisplayRemoved(int id) { controllaSchermoEsterno(); }
                @Override public void onDisplayChanged(int id) { controllaSchermoEsterno(); }
            };
            dm.registerDisplayListener(ascoltoSchermi, null);
        }
        controllaSchermoEsterno();
    }

    private void smettiDiAscoltare() {
        DisplayManager dm = (DisplayManager) getSystemService(DISPLAY_SERVICE);
        if (dm != null && ascoltoSchermi != null) {
            dm.unregisterDisplayListener(ascoltoSchermi);
        }
        ascoltoSchermi = null;
        chiudiProiettore();
        nativeSchermoEsterno(0, 0);
    }

    /**
     * Il primo schermo per le presentazioni (DISPLAY_CATEGORY_PRESENTATION: HDMI, Miracast, non lo
     * schermo del telefono): una Presentation nera con un'immagine adattata in mezzo; a Rust la
     * sua misura in pixel, o 0 × 0 se non c'è.
     */
    private void controllaSchermoEsterno() {
        DisplayManager dm = (DisplayManager) getSystemService(DISPLAY_SERVICE);
        Display[] esterni = dm == null ? new Display[0] : dm.getDisplays(DisplayManager.DISPLAY_CATEGORY_PRESENTATION);
        Display schermo = esterni.length > 0 ? esterni[0] : null;
        if (schermo == null) {
            chiudiProiettore();
            nativeSchermoEsterno(0, 0);
            return;
        }
        if (proiettore != null && proiettore.getDisplay().getDisplayId() == schermo.getDisplayId()) {
            return;
        }
        chiudiProiettore();
        Presentation p = new Presentation(this, schermo);
        ImageView immagine = new ImageView(p.getContext());
        immagine.setBackgroundColor(Color.BLACK);
        immagine.setScaleType(ImageView.ScaleType.FIT_CENTER);
        p.setContentView(immagine);
        // In modalità riservata lo schermo esterno non si registra, come il telefono: il flag va
        // messo prima che la finestra si mostri (audit del 27/11, A3).
        riservaLaFinestra(p.getWindow(), riservata);
        try {
            p.show();
        } catch (RuntimeException e) {
            // WindowManager.InvalidDisplayException: lo schermo se n'è andato nel frattempo.
            nativeDiagnosi("schermo esterno: non si apre (" + e.getClass().getSimpleName() + ")");
            nativeSchermoEsterno(0, 0);
            return;
        }
        proiettore = p;
        immagineProiettore = immagine;
        DisplayMetrics misura = new DisplayMetrics();
        schermo.getRealMetrics(misura);
        nativeSchermoEsterno(misura.widthPixels, misura.heightPixels);
    }

    private void chiudiProiettore() {
        if (proiettore != null) {
            proiettore.dismiss();
        }
        proiettore = null;
        immagineProiettore = null;
    }

    /**
     * Chiamato da Rust sul thread principale: i pixel da mostrare sullo schermo esterno, RGBA
     * premoltiplicato, come la memoria di una Bitmap ARGB_8888.
     */
    public void tascabileProietta(byte[] pixel, int larghezza, int altezza) {
        if (immagineProiettore == null || pixel.length < larghezza * altezza * 4) return;
        Bitmap immagine = Bitmap.createBitmap(larghezza, altezza, Bitmap.Config.ARGB_8888);
        immagine.copyPixelsFromBuffer(ByteBuffer.wrap(pixel));
        immagineProiettore.setImageBitmap(immagine);
    }

    /**
     * Il «Timestamp con blockchain», l'unica cosa per cui l'app va in rete: una richiesta https (POST col corpo,
     * GET se il corpo è null), chiamata dal thread di lavoro del Rust, che aspetta. Dà lo stato in
     * due byte e poi la risposta: 0 senza collegamento, 1 se la risposta supera 10 000 byte. Solo
     * https, attese brevi, niente reindirizzamenti, niente cache; nessun registro, perché
     * l'indirizzo ha dentro l'impronta di un file.
     */
    public byte[] tascabileRete(String indirizzo, byte[] corpo) {
        if (!reteConsentita) return statoRete(0);
        HttpURLConnection c = null;
        java.util.Timer orologio = null;
        try {
            URL url = new URL(indirizzo);
            if (!ammesso(url)) return statoRete(0);
            c = (HttpURLConnection) url.openConnection();
            // Un tempo massimo per tutta la richiesta: setReadTimeout vale per ogni lettura, e una
            // rete che manda un byte ogni 14 secondi la teneva appesa per ore (revisione del 31/10).
            final HttpURLConnection daChiudere = c;
            orologio = new java.util.Timer("tascabile-rete", true);
            orologio.schedule(new java.util.TimerTask() {
                @Override
                public void run() {
                    daChiudere.disconnect();
                }
            }, DURATA_MASSIMA_RETE);
            c.setConnectTimeout(10000);
            c.setReadTimeout(15000);
            c.setInstanceFollowRedirects(false);
            c.setUseCaches(false);
            c.setRequestProperty("Accept", "application/vnd.opentimestamps.v1");
            c.setRequestProperty("User-Agent", "DocTascabile");
            if (corpo != null) {
                c.setRequestMethod("POST");
                c.setDoOutput(true);
                c.setFixedLengthStreamingMode(corpo.length);
                c.setRequestProperty("Content-Type", "application/x-www-form-urlencoded");
                try (OutputStream fuori = c.getOutputStream()) {
                    fuori.write(corpo);
                }
            }
            int codice = c.getResponseCode();
            if (codice != 200) return statoRete(codice);
            ByteArrayOutputStream letta = new ByteArrayOutputStream();
            try (InputStream dentro = c.getInputStream()) {
                byte[] pezzo = new byte[4096];
                int n;
                while ((n = dentro.read(pezzo)) != -1) {
                    letta.write(pezzo, 0, n);
                    if (letta.size() > 10000) return statoRete(1);
                }
            }
            byte[] risposta = letta.toByteArray();
            byte[] tutto = new byte[risposta.length + 2];
            tutto[0] = (byte) (200 >> 8);
            tutto[1] = (byte) 200;
            System.arraycopy(risposta, 0, tutto, 2, risposta.length);
            return tutto;
        } catch (IOException | RuntimeException e) {
            return statoRete(0);
        } finally {
            if (orologio != null) orologio.cancel();
            if (c != null) c.disconnect();
        }
    }

    private static final long DURATA_MASSIMA_RETE = 25000;

    /**
     * Il cancello della rete: chiuso all'avvio, lo apre Rust solo per un timestamp a cui chi usa
     * l'app ha appena dato il consenso, e lo richiude alla fine (roadmap della sicurezza, livello 1).
     */
    private volatile boolean reteConsentita = false;

    public void tascabileConsentiRete(boolean aperta) {
        reteConsentita = aperta;
    }

    /**
     * I server del timestamp, gli unici a cui l'app parla: aggregatori ed esploratori (AGGREGATORI
     * ed ESPLORATORI in crates/prova-data/src/server.rs) e i calendari fidati (SERVER_FIDATI in
     * formato.rs). Un secondo muro dopo quello del Rust (revisione del 31/10, punto 7): una prova
     * controlla che i due elenchi restino uguali.
     */
    private static final java.util.Set<String> SERVER_AMMESSI = new java.util.HashSet<>(java.util.Arrays.asList(
            "a.pool.opentimestamps.org", "b.pool.opentimestamps.org", "a.pool.eternitywall.com", "ots.btc.catallaxy.com",
            "blockstream.info", "mempool.space"));
    private static final String[] CALENDARI_AMMESSI = {".calendar.opentimestamps.org", ".calendar.eternitywall.com", ".calendar.catallaxy.com"};

    /** Solo https, senza utente né porta, verso un server del timestamp. */
    private static boolean ammesso(URL url) {
        if (!"https".equals(url.getProtocol()) || url.getUserInfo() != null || url.getPort() != -1) return false;
        String server = url.getHost().toLowerCase(java.util.Locale.ROOT);
        if (SERVER_AMMESSI.contains(server)) return true;
        for (String calendario : CALENDARI_AMMESSI) {
            if (server.length() > calendario.length() && server.endsWith(calendario)) return true;
        }
        return false;
    }

    private static byte[] statoRete(int stato) {
        return new byte[] {(byte) (stato >> 8), (byte) stato};
    }

    /**
     * Durante la presentazione il volume giù diventa Pagina giù (avanti) e il volume su Pagina su
     * (indietro), con tutto il resto dell'evento com'è: GameActivity li passa a Rust come i tasti
     * di un telecomando. Fuori dalla presentazione il volume fa il volume.
     */
    @Override
    public boolean dispatchKeyEvent(KeyEvent e) {
        int codice = e.getKeyCode();
        if (presentazione && (codice == KeyEvent.KEYCODE_VOLUME_DOWN || codice == KeyEvent.KEYCODE_VOLUME_UP)) {
            int altro = codice == KeyEvent.KEYCODE_VOLUME_DOWN ? KeyEvent.KEYCODE_PAGE_DOWN : KeyEvent.KEYCODE_PAGE_UP;
            KeyEvent pagina = new KeyEvent(e.getDownTime(), e.getEventTime(), e.getAction(), altro, e.getRepeatCount(),
                    e.getMetaState(), e.getDeviceId(), e.getScanCode(), e.getFlags(), e.getSource());
            return super.dispatchKeyEvent(pagina);
        }
        return super.dispatchKeyEvent(e);
    }

    @Override
    protected void onDestroy() {
        // GameActivity.onDestroy aspetta che android_main finisca: con winit 0.30 non succede
        // mai (ANR), e un nuovo android_main nello stesso processo fallirebbe (RecreationAttempt).
        // Si chiude il processo: al prossimo avvio Android ne crea uno nuovo e pulito.
        android.os.Process.killProcess(android.os.Process.myPid());
        super.onDestroy();
    }
}
