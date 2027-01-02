//! Schermata del titolo: muro inciso e runa, con la luce che ci scorre come in una vena; ogni tasto manda un'onda veloce. Gli strati stanno in 05_001_Title_Logo.gfx, le immagini
//! in intro.bin (fatto dalla pagina "Prova intro.html"): qui si mettono nel foglio del gioco e si muovono a ogni fotogramma.
//! Se manca qualcosa resta il titolo del gioco, col suo logo e il suo filmato.
use crate::{comando::Comando, gioco::*, mouse, parti, scena::Pezzo, scrivi, tinta};
use std::sync::{
    atomic::{AtomicU32, AtomicU64, Ordering::SeqCst},
    Mutex, OnceLock,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

/// TitleTopDialog: il posto nella sua tabella della funzione di ogni fotogramma, e la funzione.
const POSTO: usize = 0x2c6c2e0 + 0x10;
const AGGIORNA: usize = 0xaa98d0;
/// Nella finestra: si e' premuto un tasto (0xab01d1), e la schermata del logo (0xe58, con la radice a 0x78).
const PREMUTO: usize = 0xdf0;
const LOGO: usize = 0xe58 + 0x78;
/// La schermata dei testi (05_000_Title), clip "Top".
const TESTI: usize = 0xdf8;
/// Il foglio del gioco dove sta solo il suo logo, in alta e bassa risoluzione.
const FOGLIO: &str = "SB_Provisional_0";
/// Tinta che spegne il muro nella parte grigia (`murog` in strumenti/crea_intro.py). Non e' un blu dei menu: il colore
/// dell'interfaccia non la deve cambiare, se no il muro esce colorato attorno alla scritta. Nessun menu del gioco la usa.
pub const MURO_GRIGIO: [f32; 3] = [172.0 / 256.0, 194.0 / 256.0, 246.0 / 256.0];
const MISURE: [[u32; 2]; 2] = [[4096, 1024], [2048, 512]];
/// intro.bin: i numeri in testo, i due fogli in BC7, poi le vene in testo, un punto per riga: x, y, strada dall'inizio, forza.
const TESTA: usize = 1024;
const LARGO: f32 = 1920.0;
const ALTO: f32 = 1080.0;
const BRACI: usize = 64;
const SASSI: usize = 24;
/// I punti delle vene che la schermata puo' tenere.
const GRANI: usize = 520;
/// Un po' piu' grande dello schermo: con la scossa non si vedono i bordi.
const OLTRE: f32 = 1.02;

/// Le scelte fatte nella pagina.
#[derive(Clone, Debug, PartialEq)]
struct Scelte {
    runa_y: f32,
    runa_k: f32,
    /// Altezza del centro e grandezza di: lettere scavate, le stesse intere e grigie, NIGHTREIGN.
    inciso: [f32; 2],
    grigio: [f32; 2],
    scritta: [f32; 2],
    /// Quanto NIGHTREIGN e' spostata di lato, per avere lo stelo della runa fra T e R.
    scritta_x: f32,
    riposo: f32,
    respiro: f32,
    ritmo: f32,
    vum: f32,
    durata: f32,
    nebbia: f32,
    scintille: f32,
    scossa: f32,
    gia_li: bool,
}
impl Scelte {
    fn da(t: &str) -> Option<Self> {
        let n = |nome: &str| t.lines().find_map(|r| r.trim().strip_prefix(nome)?.strip_prefix(' ')?.parse::<f32>().ok()).filter(|v| v.is_finite());
        Some(Scelte {
            runa_y: n("runa_y")?,
            runa_k: n("runa_k")?,
            inciso: [n("inciso_y")?, n("inciso_k")?],
            grigio: [n("grigio_y")?, n("grigio_k")?],
            scritta: [n("scritta_y")?, n("scritta_k")?],
            scritta_x: n("scritta_x")?,
            riposo: n("riposo")?,
            respiro: n("respiro")?,
            ritmo: n("ritmo")?.max(0.2),
            vum: n("vum")?,
            durata: n("durata")?.max(0.1),
            nebbia: n("nebbia")?,
            scintille: n("scintille")?,
            scossa: n("scossa")?,
            gia_li: n("gia_li")? != 0.0,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Strato {
    nome: String,
    x: f32,
    y: f32,
    sx: f32,
    sy: f32,
    alfa: f32,
}
#[derive(Clone, Copy, Default)]
struct Brace {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    r: f32,
    eta: f32,
    vita: f32,
    fase: f32,
    scoppio: bool,
}
struct Titolo {
    s: Scelte,
    vene: Vec<[f32; 4]>,
    ora: f32,
    /// Quando si e' premuto il primo tasto, e quando l'ultimo.
    avvio: Option<f32>,
    colpo: f32,
    forza: f32,
    braci: [Brace; BRACI],
    sassi: [Brace; SASSI],
    seme: u32,
}
/// Da 0 a 1 fra `a` e `b`, piano all'inizio e alla fine.
fn sale(a: f32, b: f32, v: f32) -> f32 {
    let k = ((v - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}
/// L'onda a distanza `x` dietro al suo fronte: sale di colpo e si spegne in una coda.
fn onda(x: f32, coda: f32) -> f32 {
    if x < 0.0 {
        (1.0 + x / 35.0).max(0.0)
    } else {
        (-x / coda).exp()
    }
}
impl Titolo {
    fn nuovo(s: Scelte, vene: Vec<[f32; 4]>) -> Self {
        let mut t = Titolo { s, vene, ora: 0.0, avvio: None, colpo: -99.0, forza: 0.0, braci: [Brace::default(); BRACI], sassi: [Brace::default(); SASSI], seme: 0x9e37_79b9 };
        for i in 0..t.ferme() {
            t.braci[i] = t.brace();
            t.braci[i].eta = t.caso() * t.braci[i].vita;
        }
        t
    }
    fn caso(&mut self) -> f32 {
        self.seme ^= self.seme << 13;
        self.seme ^= self.seme >> 17;
        self.seme ^= self.seme << 5;
        (self.seme >> 8) as f32 / (1u32 << 24) as f32
    }
    /// Le braci che salgono sempre; le altre servono agli scoppi.
    fn ferme(&self) -> usize {
        (self.s.scintille.max(0.0) as usize).min(BRACI - 24)
    }
    fn brace(&mut self) -> Brace {
        Brace { x: self.caso() * LARGO, y: ALTO * (0.45 + self.caso() * 0.6), vx: (self.caso() - 0.5) * 30.0, vy: -25.0 - self.caso() * 55.0, r: 4.0 + self.caso() * 9.0, eta: 0.0, vita: 3.0 + self.caso() * 5.0, fase: self.caso() * 9.0, scoppio: false }
    }
    fn scoppia(&mut self, forza: f32) {
        self.colpo = self.ora;
        self.forza = forza;
        for i in self.ferme()..BRACI {
            let (a, v) = (self.caso() * std::f32::consts::TAU, 120.0 + self.caso() * 420.0);
            let b = self.brace();
            self.braci[i] = Brace { x: LARGO / 2.0 + a.cos() * 40.0, y: self.s.runa_y + a.sin() * 120.0, vx: a.cos() * v, vy: a.sin() * v - 40.0, vita: 0.7 + self.caso() * 1.4, scoppio: true, ..b };
        }
    }
    /// `menu`: si e' gia' premuto il primo tasto; `tasto`: se n'e' premuto uno adesso.
    fn passa(&mut self, dt: f32, menu: bool, tasto: bool) {
        let dt = dt.clamp(0.0, 0.05);
        self.ora += dt;
        match (menu, self.avvio) {
            (true, None) => {
                self.avvio = Some(self.ora);
                self.scoppia(1.5);
                for i in 0..SASSI {
                    self.sassi[i] = Brace { x: LARGO / 2.0 + (self.caso() - 0.5) * 760.0, y: self.s.grigio[0] + 70.0 - 140.0 * self.caso(), vx: (self.caso() - 0.5) * 90.0, vy: -90.0 * self.caso(), r: 1.5 + self.caso() * 4.5, vita: 3.0, ..Default::default() };
                }
            }
            // il tasto che apre il menu ha gia' fatto il suo
            (true, Some(da)) if tasto && self.ora - da > 0.15 => self.scoppia(1.0),
            _ => {}
        }
        let (ferme, ora) = (self.ferme(), self.ora);
        for i in 0..BRACI {
            let b = &mut self.braci[i];
            b.eta += dt;
            if b.scoppio {
                let f = 1.0 - 1.9 * dt;
                (b.vx, b.vy) = (b.vx * f, b.vy * f + 70.0 * dt);
            }
            b.x += (b.vx + (ora * 1.7 + b.fase).sin() * 16.0) * dt;
            b.y += b.vy * dt;
            if i < ferme && b.eta > b.vita {
                self.braci[i] = self.brace();
            }
        }
        for p in &mut self.sassi {
            p.eta += dt;
            p.vy += 900.0 * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
    }
    /// Da 0 a 1 quando la runa si accende, e la forza dell'ultimo tasto.
    fn luce(&self) -> (f32, f32) {
        let s = &self.s;
        let Some(da) = self.avvio else { return (0.0, 0.0) };
        let d = self.ora - self.colpo;
        let colpo = if d < 0.08 { d / 0.08 } else { (-(d - 0.08) * 3.6 / s.durata).exp() } * self.forza * s.vum;
        (sale(0.0, 0.5, self.ora - da), colpo)
    }
    /// Quanto e' accesa la vena a distanza `d`: a riposo passa un doppio battito, a ogni tasto un'onda veloce.
    fn vena(&self, d: f32) -> f32 {
        let s = &self.s;
        let b = self.ora % s.ritmo;
        let battito = onda(b * 560.0 - d, 130.0).max(0.7 * onda((b - 0.34) * 560.0 - d, 130.0));
        let dv = self.ora - self.colpo;
        let tasto = onda(dv * 1700.0 - d, 420.0 * s.durata) * (-dv * 1.6 / s.durata).exp() * self.forza * s.vum;
        self.luce().0 * (s.riposo * 0.4 + (s.riposo + s.respiro) * 1.3 * battito) + tasto
    }
    fn strati(&self) -> Vec<Strato> {
        let (s, ora) = (&self.s, self.ora);
        let (acceso, colpo) = self.luce();
        let da = self.avvio.map_or(-1.0, |a| ora - a);
        // trema solo quando la runa colpisce il muro
        let forte = if (0.0..1.0).contains(&da) { s.scossa * colpo * 11.0 } else { 0.0 };
        let (tx, ty) = ((ora * 71.0).sin() * forte, (ora * 57.0).cos() * forte);
        let mut v = vec![];
        let mut metti = |nome: String, x: f32, y: f32, sx: f32, sy: f32, alfa: f32| {
            let su = |c: f32, mezzo: f32, t: f32| mezzo + (c - mezzo) * OLTRE + t;
            v.push(Strato { nome, x: su(x, LARGO / 2.0, tx), y: su(y, ALTO / 2.0, ty), sx: sx * OLTRE, sy: sy * OLTRE, alfa: alfa.clamp(0.0, 1.0) });
        };
        let (cx, cy) = (LARGO / 2.0, ALTO / 2.0);
        // sotto i colori, sopra lo stesso muro in grigio che svanisce
        let grigio = if da < 0.0 { 1.0 } else { 1.0 - sale(0.0, 1.1, da) };
        for (coda, a) in [("", 1.0), ("G", grigio)] {
            metti(format!("Muro{coda}"), cx, cy, LARGO / 1344.0, ALTO / 756.0, a);
            let [y, k] = if coda.is_empty() { s.inciso } else { s.grigio };
            metti(format!("Inciso{coda}"), cx, y, k, k, a);
            metti(format!("Scritta{coda}"), cx + s.scritta_x, s.scritta[0], s.scritta[1], s.scritta[1], a);
        }
        metti("Grana".into(), cx, cy, 1.0, 1.0, 1.0);
        // due banchi di nebbia che scorrono: dietro e davanti
        for (banco, quanta, passo, alto, k) in [("NebA", 0.55, 9.0, 560.0, 1.9f32), ("NebB", 1.0, 22.0, 690.0, 1.5)] {
            let (w, h) = (1280.0 * k, 512.0 * k);
            for i in 0..3 {
                metti(format!("{banco}{i}"), -30.0 - (ora * passo) % w + w * (i as f32 + 0.5), alto + (ora * 0.21 + k).sin() * 16.0 + h / 2.0, w / 212.0, h / 108.0, s.nebbia * quanta * 0.75);
            }
        }
        metti("Alone".into(), cx, cy, LARGO / 212.0, ALTO / 120.0, (acceso * 0.22 + colpo * 0.4) * 0.6);
        let (k, a) = match da {
            d if d < 0.0 => (1.0, if s.gia_li { 0.16 } else { 0.0 }),
            d if s.gia_li || d > 0.16 => (1.0, 1.0),
            d => (2.3 - 1.3 * sale(0.0, 0.16, d), sale(0.0, 0.16, d)),
        };
        metti("Runa".into(), cx, s.runa_y, s.runa_k * k, s.runa_k * k, a);
        metti("RunaL".into(), cx, s.runa_y, s.runa_k * k, s.runa_k * k, a * (acceso * 0.06 + colpo * 0.22));
        for (i, [x, y, d, f]) in self.vene.iter().enumerate() {
            metti(format!("V{i}"), *x, *y, 1.44, 1.44, if da > 0.14 { self.vena(*d) * f } else { 0.0 });
        }
        let d = ((ora - self.colpo) / 1.1).clamp(0.0, 1.0);
        let r = 120.0 + 1500.0 * (1.0 - (1.0 - d).powf(2.4));
        metti("Anello".into(), cx, s.runa_y, r / 116.0, r / 116.0, if self.forza > 1.2 { (1.0 - d).powf(1.6) * 0.385 * s.vum } else { 0.0 });
        let accese = if da < 0.0 { 0.0 } else { sale(0.0, 1.0, da) };
        for (i, b) in self.braci.iter().enumerate() {
            let a = (b.eta * 4.0).min((b.vita - b.eta) * 1.4).clamp(0.0, 1.0) * (0.6 + 0.4 * (ora * 9.0 + b.fase).sin());
            metti(format!("S{i}"), b.x, b.y, b.r / 16.0, b.r / 16.0, a * if b.scoppio { 1.0 } else { accese });
        }
        for (i, p) in self.sassi.iter().enumerate() {
            metti(format!("P{i}"), p.x, p.y, p.r / 9.0, p.r / 9.0, if da >= 0.0 && p.y < ALTO + 30.0 { 0.9 } else { 0.0 });
        }
        // dal nero, quando le immagini sono pronte
        metti("Velo".into(), cx, cy, 1.0, 1.0, 1.0 - sale(0.1, 1.1, ora));
        v
    }
}
/// La versione della mod, quella dell'installatore.
fn versione() -> &'static str {
    include_str!("../../installatore/Cargo.toml").lines().find_map(|r| r.strip_prefix("version = \"")?.strip_suffix('"')).unwrap_or("?")
}

// ---- nel gioco ----
/// Scelte, fogli, vene.
type Dati = (Scelte, Vec<u8>, Vec<[f32; 4]>);
static DATI: OnceLock<Dati> = OnceLock::new();
/// A che punto sono le immagini: conta le aperture del titolo; quella di cui il foglio e' pronto.
static APERTURA: AtomicU32 = AtomicU32::new(0);
static PRONTA: AtomicU32 = AtomicU32::new(0);
static FALLITA: AtomicU32 = AtomicU32::new(0);
/// L'apertura a cui si e' tolto il foglio, e l'ultimo fotogramma del titolo.
static TOLTE: AtomicU32 = AtomicU32::new(0);
static ULTIMO: Orologio = Orologio(AtomicU64::new(0));
/// Il foglio com'era nel gioco, finche' ci stanno le nostre immagini.
static SUO: Mutex<Option<tinta::Tolti>> = Mutex::new(None);
struct Orologio(AtomicU64);
impl Orologio {
    fn adesso() -> u64 {
        static DA: OnceLock<std::time::Instant> = OnceLock::new();
        DA.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
    }
    fn segna(&self) {
        self.0.store(Self::adesso(), SeqCst);
    }
    fn elapsed_ms(&self) -> u64 {
        Self::adesso().saturating_sub(self.0.load(SeqCst))
    }
}
struct Aperta {
    finestra: usize,
    menu: bool,
    titolo: Titolo,
    comando: Comando,
    giu: [u64; 5],
    nascosti: bool,
    versione: bool,
    /// Gli strati come sono nel gioco: si toccano solo quelli cambiati.
    messi: Vec<Strato>,
}
unsafe impl Send for Aperta {}
static APERTA: Mutex<Option<Aperta>> = Mutex::new(None);

fn leggi_dati(mut b: Vec<u8>) -> Result<Dati, String> {
    let lungo = TESTA + MISURE.iter().map(|[w, h]| (w * h) as usize).sum::<usize>();
    if b.len() < lungo {
        return Err(format!("intro.bin lungo {} invece di almeno {lungo}", b.len()));
    }
    let s = std::str::from_utf8(&b[..TESTA]).ok().and_then(Scelte::da).ok_or("intro.bin: numeri mancanti")?;
    let vene = String::from_utf8(b.split_off(lungo)).map_err(|_| "intro.bin: vene illeggibili")?;
    let vene = vene
        .lines()
        .map(|r| <[f32; 4]>::try_from(r.split(' ').filter_map(|n| n.parse().ok()).collect::<Vec<f32>>()).ok().filter(|v| v.iter().all(|n| n.is_finite())))
        .take(GRANI)
        .collect::<Option<Vec<_>>>()
        .ok_or("intro.bin: vene sbagliate")?;
    Ok((s, b, vene))
}
/// Mette le nostre immagini nel foglio. Il logo del gioco si rivede nel finale, dopo Heolstor: la prima volta se ne tiene una
/// copia, e fuori dal titolo torna al suo posto.
fn metti_immagini() -> Result<(), String> {
    let mut suo = SUO.lock().map_err(|_| "copia del logo persa")?;
    let (_, b, _) = DATI.get().ok_or("senza dati")?;
    let mut gx = 0;
    parti::scorri_archivio(|n, g| {
        if n == FOGLIO {
            gx = g;
        }
    });
    let r = tinta::risorsa(gx).ok_or("foglio non trovato")?;
    let (mut da, mut errori) = (TESTA, vec![]);
    for m in MISURE {
        let lungo = (m[0] * m[1]) as usize;
        let b = &b[da..da + lungo];
        // se la copia c'e' gia', nel foglio ci sono le nostre: non vanno prese per quelle del gioco
        let esito = if suo.is_some() { tinta::metti_foglio(r, m, b) } else { tinta::cambia_foglio(r, m, b).map(|t| *suo = Some(t)) };
        match esito {
            Ok(()) => return Ok(()),
            Err(x) => errori.push(x),
        }
        da += lungo;
    }
    Err(errori.join("; "))
}
/// Aspetta che il titolo si chiuda e rimette il logo del gioco. Se intanto il titolo si riapre ci pensa quello nuovo.
fn rimetti_dopo(n: u32) {
    while !finito(ULTIMO.elapsed_ms()) {
        if APERTURA.load(SeqCst) != n {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let Ok(mut suo) = SUO.lock() else { return };
    if APERTURA.load(SeqCst) != n {
        return;
    }
    // se il titolo era solo bloccato, al prossimo fotogramma le nostre tornano
    PRONTA.store(0, SeqCst);
    TOLTE.store(n, SeqCst);
    if let Some(t) = suo.take() {
        scrivi(&format!("[titolo] logo del gioco rimesso: {:?}", tinta::rimetti(t).err()));
    }
}
fn finito(ms: u64) -> bool {
    ms > 3000
}
fn prepara(n: u32) {
    std::thread::spawn(move || {
        let mut e = Err(String::new());
        for _ in 0..200 {
            e = metti_immagini();
            if e.is_ok() {
                PRONTA.store(n, SeqCst);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        if e.is_err() {
            FALLITA.store(n, SeqCst);
        }
        let bene = e.is_ok();
        scrivi(&format!("[titolo] immagini al loro posto: {:?}", e.err()));
        if bene {
            rimetti_dopo(n);
        }
    });
}
/// Tasti della tastiera, del mouse e del controller premuti adesso, uno per bit.
fn tasti(c: &mut Comando) -> [u64; 5] {
    let mut v = [0u64; 5];
    if mouse::leggi().is_none() {
        return v; // il gioco non e' in primo piano
    }
    // 0x07 e 0xc3-0xda sono i tasti finti con cui Windows racconta il controller
    for t in (1..0xffusize).filter(|t| *t != 7 && !(0xc3..=0xda).contains(t)) {
        if unsafe { GetAsyncKeyState(t as i32) } < 0 {
            v[t / 64] |= 1 << (t % 64);
        }
    }
    let ora = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
    if let Some(l) = c.leve(ora) {
        // anche la levetta muove il menu
        let leva = l.sinistra[1];
        v[4] = l.tasti as u64 | u64::from(leva > 0.5) << 40 | u64::from(leva < -0.5) << 41;
    }
    v
}
fn nuovo_tasto(prima: &[u64; 5], dopo: &[u64; 5]) -> bool {
    prima.iter().zip(dopo).any(|(p, d)| d & !p != 0)
}

type Aggiorna = unsafe extern "system" fn(usize, f32, usize) -> usize;
unsafe extern "system" fn aggiorna(d: usize, dt: f32, x: usize) -> usize {
    let r = f::<Aggiorna>(AGGIORNA)(d, dt, x);
    let _ = std::panic::catch_unwind(|| fotogramma(d, dt));
    r
}
unsafe fn fotogramma(d: usize, dt: f32) {
    let Some((s, _, vene)) = DATI.get() else { return };
    let Ok(mut g) = APERTA.lock() else { return };
    ULTIMO.segna();
    let menu = *((d + PREMUTO) as *const u8) != 0;
    // finestra nuova, o tornata all'inizio allo stesso indirizzo
    if g.as_ref().is_none_or(|a| a.finestra != d || (a.menu && !menu)) {
        let mut comando = Comando::nuovo();
        let giu = tasti(&mut comando);
        *g = Some(Aperta { finestra: d, menu, titolo: Titolo::nuovo(s.clone(), vene.clone()), comando, giu, nascosti: false, versione: false, messi: vec![] });
        let n = APERTURA.fetch_add(1, SeqCst) + 1;
        prepara(n);
    } else {
        // il gioco era rimasto fermo a lungo sul titolo: si rimettono le nostre
        let n = APERTURA.load(SeqCst);
        if TOLTE.compare_exchange(n, 0, SeqCst, SeqCst).is_ok() {
            prepara(n);
        }
    }
    let a = g.as_mut().unwrap();
    a.menu = menu;
    let giu = tasti(&mut a.comando);
    let tasto = nuovo_tasto(&a.giu, &giu);
    a.giu = giu;
    if !a.versione {
        if let Some(p) = Pezzo::trova(d + TESTI, "Info/ModVersion") {
            a.versione = true;
            p.scrivi(&format!("Colourfull Ascension Ver. {}", versione()));
            scrivi("[titolo] versione scritta");
        }
    }
    let apertura = APERTURA.load(SeqCst);
    if PRONTA.load(SeqCst) != apertura {
        if FALLITA.load(SeqCst) == apertura {
            // senza le nostre immagini torna il titolo del gioco
            if let Some(p) = Pezzo::trova(d + LOGO, "Intro/Velo") {
                p.disponi(LARGO / 2.0, ALTO / 2.0, 1.0, 1.0, 0.0);
            }
        }
        return;
    }
    a.titolo.passa(dt, menu, tasto);
    let radice = d + LOGO;
    let mut mancano = 0;
    let nuovi = a.titolo.strati();
    for (i, s) in nuovi.iter().enumerate() {
        // fermo, o spento prima e dopo: niente da fare
        if a.messi.get(i).is_some_and(|m| m == s || (m.alfa == 0.0 && s.alfa == 0.0)) {
            continue;
        }
        match Pezzo::trova(radice, &format!("Intro/{}", s.nome)) {
            Some(p) => p.disponi(s.x, s.y, s.sx, s.sy, s.alfa),
            None => mancano += 1,
        }
    }
    a.messi = nuovi;
    if !a.nascosti {
        a.nascosti = true;
        if mancano == 0 {
            if let Some(p) = Pezzo::trova(radice, "Intro/Logo") {
                p.disponi(0.0, 0.0, 1.0, 1.0, 0.0);
            }
        }
        scrivi(&format!("[titolo] strati accesi, {mancano} non trovati"));
    }
}
pub fn installa() -> Result<(), String> {
    let p = crate::cartella_dll().ok_or("cartella sconosciuta")?.join("intro.bin");
    let b = std::fs::read(&p).map_err(|x| format!("intro.bin: {x}"))?;
    let _ = DATI.set(leggi_dati(b)?);
    // mov [rsp+0x20], rbx; push rbp; push rsi; push rdi
    controlla(AGGIORNA, &[0x48, 0x89, 0x5c, 0x24, 0x20, 0x55, 0x56, 0x57])?;
    controlla(crate::scena::DISPONI, &[0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x6c])?;
    if leggi(rva(POSTO)) != rva(AGGIORNA) {
        return Err("finestra del titolo diversa dal previsto".into());
    }
    scrivi_memoria(rva(POSTO), &(aggiorna as *const () as usize).to_le_bytes())
}

#[cfg(test)]
mod prove {
    use super::*;
    fn scelte() -> Scelte {
        Scelte::da("runa_y 400\nruna_k 0.8\ninciso_y 315\ninciso_k 0.75\ngrigio_y 287\ngrigio_k 1.02\nscritta_x -14\nscritta_y 569\nscritta_k 1.02\nriposo 0.24\nrespiro 0.14\nritmo 3.4\nvum 1.05\ndurata 1.1\nnebbia 0.55\nscintille 45\nscossa 0.5\ngia_li 0   \n").unwrap()
    }
    fn alfa(t: &Titolo, nome: &str) -> f32 {
        t.strati().into_iter().find(|s| s.nome == nome).unwrap().alfa
    }
    fn avanti(t: &mut Titolo, secondi: f32, menu: bool) {
        for _ in 0..(secondi * 60.0) as usize {
            t.passa(1.0 / 60.0, menu, false);
        }
    }
    #[test]
    fn numeri_della_pagina() {
        assert!(Scelte::da("runa_y 400\n").is_none() && !scelte().gia_li);
        assert_eq!((scelte().inciso, scelte().ritmo), ([315.0, 0.75], 3.4));
        assert!(leggi_dati(vec![0; 9]).is_err());
    }
    #[test]
    fn il_logo_torna_solo_a_titolo_chiuso() {
        ULTIMO.segna();
        // gli scatti di un paio di secondi al titolo sono normali: non contano come chiuso
        assert!(!finito(ULTIMO.elapsed_ms()) && !finito(2000) && finito(3001));
    }
    #[test]
    fn all_inizio_e_grigio() {
        let mut t = Titolo::nuovo(scelte(), vec![[960.0, 300.0, 40.0, 1.0]; GRANI]);
        avanti(&mut t, 3.0, false);
        t.passa(0.016, false, true);
        assert_eq!((alfa(&Titolo::nuovo(scelte(), vec![]), "Velo"), alfa(&t, "Velo")), (1.0, 0.0));
        assert!(versione().starts_with(|c: char| c.is_ascii_digit()));
        for n in ["Runa", "RunaL", "V0", "Alone", "Anello", "S0", "S63", "P0"] {
            assert_eq!(alfa(&t, n), 0.0, "{n}");
        }
        assert_eq!((alfa(&t, "MuroG"), alfa(&t, "ScrittaG")), (1.0, 1.0));
    }
    #[test]
    fn il_primo_tasto_colora_e_gli_altri_accendono() {
        let mut t = Titolo::nuovo(scelte(), vec![[960.0, 300.0, 40.0, 1.0]; GRANI]);
        avanti(&mut t, 1.0, false);
        t.passa(0.016, true, true);
        avanti(&mut t, 0.1, true);
        assert!(t.luce().1 > 1.2 && alfa(&t, "Alone") > 0.2);
        avanti(&mut t, 6.0, true);
        assert!(t.luce().0 == 1.0 && t.luce().1 < 0.01);
        assert_eq!((alfa(&t, "MuroG"), alfa(&t, "P0")), (0.0, 0.0));
        t.passa(0.016, true, true);
        avanti(&mut t, 0.1, true);
        // l'onda e' gia' all'inizio della runa, non ancora in fondo
        assert!(t.vena(0.0) > 0.7 && t.vena(900.0) < 0.5, "{} {}", t.vena(0.0), t.vena(900.0));
        avanti(&mut t, 0.45, true);
        assert!(t.vena(900.0) > t.vena(0.0));
    }
    /// Ogni strato esiste nella schermata fatta da crea_intro.py, e lo schermo resta coperto anche con la scossa.
    #[test]
    fn strati_della_schermata() {
        let mut t = Titolo::nuovo(scelte(), vec![[960.0, 300.0, 40.0, 1.0]; GRANI]);
        let nomi: Vec<_> = t.strati().into_iter().map(|s| s.nome).collect();
        assert_eq!(nomi.len(), 14 + GRANI + BRACI + SASSI + 3 + 1);
        let py = include_str!("../../strumenti/crea_intro.py");
        assert!(py.contains(&format!("range({BRACI})")) && py.contains(&format!("range({SASSI})")) && py.contains(&format!("range({GRANI})")));
        for n in nomi.iter().filter(|n| !n[1..].starts_with(|c: char| c.is_ascii_digit())) {
            assert!(py.contains(&format!("('{n}'")), "{n}");
        }
        t.passa(0.016, true, true);
        for _ in 0..120 {
            t.passa(0.016, true, true);
            let g = &t.strati()[0];
            assert!(g.x - 672.0 * g.sx <= 0.0 && g.x + 672.0 * g.sx >= LARGO && g.y - 378.0 * g.sy <= 0.0 && g.y + 378.0 * g.sy >= ALTO, "{g:?}");
        }
    }
    /// Scrive gli strati di sei momenti, con un tasto al quinto, per rivederli nella pagina: INTRO_STRATI=file
    #[test]
    fn strati_su_file() {
        let (Ok(dove), Ok(scelte)) = (std::env::var("INTRO_STRATI"), std::env::var("INTRO_BIN")) else { return };
        let (s, _, vene) = leggi_dati(std::fs::read(scelte).unwrap()).unwrap();
        let mut t = Titolo::nuovo(s, vene);
        let mut r = vec![];
        for (secondi, menu) in [(1.0, false), (0.25, true), (6.15, true), (0.5, true), (0.2, true), (0.25, true)] {
            if secondi == 0.2 {
                t.passa(0.016, true, true);
            }
            avanti(&mut t, secondi, menu);
            r.push(format!("[{}]", t.strati().iter().map(|s| format!("[\"{}\",{},{},{},{},{}]", s.nome, s.x, s.y, s.sx, s.sy, s.alfa)).collect::<Vec<_>>().join(",")));
        }
        std::fs::write(dove, format!("[{}]", r.join(","))).unwrap();
    }
    #[test]
    fn un_tasto_tenuto_vale_una_volta() {
        let (a, b) = ([0, 1, 0, 0, 0], [0, 1, 0, 0, 4]);
        assert!(nuovo_tasto(&[0; 5], &a) && !nuovo_tasto(&a, &a) && nuovo_tasto(&a, &b) && !nuovo_tasto(&b, &a));
    }
}
