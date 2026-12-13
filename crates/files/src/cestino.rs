//! Il cestino dell'app: dove va un file eliminato, per poterlo riprendere (piano del gestore dei
//! file del 10/12, compito 4; progetto dell'11/11, strada A).
//!
//! Sta in `Documents/Tascabile/.cestino`, nascosto, con un `.nomedia` (la galleria non mostra le
//! foto buttate). Ogni voce buttata ha la sua cartella, col file (o la cartella) in `dentro/` e
//! una scheda che ricorda da dove veniva e quando è stata buttata:
//!
//! ```text
//! .cestino/
//!   .nomedia
//!   1765400000-0/
//!     scheda.json
//!     dentro/
//!       Verbale.docx
//!       Verbale.docx.ots
//! ```
//!
//! Una scheda per voce, non un indice unico: una scheda rovinata non tocca le altre, e una voce
//! senza scheda si riprende lo stesso (torna in `Documents/Tascabile`). Buttare e ripristinare
//! sono spostamenti con le regole di `operazioni`: niente si sostituisce, la prova del timestamp
//! va e torna col suo file, il documento aperto non si butta.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::cartelle::cartella_tascabile;
use crate::lavoro::{Avanzamento, Esito, Motivo};
use crate::operazioni::{
    Coppie, Fermata, Regole, misura, motivo_di_lettura, motivo_di_scrittura, senza_le_prove_dei_loro_file, sposta_una_voce, tocca_l_aperto,
    tocca_una_protetta,
};
use crate::recenti::scrivi_tutto_o_niente;
use crate::spazio::spazio_libero;

/// Dopo quanti giorni una voce buttata se ne va per sempre.
pub const GIORNI_NEL_CESTINO: u64 = 30;

const NOME_DEL_CESTINO: &str = ".cestino";
const SCHEDA: &str = "scheda.json";
const DENTRO: &str = "dentro";

/// Dove sta il cestino sotto `radice` (la memoria condivisa del telefono), senza leggere il disco:
/// `Documents/Tascabile/.cestino`. È la cartella che l'app protegge (`Regole::protette`,
/// revisione del 12/12, A1): non si copia, non entra in un archivio, non si sposta.
pub fn cartella_del_cestino(radice: &Path) -> PathBuf {
    cartella_tascabile(radice).join(NOME_DEL_CESTINO)
}

/// Una voce nel cestino.
#[derive(Clone, PartialEq, Eq)]
pub struct Buttato {
    /// Il nome della sua cartella nel cestino.
    pub id: String,
    pub nome: String,
    /// Dov'era: il ripristino la riporta lì.
    pub origine: PathBuf,
    /// Quando è stata buttata, in secondi UTC.
    pub quando: u64,
    pub byte: u64,
    pub cartella: bool,
}

/// Senza il nome e il posto di prima, fuori dalle prove di questo crate: vedi
/// [`crate::lavoro::NOMI_NEL_DEBUG`].
impl std::fmt::Debug for Buttato {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut scritto = f.debug_struct("Buttato");
        scritto.field("id", &self.id);
        if crate::lavoro::NOMI_NEL_DEBUG {
            scritto.field("nome", &self.nome).field("origine", &self.origine);
        }
        scritto.field("quando", &self.quando).field("byte", &self.byte).field("cartella", &self.cartella).finish()
    }
}

/// Quello che la scheda ricorda di una voce.
#[derive(Serialize, Deserialize)]
struct Scheda {
    nome: String,
    origine: PathBuf,
    quando: u64,
    byte: u64,
    cartella: bool,
}

/// Il cestino, letto dal disco.
pub struct Cestino {
    /// La memoria condivisa del telefono: un ripristino non porta mai fuori da qui.
    radice: PathBuf,
    cartella: PathBuf,
    /// Dove torna una voce che non sa più da dove veniva: `Documents/Tascabile`.
    ripiego: PathBuf,
    voci: Vec<Buttato>,
}

impl Cestino {
    /// Il cestino sotto `radice` (la memoria condivisa del telefono), con le voci che ci sono. Non
    /// lo crea: lo crea la prima voce buttata. Toglie le cartelle vuote lasciate da un lavoro
    /// interrotto.
    pub fn apri(radice: &Path) -> io::Result<Cestino> {
        let ripiego = cartella_tascabile(radice);
        let mut cestino = Cestino { radice: radice.to_path_buf(), cartella: ripiego.join(NOME_DEL_CESTINO), ripiego, voci: Vec::new() };
        cestino.rileggi()?;
        Ok(cestino)
    }

    /// Dove sta il cestino.
    pub fn cartella(&self) -> &Path {
        &self.cartella
    }

    /// Le voci, dall'ultima buttata.
    pub fn voci(&self) -> &[Buttato] {
        &self.voci
    }

    /// Dove sta adesso una voce buttata.
    pub fn dove(&self, buttato: &Buttato) -> PathBuf {
        self.cartella.join(&buttato.id).join(DENTRO).join(&buttato.nome)
    }

