//! «Elimina» con la doppia domanda (richiesta dell'autore del 14/12/2026: «elimina va con doppia
//! richiesta e il pulsante di conferma deve rimanere grigio per 2 secondi il tempo che la persona
//! legga che deve confermare l'eliminazione dei file e che i file vanno nel cestino»).
//!
//! La prima domanda dice il nome (o quante voci) e dove vanno: nel cestino di Tascabile, per 30
//! giorni. Con «Elimina» arriva la seconda, «Confermi l'eliminazione?», che lo ripete: il suo
//! «Conferma» resta grigio per [`ATTESA_CONFERMA`] secondi da quando si vede. «Annulla», un tocco
//! fuori o Indietro, a tutti e due i passi, lasciano tutto com'è. Le voci vanno poi nel cestino
//! col lavoro di sempre (`Lavoro::Butta`), che salta il documento aperto e le cartelle protette.
//!
//! Le stesse due domande per la sezione «File» (menu di un file o di una cartella, barra della
//! selezione), per la Home (menu di un recente o di un file trovato) e per il documento aperto,
//! dal suo menu. Il documento aperto si chiude prima senza salvare, come con «Non salvare» (le
//! sue copie di recupero se ne vanno), e se ha modifiche la prima domanda dice che si perdono. Un
//! documento arrivato da un'altra app non si elimina: è suo. E dalla Home e dal documento aperto
//! si buttano solo i file della memoria del telefono, gli stessi che la sezione «File» mostra
//! ([`nella_memoria_del_telefono`]): il cestino copia le voci che arrivano da un'altra memoria, e
//! un file della cartella privata dell'app finirebbe nella memoria che leggono le altre app.
//!
//! Nella diagnosi i passi e quante voci, mai i nomi.

use std::path::{Component, Path, PathBuf};

use eframe::egui;
use tascabile_files::{ContoFile, GIORNI_NEL_CESTINO};
use tascabile_platform::diagnosi;
use tascabile_touch::{ATTESA_CONFERMA, Attesa, Dialogo, Peso, RispostaDialogo, t};

use crate::gestore::archivio::nome_da_mostrare;
use crate::gestore::frase_del_conto;
use crate::gestore::lavori::Lavoro;
use crate::{Errore, Schermata, TascabileApp, home};

/// Il pulsante della prima domanda, e la voce dei menu.
pub(crate) const ELIMINA: &str = "Elimina";
pub(crate) const ANNULLA: &str = "Annulla";
/// Il titolo della seconda domanda e il suo pulsante, grigio nei primi secondi.
pub(crate) const CONFERMI: &str = "Confermi l'eliminazione?";
pub(crate) const CONFERMA: &str = "Conferma";
/// Nella prima domanda, per il documento aperto con modifiche non salvate.
pub(crate) const MODIFICHE_PERSE: &str = "Le modifiche non salvate si perdono.";
/// Sotto «Elimina», in rosso, nel menu del documento aperto.
pub(crate) const NEL_CESTINO: &str = "Va nel cestino di Tascabile";
/// Il titolo dell'avviso quando non si elimina, e i perché.
pub(crate) const NON_ELIMINATO: &str = "Non eliminato";
pub(crate) const DA_ALTRA_APP: &str =
    "Questo documento è arrivato da un'altra app ed è suo: qui non si elimina. Se non ti serve più, toglilo dai recenti.";
pub(crate) const NON_E_UN_FILE: &str = "Questo documento non è ancora un file: non c'è niente da eliminare.";
pub(crate) const FUORI_DALLA_MEMORIA: &str = "Questo file non sta nella memoria del telefono: da qui non si elimina.";
/// Un salvataggio del PDF in corso scrive sul file: né rinominarlo né eliminarlo finché non finisce.
pub(crate) const STA_SALVANDO: &str = "Sto ancora salvando: riprova fra un momento.";

/// Il passo della doppia domanda.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Passo {
    /// «Eliminare «Verbale.docx»?», con Annulla ed Elimina.
    Prima,
    /// «Confermi l'eliminazione?», con Annulla e Conferma, grigio finché l'attesa non è finita.
    Seconda(Attesa),
}

/// La doppia domanda prima di buttare `voci` nel cestino.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DomandaElimina {
    pub(crate) voci: Vec<PathBuf>,
    /// Il nome, se la voce è una: le domande lo dicono.
    nome: Option<String>,
    /// Se fra le voci c'è una cartella, quanti file ci sono in tutto e quanto pesano (revisione
    /// del 12/12, M3).
    conto: Option<ContoFile>,
    /// Il documento aperto, dal suo menu, con modifiche non salvate: la prima domanda dice che si
    /// perdono.
    modifiche: bool,
    passo: Passo,
}

impl DomandaElimina {
    pub(crate) fn nuova(voci: Vec<PathBuf>, nome: Option<String>, conto: Option<ContoFile>, modifiche: bool) -> DomandaElimina {
        diagnosi(format!("elimina: chiesto, {} voci", voci.len()));
        DomandaElimina { voci, nome, conto, modifiche, passo: Passo::Prima }
    }

