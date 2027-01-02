//! L'exe che si scarica: e' il launcher (gioca/) con la mod dentro. Il suo pulsante «Installa» la mette in una cartella sua, accanto a
//! quella di Daybreak se c'e', e poi diventa «Gioca». Non tocca il gioco ne' altre mod, e non serve installare altro.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod apri;
use gioca::{novita, Domanda, Icona, Pacchetto, Voce};
use std::{collections::BTreeSet, fs, io, path::{Path, PathBuf}};

/// (dove, dati, si sostituisce se c'e' gia'). Le .dll, il .dat, il .bin e l'.exe sono compressi da build.rs.
const FILE: [(&str, &[u8], bool); 14] = [
    ("skin/dll/skin_personalizzate.dll", include_bytes!(concat!(env!("OUT_DIR"), "/skin_personalizzate.lzms")), true),
    // il programma che avvia il gioco (gioca/) e la libreria che ci mette dentro (avvio/)
    ("skin/dll/avvio.dll", include_bytes!(concat!(env!("OUT_DIR"), "/avvio.lzms")), true),
    (GIOCA, include_bytes!(concat!(env!("OUT_DIR"), "/gioca.lzms")), true),
    // da questo il launcher prepara Daybreak come aggiunta, con la copia di chi gioca: differenze e impronte, non i file
    ("skin/boss_e_armi.dat", include_bytes!(concat!(env!("OUT_DIR"), "/boss_e_armi.lzms")), true),
    // la skin del drago, solo la parte nostra: il launcher la monta col costume del gioco (gioca/src/drago.rs)
    ("skin/drago.lzms", include_bytes!("../dati/drago.lzms"), true),
    ("skin/dll/skin_nuove.txt", include_bytes!("../dati/skin_nuove.txt"), false),
    ("skin/mod/menu/01_071_SkinEditor.gfx", include_bytes!("../dati/01_071_SkinEditor.gfx"), true),
    ("skin/mod/parts/METTI QUI LE SKIN.txt", include_bytes!("../dati/METTI QUI LE SKIN.txt"), false),
    // la schermata del titolo (strumenti/crea_intro.py)
    ("skin/dll/intro.bin", include_bytes!(concat!(env!("OUT_DIR"), "/intro.lzms")), true),
    ("skin/mod/menu/05_000_title.gfx", include_bytes!("../dati/intro/05_000_title.gfx"), true),
    ("skin/mod/menu/05_001_title_logo.gfx", include_bytes!("../dati/intro/05_001_title_logo.gfx"), true),
    ("skin/mod/menu/01_common_h.sblytbnd.dcx", include_bytes!("../dati/intro/01_common_h.sblytbnd.dcx"), true),
    ("skin/mod/menu/01_common_l.sblytbnd.dcx", include_bytes!("../dati/intro/01_common_l.sblytbnd.dcx"), true),
    // senza questo il bottone Arena non compare
    ("arena/catalogo.json", include_bytes!("../../arena/catalogo.json"), true),
];
/// Arena, Boss Rush e Torre: fatti dai file originali del gioco (strumenti/crea_salto_arena.py, crea_boss_rush.py, crea_torre.py).
const SALTO: [(&str, &[u8]); 43] = [
    ("skin/mod/event/common.emevd.dcx", include_bytes!("../dati/salto/common.emevd.dcx")),
    ("skin/mod/event/m13_20_00_00.emevd.dcx", include_bytes!("../dati/salto/m13_20_00_00.emevd.dcx")),
    ("skin/mod/map/mapstudio/m13_20_00_00.msb.dcx", include_bytes!("../dati/salto/m13_20_00_00.msb.dcx")),
    // da questi la mod prepara ogni partita: Colosseo con un boss, e Boss Rush
    ("arena/colosseo/solo/m13_20_00_00.emevd.dcx", include_bytes!("../dati/colosseo/solo/m13_20_00_00.emevd.dcx")),
    ("arena/colosseo/solo/m13_20_00_00.msb.dcx", include_bytes!("../dati/colosseo/solo/m13_20_00_00.msb.dcx")),
    ("arena/colosseo/rush/m13_20_00_00.emevd.dcx", include_bytes!("../dati/colosseo/rush/m13_20_00_00.emevd.dcx")),
    ("arena/colosseo/rush/m13_20_00_00.msb.dcx", include_bytes!("../dati/colosseo/rush/m13_20_00_00.msb.dcx")),
    // la torre, e su cosa camminano i boss e i muri invisibili: per lei i suoi, per il Colosseo quelli del gioco
    ("arena/colosseo/torre/m13_20_00_00.emevd.dcx", include_bytes!("../dati/colosseo/torre/m13_20_00_00.emevd.dcx")),
    ("arena/colosseo/torre/m13_20_00_00.msb.dcx", include_bytes!("../dati/colosseo/torre/m13_20_00_00.msb.dcx")),
    ("arena/colosseo/torre/m13_20_00_00.nva.dcx", include_bytes!("../dati/colosseo/torre/m13_20_00_00.nva.dcx")),
    ("arena/colosseo/torre/m13_20_00_00.nvmhktbnd.dcx", include_bytes!("../dati/colosseo/torre/m13_20_00_00.nvmhktbnd.dcx")),
    ("arena/colosseo/torre/h13_20_00_00.hkxbhd", include_bytes!("../dati/colosseo/torre/h13_20_00_00.hkxbhd")),
    ("arena/colosseo/torre/l13_20_00_00.hkxbhd", include_bytes!("../dati/colosseo/torre/l13_20_00_00.hkxbhd")),
    ("arena/colosseo/torre/m13_20_00_00_0000.btl.dcx", include_bytes!("../dati/colosseo/torre/m13_20_00_00_0000.btl.dcx")),
    ("arena/colosseo/solo/m13_20_00_00_0000.btl.dcx", include_bytes!("../dati/colosseo/solo/m13_20_00_00_0000.btl.dcx")),
    ("arena/colosseo/torre/m13_20_0000.gparam.dcx", include_bytes!("../dati/colosseo/torre/m13_20_0000.gparam.dcx")),
    ("arena/colosseo/solo/m13_20_0000.gparam.dcx", include_bytes!("../dati/colosseo/solo/m13_20_0000.gparam.dcx")),
    ("arena/colosseo/solo/m13_20_00_00.nva.dcx", include_bytes!("../dati/colosseo/solo/m13_20_00_00.nva.dcx")),
    ("arena/colosseo/solo/m13_20_00_00.nvmhktbnd.dcx", include_bytes!("../dati/colosseo/solo/m13_20_00_00.nvmhktbnd.dcx")),
    ("arena/colosseo/solo/h13_20_00_00.hkxbhd", include_bytes!("../dati/colosseo/solo/h13_20_00_00.hkxbhd")),
    ("arena/colosseo/solo/l13_20_00_00.hkxbhd", include_bytes!("../dati/colosseo/solo/l13_20_00_00.hkxbhd")),
    // devono esserci gia' all'avvio, o cambiarli non serve
    ("skin/mod/map/m13/m13_20_00_00/m13_20_00_00.nva.dcx", include_bytes!("../dati/colosseo/solo/m13_20_00_00.nva.dcx")),
    ("skin/mod/map/m13/m13_20_00_00/m13_20_00_00.nvmhktbnd.dcx", include_bytes!("../dati/colosseo/solo/m13_20_00_00.nvmhktbnd.dcx")),
    ("skin/mod/map/m13/m13_20_00_00/h13_20_00_00.hkxbhd", include_bytes!("../dati/colosseo/solo/h13_20_00_00.hkxbhd")),
    ("skin/mod/map/m13/m13_20_00_00/l13_20_00_00.hkxbhd", include_bytes!("../dati/colosseo/solo/l13_20_00_00.hkxbhd")),
    ("skin/mod/map/m13/m13_20_00_00/m13_20_00_00_0000.btl.dcx", include_bytes!("../dati/colosseo/solo/m13_20_00_00_0000.btl.dcx")),
    ("skin/mod/param/drawparam/m13_20_0000.gparam.dcx", include_bytes!("../dati/colosseo/solo/m13_20_0000.gparam.dcx")),
    // dialoghi sempre caricati, piu' il mercante del Boss Rush
    ("skin/mod/script/talk/m00_00_00_00.talkesdbnd.dcx", include_bytes!("../dati/colosseo/m00_00_00_00.talkesdbnd.dcx")),
    // la statua del drago nel campo di prova: da li' si parte come dal tavolo della Tavola Rotonda (strumenti/statua)
    ("skin/mod/map/mapstudio/m10_00_00_00.msb.dcx", include_bytes!("../dati/statua/m10_00_00_00.msb.dcx")),
    ("skin/mod/asset/aeg/aeg574/aeg574_653.geombnd.dcx", include_bytes!("../dati/statua/aeg574_653.geombnd.dcx")),
    ("skin/mod/asset/aeg/aeg574/aeg574_653_h.geomhkxbnd.dcx", include_bytes!("../dati/statua/aeg574_653_h.geomhkxbnd.dcx")),
    ("skin/mod/asset/aeg/aeg574/aeg574_653_l.geomhkxbnd.dcx", include_bytes!("../dati/statua/aeg574_653_l.geomhkxbnd.dcx")),
    ("skin/mod/asset/aet/aet574/aet574_653.tpf.dcx", include_bytes!("../dati/statua/aet574_653.tpf.dcx")),
    ("skin/mod/asset/aet/aet574/aet574_653_l.tpf.dcx", include_bytes!("../dati/statua/aet574_653_l.tpf.dcx")),
    ("skin/mod/asset/aet/aet574/aet574_654.tpf.dcx", include_bytes!("../dati/statua/aet574_654.tpf.dcx")),
    ("skin/mod/asset/aet/aet574/aet574_654_l.tpf.dcx", include_bytes!("../dati/statua/aet574_654_l.tpf.dcx")),
    // il cielo della Tavola Rotonda: le tre immagini di quello del gioco rifatte al tramonto (strumenti/statua/cielo.py)
    ("skin/mod/asset/aet/aet596/aet596_530.tpf.dcx", include_bytes!("../dati/cielo/aet596_530.tpf.dcx")),
    ("skin/mod/asset/aet/aet596/aet596_530_l.tpf.dcx", include_bytes!("../dati/cielo/aet596_530_l.tpf.dcx")),
    ("skin/mod/asset/aet/aet596/aet596_531.tpf.dcx", include_bytes!("../dati/cielo/aet596_531.tpf.dcx")),
    ("skin/mod/asset/aet/aet596/aet596_531_l.tpf.dcx", include_bytes!("../dati/cielo/aet596_531_l.tpf.dcx")),
    ("skin/mod/asset/aet/aet596/aet596_533.tpf.dcx", include_bytes!("../dati/cielo/aet596_533.tpf.dcx")),
    ("skin/mod/asset/aet/aet596/aet596_533_l.tpf.dcx", include_bytes!("../dati/cielo/aet596_533_l.tpf.dcx")),
    // per ultimo: la mod accende il motore solo se trova questo
    ("skin/mod/event/m12_00_00_00.emevd.dcx", include_bytes!("../dati/salto/m12_00_00_00.emevd.dcx")),
];
/// Server di Church Guard (https://www.nexusmods.com/eldenringnightreign/mods/505): il suo file non e' nostro, quindi non e' qui dentro.
const GIOCA: &str = gioca::PROGRAMMA;
/// Di che versione e' la mod installata.
const VERSIONE: &str = "skin/dll/versione.txt";
const LIBRERIA: &str = "skin/dll/skin_personalizzate.dll";
/// Il nome fino alla 2.0.2.
const GIOCA_PRIMA: &str = "Gioca.exe";
const SERVER: &str = "server/cl_server_redirector.dll";
const SERVER_INI: &str = "[cl_server_redirector]
CL_SERVER_URL=https://nightreign.fs-emu.net
;il nostro gruppo: si incontra solo chi ha scritto lo stesso nome
CL_CUSTOM_SHARD_NAME=ColourAscension
;il salvataggio a parte lo sceglie gia' la mod
CL_USE_ALT_SAVE=false
";
const SALVATAGGIO: &str = "NR0000.ca2";
/// La riserva, per chi vuole Seamless: il resto parte dal collegamento.
const SEAMLESS: &str = "@echo off\nstart \"\" \"%~dp0Colourful Ascension.exe\" --seamless\n";
const LEGGIMI: &str = "COLOURFUL ASCENSION

