//! Il launcher. Lo usano il programma della mod (main.rs) e l'exe che si scarica (../../src), che ha in piu' la mod dentro e la installa.
mod archivi;
mod boss;
mod disegno;
mod drago;
mod finestra;
pub mod registro;
mod gioco;
mod collegamento;
pub mod novita;
pub use disegno::{Domanda, Icona};
pub use finestra::Voce;
use std::{fs, path::{Path, PathBuf}};
use windows::{core::{w, HSTRING}, Win32::UI::WindowsAndMessaging::*};

/// Il programma della mod, nella sua cartella.
pub const PROGRAMMA: &str = "Colourful Ascension.exe";

/// Quello che ha in piu' l'exe che si scarica: la mod.
pub trait Pacchetto: Sync {
    /// Dov'e' la mod, o dove andrebbe.
    fn cartella(&self) -> PathBuf;
    /// Li' c'e' gia' tutto, di questa versione.
    fn pronta(&self, d: &Path) -> bool;
    /// Mette tutto; torna la cartella e cosa dire. `subito`: e' un aggiornamento, chi ha gia' la mod non ha domande a cui rispondere.
    fn installa(&self, v: &Voce, subito: bool) -> Result<(PathBuf, String), String>;
}

const SALVATAGGIO: &str = "NR0000.ca2";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo {
    Normale,
    Boss,
    Seamless,
}

/// Le impostazioni del server per chi ha Daybreak acceso: un gruppo suo, cosi' non si incontra mai chi l'ha spento. Al massimo 16 lettere.
fn altro_gruppo(t: &str) -> String {
    const NOME: &str = "CL_CUSTOM_SHARD_NAME";
    let nuovo = |v: &str| format!("{NOME}={}DB", v.trim().chars().take(14).collect::<String>());
    let mut fatto = false;
    let mut r: String = t.split_inclusive('\n').map(|l| match l.split_once('=') {
        Some((n, v)) if n.trim() == NOME => {
            fatto = true;
            nuovo(v) + "\r\n"
        }
        _ => l.into(),
    }).collect();
    if !fatto {
        r += &format!("{}[cl_server_redirector]\r\n{}\r\n", if r.is_empty() || r.ends_with('\n') { "" } else { "\r\n" }, nuovo(""));
    }
    r
}
/// Il file del server legge le impostazioni che ha accanto: con Daybreak acceso se ne usa una copia, e l'originale resta com'e'.
fn server_a_parte(d: &Path) -> Result<PathBuf, String> {
    let (da, a) = (d.join("server/cl_server_redirector"), d.join(boss::ACCANTO).join("server/cl_server_redirector"));
    (|| {
        fs::create_dir_all(a.parent().unwrap())?;
        fs::copy(da.with_extension("dll"), a.with_extension("dll"))?;
        fs::write(a.with_extension("ini"), altro_gruppo(&String::from_utf8_lossy(&fs::read(da.with_extension("ini"))?)))
    })().map_err(|e: std::io::Error| format!("Non riesco a preparare il server: {e}"))?;
    Ok(a.with_extension("dll"))
}
/// La prima volta con Daybreak si parte da dove si era con la mod: `dati` e' la cartella dei salvataggi del gioco. Quello di prima resta com'e'.
fn primo_salvataggio(dati: &Path) -> std::io::Result<()> {
    for x in fs::read_dir(dati)?.flatten() {
        let (da, a) = (x.path().join(SALVATAGGIO), x.path().join(boss::SALVATAGGIO));
        if da.is_file() && !a.exists() {
            let q = a.with_extension("cb2.nuovo");
            fs::copy(&da, &q)?;
            fs::rename(&q, &a)?;
        }
    }
    Ok(())
}

