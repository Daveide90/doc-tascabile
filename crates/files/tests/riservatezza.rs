//! Regola 8 del gestore dei file: i nomi dei file non finiscono nella diagnosi. I tipi della
//! libreria che portano nomi e percorsi non li scrivono nel loro `Debug`: basta un
//! `format!("{esito:?}")` in una riga del registro perché il nome di un paziente finisca lì
//! (revisione dell'11/12). Questa prova sta fuori dal crate: dentro le sue prove il `Debug` dice
//! tutto, per capire una prova che fallisce.

use std::path::PathBuf;

use tascabile_files::archivi::{Compresso, Estratto, Saltata, VoceArchivio};
use tascabile_files::{Avanzamento, Buttato, Esito, Motivo};

#[test]
fn il_debug_dei_tipi_che_portano_nomi_non_li_dice() {
    let nome = "Referto Rossi Mario.pdf";
    let percorso = PathBuf::from("/storage/emulated/0/Download").join(nome);
    let av = Avanzamento::nuovo();
    av.totali(3, 300);
    av.voce(nome);
    let esito = Esito { fatti: vec![(percorso.clone(), percorso.clone())], saltati: vec![(percorso.clone(), Motivo::NonSiLegge)], annullato: false };
    let estratto = Estratto { dove: percorso.clone(), file: 2, saltate: vec![(nome.to_owned(), Saltata::Collegamento)], saltate_in_piu: 0 };
    let compresso = Compresso { archivio: percorso.clone(), file: 2, saltati: vec![(percorso.clone(), Motivo::Collegamento)] };
    let buttato = Buttato { id: "1000-1".to_owned(), nome: nome.to_owned(), origine: percorso.clone(), quando: 1000, byte: 7, cartella: false };
    let voce = VoceArchivio { nome: nome.to_owned(), byte: Some(7), cartella: false, cifrata: false, collegamento: false };
    let scritti = [
        format!("{av:?}"),
        format!("{:?}", av.conteggi()),
        format!("{esito:?}"),
        format!("{estratto:?}"),
        format!("{compresso:?}"),
        format!("{buttato:?}"),
        format!("{voce:?}"),
    ];
    for scritto in &scritti {
        assert!(!scritto.contains("Rossi") && !scritto.contains("Download"), "{scritto}");
    }
    // Quello che serve alla diagnosi c'è: i conteggi e i motivi.
    assert!(scritti[0].contains('3') && scritti[2].contains("NonSiLegge") && scritti[3].contains("Collegamento"), "{scritti:?}");
}
