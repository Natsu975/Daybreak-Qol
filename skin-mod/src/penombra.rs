//! Penombra: la graduatoria della Boss Rush, coi conti del Profondo della notte (cinque gradi, punti se si batte il Signore,
//! punti persi se si cade, piu' presto si cade piu' se ne perdono). Resta su questo PC, in `arena/penombra.json`: non tocca il
//! grado vero ne' i salvataggi. Il grado dice anche quanto e' difficile la Boss Rush: la Profondita' con lo
//! stesso numero, e in gruppo vale quello di chi ospita. I simboli sono disegnati da noi: si vedono nella finestra dell'arena, nel
//! riquadro della riga Arena fra le spedizioni, e a fine partita nella schermata dei punti del Profondo, che per la Boss Rush mostra questi.
use crate::{arena_dati::{self, J}, parti, scrivi, tinta};
use std::sync::{atomic::{AtomicBool, Ordering::SeqCst}, Mutex};

/// Da quanti punti comincia ogni grado, dal primo al quinto.
pub const SOGLIE: [u32; 5] = [0, 1000, 2000, 4000, 6000];
/// Oltre non si va: chi ci arriva ha un simbolo suo.
pub const MASSIMO: u32 = 9999;
const VITTORIA: i32 = 200;
/// In piu' o in meno per una sfida di un grado sopra o sotto il proprio.
const SCARTO: i32 = 50;
/// Dalla Profondita' 3 il Signore nascosto vale di piu'. Nella Boss Rush e' sempre nascosto.
const NASCOSTO: i32 = 100;
const NASCOSTO_DA: u8 = 3;
/// Quanto costa perdere, per grado.
const SCONFITTA: [i32; 5] = [0, 0, 200, 400, 600];
/// Quanto costa in piu' cadere al primo giorno o al secondo; dopo, niente.
const PRESTO: [i32; 2] = [200, 100];
/// Quante volte per grado, invece di scendere, si resta alla soglia. Dal secondo non si scende mai.
const RETI: [u32; 5] = [0, u32::MAX, 1, 2, 2];
const BOSS_AL_GIORNO: usize = 3;
const FILE: &str = "penombra.json";

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Penombra {
    pub punti: u32,
    /// Quante volte in questo grado si e' stati tenuti alla soglia.
    pub retti: u32,
    /// Quanto e' cambiata con l'ultima Boss Rush finita.
    pub ultima: Option<i32>,
}
fn grado_di(punti: u32) -> u8 {
    SOGLIE.iter().filter(|s| punti >= **s).count() as u8
}
impl Penombra {
    /// Da 1 a 5.
    pub fn grado(&self) -> u8 {
        grado_di(self.punti)
    }
    /// Punti che mancano al grado dopo, e all'ultimo grado a quelli del simbolo piu' alto; `None` quando si ha tutto.
    pub fn mancano(&self) -> Option<u32> {
        Some(SOGLIE.get(self.grado() as usize).unwrap_or(&MASSIMO).saturating_sub(self.punti)).filter(|m| *m > 0)
    }
    /// Quale simbolo spetta: quello del grado, e il sesto a 9999 punti.
    pub fn simbolo(&self) -> u8 {
        if self.punti >= MASSIMO { 6 } else { self.grado() }
    }
    /// Quanto vale una sfida in questa Profondita' (0 = normale, che conta come un grado sotto il primo).
    pub fn se_vinci(&self, profondita: u8) -> u32 {
        (VITTORIA + self.scarto(profondita) + if profondita >= NASCOSTO_DA { NASCOSTO } else { 0 }) as u32
    }
    /// Quanto si perde cadendo dopo tanti boss, prima di guardare le soglie.
    fn se_perdi(&self, profondita: u8, caduti: usize) -> u32 {
        let g = self.grado() as usize - 1;
        if g == 0 {
            return 0;
        }
        (SCONFITTA[g] + PRESTO.get(caduti / BOSS_AL_GIORNO).unwrap_or(&0) - self.scarto(profondita)).max(0) as u32
    }
    fn scarto(&self, profondita: u8) -> i32 {
        SCARTO * (profondita as i32 - self.grado() as i32).signum()
    }
    /// Com'e' dopo una Boss Rush.
    fn dopo(self, profondita: u8, caduti: usize, vinta: bool) -> Penombra {
        let (prima, g) = (self.punti, self.grado() as usize - 1);
        let (punti, mut retti) = if vinta {
            ((prima + self.se_vinci(profondita)).min(MASSIMO), self.retti)
        } else {
            let p = prima.saturating_sub(self.se_perdi(profondita, caduti));
            if p >= SOGLIE[g] {
                (p, self.retti)
            } else if self.retti < RETI[g] {
                (SOGLIE[g], self.retti.saturating_add(1))
            } else {
                // si scende di un grado solo per volta
                (p.max(SOGLIE[g.saturating_sub(1)]), self.retti)
            }
        };
        if grado_di(punti) != self.grado() {
            retti = 0;
        }
        Penombra { punti, retti, ultima: Some(punti as i32 - prima as i32) }
    }
    fn testo(&self) -> String {
        format!("{{ \"versione\": 1, \"punti\": {}, \"retti\": {}, \"vinta\": {}, \"ultima\": {} }}\n", self.punti, self.retti, self.ultima.is_some_and(|u| u > 0), self.ultima.map_or("null".into(), |u| u.unsigned_abs().to_string()))
    }
    fn da(t: &str) -> Option<Penombra> {
        let r = J::leggi(t)?;
        let n = |k: &str| r.di(k).num().filter(|n| *n <= i32::MAX as u32);
        let segno = if r.di("vinta").si() == Some(true) { 1 } else { -1 };
        Some(Penombra { punti: n("punti")?.min(MASSIMO), retti: n("retti").unwrap_or(0), ultima: n("ultima").map(|u| segno * u as i32) })
    }
}

