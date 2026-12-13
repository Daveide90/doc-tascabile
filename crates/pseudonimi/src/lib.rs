//! Pseudonimizzazione di un testo per mandarlo a un assistente di IA (ricerca
//! un documento interno di lavoro, sezioni 2, 8 e 10).
//!
//! I dati che identificano DIRETTAMENTE una persona (nome, codice fiscale, tessera sanitaria,
//! numero di cartella, telefono, email, indirizzo, IBAN, data di nascita, partita IVA con la sua
//! etichetta) diventano segnaposto come `[NOME_1]`; una mappa tiene segnaposto e valori, e quando
//! l'IA risponde i valori tornano al loro posto. Il resto del testo (esami, diagnosi, farmaci,
//! dosi, date dei ricoveri, reparto, ospedale) resta com'è: decisione del 10/12/2026, «non
//! togliere troppo, altrimenti se dai il file alla IA poi non ci capisce nulla».
//!
//! NON è un'anonimizzazione: chi ha la mappa rimette i dati, e il testo che resta può ancora far
//! riconoscere la persona. Per questo la scelta passa sempre da una revisione ([`Revisione`]), e
//! il testo pronto da un secondo controllo ([`residui_con_la_mappa`]).
//!
//! Il percorso: [`Revisione::nuova`] (che parte da [`cerca`]: ogni dato trovato si cerca anche
//! nel resto del testo), i tocchi e le selezioni dell'utente, [`Revisione::pseudonimizza`],
//! [`residui_con_la_mappa`] sul testo pronto, e quando l'IA risponde [`rimetti`].
//!
//! Solo logica sul testo: niente schermi, niente file, niente rete. Gli scanner sono scritti a
//! mano (niente espressioni regolari): pochi KB, tempi lineari, nessun rischio di ReDoS.

mod cartelle;
mod codici;
mod contatti;
mod date;
mod indirizzi;
mod mappa;
mod nomi;
mod parole;
mod persone;
mod propaga;
mod revisione;
mod ritorno;
mod scelta;
mod segnaposto;

#[cfg(test)]
mod prove_referto;
#[cfg(test)]
mod prove_robustezza;

pub use mappa::{ErroreMappa, GIORNI_DELLA_MAPPA, MASSIMO_BYTE_MAPPA, MASSIMO_BYTE_VALORE, MASSIMO_VOCI, Mappa, Voce};
pub use revisione::{MASSIMO_NUMERO_DI_PARTENZA, Pseudonimizzato, Revisione, TestoTroppoLungo};
pub use ritorno::{MASSIMO_BYTE_RITORNO, Ritorno, rimetti};

/// Il testo più lungo che si analizza, in byte: 2 MiB, un migliaio di pagine di referti. Sopra,
/// [`cerca`] e [`residui`] guardano solo i primi `MASSIMO_BYTE_TESTO` byte (tagliati a un confine
/// di carattere) e [`Revisione::nuova`] rifiuta il testo: una parte non analizzata andrebbe
/// all'IA coi dati in chiaro senza che nessuno l'abbia guardata.
pub const MASSIMO_BYTE_TESTO: usize = 2 * 1024 * 1024;

/// Che dato è: decide l'etichetta del segnaposto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tipo {
    Nome,
    CodiceFiscale,
    PartitaIva,
    TesseraSanitaria,
    /// Numero di cartella clinica, nosologico, SDO, ID del paziente.
    Cartella,
    Telefono,
    Email,
    Indirizzo,
    Iban,
    DataDiNascita,
    /// Una parola o un pezzo scelto a mano dall'utente.
    Altro,
}

impl Tipo {
    /// Tutti i tipi, nell'ordine della dichiarazione.
    pub const TUTTI: [Tipo; 11] = [
        Tipo::Nome,
        Tipo::CodiceFiscale,
        Tipo::PartitaIva,
        Tipo::TesseraSanitaria,
        Tipo::Cartella,
        Tipo::Telefono,
        Tipo::Email,
        Tipo::Indirizzo,
        Tipo::Iban,
        Tipo::DataDiNascita,
        Tipo::Altro,
    ];

