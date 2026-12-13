//! Le date dei file dentro gli zip. Uno zip scrive data e ora locali, senza dire di quale fuso:
//! chi lo estrae le legge nel suo. Qui il fuso è quello del telefono (`mktime` e `localtime_r`,
//! che su Android lo leggono dalle impostazioni).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Data e ora locali: anno, mese (da 1), giorno, ora, minuti, secondi.
pub(crate) type Locale = (i32, u32, u32, u32, u32, u32);

/// L'istante di una data e ora locali.
pub(crate) fn da_locale((anno, mese, giorno, ora, minuti, secondi): Locale) -> Option<SystemTime> {
    // SAFETY: `tm` è tutto zeri, un valore valido; mktime legge e sistema solo quella struttura.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_year = anno - 1900;
    tm.tm_mon = mese as i32 - 1;
    tm.tm_mday = giorno as i32;
    tm.tm_hour = ora as i32;
    tm.tm_min = minuti as i32;
    tm.tm_sec = secondi as i32;
    // L'ora legale la decide il sistema, per quella data.
    tm.tm_isdst = -1;
    let secondi = unsafe { libc::mktime(&mut tm) };
    (secondi > 0).then(|| UNIX_EPOCH + Duration::from_secs(secondi as u64))
}

/// Data e ora locali di un istante.
pub(crate) fn a_locale(istante: SystemTime) -> Option<Locale> {
    let secondi = istante.duration_since(UNIX_EPOCH).ok()?.as_secs() as libc::time_t;
    // SAFETY: `tm` è tutto zeri, un valore valido; localtime_r scrive solo lì.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&secondi, &mut tm) }.is_null() {
        return None;
    }
    Some((tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_min as u32, tm.tm_sec as u32))
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn una_data_locale_va_e_torna() {
        for data in [(2024, 5, 17, 10, 30, 0), (2026, 12, 11, 23, 59, 58), (1999, 1, 1, 0, 0, 2)] {
            let istante = da_locale(data).unwrap();
            assert_eq!(a_locale(istante), Some(data));
        }
        // Un giorno dopo sono 24 ore dopo (lontano dai cambi dell'ora).
        let (uno, due) = (da_locale((2024, 5, 17, 10, 30, 0)).unwrap(), da_locale((2024, 5, 18, 10, 30, 0)).unwrap());
        assert_eq!(due.duration_since(uno).unwrap(), Duration::from_secs(24 * 60 * 60));
        assert_eq!(da_locale((1960, 1, 1, 0, 0, 0)), None, "prima del 1970 non c'è un istante");
    }
}