/// Quella di questo PC. Se il file non si legge si riparte da zero, ma quello vecchio resta accanto.
pub fn leggi() -> Penombra {
    let Some(t) = arena_dati::leggi_file(FILE) else { return Penombra::default() };
    Penombra::da(&t).unwrap_or_else(|| {
        if let Some(c) = arena_dati::cartella() {
            let _ = std::fs::rename(c.join(FILE), c.join("penombra_rotta.json"));
        }
        scrivi("[penombra] file non leggibile: si riparte da zero, il vecchio e' penombra_rotta.json");
        Penombra::default()
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Corsa {
    Fuori,
    /// Profondita' dei nemici e boss caduti fin qui.
    Dentro(u8, usize),
    /// Punti gia' dati: fino alla prossima partenza non se ne danno altri.
    Contata,
}
static CORSA: Mutex<Corsa> = Mutex::new(Corsa::Fuori);
/// Quattro volte al secondo, arrivati alla Boss Rush: a che punto si e'.
pub fn segui(profondita: u8, caduti: usize) {
    let mut c = CORSA.lock().unwrap();
    if *c != Corsa::Contata {
        *c = Corsa::Dentro(profondita, caduti);
    }
}
/// Punti prima e dopo la Boss Rush appena finita, finche' non si torna alla Tavola Rotonda: e' da mostrare.
static ESITO: Mutex<Option<(u32, u32)>> = Mutex::new(None);
pub fn esito() -> Option<(u32, u32)> {
    *ESITO.lock().unwrap()
}
/// Tornati alla Tavola Rotonda.
pub fn fuori() {
    *ESITO.lock().unwrap() = None;
    std::thread::spawn(rimetti_emblemi);
    if let Corsa::Dentro(..) = std::mem::replace(&mut *CORSA.lock().unwrap(), Corsa::Fuori) {
        scrivi("[penombra] uscita senza una fine: i punti restano come prima");
    }
}
/// La spedizione e' finita: vinta se e' caduto il Signore della Notte. Si contano i punti una volta sola.
pub fn finita(vinta: bool) {
    let Some((profondita, caduti)) = chiudi() else { return };
    let prima = leggi();
    let dopo = prima.dopo(profondita, caduti, vinta);
    *ESITO.lock().unwrap() = Some((prima.punti, dopo.punti));
    let esito = arena_dati::salva_in(FILE, &dopo.testo());
    scrivi(&format!("[penombra] profondita' {profondita}, boss caduti {caduti}, vinta {vinta}: {} -> {} punti, grado {} -> {}, {:?}", prima.punti, dopo.punti, prima.grado(), dopo.grado(), esito.err()));
}
/// Boss caduti in questa partita, finche' non e' contata.
pub fn caduti() -> Option<usize> {
    if let Corsa::Dentro(_, n) = *CORSA.lock().unwrap() { Some(n) } else { None }
}
fn chiudi() -> Option<(u8, usize)> {
    let mut c = CORSA.lock().unwrap();
    let Corsa::Dentro(p, n) = *c else { return None };
    *c = Corsa::Contata;
    Some((p, n))
}

// ---- simbolo ----
/// Come si scrive nei testi del gioco l'emblema di una Profondita': finche' ci sono i nostri al posto dei suoi, e' il nostro simbolo.
pub fn immagine(simbolo: u8) -> String {
    format!("MENU_MenuIcon_{}.png", 40202 + simbolo.clamp(1, 5) as u32)
}
/// Ci sono i nostri? Senza, la finestra mostra solo le scritte.
pub fn c_e_il_simbolo() -> bool {
    cfg!(test) || TOLTI.try_lock().is_ok_and(|t| t.is_some())
}
fn uno_di(tutti: &'static [u8], quale: u8) -> &'static [u8] {
    tutti.chunks_exact(tutti.len() / 6).nth(quale.clamp(1, 6) as usize - 1).unwrap()
}
pub fn cerca(nome: &str) -> Option<usize> {
    let mut gx = 0;
    parti::scorri_archivio(|n, g| {
        if n == nome {
            gx = g;
        }
    });
    tinta::risorsa(gx)
}

// ---- schermata dei punti ----
/// Il foglio di icone del gioco con gli emblemi delle cinque Profondita', e l'angolo di ognuno.
const FOGLIO: &str = "SB_MenuIcon_0";
const FOGLIO_MISURE: [u32; 2] = [4096, 4096];
const EMBLEMI_DOVE: [[u32; 2]; 5] = [[1364, 1176], [1364, 1512], [3368, 1176], [3704, 1452], [3364, 1512]];
/// Quanto e' largo ogni pezzo: l'icona e' di 330, e i blocchi vanno a quattro a quattro.
const LATO: u32 = 332;
/// I sei simboli per quel foglio, in BC7.
static EMBLEMI: &[u8] = include_bytes!("../dati/emblemi.bin");
static TOLTI: Mutex<Option<tinta::Tolti>> = Mutex::new(None);
/// I nostri al posto di quelli del gioco, finche' si resta nelle schermate di fine partita. Il quinto posto serve anche al sesto.
fn da_mettere(punti: u32) -> [&'static [u8]; 5] {
    std::array::from_fn(|k| uno_di(EMBLEMI, if k == 4 { Penombra { punti, ..Default::default() }.simbolo().max(5) } else { k as u8 + 1 }))
}
pub fn metti_emblemi(dopo: u32) {
    let mut t = TOLTI.lock().unwrap();
    if t.is_some() {
        return;
    }
    let messi = cerca(FOGLIO).ok_or("foglio non trovato".to_string()).and_then(|r| tinta::metti_pezzi(r, FOGLIO_MISURE, &EMBLEMI_DOVE, LATO, &da_mettere(dopo)));
    scrivi(&format!("[penombra] i nostri emblemi al posto di quelli del gioco: {:?}", messi.as_ref().err()));
    *t = messi.ok();
}
/// Fra le spedizioni si e' sulla riga dell'arena: li' l'emblema della Profondita' diventa il nostro.
static NEL_MENU: AtomicBool = AtomicBool::new(false);
pub fn nel_menu(si: bool) {
    static ORDINE: Mutex<()> = Mutex::new(());
    if NEL_MENU.swap(si, SeqCst) != si {
        // muovendosi in fretta i cambi si accavallano: chi arriva per ultimo guarda com'e' adesso
        std::thread::spawn(|| {
            let _uno = ORDINE.lock().unwrap();
            if NEL_MENU.load(SeqCst) { metti_emblemi(leggi().punti) } else { rimetti_emblemi() }
        });
    }
}
/// Alla Tavola Rotonda, e chiusi la lista e la finestra.
pub fn rimetti_emblemi() {
    if NEL_MENU.load(SeqCst) {
        return;
    }
    let Some(t) = TOLTI.lock().unwrap().take() else { return };
    scrivi(&format!("[penombra] rimessi gli emblemi del gioco: {:?}", tinta::rimetti(t).err()));
}

#[cfg(test)]
mod prove {
    use super::*;
    fn con(punti: u32) -> Penombra {
        Penombra { punti, ..Default::default() }
    }
    #[test]
    fn gradi_come_nel_profondo() {
        for (p, g, m) in [(0, 1, Some(1000)), (999, 1, Some(1)), (1000, 2, Some(1000)), (2000, 3, Some(2000)), (3999, 3, Some(1)), (4000, 4, Some(2000)), (6000, 5, Some(3999)), (9998, 5, Some(1)), (9999, 5, None)] {
            assert_eq!((con(p).grado(), con(p).mancano()), (g, m), "{p}");
        }
    }
    #[test]
    fn vittorie() {
        let v = |p: u32, prof: u8| con(p).dopo(prof, 9, true).ultima.unwrap();
        assert_eq!([v(0, 0), v(0, 1), v(0, 2), v(0, 3)], [150, 200, 250, 350]);
        // oltre 9999 non si va, e li' cambia il simbolo
        let p = con(9800).dopo(5, 9, true);
        assert_eq!((p.punti, p.ultima, p.simbolo(), con(9998).simbolo(), con(0).simbolo()), (9999, Some(199), 6, 5, 1));
        assert_eq!(con(9999).dopo(5, 9, true).punti, 9999);
        assert_eq!([v(2000, 2), v(2000, 3), v(2000, 4), v(6000, 5), v(6000, 1)], [150, 300, 350, 300, 150]);
    }
    #[test]
    fn sconfitte() {
        let s = |p: u32, prof: u8, caduti| con(p).dopo(prof, caduti, false);
        // al primo grado non si perde mai, dal secondo non si torna al primo
        assert_eq!((s(900, 1, 0).punti, s(900, 5, 0).ultima), (900, Some(0)));
        assert_eq!((s(1500, 2, 0).punti, s(1500, 2, 3).punti, s(1500, 2, 6).punti, s(1050, 2, 0).punti), (1300, 1400, 1500, 1000));
        assert_eq!((s(1500, 3, 6).punti, s(1500, 1, 6).punti), (1500, 1450), "uno sopra non regala punti, uno sotto ne costa");
        assert_eq!((s(3500, 3, 2).punti, s(3500, 3, 5).punti, s(3500, 3, 9).punti, s(3500, 4, 9).punti), (3100, 3200, 3300, 3350));
        assert_eq!((s(9000, 5, 0).punti, s(9000, 5, 9).punti), (8200, 8400));
    }
    #[test]
    fn prima_di_scendere_si_resta_alla_soglia() {
        let perde = |p: Penombra| p.dopo(p.grado(), 0, false);
        // terzo grado: una volta sola
        let a = perde(con(2100));
        assert_eq!((a.punti, a.ultima), (2000, Some(-100)));
        let b = perde(a);
        assert_eq!((b.punti, b.grado(), b.retti), (1600, 2, 0));
        // quinto: due volte, poi si scende di un grado
        let c = perde(perde(con(6100)));
        assert_eq!((c.punti, c.ultima), (6000, Some(0)));
        let d = perde(c);
        assert_eq!((d.punti, d.grado(), d.retti), (5200, 4, 0));
        // risaliti, si hanno di nuovo tutte
        let e = Penombra { punti: 3900, retti: 1, ultima: None }.dopo(3, 9, true);
        assert_eq!((e.grado(), e.retti), (4, 0));
    }
    #[test]
    fn va_e_torna_dal_file() {
        for p in [con(0), Penombra { punti: 4321, retti: 2, ultima: Some(-400) }, Penombra { punti: 1200, retti: 0, ultima: Some(250) }, Penombra { punti: 6000, retti: 1, ultima: Some(0) }] {
            assert_eq!(Penombra::da(&p.testo()), Some(p));
        }
        assert!(Penombra::da("").is_none() && Penombra::da("{ \"punti\": -4 }").is_none());
    }
    /// Una partenza conta una volta sola, e solo se si e' arrivati alla Boss Rush.
    #[test]
    fn conta_una_volta() {
        fuori();
        assert_eq!(chiudi(), None);
        segui(3, 0);
        segui(3, 4);
        assert_eq!(chiudi(), Some((3, 4)));
        segui(3, 4);
        assert_eq!(chiudi(), None);
        fuori();
        segui(1, 9);
        assert_eq!(chiudi(), Some((1, 9)));
        fuori();
    }
    #[test]
    fn sei_simboli() {
        assert_eq!(EMBLEMI.len(), (LATO * LATO * 6) as usize);
        assert!((1..6).all(|g| uno_di(EMBLEMI, g) != uno_di(EMBLEMI, g + 1)));
        assert_eq!([1, 5, 6].map(immagine), ["MENU_MenuIcon_40203.png", "MENU_MenuIcon_40207.png", "MENU_MenuIcon_40207.png"]);
        assert!(da_mettere(9998)[4] == uno_di(EMBLEMI, 5) && da_mettere(9999)[4] == uno_di(EMBLEMI, 6) && da_mettere(0)[0] == uno_di(EMBLEMI, 1));
    }
}
