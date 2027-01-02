//! La finestra del launcher: mouse, tastiera, rotella e controller. I lavori lunghi girano a parte e mandano qui il loro stato.
use crate::{boss, disegno::{foglio, posto, Cosa, Disegno, Domanda, Icona, Liquido, Vista, ALTA, COI_PASSI, LARGA, TUTTI}, novita, registro, Modo, Pacchetto, PROGRAMMA};
use std::{cell::RefCell, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc::{channel, Receiver, Sender}, Arc}, time::Instant};
use windows::{core::{w, Result, HSTRING, PCWSTR}, Win32::{Foundation::*, Graphics::Gdi::*, System::{Com::*, LibraryLoader::GetModuleHandleW}, UI::{HiDpi::*, Input::{KeyboardAndMouse::*, XboxController::*}, Shell::*, WindowsAndMessaging::*}}};

const SVEGLIA: u32 = WM_APP + 1;
const WM_MOUSELEAVE: u32 = 0x2a3;
/// I due orologi: uno guarda il controller, l'altro muove il liquido e gira solo quando c'e'.
const OROLOGIO: usize = 1;
const ONDE: usize = 2;
/// Scelta di chi gioca: pacchetto pronto ma spento.
const SPENTO: &str = "boss e armi/spento.txt";

enum Nota {
    Stato(String),
    Fatto(f32),
    /// finito; `true`: il launcher si chiude
    Fine(Lavoro, std::result::Result<String, String>, bool),
    Nuova(String),
    /// la mod adesso e' qui
    Installata(PathBuf),
    Domanda(Arc<Domanda>, Sender<usize>),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lavoro {
    Gioca,
    Aggiorna,
    Boss,
    Installa,
}
/// Come un lavoro parla con la finestra.
#[derive(Clone)]
pub struct Voce(Sender<Nota>, isize, Arc<AtomicBool>);
impl Voce {
    fn manda(&self, n: Nota) {
        let _ = self.0.send(n);
        let _ = unsafe { PostMessageW(Some(HWND(self.1 as _)), SVEGLIA, WPARAM(0), LPARAM(0)) };
    }
    /// Senza finestra: nessuno ascolta, e alle domande nessuno risponde.
    pub fn muta() -> Self {
        Voce(channel().0, 0, Arc::default())
    }
    /// Quanto e' fatto, da 0 a 1: lo scrive dopo `t` e riempie il pulsante.
    pub fn percento<'a>(&'a self, t: &'a str) -> impl FnMut(f32) + 'a {
        let mut prima = -1;
        move |q| {
            let ora = (q * 100.) as i32;
            if ora != prima {
                prima = ora;
                self.manda(Nota::Fatto(q));
                self.stato(&format!("{t} {ora}%"));
            }
        }
    }
    /// Aspetta la risposta: il numero della scelta, o `None` se non c'e' chi risponda.
    pub fn chiedi(&self, d: Domanda) -> Option<usize> {
        let (da, a) = channel();
        self.manda(Nota::Domanda(Arc::new(d), da));
        a.recv().ok()
    }
    /// La finestra di Windows per scegliere un file, fra i tipi dati ("*.dll;*.zip").
    pub fn scegli_file(&self, titolo: &str, tipi: &str) -> Option<PathBuf> {
        scegli(self.1, titolo, Some(tipi))
    }
    pub fn stato(&self, t: &str) {
        self.manda(Nota::Stato(t.into()));
    }
    pub fn fermo(&self) -> bool {
        self.2.load(SeqCst)
    }
}

struct Tutto {
    d: PathBuf,
    disegno: Disegno,
    k: f32,
    grande: bool,
    sopra: Option<Cosa>,
    scelto: Option<Cosa>,
    premuto: Option<Cosa>,
    lavoro: Option<Lavoro>,
    stato: String,
    fatto: Option<f32>,
    nuova: Option<String>,
    voce: Voce,
    note: Receiver<Nota>,
    tasti: u16,
    segue: bool,
    /// i passaggi per aggiungere boss e armi sono aperti
    aiuto: bool,
    liquido: Option<Liquido>,
    /// quando il lavoro e' finito: `true` il liquido arriva all'orlo e svanisce, `false` si svuota
    riuscito: Option<bool>,
    prima: Instant,
    /// c'e' nell'exe che si scarica
    pacco: Option<&'static dyn Pacchetto>,
    /// la mod manca o e' di un'altra versione: il pulsante grande la installa
    serve: bool,
    domanda: Option<(Arc<Domanda>, Sender<usize>)>,
}
thread_local!(static T: RefCell<Option<Tutto>> = const { RefCell::new(None) });
fn con<R>(f: impl FnOnce(&mut Tutto) -> R) -> Option<R> {
    T.with(|t| t.try_borrow_mut().ok().and_then(|mut t| t.as_mut().map(f)))
}

fn acceso(d: &Path) -> bool {
    boss::pronto(d) && !d.join(SPENTO).exists()
}
impl Tutto {
    fn nuovo(d: &Path, disegno: Disegno, voce: Voce, note: Receiver<Nota>, pacco: Option<&'static dyn Pacchetto>) -> Self {
        let serve = pacco.is_some_and(|p| !p.pronta(d));
        let stato = match (serve, d.join("skin/dll/skin_personalizzate.dll").is_file()) {
            (true, false) => "Premi «Installa»: fa tutto da solo.",
            (true, true) => "Hai una versione diversa: «Installa» la aggiorna e tiene le tue cose.",
            _ if boss::vecchio(d) => "Ora c'è tutta Daybreak: premi «Aggiorna Daybreak». Intanto si gioca senza.",
            _ => "Pronto",
        };
        Self { d: d.into(), disegno, k: 1., grande: false, sopra: None, scelto: None, premuto: None, lavoro: None, stato: stato.into(), fatto: None, nuova: None, voce, note, tasti: !0, segue: false, aiuto: false, liquido: None, riuscito: None, prima: Instant::now(), pacco, serve, domanda: None }
    }
    fn vista(&self) -> Vista {
        let fa = |l| self.lavoro == Some(l);
        Vista {
            grande: self.grande,
            sopra: self.sopra,
            scelto: self.scelto,
            gioca: if fa(Lavoro::Installa) { (Icona::Scarica, "Installo…".into()) } else if fa(Lavoro::Gioca) { (Icona::Ferma, "Annulla".into()) } else if self.serve { (Icona::Scarica, "Installa".into()) } else { (Icona::Gioca, "Gioca".into()) },
            aggiorna: if fa(Lavoro::Aggiorna) { (Icona::Aggiorna, "Un momento…".into()) } else if self.nuova.is_some() { (Icona::Scarica, "Scarica / Installa".into()) } else { (Icona::Aggiorna, "Aggiorna".into()) },
            boss: if fa(Lavoro::Boss) { (Icona::Ferma, "Ferma".into()) } else if !boss::pronto(&self.d) { (Icona::Piu, if boss::vecchio(&self.d) { "Aggiorna Daybreak" } else { "Aggiungi Daybreak" }.into()) } else if acceso(&self.d) { (Icona::Si, "Daybreak: sì".into()) } else { (Icona::Piu, "Daybreak: no".into()) },
            spenti: [!self.libero(Cosa::Gioca), !self.libero(Cosa::Aggiorna), !self.libero(Cosa::Boss)],
            stato: self.stato.clone(),
            fatto: self.fatto,
            versione: format!("Versione {}", novita::QUESTA),
            aiuto: self.aiuto,
            liquido: self.liquido,
            domanda: self.domanda.as_ref().map(|x| x.0.clone()),
        }
    }
    /// Il liquido comincia a muoversi in un pulsante.
    fn versa(&mut self, dove: Cosa, quanto: f32, riuscito: Option<bool>) {
        self.liquido = Some(Liquido { dove, quanto, forte: 1., tempo: 0. });
        (self.riuscito, self.prima) = (riuscito, Instant::now());
        if self.voce.1 != 0 {
            unsafe { SetTimer(Some(HWND(self.voce.1 as _)), ONDE, 33, None) };
        }
    }
    /// Un passo del liquido, lungo `dt` secondi. `false`: non c'e' piu'.
    fn scorri(&mut self, dt: f32) -> bool {
        let Some(x) = &mut self.liquido else { return false };
        x.tempo += dt;
        let (meta, svelto) = match (self.riuscito, self.fatto, x.dove) {
            (Some(si), ..) => (si as u8 as f32, 9.),
            (None, Some(q), _) => (q, 6.),
            // senza una percentuale: la risposta di GitHub arriva in un attimo, la cartella la sceglie chi gioca
            (None, None, Cosa::Aggiorna) => (0.9 * (1. - (-x.tempo / 1.2).exp()), 6.),
            _ => (0.16, 3.),
        };
        x.quanto += (meta - x.quanto) * (1. - (-dt * svelto).exp());
        match self.riuscito {
            Some(true) if x.quanto > 0.985 => {
                x.quanto = 1.;
                x.forte -= dt / 0.5;
            }
            Some(false) if x.quanto < 0.01 => x.forte = 0.,
            _ => {}
        }
        if x.forte <= 0. {
            self.liquido = None;
        }
        self.liquido.is_some()
    }
    /// I pulsanti che adesso si possono raggiungere.
    fn attivi(&self) -> Vec<Cosa> {
        match &self.domanda {
            Some((d, _)) => {
                let n = d.scelte.len() as u8;
                (0..n).map(|i| Cosa::Scelta(i, n)).chain(COI_PASSI.into_iter().filter(|q| *q != Cosa::Capito)).collect()
            }
            None if self.aiuto => COI_PASSI.into(),
            None => TUTTI.into(),
        }
    }
    fn installa(&mut self, subito: bool) {
        let Some(p) = self.pacco else { return };
        self.versa(Cosa::Gioca, 0., None);
        self.lavora(Lavoro::Installa, move |v| {
            if crate::gioco::gia_aperto() {
                return Err("Prima chiudi il gioco, poi premi di nuovo «Installa».".into());
            }
            registro::chiudi();
            let (d, t) = p.installa(v, subito)?;
            v.manda(Nota::Installata(d));
            Ok((t, false))
        });
    }
    /// Apre o chiude i passaggi. Chi usa tastiera o controller ritrova il segno dov'era.
    fn passi(&mut self, si: bool) {
        let col_segno = self.scelto.is_some();
        self.aiuto = si;
        self.sopra = None;
        self.scelto = col_segno.then_some(if si { Cosa::Capito } else { Cosa::Aiuto });
    }
    fn conferma(&mut self) {
        match self.scelto {
            Some(q) => self.premi(q),
            None if self.domanda.is_some() => self.scelto = Some(self.attivi()[0]),
            None if self.aiuto => self.passi(false),
            None => self.scelto = Some(Cosa::Gioca),
        }
    }
    /// Con un lavoro in corso si puo' solo fermare quello.
    fn libero(&self, q: Cosa) -> bool {
        match (self.lavoro, q) {
            // prima la mod, poi boss e armi
            (None, Cosa::Boss) => !self.serve,
            (None, _) | (_, Cosa::Riduci | Cosa::Ingrandisci | Cosa::Chiudi | Cosa::Log | Cosa::Aiuto | Cosa::Capito | Cosa::Scelta(..)) => true,
            (Some(Lavoro::Gioca), Cosa::Gioca) | (Some(Lavoro::Boss), Cosa::Boss) => true,
            _ => false,
        }
    }
    fn misura(&self) -> (i32, i32) {
        let mut q = RECT::default();
        let _ = unsafe { GetWindowRect(HWND(self.voce.1 as _), &mut q) };
        (q.right - q.left, q.bottom - q.top)
    }
    fn sotto(&self, p: LPARAM) -> Option<Cosa> {
        self.attivi().into_iter().find(|q| self.dentro(p, |l, a| posto(*q, l, a)))
    }
    fn dentro(&self, p: LPARAM, dove: impl Fn(f32, f32) -> windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F) -> bool {
        let (l, a) = self.misura();
        let (x, y) = ((p.0 & 0xffff) as i16 as f32 / self.k, (p.0 >> 16 & 0xffff) as i16 as f32 / self.k);
        let r = dove(l as f32 / self.k, a as f32 / self.k);
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }
    fn disegna(&mut self) {
        // ridotta a icona ha un'altra misura, e disegnarla gliela lascerebbe
        if unsafe { IsIconic(HWND(self.voce.1 as _)) }.as_bool() {
            return;
        }
        let (l, a) = self.misura();
        let v = self.vista();
        let _ = tela(l, a, |dc, _| {
            self.disegno.fai(dc, l, a, self.k, &v)?;
            let m = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            unsafe { UpdateLayeredWindow(HWND(self.voce.1 as _), None, None, Some(&SIZE { cx: l, cy: a }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&m), ULW_ALPHA) }
        });
    }
    fn lavora(&mut self, l: Lavoro, f: impl FnOnce(&Voce) -> std::result::Result<(String, bool), String> + Send + 'static) {
        self.lavoro = Some(l);
        self.voce.2.store(false, SeqCst);
        let v = self.voce.clone();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let r = f(&v);
            let chiudi = matches!(&r, Ok((_, true)));
            v.manda(Nota::Fine(l, r.map(|x| x.0), chiudi));
        });
    }
    fn premi(&mut self, q: Cosa) {
        let h = HWND(self.voce.1 as _);
        if !self.libero(q) {
            return;
        }
        match q {
            Cosa::Riduci => { let _ = unsafe { ShowWindow(h, SW_MINIMIZE) }; }
            Cosa::Ingrandisci => {
                self.grande ^= true;
                sistema(h, self.k, self.grande);
            }
            Cosa::Chiudi => { let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) }; }
            Cosa::Log if self.serve => self.stato = "Non c'è ancora niente da mostrare: prima premi «Installa».".into(),
            Cosa::Log => {
                let exe = if self.pacco.is_some() { Ok(self.d.join(PROGRAMMA)) } else { std::env::current_exe() };
                if let Err(e) = exe.map_err(|e| e.to_string()).and_then(|e| registro::apri(&e)) {
                    self.stato = e;
                }
            }
            Cosa::Scelta(i, _) => if let Some((_, da)) = self.domanda.take() {
                self.sopra = None;
                self.scelto = self.scelto.map(|_| Cosa::Gioca);
                let _ = da.send(i as usize);
            },
            Cosa::Aiuto => self.passi(true),
            Cosa::Capito => self.passi(false),
            _ if self.lavoro.is_some() => {
                self.voce.2.store(true, SeqCst);
                self.stato = "Mi fermo…".into();
            }
            Cosa::Gioca if self.serve => self.installa(false),
            Cosa::Gioca => {
                let d = self.d.clone();
                let modo = if acceso(&d) { Modo::Boss } else { Modo::Normale };
                self.lavora(Lavoro::Gioca, move |v| crate::gioca(&d, modo, v).map(|si| if si { ("Buon viaggio!".into(), true) } else { ("Pronto".into(), false) }));
            }
            Cosa::Aggiorna => {
                let (d, da_prendere) = (self.d.clone(), self.nuova.is_some());
                self.versa(q, 0., None);
                self.lavora(Lavoro::Aggiorna, move |v| aggiorna(&d, da_prendere, v));
            }
            Cosa::Boss if !boss::pronto(&self.d) => {
                let d = self.d.clone();
                self.versa(q, 0., None);
                self.lavora(Lavoro::Boss, move |v| aggiungi(&d, v));
            }
            Cosa::Boss => {
                let p = self.d.join(SPENTO);
                let spegni = acceso(&self.d);
                let r = if spegni { fs::write(&p, "Daybreak spenta dal launcher.\n") } else { fs::remove_file(&p) };
                if r.is_ok() {
                    self.versa(q, spegni as u8 as f32, Some(!spegni));
                }
                self.stato = match r {
                    Ok(()) if spegni => "Spenta: si gioca con la mod da sola, e col suo salvataggio.".into(),
                    Ok(()) => "Accesa, con un salvataggio a parte. Nel gruppo la devono avere accesa tutti.".into(),
                    Err(e) => format!("Non riesco a cambiare: {e}"),
                };
            }
        }
    }
    fn sposta(&mut self, avanti: bool) {
        let v = self.attivi();
        let i = self.scelto.and_then(|q| v.iter().position(|x| *x == q));
        self.scelto = Some(v[i.map_or(0, |i| (i + if avanti { 1 } else { v.len() - 1 }) % v.len())]);
    }
    /// Frecce e croce: i pulsanti sono uno sopra, due sotto e i passaggi al centro, poi il log in basso e i comandi della finestra in alto.
    fn vai(&mut self, x: i32, y: i32) {
        use Cosa::*;
        if let Some((d, _)) = &self.domanda {
            let n = d.scelte.len() as u8;
            self.scelto = match (self.scelto, y) {
                (Some(Scelta(i, _)), 0) => Some(Scelta((i as i32 + x).clamp(0, n as i32 - 1) as u8, n)),
                (Some(Scelta(..)), -1) => Some(Chiudi),
                (Some(Riduci | Ingrandisci | Chiudi), 0 | -1) => self.scelto,
                (Some(Scelta(..)), _) => self.scelto,
                _ => Some(Scelta(0, n)),
            };
            if matches!(self.scelto, Some(Scelta(..))) || y != 0 {
                return;
            }
        }
        self.scelto = Some(match (self.scelto, x, y) {
            (None | Some(Riduci | Ingrandisci | Chiudi), _, 1) | (None, ..) if self.aiuto => Capito,
            (Some(Capito), _, -1) => Chiudi,
            (None, ..) => Gioca,
            (Some(Gioca), _, 1) => Aggiorna,
            (Some(Gioca), _, -1) => Chiudi,
            (Some(Aggiorna | Boss), _, 1) => Aiuto,
            (Some(Aiuto), _, 1) => Log,
            (Some(Log), _, -1) => Aiuto,
            (Some(Aiuto), _, -1) => Boss,
            (Some(Aggiorna), 1, _) => Boss,
            (Some(Boss), -1, _) => Aggiorna,
            (Some(Aggiorna | Boss), _, -1) => Gioca,
            (Some(Riduci | Ingrandisci | Chiudi), _, 1) => Gioca,
            (Some(Riduci), 1, _) => Ingrandisci,
            (Some(Ingrandisci), 1, _) => Chiudi,
            (Some(Chiudi), -1, _) => Ingrandisci,
            (Some(Ingrandisci), -1, _) => Riduci,
            (Some(q), ..) => q,
        });
    }
    fn controller(&mut self) -> bool {
        let mut tasti = 0;
        for i in 0..4 {
            let mut s = XINPUT_STATE::default();
            if unsafe { XInputGetState(i, &mut s) } == 0 {
                let (g, leva) = (s.Gamepad, 16000);
                tasti |= g.wButtons.0;
                for (si, t) in [(g.sThumbLY > leva, XINPUT_GAMEPAD_DPAD_UP), (g.sThumbLY < -leva, XINPUT_GAMEPAD_DPAD_DOWN), (g.sThumbLX < -leva, XINPUT_GAMEPAD_DPAD_LEFT), (g.sThumbLX > leva, XINPUT_GAMEPAD_DPAD_RIGHT)] {
                    if si {
                        tasti |= t.0;
                    }
                }
            }
        }
        let (nuovi, davanti) = (tasti & !self.tasti, unsafe { GetForegroundWindow() }.0 as isize == self.voce.1);
        self.tasti = tasti;
        if nuovi == 0 || !davanti {
            return false;
        }
        let c = |t: XINPUT_GAMEPAD_BUTTON_FLAGS| nuovi & t.0 != 0;
        if c(XINPUT_GAMEPAD_A) {
            self.conferma();
        } else if c(XINPUT_GAMEPAD_B) {
            if self.aiuto && self.domanda.is_none() {
                self.passi(false);
            }
        } else {
            self.vai(c(XINPUT_GAMEPAD_DPAD_RIGHT) as i32 - c(XINPUT_GAMEPAD_DPAD_LEFT) as i32, c(XINPUT_GAMEPAD_DPAD_DOWN) as i32 - c(XINPUT_GAMEPAD_DPAD_UP) as i32);
        }
        true
    }
    /// `true`: si chiude.
    fn leggi(&mut self) -> bool {
        let mut chiudi = false;
        while let Ok(n) = self.note.try_recv() {
            match n {
                Nota::Stato(t) if !self.voce.fermo() => self.stato = t,
                Nota::Stato(_) => {}
                Nota::Fatto(q) => self.fatto = Some(q),
                Nota::Nuova(v) => {
                    if self.lavoro.is_none() {
                        self.stato = format!("C'è la versione {v}: premi «Scarica / Installa».");
                    }
                    self.nuova = Some(v);
                }
                Nota::Installata(d) => (self.d, self.serve) = (d, false),
                // ci si sta chiudendo: senza risposta il lavoro si ferma
                Nota::Domanda(..) if self.voce.fermo() => {}
                Nota::Domanda(d, da) => {
                    (self.aiuto, self.sopra) = (false, None);
                    self.scelto = self.scelto.map(|_| Cosa::Scelta(0, d.scelte.len() as u8));
                    self.domanda = Some((d, da));
                }
                Nota::Fine(l, r, via) => {
                    self.lavoro = None;
                    self.fatto = None;
                    self.riuscito = Some(if l == Lavoro::Boss { boss::pronto(&self.d) } else { r.is_ok() });
                    self.stato = r.unwrap_or_else(|e| e.split_whitespace().collect::<Vec<_>>().join(" "));
                    if l == Lavoro::Boss && boss::pronto(&self.d) {
                        let _ = fs::remove_file(self.d.join(SPENTO));
                    }
                    chiudi |= via;
                }
            }
        }
        chiudi
    }
}