Per giocare: il collegamento \"Colourful Ascension\" sul desktop, oppure Colourful Ascension.exe in questa cartella.
Si apre il launcher: Gioca, Aggiorna, Aggiungi Daybreak, Log. Si usa con mouse, rotella, tastiera e controller.
Avvia con Seamless.bat e' la riserva, se il server va giu': serve Seamless Co-op, con la cartella SeamlessCoop dentro \"seamless\".

- Serve solo il gioco su Steam.
- Per giocare con gli altri serve il file di Church Guard, cl_server_redirector.dll. Lo chiede \"Installa\"; per metterlo dopo, copialo in \"server\":
  https://www.nexusmods.com/eldenringnightreign/mods/505
  Senza, si gioca da soli.
- \"Aggiungi Daybreak\" e' facoltativo: mette i contenuti di Daybreak 2.1.9 Hotfix-1 (boss, armi, reliquie, eventi) presi dalla tua copia,
  una volta sola: dopo la copia si puo' cancellare. Servono 7 GB liberi. Lo stesso pulsante la accende e la spegne.
  Accesa ha un salvataggio suo (NR0000.cb2), che parte da quello della mod. Nel gruppo la scelta dev'essere uguale per tutti.
- Il salvataggio e' a parte (NR0000.ca2): quello del gioco e quello di Daybreak non vengono toccati.
- Se non parte, premi Log: c'e' scritto perche'. Se sparisce un file, guarda se l'ha tolto l'antivirus.
- Per toglierla basta cancellare questa cartella e i collegamenti.

