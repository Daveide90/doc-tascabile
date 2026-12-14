//! L'impronta e il blocco dell'app (roadmap della sicurezza, Fase 1): una strada sola per tutto
//! quello che chiede l'impronta o il PIN del telefono, con la finestra di sistema di Android
//! (BiometricPrompt): posare la firma salvata, sbloccare l'app, accendere il blocco e spegnere le
//! protezioni. Spegnerle chiede l'impronta, altrimenti chi ha in mano il telefono sbloccato le
//! spegnerebbe e poi userebbe la firma.

use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{self, RichText};
use tascabile_platform::{EsitoImpronta, diagnosi};
use tascabile_touch::tema::{self, Carattere};
use tascabile_touch::{Peso, Pulsante, icone};

use crate::{Errore, TascabileApp, impostazioni};
use tascabile_touch::t;

pub(crate) const BLOCCATA: &str = "Tascabile è bloccata";
const SPIEGA_BLOCCATA: &str = "Si apre con l'impronta o il PIN del telefono.";
pub(crate) const SBLOCCA: &str = "Sblocca";
const NON_RIUSCITA: &str = "L'impronta non è riuscita: riprova.";
pub(crate) const SENZA_BLOCCO_FIRMA: &str = "Per usare la firma salvata serve un blocco dello schermo del telefono (PIN, sequenza o impronta), \
     oppure spegni «Impronta per la firma» nelle Impostazioni.";
const FIRMA_NON_RIUSCITA: &str = "L'impronta non è riuscita: la firma salvata non si è messa.";
pub(crate) const BLOCCO_SENZA_BLOCCO: &str = "Per il blocco dell'app serve un blocco dello schermo del telefono: PIN, sequenza o impronta.";
pub(crate) const BLOCCO_SPENTO: &str = "Il telefono non ha più un blocco dello schermo: il blocco dell'app si è spento.";
const NON_CAMBIATA: &str = "L'impronta non è riuscita: la scelta non è cambiata.";
pub(crate) const USCITA_BUTTATA: &str = "L'app si è bloccata prima di condividere o stampare: rifallo adesso.";

/// Un'impronta riuscita vale per qualche minuto, per la firma e per le Impostazioni.
pub(crate) const VALE_UN_IMPRONTA: Duration = Duration::from_secs(5 * 60);
/// Fuori dall'app almeno tanto, al ritorno l'app è bloccata (se il blocco è acceso).
pub(crate) const BLOCCO_DOPO: Duration = Duration::from_secs(2 * 60);

/// Per che cosa si chiede l'impronta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PerCosa {
    /// Posare la voce di «Le mie firme» con questo indice.
    Firma(usize),
    Sblocca,
    AccendiBlocco,
    SpegniBlocco,
    SpegniImprontaFirma,
    /// Spegnere la modalità riservata (audit del 27/11, A4): una protezione come le altre.
    SpegniRiservata,
    /// Aprire «Le mie firme», dove le firme salvate si vedono e si eliminano (audit del 27/11, A4).
    LeMieFirme,
}

impl PerCosa {
    /// Per la diagnosi.
    fn nome(self) -> &'static str {
        match self {
            PerCosa::Firma(_) => "la firma salvata",
            PerCosa::Sblocca => "sbloccare l'app",
            PerCosa::AccendiBlocco => "accendere il blocco dell'app",
            PerCosa::SpegniBlocco => "spegnere il blocco dell'app",
            PerCosa::SpegniImprontaFirma => "spegnere l'impronta per la firma",
            PerCosa::SpegniRiservata => "spegnere la modalità riservata",
            PerCosa::LeMieFirme => "vedere le firme salvate",
        }
    }

    /// Il titolo e la spiegazione della finestra di Android.
    fn finestra(self) -> (&'static str, &'static str) {
        match self {
            PerCosa::Firma(_) => ("Metti la firma salvata", "La tua impronta o il blocco del telefono, per usare la firma salvata in Tascabile."),
            PerCosa::Sblocca => ("Sblocca Tascabile", "La tua impronta o il blocco del telefono, per aprire Tascabile."),
            PerCosa::AccendiBlocco | PerCosa::SpegniBlocco | PerCosa::SpegniImprontaFirma | PerCosa::SpegniRiservata => {
                ("Sicurezza di Tascabile", "La tua impronta o il blocco del telefono, per cambiare questa protezione.")
            }
            PerCosa::LeMieFirme => ("Le tue firme salvate", "La tua impronta o il blocco del telefono, per vedere le firme salvate in Tascabile."),
        }
    }
}