    fn rileggi(&mut self) -> io::Result<()> {
        self.voci.clear();
        let posti = match fs::read_dir(&self.cartella) {
            Ok(posti) => posti,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        for posto in posti.flatten() {
            if !posto.file_type().is_ok_and(|tipo| tipo.is_dir()) {
                continue;
            }
            let Some(id) = posto.file_name().to_str().map(str::to_owned) else { continue };
            match self.leggi(&id) {
                Some(buttato) => self.voci.push(buttato),
                None => togli_il_posto(&posto.path()),
            }
        }
        self.ordina();
        Ok(())
    }

    fn ordina(&mut self) {
        self.voci.sort_by(|a, b| b.quando.cmp(&a.quando).then_with(|| a.nome.cmp(&b.nome)).then_with(|| a.id.cmp(&b.id)));
    }

    /// La voce che sta nel posto `id`: dalla sua scheda, se è buona e la voce c'è; altrimenti da
    /// quello che c'è in `dentro/` (il file, non la sua prova del timestamp), e allora torna in
    /// `Documents/Tascabile` e la data è quella in cui è arrivata nel cestino.
    fn leggi(&self, id: &str) -> Option<Buttato> {
        let posto = self.cartella.join(id);
        let dentro = posto.join(DENTRO);
        let scheda = fs::read(posto.join(SCHEDA)).ok().and_then(|byte| serde_json::from_slice::<Scheda>(&byte).ok());
        if let Some(s) = scheda
            && nome_semplice(&s.nome)
            && fs::symlink_metadata(dentro.join(&s.nome)).is_ok()
        {
            return Some(Buttato { id: id.to_owned(), nome: s.nome, origine: s.origine, quando: s.quando, byte: s.byte, cartella: s.cartella });
        }
        let mut nomi: Vec<String> = fs::read_dir(&dentro).ok()?.flatten().filter_map(|v| v.file_name().to_str().map(str::to_owned)).collect();
        nomi.sort();
        let nome = nomi.iter().find(|n| !n.strip_suffix(".ots").is_some_and(|file| nomi.iter().any(|altro| altro == file)))?.clone();
        let voce = dentro.join(&nome);
        let meta = fs::symlink_metadata(&voce).ok()?;
        // Senza una data, mai «buttata nel 1970»: la pulizia dei 30 giorni la toglierebbe subito.
        let quando =
            fs::metadata(&dentro).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(u64::MAX, |d| d.as_secs());
        Some(Buttato { id: id.to_owned(), origine: self.ripiego.join(&nome), nome, quando, byte: misura(&voce), cartella: meta.is_dir() })
    }

    /// Butta `voci` nel cestino. `adesso` in secondi UTC.
    pub fn butta(&mut self, voci: &[PathBuf], adesso: u64, regole: &Regole, av: &Avanzamento) -> Esito {
        let voci = senza_le_prove_dei_loro_file(voci);
        let mut esito = Esito::default();
        av.totali(voci.len() as u64, 0);
        if let Err(e) = self.prepara() {
            esito.saltati = voci.iter().map(|v| ((*v).clone(), motivo_di_scrittura(&e))).collect();
            return esito;
        }
        let mut in_fila = voci.into_iter();
        while let Some(voce) = in_fila.next() {
            if av.annullato() {
                esito.annullato = true;
                break;
            }
            match self.butta_una(voce, adesso, regole, av, &mut esito.saltati) {
                Ok((buttato, coppie)) => {
                    self.voci.push(buttato);
                    esito.fatti.extend(coppie);
                }
                Err(Fermata::Annullata) => {
                    esito.annullato = true;
                    break;
                }
                // Lo spazio è finito (una voce di un'altra memoria, che va copiata): ci si
                // ferma, come nelle copie.
                Err(Fermata::Per(Motivo::SpazioFinito)) => {
                    esito.saltati.push((voce.clone(), Motivo::SpazioFinito));
                    esito.saltati.extend(in_fila.map(|dopo| (dopo.clone(), Motivo::SpazioFinito)));
                    break;
                }
                Err(Fermata::Per(motivo)) => esito.saltati.push((voce.clone(), motivo)),
            }
            av.voce_fatta();
        }
        self.ordina();
        esito
    }

    /// Il cestino c'è, col suo `.nomedia`.
    fn prepara(&self) -> io::Result<()> {
        fs::create_dir_all(&self.cartella)?;
        match fs::File::create_new(self.cartella.join(".nomedia")) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => Err(e),
            _ => Ok(()),
        }
    }