fn aggiorna(d: &Path, prendi: bool, v: &Voce) -> std::result::Result<(String, bool), String> {
    if !prendi {
        v.stato("Verifica della release…");
        return match novita::piu_nuova() {
            Err(()) => Err("Impossibile leggere la release. Riprova.".into()),
            Ok(None) => Ok(("Hai già l'ultima versione.".into(), false)),
            Ok(Some(n)) => {
                v.manda(Nota::Nuova(n.clone()));
                Ok((format!("C'è la versione {n}: premi «Scarica / Installa»."), false))
            }
        };
    }
    if crate::gioco::gia_aperto() {
        return Err("Prima chiudi il gioco.".into());
    }
    v.stato("Scarico la versione nuova…");
    v.manda(Nota::Fatto(0.));
    let exe = novita::prendi(&mut v.percento("Scarico la versione nuova…"))?;
    registro::chiudi();
    std::process::Command::new(&exe).arg(d).arg(novita::FATTO).spawn().map_err(|e| format!("La versione nuova non parte: {e}"))?;
    Ok(("Continua la versione nuova.".into(), true))
}

fn aggiungi(d: &Path, v: &Voce) -> std::result::Result<(String, bool), String> {
    let gioco = crate::gioco::trova(d).ok_or("Prima premi «Gioca» e indicami dov'è il gioco.")?;
    let da = match boss::vicine(d) {
        Some(x) => x,
        None => {
            v.stato(&format!("Indicami la cartella di Daybreak {}.", boss::VERSIONE_DAYBREAK));
            let Some(p) = scegli(v.1, &format!("Dov'è la cartella di Daybreak {}?", boss::VERSIONE_DAYBREAK), None) else { return Ok(("Pronto".into(), false)) };
            boss::daybreak(&p).ok_or(format!("Lì non c'è Daybreak. Serve la {}: la si legge solo adesso, poi si può cancellare.", boss::VERSIONE_DAYBREAK))?
        }
    };
    let mut percento = v.percento("Preparo Daybreak…");
    boss::prepara(d, &gioco, &da, &mut |q, _| {
        percento(q);
        !v.fermo()
    })?;
    Ok(("Daybreak è pronta. La copia che hai scaricato non serve più: puoi anche cancellarla.".into(), false))
}
/// La finestra di Windows per scegliere una cartella, o un file dei tipi dati.
fn scegli(h: isize, titolo: &str, tipi: Option<&str>) -> Option<PathBuf> {
    unsafe {
        let f: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        f.SetOptions(f.GetOptions().ok()? | FOS_FORCEFILESYSTEM | if tipi.is_none() { FOS_PICKFOLDERS } else { FOS_FILEMUSTEXIST }).ok()?;
        f.SetTitle(&HSTRING::from(titolo)).ok()?;
        if let Some(t) = tipi.map(HSTRING::from) {
            f.SetFileTypes(&[Common::COMDLG_FILTERSPEC { pszName: PCWSTR(t.as_ptr()), pszSpec: PCWSTR(t.as_ptr()) }]).ok()?;
        }
        f.Show(Some(HWND(h as _))).ok()?;
        let p = f.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let r = PathBuf::from(p.to_string().ok()?);
        CoTaskMemFree(Some(p.0 as _));
        Some(r)
    }
}