    /// Disegna la domanda del passo di adesso. `Some(true)`: confermata alla seconda domanda,
    /// col pulsante già acceso; `Some(false)`: annullata (Annulla o un tocco fuori, a uno dei due
    /// passi); `None`: si aspetta una risposta.
    pub(crate) fn mostra(&mut self, ctx: &egui::Context) -> Option<bool> {
        // I nomi dei file veri come quelli delle voci di un archivio: senza a capo né caratteri
        // che girano il verso, accorciati se lunghi (revisione del 12/12, D3).
        let nome = self.nome.as_deref().map(nome_da_mostrare);
        let una = self.voci.len() == 1;
        match &mut self.passo {
            Passo::Prima => {
                let titolo = match &nome {
                    Some(n) => tascabile_touch::tf!("Eliminare «{}»?", n),
                    None => tascabile_touch::tf!("Eliminare {} elementi?", self.voci.len()),
                };
                let mut testo = if una {
                    tascabile_touch::tf!("Va nel cestino di Tascabile: per {} giorni si può ripristinare.", GIORNI_NEL_CESTINO)
                } else {
                    tascabile_touch::tf!("Vanno nel cestino di Tascabile: per {} giorni si possono ripristinare.", GIORNI_NEL_CESTINO)
                };
                if let Some(conto) = &self.conto {
                    testo = format!("{}\n{testo}", frase_del_conto(conto));
                }
                if self.modifiche {
                    testo = format!("{testo}\n{}", t(MODIFICHE_PERSE));
                }
                let risposta = Dialogo::new(egui::Id::new("elimina_prima_domanda"), &titolo)
                    .testo(&testo)
                    .pulsante(ANNULLA, Peso::Testo)
                    .pulsante(ELIMINA, Peso::Principale)
                    .mostra(ctx)?;
                if risposta == RispostaDialogo::Pulsante(1) {
                    diagnosi("elimina: sì alla prima domanda");
                    self.passo = Passo::Seconda(Attesa::default());
                    return None;
                }
                diagnosi("elimina: annullato alla prima domanda");
                Some(false)
            }
            Passo::Seconda(attesa) => {
                let pronta = attesa.finita(ctx, ATTESA_CONFERMA);
                let testo = match &nome {
                    Some(n) if una => tascabile_touch::tf!(
                        "Tocca «Conferma» per eliminare «{}»: va nel cestino di Tascabile, dove resta {} giorni.",
                        n,
                        GIORNI_NEL_CESTINO
                    ),
                    _ => tascabile_touch::tf!(
                        "Tocca «Conferma» per eliminare {} elementi: vanno nel cestino di Tascabile, dove restano {} giorni.",
                        self.voci.len(),
                        GIORNI_NEL_CESTINO
                    ),
                };
                let risposta = Dialogo::new(egui::Id::new("elimina_seconda_domanda"), CONFERMI)
                    .testo(&testo)
                    .pulsante(ANNULLA, Peso::Testo)
                    .pulsante_spento(CONFERMA, Peso::Principale, !pronta)
                    .mostra(ctx)?;
                if risposta == RispostaDialogo::Pulsante(1) && pronta {
                    diagnosi("elimina: confermato alla seconda domanda");
                    return Some(true);
                }
                diagnosi("elimina: annullato alla seconda domanda");
                Some(false)
            }
        }
    }
}

/// Vero se `percorso` sta nella memoria del telefono sotto `radice` (la stessa della sezione
/// «File») e non è la radice stessa. Un file che c'è si giudica dal suo percorso vero, coi
/// collegamenti seguiti e i «..» risolti; uno che non c'è più com'è scritto, senza «..» dopo la
/// radice (il lavoro del cestino poi lo salta).
pub(crate) fn nella_memoria_del_telefono(percorso: &Path, radice: &Path) -> bool {
    let radice_vera = std::fs::canonicalize(radice).unwrap_or_else(|_| radice.to_path_buf());
    match std::fs::canonicalize(percorso) {
        Ok(vero) => vero.starts_with(&radice_vera) && vero != radice_vera,
        Err(_) => percorso
            .strip_prefix(radice)
            .is_ok_and(|resto| !resto.as_os_str().is_empty() && resto.components().all(|c| matches!(c, Component::Normal(_)))),
    }
}

/// «Elimina» chiesto dalla Home o dal menu del documento aperto: la doppia domanda, il documento
/// aperto da chiudere prima (se viene dal suo menu) e la schermata da cui si è chiesto.
pub(crate) struct DaEliminare {
    pub(crate) domanda: DomandaElimina,
    aperto: Option<PathBuf>,
    schermata: Schermata,
}

impl TascabileApp {
    /// «Elimina» nel menu di un recente o di un file trovato della Home: la doppia domanda. Un
    /// documento arrivato da un'altra app non si elimina: lo dice.
    pub(crate) fn chiedi_di_eliminare(&mut self, chiave: &str, nome: &str) {
        if home::e_uri(chiave) {
            diagnosi("elimina: documento di un'altra app, non si elimina");
            self.errore = Some(Errore { titolo: NON_ELIMINATO, testo: t(DA_ALTRA_APP).to_string() });
            return;
        }
        if !nella_memoria_del_telefono(Path::new(chiave), &self.piattaforma.radice_archivio()) {
            diagnosi("elimina: file fuori dalla memoria del telefono, non si elimina");
            self.errore = Some(Errore { titolo: NON_ELIMINATO, testo: t(FUORI_DALLA_MEMORIA).to_string() });
            return;
        }
        let domanda = DomandaElimina::nuova(vec![PathBuf::from(chiave)], Some(nome.to_string()), None, false);
        self.elimina = Some(DaEliminare { domanda, aperto: None, schermata: self.schermata });
    }