/// Una cosa che esce dall'app verso un'altra: un file al foglio di condivisione o alla stampa di
/// sistema, o più file insieme al foglio di condivisione. I file stanno già in una sottocartella
/// di `condivisi/`, preparati per uscire. Fa eccezione «Apri con un'altra app» (0.12.0), che dà
/// in sola lettura il file vero della memoria del telefono, senza prepararne una copia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Uscita {
    Condividi {
        percorso: PathBuf,
        mime: String,
        titolo: &'static str,
    },
    Stampa {
        percorso: PathBuf,
        nome: String,
    },
    /// Più file insieme (`ACTION_SEND_MULTIPLE`), copiati da `tascabile_platform::prepara_tanti_condivisi`
    /// nella stessa sottocartella (piano del gestore dei file, compito 11).
    CondividiTanti {
        percorsi: Vec<PathBuf>,
        titolo: &'static str,
    },
    /// Un testo al foglio di condivisione (`ACTION_SEND` con `EXTRA_TEXT`): quello coi segnaposto
    /// di «Nascondi i dati personali». Nessun file da preparare.
    Testo {
        testo: crate::pseudonimi::TestoRiservato,
        titolo: &'static str,
    },
    /// «Apri con un'altra app» (0.12.0): un file della memoria del telefono va a un'altra app,
    /// in sola lettura; `scegli`: dall'elenco delle app invece che con quella solita. Il file è
    /// quello di chi usa l'app, non una copia preparata: se l'uscita non parte non si tocca.
    ApriFuori {
        percorso: PathBuf,
        scegli: bool,
    },
}

impl Uscita {
    /// I file preparati per uscire: da togliere se l'uscita non parte.
    fn percorsi(&self) -> &[PathBuf] {
        match self {
            Uscita::Condividi { percorso, .. } | Uscita::Stampa { percorso, .. } => std::slice::from_ref(percorso),
            Uscita::CondividiTanti { percorsi, .. } => percorsi,
            // Il file di «Apri con un'altra app» è l'originale: non è «preparato» e non si toglie mai.
            Uscita::Testo { .. } | Uscita::ApriFuori { .. } => &[],
        }
    }

    /// Per la diagnosi.
    fn nome(&self) -> &'static str {
        match self {
            Uscita::Condividi { .. } => "condivisione",
            Uscita::Stampa { .. } => "stampa",
            Uscita::CondividiTanti { .. } => "condivisione di più file",
            Uscita::Testo { .. } => "condivisione di un testo",
            Uscita::ApriFuori { .. } => "apertura con un'altra app",
        }
    }
}

