//! Lo spazio libero nella memoria dove sta una cartella: una copia o un archivio grande non deve
//! riempire il telefono (piano del gestore dei file del 10/12, regola 7).

use std::io;
use std::path::Path;

/// Quello che resta sempre libero: un lavoro non porta il telefono a zero, dove Android e le
/// altre app smettono di salvare.
pub const MARGINE_SPAZIO: u64 = 200 * 1024 * 1024;

/// I byte liberi per l'app nella memoria dove sta `cartella` (`statvfs`: i blocchi che può usare
/// chi non è root, per la misura di un blocco). La cartella deve esistere.
pub fn spazio_libero(cartella: &Path) -> io::Result<u64> {
    use std::os::unix::ffi::OsStrExt;
    let percorso =
        std::ffi::CString::new(cartella.as_os_str().as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "percorso con uno zero"))?;
    // SAFETY: `s` è tutto zeri, un valore valido per statvfs; la chiamata scrive solo lì e legge
    // il percorso, che finisce con lo zero e vive fino alla fine della chiamata.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(percorso.as_ptr(), &mut s) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // I due campi hanno misure diverse secondo il sistema (a 32 bit sono più corti).
    #[allow(clippy::unnecessary_cast)]
    Ok((s.f_bavail as u64).saturating_mul(s.f_frsize as u64))
}

/// `servono` byte ci stanno in `liberi` lasciando il margine.
pub fn ci_sta(liberi: u64, servono: u64) -> bool {
    servono.checked_add(MARGINE_SPAZIO).is_some_and(|con_margine| con_margine <= liberi)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::prova::cartella_di_prova;

    #[test]
    fn lo_spazio_libero_di_una_cartella_vera_e_piu_di_zero() {
        let d = cartella_di_prova("spazio-vero");
        assert!(spazio_libero(&d).unwrap() > 0);
    }

    #[test]
    fn lo_spazio_di_una_cartella_che_non_c_e_e_un_errore() {
        let d = cartella_di_prova("spazio-manca").join("non-c-e");
        assert_eq!(spazio_libero(&d).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(spazio_libero(Path::new("con\0zero")).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn ci_sta_tiene_conto_del_margine() {
        const MB: u64 = 1024 * 1024;
        assert!(!ci_sta(1024 * MB, 900 * MB), "900 MB più il margine non stanno in 1 GB");
        assert!(ci_sta(1024 * MB, 700 * MB));
        assert!(ci_sta(MARGINE_SPAZIO, 0));
        assert!(!ci_sta(MARGINE_SPAZIO - 1, 0));
        // Numeri enormi (una misura dichiarata da un archivio fatto apposta) non girano su zero.
        assert!(!ci_sta(u64::MAX, u64::MAX));
        assert!(!ci_sta(1024 * MB, u64::MAX - 5));
    }
}