/// Cosa dire alla libreria. Senza il file del server e le sue impostazioni non si va mai in linea: finirebbe su quello ufficiale.
fn cosa_caricare(d: &Path, gioco: &Path, modo: Modo) -> Result<String, String> {
    let (libreria, mod_) = (d.join("skin/dll/skin_personalizzate.dll"), d.join("skin/mod"));
    if !libreria.is_file() || !mod_.is_dir() {
        return Err("Mancano dei file della mod: riapri l'exe che hai scaricato e premi «Installa».".into());
    }
    let mut t = String::new();
    let mut metti = |nome: &str, v: &dyn std::fmt::Display| t += &format!("{nome}={v}\n");
    let piu = modo == Modo::Boss;
    if piu && !boss::pronto(d) {
        return Err("Daybreak va aggiunto dal launcher: premi «Aggiungi Daybreak».".into());
    }
    metti("salvataggio", if piu { &boss::SALVATAGGIO } else { &SALVATAGGIO });
    if modo == Modo::Seamless {
        let nrsc = [d.join("seamless/SeamlessCoop/nrsc.dll"), gioco.with_file_name("SeamlessCoop").join("nrsc.dll")].into_iter().find(|p| p.is_file())
            .ok_or("Manca Seamless Co-op: metti la sua cartella SeamlessCoop dentro \"seamless\".")?;
        metti("estensione", &"co2");
        metti("dll", &nrsc.display());
    } else if d.join("server/cl_server_redirector.dll").is_file() && d.join("server/cl_server_redirector.ini").is_file() {
        metti("rete", &1);
        metti("dll", &if piu { server_a_parte(d)? } else { d.join("server/cl_server_redirector.dll") }.display());
    }
    if piu {
        boss::LIBRERIE.iter().for_each(|l| metti("dll", &d.join(boss::ACCANTO).join(l.0).display()));
    }
    metti("dll_mod", &libreria.display());
    metti("file", &mod_.display());
    if piu {
        metti("file", &d.join(boss::CARTELLA).display());
    }
    metti("cache", &d.join("skin/cache").display());
    metti("registro", &d.join("avvio.log").display());
    Ok(t)
}

fn messaggio(t: &str, stile: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, &HSTRING::from(t), w!("Colourful Ascension"), stile | MB_SETFOREGROUND) }
}

/// Nel browser di chi gioca.
pub fn apri_pagina(t: &str) {
    unsafe { windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(t), None, None, SW_SHOWNORMAL) };
}

/// Come si parla con chi gioca: con la finestra, o con i messaggi di Windows quando si parte da un collegamento diretto.
trait Parla {
    /// Steam e' chiuso. `false`: lascia stare.
    fn aspetta_steam(&self) -> bool;
    fn manca_gioco(&self);
    fn dici(&self, _: &str) {}
}
impl Parla for () {
    fn aspetta_steam(&self) -> bool {
        messaggio("Steam e' chiuso: lo sto aprendo.\n\nQuando sei entrato premi OK.", MB_OKCANCEL | MB_ICONINFORMATION) == IDOK
    }
    fn manca_gioco(&self) {
        messaggio("Non trovo Elden Ring Nightreign.\n\nPremi OK e indicami il file nightreign.exe: di solito e' nella cartella Game del gioco.", MB_ICONINFORMATION);
    }
}
impl Parla for finestra::Voce {
    fn aspetta_steam(&self) -> bool {
        self.stato("Steam è chiuso: lo sto aprendo. Il gioco parte appena sei entrato.");
        std::thread::sleep(std::time::Duration::from_millis(500));
        !self.fermo()
    }
    fn manca_gioco(&self) {
        self.stato("Non trovo il gioco: indicami nightreign.exe, di solito nella cartella Game.");
    }
    fn dici(&self, t: &str) {
        self.stato(t);
    }
}

/// `false`: chi gioca ha lasciato stare.
fn gioca(d: &Path, modo: Modo, parla: &dyn Parla) -> Result<bool, String> {
    let _ = fs::remove_file(d.join("avvio.log"));
    let exe = match gioco::trova(d) {
        Some(x) => x,
        None => {
            parla.manca_gioco();
            let Some(x) = gioco::chiedi() else { return Ok(false) };
            let _ = fs::write(d.join("gioco.txt"), x.display().to_string());
            x
        }
    };
    let testo = cosa_caricare(d, &exe, modo)?;
    if gioco::gia_aperto() {
        return Err("Il gioco e' gia' aperto.".into());
    }
    if modo == Modo::Boss {
        let dati = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Nightreign");
        if dati.is_dir() {
            primo_salvataggio(&dati).map_err(|e| format!("Non riesco a copiare il salvataggio per Daybreak: {e}"))?;
        }
    }
    // senza la skin del drago si gioca lo stesso
    let drago = drago::prepara(d, &exe, &|t| parla.dici(t));
    if !gioco::steam_pronto() {
        gioco::apri_steam();
        while !gioco::steam_pronto() {
            if !parla.aspetta_steam() {
                return Ok(false);
            }
        }
    }
    let _ = match &drago {
        Ok(()) => fs::remove_file(d.join("skin/drago non montato.txt")),
        Err(e) => fs::write(d.join("skin/drago non montato.txt"), format!("La skin del drago non c'e': {e}.")),
    };
    gioco::avvia(&exe, &d.join("skin/dll/avvio.dll"), &testo).map(|_| true).map_err(|e| match fs::read_to_string(d.join("avvio.log")).ok().and_then(|t| Some(t.lines().rfind(|r| r.contains("non parte"))?.to_string())) {
        Some(r) => format!("{e}\n\n{}", r.trim()),
        None => e,
    })
}