    /// Prima il posto e la scheda, poi lo spostamento: un'app chiusa a metà lascia un posto vuoto
    /// (che `apri` toglie) oppure una voce intera, mai una voce senza posto.
    fn butta_una(
        &self,
        voce: &Path,
        adesso: u64,
        regole: &Regole,
        av: &Avanzamento,
        saltati: &mut Vec<(PathBuf, Motivo)>,
    ) -> Result<(Buttato, Coppie), Fermata> {
        let meta = fs::symlink_metadata(voce).map_err(|e| Fermata::from(motivo_di_lettura(&e)))?;
        if meta.is_symlink() {
            return Err(Motivo::Collegamento.into());
        }
        let nome = voce.file_name().and_then(|n| n.to_str()).ok_or(Fermata::Per(Motivo::NonSiLegge))?.to_owned();
        // Il cestino e quello che c'è già dentro non si buttano nel cestino.
        if let (Ok(vera), Ok(cestino)) = (fs::canonicalize(voce), fs::canonicalize(&self.cartella))
            && vera.starts_with(cestino)
        {
            return Err(Motivo::DentroSeStessa.into());
        }
        // Una cartella protetta, o una che ne contiene una (la cartella dell'app, che contiene il
        // cestino): prima del posto, così non resta niente a metà (revisione del 12/12, A1).
        if tocca_una_protetta(voce, regole.protette) {
            return Err(Motivo::Protetta.into());
        }
        // Il documento aperto adesso, chiesto per questa voce (revisione del 12/12, M4): prima
        // del posto, come sopra. Lo spostamento lo richiede comunque prima di muovere la voce.
        if let Ok(vera) = fs::canonicalize(voce)
            && tocca_l_aperto(regole, voce, &vera)
        {
            return Err(Motivo::DocumentoAperto.into());
        }
        let scheda = Scheda { nome, origine: voce.to_path_buf(), quando: adesso, byte: misura(voce), cartella: meta.is_dir() };
        // Un percorso che non è UTF-8 non si scrive nella scheda: non si saprebbe riportarlo lì.
        let byte = serde_json::to_vec(&scheda).map_err(|_| Fermata::Per(Motivo::NonSiLegge))?;
        let (id, posto) = self.nuovo_posto(adesso)?;
        let spostata = scrivi_tutto_o_niente(&posto.join(SCHEDA), &byte)
            .map_err(|e| Fermata::from(motivo_di_scrittura(&e)))
            .and_then(|()| sposta_una_voce(voce, &posto.join(DENTRO), regole, av, saltati));
        match spostata {
            Ok(coppie) => {
                // Il nome con cui la voce è arrivata davvero in `dentro/` (giro di audit del
                // 13/12, A3): il posto sta nella memoria condivisa, e se un'altra app ci ha messo
                // prima un file con lo stesso nome la voce arriva come «nome (2)». La scheda e la
                // voce ricordano quello, altrimenti «Ripristina» riporterebbe il file dell'altra
                // app. Se la scheda non si riscrive, meglio nessuna scheda che una sbagliata.
                let mut scheda = scheda;
                let arrivata = coppie.iter().find(|(da, _)| da == voce).and_then(|(_, a)| a.file_name()).and_then(|n| n.to_str()).map(str::to_owned);
                if let Some(arrivata) = arrivata.filter(|arrivata| *arrivata != scheda.nome) {
                    scheda.nome = arrivata;
                    let riscritta = serde_json::to_vec(&scheda).is_ok_and(|byte| scrivi_tutto_o_niente(&posto.join(SCHEDA), &byte).is_ok());
                    if !riscritta {
                        let _ = fs::remove_file(posto.join(SCHEDA));
                    }
                }
                Ok((Buttato { id, nome: scheda.nome, origine: scheda.origine, quando: adesso, byte: scheda.byte, cartella: scheda.cartella }, coppie))
            }
            Err(fermata) => {
                togli_il_posto(&posto);
                Err(fermata)
            }
        }
    }

    /// Un posto nuovo nel cestino, con la sua `dentro/` vuota: il nome è l'istante più un numero.
    fn nuovo_posto(&self, adesso: u64) -> Result<(String, PathBuf), Fermata> {
        for numero in 0..10_000 {
            let id = format!("{adesso}-{numero}");
            let posto = self.cartella.join(&id);
            match fs::create_dir(&posto) {
                Ok(()) => {
                    if let Err(e) = fs::create_dir(posto.join(DENTRO)) {
                        let _ = fs::remove_dir(&posto);
                        return Err(motivo_di_scrittura(&e).into());
                    }
                    return Ok((id, posto));
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(motivo_di_scrittura(&e).into()),
            }
        }
        Err(Motivo::NonSiScrive.into())
    }

    /// Riporta le voci dov'erano (o, se quel posto non si può più avere, in
    /// `Documents/Tascabile`), con un nome libero se il loro è stato preso.
    pub fn ripristina(&mut self, id: &[String], av: &Avanzamento) -> Esito {
        let mut esito = Esito::default();
        av.totali(id.len() as u64, 0);
        let regole = Regole { aperto: &Vec::new, spazio: &spazio_libero, protette: &[] };
        for id in id {
            if av.annullato() {
                esito.annullato = true;
                break;
            }
            let Some(indice) = self.voci.iter().position(|b| &b.id == id) else {
                esito.saltati.push((self.cartella.clone(), Motivo::Sparito));
                continue;
            };
            let (qui, ritorno) = (self.dove(&self.voci[indice]), self.cartella_di_ritorno(&self.voci[indice]));
            match sposta_una_voce(&qui, &ritorno, &regole, av, &mut esito.saltati) {
                Ok(coppie) => {
                    esito.fatti.extend(coppie);
                    togli_il_posto(&self.cartella.join(&self.voci[indice].id));
                    self.voci.remove(indice);
                }
                Err(Fermata::Annullata) => {
                    esito.annullato = true;
                    break;
                }
                Err(Fermata::Per(motivo)) => esito.saltati.push((qui, motivo)),
            }
            av.voce_fatta();
        }
        esito
    }

    /// La cartella dove torna una voce: quella di prima, ricreata se non c'è più. Se non si può
    /// avere (al suo posto c'è un file, la scheda di memoria è stata tolta) o se la scheda dice un
    /// posto fuori dalla memoria del telefono (una scheda manomessa da un'altra app non deve far
    /// scrivere dove vuole lei), `Documents/Tascabile`. Lo stesso se il posto è dentro il cestino:
    /// la voce finirebbe nel posto di un'altra, dove non si vede e da dove sparirebbe con lei
    /// (revisione dell'11/12).
    fn cartella_di_ritorno(&self, buttato: &Buttato) -> PathBuf {
        let nel_cestino = |cartella: &Path| {
            let cestino = fs::canonicalize(&self.cartella).unwrap_or_else(|_| self.cartella.clone());
            // Coi collegamenti risolti, fin dove la cartella c'è già.
            cartella.starts_with(&self.cartella)
                || cartella.ancestors().find_map(|parte| fs::canonicalize(parte).ok()).is_some_and(|vera| vera.starts_with(&cestino))
        };
        let di_prima = buttato.origine.parent().filter(|cartella| {
            cartella.strip_prefix(&self.radice).is_ok_and(|resto| resto.components().all(|parte| matches!(parte, Component::Normal(_))))
                && !nel_cestino(cartella)
        });
        if let Some(cartella) = di_prima
            && fs::create_dir_all(cartella).is_ok()
        {
            return cartella.to_path_buf();
        }
        let _ = fs::create_dir_all(&self.ripiego);
        self.ripiego.clone()
    }

    /// Toglie una voce per sempre.
    pub fn elimina_per_sempre(&mut self, id: &str) -> io::Result<()> {
        let indice = self.voci.iter().position(|b| b.id == id).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        fs::remove_dir_all(self.cartella.join(&self.voci[indice].id))?;
        self.voci.remove(indice);
        Ok(())
    }

    /// Toglie per sempre le voci con questi `id`: quelle che la domanda di «Svuota» ha contato.
    /// Una voce arrivata nel cestino dopo la domanda resta (revisione del 12/12, M2: prima si
    /// toglieva tutto quello che c'era quando il lavoro partiva). Un id che non c'è più non conta.
    /// «Annulla» ferma fra una voce e l'altra. Quante voci ha tolto.
    pub fn svuota(&mut self, id: &[String], av: &Avanzamento) -> usize {
        av.totali(id.len() as u64, 0);
        let mut tolte = 0;
        for id in id {
            if av.annullato() {
                break;
            }
            if self.elimina_per_sempre(id).is_ok() {
                tolte += 1;
            }
            av.voce_fatta();
        }
        tolte
    }

    /// Toglie per sempre le voci buttate da più di [`GIORNI_NEL_CESTINO`] giorni; quante. Una
    /// voce con la data nel futuro (l'orologio del telefono è tornato indietro) resta.
    pub fn pulisci(&mut self, adesso: u64) -> usize {
        const GIORNO: u64 = 24 * 60 * 60;
        let vecchie: Vec<String> =
            self.voci.iter().filter(|b| adesso.saturating_sub(b.quando) > GIORNI_NEL_CESTINO * GIORNO).map(|b| b.id.clone()).collect();
        vecchie.iter().filter(|id| self.elimina_per_sempre(id).is_ok()).count()
    }
}

/// Il nome è una parte sola di un percorso: niente cartelle dentro, niente «..».
fn nome_semplice(nome: &str) -> bool {
    !nome.is_empty() && Path::new(nome).file_name().is_some_and(|f| f == nome)
}

/// Toglie il posto di una voce che non c'è (più): la scheda e le due cartelle, e solo se in
/// `dentro/` non c'è niente. Quello che non è nostro resta.
fn togli_il_posto(posto: &Path) {
    let dentro = posto.join(DENTRO);
    if fs::read_dir(&dentro).is_ok_and(|mut voci| voci.next().is_some()) {
        return;
    }
    let _ = fs::remove_dir(&dentro);
    let _ = fs::remove_file(posto.join(SCHEDA));
    let _ = fs::remove_dir(posto);
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::prova::{albero, cartella_di_prova, scrivi};

    const GIORNO: u64 = 24 * 60 * 60;

    fn tanto(_: &Path) -> io::Result<u64> {
        Ok(u64::MAX)
    }

    fn libere() -> Regole<'static> {
        Regole { aperto: &Vec::new, spazio: &tanto, protette: &[] }
    }

