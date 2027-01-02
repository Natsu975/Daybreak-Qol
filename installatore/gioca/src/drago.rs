//! La skin del drago per Wylder. Con la mod viaggia solo la parte nostra (skin/drago.lzms: modello, texture e pesi); scheletro,
//! animazioni, stoffa e mani si prendono da due costumi che ci sono nel gioco di chi la usa. Si monta una volta, al primo avvio.
use super::{archivi::Archivi, boss::{applica, dentro, impronta, leggi, originale, Oodle}};
use std::{fs, path::Path};

const DATI: &str = "skin/drago.lzms";
/// Impronta dei dati gia' montati.
const FATTO: &str = "skin/dll/drago.txt";
const ELENCO: &str = "skin/dll/skin_nuove.txt";
const PARTI: &str = "skin/mod";
const MODELLO: u16 = 7000;
const EROE: u16 = 0;

mod lzms {
    include!("../../stretta.rs");
    #[link(name = "cabinet", kind = "raw-dylib")]
    extern "system" {
        fn CreateDecompressor(quale: u32, memoria: *const c_void, h: *mut *mut c_void) -> i32;
        fn CloseDecompressor(h: *mut c_void) -> i32;
        fn Decompress(h: *mut c_void, d: *const u8, n: usize, esce: *mut u8, spazio: usize, scritti: *mut usize) -> i32;
    }
    pub fn apri(d: &[u8]) -> Option<Vec<u8>> {
        let mut h = null_mut();
        if unsafe { CreateDecompressor(LZMS, null(), &mut h) } == 0 {
            return None;
        }
        let r = passa(Decompress, h, d);
        unsafe { CloseDecompressor(h) };
        r
    }
    #[cfg(test)]
    pub fn chiudi(d: &[u8]) -> Vec<u8> {
        #[link(name = "cabinet", kind = "raw-dylib")]
        extern "system" {
            fn CreateCompressor(quale: u32, memoria: *const c_void, h: *mut *mut c_void) -> i32;
            fn SetCompressorInformation(h: *mut c_void, cosa: u32, dati: *const u32, lungo: usize) -> i32;
            fn Compress(h: *mut c_void, d: *const u8, n: usize, esce: *mut u8, spazio: usize, scritti: *mut usize) -> i32;
        }
        let (mut h, blocco) = (null_mut(), 64u32 << 20);
        assert!(unsafe { CreateCompressor(LZMS, null(), &mut h) != 0 && SetCompressorInformation(h, 1, &blocco, 4) != 0 });
        passa(Compress, h, d).unwrap()
    }
}
/// I file del gioco da cui si parte (i nomi separati da +), aperti e messi in fila, e l'impronta di tutti insieme.
fn partenza(o: &Oodle, a: &Archivi, gioco: &Path, nomi: &str) -> Option<(Vec<u8>, [u8; 32])> {
    let (mut tutto, mut impronte) = (vec![], vec![]);
    for n in nomi.split('+') {
        let t = originale(a, gioco, n)?;
        impronte.extend(impronta(&t));
        tutto.extend(dentro(o, n, &t)?);
    }
    Some((tutto, impronta(&impronte)))
}
/// Le righe attive dell'elenco: personaggio, posto, modello.
fn righe(t: &str) -> Vec<[u16; 3]> {
    t.lines().filter_map(|l| l.split_whitespace().map_while(|x| x.parse().ok()).collect::<Vec<u16>>().get(..3)?.try_into().ok()).collect()
}
/// L'elenco con il drago nel primo posto libero di Wylder. `None`: c'e' gia', o i tre posti sono occupati.
fn con_il_drago(t: &str) -> Option<String> {
    let v = righe(t);
    if v.iter().any(|r| r[2] == MODELLO) {
        return None;
    }
    let posto = (0..3).find(|p| !v.iter().any(|r| r[0] == EROE && r[1] == *p))?;
    let a_capo = if t.is_empty() || t.ends_with('\n') { "" } else { "\r\n" };
    Some(format!("{t}{a_capo}{EROE} {posto} {MODELLO}\r\n"))
}
/// Da montare: i dati ci sono e non sono quelli gia' montati.
fn serve(d: &Path) -> Option<(Vec<u8>, String)> {
    let dati = fs::read(d.join(DATI)).ok()?;
    let io: String = impronta(&dati).iter().map(|x| format!("{x:02x}")).collect();
    let ci_sono = ["", "_l"].iter().all(|l| d.join(PARTI).join(format!("parts/bd_m_{MODELLO}{l}.partsbnd.dcx")).is_file());
    (!ci_sono || fs::read_to_string(d.join(FATTO)).ok().as_deref() != Some(&io)).then_some((dati, io))
}
/// Monta la skin se serve. `parla`: cosa sta succedendo.
pub fn prepara(d: &Path, gioco: &Path, parla: &dyn Fn(&str)) -> Result<(), String> {
    let Some((dati, io)) = serve(d) else { return Ok(()) };
    parla("Preparo la skin del drago: succede solo la prima volta…");
    let dati = lzms::apri(&dati).ok_or("i dati sono rovinati")?;
    let (_, v) = leggi(&dati).ok_or("i dati sono rovinati")?;
    let (o, a) = (Oodle::nuova(gioco)?, Archivi::nuovi(gioco).ok_or("non riesco a leggere gli archivi del gioco")?);
    let prima = fs::read_to_string(d.join(FATTO)).is_ok();
    let mut pronti = vec![];
    for u in &v {
        let male = || format!("non riesco a preparare {}", u.nome);
        let x = u.diverso.as_ref().ok_or_else(male)?;
        let (t, io) = partenza(&o, &a, gioco, u.da).ok_or_else(male)?;
        if io != u.impronta {
            return Err("il gioco e' stato aggiornato: serve una versione nuova della mod".into());
        }
        let nuovo = applica(&t, x.voci, x.nuovi, x.lungo).ok_or_else(male)?;
        if impronta(&nuovo) != u.finale {
            return Err(male());
        }
        let p = d.join(PARTI).join(u.nome);
        // un file con lo stesso numero che non abbiamo montato noi non si tocca
        if !prima && fs::read(&p).is_ok_and(|f| dentro(&o, u.nome, &f).is_none_or(|f| impronta(&f) != u.finale)) {
            return Err(format!("{} e' gia' di un'altra skin", u.nome));
        }
        pronti.push((p, o.chiudi(&nuovo, x.testa, x.livello, false, &mut |_| true).ok_or_else(male)?));
    }
    let scrivi = |p: &Path, t: &[u8]| {
        let q = p.with_extension("nuovo");
        fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(&q, t)).and_then(|_| fs::rename(&q, p)).map_err(|e| format!("non riesco a scrivere {}: {e}", p.display()))
    };
    for (p, t) in &pronti {
        scrivi(p, t)?;
    }
    // solo la prima volta: chi poi toglie la riga non se la ritrova
    if !prima {
        if let Some(t) = con_il_drago(&fs::read_to_string(d.join(ELENCO)).unwrap_or_default()) {
            scrivi(&d.join(ELENCO), t.as_bytes())?;
        }
    }
    scrivi(&d.join(FATTO), io.as_bytes())
}

