//! Il conto dei byte che escono da un archivio mentre lo si legge: ferma un archivio che si
//! gonfia, e ascolta «Annulla» anche mentre si saltano dei byte senza scriverli.

use std::cell::Cell;
use std::io::{self, Read};

use super::{ErroreArchivio, TettiArchivi};
use crate::lavoro::Avanzamento;
use crate::spazio::MARGINE_SPAZIO;

/// Quanti byte possono uscire da un archivio, e perché non di più.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limiti {
    /// Il tetto di tutti gli archivi.
    totale: u64,
    /// Oltre, l'archivio si gonfia troppo rispetto a quanto è piccolo.
    sospetto: u64,
    /// Lo spazio libero del telefono, meno il margine.
    spazio: u64,
}

impl Limiti {
    /// I limiti per un archivio di `byte_dell_archivio` byte; `liberi`: lo spazio libero dove si
    /// estrae, se si scrive e se si sa.
    pub fn per(tetti: &TettiArchivi, byte_dell_archivio: u64, liberi: Option<u64>) -> Limiti {
        Limiti {
            totale: tetti.totale,
            sospetto: tetti.rapporto_da.max(byte_dell_archivio.saturating_mul(tetti.rapporto)),
            spazio: liberi.map_or(u64::MAX, |liberi| liberi.saturating_sub(MARGINE_SPAZIO)),
        }
    }

    /// Il limite più basso che `byte` supera.
    pub fn superato(&self, byte: u64) -> Option<ErroreArchivio> {
        [(self.sospetto, ErroreArchivio::Sospetto), (self.totale, ErroreArchivio::TroppoGrande), (self.spazio, ErroreArchivio::SpazioFinito)]
            .into_iter()
            .filter(|(limite, _)| byte > *limite)
            .min_by_key(|(limite, _)| *limite)
            .map(|(_, errore)| errore)
    }
}

/// Il conto di un archivio: i byte usciti finora, coi loro limiti, e perché ci si è fermati.
pub(crate) struct Conto<'a> {
    limiti: Limiti,
    av: &'a Avanzamento,
    usciti: Cell<u64>,
    fermo: Cell<Option<ErroreArchivio>>,
}

impl<'a> Conto<'a> {
    pub fn nuovo(limiti: Limiti, av: &'a Avanzamento) -> Self {
        Conto { limiti, av, usciti: Cell::new(0), fermo: Cell::new(None) }
    }

    pub fn av(&self) -> &'a Avanzamento {
        self.av
    }

    pub fn limiti(&self) -> &Limiti {
        &self.limiti
    }

    /// L'errore da dare per una lettura non riuscita: il motivo per cui il conto l'ha fermata, se
    /// è stato lui; altrimenti `altrimenti` (di solito: l'archivio è rovinato).
    pub fn motivo(&self, altrimenti: ErroreArchivio) -> ErroreArchivio {
        self.fermo.get().unwrap_or(altrimenti)
    }

    /// Altri byte che l'estrazione occupa sul disco senza che passino da una sorgente: il posto
    /// di una cartella o di un file nuovo (revisione dell'11/12: senza, un archivio di sole
    /// cartelle vuote riempiva il telefono senza che nessun tetto scattasse).
    pub fn aggiungi(&self, byte: u64) -> Result<(), ErroreArchivio> {
        if let Some(errore) = self.fermo.get() {
            return Err(errore);
        }
        let usciti = self.usciti.get().saturating_add(byte);
        self.usciti.set(usciti);
        match self.limiti.superato(usciti) {
            Some(errore) => {
                self.fermo.set(Some(errore));
                Err(errore)
            }
            None => Ok(()),
        }
    }

    /// Una sorgente dell'archivio (tutto il flusso decompresso, o una voce) sotto questo conto.
    pub fn sorveglia<R: Read>(&self, dentro: R) -> Sorvegliato<'_, 'a, R> {
        Sorvegliato { dentro, conto: self }
    }

    fn ferma(&self, errore: ErroreArchivio) -> io::Error {
        self.fermo.set(Some(errore));
        io::Error::other(errore.genere())
    }
}

/// Una sorgente che conta i byte che dà e si ferma a un limite o ad «Annulla». Chi la legge vede
/// un errore di lettura qualsiasi: il motivo vero lo dà [`Conto::motivo`].
pub(crate) struct Sorvegliato<'c, 'a, R> {
    dentro: R,
    conto: &'c Conto<'a>,
}

impl<R: Read> Read for Sorvegliato<'_, '_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if let Some(errore) = self.conto.fermo.get() {
            return Err(self.conto.ferma(errore));
        }
        if self.conto.av.annullato() {
            return Err(self.conto.ferma(ErroreArchivio::Annullato));
        }
        let letti = self.dentro.read(buffer)?;
        let usciti = self.conto.usciti.get().saturating_add(letti as u64);
        self.conto.usciti.set(usciti);
        match self.conto.limiti.superato(usciti) {
            Some(errore) => Err(self.conto.ferma(errore)),
            None => Ok(letti),
        }
    }
}