/// Una tela in memoria con la trasparenza.
fn tela(l: i32, a: i32, f: impl FnOnce(HDC, *mut u8) -> Result<()>) -> Result<()> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -a, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut p = std::ptr::null_mut();
        let r = CreateDIBSection(Some(dc), &i, DIB_RGB_COLORS, &mut p, None, 0).and_then(|b| {
            let prima = SelectObject(dc, b.into());
            let r = f(dc, p as *mut u8);
            SelectObject(dc, prima);
            let _ = DeleteObject(b.into());
            r
        });
        let _ = DeleteDC(dc);
        r
    }
}

/// Al centro dello schermo dove si trova, o grande quanto lui. Negli schermi bassi si rimpicciolisce tutto.
fn sistema(h: HWND, k: f32, grande: bool) {
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut m);
        let q = m.rcWork;
        let (x, y, l, a) = if grande { (q.left, q.top, q.right - q.left, q.bottom - q.top) } else {
            let (l, a) = ((LARGA * k) as i32, (ALTA * k) as i32);
            ((q.left + q.right - l) / 2, (q.top + q.bottom - a) / 2, l, a)
        };
        let _ = SetWindowPos(h, None, x, y, l, a, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}
fn misura(h: HWND) -> f32 {
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut m);
        let q = m.rcWork;
        (GetDpiForWindow(h) as f32 / 96.).min((q.bottom - q.top) as f32 * 0.96 / ALTA).min((q.right - q.left) as f32 * 0.96 / LARGA)
    }
}