    /// Il file del documento aperto (percorso o URI; nessuno per un documento mai salvato) e il
    /// suo nome, se un documento è aperto.
    pub(crate) fn file_dell_aperto(&self) -> Option<(Option<String>, String)> {
        if let Some(e) = self.editor() {
            let chiave = match &e.origine {
                tascabile_word::salva::Origine::File(p) => Some(p.to_string_lossy().into_owned()),
                tascabile_word::salva::Origine::Uri { uri, .. } => Some(uri.clone()),
                _ => None,
            };
            return Some((chiave, e.nome.clone()));
        }
        if let Some(p) = self.pdf.as_ref() {
            return Some((p.chiave.clone(), p.nome.clone()));
        }
        if let Some(s) = self.slide.as_ref() {
            return Some((s.chiave.clone(), s.nome_del_file().to_string()));
        }
        self.foglio.as_ref().map(|f| (f.chiave.clone(), f.nome.clone()))
    }

    /// «Elimina» nel menu del documento aperto: la doppia domanda, che dice anche se le modifiche
    /// non salvate si perdono. Un documento mai salvato o arrivato da un'altra app no, e nemmeno
    /// un PDF mentre si salva.
    pub(crate) fn elimina_documento_aperto(&mut self) {
        let Some((chiave, nome)) = self.file_dell_aperto() else { return };
        let Some(chiave) = chiave else {
            diagnosi("elimina: documento mai salvato");
            self.avviso_breve.avvisa(NON_E_UN_FILE);
            return;
        };
        if home::e_uri(&chiave) {
            diagnosi("elimina: documento di un'altra app, non si elimina");
            self.errore = Some(Errore { titolo: NON_ELIMINATO, testo: t(DA_ALTRA_APP).to_string() });
            return;
        }
        if !nella_memoria_del_telefono(Path::new(&chiave), &self.piattaforma.radice_archivio()) {
            diagnosi("elimina: file fuori dalla memoria del telefono, non si elimina");
            self.errore = Some(Errore { titolo: NON_ELIMINATO, testo: t(FUORI_DALLA_MEMORIA).to_string() });
            return;
        }
        if self.pdf.as_ref().is_some_and(|p| p.motore.scrive()) {
            diagnosi("elimina: il pdf si sta salvando, si aspetta");
            self.avviso_breve.avvisa(STA_SALVANDO);
            return;
        }
        // Il campo di un modulo che si sta scrivendo va al motore prima di chiedere, come per
        // «Salvare le modifiche?»: la domanda dice giusto se ci sono modifiche.
        self.conferma_scrittura_pdf(true);
        let modifiche = self.modifiche_da_salvare();
        let percorso = PathBuf::from(&chiave);
        let domanda = DomandaElimina::nuova(vec![percorso.clone()], Some(nome), None, modifiche);
        self.elimina = Some(DaEliminare { domanda, aperto: Some(percorso), schermata: self.schermata });
    }

    /// La doppia domanda, se c'è, sopra la schermata da cui si è chiesta. Se intanto la schermata
    /// è cambiata (un documento arrivato con «Apri con») o il documento aperto non è più quello,
    /// la domanda se ne va senza fare niente. Confermata: il documento aperto si chiude senza
    /// salvare, poi le voci vanno nel cestino.
    pub(crate) fn mostra_domanda_elimina(&mut self, ctx: &egui::Context) {
        let Some(d) = self.elimina.as_ref() else { return };
        let cambiata = d.schermata != self.schermata || (d.aperto.is_some() && self.documento_aperto() != d.aperto);
        if cambiata {
            diagnosi("elimina: la schermata è cambiata, la domanda se ne va");
            self.elimina = None;
            return;
        }
        let Some(si) = self.elimina.as_mut().and_then(|d| d.domanda.mostra(ctx)) else { return };
        let Some(d) = self.elimina.take() else { return };
        if !si {
            return;
        }
        if d.aperto.is_some() {
            // Come «Non salvare»: le sue copie di recupero se ne vanno, e i lavori non lo vedono
            // più aperto.
            diagnosi("elimina: il documento aperto si chiude senza salvare");
            self.torna_alla_home();
            self.dice_ai_lavori_i_documenti_aperti();
        }
        self.avvia_lavoro(Lavoro::Butta { voci: d.domanda.voci });
    }

    /// Indietro con la doppia domanda aperta: vale Annulla. Vero se c'era.
    pub(crate) fn indietro_elimina(&mut self) -> bool {
        if self.elimina.take().is_none() {
            return false;
        }
        diagnosi("elimina: annullato con Indietro");
        true
    }
}