/// Lo stato dell'impronta e del blocco.
#[derive(Default)]
pub(crate) struct Blocco {
    /// L'app è bloccata: si vede solo la schermata del blocco.
    pub(crate) bloccata: bool,
    /// L'impronta per sbloccare va chiesta appena l'app ha il fuoco (all'avvio e al ritorno).
    da_chiedere: bool,
    /// La richiesta in corso: il suo numero, e per che cosa.
    pub(crate) in_corso: Option<(i32, PerCosa)>,
    /// L'ultima impronta riuscita, per qualsiasi cosa, sull'orologio dall'accensione (sonno
    /// compreso, e l'ora del telefono non lo sposta): per il blocco al ritorno (un'impronta fatta
    /// mentre si era fuori sblocca).
    pub(crate) riuscita_dall_accensione: Option<Duration>,
    /// L'ultima impronta riuscita chiesta per posare la firma salvata, sullo stesso orologio:
    /// solo lei apre la grazia di 5 minuti della firma (audit del 27/11, A2: prima la apriva
    /// anche lo sblocco dell'app, e chi prendeva il telefono appena sbloccato firmava).
    pub(crate) firma_dall_accensione: Option<Duration>,
    /// Da quando l'app è senza fuoco, sull'orologio dall'accensione (audit del 27/11, A1: prima
    /// l'ora di sistema, e rimettendola a mano subito dopo l'uscita il blocco non scattava).
    pub(crate) fuori_dal: Option<Duration>,
    /// Perché l'app non si è sbloccata, sulla schermata del blocco.
    messaggio: Option<&'static str>,
    /// Le uscite arrivate mentre l'app era senza fuoco, col blocco acceso: aspettano il ritorno
    /// (audit del 27/11, A3).
    trattenute: Vec<Uscita>,
    /// Un'uscita non è partita perché l'app era bloccata: dopo lo sblocco lo si dice.
    uscita_buttata: bool,
}

impl Blocco {
    /// All'avvio: col blocco acceso l'app parte bloccata.
    pub(crate) fn all_avvio(acceso: bool) -> Self {
        Self { bloccata: acceso, da_chiedere: acceso, ..Self::default() }
    }

    /// Un'impronta chiesta per la firma è riuscita da meno di `VALE_UN_IMPRONTA`, misurati
    /// sull'orologio dall'accensione (`adesso`), che spostare l'ora del telefono non cambia
    /// (revisione del 3/11, M4: prima l'ora di sistema, e portandola indietro la grazia si
    /// allungava).
    pub(crate) fn recente(&self, adesso: Duration) -> bool {
        self.firma_dall_accensione.and_then(|t| adesso.checked_sub(t)).is_some_and(|d| d < VALE_UN_IMPRONTA)
    }

    /// Al ritorno nell'app: si è stati fuori almeno `BLOCCO_DOPO`, e non per la finestra
    /// dell'impronta riuscita nel frattempo. `adesso` sull'orologio dall'accensione, come
    /// l'uscita: l'ora del telefono non conta. Un'uscita «nel futuro» non può succedere (quell'
    /// orologio va solo avanti); se succedesse, si blocca.
    fn da_bloccare(&self, adesso: Duration) -> bool {
        let Some(uscita) = self.fuori_dal else { return false };
        let lunga = adesso.checked_sub(uscita).is_none_or(|d| d >= BLOCCO_DOPO);
        let sbloccata_dopo = self.riuscita_dall_accensione.is_some_and(|r| r >= uscita);
        lunga && !sbloccata_dopo
    }
}

impl TascabileApp {
    /// Fa `per` dopo l'impronta: subito se ne è riuscita una da poco (non per sbloccare l'app).
    pub(crate) fn con_l_impronta(&mut self, per: PerCosa) {
        // La grazia vale solo per la firma (posarla, e vedere quelle salvate): per spegnere una
        // protezione l'impronta si chiede sempre.
        if matches!(per, PerCosa::Firma(_) | PerCosa::LeMieFirme) && self.blocco.recente(tascabile_platform::dall_accensione()) {
            self.dopo_l_impronta(per);
            return;
        }
        // La finestra è di Android, i testi sono nostri: nella lingua dell'app.
        let (titolo, spiegazione) = per.finestra();
        let richiesta = self.piattaforma.chiedi_impronta(t(titolo), t(spiegazione));
        diagnosi(format!("impronta: chiesta per {}", per.nome()));
        self.blocco.in_corso = Some((richiesta, per));
    }