/// L'exe che si scarica: la stessa finestra, con «Installa» finche' la mod non c'e'.
pub fn pacchetto(p: &'static dyn Pacchetto, subito: bool) {
    let d = p.cartella();
    if std::env::args().any(|a| a == "--log") {
        return registro::mostra(&d);
    }
    if finestra::apri(&d, Some(p), subito).is_err() {
        // la finestra non si apre: si installa lo stesso, senza domande
        let (t, s) = match p.installa(&Voce::muta(), subito) {
            Ok((_, t)) => (t, MB_ICONINFORMATION),
            Err(e) => (e, MB_ICONERROR),
        };
        messaggio(&t, s);
    }
}

pub fn principale() {
    let d: PathBuf = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf())).unwrap_or_default();
    let modo = match std::env::args().nth(1).as_deref() {
        Some("--collegamento") => std::process::exit(!collegamento::fai(&d) as i32),
        Some("--log") => return registro::mostra(&d),
        Some("--boss") => Modo::Boss,
        Some("--seamless") => Modo::Seamless,
        Some("--gioca") => Modo::Normale,
        // se la finestra non si apre si gioca lo stesso
        _ => match finestra::apri(&d, None, false) {
            Ok(()) => return,
            Err(_) => Modo::Normale,
        },
    };
    if let Err(e) = gioca(&d, modo, &()) {
        messaggio(&e, MB_ICONERROR);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn stessa_versione_dell_installatore() {
        let v = |p: &str| fs::read_to_string(p).unwrap().lines().find(|r| r.starts_with("version")).unwrap().to_string();
        assert_eq!(v("Cargo.toml"), v("../Cargo.toml"));
    }

    fn cartella(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("prova-gioca-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for x in ["skin/dll", "skin/mod", "server", "gioco", "dati/Nightreign/1"] {
            fs::create_dir_all(d.join(x)).unwrap();
        }
        fs::write(d.join("skin/dll/skin_personalizzate.dll"), b"").unwrap();
        d
    }

    #[test]
    fn mai_sul_server_ufficiale() {
        let d = cartella("rete");
        let g = d.join("gioco/nightreign.exe");
        let t = |m| cosa_caricare(&d, &g, m);
        assert!(!t(Modo::Normale).unwrap().contains("rete=") && t(Modo::Seamless).is_err() && t(Modo::Boss).is_err());
        fs::write(d.join("server/cl_server_redirector.dll"), b"").unwrap();
        assert!(!t(Modo::Normale).unwrap().contains("rete="), "senza impostazioni non si sa dove va");
        fs::write(d.join("server/cl_server_redirector.ini"), b"").unwrap();
        let n = t(Modo::Normale).unwrap();
        // il server prima della mod, come faceva il profilo
        assert!(n.contains("rete=1\n") && n.find("redirector").unwrap() < n.find("dll_mod").unwrap());
        fs::create_dir_all(d.join("gioco/SeamlessCoop")).unwrap();
        fs::write(d.join("gioco/SeamlessCoop/nrsc.dll"), b"").unwrap();
        let s = t(Modo::Seamless).unwrap();
        assert!(s.contains("nrsc.dll") && s.contains("estensione=co2") && !s.contains("rete=") && !s.contains("redirector"));
        let prima = t(Modo::Normale).unwrap();
        fs::write(d.join("server/cl_server_redirector.ini"), "[cl_server_redirector]\r\nCL_SERVER_PASSWORD=x\r\nCL_CUSTOM_SHARD_NAME=ColourAscension\r\n").unwrap();
        for f in ["mod/regulation.bin", "dll/custom_drop_fxrs.dll", "dll/unlock_wwise_states_nr.dll", "tools/ChanceSetter.dll"].map(|f| d.join("boss e armi").join(f)).into_iter().chain([d.join("arena/boss_aggiunti.txt")]) {
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, b"").unwrap();
        }
        assert!(t(Modo::Boss).is_err(), "pacchetto di una versione di prima");
        fs::write(d.join("boss e armi/versione.txt"), boss::QUALE).unwrap();
        let b = t(Modo::Boss).unwrap();
        assert!(b.matches("\nfile=").count() == 2 && b.matches("\ndll=").count() == 4 && b.contains("salvataggio=NR0000.cb2\n") && b.contains("rete=1"));
        assert!(b.find("skin/mod").or(b.find("skin\\mod")).unwrap() < b.find("boss e armi/mod").unwrap());
        // un gruppo suo sul server, e chi l'ha spento parte come se Daybreak non ci fosse
        let i = fs::read_to_string(d.join("boss e armi/server/cl_server_redirector.ini")).unwrap();
        assert_eq!(i, "[cl_server_redirector]\r\nCL_SERVER_PASSWORD=x\r\nCL_CUSTOM_SHARD_NAME=ColourAscensioDB\r\n");
        assert!(t(Modo::Normale).unwrap() == prima && !prima.contains("boss e armi") && prima.contains("salvataggio=NR0000.ca2\n"));
        assert!(fs::read_to_string(d.join("server/cl_server_redirector.ini")).unwrap().ends_with("=ColourAscension\r\n"));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn gruppi_e_salvataggi() {
        assert_eq!(altro_gruppo("a=1\n;CL_CUSTOM_SHARD_NAME=no\nCL_CUSTOM_SHARD_NAME = Noi\nb=2"), "a=1\n;CL_CUSTOM_SHARD_NAME=no\nCL_CUSTOM_SHARD_NAME=NoiDB\r\nb=2");
        assert_eq!(altro_gruppo(""), "[cl_server_redirector]\r\nCL_CUSTOM_SHARD_NAME=DB\r\n");
        let d = cartella("salvataggi");
        for (f, t) in [("1/NR0000.ca2", "mio"), ("1/NR0000.sl2", "gioco"), ("2/NR0000.ca2", "mio"), ("2/NR0000.cb2", "avanti"), ("3/NR0000.sl2", "gioco")] {
            fs::create_dir_all(d.join("s").join(f).parent().unwrap()).unwrap();
            fs::write(d.join("s").join(f), t).unwrap();
        }
        primo_salvataggio(&d.join("s")).unwrap();
        let l = |f: &str| fs::read_to_string(d.join("s").join(f)).ok();
        assert!(l("1/NR0000.cb2").unwrap() == "mio" && l("1/NR0000.ca2").unwrap() == "mio" && l("2/NR0000.cb2").unwrap() == "avanti" && l("3/NR0000.cb2").is_none());
        fs::remove_dir_all(d).unwrap();
    }

    /// Tutto il giro su un gioco finto. Servono CA_AVVIO_DLL (avvio.dll) e CA_FINTO (gli esempi compilati di ../avvio).
    #[test]
    #[ignore]
    fn giro_intero() {
        let v = |k: &str| PathBuf::from(std::env::var_os(k).expect(k));
        let (d, finto) = (cartella("giro"), v("CA_FINTO"));
        let g = d.join("gioco/nightreign.exe");
        fs::copy(finto.join("finto.exe"), &g).unwrap();
        fs::copy(finto.join("steam_api64.dll"), d.join("gioco/steam_api64.dll")).unwrap();
        let sl2 = d.join("dati/Nightreign/1/NR0000.sl2");
        fs::write(&sl2, "originale").unwrap();
        std::env::set_var("APPDATA", d.join("dati"));
        std::env::set_var("CA_PROVA", "1");
        let base = format!("salvataggio={SALVATAGGIO}\nfile={}\nregistro={}\n", d.join("skin/mod").display(), d.join("avvio.log").display());
        let aspetta = |p: &Path| (0..100).any(|_| p.exists() || { std::thread::sleep(std::time::Duration::from_millis(100)); false });
        let registro = || fs::read_to_string(d.join("avvio.log")).unwrap_or_default();

        // parte, e il salvataggio vero non si tocca
        gioco::avvia(&g, &v("CA_AVVIO_DLL"), &base).unwrap_or_else(|e| panic!("{e}\n{}", registro()));
        assert!(aspetta(&d.join("gioco/esito.txt")), "{}", registro());
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(fs::read_to_string(d.join("gioco/esito.txt")).unwrap(), "originale|2622380");
        assert_eq!(fs::read_to_string(&sl2).unwrap(), "originale");
        assert!(registro().contains("fermato chi voleva cambiare il salvataggio"));

        // una libreria che manca, o un gioco diverso da quello atteso: ci si ferma prima della rete
        fs::remove_file(d.join("gioco/esito.txt")).unwrap();
        let _ = gioco::avvia(&g, &v("CA_AVVIO_DLL"), &format!("{base}dll={}\n", d.join("manca.dll").display()));
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert!(!d.join("gioco/esito.txt").exists() && registro().contains("manca.dll"), "{}", registro());
        std::env::set_var("CA_PROVA_STEAM", "1");
        gioco::avvia(&g, &v("CA_AVVIO_DLL"), &base).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert!(d.join("gioco/esito.txt").exists() && !d.join("gioco/oltre.txt").exists() && registro().contains("non parte"), "{}", registro());
        // impostazioni sbagliate: errore subito, niente gioco a meta'
        assert!(gioco::avvia(&g, &v("CA_AVVIO_DLL"), "salvataggio=NR0000.sl2\n").is_err());
        fs::remove_dir_all(d).unwrap();
    }

    /// Sul PC di chi compila, col gioco installato: lo trova, e dice se Steam e' pronto. Non apre niente.
    #[test]
    #[ignore]
    fn gioco_vero() {
        let g = gioco::trova(&std::env::temp_dir()).expect("gioco non trovato");
        println!("{} | Steam pronto: {} | gioco aperto: {}", g.display(), gioco::steam_pronto(), gioco::gia_aperto());
        assert!(g.ends_with("Game/nightreign.exe"));
    }

    #[test]
    fn librerie_di_steam() {
        let t = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Giochi è\"\n\t}\n}";
        assert_eq!(gioco::valori(t, "path"), ["C:\\Program Files (x86)\\Steam", "D:\\Giochi è"]);
        assert_eq!(gioco::valori("\"installdir\"\t\t\"ELDEN RING NIGHTREIGN\"", "installdir"), ["ELDEN RING NIGHTREIGN"]);
    }

    #[test]
    fn collegamenti() {
        let d = cartella("collegamenti");
        fs::write(d.join("gioco/x.exe"), b"").unwrap();
        let l = d.join("Prova è.lnk");
        assert!(collegamento::uno(&l, &d.join("gioco/x.exe"), "--boss", &d.join("gioco/x.exe")));
        let b = fs::read(&l).unwrap();
        let due: Vec<u8> = "--boss".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(b.windows(due.len()).any(|x| x == due));
        // rifatto uguale non si tocca; cambiato resta lo stesso file, cosi' l'icona non si sposta
        let chi = || unsafe {
            use std::os::windows::io::AsRawHandle;
            use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};
            let f = fs::File::open(&l).unwrap();
            let mut i = BY_HANDLE_FILE_INFORMATION::default();
            GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut i).unwrap();
            (i.nFileIndexHigh, i.nFileIndexLow)
        };
        let quando = || fs::metadata(&l).unwrap().modified().unwrap();
        let (file, ora) = (chi(), quando());
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(collegamento::uno(&l, &d.join("gioco/x.exe"), "--boss", &d.join("gioco/x.exe")));
        assert!(chi() == file && quando() == ora && fs::read(&l).unwrap() == b);
        fs::write(d.join("gioco/nuovo.exe"), b"").unwrap();
        assert!(collegamento::uno(&l, &d.join("gioco/nuovo.exe"), "", &d.join("gioco/nuovo.exe")));
        let c = fs::read(&l).unwrap();
        assert!(chi() == file && quando() > ora && c.windows(9).any(|x| x == b"nuovo.exe") && !c.windows(due.len()).any(|x| x == due));
        // rovinato si rifa', sempre sul posto
        fs::write(&l, b"rotto").unwrap();
        assert!(collegamento::uno(&l, &d.join("gioco/nuovo.exe"), "", &d.join("gioco/nuovo.exe")));
        assert!(chi() == file && fs::read(&l).unwrap().len() > 100);
        fs::remove_dir_all(d).unwrap();
    }
}