    /// La memoria di un telefono di prova, con Download e Documents/Tascabile.
    fn telefono(nome: &str) -> PathBuf {
        let radice = cartella_di_prova(nome);
        fs::create_dir_all(radice.join("Download")).unwrap();
        fs::create_dir_all(cartella_tascabile(&radice)).unwrap();
        radice
    }

    fn id_di(cestino: &Cestino) -> Vec<String> {
        cestino.voci().iter().map(|b| b.id.clone()).collect()
    }

    #[test]
    fn butta_e_ripristina_al_posto_di_prima() {
        let radice = telefono("cestino-va-e-torna");
        let file = scrivi(&radice.join("Download/Verbale.docx"), b"documento");
        let mut cestino = Cestino::apri(&radice).unwrap();
        assert!(cestino.voci().is_empty());
        assert!(!cestino.cartella().exists(), "il cestino nasce con la prima voce buttata");
        let av = Avanzamento::nuovo();
        let esito = cestino.butta(std::slice::from_ref(&file), 1_000, &libere(), &av);
        assert!(esito.saltati.is_empty(), "{:?}", esito.saltati);
        assert!(!file.exists());
        let [buttato] = cestino.voci() else { panic!("{:?}", cestino.voci()) };
        assert_eq!(
            (buttato.nome.as_str(), &buttato.origine, buttato.quando, buttato.byte, buttato.cartella),
            ("Verbale.docx", &file, 1_000, 9, false)
        );
        let nel_cestino = cestino.dove(buttato);
        assert_eq!(esito.fatti, [(file.clone(), nel_cestino.clone())]);
        assert_eq!(fs::read(&nel_cestino).unwrap(), b"documento");

        let esito = cestino.ripristina(&id_di(&cestino), &av);
        assert_eq!(esito, Esito { fatti: vec![(nel_cestino, file.clone())], ..Esito::default() });
        assert_eq!(fs::read(&file).unwrap(), b"documento");
        assert!(cestino.voci().is_empty());
        assert_eq!(albero(cestino.cartella()), [".nomedia"], "della voce ripristinata non resta niente");
    }