    /// A ogni frame: l'esito dell'impronta, se è arrivato; la richiesta per sbloccare, appena
    /// l'app ha il fuoco.
    pub(crate) fn passo_blocco(&mut self, ctx: &egui::Context) {
        if let Some((richiesta, per)) = self.blocco.in_corso
            && let Some(esito) = self.piattaforma.esito_impronta(richiesta)
        {
            self.blocco.in_corso = None;
            diagnosi(format!("impronta: {} per {}", esito.genere(), per.nome()));
            if esito == EsitoImpronta::Riuscita {
                let adesso = tascabile_platform::dall_accensione();
                self.blocco.riuscita_dall_accensione = Some(adesso);
                if matches!(per, PerCosa::Firma(_)) {
                    self.blocco.firma_dall_accensione = Some(adesso);
                }
                self.dopo_l_impronta(per);
            } else {
                self.senza_l_impronta(per, esito);
            }
        }
        if self.blocco.bloccata && self.blocco.da_chiedere && ctx.input(|i| i.focused) {
            self.blocco.da_chiedere = false;
            self.con_l_impronta(PerCosa::Sblocca);
        }
    }

    /// Il fuoco perso (`perso`) o ritrovato: l'ora dell'uscita, e al ritorno dopo qualche minuto
    /// l'app si blocca.
    pub(crate) fn fuoco_e_blocco(&mut self, perso: bool, ritrovato: bool) {
        let adesso = tascabile_platform::dall_accensione();
        if perso {
            self.blocco.fuori_dal = Some(adesso);
        }
        if ritrovato {
            if self.impostazioni.blocco && !self.blocco.bloccata && self.blocco.da_bloccare(adesso) {
                self.blocca();
            }
            self.blocco.fuori_dal = None;
            // Quello che aspettava il ritorno: l'app non si è bloccata, parte adesso.
            if !self.blocco.bloccata {
                for uscita in std::mem::take(&mut self.blocco.trattenute) {
                    self.consegna(uscita);
                }
            }
        }
    }

    /// L'unico punto da cui un file esce dall'app verso un'altra, col foglio di condivisione, con
    /// la stampa di sistema o con «Apri con un'altra app» (audit del 27/11, A3). Il file può arrivare molto dopo il tocco che
    /// l'ha chiesto: lo prepara un thread, e mentre l'app è fuori nessuno lo prende. Con l'app
    /// bloccata non esce niente, e il file preparato si toglie. Col blocco acceso e l'app senza
    /// fuoco aspetta il ritorno: lì si decide se l'app si blocca (e allora non esce) o no (e
    /// allora parte). Prima il foglio di condivisione si apriva sopra la schermata del blocco.
    pub(crate) fn manda_fuori(&mut self, uscita: Uscita) {
        if self.blocco.bloccata {
            self.butta(uscita);
        } else if self.impostazioni.blocco && !self.aveva_il_fuoco {
            diagnosi(format!("blocco: {} trattenuta fino al ritorno nell'app", uscita.nome()));
            self.blocco.trattenute.push(uscita);
        } else {
            self.consegna(uscita);
        }
    }

    fn consegna(&mut self, uscita: Uscita) {
        match uscita {
            Uscita::Condividi { percorso, mime, titolo } => self.piattaforma.condividi_file(&percorso, &mime, crate::t(titolo)),
            Uscita::Stampa { percorso, nome } => self.piattaforma.stampa(&percorso, &nome),
            Uscita::CondividiTanti { percorsi, titolo } => self.piattaforma.condividi_tanti(&percorsi, crate::t(titolo)),
            Uscita::Testo { testo, titolo } => self.piattaforma.condividi_testo(testo.testo(), crate::t(titolo)),
            Uscita::ApriFuori { percorso, scegli } => {
                use tascabile_platform::NonSiApreFuori;
                let (titolo, nessuna) = (crate::t(crate::gestore::APRI_FUORI), crate::t(crate::gestore::NESSUNA_APP));
                match self.piattaforma.apri_con_altra_app(&percorso, scegli, titolo, nessuna) {
                    Ok(()) => {}
                    Err(NonSiApreFuori::Pacchetto) => self.avviso_breve.avvisa(crate::gestore::NON_SI_INSTALLA),
                    Err(NonSiApreFuori::Fuori | NonSiApreFuori::Nascosto) => self.avviso_breve.avvisa(crate::gestore::NON_SI_APRE_FUORI),
                }
            }
        }
    }