unsafe extern "system" fn riceve(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let rifai = || { con(|t| t.disegna()); LRESULT(0) };
    match m {
        WM_MOUSEMOVE => {
            let cambia = con(|t| {
                if !std::mem::replace(&mut t.segue, true) {
                    let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
                }
                let q = t.sotto(l);
                let c = q != t.sopra;
                (t.sopra, t.scelto) = (q, if c { None } else { t.scelto });
                c
            });
            if cambia == Some(true) { rifai() } else { LRESULT(0) }
        }
        WM_MOUSELEAVE => {
            con(|t| (t.segue, t.sopra) = (false, None));
            rifai()
        }
        WM_LBUTTONDOWN => {
            let q = con(|t| { t.premuto = t.sotto(l); (t.premuto, t.k, t.grande) });
            // la testata sposta la finestra
            if let Some((None, k, false)) = q {
                if ((l.0 >> 16 & 0xffff) as i16 as f32) < 76. * k {
                    let _ = ReleaseCapture();
                    SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), None);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            con(|t| match (t.premuto.take(), t.sotto(l)) {
                (Some(a), Some(b)) if a == b => t.premi(a),
                // un clic fuori dal riquadro lo chiude
                (None, None) if t.aiuto && t.domanda.is_none() && !t.dentro(l, foglio) => t.passi(false),
                _ => {}
            });
            rifai()
        }
        WM_MOUSEWHEEL => {
            con(|t| t.sposta(((w.0 >> 16) as i16) < 0));
            rifai()
        }
        WM_KEYDOWN => {
            let giu = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) < 0;
            con(|t| match VIRTUAL_KEY(w.0 as u16) {
                VK_TAB => t.sposta(!giu(VK_SHIFT)),
                VK_LEFT => t.vai(-1, 0),
                VK_RIGHT => t.vai(1, 0),
                VK_UP => t.vai(0, -1),
                VK_DOWN => t.vai(0, 1),
                // tenuto premuto non deve premere due volte
                VK_RETURN | VK_SPACE if l.0 >> 30 & 1 == 0 => t.conferma(),
                VK_ESCAPE if t.aiuto && t.domanda.is_none() => t.passi(false),
                _ => {}
            });
            rifai()
        }
        WM_TIMER if w.0 == ONDE => {
            let si = con(|t| {
                let dt = std::mem::replace(&mut t.prima, Instant::now()).elapsed().as_secs_f32().min(0.1);
                t.scorri(dt)
            });
            if si == Some(false) {
                let _ = KillTimer(Some(h), ONDE);
            }
            rifai()
        }
        WM_TIMER => if con(|t| t.controller()) == Some(true) { rifai() } else { LRESULT(0) },
        SVEGLIA => {
            if con(|t| t.leggi()) == Some(true) {
                let _ = DestroyWindow(h);
                return LRESULT(0);
            }
            rifai()
        }
        WM_DPICHANGED => {
            let k = misura(h);
            con(|t| t.k = k);
            sistema(h, k, con(|t| t.grande).unwrap_or(false));
            rifai()
        }
        WM_SIZE | WM_DISPLAYCHANGE => { let r = DefWindowProcW(h, m, w, l); rifai(); r }
        WM_CLOSE => {
            // a meta' di una preparazione ci si ferma e si puliscono i file, poi si esce
            let aspetta = con(|t| { let b = matches!(t.lavoro, Some(Lavoro::Boss | Lavoro::Installa)); if b { t.voce.2.store(true, SeqCst); t.domanda = None } b });
            if aspetta == Some(true) {
                let _ = ShowWindow(h, SW_HIDE);
                while con(|t| { t.leggi(); t.lavoro.is_some() }) == Some(true) {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

/// `pacco`: la mod da installare, se questo e' l'exe che si scarica. `subito`: la si installa senza aspettare.
pub fn apri(d: &Path, pacco: Option<&'static dyn Pacchetto>, subito: bool) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let titolo = HSTRING::from(format!("Colourful Ascension {}", novita::QUESTA));
        // gia' aperto: si porta avanti quello. Ma a uno di un'altra versione chi installa prende il posto
        for _ in 0..50 {
            let Ok(h) = FindWindowW(w!("ColourfulAscensionLauncher"), PCWSTR::null()) else { break };
            let mut t = [0; 64];
            let n = GetWindowTextW(h, &mut t) as usize;
            if !subito && (pacco.is_none() || t[..n] == *titolo) {
                let _ = ShowWindow(h, SW_RESTORE);
                let _ = SetForegroundWindow(h);
                return Ok(());
            }
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let disegno = Disegno::nuovo()?;
        let io: HINSTANCE = GetModuleHandleW(None)?.into();
        let icona = LoadIconW(Some(io), PCWSTR(1 as _)).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(riceve), hInstance: io, lpszClassName: w!("ColourfulAscensionLauncher"), hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icona, ..Default::default() });
        let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, w!("ColourfulAscensionLauncher"), &titolo, WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU, 0, 0, 10, 10, None, None, Some(io), None)?;
        let (k, (da, note)) = (misura(h), channel());
        let voce = Voce(da, h.0 as isize, Arc::default());
        let v = voce.clone();
        sistema(h, k, false);
        T.with(|t| *t.borrow_mut() = Some(Tutto { k, ..Tutto::nuovo(d, disegno, voce, note, pacco) }));
        con(|t| {
            if subito {
                t.installa(true);
            }
            t.disegna()
        });
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        SetTimer(Some(h), OROLOGIO, 50, None);
        std::thread::spawn(move || {
            if pacco.is_some() { novita::pulisci() } else { novita::pulisci_scaricato() }
            if let Ok(Some(n)) = novita::piu_nuova() {
                v.manda(Nota::Nuova(n));
            }
        });
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
        // le cose di Direct2D si lasciano qui, non mentre il programma si sta gia' chiudendo
        drop(T.take());
        Ok(())
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    /// CA_FOTO: cartella dove lasciare le immagini della finestra, per guardarle. Non apre niente.
    #[test]
    #[ignore]
    fn foto() {
        let d = PathBuf::from(std::env::var("CA_FOTO").unwrap());
        let mut q = Disegno::nuovo().unwrap();
        let v = |b: (Icona, &str), stato: &str, fatto| Vista { grande: false, sopra: None, scelto: None, aggiorna: (Icona::Aggiorna, "Aggiorna".into()), boss: (b.0, b.1.into()), gioca: (Icona::Gioca, "Gioca".into()), spenti: [fatto != None, fatto != None, false], stato: stato.into(), fatto, versione: format!("Versione {}", novita::QUESTA), aiuto: false, liquido: None, domanda: None };
        let mut grande = v((Icona::Si, "Daybreak: sì"), "Questa copia di Daybreak e' diversa da quella che serve: 2.1.9 Hotfix-1. Il primo file diverso e' material/allmaterial.matbinbnd.dcx. Riprova con un'altra cartella, o scaricala di nuovo dal sito di chi la fa.", None);
        (grande.grande, grande.scelto, grande.sopra, grande.aggiorna) = (true, Some(Cosa::Boss), Some(Cosa::Gioca), (Icona::Scarica, "Scarica / Installa".into()));
        let mut passi = v((Icona::Piu, "Aggiungi Daybreak"), "Pronto", None);
        (passi.aiuto, passi.scelto) = (true, Some(Cosa::Capito));
        let versa = |dove, quanto, tempo| Some(Liquido { dove, quanto, forte: 1., tempo });
        let mut meta = v((Icona::Ferma, "Ferma"), "Preparo Daybreak… 42%", Some(0.42));
        meta.liquido = versa(Cosa::Boss, 0.42, 3.);
        let mut quasi = v((Icona::Piu, "Aggiungi Daybreak"), "Scarico la versione nuova… 80%", Some(0.8));
        (quasi.liquido, quasi.aggiorna.1, quasi.spenti) = (versa(Cosa::Aggiorna, 0.8, 5.), "Un momento…".into(), [true; 3]);
        // l'exe che si scarica: da installare, a meta', e con una domanda
        let installa = |t: &str, stato: &str, fatto| { let mut x = v((Icona::Piu, "Aggiungi Daybreak"), stato, fatto); (x.gioca, x.spenti) = ((Icona::Scarica, t.into()), [fatto != None, fatto != None, true]); x };
        let mut meta_mod = installa("Installo…", "Installo… 62%", Some(0.62));
        meta_mod.liquido = versa(Cosa::Gioca, 0.62, 4.);
        let mut chiede = installa("Installo…", "Ci sono delle domande.", None);
        (chiede.liquido, chiede.scelto, chiede.spenti) = (versa(Cosa::Gioca, 0.16, 2.), Some(Cosa::Scelta(0, 3)), [true; 3]);
        chiede.domanda = Some(Arc::new(Domanda { titolo: "Vuoi giocare con gli altri?", testo: "Testo di prova su più righe: serve il file di un altro autore, che non è nella mod. Scaricalo dalla sua pagina e poi sceglilo qui: va bene anche lo zip così com'è.\n\nSenza si gioca da soli, e si può aggiungere dopo.", scelte: vec![(Icona::Piu, "Scegli il file"), (Icona::Scarica, "Apri la pagina"), (Icona::Gioca, "Gioco da solo")] }));
        for (n, l, a, k, v) in [("6", 1080, 760, 1., installa("Installa", "Premi «Installa»: fa tutto da solo.", None)), ("7", 1080, 760, 1., meta_mod), ("8", 1080, 760, 1., chiede), ("5", 1080, 760, 1., quasi), ("1", 1080, 760, 1., v((Icona::Piu, "Aggiungi Daybreak"), "Pronto", None)), ("2", 1620, 1140, 1.5, meta), ("3", 2560, 1392, 1., grande), ("4", 1080, 760, 1., passi)] {
            tela(l, a, |dc, p| {
                q.fai(dc, l, a, k, &v)?;
                let da = Instant::now();
                for _ in 0..20 {
                    q.fai(dc, l, a, k, &v)?;
                }
                println!("{n}: {:.1} ms a disegno", da.elapsed().as_secs_f32() * 50.);
                let b = unsafe { std::slice::from_raw_parts(p, (l * a * 4) as usize) };
                fs::write(d.join(format!("{n}_{l}x{a}.bgra")), b).unwrap();
                // gli angoli sono trasparenti, tranne a tutto schermo
                assert_eq!(b[3] == 0, !v.grande);
                Ok(())
            }).unwrap();
        }
    }
    #[test]
    fn si_arriva_dappertutto() {
        let (da, note) = channel();
        let mut t = Tutto::nuovo("manca".as_ref(), Disegno::nuovo().unwrap(), Voce(da, 0, Arc::default()), note, None);
        for q in TUTTI {
            t.sposta(true);
            assert_eq!(t.scelto, Some(q));
        }
        let mut visti = vec![];
        for (x, y) in [(0, 1), (1, 0), (-1, 0), (0, -1), (0, -1), (-1, 0), (-1, 0), (1, 0), (0, 1)] {
            t.vai(x, y);
            visti.push(t.scelto.unwrap());
        }
        use Cosa::*;
        assert_eq!(visti, [Gioca, Gioca, Gioca, Chiudi, Chiudi, Ingrandisci, Riduci, Ingrandisci, Gioca]);
        t.vai(0, 1);
        t.vai(1, 0);
        assert_eq!(t.scelto, Some(Boss));
        for (y, q) in [(1, Aiuto), (1, Log), (-1, Aiuto)] {
            t.vai(0, y);
            assert_eq!(t.scelto, Some(q));
        }
        // i passaggi: si aprono, si resta dentro, si chiudono e il segno torna sul loro pulsante
        t.conferma();
        assert!(t.aiuto && t.scelto == Some(Capito));
        for q in [Riduci, Ingrandisci, Chiudi, Capito] {
            t.sposta(true);
            assert_eq!(t.scelto, Some(q));
        }
        for (x, y, q) in [(1, 0, Capito), (0, 1, Capito), (0, -1, Chiudi), (-1, 0, Ingrandisci), (0, 1, Capito)] {
            t.vai(x, y);
            assert_eq!(t.scelto, Some(q));
        }
        t.conferma();
        assert!(!t.aiuto && t.scelto == Some(Aiuto));
        // col mouse non c'e' nessun segno: invio li chiude lo stesso
        t.scelto = None;
        t.premi(Aiuto);
        assert!(t.aiuto && t.scelto.is_none());
        t.conferma();
        assert!(!t.aiuto && t.scelto.is_none());
        t.scelto = Some(Aiuto);
        t.vai(0, -1);
        assert_eq!(t.scelto, Some(Boss));
        // mentre si prepara si puo' solo fermare
        t.lavoro = Some(Lavoro::Boss);
        assert!(!t.libero(Gioca) && !t.libero(Aggiorna) && t.libero(Boss) && t.libero(Chiudi));
        t.premi(Gioca);
        assert!(!t.voce.fermo());
        t.premi(Boss);
        assert!(t.voce.fermo());
        t.voce.0.send(Nota::Fine(Lavoro::Boss, Err("a\nb".into()), false)).unwrap();
        // il liquido segue la percentuale vera; se il lavoro non riesce si svuota
        t.versa(Boss, 0., None);
        t.fatto = Some(0.5);
        for _ in 0..60 {
            assert!(t.scorri(0.033));
        }
        assert!((t.liquido.unwrap().quanto - 0.5).abs() < 0.01);
        assert!(!t.leggi() && t.lavoro.is_none() && t.stato == "a b");
        let passi = |t: &mut Tutto| (0..200).take_while(|_| t.scorri(0.033)).count();
        assert!(passi(&mut t) < 30 && t.liquido.is_none());
        // se riesce arriva all'orlo e svanisce
        t.versa(Aggiorna, 0., None);
        assert_eq!(passi(&mut t), 200);
        assert!(t.liquido.unwrap().quanto < 0.9);
        t.riuscito = Some(true);
        let n = passi(&mut t);
        assert!((15..40).contains(&n) && t.liquido.is_none(), "{n}");
    }
    struct Finto(PathBuf);
    impl Pacchetto for Finto {
        fn cartella(&self) -> PathBuf {
            self.0.clone()
        }
        fn pronta(&self, _: &Path) -> bool {
            false
        }
        fn installa(&self, v: &Voce, _: bool) -> std::result::Result<(PathBuf, String), String> {
            let r = v.chiedi(Domanda { titolo: "?", testo: "", scelte: vec![(Icona::Si, "a"), (Icona::Si, "b"), (Icona::Si, "c")] });
            if v.fermo() {
                return Err("fermato".into());
            }
            v.percento("Installo…")(0.5);
            Ok((self.0.join("qui"), format!("{r:?}")))
        }
    }
    fn aspetta(t: &mut Tutto, f: impl Fn(&Tutto) -> bool) {
        for _ in 0..200 {
            assert!(!t.leggi());
            if f(t) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("non arriva: {}", t.stato);
    }
    #[test]
    fn installa_dalla_finestra() {
        use Cosa::*;
        if crate::gioco::gia_aperto() {
            return println!("il gioco e' aperto: qui non si puo' provare");
        }
        let p: &'static Finto = Box::leak(Box::new(Finto("manca".into())));
        let nuovo = || { let (da, note) = channel(); Tutto::nuovo("manca".as_ref(), Disegno::nuovo().unwrap(), Voce(da, 0, Arc::default()), note, Some(p)) };
        let mut t = nuovo();
        // prima c'e' solo da installare
        assert!(t.vista().gioca.1 == "Installa" && !t.libero(Boss) && t.libero(Aggiorna));
        t.premi(Log);
        assert!(t.stato.contains("prima premi") && t.lavoro.is_none());
        t.scelto = Some(Gioca);
        t.conferma();
        assert!(t.vista().gioca.1 == "Installo…" && !t.libero(Gioca) && !t.libero(Aggiorna));
        // la domanda passa davanti ai passaggi, e si raggiunge tutta
        t.premi(Aiuto);
        aspetta(&mut t, |t| t.domanda.is_some());
        assert!(!t.aiuto && t.scelto == Some(Scelta(0, 3)));
        for q in [Scelta(1, 3), Scelta(2, 3), Riduci, Ingrandisci, Chiudi, Scelta(0, 3)] {
            t.sposta(true);
            assert_eq!(t.scelto, Some(q));
        }
        for (x, y, q) in [(-1, 0, Scelta(0, 3)), (0, -1, Chiudi), (-1, 0, Ingrandisci), (0, 1, Scelta(0, 3)), (1, 0, Scelta(1, 3)), (0, 1, Scelta(1, 3)), (1, 0, Scelta(2, 3)), (1, 0, Scelta(2, 3)), (-1, 0, Scelta(1, 3))] {
            t.vai(x, y);
            assert_eq!(t.scelto, Some(q));
        }
        t.conferma();
        assert!(t.domanda.is_none() && t.scelto == Some(Gioca));
        aspetta(&mut t, |t| t.lavoro.is_none());
        // finito: lo stesso pulsante fa giocare, dalla cartella giusta
        assert!(t.stato == "Some(1)" && t.d == Path::new("manca/qui") && t.vista().gioca.1 == "Gioca" && t.libero(Boss));
        // chiudere a meta' di una domanda non lascia niente appeso
        let mut t = nuovo();
        t.installa(false);
        aspetta(&mut t, |t| t.domanda.is_some());
        t.voce.2.store(true, SeqCst);
        t.domanda = None;
        aspetta(&mut t, |t| t.lavoro.is_none());
        assert!(t.stato == "fermato" && t.serve);
        // senza finestra si va avanti da soli
        assert_eq!(p.installa(&Voce::muta(), false).unwrap().1, "None");
    }
}