#[cfg(test)]
mod prove {
    use super::*;
    use std::path::PathBuf;
    #[test]
    fn posto_libero() {
        assert_eq!(con_il_drago("# nota 0 0 1\r\n").unwrap(), "# nota 0 0 1\r\n0 0 7000\r\n");
        assert_eq!(con_il_drago("0 0 9100\n2 1 5").unwrap(), "0 0 9100\n2 1 5\r\n0 1 7000\r\n");
        assert!(con_il_drago("0 2 7000").is_none() && con_il_drago("0 0 1\n0 1 2\n0 2 3").is_none());
    }
    fn cartella(k: &str) -> PathBuf {
        PathBuf::from(std::env::var(k).unwrap())
    }
    /// CA_GIOCO (nightreign.exe), CA_DRAGO (cartella con i due bd_m_7000 finiti), CA_ESCE (drago.lzms).
    #[test]
    #[ignore]
    fn scrivi_dati() {
        let (exe, da) = (cartella("CA_GIOCO"), cartella("CA_DRAGO"));
        let (o, a) = (Oodle::nuova(&exe).unwrap(), Archivi::nuovi(&exe).unwrap());
        fn b(d: &mut Vec<u8>, t: &[u8]) { d.extend((t.len() as u32).to_le_bytes()); d.extend(t) }
        let mut d = b"CABOSS01".to_vec();
        b(&mut d, b"");
        d.extend(2u32.to_le_bytes());
        for l in ["", "_l"] {
            let (nome, base) = (format!("parts/bd_m_{MODELLO}{l}.partsbnd.dcx"), format!("parts/bd_m_5020{l}.partsbnd.dcx+parts/bd_m_5000{l}.partsbnd.dcx"));
            let t = fs::read(da.join(nome.rsplit('/').next().unwrap())).unwrap();
            let (nuovo, testa) = o.apri(&t).unwrap();
            let (vecchio, io) = partenza(&o, &a, &exe, &base).unwrap();
            let (voci, nuovi) = super::super::boss::prove::confronta(&vecchio, &nuovo);
            println!("{nome}: {} KB, nostri {} KB, dal gioco {} KB", nuovo.len() >> 10, nuovi.len() >> 10, (nuovo.len() - nuovi.len()) >> 10);
            b(&mut d, nome.as_bytes());
            b(&mut d, base.as_bytes());
            d.extend(io);
            d.extend(impronta(&nuovo));
            d.extend(1u32.to_le_bytes());
            d.extend([0; 32]);
            d.extend((nuovo.len() as u32).to_le_bytes());
            d.extend(6u32.to_le_bytes());
            b(&mut d, &testa);
            b(&mut d, &voci);
            b(&mut d, &nuovi);
        }
        assert!(leggi(&d).is_some());
        let c = lzms::chiudi(&d);
        assert!(lzms::apri(&c).unwrap() == d);
        println!("in tutto {} KB, compresso {} KB", d.len() >> 10, c.len() >> 10);
        fs::write(cartella("CA_ESCE"), c).unwrap();
    }
    /// Come da chi gioca: CA_PROVA e' una cartella vuota. Deve uscire il file fatto da noi.
    #[test]
    #[ignore]
    fn prepara_davvero() {
        let (exe, da, d) = (cartella("CA_GIOCO"), cartella("CA_DRAGO"), cartella("CA_PROVA"));
        fs::create_dir_all(d.join("skin/dll")).unwrap();
        fs::copy(cartella("CA_ESCE"), d.join(DATI)).unwrap();
        fs::write(d.join(ELENCO), "# elenco\r\n").unwrap();
        // un file altrui con lo stesso numero resta com'e'
        let mio = d.join("skin/mod/parts/bd_m_7000.partsbnd.dcx");
        fs::create_dir_all(mio.parent().unwrap()).unwrap();
        fs::write(&mio, b"altra skin").unwrap();
        assert!(prepara(&d, &exe, &|_| ()).unwrap_err().contains("un'altra skin") && fs::read(&mio).unwrap() == b"altra skin" && !d.join(FATTO).exists());
        fs::remove_file(&mio).unwrap();
        let t = std::time::Instant::now();
        prepara(&d, &exe, &|_| ()).unwrap();
        println!("montato in {:?}", t.elapsed());
        let o = Oodle::nuova(&exe).unwrap();
        for l in ["", "_l"] {
            let n = format!("bd_m_7000{l}.partsbnd.dcx");
            assert!(o.apri(&fs::read(d.join("skin/mod/parts").join(&n)).unwrap()).unwrap().0 == o.apri(&fs::read(da.join(&n)).unwrap()).unwrap().0, "{n}");
        }
        assert_eq!(fs::read_to_string(d.join(ELENCO)).unwrap(), "# elenco\r\n0 0 7000\r\n");
        // la seconda volta niente, e chi toglie la riga non se la ritrova nemmeno rimontando
        assert!(serve(&d).is_none());
        fs::write(d.join(ELENCO), "").unwrap();
        fs::remove_file(&mio).unwrap();
        prepara(&d, &exe, &|_| ()).unwrap();
        assert!(mio.is_file() && fs::read(d.join(ELENCO)).unwrap().is_empty());
    }
}