    /// Un'uscita che non parte: i file preparati in `condivisi/` si tolgono, con la loro
    /// sottocartella (che è solo loro), e dopo lo sblocco si dice che va rifatta.
    fn butta(&mut self, uscita: Uscita) {
        diagnosi(format!("blocco: {} non partita, app bloccata", uscita.nome()));
        let cache = self.piattaforma.cartella_cache();
        for percorso in uscita.percorsi() {
            tascabile_platform::togli_il_condiviso(&cache, percorso);
        }
        self.blocco.uscita_buttata = true;
    }

    /// Blocca l'app: si vede solo la schermata del blocco, la tastiera si chiude e i suoi tasti non
    /// arrivano a nessuno; per la firma e le Impostazioni l'impronta si richiede.
    pub(crate) fn blocca(&mut self) {
        self.blocco.bloccata = true;
        self.blocco.da_chiedere = true;
        self.blocco.riuscita_dall_accensione = None;
        self.blocco.firma_dall_accensione = None;
        self.blocco.in_corso = None;
        self.blocco.messaggio = None;
        // Audit del 27/11, A3: quello che aspettava di uscire non esce, e la presentazione si
        // chiude (sullo schermo esterno restava l'ultima slide).
        for uscita in std::mem::take(&mut self.blocco.trattenute) {
            self.butta(uscita);
        }
        self.esci_dalla_presentazione();
        // Audit del 27/11, A4: l'elenco delle firme salvate non resta aperto dietro il blocco.
        self.le_mie_firme.chiudi();
        // «Nascondi i dati personali»: i suoi dialoghi non restano aperti dietro il blocco.
        self.pseudonimi_al_blocco();
        self.conferma_scrittura_pdf(false);
        // Audit del 27/11, A5: i campi segreti si svuotano mentre hanno ancora la tastiera, così
        // anche lei riceve il campo vuoto: la password di un PDF protetto (il dialogo si chiude)
        // e quella nuova di «Proteggi».
        self.annulla_password();
        // E quella di un archivio da estrarre (piano del gestore dei file, compito 17).
        self.annulla_la_password_dell_archivio();
        self.chiudi_campo_pagine();
        self.piattaforma.hide_keyboard();
        self.fuoco_al_documento();
        if let Some(e) = self.editor_mut() {
            e.ponte.chiudi();
        }
        // Qualunque campo avesse la tastiera (anche una casella di un modulo, che può essere una
        // password): alla tastiera uno stato vuoto, più nuovo di tutti quelli dati finora. Prima
        // teneva l'ultimo testo scritto finché un altro campo non le dava il suo.
        let versione = self.versioni.versione() + 1;
        self.versioni.continua_dalla_versione(versione);
        if let Some(e) = self.editor_mut() {
            e.ponte.continua_dalla_versione(versione);
        }
        self.piattaforma.set_ime_state(String::new(), 0, 0, versione);
        diagnosi("blocco: app bloccata");
    }

    /// L'impronta è riuscita (o ne era riuscita una da poco): si fa quello che aspettava.
    fn dopo_l_impronta(&mut self, per: PerCosa) {
        match per {
            PerCosa::Firma(i) => self.posa_la_firma_salvata(i),
            PerCosa::Sblocca => {
                self.blocco.bloccata = false;
                self.blocco.messaggio = None;
                diagnosi("blocco: app sbloccata");
                if std::mem::take(&mut self.blocco.uscita_buttata) {
                    self.avviso_breve.avvisa(USCITA_BUTTATA);
                }
            }
            PerCosa::AccendiBlocco => self.scegli_blocco(true),
            PerCosa::SpegniBlocco => self.scegli_blocco(false),
            PerCosa::SpegniImprontaFirma => self.scegli_impronta_firma(false),
            PerCosa::SpegniRiservata => self.scegli_riservata(false),
            PerCosa::LeMieFirme => self.apri_le_mie_firme(),
        }
    }