    /// Giro di audit del 13/12, A3: il posto nel cestino sta nella memoria condivisa, e un'altra
    /// app può metterci un file col nome della voce prima che la voce arrivi. Allora la voce
    /// arriva come «Verbale (2).docx»: il cestino deve ricordare quel nome, non quello di prima,
    /// altrimenti «Ripristina» riporterebbe il file dell'altra app al posto del documento.
    #[test]
    fn un_file_messo_nel_posto_da_un_altra_app_non_prende_il_posto_della_voce() {
        let radice = telefono("cestino-file-piantato");
        let file = scrivi(&radice.join("Download/Verbale.docx"), b"documento");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let cartella = cestino.cartella().to_path_buf();
        // Le regole chiedono il documento aperto anche quando il posto e la scheda ci sono già,
        // subito prima dello spostamento: è l'istante in cui l'altra app mette il suo file.
        let pianta = move || {
            for posto in fs::read_dir(&cartella).into_iter().flatten().flatten() {
                let dentro = posto.path().join(DENTRO);
                if dentro.is_dir() && fs::read_dir(&dentro).is_ok_and(|mut voci| voci.next().is_none()) {
                    fs::write(dentro.join("Verbale.docx"), b"di un'altra app").unwrap();
                }
            }
            Vec::new()
        };
        let regole = Regole { aperto: &pianta, spazio: &tanto, protette: &[] };
        let av = Avanzamento::nuovo();
        let esito = cestino.butta(std::slice::from_ref(&file), 1_000, &regole, &av);
        assert!(esito.saltati.is_empty(), "{:?}", esito.saltati);
        let [buttato] = cestino.voci() else { panic!("{:?}", cestino.voci()) };
        assert_eq!(fs::read(cestino.dove(buttato)).unwrap(), b"documento", "la voce è il documento, col nome con cui è arrivato");
        // Lo stesso dopo aver riletto il cestino dal disco.
        let mut cestino = Cestino::apri(&radice).unwrap();
        let del_documento: Vec<&Buttato> = cestino.voci().iter().filter(|b| b.origine == file).collect();
        let [buttato] = del_documento[..] else { panic!("{:?}", cestino.voci()) };
        assert_eq!(fs::read(cestino.dove(buttato)).unwrap(), b"documento");
        // «Ripristina» riporta il documento nella sua cartella, non il file dell'altra app.
        let id = vec![buttato.id.clone()];
        let esito = cestino.ripristina(&id, &av);
        let [(_, tornato)] = &esito.fatti[..] else { panic!("{:?}", esito.fatti) };
        assert_eq!(tornato.parent(), file.parent());
        assert_eq!(fs::read(tornato).unwrap(), b"documento");
    }

    #[test]
    fn ripristina_col_posto_occupato_usa_il_nome_libero() {
        let radice = telefono("cestino-posto-occupato");
        let file = scrivi(&radice.join("Download/Verbale.docx"), b"buttato");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        cestino.butta(std::slice::from_ref(&file), 1_000, &libere(), &av);
        scrivi(&file, b"arrivato dopo");
        let esito = cestino.ripristina(&id_di(&cestino), &av);
        assert_eq!(esito.fatti[0].1, radice.join("Download/Verbale (2).docx"));
        assert_eq!(fs::read(&file).unwrap(), b"arrivato dopo", "quello arrivato dopo non si tocca");
        assert_eq!(fs::read(radice.join("Download/Verbale (2).docx")).unwrap(), b"buttato");
    }

    #[test]
    fn ripristina_ricrea_la_cartella_che_non_c_e_piu() {
        let radice = telefono("cestino-cartella-sparita");
        let file = scrivi(&radice.join("Download/Referti/2026/esame.pdf"), b"esame");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        cestino.butta(std::slice::from_ref(&file), 1_000, &libere(), &av);
        fs::remove_dir_all(radice.join("Download/Referti")).unwrap();
        let esito = cestino.ripristina(&id_di(&cestino), &av);
        assert_eq!(esito.fatti[0].1, file);
        assert_eq!(fs::read(&file).unwrap(), b"esame");

        // Se il posto di prima non si può più avere (al suo posto c'è un file), torna in
        // Documents/Tascabile invece di restare nel cestino.
        cestino.butta(std::slice::from_ref(&file), 2_000, &libere(), &av);
        fs::remove_dir_all(radice.join("Download/Referti")).unwrap();
        scrivi(&radice.join("Download/Referti"), b"adesso sono un file");
        let esito = cestino.ripristina(&id_di(&cestino), &av);
        assert_eq!(esito.fatti[0].1, cartella_tascabile(&radice).join("esame.pdf"));
        assert!(cestino.voci().is_empty());
    }

    #[test]
    fn la_prova_del_timestamp_va_e_torna_col_file() {
        let radice = telefono("cestino-prova");
        let file = scrivi(&radice.join("Download/Verbale.docx"), b"documento");
        let prova = scrivi(&radice.join("Download/Verbale.docx.ots"), b"prova");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        // Anche scelta insieme al suo file, è una voce sola.
        let esito = cestino.butta(&[prova.clone(), file.clone()], 1_000, &libere(), &av);
        assert_eq!(esito.fatti.len(), 2);
        assert!(esito.saltati.is_empty(), "{:?}", esito.saltati);
        assert_eq!(cestino.voci().len(), 1);
        assert!(!file.exists() && !prova.exists());
        // Nel frattempo il nome è stato preso: tornano insieme, con lo stesso nome nuovo.
        scrivi(&file, b"un altro");
        cestino.ripristina(&id_di(&cestino), &av);
        assert_eq!(fs::read(radice.join("Download/Verbale (2).docx")).unwrap(), b"documento");
        assert_eq!(fs::read(radice.join("Download/Verbale (2).docx.ots")).unwrap(), b"prova");
        assert_eq!(albero(cestino.cartella()), [".nomedia"]);
    }

    #[test]
    fn due_file_con_lo_stesso_nome_stanno_insieme_nel_cestino() {
        let radice = telefono("cestino-stesso-nome");
        let uno = scrivi(&radice.join("Download/Verbale.docx"), b"di Download");
        let due = scrivi(&radice.join("Documents/Verbale.docx"), b"di Documents");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        let esito = cestino.butta(&[uno.clone(), due.clone()], 1_000, &libere(), &av);
        assert_eq!(esito.fatti.len(), 2);
        assert_eq!(cestino.voci().len(), 2);
        assert_ne!(cestino.voci()[0].id, cestino.voci()[1].id);
        cestino.ripristina(&id_di(&cestino), &av);
        assert_eq!(fs::read(&uno).unwrap(), b"di Download");
        assert_eq!(fs::read(&due).unwrap(), b"di Documents");
    }

