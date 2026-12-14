package it.tascabile.app;

import androidx.core.content.FileProvider;

/**
 * Il fornitore di file di «Apri con un'altra app» (0.12.0). È una classe a parte, vuota, perché il
 * manifest tenga due FileProvider con due autorità: quello della condivisione conosce solo la
 * cartella condivisi/ della cache; questo conosce la memoria condivisa del telefono
 * (res/xml/percorsi_apri_fuori.xml) e dà i file in sola lettura, uno per volta, all'app che
 * MainActivity.tascabileApriConAltraApp avvia. Non è esportato: senza quel permesso dato per un
 * singolo indirizzo nessun'altra app lo legge.
 */
public class ProviderApriFuori extends FileProvider {
}