    /// L'impronta annullata, non riuscita o impossibile (telefono senza blocco dello schermo).
    fn senza_l_impronta(&mut self, per: PerCosa, esito: EsitoImpronta) {
        let senza_blocco = esito == EsitoImpronta::SenzaBlocco;
        let errore = esito == EsitoImpronta::Errore;
        match per {
            PerCosa::Firma(_) => {
                if let Some(p) = self.pdf.as_mut() {
                    p.compila.firma.dove = None;
                }
                if senza_blocco {
                    self.avviso_breve.avvisa(SENZA_BLOCCO_FIRMA);
                } else if errore {
                    self.avviso_breve.avvisa(FIRMA_NON_RIUSCITA);
                }
            }
            // Un telefono senza blocco dello schermo l'app non la può bloccare: chi ha il telefono
            // ha già tutto. Per togliere il blocco dello schermo Android chiede il PIN.
            PerCosa::Sblocca if senza_blocco => {
                self.blocco.bloccata = false;
                self.scegli_blocco(false);
                self.avviso_breve.avvisa(BLOCCO_SPENTO);
            }
            PerCosa::Sblocca => self.blocco.messaggio = errore.then_some(NON_RIUSCITA),
            PerCosa::AccendiBlocco if senza_blocco => self.avviso_breve.avvisa(BLOCCO_SENZA_BLOCCO),
            PerCosa::SpegniBlocco if senza_blocco => self.scegli_blocco(false),
            PerCosa::SpegniImprontaFirma if senza_blocco => self.scegli_impronta_firma(false),
            PerCosa::SpegniRiservata if senza_blocco => self.scegli_riservata(false),
            PerCosa::AccendiBlocco | PerCosa::SpegniBlocco | PerCosa::SpegniImprontaFirma | PerCosa::SpegniRiservata => {
                if errore {
                    self.avviso_breve.avvisa(NON_CAMBIATA);
                }
            }
            // Come per posare la firma: senza un blocco dello schermo non c'è modo di sapere chi
            // ha il telefono in mano, e le firme restano chiuse.
            PerCosa::LeMieFirme => {
                if senza_blocco {
                    self.avviso_breve.avvisa(SENZA_BLOCCO_FIRMA);
                } else if errore {
                    self.avviso_breve.avvisa(NON_RIUSCITA);
                }
            }
        }
    }

    /// L'interruttore del blocco toccato nelle Impostazioni: acceso o spento dopo l'impronta.
    pub(crate) fn tocca_blocco(&mut self) {
        self.con_l_impronta(if self.impostazioni.blocco { PerCosa::SpegniBlocco } else { PerCosa::AccendiBlocco });
    }

    /// L'interruttore dell'impronta per la firma toccato: si accende subito, si spegne dopo
    /// l'impronta.
    pub(crate) fn tocca_impronta_firma(&mut self) {
        if self.impostazioni.impronta_firma {
            self.con_l_impronta(PerCosa::SpegniImprontaFirma);
        } else {
            self.scegli_impronta_firma(true);
        }
    }

    /// L'interruttore della modalità riservata toccato: si accende subito, si spegne dopo
    /// l'impronta (audit del 27/11, A4: prima chi aveva in mano il telefono sbloccato la spegneva
    /// e registrava lo schermo).
    pub(crate) fn tocca_riservata(&mut self) {
        if self.impostazioni.riservata {
            self.con_l_impronta(PerCosa::SpegniRiservata);
        } else {
            self.scegli_riservata(true);
        }
    }

    fn scegli_riservata(&mut self, accesa: bool) {
        match impostazioni::scrivi_riservata(&self.piattaforma.cartella_app(), accesa) {
            Ok(()) => {
                diagnosi(if accesa { "impostazioni: modalità riservata accesa" } else { "impostazioni: modalità riservata spenta" });
                self.impostazioni.riservata = accesa;
                self.piattaforma.riservata(accesa);
            }
            Err(e) => {
                diagnosi(format!("impostazioni: modalità riservata non scritta ({:?})", e.kind()));
                self.errore = Some(Errore { titolo: crate::NON_SALVATO, testo: "Non riesco a salvare la scelta nelle Impostazioni.".to_string() });
            }
        }
    }