avvio.dll usa parti di me3 di garyttierney (https://github.com/garyttierney/me3), licenza MIT: skin/dll/LICENZA-me3-MIT.txt
";
/// Gli avvii della 2.0.0, che passavano da me3. Si tolgono solo se sono quelli scritti dall'installatore.
fn togli_vecchi(d: &Path) {
    for (f, suo) in [("Colourful Ascension.me3", "Lo riscrive l'installatore"), ("Colourful Ascension + Seamless.me3", "Lo riscrive l'installatore"), ("Avvia.bat", "garyttierney\\me3")] {
        if fs::read_to_string(d.join(f)).is_ok_and(|t| t.contains(suo)) {
            let _ = fs::remove_file(d.join(f));
        }
    }
}
/// Una cartella di Daybreak: serve solo a prendere il file del server e le cose fatte con la mod di prima. Non si tocca.
fn e_daybreak(d: &Path) -> bool {
    d.join("dll/ServerRedirector/cl_server_redirector.dll").is_file()
}
/// Percorsi .me3 scritti dentro un collegamento di Windows (testo a uno o due byte).
fn dal_collegamento(d: &[u8]) -> Vec<PathBuf> {
    let due = |da: usize| -> String { String::from_utf16_lossy(&d[da.min(d.len())..].chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect::<Vec<_>>()) };
    let mut r = vec![];
    for t in [due(0), due(1), d.iter().map(|x| *x as char).collect()] {
        let b = t.to_lowercase();
        // stessa lunghezza solo se il minuscolo non cambia i byte
        if b.len() != t.len() {
            continue;
        }
        for (i, _) in b.match_indices(".me3") {
            if let Some(due_punti) = t[..i].rfind(":\\").filter(|x| *x > 0 && t.is_char_boundary(x - 1)) {
                r.push(PathBuf::from(&t[due_punti - 1..i + 4]));
            }
        }
    }
    r
}
fn dai_collegamenti() -> BTreeSet<PathBuf> {
    let v = |k: &str| std::env::var(k).map(PathBuf::from).unwrap_or_default();
    let (casa, roaming) = (v("USERPROFILE"), v("APPDATA"));
    let mut da: Vec<PathBuf> = vec![casa.join("Desktop"), casa.join("OneDrive/Desktop"), v("PUBLIC").join("Desktop"), roaming.join("Microsoft/Windows/Start Menu"), roaming.join("Microsoft/Internet Explorer/Quick Launch"), roaming.join("Microsoft/Windows/Recent")];
    let mut r = BTreeSet::new();
    while let Some(d) = da.pop() {
        for x in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = x.path();
            if x.file_type().is_ok_and(|t| t.is_dir()) {
                da.push(p);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                r.extend(dal_collegamento(&fs::read(&p).unwrap_or_default()).iter().filter_map(|m| m.parent()).filter(|c| e_daybreak(c)).map(Path::to_path_buf));
            }
        }
    }
    r
}
fn nei_dischi(basta: &dyn Fn() -> bool) -> BTreeSet<PathBuf> {
    let mut da: Vec<(PathBuf, u32)> = ('C'..='Z').map(|c| (PathBuf::from(format!("{c}:\\")), 0)).collect();
    let mut r = BTreeSet::new();
    while let Some((d, n)) = da.pop().filter(|_| !basta()) {
        if e_daybreak(&d) {
            r.insert(d);
            continue;
        }
        for x in fs::read_dir(&d).into_iter().flatten().flatten().filter(|x| n < 10 && x.file_type().is_ok_and(|t| t.is_dir())) {
            let nome = x.file_name().to_string_lossy().to_lowercase();
            if !nome.starts_with('$') && !["windows", "programdata", "system volume information", "node_modules", ".git", "winsxs"].contains(&nome.as_str()) {
                da.push((x.path(), n + 1));
            }
        }
    }
    r
}
/// Scrive accanto e poi scambia: un errore a meta' non lascia file rotti.
fn scrivi(p: &Path, d: &[u8]) -> io::Result<()> {
    fs::create_dir_all(p.parent().unwrap())?;
    let t = p.with_extension("nuovo");
    fs::write(&t, d)?;
    fs::rename(&t, p).inspect_err(|_| drop(fs::remove_file(&t)))
}
/// Quello che uno si e' fatto con la versione per Daybreak: colori, preset, skin aggiunte, punti e scelte dell'arena. Si copia solo
/// quello che qui manca ancora.
fn porta(da: &Path, a: &Path) -> io::Result<usize> {
    const MIEI: [&str; 6] = ["skin/dll/skin_colori.txt", "skin/dll/skin_preset.txt", "skin/dll/skin_nuove.txt", "arena/penombra.json", "arena/gia_visti.txt", "arena/scelta.json"];
    let da = da.join("Italiano e reliquie");
    let skin = fs::read_dir(da.join("skin/mod/parts")).into_iter().flatten().flatten().map(|x| x.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dcx")))
        .filter_map(|p| Some(format!("skin/mod/parts/{}", p.file_name()?.to_str()?)));
    let mut n = 0;
    for f in MIEI.iter().map(|x| x.to_string()).chain(skin) {
        let (x, y) = (da.join(&f), a.join(&f));
        if x.is_file() && !y.exists() {
            scrivi(&y, &fs::read(x)?)?;
            n += 1;
        }
    }
    Ok(n)
}
/// Questo exe ha lo stesso nome del programma: se e' stato messo proprio nella cartella della mod, si sposta e gli lascia il posto.
fn fatti_da_parte(p: &Path) {
    let vero = |x: &Path| x.canonicalize().ok();
    if let (Some(io), Some(li)) = (std::env::current_exe().ok().as_deref().and_then(vero), vero(p)) {
        if io == li {
            let _ = fs::rename(p, p.with_file_name("Installa Colourful Ascension.exe"));
        }
    }
}
/// Il launcher o la sua console possono essere aperti: un exe in uso non si sovrascrive, ma si puo' rinominare. Quello vecchio se ne
/// va alla volta dopo.
fn via_dal_posto(p: &Path) {
    let prima = p.with_extension("prima");
    let _ = fs::remove_file(&prima);
    if p.is_file() && fs::rename(p, &prima).is_ok() {
        let _ = fs::remove_file(&prima);
    }
}
/// Mette tutto nella cartella. `true`: c'e' anche il server. `avanti`: quanto e' fatto, da 0 a 1.
fn installa(d: &Path, avanti: &mut dyn FnMut(f32)) -> Result<bool, String> {
    let male = |p: &Path, e: io::Error| format!("Non riesco a scrivere {}: {e}. Se il gioco è aperto chiudilo e riprova.", p.display());
    let metti = |dove: &str, dati: &[u8]| {
        let p = d.join(dove);
        scrivi(&p, dati).map_err(|e| male(&p, e))
    };
    fatti_da_parte(&d.join(GIOCA));
    // finche' non e' tutto al suo posto la mod non e' di nessuna versione
    let _ = fs::remove_file(d.join(VERSIONE));
    let tutto: usize = FILE.iter().map(|x| x.1.len()).chain(SALTO.iter().map(|x| x.1.len())).sum();
    let mut messi = 0;
    let mut passo = |n: usize| {
        messi += n;
        avanti(messi as f32 / tutto as f32);
    };
    // prima la libreria: se il gioco e' aperto ci si ferma qui
    for (dove, dati, sopra) in FILE {
        if sopra || !d.join(dove).exists() {
            if [".dll", ".dat", ".bin"].iter().any(|x| dove.ends_with(x)) || dove == GIOCA {
                let dati = apri::apri(dati).ok_or("Questo file è rovinato: riscaricalo.")?;
                if dove == GIOCA {
                    via_dal_posto(&d.join(dove));
                }
                metti(dove, &dati)?;
            } else {
                metti(dove, dati)?;
            }
        }
        passo(dati.len());
    }
    for (dove, dati) in SALTO {
        metti(dove, dati)?;
        passo(dati.len());
    }
    let server = d.join(SERVER).is_file();
    let testo = |t: &str| t.replace('\n', "\r\n").into_bytes();
    metti("Avvia con Seamless.bat", &testo(SEAMLESS))?;
    metti("skin/dll/LICENZA-me3-MIT.txt", include_bytes!("../avvio/LICENZA-me3-MIT.txt"))?;
    metti("LEGGIMI.txt", &testo(LEGGIMI))?;
    // chi ha cambiato gruppo o server tiene il suo
    if !d.join("server/cl_server_redirector.ini").exists() {
        metti("server/cl_server_redirector.ini", &testo(SERVER_INI))?;
    }
    togli_vecchi(d);
    let _ = fs::remove_file(d.join(GIOCA_PRIMA));
    metti(VERSIONE, novita::QUESTA.as_bytes())?;
    Ok(server)
}
/// Cartelle dei salvataggi del gioco, una per account, dove il nostro non c'e' ancora e quello del gioco si'.
fn senza_salvataggio(nightreign: &Path) -> Vec<PathBuf> {
    fs::read_dir(nightreign).into_iter().flatten().flatten().map(|x| x.path()).filter(|p| p.join("NR0000.sl2").is_file() && !p.join(SALVATAGGIO).exists()).collect()
}
/// Collegamenti sul desktop e nel menu Start: li fa il programma della mod, che controlla che ci siano.
fn collegamento(d: &Path) -> bool {
    std::process::Command::new(d.join(GIOCA)).arg("--collegamento").status().is_ok_and(|r| r.success())
}
/// Dove si ricorda l'ultima installazione, per aggiornarla al suo posto.
fn ricordo() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Colourful Ascension/cartella.txt")
}
/// Quella data; se no quella di prima (`note`); se no accanto a Daybreak; se no nella cartella dell'utente, che e' l'ultima di `note`.
fn dove(arg: Option<&Path>, note: &[PathBuf], daybreak: Option<&Path>) -> PathBuf {
    arg.filter(|p| p.is_dir() && !e_daybreak(p)).map(Path::to_path_buf)
        .or_else(|| note.iter().find(|p| p.join(LIBRERIA).is_file()).cloned())
        .or_else(|| daybreak.and_then(Path::parent).map(|p| p.join("Colourful Ascension")))
        .unwrap_or_else(|| note.last().cloned().unwrap_or_default())
}
/// Le cartelle di Daybreak, quella usata per ultima davanti: dai collegamenti, o guardando nei dischi.
fn cerca_daybreak(arg: Option<&Path>, v: &Voce) -> Vec<PathBuf> {
    v.stato("Cerco se hai già Daybreak, per tenere i tuoi colori…");
    let mut r: Vec<PathBuf> = arg.filter(|p| e_daybreak(p)).map(Path::to_path_buf).into_iter().chain(dai_collegamenti()).collect();
    if r.is_empty() {
        v.stato("Cerco nei dischi se hai già Daybreak: può volerci un minuto…");
        r = nei_dischi(&|| v.fermo()).into_iter().collect();
    }
    let usata = |p: &PathBuf| fs::metadata(p.join("Italiano e reliquie/skin/dll/skin_colori.txt")).and_then(|m| m.modified()).ok();
    r.sort_by_key(|p| std::cmp::Reverse(usata(p)));
    r
}
const NEXUS: &str = "https://www.nexusmods.com/eldenringnightreign/mods/505";
/// Il file del server dentro quello che uno ha scelto: lui, o l'archivio in cui lo si scarica.
fn server_da(p: &Path) -> Option<Vec<u8>> {
    let giusto = |p: &Path| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("cl_server_redirector.dll"));
    if giusto(p) {
        return fs::read(p).ok();
    }
    let d = std::env::temp_dir().join(format!("colourful-ascension-server-{}", std::process::id()));
    fs::create_dir_all(&d).ok()?;
    let _ = novita::di_windows("tar.exe").arg("-xf").arg(p).arg("-C").arg(&d).status();
    let (mut da, mut r) = (vec![d.clone()], None);
    while let Some(x) = da.pop() {
        for x in fs::read_dir(x).into_iter().flatten().flatten() {
            match x.file_type() {
                Ok(t) if t.is_dir() => da.push(x.path()),
                Ok(t) if t.is_file() && giusto(&x.path()) => r = fs::read(x.path()).ok(),
                _ => {}
            }
        }
    }
    let _ = fs::remove_dir_all(d);
    r
}
/// Il file del server e' di un altro autore: chi vuole giocare con gli altri lo scarica e lo sceglie qui.
fn chiedi_server(v: &Voce) -> Option<Vec<u8>> {
    let mut testo = "Serve il file del server di Church Guard, che non è nella mod: scaricalo dalla sua pagina su Nexus e sceglilo qui. Va bene anche lo zip così com'è.\n\nSenza si gioca da soli, e si può aggiungere dopo.";
    loop {
        v.stato("Rispondi alla domanda per continuare.");
        let d = Domanda { titolo: "Vuoi giocare con gli altri?", testo, scelte: vec![(Icona::Piu, "Scegli il file"), (Icona::Scarica, "Apri la pagina"), (Icona::Gioca, "Gioco da solo")] };
        match v.chiedi(d)? {
            0 => if let Some(p) = v.scegli_file("Il file del server di Church Guard", "*.dll;*.zip;*.7z;*.rar") {
                if let Some(t) = server_da(&p) {
                    return Some(t);
                }
                testo = "In quel file non c'è cl_server_redirector.dll.\n\nScarica quello di Church Guard dalla sua pagina su Nexus e sceglilo qui, oppure gioca da solo: si può aggiungere dopo.";
            },
            1 => gioca::apri_pagina(NEXUS),
            _ => return None,
        }
    }
}
fn nightreign() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Nightreign")
}
/// La mod dentro questo exe. `arg`: la cartella data da chi lo avvia, di solito il launcher che si aggiorna.
struct Mod {
    arg: Option<PathBuf>,
}
impl Mod {
    fn note() -> Vec<PathBuf> {
        let casa = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_else(|| "C:\\".into())).join("Colourful Ascension");
        fs::read_to_string(ricordo()).ok().map(|t| PathBuf::from(t.trim())).into_iter().chain([casa]).collect()
    }
}
impl Pacchetto for Mod {
    fn cartella(&self) -> PathBuf {
        dove(self.arg.as_deref(), &Self::note(), None)
    }
    fn pronta(&self, d: &Path) -> bool {
        fs::read_to_string(d.join(VERSIONE)).is_ok_and(|t| t.trim() == novita::QUESTA) && FILE.iter().map(|x| x.0).chain(SALTO.iter().map(|x| x.0)).all(|f| d.join(f).is_file())
    }
    fn installa(&self, v: &Voce, subito: bool) -> Result<(PathBuf, String), String> {
        let (arg, note) = (self.arg.as_deref(), Self::note());
        let gia = dove(arg, &note, None);
        // chi aggiorna ha gia' risposto la prima volta; col server al suo posto non serve cercare niente
        let chiede = !(subito && gia.join(LIBRERIA).is_file());
        let day = if gia.join(SERVER).is_file() || !chiede { vec![] } else { cerca_daybreak(arg, v) };
        let d = dove(arg, &note, day.first().map(PathBuf::as_path));
        let (mut copia, mut resto) = (vec![], "");
        if chiede && !d.join(SERVER).is_file() {
            if day.first().is_some_and(|da| porta(da, &d).is_err()) {
                resto = " Non ho potuto portare tutti i tuoi colori.";
            }
            let t = match day.first() {
                Some(da) => fs::read(da.join("dll/ServerRedirector/cl_server_redirector.dll")).ok(),
                None => chiedi_server(v),
            };
            if let Some(t) = t {
                scrivi(&d.join(SERVER), &t).map_err(|e| format!("Non riesco a scrivere il file del server: {e}"))?;
            }
        }
        if chiede && !v.fermo() {
            copia = senza_salvataggio(&nightreign());
            let d = Domanda { titolo: "Da dove vuoi partire?", testo: "La mod usa un salvataggio a parte: quello del gioco originale non viene toccato.\n\nPuoi partire da una copia dei tuoi progressi, o ricominciare da zero.", scelte: vec![(Icona::Si, "Copia i miei progressi"), (Icona::Aggiorna, "Comincio da zero")] };
            if !copia.is_empty() && v.chiedi(d) != Some(0) {
                copia.clear();
            }
        }
        if v.fermo() {
            return Err("Fermata: non ho installato niente.".into());
        }
        let server = installa(&d, &mut v.percento("Installo…"))?;
        let _ = scrivi(&ricordo(), d.to_string_lossy().as_bytes());
        for p in copia {
            // si copia e basta: l'originale resta dov'e'
            if fs::read(p.join("NR0000.sl2")).and_then(|t| scrivi(&p.join(SALVATAGGIO), &t)).is_err() {
                resto = " Non ho potuto copiare i tuoi progressi.";
            }
        }
        let icona = if collegamento(&d) { "Fatto: premi «Gioca». C'è anche l'icona sul desktop.".into() } else { format!("Fatto: premi «Gioca». L'icona sul desktop non riesco a farla: la mod è in {}.", d.display()) };
        Ok((d, icona + if server { "" } else { " Senza il file del server si gioca da soli." } + resto))
    }
}
fn main() {
    let (fatto, arg): (Vec<_>, Vec<_>) = std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let m = Mod { arg: arg.into_iter().next().map(PathBuf::from) };
    gioca::pacchetto(Box::leak(Box::new(m)), fatto.iter().any(|a| a == novita::FATTO));
}

