//! «Log»: una console che mostra in diretta cosa scrivono l'avvio, la mod e il server. Legge e basta; resta aperta anche col launcher chiuso.
use std::{fs::File, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, time::Duration};
use windows::{core::{w, HSTRING, PCWSTR}, Win32::{Foundation::*, Storage::FileSystem::*, System::{Console::*, Threading::*}, UI::WindowsAndMessaging::*}};

const TITOLO: PCWSTR = w!("Colourful Ascension - Log");
/// Chi aggiorna lo accende: la console gira con lo stesso exe, che va sostituito.
const BASTA: PCWSTR = w!("Local\\ColourfulAscension-log-basta");
/// Di un registro lungo si mostra solo la fine.
const CODA: u64 = 128 << 10;

struct Seguito {
    nome: &'static str,
    colore: &'static str,
    file: PathBuf,
    letti: u64,
    avanzo: Vec<u8>,
}
impl Seguito {
    fn nuovo(nome: &'static str, colore: &'static str, file: PathBuf) -> Self {
        Self { nome, colore, file, letti: 0, avanzo: vec![] }
    }
    /// Le righe intere arrivate dall'ultima volta.
    fn righe(&mut self) -> Vec<String> {
        let Ok(mut f) = File::open(&self.file) else {
            self.letti = 0;
            return vec![];
        };
        let lungo = f.metadata().map_or(0, |m| m.len());
        // il gioco e' ripartito e il registro ricomincia
        if lungo < self.letti {
            self.letti = 0;
            self.avanzo.clear();
        }
        let salta = self.letti == 0 && lungo > CODA;
        if salta {
            self.letti = lungo - CODA;
        }
        if lungo == self.letti || f.seek(SeekFrom::Start(self.letti)).is_err() {
            return vec![];
        }
        let prima = self.avanzo.len();
        let _ = f.take(lungo - self.letti).read_to_end(&mut self.avanzo);
        self.letti += (self.avanzo.len() - prima) as u64;
        let Some(fine) = self.avanzo.iter().rposition(|x| *x == b'\n') else { return vec![] };
        let t: Vec<u8> = self.avanzo.drain(..=fine).collect();
        String::from_utf8_lossy(&t).lines().skip(salta as usize).map(|r| r.trim_end().to_string()).filter(|r| !r.is_empty()).collect()
    }
}

/// Chi manda una foto del log non deve mandare anche i suoi dati: via la cartella personale, il numero di Steam e le password.
fn pulita(r: &str, io: &str) -> String {
    let mut t = r.replace("\\\\", "\\");
    if !io.is_empty() {
        while let Some(i) = t.to_ascii_lowercase().find(&io.to_ascii_lowercase()) {
            t.replace_range(i..i + io.len(), "~");
        }
    }
    if let Some(i) = t.to_ascii_lowercase().find("passw") {
        if let Some(j) = t[i..].find(['=', ':']) {
            t.truncate(i + j + 1);
            t += " (nascosta)";
        }
    }
    let (mut esce, mut cifre) = (String::new(), String::new());
    for c in t.chars().map(Some).chain([None]) {
        match c {
            Some(c) if c.is_ascii_digit() => cifre.push(c),
            _ => {
                esce += if cifre.len() == 17 && cifre.starts_with("7656") { "(steam)" } else { &cifre };
                cifre.clear();
                // niente comandi nascosti per la console
                esce.extend(c.filter(|c| !c.is_control() || *c == '\t'));
            }
        }
    }
    esce
}
fn male(r: &str) -> bool {
    let r = r.to_lowercase();
    ["error", "warn", "non parte", "panic", "non riesco", "manca "].iter().any(|x| r.contains(x))
}

fn seguiti(d: &Path) -> [Seguito; 4] {
    [Seguito::nuovo("avvio", "90", d.join("avvio.log")), Seguito::nuovo("server", "36", d.join("server/cl_server_redirector.log")), Seguito::nuovo("server", "36", d.join("boss e armi/server/cl_server_redirector.log")), Seguito::nuovo("mod", "33", d.join("skin/dll/skin_personalizzate.log"))]
}
fn nuove(v: &mut [Seguito], io: &str) -> String {
    let mut t = String::new();
    for s in v {
        for r in s.righe() {
            let r = pulita(&r, io);
            t += &format!("\x1b[{}m{:<7}\x1b[0m{}{}\x1b[0m\r\n", s.colore, s.nome, if male(&r) { "\x1b[91m" } else { "" }, r);
        }
    }
    t
}