    fn scegli_blocco(&mut self, acceso: bool) {
        match impostazioni::scrivi_blocco(&self.piattaforma.cartella_app(), acceso) {
            Ok(()) => {
                diagnosi(if acceso { "impostazioni: blocco dell'app acceso" } else { "impostazioni: blocco dell'app spento" });
                self.impostazioni.blocco = acceso;
                // Revisione esterna del 3/11 (D4): col blocco acceso anche la modalità riservata,
                // se non c'era già (screenshot, registrazioni e anteprima delle app recenti neri).
                // Resta spegnibile a mano nelle Impostazioni.
                if acceso && !self.impostazioni.riservata {
                    match impostazioni::scrivi_riservata(&self.piattaforma.cartella_app(), true) {
                        Ok(()) => {
                            diagnosi("impostazioni: modalità riservata accesa col blocco");
                            self.impostazioni.riservata = true;
                            self.piattaforma.riservata(true);
                        }
                        Err(e) => diagnosi(format!("impostazioni: modalità riservata non scritta ({:?})", e.kind())),
                    }
                }
            }
            Err(e) => {
                diagnosi(format!("impostazioni: blocco dell'app non scritto ({:?})", e.kind()));
                self.errore = Some(Errore { titolo: crate::NON_SALVATO, testo: "Non riesco a salvare la scelta nelle Impostazioni.".to_string() });
            }
        }
    }

    fn scegli_impronta_firma(&mut self, accesa: bool) {
        match impostazioni::scrivi_impronta_firma(&self.piattaforma.cartella_app(), accesa) {
            Ok(()) => {
                diagnosi(if accesa { "impostazioni: impronta per la firma accesa" } else { "impostazioni: impronta per la firma spenta" });
                self.impostazioni.impronta_firma = accesa;
            }
            Err(e) => {
                diagnosi(format!("impostazioni: impronta per la firma non scritta ({:?})", e.kind()));
                self.errore = Some(Errore { titolo: crate::NON_SALVATO, testo: "Non riesco a salvare la scelta nelle Impostazioni.".to_string() });
            }
        }
    }

    /// Per le schermate: l'app bloccata, con l'impronta finta che risponde «annullata» (sul PC).
    #[doc(hidden)]
    #[cfg(not(target_os = "android"))]
    pub fn blocca_di_prova(&mut self) {
        self.piattaforma.simula_impronta(EsitoImpronta::Annullata);
        self.blocca();
    }

    /// Per le schermate: di nuovo sbloccata.
    #[doc(hidden)]
    pub fn sblocca_di_prova(&mut self) {
        self.blocco.bloccata = false;
    }

