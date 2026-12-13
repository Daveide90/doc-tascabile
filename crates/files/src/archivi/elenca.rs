//! «Guarda dentro»: che cosa c'è in un archivio, senza estrarre niente (compito 7).

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use super::lettori::{GenereTar, apri_zip, nome_da_tenere, nome_del_gz, per_ogni_voce_tar};
use super::sorveglia::{Conto, Limiti};
use super::{ErroreArchivio, Formato, TettiArchivi, VoceArchivio, formato_del_file};
use crate::lavoro::Avanzamento;

/// Quanti byte di nomi tiene in memoria un elenco, in tutto: oltre, l'archivio ha troppe voci
/// per guardarlo (revisione dell'11/12: ogni nome aveva il suo tetto, la somma no).
const NOMI_IN_MEMORIA: usize = 32 << 20;

/// Le voci di un archivio, nell'ordine in cui ci stanno. Non scrive niente sul disco. Uno zip si
/// legge dalla sua directory; un tar va scorso tutto (e se è compresso, decompresso tutto): per
/// questo ha i suoi tetti e ascolta «Annulla». I nomi sono da mostrare: quelli più lunghi di un
/// percorso del telefono arrivano tagliati.
pub fn elenca(archivio: &Path, tetti: &TettiArchivi, av: &Avanzamento) -> Result<Vec<VoceArchivio>, ErroreArchivio> {
    let formato = formato_del_file(archivio)?.ok_or(ErroreArchivio::NonValido)?;
    let mut byte_dei_nomi = 0usize;
    let mut conta_il_nome = |nome: &str| {
        byte_dei_nomi = byte_dei_nomi.saturating_add(nome.len());
        if byte_dei_nomi > NOMI_IN_MEMORIA { Err(ErroreArchivio::TroppeVoci) } else { Ok(()) }
    };
    match formato {
        Formato::Zip => {
            let zip = apri_zip(archivio, tetti, av)?;
            (0..zip.len())
                .map(|i| {
                    let voce = zip.by_index_data(i).map_err(|_| ErroreArchivio::Rovinato)?;
                    // Un nome che non si decodifica si mostra coi caratteri sostitutivi.
                    let nome = match voce.name() {
                        Ok(nome) => nome_da_tenere(nome.as_bytes()).0,
                        Err(_) => nome_da_tenere(voce.name_raw()).0,
                    };
                    conta_il_nome(&nome)?;
                    Ok(VoceArchivio {
                        nome,
                        byte: Some(voce.size()),
                        cartella: voce.is_dir(),
                        cifrata: voce.encrypted(),
                        collegamento: voce.is_symlink(),
                    })
                })
                .collect()
        }
        Formato::Tar | Formato::TarGz => {
            let file = File::open(archivio)?;
            let conto = Conto::nuovo(Limiti::per(tetti, file.metadata()?.len(), None), av);
            let file = BufReader::new(file);
            let flusso: Box<dyn Read> = if formato == Formato::TarGz { Box::new(flate2::bufread::MultiGzDecoder::new(file)) } else { Box::new(file) };
            let mut voci = Vec::new();
            per_ogni_voce_tar(conto.sorveglia(flusso), tetti.voci, |voce, _| {
                conta_il_nome(voce.nome)?;
                voci.push(VoceArchivio {
                    nome: voce.nome.to_owned(),
                    byte: Some(voce.byte),
                    cartella: voce.genere == GenereTar::Cartella,
                    cifrata: false,
                    collegamento: voce.genere == GenereTar::Collegamento,
                });
                Ok(())
            })
            .map_err(|errore| conto.motivo(errore))?;
            Ok(voci)
        }
        Formato::Gz => {
            // Quanto pesa decompresso un gzip non lo dice in modo affidabile: si saprà estraendolo.
            let gz = flate2::bufread::GzDecoder::new(BufReader::new(File::open(archivio)?));
            let nome = nome_del_gz(archivio, gz.header().and_then(|intestazione| intestazione.filename()));
            Ok(vec![VoceArchivio { nome, byte: None, cartella: false, cifrata: false, collegamento: false }])
        }
        _ => Err(ErroreArchivio::FormatoNonGestito),
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::archivi::TETTI_ARCHIVI;
    use crate::archivi::prova::{gz_di, intestazione_tar, tar_con, zip_con};
    use crate::prova::{albero, cartella_di_prova, scrivi};
    use std::io::{Read, Write};
    use zip::unstable::write::FileOptionsExt;

    fn voce(nome: &str, byte: u64) -> VoceArchivio {
        VoceArchivio { nome: nome.to_owned(), byte: Some(byte), cartella: false, cifrata: false, collegamento: false }
    }

    fn cartella(nome: &str) -> VoceArchivio {
        VoceArchivio { nome: nome.to_owned(), byte: Some(0), cartella: true, cifrata: false, collegamento: false }
    }

    fn guarda(archivio: &Path) -> Result<Vec<VoceArchivio>, ErroreArchivio> {
        elenca(archivio, &TETTI_ARCHIVI, &Avanzamento::nuovo())
    }

    #[test]
    fn elenca_uno_zip_senza_estrarre() {
        let d = cartella_di_prova("archivi-elenca-zip");
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opzioni = zip::write::SimpleFileOptions::default();
        z.add_directory("Referti/", opzioni).unwrap();
        z.start_file("Referti/esame.pdf", opzioni).unwrap();
        z.write_all(&[7u8; 5000]).unwrap();
        z.start_file("appunti.txt", opzioni).unwrap();
        z.write_all(b"ciao").unwrap();
        let archivio = scrivi(&d.join("Referti.zip"), &z.finish().unwrap().into_inner());
        assert_eq!(guarda(&archivio).unwrap(), [cartella("Referti/"), voce("Referti/esame.pdf", 5000), voce("appunti.txt", 4)]);
        assert_eq!(albero(&d), ["Referti.zip"], "guardare non scrive niente");
        // Conta il contenuto: lo stesso zip con un altro nome.
        assert_eq!(guarda(&scrivi(&d.join("referti.dat"), &std::fs::read(&archivio).unwrap())).unwrap().len(), 3);
    }

    #[test]
    fn elenca_un_tar_e_un_tar_gz() {
        let d = cartella_di_prova("archivi-elenca-tar");
        let mut t = tar::Builder::new(Vec::new());
        t.append(&intestazione_tar("Referti/", 0, tar::EntryType::Directory), &b""[..]).unwrap();
        t.append(&intestazione_tar("Referti/esame.pdf", 5000, tar::EntryType::Regular), &[7u8; 5000][..]).unwrap();
        t.append(&intestazione_tar("appunti.txt", 4, tar::EntryType::Regular), &b"ciao"[..]).unwrap();
        let tar = t.into_inner().unwrap();
        let attese = [cartella("Referti/"), voce("Referti/esame.pdf", 5000), voce("appunti.txt", 4)];
        assert_eq!(guarda(&scrivi(&d.join("referti.tar"), &tar)).unwrap(), attese);
        assert_eq!(guarda(&scrivi(&d.join("referti.tar.gz"), &gz_di(&tar, None))).unwrap(), attese);
        // Due gzip uno dopo l'altro sono un gzip solo (così li scrivono alcuni programmi).
        let (meta, resto) = tar.split_at(1024);
        let doppio = [gz_di(meta, None), gz_di(resto, None)].concat();
        assert_eq!(guarda(&scrivi(&d.join("doppio.tgz"), &doppio)).unwrap(), attese);
        assert_eq!(albero(&d).len(), 3);
    }

    #[test]
    fn un_tar_coi_nomi_lunghi_si_legge() {
        let d = cartella_di_prova("archivi-elenca-nomi-lunghi");
        let lungo = format!("{}/{}.txt", "cartella dal nome lungo ".repeat(6).trim_end(), "x".repeat(120));
        assert!(lungo.len() > 255);
        // Il nome lungo di GNU: lo scrive il costruttore di `tar`.
        let mut t = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_size(4);
        h.set_mode(0o644);
        t.append_data(&mut h, &lungo, &b"ciao"[..]).unwrap();
        // Il nome in un'intestazione pax, a mano: «LUNGHEZZA path=...\n» prima della voce.
        let pax_di = |nome: &str| {
            let senza = format!(" path={nome}\n");
            let lunga = (1..).map(|cifre| senza.len() + cifre).find(|l| l.to_string().len() + senza.len() == *l).unwrap();
            format!("{lunga}{senza}")
        };
        let pax = [format!("{}{}", "30 mtime=1700000000.123456789\n", pax_di(&format!("pax/{lungo}")))].concat();
        t.append(&intestazione_tar("PaxHeaders/x", pax.len() as u64, tar::EntryType::XHeader), pax.as_bytes()).unwrap();
        t.append(&intestazione_tar("nome-corto-da-non-usare", 2, tar::EntryType::Regular), &b"ok"[..]).unwrap();
        t.append(&intestazione_tar("normale.txt", 1, tar::EntryType::Regular), &b"x"[..]).unwrap();
        let archivio = scrivi(&d.join("lunghi.tar"), &t.into_inner().unwrap());
        assert_eq!(guarda(&archivio).unwrap(), [voce(&lungo, 4), voce(&format!("pax/{lungo}"), 2), voce("normale.txt", 1)]);
    }

    #[test]
    fn un_nome_lungo_gonfiato_non_si_legge_in_memoria() {
        let d = cartella_di_prova("archivi-elenca-nome-gonfiato");
        // Un «nome lungo» di 50 MB (compresso, pochi KB): `tar` lo leggerebbe tutto in memoria.
        for tipo in [tar::EntryType::GNULongName, tar::EntryType::XHeader] {
            let mut t = tar::Builder::new(Vec::new());
            t.append(&intestazione_tar("././@LongLink", 50 << 20, tipo), std::io::repeat(b'a').take(50 << 20)).unwrap();
            t.append(&intestazione_tar("a.txt", 1, tar::EntryType::Regular), &b"x"[..]).unwrap();
            let archivio = scrivi(&d.join("gonfiato.tar.gz"), &gz_di(&t.into_inner().unwrap(), None));
            assert_eq!(guarda(&archivio), Err(ErroreArchivio::Rovinato), "{tipo:?}");
        }
    }

    #[test]
    fn un_gz_ha_una_voce_sola_col_nome_giusto() {
        let d = cartella_di_prova("archivi-elenca-gz");
        let una = |nome: &str| vec![VoceArchivio { nome: nome.to_owned(), byte: None, cartella: false, cifrata: false, collegamento: false }];
        // Il nome dell'archivio senza «.gz», come gunzip, anche se dentro ce n'è scritto un altro.
        assert_eq!(guarda(&scrivi(&d.join("referto.pdf.gz"), &gz_di(b"%PDF", Some("altro.pdf")))).unwrap(), una("referto.pdf"));
        assert_eq!(guarda(&scrivi(&d.join("REFERTO.PDF.GZ"), &gz_di(b"%PDF", None))).unwrap(), una("REFERTO.PDF"));
        // Senza «.gz»: il nome scritto dentro, ma solo il suo ultimo pezzo.
        assert_eq!(guarda(&scrivi(&d.join("scaricato"), &gz_di(b"x", Some("../../etc/passwd")))).unwrap(), una("passwd"));
        assert_eq!(guarda(&scrivi(&d.join("scaricato-2"), &gz_di(b"x", Some("C:\\Utenti\\referto.pdf")))).unwrap(), una("referto.pdf"));
        assert_eq!(guarda(&scrivi(&d.join("senza-nome"), &gz_di(b"x", None))).unwrap(), una("senza-nome"));
        assert_eq!(guarda(&scrivi(&d.join("coi-puntini"), &gz_di(b"x", Some("a/..")))).unwrap(), una("coi-puntini"));
    }

    #[test]
    fn troppe_voci_si_ferma_al_tetto() {
        let d = cartella_di_prova("archivi-elenca-troppe");
        let nomi: Vec<String> = (0..30).map(|i| format!("{i}.txt")).collect();
        let voci: Vec<(&str, &[u8])> = nomi.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
        let (zip, tar) = (scrivi(&d.join("a.zip"), &zip_con(&voci)), scrivi(&d.join("a.tar"), &tar_con(&voci)));
        let av = Avanzamento::nuovo();
        for archivio in [&zip, &tar] {
            assert_eq!(elenca(archivio, &TettiArchivi { voci: 29, ..TETTI_ARCHIVI }, &av), Err(ErroreArchivio::TroppeVoci), "{}", archivio.display());
            assert_eq!(elenca(archivio, &TettiArchivi { voci: 30, ..TETTI_ARCHIVI }, &av).unwrap().len(), 30);
        }
    }

    #[test]
    fn una_voce_cifrata_e_un_collegamento_si_vedono() {
        let d = cartella_di_prova("archivi-elenca-cifrata");
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opzioni = zip::write::SimpleFileOptions::default();
        z.start_file("in chiaro.txt", opzioni).unwrap();
        z.write_all(b"ciao").unwrap();
        z.start_file("segreto.txt", opzioni.with_deprecated_encryption(b"password").unwrap()).unwrap();
        z.write_all(b"segreto").unwrap();
        z.add_symlink("verso-fuori", "../../fuori", opzioni).unwrap();
        let archivio = scrivi(&d.join("a.zip"), &z.finish().unwrap().into_inner());
        let voci = guarda(&archivio).unwrap();
        let notizie: Vec<(&str, bool, bool)> = voci.iter().map(|v| (v.nome.as_str(), v.cifrata, v.collegamento)).collect();
        assert_eq!(notizie, [("in chiaro.txt", false, false), ("segreto.txt", true, false), ("verso-fuori", false, true)]);
        assert_eq!(voci[1].byte, Some(7), "la misura si sa anche senza la password");
        // Nel tar: collegamenti simbolici, collegamenti veri e file speciali.
        let mut t = tar::Builder::new(Vec::new());
        let mut h = intestazione_tar("verso-fuori", 0, tar::EntryType::Symlink);
        h.set_link_name("../../fuori").unwrap();
        h.set_cksum();
        t.append(&h, &b""[..]).unwrap();
        t.append(&intestazione_tar("coda", 0, tar::EntryType::Fifo), &b""[..]).unwrap();
        t.append(&intestazione_tar("a.txt", 1, tar::EntryType::Regular), &b"x"[..]).unwrap();
        let notizie: Vec<(String, bool)> =
            guarda(&scrivi(&d.join("a.tar"), &t.into_inner().unwrap())).unwrap().into_iter().map(|v| (v.nome, v.collegamento)).collect();
        assert_eq!(notizie, [("verso-fuori".to_owned(), true), ("coda".to_owned(), false), ("a.txt".to_owned(), false)]);
    }

    #[test]
    fn uno_zip_con_le_intestazioni_che_non_coincidono_non_si_elenca() {
        let d = cartella_di_prova("archivi-elenca-incoerente");
        let buono = zip_con(&[("referto-vero.txt", b"Dose 10 mg"), ("altro.txt", b"x")]);
        assert_eq!(guarda(&scrivi(&d.join("buono.zip"), &buono)).unwrap().len(), 2);
        // Il nome davanti ai dati (lo legge chi scorre l'archivio in fila) dice un'altra cosa di
        // quello in fondo (lo legge chi guarda la directory): la prima intestazione è al byte 0,
        // col nome dal byte 30.
        let mut cattivo = buono.clone();
        assert_eq!(&cattivo[30..46], b"referto-vero.txt");
        cattivo[30..46].copy_from_slice(b"referto-finto.tx");
        assert_eq!(guarda(&scrivi(&d.join("cattivo.zip"), &cattivo)), Err(ErroreArchivio::Incoerente));
    }

    #[test]
    fn i_nomi_vecchi_in_cp437_si_leggono() {
        let d = cartella_di_prova("archivi-elenca-cp437");
        // Uno zip fatto da un programma vecchio: «è» è il byte 0x8A, senza il segno dell'UTF-8.
        let mut zip = zip_con(&[("caffX.txt", b"x")]);
        let posti: Vec<usize> = zip.windows(9).enumerate().filter(|(_, w)| *w == b"caffX.txt").map(|(i, _)| i).collect();
        assert_eq!(posti.len(), 2, "il nome sta davanti ai dati e nella directory");
        for p in posti {
            zip[p + 4] = 0x8A;
        }
        assert_eq!(guarda(&scrivi(&d.join("vecchio.zip"), &zip)).unwrap()[0].nome, "caffè.txt");
        // In un tar un nome che non è UTF-8 si mostra coi caratteri sostitutivi.
        let mut tar = tar_con(&[("caffX.txt", b"x")]);
        tar[4] = 0x8A;
        let mut h = tar::Header::from_byte_slice(&tar[..512]).clone();
        h.set_cksum();
        tar[..512].copy_from_slice(h.as_bytes());
        assert_eq!(guarda(&scrivi(&d.join("vecchio.tar"), &tar)).unwrap()[0].nome, "caff\u{FFFD}.txt");
    }

    #[test]
    fn un_archivio_che_si_gonfia_si_ferma_anche_solo_a_guardarlo() {
        let d = cartella_di_prova("archivi-elenca-bomba");
        // 30 MB di zeri in un tar.gz di pochi KB.
        let mut t = tar::Builder::new(Vec::new());
        t.append(&intestazione_tar("zeri.bin", 30 << 20, tar::EntryType::Regular), std::io::repeat(0).take(30 << 20)).unwrap();
        t.append(&intestazione_tar("dopo.txt", 1, tar::EntryType::Regular), &b"x"[..]).unwrap();
        let archivio = scrivi(&d.join("zeri.tar.gz"), &gz_di(&t.into_inner().unwrap(), None));
        assert!(std::fs::metadata(&archivio).unwrap().len() < 100_000);
        let av = Avanzamento::nuovo();
        assert_eq!(guarda(&archivio).unwrap().len(), 2, "coi tetti veri 30 MB si guardano");
        let stretti = TettiArchivi { totale: 10 << 20, ..TETTI_ARCHIVI };
        assert_eq!(elenca(&archivio, &stretti, &av), Err(ErroreArchivio::TroppoGrande));
        let sospettosi = TettiArchivi { rapporto: 100, rapporto_da: 1 << 20, ..TETTI_ARCHIVI };
        assert_eq!(elenca(&archivio, &sospettosi, &av), Err(ErroreArchivio::Sospetto));
        // «Annulla» si ascolta anche mentre si scorre.
        av.annulla();
        assert_eq!(elenca(&archivio, &TETTI_ARCHIVI, &av), Err(ErroreArchivio::Annullato));
    }

    #[test]
    fn quello_che_non_si_apre_si_dice_col_suo_errore() {
        let d = cartella_di_prova("archivi-elenca-errori");
        let con_firma = |firma: &[u8]| [firma, &[0u8; 600][..]].concat();
        assert_eq!(guarda(&scrivi(&d.join("a.7z"), &con_firma(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]))), Err(ErroreArchivio::FormatoNonGestito));
        assert_eq!(guarda(&scrivi(&d.join("a.rar"), &con_firma(b"Rar!\x1A\x07\x00"))), Err(ErroreArchivio::FormatoNonGestito));
        assert_eq!(guarda(&scrivi(&d.join("testo.zip"), b"non sono un archivio")), Err(ErroreArchivio::NonValido));
        assert_eq!(guarda(&d.join("non-c-e.zip")), Err(ErroreArchivio::Io(std::io::ErrorKind::NotFound)));
        // Uno zip tagliato a metà e un tar.gz tagliato a metà.
        let zip = zip_con(&[("a.txt", &[7u8; 5000])]);
        assert_eq!(guarda(&scrivi(&d.join("tagliato.zip"), &zip[..zip.len() / 2])), Err(ErroreArchivio::NonValido));
        let targz = gz_di(&tar_con(&[("a.txt", &[7u8; 5000]), ("b.txt", &[8u8; 5000])]), None);
        assert_eq!(guarda(&scrivi(&d.join("tagliato.tar.gz"), &targz[..targz.len() / 2])), Err(ErroreArchivio::Rovinato));
    }

    /// Revisione dell'11/12, M3: un nome lungo aveva il suo tetto (64 KiB), la somma dei nomi
    /// no. Centomila nomi da 64 KiB di byte non UTF-8 (ognuno diventa tre volte più grande)
    /// stanno in un tar.gz di pochi MB e facevano tenere in memoria decine di GB.
    #[test]
    fn tanti_nomi_lunghi_non_riempiono_la_memoria() {
        let d = cartella_di_prova("archivi-elenca-tanti-nomi-lunghi");
        let mut t = tar::Builder::new(Vec::new());
        for i in 0..400u32 {
            let mut nome = vec![0xFFu8; 64 * 1024 - 8];
            nome.extend_from_slice(format!("{i:08}").as_bytes());
            t.append(&intestazione_tar("././@LongLink", nome.len() as u64, tar::EntryType::GNULongName), nome.as_slice()).unwrap();
            t.append(&intestazione_tar("x", 0, tar::EntryType::Symlink), &b""[..]).unwrap();
        }
        let archivio = scrivi(&d.join("nomi.tar.gz"), &gz_di(&t.into_inner().unwrap(), None));
        let voci = guarda(&archivio).unwrap();
        assert_eq!(voci.len(), 400);
        let byte_dei_nomi: usize = voci.iter().map(|v| v.nome.len()).sum();
        assert!(byte_dei_nomi <= 4 << 20, "{byte_dei_nomi} byte di nomi tenuti in memoria");
        // E la somma ha il suo tetto: oltre, l'archivio ha troppe voci per guardarlo.
        let mut t = tar::Builder::new(Vec::new());
        for i in 0..9_000u32 {
            let mut nome = vec![b'n'; 4_000];
            nome.extend_from_slice(format!("{i:08}").as_bytes());
            t.append(&intestazione_tar("././@LongLink", nome.len() as u64, tar::EntryType::GNULongName), nome.as_slice()).unwrap();
            t.append(&intestazione_tar("x", 0, tar::EntryType::Symlink), &b""[..]).unwrap();
        }
        let archivio = scrivi(&d.join("troppi-nomi.tar.gz"), &gz_di(&t.into_inner().unwrap(), None));
        assert_eq!(guarda(&archivio), Err(ErroreArchivio::TroppeVoci));
    }

    /// Revisione dell'11/12, B5: la misura scritta in un'intestazione pax qui non si applica (il
    /// tar si legge «grezzo»), mentre GNU tar e 7-Zip la applicano: lo stesso archivio mostrava
    /// voci diverse a programmi diversi. Come per lo zip con le due intestazioni diverse, un tar
    /// così non si legge.
    #[test]
    fn una_misura_pax_diversa_da_quella_dell_intestazione_non_si_legge() {
        let d = cartella_di_prova("archivi-elenca-pax-misura");
        let con_pax = |pax: &str| {
            let mut t = tar::Builder::new(Vec::new());
            t.append(&intestazione_tar("PaxHeaders/a", pax.len() as u64, tar::EntryType::XHeader), pax.as_bytes()).unwrap();
            t.append(&intestazione_tar("a.txt", 1, tar::EntryType::Regular), &b"x"[..]).unwrap();
            t.into_inner().unwrap()
        };
        assert_eq!(guarda(&scrivi(&d.join("diversa.tar"), &con_pax("11 size=10\n"))), Err(ErroreArchivio::Incoerente));
        // La stessa misura dell'intestazione va bene.
        assert_eq!(guarda(&scrivi(&d.join("uguale.tar"), &con_pax("10 size=1\n"))).unwrap(), [voce("a.txt", 1)]);
    }

    /// Revisione dell'11/12, M3 (nota sullo zip): la libreria zip tiene in memoria tutta la
    /// directory dell'archivio, coi nomi, i campi in più e i commenti di ogni voce. Uno zip con
    /// una directory di centinaia di MB non si apre: lo si vede prima, leggendo il file a pezzi.
    /// E i nomi da mostrare si accorciano, come quelli di un tar.
    #[test]
    fn uno_zip_con_una_directory_enorme_non_si_apre() {
        let d = cartella_di_prova("archivi-elenca-directory-enorme");
        // 300 voci con un nome di 60.000 byte: 18 MB di directory.
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let lungo = "n".repeat(60_000);
        for i in 0..300 {
            let opzioni = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            z.start_file(format!("{lungo}{i}.txt"), opzioni).unwrap();
        }
        let archivio = scrivi(&d.join("nomi-enormi.zip"), &z.finish().unwrap().into_inner());
        let voci = guarda(&archivio).unwrap();
        assert_eq!(voci.len(), 300, "sotto il tetto si apre");
        assert!(voci.iter().all(|v| v.nome.len() <= 4096), "i nomi da mostrare si accorciano");
        let stretti = TettiArchivi { directory: 10 << 20, ..TETTI_ARCHIVI };
        assert_eq!(elenca(&archivio, &stretti, &Avanzamento::nuovo()), Err(ErroreArchivio::TroppeVoci));
    }
}