/// La console. Finisce quando la si chiude o quando arriva un aggiornamento.
pub fn mostra(d: &Path) {
    unsafe {
        if AllocConsole().is_err() {
            return;
        }
        let _ = SetConsoleTitleW(TITOLO);
        let Ok(c) = CreateFileW(w!("CONOUT$"), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return };
        let mut m = CONSOLE_MODE::default();
        let _ = GetConsoleMode(c, &mut m);
        let _ = SetConsoleMode(c, m | ENABLE_VIRTUAL_TERMINAL_PROCESSING | ENABLE_PROCESSED_OUTPUT);
        let scrivi = |t: &str| {
            let u: Vec<u16> = t.encode_utf16().collect();
            u.chunks(8000).for_each(|p| { let _ = WriteConsoleW(c, p, None, None); });
        };
        let Ok(basta) = CreateEventW(None, true, false, BASTA) else { return };
        let io = std::env::var("USERPROFILE").unwrap_or_default();
        scrivi("\x1b[1;33mColourful Ascension\x1b[0m - cosa succede mentre giochi. Per chiudere, chiudi questa finestra: il gioco continua.\r\n\r\n");
        let mut v = seguiti(d);
        let mut prima = true;
        while WaitForSingleObject(basta, if prima { 0 } else { Duration::from_millis(400).as_millis() as u32 }) == WAIT_TIMEOUT {
            let t = nuove(&mut v, &io);
            if prima && t.is_empty() {
                scrivi("Non c'è ancora niente: premi Gioca e le righe compaiono qui.\r\n");
            }
            prima = false;
            if !t.is_empty() {
                scrivi(&t);
            }
        }
    }
}
/// Dal launcher: la apre con `exe`, o porta avanti quella gia' aperta.
pub fn apri(exe: &Path) -> Result<(), String> {
    unsafe {
        if let Ok(h) = FindWindowW(PCWSTR::null(), TITOLO) {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
            return Ok(());
        }
    }
    std::process::Command::new(exe).arg("--log").spawn().map(|_| ()).map_err(|e| format!("La console non si apre: {e}"))
}
pub fn chiudi() {
    unsafe {
        if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(BASTA.to_string().unwrap_or_default())) {
            let _ = SetEvent(e);
            let _ = CloseHandle(e);
            std::thread::sleep(Duration::from_millis(600));
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use std::fs;
    #[test]
    fn segue_e_nasconde() {
        let d = std::env::temp_dir().join(format!("prova-gioca-log-{}", std::process::id()));
        fs::create_dir_all(d.join("skin/dll")).unwrap();
        let mut v = seguiti(&d);
        let io = "C:\\Users\\Tizio";
        assert!(nuove(&mut v, io).is_empty());
        let (a, m) = (d.join("avvio.log"), d.join("skin/dll/skin_personalizzate.log"));
        fs::write(&a, " INFO path=\"C:\\\\Users\\\\tizio\\\\Mod\" id 76561190000000001 fine\nCL_SERVER_PASSWORD=segreta\nmeta").unwrap();
        fs::write(&m, "[colori] letti 1000\n").unwrap();
        let t = nuove(&mut v, io);
        assert!(t.contains("path=\"~\\Mod\" id (steam) fine") && t.contains("letti 1000") && t.contains("(nascosta)"), "{t}");
        assert!(!t.to_lowercase().contains("tizio") && !t.contains("segreta") && !t.contains("meta") && !t.contains("76561190"));
        // la riga a meta' esce quando finisce, una volta sola
        fs::write(&a, fs::read_to_string(&a).unwrap() + " riga\nERROR non parte\n").unwrap();
        let t = nuove(&mut v, io);
        assert!(t.contains("meta riga") && t.contains("\x1b[91mERROR") && !t.contains("letti") && nuove(&mut v, io).is_empty());
        // il gioco riparte: si ricomincia da capo
        fs::write(&a, "da capo\n").unwrap();
        assert!(nuove(&mut v, io).contains("da capo"));
        // di uno lunghissimo solo la fine, da una riga intera
        fs::write(&m, (0..40_000).map(|i| format!("riga {i}\n")).collect::<String>()).unwrap();
        v[3] = Seguito::nuovo("mod", "33", m);
        let t = nuove(&mut v, io);
        assert!(t.ends_with("riga 39999\x1b[0m\r\n") && !t.contains("riga 5\x1b") && t.lines().all(|r| r.contains("mod    \x1b[0mriga ")));
        fs::remove_dir_all(d).unwrap();
    }
}