    /// La schermata del blocco, al posto di tutto il resto.
    pub(crate) fn mostra_bloccata(&mut self, ui: &mut egui::Ui) {
        let zona = ui.ctx().content_rect();
        let ctx = ui.ctx().clone();
        let testo = self.blocco.messaggio.unwrap_or(SPIEGA_BLOCCATA);
        let mut sblocca = false;
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(zona.shrink2(egui::vec2(24.0, 0.0))).layout(egui::Layout::top_down(egui::Align::Center)),
            |ui| {
                ui.add_space((zona.height() * 0.28).max(24.0));
                ui.label(RichText::new(icone::LOCK).font(Carattere::Icona.font(&ctx, 48.0)).color(tema::inchiostro()));
                ui.add_space(16.0);
                ui.label(RichText::new(t(BLOCCATA)).font(Carattere::Titolo.font(&ctx, 24.0)).color(tema::inchiostro()));
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(t(testo)).font(Carattere::Testo.font(&ctx, 16.0)).color(tema::matita())).wrap());
                ui.add_space(24.0);
                sblocca = ui.add(Pulsante::new(SBLOCCA, Peso::Principale).icona(icone::LOCK_OPEN)).clicked();
            },
        );
        if sblocca {
            self.con_l_impronta(PerCosa::Sblocca);
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn si_blocca_solo_dopo_qualche_minuto_fuori() {
        // Tutto sull'orologio dall'accensione.
        let adesso = Duration::from_secs(10_000);
        let mut b = Blocco::default();
        assert!(!b.da_bloccare(adesso), "mai uscita");
        b.fuori_dal = Some(adesso - Duration::from_secs(30));
        assert!(!b.da_bloccare(adesso));
        b.fuori_dal = Some(adesso - BLOCCO_DOPO);
        assert!(b.da_bloccare(adesso));
        // Un'uscita dopo «adesso» non può succedere; se succedesse, si blocca.
        b.fuori_dal = Some(adesso + Duration::from_secs(3600));
        assert!(b.da_bloccare(adesso));
        // Fuori per la finestra dell'impronta, riuscita: non si blocca.
        b.fuori_dal = Some(adesso - BLOCCO_DOPO);
        b.riuscita_dall_accensione = Some(adesso - Duration::from_secs(1));
        assert!(!b.da_bloccare(adesso));
        // Un'impronta di prima dell'uscita non conta.
        b.riuscita_dall_accensione = Some(adesso - BLOCCO_DOPO - Duration::from_secs(1));
        assert!(b.da_bloccare(adesso));
    }

    /// Audit del 27/11, A1: l'assenza si misura sull'orologio dall'accensione, che le Impostazioni
    /// del telefono non spostano. Prima si misurava sull'ora di sistema: rimessa a mano a un
    /// minuto dopo l'uscita, dieci minuti veri fuori non bloccavano l'app; e un'impronta
    /// registrata con l'ora avanti toglieva il blocco a ogni uscita dopo.
    #[test]
    fn audit_a1_l_ora_del_telefono_non_conta_per_il_blocco() {
        let uscita = tascabile_platform::dall_accensione();
        let mut b = Blocco { fuori_dal: Some(uscita), ..Blocco::default() };
        // Dieci minuti veri fuori: si blocca, qualunque ora dica il telefono (qui non entra).
        assert!(b.da_bloccare(uscita + Duration::from_secs(600)));
        assert!(!b.da_bloccare(uscita + Duration::from_secs(60)), "un minuto vero fuori: no");
        // Un'impronta di prima dell'uscita non toglie il blocco, per quanto «avanti» fosse l'ora.
        b.riuscita_dall_accensione = uscita.checked_sub(Duration::from_secs(1));
        assert!(b.da_bloccare(uscita + Duration::from_secs(600)));
    }

    #[test]
    fn un_impronta_vale_cinque_minuti_e_non_con_l_orologio_indietro() {
        // Sull'orologio dall'accensione, che l'ora del telefono non sposta (revisione del 3/11, M4).
        let adesso = Duration::from_secs(10_000);
        let mut b = Blocco::default();
        assert!(!b.recente(adesso));
        b.firma_dall_accensione = Some(adesso - Duration::from_secs(60));
        assert!(b.recente(adesso));
        b.firma_dall_accensione = Some(adesso - VALE_UN_IMPRONTA);
        assert!(!b.recente(adesso));
        b.firma_dall_accensione = Some(adesso + Duration::from_secs(60));
        assert!(!b.recente(adesso));
        // Audit del 27/11, A2: un'impronta riuscita per un'altra cosa (sbloccare l'app, cambiare
        // una protezione) non apre la grazia della firma.
        b.firma_dall_accensione = None;
        b.riuscita_dall_accensione = Some(adesso - Duration::from_secs(1));
        assert!(!b.recente(adesso));
        // L'orologio dall'accensione va avanti da solo.
        let a = tascabile_platform::dall_accensione();
        assert!(tascabile_platform::dall_accensione() >= a);
    }
}