    #[test]
    fn una_cartella_va_e_torna_intera() {
        let radice = telefono("cestino-cartella");
        let c = radice.join("Download/Referti");
        scrivi(&c.join("a.pdf"), b"a");
        scrivi(&c.join("2026/b.pdf"), b"bb");
        let prima = albero(&c);
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        cestino.butta(std::slice::from_ref(&c), 1_000, &libere(), &av);
        assert!(!c.exists());
        let [buttato] = cestino.voci() else { panic!("{:?}", cestino.voci()) };
        assert_eq!((buttato.nome.as_str(), buttato.byte, buttato.cartella), ("Referti", 3, true));
        cestino.ripristina(&id_di(&cestino), &av);
        assert_eq!(albero(&c), prima);
    }

    #[test]
    fn pulisce_dopo_30_giorni_con_un_orologio_finto() {
        let radice = telefono("cestino-30-giorni");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        let oggi = 1_800_000_000;
        for (nome, giorni_fa) in [("vecchio.pdf", 31), ("al-limite.pdf", 30), ("recente.pdf", 29), ("dal-futuro.pdf", 0)] {
            let file = scrivi(&radice.join("Download").join(nome), b"x");
            let quando = if nome == "dal-futuro.pdf" { oggi + 5 * GIORNO } else { oggi - giorni_fa * GIORNO };
            cestino.butta(&[file], quando, &libere(), &av);
        }
        assert_eq!(cestino.pulisci(oggi), 1);
        let rimasti: Vec<&str> = cestino.voci().iter().map(|b| b.nome.as_str()).collect();
        assert_eq!(
            rimasti,
            ["dal-futuro.pdf", "recente.pdf", "al-limite.pdf"],
            "dall'ultima buttata; un orologio tornato indietro non butta via niente"
        );
        assert_eq!(Cestino::apri(&radice).unwrap().voci().len(), 3, "il file tolto non c'è più nemmeno sul disco");
        assert_eq!(cestino.pulisci(oggi), 0);
    }