    /// L'etichetta del segnaposto (`[NOME_1]`). Fissa e non tradotta: l'IA la deve riportare
    /// uguale, e la mappa salvata la deve rileggere in qualunque lingua sia l'app.
    pub fn etichetta(self) -> &'static str {
        match self {
            Tipo::Nome => "NOME",
            Tipo::CodiceFiscale => "CODICE_FISCALE",
            Tipo::PartitaIva => "PARTITA_IVA",
            Tipo::TesseraSanitaria => "TESSERA",
            Tipo::Cartella => "CARTELLA",
            Tipo::Telefono => "TELEFONO",
            Tipo::Email => "EMAIL",
            Tipo::Indirizzo => "INDIRIZZO",
            Tipo::Iban => "IBAN",
            Tipo::DataDiNascita => "DATA_NASCITA",
            Tipo::Altro => "DATO",
        }
    }

    /// Il tipo di un'etichetta scritta esattamente come [`Tipo::etichetta`].
    pub fn da_etichetta(etichetta: &str) -> Option<Tipo> {
        Tipo::TUTTI.into_iter().find(|t| t.etichetta() == etichetta)
    }
}

/// Perché un dato è stato trovato: lo schermo lo può mostrare, e decide chi vince fra due
/// trovati sovrapposti.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fonte {
    /// Una forma con un controllo che torna (codice fiscale, IBAN, partita IVA) o una forma
    /// inconfondibile (email, tessera sanitaria, telefono senza etichetta).
    Regola,
    /// Una parola-indizio vicina («nato il», «tel.», «sig.», «via»).
    Indizio,
    /// La stessa stringa di un dato trovato altrove nel testo (il cognome di un nome trovato).
    Propagato,
    /// Scelto dall'utente nella revisione.
    AMano,
}

/// Un dato trovato nel testo: `da..a` in byte, sempre su confini di carattere, con `da < a`.
/// Non contiene il testo: stampandolo non esce nessun dato.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Trovato {
    pub da: usize,
    pub a: usize,
    pub tipo: Tipo,
    pub fonte: Fonte,
}

/// I dati personali del testo, ordinati e mai sovrapposti: il punto di partenza della revisione.
/// Su un testo oltre [`MASSIMO_BYTE_TESTO`] guarda solo l'inizio (vedi la costante).
pub fn cerca(testo: &str) -> Vec<Trovato> {
    cerca_fino(testo, MASSIMO_BYTE_TESTO)
}

/// Come [`cerca`], guardando i primi `tetto` byte del testo.
fn cerca_fino(testo: &str, tetto: usize) -> Vec<Trovato> {
    let testo = parole::taglia(testo, tetto);

    let t = parole::Testo::nuovo(testo);
    // Le parole che possono cominciare un indizio, per i quattro scanner che ne hanno, in una
    // passata sola.
    let [di_date, di_cartelle, di_indirizzi, di_nomi] = t.indici_di([&date::PRIME, &cartelle::PRIME, &indirizzi::PRIME, &nomi::PRIME]);
    let mut candidati = Vec::new();
    codici::cerca(&t, &mut candidati);
    contatti::cerca(&t, &mut candidati);
    date::cerca_in(&t, &di_date, &mut candidati);
    cartelle::cerca_in(&t, &di_cartelle, &mut candidati);
    indirizzi::cerca_in(&t, &di_indirizzi, &mut candidati);
    nomi::cerca_in(&t, &di_nomi, &mut candidati);
    candidati.retain(non_troppo_lungo);
    let scelti = scelta::scegli(candidati, &[]);
    let mut propagati = propaga::propaga(&t, &scelti);
    propagati.retain(non_troppo_lungo);
    scelta::scegli(propagati, &scelti)
}

/// Un trovato più lungo di [`MASSIMO_BYTE_VALORE`] non è un dato vero (un nome, un codice, un
/// indirizzo sono corti) e non entrerebbe nella mappa salvata: si lascia.
fn non_troppo_lungo(t: &Trovato) -> bool {
    t.a - t.da <= MASSIMO_BYTE_VALORE
}

/// Seconda passata sul testo già pseudonimizzato (o sulla risposta dell'IA prima di rimettere i
/// valori): che cosa sembra ancora un dato personale. I nostri segnaposto si saltano; in più di
/// [`cerca`] segnala i codici fiscali col controllo sbagliato, le parole con l'iniziale maiuscola
/// attaccate a un segnaposto di un nome («`[NOME_1]` Rossi») o di un indirizzo, e le file di 9 o
/// più cifre di seguito. Tutto come [`Fonte::Indizio`] o con la fonte di `cerca`; ordinati, mai
/// sovrapposti. Guarda i primi [`MASSIMO_BYTE_RITORNO`] byte: il testo pronto può essere più
/// lungo di quello di partenza.
pub fn residui(testo: &str) -> Vec<Trovato> {
    residui_e_mappa(testo, None)
}

