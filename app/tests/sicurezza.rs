//! Le difese del manifest, della firma e della build che non si vedono nelle prove dell'app
//! (audit di sicurezza del 30/10, un documento interno di lavoro): si leggono i file, così
//! una riga tolta per sbaglio si prende sul PC prima del telefono.

use std::fs;
use std::path::PathBuf;

fn android(percorso: &str) -> String {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../android").join(percorso);
    fs::read_to_string(&file).unwrap_or_else(|e| panic!("{} non si legge: {e}", file.display()))
}

fn del_progetto(percorso: &str) -> String {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(percorso);
    fs::read_to_string(&file).unwrap_or_else(|e| panic!("{} non si legge: {e}", file.display()))
}

/// Il testo di un elemento XML che comincia con `<nome` fino alla sua `>`, spazi uniti.
fn elemento(xml: &str, nome: &str) -> String {
    let i = xml.find(&format!("<{nome}")).unwrap_or_else(|| panic!("manca <{nome}"));
    let fine = xml[i..].find('>').unwrap() + i;
    xml[i..=fine].split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Problema 2: niente backup su Google Drive e niente trasferimento da telefono a telefono
/// (D2D), che su alcuni telefoni `allowBackup="false"` non ferma: le regole escludono tutte le
/// cartelle dell'app in tutti e due.
#[test]
fn i_dati_dell_app_non_escono_con_backup_o_trasferimento() {
    let manifest = android("app/src/main/AndroidManifest.xml");
    let app = elemento(&manifest, "application");
    assert!(app.contains(r#"android:allowBackup="false""#), "{app}");
    assert!(app.contains(r#"android:dataExtractionRules="@xml/regole_dati""#), "{app}");
    let regole = android("app/src/main/res/xml/regole_dati.xml");
    for parte in ["cloud-backup", "device-transfer"] {
        let inizio = regole.find(&format!("<{parte}>")).unwrap_or_else(|| panic!("manca <{parte}>"));
        let fine = regole.find(&format!("</{parte}>")).unwrap_or_else(|| panic!("manca </{parte}>"));
        let dentro = &regole[inizio..fine];
        assert!(!dentro.contains("<include"), "{parte} include qualcosa");
        for dominio in ["root", "file", "database", "sharedpref", "external", "device_root", "device_file", "device_database", "device_sharedpref"] {
            assert!(dentro.contains(&format!(r#"<exclude domain="{dominio}" path="."/>"#)), "{parte} non esclude {dominio}");
        }
    }
}

/// Audit del 27/11, E5: la copia negli appunti si svuota dopo due minuti anche se l'app è in
/// sottofondo o il telefono dorme. Prima c'era solo un timer dentro l'app (Handler.postDelayed),
/// che col telefono fermo non conta e con l'app chiusa non c'è più: il testo di un documento
/// restava negli appunti. Ora c'è anche una sveglia di sistema sull'orologio che conta il sonno
/// (senza permessi e senza svegliare il telefono: suona appena si riaccende), che arriva a un
/// ricevitore non esportato; e al ritorno nell'app si ricontrolla.
#[test]
fn audit_e5_gli_appunti_si_svuotano_anche_con_l_app_in_sottofondo() {
    let java = android("app/src/main/java/it/tascabile/app/MainActivity.java");
    let metodo = |nome: &str| -> String {
        let i = java.find(nome).unwrap_or_else(|| panic!("manca {nome}"));
        java[i..i + java[i..].find("\n    }\n").unwrap()].to_string()
    };
    let copia = metodo("public void tascabileCopy(String testo)");
    assert!(copia.contains("programmaLaSvegliaDegliAppunti()"), "la copia non mette la sveglia:\n{copia}");
    let sveglia = metodo("private void programmaLaSvegliaDegliAppunti()");
    assert!(sveglia.contains("AlarmManager.ELAPSED_REALTIME,") && sveglia.contains("SystemClock.elapsedRealtime() + DURATA_APPUNTI"), "{sveglia}");
    assert!(
        !sveglia.contains("_WAKEUP") && !sveglia.contains("setExact"),
        "niente sveglie che accendono il telefono né esatte (vogliono un permesso):\n{sveglia}"
    );
    assert!(sveglia.contains("PendingIntent.FLAG_IMMUTABLE"), "{sveglia}");
    // Chi svuota per primo ferma l'altro: una seconda svuotata, più tardi, cancellerebbe quello
    // che la persona ha copiato nel frattempo da un'altra app.
    let svuota = metodo("private void svuotaGliAppuntiSeSonoNostri()");
    assert!(svuota.contains("appuntiDaSvuotare = false") && svuota.contains("fermaLaSvegliaDegliAppunti()"), "{svuota}");
    let ricevitore = metodo("public static class SvuotaAppunti extends BroadcastReceiver");
    assert!(ricevitore.contains("if (!appuntiDaSvuotare && processoDellaCopia) return;"), "{ricevitore}");
    assert!(ricevitore.contains("clearPrimaryClip()"), "{ricevitore}");
    // Al ritorno nell'app, se i due minuti sono passati.
    let ritorno = metodo("protected void onResume()");
    assert!(ritorno.contains("super.onResume()") && ritorno.contains("SystemClock.elapsedRealtime() >= scadenzaAppunti"), "{ritorno}");
    // Il ricevitore è solo nostro.
    let manifest = android("app/src/main/AndroidManifest.xml");
    let i = manifest.find("<receiver").expect("manca il ricevitore nel manifest");
    let voce = &manifest[i..i + manifest[i..].find("/>").unwrap()];
    assert!(voce.contains(r#"android:name=".MainActivity$SvuotaAppunti""#) && voce.contains(r#"android:exported="false""#), "{voce}");
    for permesso in ["SCHEDULE_EXACT_ALARM", "USE_EXACT_ALARM", "WAKE_LOCK", "RECEIVE_BOOT_COMPLETED"] {
        assert!(!manifest.contains(permesso), "la sveglia degli appunti non deve chiedere {permesso}");
    }
}

/// Audit di sicurezza del 27/11, rilievo E3, la parte del wrapper: la build di rilascio eseguiva
/// `gradle-wrapper.jar` senza verificarne l'impronta, nello stesso processo che legge la chiave di
/// firma. Il jar era rimasto quello ufficiale della 8.14.5 dal 31/10 (allora cambiò solo
/// gradle-wrapper.properties) ed è stato allineato alla 8.14.6 l'11/12. Ora build.sh, prima del
/// primo ./gradlew, confronta con sha256sum il jar con l'impronta scritta nello script, che deve
/// essere quella vera del jar. La parte delle librerie Maven (gradle/verification-metadata.xml)
/// manca ancora: per generarla serve un giro di Gradle in rete.
#[test]
fn audit_e3_build_sh_verifica_l_impronta_del_wrapper_di_gradle() {
    // Si guardano le righe di comando, senza i commenti; quelle senza rientro stanno fuori dagli
    // if e valgono per la prova e per il rilascio.
    let build = android("build.sh");
    let righe: Vec<&str> = build.lines().filter(|r| !r.trim_start().starts_with('#')).collect();
    let primo_gradlew = righe.iter().position(|r| r.trim_start().starts_with("./gradlew")).expect("build.sh non chiama ./gradlew");
    let attesa = righe.iter().position(|r| r.starts_with("WRAPPER_ATTESO=")).expect("build.sh non scrive l'impronta di gradle-wrapper.jar");
    let calcolo = righe
        .iter()
        .position(|r| r.contains("sha256sum gradle/wrapper/gradle-wrapper.jar"))
        .expect("build.sh non calcola con sha256sum l'impronta di gradle-wrapper.jar");
    let confronto = righe
        .iter()
        .position(|r| r.starts_with('[') && r.contains("$WRAPPER_ATTESO") && r.contains("exit 1"))
        .expect("build.sh non si ferma se gradle-wrapper.jar è diverso");
    assert!(attesa.max(calcolo).max(confronto) < primo_gradlew, "il controllo del wrapper deve venire prima del primo ./gradlew");
    let impronta = righe[attesa]["WRAPPER_ATTESO=".len()..].trim_end();
    assert!(impronta.len() == 64 && impronta.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')), "{impronta}");
    let jar = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../android/gradle/wrapper/gradle-wrapper.jar");
    let vera = tascabile_files::ImprontaFile::del_file(&jar).unwrap_or_else(|e| panic!("{} non si legge: {e}", jar.display()));
    assert_eq!(
        vera.sha256, impronta,
        "gradle-wrapper.jar non ha l'impronta scritta in build.sh: jar, impronta e distributionSha256Sum si cambiano insieme"
    );
}

/// Revisione dell'11/12: il cancello delle uscite ferma la consegna, non quello che succede dopo.
/// Un foglio di condivisione lasciato aperto restava usabile anche dopo i due minuti del blocco:
/// l'app si blocca quando ritrova il fuoco, cioè quando il foglio si chiude, e a quel punto il
/// documento è già uscito. Ora i fogli di condivisione partono con un codice, e se l'app torna
/// sullo schermo dopo essere stata via più di due minuti il foglio rimasto aperto si chiude.
/// Da provare sul telefono. La stampa di sistema non si può chiudere da qui.
#[test]
fn un_foglio_di_condivisione_lasciato_aperto_si_chiude_dopo_due_minuti_fuori() {
    let java = android("app/src/main/java/it/tascabile/app/MainActivity.java");
    let metodo = |nome: &str| -> String {
        let i = java.find(nome).unwrap_or_else(|| panic!("manca {nome}"));
        java[i..i + java[i..].find("\n    }\n").unwrap()].to_string()
    };
    // Nessun foglio di condivisione parte senza il codice.
    assert!(!java.contains("startActivity(Intent.createChooser("), "un foglio di condivisione parte senza codice");
    assert_eq!(java.matches("startActivityForResult(Intent.createChooser(").count(), 3, "file, più file, testo");
    assert_eq!(java.matches("startActivityForResult(Intent.createChooser(invio, titolo), RICHIESTA_CONDIVISIONE)").count(), 3);
    let via = metodo("protected void onStop()");
    assert!(via.contains("super.onStop()") && via.contains("fuoriDa = SystemClock.elapsedRealtime()"), "{via}");
    let ritorno = metodo("protected void onStart()");
    assert!(ritorno.contains("super.onStart()"), "{ritorno}");
    assert!(
        ritorno.contains("SystemClock.elapsedRealtime() - fuoriDa >= DURATA_FUORI") && ritorno.contains("finishActivity(RICHIESTA_CONDIVISIONE)"),
        "{ritorno}"
    );
    // Gli stessi due minuti del blocco dell'app (blocco.rs).
    assert!(java.contains("private static final long DURATA_FUORI = 2 * 60 * 1000;"));
    let blocco = del_progetto("app/src/blocco.rs");
    assert!(
        blocco.contains("Duration::from_secs(120)") || blocco.contains("Duration::from_secs(2 * 60)"),
        "i due minuti del blocco non sono più quelli"
    );
}

/// Controllo di Neon del 9/12 sulla 0.10.2, i rilievi bassi rimasti sulla stampa di sistema.
/// Il file che si legge e si cancella è quello vero, coi collegamenti risolti, lo stesso che ha
/// passato il controllo, e la sua cartella si toglie solo se sta proprio in `condivisi/` (prima
/// il controllo era sul percorso vero e la cancellazione su quello arrivato). Anche quando la
/// stampa non parte si toglie la sottocartella, non solo il file. Chi annulla la stampa ferma il
/// thread che copia, e a stampa finita il thread non risponde più al sistema. Se la chiamata a
/// Java non riesce, il file preparato si toglie subito.
#[test]
fn neon_la_stampa_tocca_solo_il_file_vero_e_non_lascia_resti() {
    let java = android("app/src/main/java/it/tascabile/app/MainActivity.java");
    let fino_a = |nome: &str, chiusa: &str| -> String {
        let i = java.find(nome).unwrap_or_else(|| panic!("manca {nome}"));
        java[i..i + java[i..].find(chiusa).unwrap()].to_string()
    };
    let metodo = |nome: &str| fino_a(nome, "\n    }\n");
    let interno = |nome: &str| fino_a(nome, "\n        }\n");

    let stampa = metodo("public void tascabileStampa(String percorso, String nome)");
    assert!(stampa.contains("File file = dentroCondivisi(condivisi, new File(percorso));"), "da qui in poi solo il file vero:\n{stampa}");
    assert!(!stampa.contains(".delete()"), "si cancella solo con buttaIlCondiviso:\n{stampa}");
    assert_eq!(stampa.matches("buttaIlCondiviso(file, condivisi)").count(), 2, "i due rami dove la stampa non parte:\n{stampa}");
    let dentro = metodo("private static File dentroCondivisi(File condivisi, File file)");
    assert!(dentro.contains("file.getCanonicalFile()") && dentro.contains("return null"), "{dentro}");
    let butta = metodo("private static void buttaIlCondiviso(File file, File condivisi)");
    assert!(butta.contains("condivisi.equals(cartella.getParentFile())"), "la cartella si toglie solo se è figlia di condivisi:\n{butta}");

    let scrive = interno("public void onWrite(");
    assert!(scrive.contains("annulla.setOnCancelListener("), "chi annulla ferma la copia:\n{scrive}");
    assert!(scrive.contains("if (finita) return;"), "a stampa finita non si risponde più:\n{scrive}");
    let fine = interno("public void onFinish()");
    assert!(fine.contains("finita = true") && fine.contains(".interrupt()"), "{fine}");
    assert!(fine.contains("buttaIlCondiviso(file, condivisi)") && !fine.contains(".delete()"), "{fine}");

    let piattaforma = del_progetto("crates/platform/src/android.rs");
    for nome in ["pub fn condividi_file(", "pub fn stampa("] {
        let i = piattaforma.find(nome).unwrap_or_else(|| panic!("manca {nome}"));
        let funzione = &piattaforma[i..i + piattaforma[i..].find("\n    }\n").unwrap()];
        assert!(funzione.contains("self.on_activity_col_condiviso(percorso, "), "{funzione}");
    }
    let i = piattaforma.find("fn on_activity_col_condiviso").expect("manca on_activity_col_condiviso");
    let aiuto = &piattaforma[i..i + piattaforma[i..].find("\n    }\n").unwrap()];
    assert!(aiuto.contains("if esito.is_err()") && aiuto.contains("crate::togli_il_condiviso("), "{aiuto}");
}

/// Audit del 27/11, E2: nel log di Android (logcat) scrivono solo i nostri crate. Il filtro era
/// una lista di chi tacere: ogni crate dei motori non elencato scriveva i suoi avvisi, coi nomi
/// delle parti dei documenti e pezzi del loro XML (il lettore dei Word lo fa a ogni parte che
/// non capisce). Ora di base il log tace, e parla solo chi è nominato.
#[test]
fn audit_e2_nel_log_di_android_scrivono_solo_i_nostri_crate() {
    let sorgente = del_progetto("app/src/android_main.rs");
    let da = sorgente.find(".parse(\"").expect("il filtro dei log non c'è più dov'era") + ".parse(\"".len();
    let filtro = &sorgente[da..da + sorgente[da..].find('"').unwrap()];
    let regole: Vec<&str> = filtro.split(',').collect();
    assert_eq!(regole[0], "off", "di base il log deve tacere: «{filtro}»");
    assert!(regole.len() > 1, "qualcuno dei nostri deve poter scrivere: «{filtro}»");
    for regola in &regole[1..] {
        let (chi, livello) = regola.split_once('=').unwrap_or_else(|| panic!("regola senza livello: «{regola}»"));
        assert!(chi == "tascabile" || chi.starts_with("tascabile_"), "nel log scrive un crate non nostro: «{regola}»");
        assert!(matches!(livello, "info" | "warn" | "error"), "«{regola}»");
    }
}

/// Audit del 27/11, A3: in modalità riservata anche la finestra dello schermo esterno (la
/// Presentation delle Slide) ha FLAG_SECURE, quando nasce e quando la modalità cambia. Prima
/// l'aveva solo la finestra del telefono, e lo schermo esterno si poteva registrare.
#[test]
fn audit_a3_lo_schermo_esterno_e_riservato_come_il_telefono() {
    let java = android("app/src/main/java/it/tascabile/app/MainActivity.java");
    let metodo = |nome: &str| -> String {
        let i = java.find(nome).unwrap_or_else(|| panic!("manca {nome}"));
        java[i..i + java[i..].find("\n    }\n").unwrap()].to_string()
    };
    let riservata = metodo("public void tascabileRiservata(boolean accesa)");
    assert!(riservata.contains("riservata = accesa"), "la scelta si ricorda, per le finestre che nascono dopo:\n{riservata}");
    assert!(riservata.contains("riservaLaFinestra(proiettore.getWindow()"), "anche il proiettore già aperto:\n{riservata}");
    let schermo = metodo("private void controllaSchermoEsterno()");
    let (nasce, si_mostra) = (schermo.find("new Presentation(").unwrap(), schermo.find("p.show()").unwrap());
    let riservato = schermo.find("riservaLaFinestra(p.getWindow()").expect("la Presentation nuova non è riservata");
    assert!(nasce < riservato && riservato < si_mostra, "FLAG_SECURE prima che la finestra si mostri");
    let aiuto = metodo("private void riservaLaFinestra(Window finestra, boolean accesa)");
    assert!(
        aiuto.contains("addFlags(WindowManager.LayoutParams.FLAG_SECURE)") && aiuto.contains("clearFlags(WindowManager.LayoutParams.FLAG_SECURE)"),
        "{aiuto}"
    );
}

/// Revisione del 31/10, punto 7: il ponte di rete in Java ammette solo i server del timestamp, gli
/// stessi del Rust; la configurazione della rete vieta il traffico in chiaro e, da Android 16 (le
/// risorse -v36), vuole la Certificate Transparency.
#[test]
fn la_rete_va_solo_ai_server_del_timestamp() {
    let java = android("app/src/main/java/it/tascabile/app/MainActivity.java");
    let tra = |testo: &str, da: &str| -> String {
        let i = testo.find(da).unwrap_or_else(|| panic!("manca {da}"));
        testo[i..i + testo[i..].find("];").unwrap()].to_string()
    };
    let server = del_progetto("crates/prova-data/src/server.rs");
    for elenco in [tra(&server, "pub const AGGREGATORI"), tra(&server, "pub const ESPLORATORI")] {
        for pezzo in elenco.split("\"https://").skip(1) {
            let nome = pezzo.split(['/', '"']).next().unwrap();
            assert!(java.contains(&format!("\"{nome}\"")), "{nome} manca fra i server ammessi in MainActivity");
        }
    }
    let fidati = tra(&del_progetto("crates/prova-data/src/formato.rs"), "const SERVER_FIDATI");
    for pezzo in fidati.split('"').skip(1).step_by(2) {
        assert!(java.contains(&format!("\"{pezzo}\"")), "{pezzo} manca fra i calendari ammessi in MainActivity");
    }
    let app = elemento(&android("app/src/main/AndroidManifest.xml"), "application");
    assert!(app.contains(r#"android:networkSecurityConfig="@xml/rete""#), "{app}");
    for (file, ct) in [("app/src/main/res/xml/rete.xml", false), ("app/src/main/res/xml-v36/rete.xml", true)] {
        let x = android(file);
        assert!(x.contains(r#"cleartextTrafficPermitted="false""#) && x.contains(r#"<certificates src="system" />"#), "{file}");
        assert_eq!(x.contains(r#"<certificateTransparency enabled="true" />"#), ct, "{file}");
    }
}

/// Problema 11: contro il dirottamento del task (StrandHogg) Google indica come difesa Android 11
/// come minimo (minSdk 30, «version 2 of the attack can only be prevented by this SDK version
/// patch»): l'app non scende sotto, e così non serve cambiare l'affinità dell'Activity.
#[test]
fn il_minimo_e_android_11_che_chiude_il_dirottamento_del_task() {
    let gradle = android("app/build.gradle.kts");
    let minimo = gradle.lines().map(str::trim).find_map(|r| r.strip_prefix("minSdk =")).expect("manca minSdk").trim();
    assert!(minimo.parse::<u32>().is_ok_and(|v| v >= 30), "minSdk {minimo}");
}

/// Problema 9: la firma di rilascio anche con lo schema v3, che permette di passare a una chiave
/// nuova senza disinstallare.
#[test]
fn la_firma_di_rilascio_ha_anche_lo_schema_v3() {
    let gradle = android("app/build.gradle.kts");
    let righe: Vec<&str> = gradle.lines().map(str::trim).collect();
    assert!(righe.contains(&"enableV2Signing = true"), "manca v2");
    assert!(righe.contains(&"enableV3Signing = true"), "manca v3");
}

/// Problema 12: il wrapper di Gradle controlla l'impronta dello zip che scarica.
#[test]
fn il_wrapper_di_gradle_controlla_lo_zip() {
    let wrapper = android("gradle/wrapper/gradle-wrapper.properties");
    let impronta = wrapper.lines().find_map(|r| r.strip_prefix("distributionSha256Sum=")).expect("manca distributionSha256Sum");
    assert!(impronta.len() == 64 && impronta.bytes().all(|c| c.is_ascii_hexdigit()), "{impronta}");
    // La 8.14.6 corregge tre avvisi alti della 8.14.5 (revisione del 31/10).
    assert!(wrapper.contains("gradle-8.14.6-bin.zip"), "l'impronta è di gradle-8.14.6-bin.zip");
}

/// Problema 12: la build di rilascio si ferma se Rust non è la versione scritta in
/// rust-toolchain.toml, o se cargo-audit trova un avviso di sicurezza che non è fra quelli già
/// guardati e non raggiungibili (`android/avvisi-accettati.txt`, ognuno col suo perché).
#[test]
fn la_build_controlla_rust_e_gli_avvisi_di_sicurezza() {
    let toolchain = del_progetto("rust-toolchain.toml");
    let versione =
        toolchain.lines().find_map(|r| r.trim().strip_prefix("# versione:")).expect("manca la riga «# versione:» in rust-toolchain.toml").trim();
    assert_eq!(versione.split('.').count(), 3, "{versione}");
    let build = android("build.sh");
    assert!(build.contains("rust-toolchain.toml") && build.contains("rustc --version"), "build.sh non controlla la versione di Rust");
    assert!(build.contains("cargo audit") && build.contains("avvisi-accettati.txt"), "build.sh non lancia cargo-audit");
    let accettati = android("avvisi-accettati.txt");
    let righe: Vec<&str> = accettati.lines().filter(|r| !r.trim().is_empty() && !r.starts_with('#')).collect();
    assert!(!righe.is_empty());
    for r in &righe {
        let (id, perche) = r.split_once(' ').unwrap_or((r, ""));
        assert!(id.starts_with("RUSTSEC-") && perche.trim().len() > 20, "ogni avviso accettato vuole il suo perché: {r}");
    }
}

/// Il controllo degli archivi (`tascabile_files::archivio`) legge con la stessa libreria zip dei
/// motori, così vede gli stessi byte che vedranno loro (correzione della 0.8.5). Una seconda zip
/// nel lock, per esempio un motore aggiornato che ne porta un'altra, riaprirebbe la differenza.
/// La versione è quella che il controllo chiede, almeno la 9.0.5 (CVE-2026-115905, intestazioni
/// che non coincidono; CVE-2026-115906 e 115909 e gli avvisi RUSTSEC-2026-0367, 0368, 0369 e
/// 0429 sono corretti dalla 9.0.0).
#[test]
fn il_controllo_e_i_motori_leggono_con_la_stessa_zip() {
    let lock = del_progetto("Cargo.lock");
    let versioni: Vec<&str> = lock
        .split("[[package]]")
        .filter(|p| p.lines().any(|r| r.trim() == r#"name = "zip""#))
        .filter_map(|p| p.lines().find_map(|r| r.trim().strip_prefix("version = ")))
        .map(|v| v.trim_matches('"'))
        .collect();
    assert_eq!(versioni.len(), 1, "nel lock ci sono più zip: {versioni:?}");
    let numeri: Vec<u32> = versioni[0].split('.').map(|n| n.parse().unwrap()).collect();
    assert!(numeri >= vec![9, 0, 5], "zip {} ha le intestazioni che non coincidono (CVE-2026-115905)", versioni[0]);
    let manifest = del_progetto("Cargo.toml");
    let riga = manifest.lines().find(|r| r.starts_with("zip = ")).expect("manca zip fra le dipendenze del workspace");
    assert!(riga.contains(&format!(r#""={}""#, versioni[0])), "il workspace non fissa la zip del lock: {riga}");
}

/// Segnalazione dell'autore del 7/11: «se apro un pdf da WhatsApp o Telegram l'app si blocca su
/// schermo bianco». Nel registro del telefono, l'«Apri con» di Telegram passa dal selettore di
/// Android chiedendo un risultato (flg=0x3000001, FORWARD_RESULT): Android allora ignora
/// singleTask e crea una seconda MainActivity nel task di Telegram, nello stesso processo; la
/// seconda non disegna mai (eframe parte una volta sola per processo) e il processo si blocca.
/// L'«Apri con» arriva a un'attività di passaggio senza schermo, che gira il file a MainActivity
/// con NEW_TASK e senza risultato, e si chiude: così singleTask vale e la finestra resta una.
#[test]
fn l_apri_con_passa_da_un_attivita_di_passaggio() {
    let manifest = android("app/src/main/AndroidManifest.xml");
    let blocco = |nome: &str| -> String {
        let i = manifest.find(&format!("android:name=\".{nome}\"")).unwrap_or_else(|| panic!("manca {nome}"));
        let inizio = manifest[..i].rfind("<activity").unwrap();
        let fine = manifest[i..].find("</activity>").unwrap() + i;
        manifest[inizio..fine].to_string()
    };
    let principale = blocco("MainActivity");
    assert!(!principale.contains("android.intent.action.VIEW"), "MainActivity riceve ancora l'«Apri con» direttamente");
    assert!(principale.contains(r#"android:launchMode="singleTask""#));
    let passaggio = blocco("ApriConActivity");
    // Come MainActivity alle 16:52 del 7/11, che a freddo partiva: finestra unica in un task suo e
    // un tema visibile. Invisibile (NoDisplay) e «multipla» nel task di Telegram, il telefono
    // (nubia) la creava senza mai avviare il processo: ad app chiusa l'«Apri con» non partiva.
    assert!(!passaggio.contains("Theme.NoDisplay") && !passaggio.contains("Translucent"), "un'attività invisibile non avvia l'app chiusa");
    for attributo in [
        r#"android:exported="true""#,
        r#"android:launchMode="singleTask""#,
        r#"android:taskAffinity="it.tascabile.app.apricon""#,
        r#"android:noHistory="true""#,
        r#"android:excludeFromRecents="true""#,
        r#"android:autoRemoveFromRecents="true""#,
        "android.intent.action.VIEW",
        r#"android:mimeType="application/pdf""#,
    ] {
        assert!(passaggio.contains(attributo), "ApriConActivity senza {attributo}");
    }
    let java = android("app/src/main/java/it/tascabile/app/ApriConActivity.java");
    assert!(java.contains("Intent.FLAG_ACTIVITY_NEW_TASK"), "MainActivity va aperta in un task suo");
    assert!(java.contains("setFlags("), "i flag dell'altra app (FORWARD_RESULT) vanno tolti, non aggiunti");
    assert!(java.contains("Intent.FLAG_GRANT_READ_URI_PERMISSION"), "il permesso di lettura va passato a MainActivity");
    assert!(java.contains("MainActivity.class") && java.contains("finish()"));
    assert!(!java.contains("startActivityForResult"));
    // Revisione del 10/11: se il passaggio non riesce, chi ha toccato «Apri con» lo deve sapere
    // (prima restava solo una riga nel registro di sistema). Nel messaggio niente URI.
    assert!(java.contains("Toast.makeText("), "un passaggio non riuscito va detto a chi usa l'app");
    assert!(!java.contains("getMessage()"), "il messaggio dell'errore può avere l'URI");
}

/// Revisione del 10/11: l'app non si offriva per i file .rtf (Android li dichiara `text/rtf`), per
/// i modelli e i documenti con macro di Word e di Excel, e per i documenti che un'altra app manda
/// senza dirne il tipo (`application/octet-stream`). Per questi ultimi conta l'estensione nel
/// percorso dell'URI: l'app non si offre mai per un file qualunque.
#[test]
fn l_apri_con_si_offre_anche_per_rtf_modelli_e_file_senza_tipo() {
    let manifest = android("app/src/main/AndroidManifest.xml");
    for tipo in [
        "text/rtf",
        "application/x-rtf",
        "application/vnd.ms-word.document.macroenabled.12",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.template",
        "application/vnd.ms-word.template.macroenabled.12",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.template",
        "application/vnd.ms-excel.template.macroenabled.12",
        "application/vnd.ms-excel.sheet.binary.macroenabled.12",
    ] {
        assert!(manifest.contains(&format!(r#"android:mimeType="{tipo}""#)), "manca {tipo}");
    }
    // Il filtro dei file senza tipo è a parte: in un filtro solo i percorsi varrebbero per tutti i
    // tipi, e un PDF con un URI senza nome non si aprirebbe più.
    let i = manifest.find(r#"android:mimeType="application/octet-stream""#).expect("manca il filtro dei file senza tipo");
    let inizio = manifest[..i].rfind("<intent-filter").unwrap();
    let fine = manifest[i..].find("</intent-filter>").unwrap() + i;
    let filtro = &manifest[inizio..fine];
    assert!(filtro.contains(r#"android:scheme="content""#) && filtro.contains(r#"android:host="*""#), "{filtro}");
    assert!(filtro.contains("android.intent.action.VIEW") && filtro.contains("android.intent.category.DEFAULT"));
    assert_eq!(filtro.matches("android:mimeType=").count(), 1, "il filtro per estensione vale solo per i file senza tipo");
    // Le estensioni che l'app apre (non il testo semplice: comparirebbe per ogni .txt). Il motivo
    // di Android si ferma al primo punto e non torna indietro: serve una riga per ogni numero di
    // punti nel percorso, da uno a sei (le cartelle di Telegram ne hanno già due), e una per le
    // maiuscole.
    for ext in ["docx", "docm", "dotx", "dotm", "doc", "odt", "rtf", "pdf", "pptx", "ppsx", "potx", "xlsx", "xlsm", "xls", "xlsb", "ods", "csv"] {
        for e in [ext.to_string(), ext.to_uppercase()] {
            for punti in 0..6 {
                let motivo = format!(r#"android:pathPattern=".*{}\\.{e}""#, r"\\..*".repeat(punti));
                assert!(filtro.contains(&motivo), "manca {motivo}");
            }
        }
    }
    assert_eq!(filtro.matches("android:pathPattern=").count(), 17 * 2 * 6);
    // Mai tutti i file.
    assert!(!manifest.contains(r#"android:mimeType="*/*""#));
    let principale = &manifest[..manifest.find(".ApriConActivity").unwrap()];
    assert!(!principale.contains("octet-stream"), "il filtro va sull'attività di passaggio, non su MainActivity");
}

/// Il corpo di un metodo Java che comincia con `inizio`, fino alla graffa che lo chiude (quattro
/// spazi di rientro, come in MainActivity).
fn metodo_java(java: &str, inizio: &str) -> String {
    let i = java.find(inizio).unwrap_or_else(|| panic!("manca {inizio}"));
    java[i..i + java[i..].find("\n    }\n").unwrap()].to_string()
}

/// Il corpo di una funzione Rust di `crates/platform/src/android.rs` che comincia con `inizio`.
fn funzione_rust(sorgente: &str, inizio: &str) -> String {
    let i = sorgente.find(inizio).unwrap_or_else(|| panic!("manca {inizio}"));
    sorgente[i..i + sorgente[i..].find("\n    }\n").unwrap()].to_string()
}

/// 0.12.0, «Apri con un'altra app»: un file della memoria condivisa va a un'altra app in sola
/// lettura, da un fornitore di file a parte, non esportato, che conosce solo la memoria condivisa;
/// quello della condivisione resta stretto com'era (la cartella condivisi/ della cache e la foto
/// della firma). Il percorso si controlla due volte, nel Rust e nel Java, sul file vero. L'altra
/// app parte col codice dei fogli di condivisione, così si chiude anche lei dopo due minuti
/// fuori. L'app non chiede di installare pacchetti. Nella diagnosi del Java mai il percorso.
#[test]
fn apri_con_un_altra_app_da_un_file_in_sola_lettura_da_un_fornitore_a_parte() {
    let manifest = android("app/src/main/AndroidManifest.xml");
    assert_eq!(manifest.matches("<provider").count(), 2, "i fornitori di file sono due");
    let i = manifest.find(r#"android:name=".ProviderApriFuori""#).expect("manca ProviderApriFuori nel manifest");
    let voce = &manifest[i..i + manifest[i..].find("</provider>").unwrap()];
    for pezzo in [
        r#"android:authorities="it.tascabile.app.aprifuori""#,
        r#"android:exported="false""#,
        r#"android:grantUriPermissions="true""#,
        r#"android:resource="@xml/percorsi_apri_fuori""#,
    ] {
        assert!(voce.contains(pezzo), "manca {pezzo}:\n{voce}");
    }
    assert!(!manifest.contains("REQUEST_INSTALL_PACKAGES"), "da Tascabile non si installano app");
    let condivisi = android("app/src/main/res/xml/percorsi_condivisi.xml");
    assert!(!condivisi.contains("external") && !condivisi.contains("root-path"), "il fornitore della condivisione si è allargato:\n{condivisi}");
    assert_eq!(condivisi.matches("<cache-path ").count(), 2, "{condivisi}");
    let fuori = android("app/src/main/res/xml/percorsi_apri_fuori.xml");
    assert!(fuori.contains(r#"<external-path name="telefono" path="." />"#), "{fuori}");
    assert_eq!(fuori.matches("-path ").count(), 1, "una radice sola, la memoria condivisa:\n{fuori}");
    let classe = android("app/src/main/java/it/tascabile/app/ProviderApriFuori.java");
    assert!(classe.contains("public class ProviderApriFuori extends FileProvider {"), "{classe}");

    let java = android("app/src/main/java/it/tascabile/app/MainActivity.java");
    assert!(java.contains(r#"private static final String AUTORITA_APRI_FUORI = "it.tascabile.app.aprifuori";"#));
    let metodo = metodo_java(&java, "public void tascabileApriConAltraApp(");
    for pezzo in [
        "File file = fileDaAprireFuori(new File(percorso));",
        "FileProvider.getUriForFile(this, AUTORITA_APRI_FUORI, file)",
        "new Intent(Intent.ACTION_VIEW)",
        "vista.setFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);",
        "Intent.EXTRA_EXCLUDE_COMPONENTS",
        "startActivityForResult(elenco, RICHIESTA_CONDIVISIONE);",
        "startActivityForResult(vista, RICHIESTA_CONDIVISIONE);",
        "Toast.makeText(this, nessunaApp, Toast.LENGTH_LONG).show();",
    ] {
        assert!(metodo.contains(pezzo), "manca «{pezzo}»:\n{metodo}");
    }
    assert!(!metodo.contains("WRITE_URI_PERMISSION"), "l'altra app non deve poter riscrivere il file:\n{metodo}");
    assert!(!metodo.contains("startActivity("), "niente parte senza il codice dei fogli di condivisione:\n{metodo}");
    // Senza un tipo noto parte l'elenco, da cui Tascabile è tolto: il file non torna a Tascabile.
    assert!(metodo.contains(r#"if (scegli || "*/*".equals(tipo) || rispondeTascabile(vista)) {"#), "{metodo}");
    // Giro di audit 6: in arrivo («Apri con», la scelta di un'immagine o di un PDF) non si apre
    // nessun indirizzo dei fornitori di Tascabile, nemmeno di quello nuovo, nel Rust e nel Java.
    let copia = metodo_java(&java, "private boolean copia(Uri uri, File file, long massimo)");
    assert!(copia.contains("|| autoritaNostra(autorita)) {") && !copia.contains("AUTORITA_CONDIVISIONE.equalsIgnoreCase"), "{copia}");
    let nostra = metodo_java(&java, "static boolean autoritaNostra(String autorita)");
    assert!(nostra.contains(r#"a.equals("it.tascabile.app") || a.startsWith("it.tascabile.app.")"#), "{nostra}");
    let rust = del_progetto("crates/platform/src/lib.rs");
    assert!(rust.contains(r#"pub const PACCHETTO_NOSTRO: &str = "it.tascabile.app";"#));
    assert!(rust.contains("if autorita_nostra(autorita) {") && !rust.contains("autorita.eq_ignore_ascii_case(AUTORITA_NOSTRA)"));
    for autorita in [r#"android:authorities="it.tascabile.app.condivisione""#, r#"android:authorities="it.tascabile.app.aprifuori""#] {
        assert!(manifest.contains(autorita), "manca {autorita}");
    }
    // Le stesse estensioni dei pacchetti nel Rust e nel Java.
    let piattaforma = del_progetto("crates/platform/src/lib.rs");
    assert!(piattaforma.contains(r#"const ESTENSIONI_PACCHETTO: &[&str] = &["apk", "apks", "apkm", "xapk"];"#));
    assert!(java.contains(r#"private static final String[] ESTENSIONI_PACCHETTO = {".apk", ".apks", ".apkm", ".xapk"};"#));
    // E l'uscita passa dall'unico cancello: l'app non chiama la piattaforma da nessun'altra parte.
    let app = del_progetto("app/src/lib.rs");
    let blocco = del_progetto("app/src/blocco.rs");
    assert!(
        !app.contains(".apri_con_altra_app(percorso, scegli,") && !app.contains("piattaforma.apri_con_altra_app("),
        "«Apri con un'altra app» fuori da manda_fuori"
    );
    assert_eq!(blocco.matches("self.piattaforma.apri_con_altra_app(").count(), 1);
    assert!(app.contains("self.manda_fuori(blocco::Uscita::ApriFuori {"));
    assert!(!metodo.contains("AUTORITA_CONDIVISIONE"), "il fornitore è quello a parte:\n{metodo}");
    let controllo = metodo_java(&java, "private static File fileDaAprireFuori(");
    for pezzo in [
        "if (java.nio.file.Files.isSymbolicLink(file.toPath())) return null;",
        "file.getCanonicalFile()",
        "Environment.getExternalStorageDirectory().getCanonicalPath()",
        "!vero.isFile() || !p.startsWith(radice + File.separator)",
        r#"if (pezzo.startsWith(".")) return null;"#,
        r#"String nome = vero.getName().toLowerCase(Locale.ROOT).replaceAll("[. ]+$", "");"#,
        "if (nome.endsWith(estensione)) return null;",
        "return vero;",
    ] {
        assert!(controllo.contains(pezzo), "manca «{pezzo}»:\n{controllo}");
    }
    // Nella diagnosi del Java solo parole fisse e il tipo dell'errore.
    for riga in metodo.lines().filter(|r| r.contains("nativeDiagnosi(")) {
        for vietato in ["percorso", "getName", "getPath", "getMessage", "uri"] {
            assert!(!riga.contains(vietato), "la diagnosi del Java scrive «{vietato}»: {riga}");
        }
    }
    // Nel Rust il percorso passa dal controllo, e a Java va quello vero.
    let rs = del_progetto("crates/platform/src/android.rs");
    let funzione = funzione_rust(&rs, "    pub fn apri_con_altra_app(");
    assert!(funzione.contains("crate::file_da_aprire_fuori(&self.radice_archivio(), percorso)"), "{funzione}");
    assert!(funzione.contains("vero.to_string_lossy()") && funzione.contains("jni_str!(\"tascabileApriConAltraApp\")"), "{funzione}");
}

/// Piano del gestore dei file, compito 11. `tascabileSegnala` passa i file di un lavoro all'indice
/// di Android (`MediaScannerConnection.scanFile`) su un thread suo, come `segnalaIFileNuovi`, e
/// alla diagnosi dice solo che cosa non è andato, mai quali file. `tascabileCondividiTanti`
/// manda più file insieme (`ACTION_SEND_MULTIPLE`): ognuno deve stare in `cache/condivisi/`
/// (coi collegamenti risolti), al più quanti ne prepara il Rust, e il permesso di lettura arriva
/// anche dal ClipData con tutti gli URI, come per un file solo.
#[test]
fn il_java_ha_tascabile_segnala_e_tascabile_condividi_tanti() {
    let java = android("app/src/main/java/it/tascabile/app/MainActivity.java");
    let segnala = metodo_java(&java, "public void tascabileSegnala(String[] percorsi)");
    for pezzo in ["MediaScannerConnection.scanFile(", "new Thread(", "\"tascabile-segnala\"", ".start()"] {
        assert!(segnala.contains(pezzo), "manca «{pezzo}»:\n{segnala}");
    }
    let tanti = metodo_java(&java, "public void tascabileCondividiTanti(String[] percorsi, String titolo)");
    for pezzo in [
        "percorsi.length > MASSIMO_CONDIVISI",
        "dentroCondivisi(condivisi, new File(",
        "FileProvider.getUriForFile(this, AUTORITA_CONDIVISIONE, ",
        "new Intent(Intent.ACTION_SEND_MULTIPLE)",
        "putParcelableArrayListExtra(Intent.EXTRA_STREAM, ",
        "ClipData.newRawUri(null, ",
        ".addItem(new ClipData.Item(",
        "setClipData(",
        "addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)",
        "Intent.createChooser(invio, titolo)",
    ] {
        assert!(tanti.contains(pezzo), "manca «{pezzo}»:\n{tanti}");
    }
    // Nella diagnosi mai i percorsi né i nomi dei file: oltre ai testi fissi, al più il tipo
    // dell'eccezione e quanti file.
    for corpo in [&segnala, &tanti] {
        for riga in corpo.lines().filter(|r| r.contains("nativeDiagnosi(")) {
            let dentro = riga.split_once("nativeDiagnosi(").unwrap().1.trim_end();
            let dentro = dentro.strip_suffix(");").unwrap_or_else(|| panic!("nativeDiagnosi su più righe: {riga}"));
            for pezzo in dentro.split('+').map(str::trim).filter(|p| !p.starts_with('"')) {
                assert!(matches!(pezzo, "e.getClass().getSimpleName()" | "percorsi.length"), "la diagnosi del Java scrive «{pezzo}»: {riga}");
            }
        }
    }
    // Lo stesso tetto del Rust.
    let tetto = |testo: &str, da: &str| -> usize {
        let i = testo.find(da).unwrap_or_else(|| panic!("manca {da}")) + da.len();
        testo[i..].split(';').next().unwrap().trim().parse().unwrap()
    };
    let piattaforma = del_progetto("crates/platform/src/lib.rs");
    assert_eq!(
        tetto(&java, "private static final int MASSIMO_CONDIVISI ="),
        tetto(&piattaforma, "pub const CONDIVISI_AL_MASSIMO: usize ="),
        "il tetto dei file condivisi insieme è diverso fra Java e Rust"
    );
    // Dal Rust: i due metodi si chiamano col thread principale di Java, e se la chiamata non
    // riesce i file preparati si tolgono subito.
    let android_rs = del_progetto("crates/platform/src/android.rs");
    let rs_segnala = funzione_rust(&android_rs, "pub fn segnala_ad_android(");
    assert!(rs_segnala.contains("jni_str!(\"tascabileSegnala\")") && rs_segnala.contains("self.on_activity("), "{rs_segnala}");
    let rs_tanti = funzione_rust(&android_rs, "pub fn condividi_tanti(");
    assert!(rs_tanti.contains("jni_str!(\"tascabileCondividiTanti\")") && rs_tanti.contains("self.on_activity_coi_condivisi("), "{rs_tanti}");
    let aiuto = funzione_rust(&android_rs, "fn on_activity_coi_condivisi");
    assert!(aiuto.contains("if esito.is_err()") && aiuto.contains("crate::togli_il_condiviso("), "{aiuto}");
}

/// Il tipo JNI di un tipo Java scritto nel sorgente di MainActivity, per quelli che usa.
fn tipo_jni(java: &str) -> String {
    match java.trim() {
        "void" => "V".into(),
        "boolean" => "Z".into(),
        "int" => "I".into(),
        "long" => "J".into(),
        "float" => "F".into(),
        "byte[]" => "[B".into(),
        "String" => "Ljava/lang/String;".into(),
        "String[]" => "[Ljava/lang/String;".into(),
        "Uri" => "Landroid/net/Uri;".into(),
        altro => panic!("tipo Java sconosciuto alla prova: «{altro}»"),
    }
}

/// La firma JNI del metodo `nome` di MainActivity, letta dal sorgente Java: il tipo di ritorno è la
/// parola prima del nome, i parametri quelli fra le parentesi (anche su più righe).
fn firma_dal_java(java: &str, nome: &str) -> String {
    let cerca = format!(" {nome}(");
    let i = java.find(&cerca).unwrap_or_else(|| panic!("MainActivity non ha {nome}"));
    let ritorno = java[..i].rsplit(char::is_whitespace).next().unwrap();
    let dentro = &java[i + cerca.len()..];
    let parametri = &dentro[..dentro.find(')').unwrap()];
    let mut firma = String::from("(");
    for p in parametri.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let tipo = p.trim_start_matches("final ").rsplit_once(char::is_whitespace).map_or(p, |(t, _)| t);
        firma.push_str(&tipo_jni(tipo));
    }
    firma.push(')');
    firma.push_str(&tipo_jni(ritorno));
    firma
}

/// I nomi che il codice nativo cerca nel dex devono coincidere dappertutto (piano del gestore dei
/// file, compito 11). `android/nomi-jni.txt`, che build.sh controlla in ogni APK, ha per
/// MainActivity: i metodi che Rust chiama (`jni_str!` e `jni_sig!` in
/// `crates/platform/src/android.rs`), con la stessa firma che hanno nel Java; i metodi nativi,
/// dichiarati nel Java con quella firma e scritti in `app/src/android_main.rs`. Un metodo nuovo
/// dimenticato in uno dei quattro posti si vede qui, sul PC, prima che l'app si chiuda sul telefono.
#[test]
fn i_nomi_jni_coincidono() {
    use std::collections::BTreeSet;
    let elenco = android("nomi-jni.txt");
    let java = android("app/src/main/java/it/tascabile/app/MainActivity.java");
    let android_rs = del_progetto("crates/platform/src/android.rs");
    let android_main = del_progetto("app/src/android_main.rs");
    let mut chiamati = BTreeSet::new();
    let mut nativi = BTreeSet::new();
    for riga in elenco.lines().filter_map(|r| r.strip_prefix("Lit/tascabile/app/MainActivity; ")) {
        let pezzi: Vec<&str> = riga.split_whitespace().collect();
        match pezzi.as_slice() {
            [nome, firma] => assert!(chiamati.insert((nome.to_string(), firma.to_string())), "due volte: {riga}"),
            [nome, firma, "native"] => assert!(nativi.insert((nome.to_string(), firma.to_string())), "due volte: {riga}"),
            _ => panic!("riga di nomi-jni.txt fuori formato: {riga}"),
        }
    }
    // I metodi chiamati da Rust: ogni `jni_str!("tascabile…")` con il `jni_sig!` che lo segue.
    let mut dal_rust = BTreeSet::new();
    let mut resto = android_rs.as_str();
    while let Some(i) = resto.find("jni_str!(\"tascabile") {
        resto = &resto[i + "jni_str!(\"".len()..];
        let nome = &resto[..resto.find('"').unwrap()];
        let s = resto.find("jni_sig!(\"").unwrap_or_else(|| panic!("{nome} senza jni_sig!")) + "jni_sig!(\"".len();
        let firma = &resto[s..s + resto[s..].find('"').unwrap()];
        dal_rust.insert((nome.to_string(), firma.to_string()));
    }
    assert_eq!(dal_rust, chiamati, "i metodi che Rust chiama e quelli di nomi-jni.txt non coincidono");
    for (nome, firma) in &chiamati {
        assert_eq!(&firma_dal_java(&java, nome), firma, "{nome}: la firma nel Java è diversa");
        assert!(java.contains(&format!("public {} {nome}(", java_ritorno(&java, nome))), "{nome} non è pubblico nel Java");
    }
    // I metodi nativi: dichiarati nel Java, scritti in Rust.
    let dal_java: BTreeSet<(String, String)> = java
        .match_indices("static native ")
        .map(|(i, _)| {
            let dopo = &java[i..];
            let nome = dopo[..dopo.find('(').unwrap()].rsplit(' ').next().unwrap().to_string();
            let firma = firma_dal_java(&java, &nome);
            (nome, firma)
        })
        .collect();
    assert_eq!(dal_java, nativi, "i metodi nativi del Java e quelli di nomi-jni.txt non coincidono");
    for (nome, _) in &nativi {
        assert!(android_main.contains(&format!("fn Java_it_tascabile_app_MainActivity_{nome}<")), "{nome} non è scritto in android_main.rs");
    }
}

/// Il tipo di ritorno del metodo `nome` com'è scritto nel Java.
fn java_ritorno<'a>(java: &'a str, nome: &str) -> &'a str {
    let i = java.find(&format!(" {nome}(")).unwrap();
    java[..i].rsplit(char::is_whitespace).next().unwrap()
}