#[cfg(test)]
mod prove {
    use super::*;
    fn cartella(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("prova-installatore-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    /// Il numero nella schermata del titolo e' quello di questa versione: nel file (strumenti/crea_intro.py), nella mod che lo riscrive e nel launcher.
    #[test]
    fn versione_nel_titolo() {
        let c_e = |d: &[u8], t: &str| d.windows(t.len()).any(|x| x == t.as_bytes());
        let v = env!("CARGO_PKG_VERSION");
        assert!(c_e(include_bytes!("../dati/intro/05_000_title.gfx"), &format!("Ascension Ver. {v}\0")), "rifare 05_000_title.gfx con crea_intro.py");
        assert!(c_e(include_bytes!("../dati/skin_personalizzate.dll"), v), "ricompilare skin-mod");
        assert!(c_e(include_bytes!("../dati/gioca.exe"), v), "ricompilare il launcher");
    }
    #[test]
    fn nel_collegamento() {
        let t = "xx\"C:\\Giochi\\Città\\Daybreak.me3\"";
        let d: Vec<u8> = [7u8].into_iter().chain(t.encode_utf16().flat_map(|x| x.to_le_bytes())).collect();
        assert!(dal_collegamento(&d).contains(&PathBuf::from("C:\\Giochi\\Città\\Daybreak.me3")));
    }
    /// Fa da launcher aperto in `installazione`.
    #[test]
    #[ignore]
    fn aspetta_un_po() {
        std::thread::sleep(std::time::Duration::from_secs(20));
    }
    #[test]
    fn installazione() {
        let (d, day) = (cartella("nuova"), cartella("daybreak"));
        // senza server si resta da soli, e si sa sempre a che punto e'
        let (m, mut visti) = (Mod { arg: None }, vec![]);
        assert!(!m.pronta(&d) && !installa(&d, &mut |q| visti.push(q)).unwrap() && m.pronta(&d));
        assert!(visti.len() == FILE.len() + SALTO.len() && visti.windows(2).all(|x| x[0] <= x[1]) && visti.last() == Some(&1.));
        // se manca un pezzo, o e' di un'altra versione, si installa di nuovo
        fs::rename(d.join(LIBRERIA), d.join("via")).unwrap();
        assert!(!m.pronta(&d));
        fs::rename(d.join("via"), d.join(LIBRERIA)).unwrap();
        fs::write(d.join(VERSIONE), "2.0.3").unwrap();
        assert!(!m.pronta(&d));
        for (dove, _, _) in FILE {
            let vero = Path::new("dati").join(if dove == GIOCA { "gioca.exe".as_ref() } else { Path::new(dove).file_name().unwrap() });
            assert!(fs::read(d.join(dove)).unwrap() == [vero.clone(), Path::new("dati/intro").join(vero.file_name().unwrap()), Path::new("../arena").join(vero.file_name().unwrap())].iter().find_map(|p| fs::read(p).ok()).unwrap(), "{dove}");
        }
        // con il launcher aperto si aggiorna lo stesso
        fs::copy(std::env::current_exe().unwrap(), d.join(GIOCA)).unwrap();
        let mut aperto = std::process::Command::new(d.join(GIOCA)).args(["aspetta_un_po", "--ignored"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert!(fs::write(d.join(GIOCA), b"x").is_err() && aperto.try_wait().unwrap().is_none());
        installa(&d, &mut |_| ()).unwrap();
        assert!(fs::read(d.join(GIOCA)).unwrap() == fs::read("dati/gioca.exe").unwrap());
        aperto.kill().unwrap();
        aperto.wait().unwrap();
        installa(&d, &mut |_| ()).unwrap();
        assert!(!d.join("Colourful Ascension.prima").exists());
        assert!(SALTO.iter().all(|(dove, dati)| fs::read(d.join(dove)).unwrap() == *dati));
        // le cose fatte con la versione di prima arrivano, e quelle che ci sono gia' restano
        for (f, t) in [("skin/dll/skin_colori.txt", "colori"), ("skin/dll/skin_nuove.txt", "vecchie"), ("skin/mod/parts/bd_m_1.partsbnd.dcx", "skin"), ("skin/mod/parts/note.txt", "no")] {
            scrivi(&day.join("Italiano e reliquie").join(f), t.as_bytes()).unwrap();
        }
        assert_eq!(porta(&day, &d).unwrap(), 2);
        assert!(fs::read(d.join("skin/dll/skin_colori.txt")).unwrap() == b"colori" && fs::read(d.join("skin/dll/skin_nuove.txt")).unwrap() != b"vecchie" && !d.join("skin/mod/parts/note.txt").exists());
        // col server, e installando sopra: il gruppo scritto a mano e i colori restano
        scrivi(&d.join(SERVER), b"x").unwrap();
        scrivi(&d.join("server/cl_server_redirector.ini"), b"mio").unwrap();
        // gli avvii della 2.0.0 se ne vanno, un profilo fatto a mano resta
        for (f, x) in [("Colourful Ascension.me3", "# Colourful Ascension. Lo riscrive l'installatore."), ("Avvia.bat", "%LOCALAPPDATA%\\Programs\\garyttierney\\me3\\bin"), ("Colourful Ascension + Seamless.me3", "mio")] {
            scrivi(&d.join(f), x.as_bytes()).unwrap();
        }
        scrivi(&d.join(GIOCA_PRIMA), b"vecchio").unwrap();
        assert!(installa(&d, &mut |_| ()).unwrap());
        assert!(!d.join(GIOCA_PRIMA).exists() && d.join(GIOCA).is_file());
        assert!(!d.join("Colourful Ascension.me3").exists() && !d.join("Avvia.bat").exists() && d.join("Colourful Ascension + Seamless.me3").exists());
        assert!(fs::read(d.join("server/cl_server_redirector.ini")).unwrap() == b"mio" && fs::read(d.join("skin/dll/skin_colori.txt")).unwrap() == b"colori");
        assert!(fs::read_to_string(d.join("Avvia con Seamless.bat")).unwrap().contains("Colourful Ascension.exe\" --seamless\r\n"));
        [d, day].iter().for_each(|x| fs::remove_dir_all(x).unwrap());
    }
    #[test]
    fn salvataggio_a_parte() {
        let d = cartella("salvataggi");
        for f in ["1/NR0000.sl2", "2/NR0000.sl2", "2/NR0000.ca2", "3/altro"] {
            scrivi(&d.join(f), b"x").unwrap();
        }
        // si propone solo a chi ha quello del gioco e non ha ancora il nostro
        assert_eq!(senza_salvataggio(&d), [d.join("1")]);
        assert!(senza_salvataggio(&d.join("non c'e'")).is_empty());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn file_del_server() {
        let d = cartella("server");
        scrivi(&d.join("dentro/mod/CL_server_redirector.dll"), b"vero").unwrap();
        scrivi(&d.join("dentro/altro.dll"), b"no").unwrap();
        let zip = d.join("scaricato è.zip");
        assert!(novita::di_windows("tar.exe").arg("-a").arg("-cf").arg(&zip).arg("-C").arg(d.join("dentro")).arg(".").status().unwrap().success());
        assert_eq!(server_da(&zip).unwrap(), b"vero");
        assert_eq!(server_da(&d.join("dentro/mod/CL_server_redirector.dll")).unwrap(), b"vero");
        assert!(server_da(&d.join("dentro/altro.dll")).is_none() && server_da(&d.join("manca.zip")).is_none());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn cartella_giusta() {
        let (mia, day) = (cartella("mia"), cartella("vecchia"));
        scrivi(&day.join("dll/ServerRedirector/cl_server_redirector.dll"), b"x").unwrap();
        // l'aggiornamento della versione vecchia puo' passare la cartella di Daybreak: li' non si installa
        let casa = mia.join("casa");
        let note = [mia.join("prima"), casa.clone()];
        assert_eq!(dove(Some(&mia), &note, Some(&day)), mia);
        // la prima volta accanto a Daybreak, senza Daybreak nella cartella dell'utente
        assert_eq!(dove(Some(&day), &note, Some(&day)), day.with_file_name("Colourful Ascension"));
        assert!(dove(None, &note, None) == casa && dove(Some("Z:\\non c'e'".as_ref()), &note, None) == casa);
        // dopo, sempre al suo posto
        scrivi(&casa.join("skin/dll/skin_personalizzate.dll"), b"x").unwrap();
        assert_eq!(dove(Some(&day), &note, Some(&day)), casa);
        scrivi(&note[0].join("skin/dll/skin_personalizzate.dll"), b"x").unwrap();
        assert_eq!(dove(None, &note, Some(&day)), note[0]);
        [mia, day].iter().for_each(|x| fs::remove_dir_all(x).unwrap());
    }
}