/// Come [`residui`], e in più cerca nel testo ogni valore della `mappa`: i nomi interi in ogni
/// ordine e parte per parte, le date di nascita in ogni scrittura dello stesso giorno, gli altri
/// valori con maiuscole e spazi elastici (parole intere). È il secondo controllo da fare sul testo
/// pronto, prima di mandarlo: trova anche i dati rimasti in chiaro per una scelta tolta a mano o
/// scritti in un modo che la ricerca non ha riconosciuto. Le parti dei nomi si cercano anche dove
/// la propagazione le lascia apposta (righe tutte in maiuscolo, parole cliniche uguali al
/// cognome): qui si segnala, non si toglie, e chi rilegge decide. Ordinati, mai sovrapposti; i
/// valori della mappa hanno [`Fonte::Propagato`].
pub fn residui_con_la_mappa(testo: &str, mappa: &Mappa) -> Vec<Trovato> {
    residui_e_mappa(testo, Some(mappa))
}

/// Il lavoro di [`residui`] e di [`residui_con_la_mappa`].
fn residui_e_mappa(testo: &str, mappa: Option<&Mappa>) -> Vec<Trovato> {
    // Il testo pronto è più lungo dell'originale (i segnaposto sono più lunghi dei valori): si
    // guarda fino al tetto del ritorno, non a quello della ricerca (revisione del 12/12, B3).
    let testo = parole::taglia(testo, MASSIMO_BYTE_RITORNO);
    let segnaposti = segnaposto::trova(testo);
    let coperto = segnaposto::coperto(testo, &segnaposti);
    let t = parole::Testo::nuovo(&coperto);
    let mut sospetti = cerca_fino(&coperto, MASSIMO_BYTE_RITORNO);
    if let Some(mappa) = mappa {
        sospetti.extend(propaga::trova(&t, propaga::aghi_della_mappa(mappa)));
    }
    sospetti.extend(codici::sospetti(&t));
    sospetti.extend(nomi::vicini_ai_segnaposto(&t, testo, &segnaposti));
    sospetti.extend(indirizzi::vicini_ai_segnaposto(&t, testo, &segnaposti));
    sospetti.extend(contatti::cifre_lunghe(&t));
    // I segnaposto sono ordinati e non sovrapposti: quello che può toccare `s` è il primo che
    // finisce dopo l'inizio di `s`.
    let tocca_un_segnaposto = |s: &Trovato| {
        let k = segnaposti.partition_point(|p| p.a <= s.da);
        segnaposti.get(k).is_some_and(|p| p.da < s.a)
    };
    let sospetti: Vec<Trovato> = sospetti.into_iter().filter(|s| non_troppo_lungo(s) && !tocca_un_segnaposto(s)).collect();
    scelta::scegli(sospetti, &[])
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn le_etichette_sono_fisse() {
        let attese =
            ["NOME", "CODICE_FISCALE", "PARTITA_IVA", "TESSERA", "CARTELLA", "TELEFONO", "EMAIL", "INDIRIZZO", "IBAN", "DATA_NASCITA", "DATO"];
        let etichette: Vec<&str> = Tipo::TUTTI.iter().map(|t| t.etichetta()).collect();
        assert_eq!(etichette, attese);
    }

    #[test]
    fn da_etichetta_ritrova_ogni_tipo_e_solo_quelli() {
        for tipo in Tipo::TUTTI {
            assert_eq!(Tipo::da_etichetta(tipo.etichetta()), Some(tipo));
        }
        assert_eq!(Tipo::da_etichetta("nome"), None);
        assert_eq!(Tipo::da_etichetta("NAME"), None);
        assert_eq!(Tipo::da_etichetta(""), None);
    }

    #[test]
    fn il_testo_vuoto_non_ha_dati() {
        assert!(cerca("").is_empty());
        assert!(residui("").is_empty());
    }

    #[test]
    fn nessun_trovato_supera_il_valore_massimo() {
        // Un valore più lungo non entrerebbe nella mappa salvata (Mappa::da_json lo rifiuta).
        let lunghi = [
            format!("Paziente A{}", "a".repeat(3000)),
            format!("scrivere a {}@esempio.it", "x".repeat(3000)),
            format!("Paziente Mario{}Rossi. Mario Rossi", " ".repeat(3000)),
            format!("cartella clinica n. {}", "1".repeat(3000)),
        ];
        for testo in &lunghi {
            for t in cerca(testo).iter().chain(&residui(testo)) {
                assert!(t.a - t.da <= MASSIMO_BYTE_VALORE, "{} byte", t.a - t.da);
            }
        }
    }

    #[test]
    fn residui_trova_quello_che_resta_e_salta_i_segnaposto() {
        let testo = "[NOME_1] Rossi riferisce; CF RSSMRA80A01H501X; id 123456789; tel. 335 1234567; [TELEFONO_1]; [CODICE_FISCALE_2].";
        let trovati: Vec<(&str, Tipo)> = residui(testo).iter().map(|t| (&testo[t.da..t.a], t.tipo)).collect();
        assert_eq!(
            trovati,
            [("Rossi", Tipo::Nome), ("RSSMRA80A01H501X", Tipo::CodiceFiscale), ("123456789", Tipo::Altro), ("335 1234567", Tipo::Telefono)]
        );
    }

    #[test]
    fn oltre_il_tetto_cerca_guarda_solo_l_inizio() {
        let mut testo = "a".repeat(MASSIMO_BYTE_TESTO - 3);
        testo.push_str(" è tel. 335 1234567");
        assert!(cerca(&testo).is_empty());
        // Revisione del 12/12, B3: `residui` invece guarda tutto, fino al tetto del ritorno.
        assert!(!residui(&testo).is_empty());
    }

    /// Revisione del 12/12, B3: il testo pronto è più lungo dell'originale, e il secondo
    /// controllo lo guarda tutto.
    #[test]
    fn residui_guarda_tutto_il_testo_pronto_anche_quando_si_allunga() {
        let mut testo = "a@b.it ".repeat((MASSIMO_BYTE_TESTO - 100) / 7);
        testo.push_str("RSSMRA80A01H501X");
        let p = Revisione::nuova(&testo).expect("sotto il tetto").pseudonimizza(0);
        assert!(p.testo.len() > MASSIMO_BYTE_TESTO);
        assert!(residui(&p.testo).iter().any(|t| &p.testo[t.da..t.a] == "RSSMRA80A01H501X"));
    }

    /// A2 e M4: la propagazione lascia le parti da sole nelle righe in maiuscolo e le parole
    /// cliniche uguali al cognome; il secondo controllo, che segnala e non toglie, le cerca tutte.
    #[test]
    fn residui_con_la_mappa_segnala_anche_le_parti_che_la_propagazione_lascia() {
        let testo = "Paziente: Mario Rossi.\nREFERTO TC: ROSSI RIFERISCE CEFALEA.";
        let p = Revisione::nuova(testo).expect("testo corto").pseudonimizza(0);
        assert!(p.testo.contains("ROSSI RIFERISCE"), "{}", p.testo);
        let resti: Vec<&str> = residui_con_la_mappa(&p.testo, &p.mappa).iter().map(|t| &p.testo[t.da..t.a]).collect();
        assert_eq!(resti, ["ROSSI"]);
    }

    /// Revisione del 12/12, A2: il secondo controllo con la mappa cerca ogni valore tolto.
    #[test]
    fn residui_con_la_mappa_trova_i_valori_rimasti_in_chiaro() {
        let testo = "Sig. Mario Rossi, nato il 03/12/1950. Rossi riferisce dolore.";
        let mut r = Revisione::nuova(testo).expect("testo corto");
        // L'utente lascia in chiaro il cognome della seconda frase.
        r.tocca(testo.find("Rossi riferisce").unwrap_or(0));
        let p = r.pseudonimizza(0);
        assert!(p.testo.contains("Rossi riferisce"), "{}", p.testo);
        // E nella risposta da controllare c'è la data scritta in un altro modo.
        let pronto = format!("{} Ricontrollo: nato il 3.12.1950, Mario Rossi.", p.testo);
        let resti: Vec<&str> = residui_con_la_mappa(&pronto, &p.mappa).iter().map(|t| &pronto[t.da..t.a]).collect();
        assert!(resti.contains(&"Rossi"), "{resti:?}");
        assert!(resti.contains(&"3.12.1950"), "{resti:?}");
        assert!(resti.contains(&"Mario Rossi"), "{resti:?}");
        // `residui` da solo non li vede.
        let soli: Vec<&str> = residui(&p.testo).iter().map(|t| &p.testo[t.da..t.a]).collect();
        assert!(!soli.contains(&"Rossi"), "{soli:?}");
        // Senza valori rimasti, niente.
        let pulito = Revisione::nuova(testo).expect("testo corto").pseudonimizza(0);
        assert!(residui_con_la_mappa(&pulito.testo, &pulito.mappa).is_empty());
    }
}