    #[test]
    fn elimina_per_sempre_e_svuota() {
        let radice = telefono("cestino-svuota");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        let file: Vec<PathBuf> = (0..4).map(|i| scrivi(&radice.join(format!("Download/{i}.pdf")), b"x")).collect();
        cestino.butta(&file, 1_000, &libere(), &av);
        let primo = cestino.voci()[0].id.clone();
        cestino.elimina_per_sempre(&primo).unwrap();
        assert_eq!(cestino.voci().len(), 3);
        assert_eq!(cestino.elimina_per_sempre(&primo).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(cestino.elimina_per_sempre("../Download").unwrap_err().kind(), io::ErrorKind::NotFound, "solo le voci del cestino");
        assert_eq!(cestino.svuota(&id_di(&cestino), &av), 3);
        assert!(cestino.voci().is_empty());
        assert_eq!(albero(cestino.cartella()), [".nomedia"]);
        assert!(radice.join("Download").is_dir());
        // «Annulla» ferma lo svuotamento: quello che resta, resta.
        cestino.butta(&[scrivi(&radice.join("Download/resta.pdf"), b"x")], 2_000, &libere(), &av);
        let fermo = Avanzamento::nuovo();
        fermo.annulla();
        assert_eq!(cestino.svuota(&id_di(&cestino), &fermo), 0);
        assert_eq!(cestino.voci().len(), 1);
    }

    /// Revisione del 12/12, M2: «Svuota» toglieva tutto quello che c'era nel cestino quando il
    /// lavoro partiva, anche le voci arrivate dopo la domanda. Ora toglie solo quelle date (le
    /// voci che la domanda ha contato); un id che non c'è più non conta.
    #[test]
    fn svuota_toglie_solo_le_voci_date() {
        let radice = telefono("cestino-svuota-solo-quelle");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        cestino.butta(&[scrivi(&radice.join("Download/vecchio.pdf"), b"v")], 1_000, &libere(), &av);
        let contate = id_di(&cestino);
        cestino.butta(&[scrivi(&radice.join("Download/arrivato dopo.pdf"), b"d")], 2_000, &libere(), &av);
        let mut chieste = contate.clone();
        chieste.push("999-0".to_owned());
        assert_eq!(cestino.svuota(&chieste, &av), 1);
        let rimasti: Vec<&str> = cestino.voci().iter().map(|b| b.nome.as_str()).collect();
        assert_eq!(rimasti, ["arrivato dopo.pdf"]);
        assert_eq!(Cestino::apri(&radice).unwrap().voci().len(), 1, "anche sul disco");
        assert_eq!(av.conteggi().voci_totali, 2, "l'avanzamento conta le voci chieste");
    }

    #[test]
    fn il_documento_aperto_non_va_nel_cestino() {
        let radice = telefono("cestino-aperto");
        let (aperto, altro) = (scrivi(&radice.join("Download/aperto.pdf"), b"a"), scrivi(&radice.join("Download/altro.pdf"), b"b"));
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        let regole = Regole { aperto: &|| vec![aperto.clone()], spazio: &tanto, protette: &[] };
        let esito = cestino.butta(&[aperto.clone(), altro.clone()], 1_000, &regole, &av);
        assert_eq!(esito.saltati, [(aperto.clone(), Motivo::DocumentoAperto)]);
        assert!(aperto.exists() && !altro.exists());
        assert_eq!(cestino.voci().len(), 1);
        assert_eq!(albero(cestino.cartella()).iter().filter(|v| v.ends_with("/dentro/")).count(), 1, "nessuna cartella vuota per la voce saltata");
    }

    #[test]
    fn il_cestino_non_butta_se_stesso() {
        let radice = telefono("cestino-se-stesso");
        let file = scrivi(&radice.join("Download/Verbale.docx"), b"documento");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        cestino.butta(&[file], 1_000, &libere(), &av);
        let nel_cestino = cestino.dove(&cestino.voci()[0]);
        let (il_cestino, tascabile) = (cestino.cartella().to_path_buf(), cartella_tascabile(&radice));
        let prima = albero(&tascabile);
        let esito = cestino.butta(&[il_cestino.clone(), nel_cestino.clone(), tascabile.clone()], 2_000, &libere(), &av);
        assert!(esito.fatti.is_empty(), "{:?}", esito.fatti);
        assert_eq!(
            esito.saltati,
            [(il_cestino, Motivo::DentroSeStessa), (nel_cestino, Motivo::DentroSeStessa), (tascabile.clone(), Motivo::DentroSeStessa)]
        );
        assert_eq!(albero(&tascabile), prima);
        assert_eq!(cestino.voci().len(), 1);
    }

    /// Revisione del 12/12, A1: con il cestino fra le cartelle protette, la cartella dell'app (che
    /// lo contiene) e quelle sopra non vanno nel cestino, e lo dicono col loro motivo; senza
    /// cartella né scheda a metà per la voce saltata.
    #[test]
    fn le_cartelle_che_contengono_il_cestino_non_si_buttano() {
        let radice = telefono("cestino-protetto");
        let file = scrivi(&radice.join("Download/Verbale.docx"), b"documento");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        cestino.butta(&[file], 1_000, &libere(), &av);
        let protette = [cartella_del_cestino(&radice)];
        assert_eq!(protette[0], cestino.cartella());
        let regole = Regole { aperto: &Vec::new, spazio: &tanto, protette: &protette };
        let (tascabile, documents) = (cartella_tascabile(&radice), radice.join("Documents"));
        let prima = albero(&radice);
        let esito = cestino.butta(&[tascabile.clone(), documents.clone()], 2_000, &regole, &av);
        assert!(esito.fatti.is_empty(), "{:?}", esito.fatti);
        assert_eq!(esito.saltati, [(tascabile, Motivo::Protetta), (documents, Motivo::Protetta)]);
        assert_eq!(albero(&radice), prima, "niente si è mosso, e nessun posto a metà");
        assert_eq!(cestino.voci().len(), 1);
    }

    #[test]
    fn il_cestino_e_nascosto_e_ha_il_nomedia() {
        let radice = telefono("cestino-nascosto");
        let file = scrivi(&radice.join("Download/foto.jpg"), b"foto");
        let mut cestino = Cestino::apri(&radice).unwrap();
        cestino.butta(&[file], 1_000, &libere(), &Avanzamento::nuovo());
        assert_eq!(cestino.cartella(), cartella_tascabile(&radice).join(".cestino"));
        assert!(cestino.cartella().join(".nomedia").is_file());
        assert!(crate::elenca(&cartella_tascabile(&radice)).unwrap().is_empty(), "il navigatore non lo mostra");
    }

    #[test]
    fn il_cestino_si_rilegge_dal_disco() {
        let radice = telefono("cestino-riletto");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        for (nome, quando) in [("primo.pdf", 1_000), ("secondo.pdf", 3_000), ("terzo.pdf", 2_000)] {
            cestino.butta(&[scrivi(&radice.join("Download").join(nome), b"x")], quando, &libere(), &av);
        }
        let riletto = Cestino::apri(&radice).unwrap();
        assert_eq!(riletto.voci(), cestino.voci());
        let nomi: Vec<&str> = riletto.voci().iter().map(|b| b.nome.as_str()).collect();
        assert_eq!(nomi, ["secondo.pdf", "terzo.pdf", "primo.pdf"], "dall'ultima buttata");
    }

    #[test]
    fn una_scheda_rovinata_non_perde_il_file() {
        let radice = telefono("cestino-scheda-rovinata");
        let file = scrivi(&radice.join("Download/Verbale.docx"), b"documento");
        scrivi(&radice.join("Download/Verbale.docx.ots"), b"prova");
        let altro = scrivi(&radice.join("Download/altro.pdf"), b"altro");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        cestino.butta(&[file, altro.clone()], 1_000, &libere(), &av);
        let rovinata = cestino.voci().iter().find(|b| b.nome == "Verbale.docx").unwrap().id.clone();
        fs::write(cestino.cartella().join(&rovinata).join("scheda.json"), b"{ non e' json").unwrap();
        let senza = cestino.voci().iter().find(|b| b.nome == "altro.pdf").unwrap().id.clone();
        fs::remove_file(cestino.cartella().join(&senza).join("scheda.json")).unwrap();

        let mut cestino = Cestino::apri(&radice).unwrap();
        assert_eq!(cestino.voci().len(), 2, "le due voci ci sono ancora");
        let tascabile = cartella_tascabile(&radice);
        let verbale = cestino.voci().iter().find(|b| b.id == rovinata).unwrap();
        assert_eq!(
            (verbale.nome.as_str(), &verbale.origine, verbale.byte),
            ("Verbale.docx", &tascabile.join("Verbale.docx"), 14),
            "il file, non la sua prova"
        );
        assert_ne!(verbale.quando, 0, "una voce senza data non deve sembrare vecchia di cinquant'anni");
        // Non sanno più da dove venivano: tornano in Documents/Tascabile, la prova col suo file.
        let esito = cestino.ripristina(&id_di(&cestino), &av);
        assert!(esito.saltati.is_empty(), "{:?}", esito.saltati);
        assert_eq!(fs::read(tascabile.join("Verbale.docx")).unwrap(), b"documento");
        assert_eq!(fs::read(tascabile.join("Verbale.docx.ots")).unwrap(), b"prova");
        assert_eq!(fs::read(tascabile.join("altro.pdf")).unwrap(), b"altro");
        assert!(!altro.exists());
    }

    #[test]
    fn una_scheda_manomessa_non_porta_fuori_dalla_memoria() {
        let radice = telefono("cestino-scheda-manomessa");
        let fuori = radice.parent().unwrap().join("cestino-scheda-manomessa-fuori");
        let _ = fs::remove_dir_all(&fuori);
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        let scheda_di =
            |cestino: &Cestino, nome: &str| cestino.cartella().join(&cestino.voci().iter().find(|b| b.nome == nome).unwrap().id).join("scheda.json");
        for nome in ["fuori.pdf", "con-i-puntini.pdf", "nome-finto.pdf"] {
            cestino.butta(&[scrivi(&radice.join("Download").join(nome), nome.as_bytes())], 1_000, &libere(), &av);
        }
        // Un'altra app riscrive le schede: un posto fuori dalla memoria del telefono, uno che ne
        // esce coi puntini, e un nome che esce dal posto della voce.
        let scheda = |nome: &str, origine: &Path| {
            format!(r#"{{"nome":{nome:?},"origine":{:?},"quando":1000,"byte":1,"cartella":false}}"#, origine.to_str().unwrap())
        };
        fs::write(scheda_di(&cestino, "fuori.pdf"), scheda("fuori.pdf", &fuori.join("piantato.pdf"))).unwrap();
        let coi_puntini = radice.join("Download/../../cestino-scheda-manomessa-fuori/piantato.pdf");
        fs::write(scheda_di(&cestino, "con-i-puntini.pdf"), scheda("con-i-puntini.pdf", &coi_puntini)).unwrap();
        fs::write(scheda_di(&cestino, "nome-finto.pdf"), scheda("../../../Download/vittima.pdf", &radice.join("Download/x.pdf"))).unwrap();
        scrivi(&radice.join("Download/vittima.pdf"), b"vittima");

        let mut cestino = Cestino::apri(&radice).unwrap();
        assert_eq!(cestino.voci().len(), 3);
        let esito = cestino.ripristina(&id_di(&cestino), &av);
        assert!(esito.saltati.is_empty(), "{:?}", esito.saltati);
        assert!(!fuori.exists(), "niente è stato scritto fuori dalla memoria del telefono");
        let tascabile = cartella_tascabile(&radice);
        for nome in ["fuori.pdf", "con-i-puntini.pdf", "nome-finto.pdf"] {
            assert_eq!(fs::read(tascabile.join(nome)).unwrap(), nome.as_bytes(), "{nome}");
        }
        assert_eq!(fs::read(radice.join("Download/vittima.pdf")).unwrap(), b"vittima");
    }

    #[test]
    fn i_resti_di_un_lavoro_interrotto_si_tolgono() {
        let radice = telefono("cestino-resti");
        let file = scrivi(&radice.join("Download/Verbale.docx"), b"documento");
        let mut cestino = Cestino::apri(&radice).unwrap();
        cestino.butta(&[file], 1_000, &libere(), &Avanzamento::nuovo());
        // Un'app chiusa fra la scheda e lo spostamento: la cartella della voce c'è, la voce no.
        let resto = cestino.cartella().join("999-0");
        fs::create_dir_all(resto.join("dentro")).unwrap();
        fs::write(resto.join("scheda.json"), b"{}").unwrap();
        // Qualcosa che non è nostro, dentro il cestino, non si tocca.
        let non_nostro = scrivi(&cestino.cartella().join("998-0/appunti.txt"), b"non toccare");
        let cestino = Cestino::apri(&radice).unwrap();
        assert_eq!(cestino.voci().len(), 1);
        assert!(!resto.exists(), "il resto vuoto è stato tolto");
        assert!(non_nostro.exists(), "una cartella con dentro altro non si toglie");
    }

    /// Revisione dell'11/12, B6: una scheda riscritta da un'altra app poteva dire come posto di
    /// prima una cartella dentro il cestino stesso (il posto di un'altra voce): il file
    /// ripristinato finiva lì, invisibile, e spariva per sempre con quella voce.
    #[test]
    fn una_scheda_manomessa_non_fa_tornare_la_voce_nel_cestino() {
        let radice = telefono("cestino-ritorno-nel-cestino");
        let mut cestino = Cestino::apri(&radice).unwrap();
        let av = Avanzamento::nuovo();
        for nome in ["vittima.pdf", "esca.pdf"] {
            cestino.butta(&[scrivi(&radice.join("Download").join(nome), nome.as_bytes())], 1_000, &libere(), &av);
        }
        let id_di_nome = |c: &Cestino, nome: &str| c.voci().iter().find(|b| b.nome == nome).unwrap().id.clone();
        let (esca, vittima) = (id_di_nome(&cestino, "esca.pdf"), id_di_nome(&cestino, "vittima.pdf"));
        let nel_posto_della_vittima = cestino.cartella().join(&vittima).join("dentro/esca.pdf");
        let scheda =
            format!(r#"{{"nome":"esca.pdf","origine":{:?},"quando":1000,"byte":1,"cartella":false}}"#, nel_posto_della_vittima.to_str().unwrap());
        fs::write(cestino.cartella().join(&esca).join("scheda.json"), scheda).unwrap();
        let mut cestino = Cestino::apri(&radice).unwrap();
        cestino.ripristina(&[esca], &av);
        assert!(!nel_posto_della_vittima.exists());
        assert!(cartella_tascabile(&radice).join("esca.pdf").exists());
    }
}
