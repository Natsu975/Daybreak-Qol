//! Motore dell'arena: il menu accende degli interruttori del gioco e gli eventi (strumenti/crea_salto_arena.py) portano
//! il gruppo dal boss col salto del giorno 3. Qui si tengono accesi gli interruttori, si prepara il boss scelto da chi
//! ospita, si chiede la consegna delle armi e si scrive `stato.json`.
use crate::{
    arena_dati::{self, Catalogo, Quale, Scelta},
    boss::{self, Dove},
    buio, cartella_dll, compagno, consegna, evocatori,
    gioco::*,
    grado, guinzaglio, ignoto, online, penombra, premi, regole, scrivi, spedizioni, tregua,
};
use std::{
    sync::{atomic::{AtomicBool, AtomicU8, Ordering::SeqCst}, Mutex},
    time::Duration,
};

const GESTORE: usize = 0x3c115a8;
/// Acceso su questo PC quando la spedizione e' partita dal bottone dell'arena. Gli interruttori scritti da qui stanno in
/// due byte tutti loro (7560-7567 e 7576-7583): cosi' non si tocca mai quello che scrive il gioco.
const MENU: u32 = 7560;
const MENU_COLOSSEO: u32 = 7561;
const MENU_GRADO: std::ops::Range<u32> = 7562..7565;
/// Boss e difficolta' li sceglie un compagno: gli eventi aspettano lui.
const MENU_SEGUE: u32 = 7565;
const MENU_BOSS: std::ops::Range<u32> = 7576..7584;
/// Li accende chi ospita, per tutto il gruppo.
const ARENA: u32 = 7525;
const COLOSSEO: u32 = 7526;
const BOSS: std::ops::Range<u32> = 7568..7576;
const GRADO: std::ops::Range<u32> = 7584..7587;
/// Boss Rush: i numeri dei tre boss del giorno 1, un byte ognuno. Prima quelli di questo PC, poi del gruppo.
const MENU_TUA: std::ops::Range<u32> = 7376..7400;
const TUA: std::ops::Range<u32> = 7256..7280;
/// Solo su questo PC: si e' davanti al boss, passata la porta del giorno 3.
const DAVANTI: u32 = 7528;
/// Boss Rush: caduto il primo boss, il secondo e cosi' via, per tutto il gruppo (strumenti/crea_boss_rush.py).
/// Gli ultimi tre solo nella torre (crea_torre.py).
const CADUTI: [u32; 9] = [7587, 7588, 7589, 7590, 7591, 7592, 7594, 7595, 7597];
/// Boss Rush: nessun boss in campo, la grazia si puo' usare.
const TREGUA: u32 = 7593;
/// Nella torre: chi gioca su questo PC ha preso l'ampolla di quell'altare. Ognuno la sua, gli altri non lo sanno.
const ALTARI: [u32; 2] = [7537, 7538];
/// Nella torre: a quella salita l'invasione e' cominciata.
const INVASIONI: [u32; 3] = [7542, 7543, 7546];
const SPEDIZIONE: u32 = 7500;
const SALTO: u32 = 7523;
const DAL_BOSS: u32 = 7510;

/// Byte e bit di un interruttore, come in 0x60d330: blocchi da mille in un albero ordinato. `None` se non si legge.
fn posto(gestore: usize, n: u32) -> Option<(usize, u8)> {
    let v = blocco(gestore + 0x18, 5);
    if v.len() != 5 {
        return None;
    }
    let (quanti, passo, zona, testa) = (v[0] >> 32, v[1] & 0xffff_ffff, v[2], v[4]);
    if quanti != 1000 || passo != 125 {
        return None;
    }
    let (g, r) = (n as usize / quanti, n as usize % quanti);
    let fine = |x: usize| leggi(x + 0x18) >> 8 & 0xff != 0;
    let chiave = |x: usize| leggi(x + 0x20) & 0xffff_ffff;
    let (mut nodo, mut buono) = (leggi(testa + 8), testa);
    for _ in 0..64 {
        if nodo == 0 || fine(nodo) {
            break;
        }
        nodo = if chiave(nodo) >= g {
            buono = nodo;
            leggi(nodo)
        } else {
            leggi(nodo + 0x10)
        };
    }
    if testa == 0 || buono == testa || fine(buono) || chiave(buono) != g {
        return None;
    }
    let inizio = match leggi(buono + 0x28) & 0xffff_ffff {
        1 => zona + (leggi(buono + 0x30) & 0xffff_ffff) * passo,
        2 => leggi(buono + 0x30),
        _ => 0,
    };
    (inizio > 0x10000).then_some((inizio + r / 8, 7 - (r % 8) as u8))
}
fn acceso(gestore: usize, n: u32) -> Option<bool> {
    let (a, b) = posto(gestore, n)?;
    Some(blocco(a & !7, 1).first()?.to_le_bytes()[a & 7] >> b & 1 == 1)
}
fn metti(gestore: usize, n: u32, si: bool) -> bool {
    use windows::Win32::System::{Diagnostics::Debug::WriteProcessMemory, Threading::GetCurrentProcess};
    let Some((a, b)) = posto(gestore, n) else { return false };
    let Some(v) = blocco(a & !7, 1).first().map(|v| v.to_le_bytes()[a & 7]) else { return false };
    let v = if si { v | 1 << b } else { v & !(1 << b) };
    unsafe { WriteProcessMemory(GetCurrentProcess(), a as _, &v as *const u8 as _, 1, None) }.is_ok()
}

/// Quello che vale per tutto il gruppo.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Sfida {
    /// Numero corto del boss; nella Boss Rush del Signore della Notte che la chiude.
    pub boss: u8,
    /// Profondita', 0 = normale.
    pub grado: u8,
    pub colosseo: bool,
    /// I tre boss del giorno 1 della Boss Rush; zero per tutto il resto.
    pub tua: [u8; 3],
}
impl Sfida {
    /// I boss, se e' una Boss Rush: un Signore della Notte al Colosseo vuol dire quello. Sei al Colosseo, nove nella torre.
    fn serie(&self, soli: bool) -> Option<boss::Serie> {
        let v = if boss::si_fa_nella_torre(!soli) {
            boss::torre(self.boss, self.tua, self.grado, if soli { SORTE.load(SeqCst) } else { 0 })
        } else {
            boss::rush(self.boss, self.tua, self.grado)
        };
        v.filter(|_| self.colosseo)
    }
}
/// La sfida scelta qui.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mia {
    pub sfida: Sfida,
    /// Vale solo se nessun compagno ne sceglie una.
    pub segue: bool,
    /// Riga del Signore della Notte, se si va nella sua arena, subito o alla fine.
    pub riga: Option<u32>,
}
impl Mia {
    fn da(v: &boss::Voce, difficolta: usize, segue: bool, c: &Catalogo) -> Mia {
        let riga = if let Dove::SuaArena(r) = v.dove { Some(r) } else { None };
        Mia { sfida: Sfida { boss: v.numero, grado: grado_di(difficolta, c), colosseo: riga.is_none(), tua: [0; 3] }, segue, riga }
    }
    /// Una Boss Rush, dai numeri corti dei suoi boss: si comincia al Colosseo e si finisce dal Signore, che e' quello della
    /// spedizione.
    fn rush(tua: [u8; 3], signore: &boss::Voce, difficolta: usize, c: &Catalogo) -> Mia {
        let m = Mia::da(signore, difficolta, false, c);
        Mia { sfida: Sfida { colosseo: true, tua, ..m.sfida }, ..m }
    }
}
fn grado_di(difficolta: usize, c: &Catalogo) -> u8 {
    c.difficolta[difficolta].0.strip_prefix("profondo_").and_then(|n| n.parse().ok()).unwrap_or(0)
}
fn bit(v: u8, dove: std::ops::Range<u32>) -> impl Iterator<Item = (u32, bool)> {
    let da = dove.start;
    dove.map(move |n| (n, v >> (n - da) & 1 == 1))
}
/// I tre boss della serie del giocatore, uno per byte.
fn bit_tua(v: [u8; 3], dove: std::ops::Range<u32>) -> impl Iterator<Item = (u32, bool)> {
    dove.clone().step_by(8).zip(v).flat_map(|(da, v)| bit(v, da..da + 8))
}
/// Come stanno gli interruttori di chi ha premuto Avvia, tranne `MENU` che si accende per ultimo.
fn da_accendere(m: Option<Mia>) -> Vec<(u32, bool)> {
    let (s, segue) = m.map_or((Sfida::default(), false), |m| (m.sfida, m.segue));
    bit(s.boss, MENU_BOSS).chain(bit(s.grado, MENU_GRADO)).chain(bit_tua(s.tua, MENU_TUA)).chain([(MENU_COLOSSEO, s.colosseo), (MENU_SEGUE, segue)]).collect()
}
/// La sfida di chi ospita, letta dagli interruttori del gruppo.
fn del_gruppo(c: impl Fn(u32) -> bool) -> Sfida {
    let numero = |dove: std::ops::Range<u32>| dove.clone().filter(|n| c(*n)).map(|n| 1u8 << (n - dove.start)).sum();
    let tua = std::array::from_fn(|k| {
        let da = TUA.start + 8 * k as u32;
        numero(da..da + 8)
    });
    Sfida { boss: numero(BOSS), grado: numero(GRADO), colosseo: c(COLOSSEO), tua }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Visto {
    /// Premuto Avvia nell'arena.
    partita: bool,
    arena: bool,
    spedizione: bool,
    salto: bool,
    boss: bool,
}
/// Fase e messaggio per la finestra.
fn racconta(v: Visto) -> (&'static str, &'static str) {
    match v {
        Visto { spedizione: true, arena: true, boss: true, .. } => ("dal_boss", ""),
        Visto { spedizione: true, arena: true, .. } => ("in_viaggio", ""),
        _ => ("pronta", ""),
    }
}
fn testo(v: Visto) -> String {
    let (fase, m) = racconta(v);
    format!("{{ \"versione\": 1, \"fase\": \"{fase}\", \"messaggio\": \"{m}\", \"ospite\": null }}\n")
}
fn scrivi_stato(t: &str) -> std::io::Result<()> {
    let c = arena_dati::cartella().ok_or(std::io::ErrorKind::NotFound)?;
    let tmp = c.join("stato.json.tmp");
    std::fs::write(&tmp, t)?;
    std::fs::rename(tmp, c.join("stato.json"))
}
static PARTITA: AtomicBool = AtomicBool::new(false);
/// Come `PARTITA`, ma resta anche mentre la spedizione si chiude: cambia solo alla partenza dopo.
static ULTIMA: AtomicBool = AtomicBool::new(false);
/// La spedizione che parte, o si gioca, e' in solitaria.
static SOLI: AtomicBool = AtomicBool::new(false);
/// Da soli: cosa cambia i boss dei piani sopra il primo da una partenza all'altra.
static SORTE: AtomicU8 = AtomicU8::new(0);
static PRONTO: AtomicBool = AtomicBool::new(false);
/// Si sta partendo per una spedizione: da qui il Signore che chiude la Boss Rush non si deve piu' leggere da nessuna parte.
static IN_PARTENZA: AtomicBool = AtomicBool::new(false);
/// Le spedizioni fra cui si cercano compagni.
static CERCATI: Mutex<Vec<u32>> = Mutex::new(vec![]);
static SCELTA: Mutex<Option<Mia>> = Mutex::new(None);
/// Il salto c'e': senza, dal bottone dell'arena partirebbe una spedizione normale.
pub fn pronto() -> bool {
    cfg!(test) || PRONTO.load(SeqCst)
}
/// Premuto Avvia: sceglie il boss se e' casuale e lo mette al suo posto. L'errore si mostra e non si parte.
pub fn prepara(s: &Scelta, c: &Catalogo) -> Result<(), String> {
    if spedizioni::in_squadra() && crate::amici::versioni_diverse() {
        return Err("In squadra c'è chi ha un'altra versione della mod: aggiornate tutti all'ultima, se no vedete boss diversi".into());
    }
    if s.rush {
        return prepara_rush(s, c);
    }
    if s.segue && spedizioni::da_solo() {
        return Err("Sei da solo: nessun compagno può scegliere il boss".into());
    }
    if spedizioni::decide_il_capo() {
        // il boss salvato qui non conta: non deve neanche impedire di essere pronti
        scrivi("[motore] boss e difficolta' li sceglie il capo della squadra");
        *SCELTA.lock().unwrap() = None;
        regole::reliquie(s.sei_reliquie);
        return Ok(());
    }
    if s.segue && spedizioni::in_squadra() {
        // gli altri premono solo "Pronto" e la loro scelta non arriva: uscirebbe un boss a caso
        return Err("In squadra il boss lo scegli tu, che sei il capo".into());
    }
    let v = scegli(s, c, |r| cfg!(test) || spedizioni::nella_lista(r))?;
    let mai = |e: String| {
        scrivi(&format!("[motore] boss {} non preparato: {e}", v.id));
        "Non riesco a mettere questo boss nel Colosseo".to_string()
    };
    if matches!(v.dove, Dove::Colosseo(..)) && !cfg!(test) {
        boss::prepara(v).map_err(mai)?;
    }
    let mia = Mia::da(v, s.difficolta, s.segue, c);
    scrivi(&format!("[motore] scelto {} ({}), {mia:?}", c.nome_boss(Some(v.id)), v.id));
    *SCELTA.lock().unwrap() = Some(mia);
    regole::reliquie(s.sei_reliquie);
    Ok(())
}
/// Due giorni da tre boss e poi il Signore della Notte; il giorno 1 e' quello scelto, o a sorte. In gruppo vale quella di chi
/// ospita. Livello e armi non si scelgono: si comincia con quelle del personaggio e si cresce fra un boss e l'altro.
fn prepara_rush(s: &Scelta, c: &Catalogo) -> Result<(), String> {
    // la difficolta' e' il grado della Penombra di chi ospita: nel gruppo viaggia insieme ai boss
    let mia = quale_rush(s, c, penombra::leggi().grado() as usize)?;
    if !cfg!(test) {
        mia.sfida.serie(spedizioni::da_solo()).ok_or("serie sconosciuta".into()).and_then(|t| boss::prepara_rush(&t)).map_err(|e| {
            scrivi(&format!("[motore] Boss Rush non preparato: {e}"));
            "La Boss Rush non è installata: riavvia l'installatore"
        })?;
    }
    scrivi(&format!("[motore] Boss Rush, {mia:?}"));
    *SCELTA.lock().unwrap() = Some(mia);
    regole::reliquie(s.sei_reliquie);
    Ok(())
}
/// Riga del Signore e interruttore che il gioco accende quando lo si e' battuto. La prima vittoria su questi due porta chi gioca
/// nel finale della storia: nella Boss Rush escono solo dopo, se no la chiuderebbero male e si mangerebbero il finale.
const FINALI: [(u32, u32); 2] = [(7, 160), (9, 162)];
fn apre_il_finale(riga: u32, acceso: impl Fn(u32) -> bool) -> bool {
    FINALI.iter().any(|(r, battuto)| *r == riga && !acceso(*battuto))
}
fn quale_rush(s: &Scelta, c: &Catalogo, profondita: usize) -> Result<Mia, String> {
    let scelti = if s.serie == Quale::Tua { s.tua } else { [None; 3] };
    let grado = grado_di(profondita, c);
    let (g, soli) = (leggi(rva(GESTORE)), spedizioni::da_solo());
    let aperti = |r| cfg!(test) || spedizioni::nella_lista(r) && !apre_il_finale(r, |n| acceso(g, n) == Some(true));
    let (tua, signore, sorte) = boss::partita(scelti, grado, aperti, !cfg!(test) && boss::si_fa_nella_torre(!soli), soli)?;
    SORTE.store(sorte, SeqCst);
    Ok(Mia::rush(tua, signore, profondita, c))
}
/// Il boss scelto, o uno a caso fra quelli che si possono affrontare.
fn scegli(s: &Scelta, c: &Catalogo, aperta: impl Fn(u32) -> bool) -> Result<&'static boss::Voce, String> {
    let si_puo = |v: &boss::Voce| !matches!(v.dove, Dove::SuaArena(r) if !aperta(r));
    if let Some(b) = s.boss {
        let v = boss::cerca(b).ok_or("Questo boss non è ancora pronto")?;
        return if si_puo(v) { Ok(v) } else { Err("Questa spedizione non l'hai ancora sbloccata nel gioco".into()) };
    }
    let v: Vec<_> = c.boss.iter().filter(|b| b.pronto && b.difficolta.contains(&s.difficolta)).filter_map(|b| boss::cerca(b.id)).filter(|v| si_puo(v)).collect();
    v.get(boss::a_caso(v.len())).copied().ok_or("Nessun boss è ancora pronto".into())
}
/// La scelta del compagno di prova, col suo nome: a caso, ma di un altro tipo e se si puo' di un'altra difficolta'.
pub fn altra(s: &Scelta, c: &Catalogo) -> Option<(Mia, String)> {
    if s.rush {
        let d = 1 + (penombra::leggi().grado() == 1) as usize;
        let tua = boss::sorteggia([None; 3], grado_di(d, c), &s.tua.iter().flatten().copied().collect::<Vec<_>>())?;
        let signore = boss::signore(grado_di(d, c), |r| cfg!(test) || spedizioni::nella_lista(r))?;
        return Some((Mia::rush(tua, signore, d, c), format!("{} (Boss Rush), {}", c.nome_boss(Some(signore.id)), c.difficolta[d].1)));
    }
    let colosseo = |v: &boss::Voce| matches!(v.dove, Dove::Colosseo(..));
    let mio = s.boss.and_then(boss::cerca).map(colosseo);
    let si_puo = |v: &boss::Voce| !matches!(v.dove, Dove::SuaArena(r) if !cfg!(test) && !spedizioni::nella_lista(r));
    let v: Vec<_> = c.boss.iter().filter(|b| b.pronto).filter_map(|b| Some((b, boss::cerca(b.id)?))).filter(|(_, v)| si_puo(v) && mio != Some(colosseo(v))).collect();
    let (b, voce) = v.get(boss::a_caso(v.len()))?;
    let d = b.difficolta.iter().copied().find(|d| *d != s.difficolta).unwrap_or(b.difficolta[0]);
    Some((Mia::da(voce, d, false, c), format!("{}, {}", c.nome_boss(Some(b.id)), c.difficolta[d].1)))
}
/// Quali spedizioni cercare fra quelle aperte. `cercando` compagni tutte: ci si trova qualunque boss si sia scelto, poi
/// vale quello di chi ospita (`voluta`). Senza cercare quella del boss; per il Colosseo una qualsiasi, quindi la prima.
pub fn bersagli(aperte: &[u32], cercando: bool) -> Vec<u32> {
    let m = *SCELTA.lock().unwrap();
    quali(aperte, cercando || m.is_some_and(|m| m.segue), m.and_then(|m| m.riga))
}
/// Cosa si e' scelto, da dire ai compagni: "c" il Colosseo, "r10" la spedizione 10, "b10" una Boss Rush che finisce li', "s" lo sceglie
/// un altro, "" niente arena.
pub fn scelta_da_dire() -> String {
    SCELTA.lock().unwrap().filter(|_| PARTITA.load(SeqCst)).map_or(String::new(), |m| dice(&m))
}
fn dice(m: &Mia) -> String {
    if m.segue { "s".into() } else { m.riga.map_or("c".into(), |r| format!("{}{r}", if m.sfida.colosseo { 'b' } else { 'r' })) }
}
/// La spedizione in cui portare il gruppo, per chi ospita; `None` se va bene una qualsiasi.
pub fn voluta() -> Option<u32> {
    let m = (*SCELTA.lock().unwrap())?;
    match compagno::sua() {
        Some((p, lui)) if p != compagno::Parte::Segue => fra(&lui, &[dice(&m)]),
        Some((_, lui)) => fra(&m, &[dice(&lui)]),
        None if m.segue => fra(&m, &crate::amici::scelte_dei_compagni()),
        None => m.riga,
    }
}
/// Comanda chi ospita. Se lascia scegliere, il primo compagno che ha scelto; se nessuno l'ha fatto, il suo boss a caso.
fn fra(m: &Mia, altri: &[String]) -> Option<u32> {
    let scelte = altri.iter().filter_map(|t| if t == "c" { Some(None) } else { t.strip_prefix(['r', 'b'])?.parse().ok().map(Some) });
    scelte.take(m.segue as usize).next().unwrap_or(m.riga)
}
fn quali(aperte: &[u32], tutte: bool, riga: Option<u32>) -> Vec<u32> {
    if tutte {
        return aperte.to_vec();
    }
    riga.filter(|r| aperte.contains(r)).or(aperte.first().copied()).into_iter().collect()
}
/// Quella scelta qui e' un Boss Rush.
pub fn e_rush() -> bool {
    SCELTA.lock().unwrap().is_some_and(|m| m.sfida.serie(false).is_some())
}
/// Si sta partendo, o si gioca, dal bottone dell'arena.
pub fn verso_l_arena() -> bool {
    PARTITA.load(SeqCst)
}
/// L'ultima spedizione avviata qui viene dal bottone dell'arena, anche mentre si sta chiudendo.
pub fn dall_arena() -> bool {
    ULTIMA.load(SeqCst)
}
/// Si guarda la lista delle spedizioni: non si sta (piu') partendo, e i nomi si devono leggere tutti.
pub fn in_lista() {
    // mentre si cerca il gioco rimette in ordine la lista, sotto: non vuol dire che la si guardi
    if !crate::online::in_corso() && IN_PARTENZA.swap(false, SeqCst) {
        ignoto::metti(&[]);
    }
}
/// Le righe dei Signori che chiuderebbero la Boss Rush che sta partendo: del mio e di quelli scelti dai compagni, perche' chi ospita
/// non si sa ancora.
fn signori_in_partenza(mia: Option<Mia>, compagni: &[String]) -> Vec<u32> {
    let mio = mia.filter(|m| m.sfida.colosseo && !m.segue).and_then(|m| m.riga);
    // la ricerca con altri guarda tutte le spedizioni, e in alto ne fa vedere una: si nascondono tutte
    let tutti = if mio.is_some() { CERCATI.lock().unwrap().clone() } else { vec![] };
    mio.into_iter().chain(tutti).chain(compagni.iter().filter_map(|t| t.strip_prefix('b')?.parse().ok())).collect()
}
/// La spedizione che sta per partire e' quella dell'arena, o una normale.
pub fn parte(arena: bool, soli: bool, cercati: Vec<u32>) {
    *CERCATI.lock().unwrap() = if arena { cercati } else { vec![] };
    IN_PARTENZA.store(true, SeqCst);
    SOLI.store(soli, SeqCst);
    ULTIMA.store(arena, SeqCst);
    buio::metti(!arena);
    if PARTITA.swap(arena, SeqCst) != arena {
        scrivi(&format!("[motore] prossima spedizione: {}", if arena { "arena" } else { "normale" }));
    }
    // subito, non al prossimo giro: la schermata della ricerca legge nome e simbolo una volta sola
    if arena {
        ignoto::metti(&signori_in_partenza(*SCELTA.lock().unwrap(), &if soli { vec![] } else { crate::amici::scelte_dei_compagni() }));
    }
}
/// Cosa si e' gia' fatto in questa spedizione.
#[derive(Default)]
struct Fatto {
    visto: Option<Visto>,
    sfida: Option<Sfida>,
    consegnato: bool,
    respawn: bool,
    /// Boss Rush: per quanti boss caduti si sono gia' date le rune.
    caduti: usize,
}
/// Cosa fare degli interruttori del gruppo quando non si e' partiti dal bottone dell'arena.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Gruppo {
    /// Resti di un'arena di prima.
    Spegni,
    /// Forse li sta accendendo un compagno, un pezzo alla volta: `ARENA` arriva per ultimo.
    Aspetta,
    /// Un compagno porta tutti nell'arena: succede a chi in squadra ha premuto solo "Pronto".
    Segui,
}
fn del_compagno(soli: bool, spedizione: bool, arena: bool) -> Gruppo {
    match (soli || !spedizione, arena) {
        (true, _) => Gruppo::Spegni,
        (_, false) => Gruppo::Aspetta,
        _ => Gruppo::Segui,
    }
}
/// Da qui in poi e' come essere partiti dall'arena, ma boss e difficolta' sono del compagno.
fn segui() {
    scrivi(&format!("[motore] un compagno porta la squadra nell'arena{}", if crate::amici::versioni_diverse() { ", ma ha un'altra versione: si vedranno cose diverse" } else { "" }));
    *SCELTA.lock().unwrap() = None;
    if let Some(c) = la_mia() {
        regole::reliquie(c.sei_reliquie);
    }
    ULTIMA.store(true, SeqCst);
    PARTITA.store(true, SeqCst);
}
/// Una spedizione normale non deve trovare niente di acceso da un'arena di prima: a fine giorno 3 porterebbe al Colosseo.
/// Gli interruttori che usa anche il gioco non si toccano.
fn spegni_gruppo(g: usize) {
    for n in [ARENA, COLOSSEO].into_iter().chain(BOSS).chain(GRADO).chain(CADUTI).chain([TREGUA]).chain(TUA).chain(ALTARI).chain(INVASIONI) {
        if acceso(g, n) == Some(true) && metti(g, n, false) {
            scrivi(&format!("[motore] spento {n}, rimasto da un'arena"));
        }
    }
}
/// Tiene gli interruttori come devono stare. `MENU` si accende solo quando gli altri erano gia' tutti giusti: il gioco li
/// azzera fra una spedizione e l'altra, e gli eventi appena lo vedono acceso leggono il resto.
fn accendi(g: usize, voluta: Option<Mia>) {
    let mut giusti = true;
    for (n, si) in da_accendere(voluta) {
        if acceso(g, n) != Some(si) {
            giusti = false;
            metti(g, n, si);
        }
    }
    let si = voluta.is_some() && giusti;
    if acceso(g, MENU).is_some_and(|x| x != si) {
        metti(g, MENU, si);
    }
}
/// Quello che fa il gioco sul PC di chi decide: la sua sfida vale per tutto il gruppo. `ARENA` si accende per ultimo.
fn accendi_gruppo(g: usize, s: Sfida) {
    let mut giusti = true;
    for (n, si) in bit(s.boss, BOSS).chain(bit(s.grado, GRADO)).chain(bit_tua(s.tua, TUA)).chain([(COLOSSEO, s.colosseo)]) {
        if acceso(g, n) != Some(si) {
            giusti = false;
            metti(g, n, si);
        }
    }
    if giusti && metti(g, ARENA, true) {
        scrivi(&format!("[prova] il compagno di prova ha deciso per tutti: {s:?}"));
    }
}
fn passo(fatto: &mut Fatto) {
    let g = leggi(rva(GESTORE));
    let c = |n| g != 0 && acceso(g, n) == Some(true);
    // vale per una spedizione sola: tornati indietro si riparte da una normale
    if fatto.visto.is_some_and(|p| p.spedizione) && !c(SPEDIZIONE) {
        PARTITA.store(false, SeqCst);
        IN_PARTENZA.store(false, SeqCst);
        *SCELTA.lock().unwrap() = None;
        consegna::lascia_stare();
        compagno::finisci();
        penombra::fuori();
        *fatto = Fatto { visto: fatto.visto, ..Default::default() };
    }
    if g != 0 && !PARTITA.load(SeqCst) {
        match del_compagno(SOLI.load(SeqCst), c(SPEDIZIONE), c(ARENA)) {
            Gruppo::Spegni => spegni_gruppo(g),
            Gruppo::Aspetta => {}
            Gruppo::Segui => segui(),
        }
    }
    let partita = PARTITA.load(SeqCst);
    if g != 0 {
        let mia = SCELTA.lock().unwrap().filter(|_| partita);
        let lascio = mia.is_some_and(|m| m.segue);
        // se decide il compagno di prova, qui si aspetta lui come si aspetterebbe chi ospita
        let aspetta = compagno::sua().is_some_and(|(p, _)| compagno::decide(p, lascio));
        accendi(g, mia.map(|m| Mia { segue: m.segue || aspetta, ..m }));
        if let Some(s) = compagno::dice_al_gruppo(c(SPEDIZIONE), lascio).filter(|_| !c(ARENA)) {
            accendi_gruppo(g, s);
        }
    }
    let v = Visto { partita, arena: c(ARENA), spedizione: c(SPEDIZIONE), salto: c(SALTO), boss: c(DAL_BOSS) };
    let dentro = v.arena && v.spedizione;
    if dentro {
        buio::metti(false);
    } else if v.spedizione && !v.partita {
        // una spedizione normale cominciata senza passare dalla lista
        buio::metti(true);
    }
    // per tutti vale la sfida di chi ospita, che puo' arrivare un pezzo alla volta
    let sfida = dentro.then(|| del_gruppo(c));
    if sfida != fatto.sfida {
        fatto.sfida = sfida;
        grado::metti(sfida.map_or(0, |s| s.grado));
        if let Some(s) = sfida {
            let b = boss::col_numero(s.boss);
            if let Some(t) = s.serie(SOLI.load(SeqCst)) {
                if let Err(e) = boss::prepara_rush(&t) {
                    scrivi(&format!("[motore] Boss Rush non preparato: {e}"));
                }
            }
            scrivi(&format!("[motore] sfida del gruppo: {s:?}, boss {:?}", b.map(|b| b.id)));
            if let Some(Err(e)) = b.filter(|b| s.colosseo && matches!(b.dove, Dove::Colosseo(..))).map(boss::prepara) {
                scrivi(&format!("[motore] boss non preparato: {e}"));
            }
        }
    }
    let serie = sfida.and_then(|s| s.serie(SOLI.load(SeqCst)));
    let quanti = serie.as_ref().map_or(0, |v| v.len());
    let rush = quanti > 0;
    if dentro && !fatto.consegnato && c(DAVANTI) {
        fatto.consegnato = true;
        if let Some(t) = &serie {
            // anche quelli decisi da un compagno contano fra i gia' visti
            boss::ricorda(t.iter().map(|v| v.id).chain(sfida.and_then(|s| boss::col_numero(s.boss)).map(|b| b.id)).collect());
        }
        match la_mia() {
            Some(c) => {
                fatto.respawn = c.respawn;
                consegna::chiedi(if rush { consegna::Consegna::rush(quanti, 0, 0, c.sei_reliquie) } else { c })
            }
            None => scrivi("[motore] catalogo dell'arena non leggibile: niente armi"),
        }
    }
    // dopo ogni boss: le rune da spendere alla grazia o dal mercante, e un'ampolla in piu'
    let caduti = CADUTI.iter().take(quanti).filter(|n| c(**n)).count();
    // chi non e' un boss vero nella sua mappa torna indietro dopo pochi metri: qui no
    // il Signore della fine resta una sorpresa
    let signore = || sfida.and_then(|s| boss::col_numero(s.boss)).and_then(|v| if let Dove::SuaArena(r) = v.dove { Some(r) } else { None });
    let nascosti = match sfida {
        Some(_) => signore().filter(|_| rush && caduti < quanti).into_iter().collect(),
        None if IN_PARTENZA.load(SeqCst) || crate::online::in_corso() || v.spedizione => signori_in_partenza(SCELTA.lock().unwrap().filter(|_| partita), &if SOLI.load(SeqCst) { vec![] } else { crate::amici::scelte_dei_compagni() }),
        None => vec![],
    };
    ignoto::metti(&nascosti);
    let da_solo = || sfida.filter(|s| s.colosseo).and_then(|s| boss::col_numero(s.boss)).map(|v| vec![v]);
    let menti: Option<Vec<i32>> = serie.clone().or_else(da_solo).map(|v| {
        v.iter().filter_map(|v| if let Dove::Colosseo(_, mente, _) = v.dove { Some(mente) } else { None }).chain(evocatori::menti(&v)).chain(guinzaglio::SPIRITI).chain(crate::invasori::menti()).collect()
    });
    guinzaglio::metti(menti.as_deref(), quanti == boss::NELLA_TORRE);
    crate::mercante::metti(serie.as_ref().filter(|v| v.len() == boss::NELLA_TORRE && fatto.consegnato).map(|v| boss::seme(v)));
    let schede: Option<Vec<i32>> = serie.map(|v| v.iter().filter_map(|v| if let Dove::Colosseo(_, _, scheda) = v.dove { Some(scheda) } else { None }).collect());
    premi::metti(schede.as_deref().map(|s| (s, caduti)));
    tregua::metti((rush && fatto.consegnato).then(|| c(TREGUA)));
    if let Some(s) = sfida.filter(|_| rush && fatto.consegnato) {
        penombra::segui(s.grado, caduti);
    }
    if dentro && rush && fatto.consegnato && caduti > fatto.caduti {
        fatto.caduti = caduti;
        scrivi(&format!("[motore] Boss Rush: boss caduti {caduti}"));
        let trovate = ALTARI.iter().filter(|n| c(**n)).count() as u8;
        consegna::chiedi(consegna::Consegna::rush(quanti, caduti, trovate, false));
    }
    // solo in arena: nella Boss Rush mai, nemmeno se sono rimaste accese
    consegna::rialza(dentro && fatto.respawn && !rush);
    if fatto.visto != Some(v) {
        scrivi(&format!("[motore] {v:?}, interruttore del menu {:?}", acceso(g, MENU)));
        if fatto.visto.is_none_or(|p| racconta(p) != racconta(v)) {
            if let Err(e) = scrivi_stato(&testo(v)) {
                scrivi(&format!("[motore] stato non scritto: {e}"));
            }
        }
        fatto.visto = Some(v);
    }
}
/// Livello e armi scelti su questo PC. Chi non ha mai scelto sale al livello massimo e tiene le armi di partenza.
fn la_mia() -> Option<consegna::Consegna> {
    let c = Catalogo::del_gioco(&arena_dati::leggi_file("catalogo.json")?)?;
    let s = arena_dati::leggi_file("scelta.json").and_then(|t| Scelta::da(&t, &c)).unwrap_or_else(|| Scelta::vuota(&c));
    Some(consegna::Consegna::da(&s, &c))
}
fn menu() -> Result<(), String> {
    crate::trucchi::installa().map_err(|e| format!("[F9] mod menu non disponibile: {e}"))
}
/// L'arena parte solo se ci sono gli eventi del salto e il codice del gioco e' quello previsto.
pub fn avvia() -> Result<(), String> {
    let eventi = cartella_dll().and_then(|c| Some(c.parent()?.join("mod/event/m12_00_00_00.emevd.dcx")));
    if !eventi.is_some_and(|p| p.is_file()) {
        // senza l'arena il mod menu resta: gli basta sapere se si e' da soli, e lo dice `parte`
        menu()?;
        std::thread::spawn(|| loop {
            crate::trucchi::metti(!SOLI.load(SeqCst));
            online::guarda();
            std::thread::sleep(Duration::from_millis(250));
        });
        scrivi("[motore] eventi dell'arena non installati: acceso solo il mod menu");
        return Ok(());
    }
    controlla(0x60d335, &[0x44, 0x8b, 0x49, 0x1c, 0x44, 0x8b, 0xd2, 0x33])?;
    consegna::installa().map_err(|e| format!("consegna: {e}"))?;
    grado::installa().map_err(|e| format!("difficolta': {e}"))?;
    regole::installa().map_err(|e| format!("regole: {e}"))?;
    tregua::installa().map_err(|e| format!("grazia: {e}"))?;
    if let Err(e) = menu() {
        scrivi(&e);
    }
    std::thread::spawn(|| {
        let mut fatto = Fatto::default();
        loop {
            passo(&mut fatto);
            crate::trucchi::metti(!SOLI.load(SeqCst));
            online::guarda();
            crate::spedizioni::guarda();
            std::thread::sleep(Duration::from_millis(250));
        }
    });
    PRONTO.store(true, SeqCst);
    scrivi("[motore] pronto: il salto dal boss lo comanda il menu Arena");
    Ok(())
}

#[cfg(test)]
mod prove {
    use super::*;
    /// Alla partenza si nascondono i Signori di tutte le Boss Rush del gruppo, e nessun altro.
    #[test]
    fn signori_nascosti() {
        let mia = |colosseo, segue, riga| Some(Mia { sfida: Sfida { colosseo, ..Default::default() }, segue, riga });
        let detti = ["c", "r3", "b12", "s", "bx"].map(String::from);
        assert_eq!(signori_in_partenza(mia(true, false, Some(7)), &detti), [7, 12]);
        assert_eq!(signori_in_partenza(mia(false, false, Some(7)), &[]), [0u32; 0]);
        assert_eq!((signori_in_partenza(mia(true, false, None), &detti), signori_in_partenza(None, &[dice(&mia(true, false, Some(4)).unwrap())])), (vec![12], vec![4]));
        // cercando compagni il gioco guarda tutte le spedizioni: nascoste tutte, ma solo per la Boss Rush
        *CERCATI.lock().unwrap() = vec![7, 9];
        assert_eq!((signori_in_partenza(mia(true, false, Some(7)), &[]), signori_in_partenza(mia(false, false, Some(7)), &[])), (vec![7, 7, 9], vec![]));
        CERCATI.lock().unwrap().clear();
        assert_eq!(fra(&mia(false, true, Some(1)).unwrap(), &["b9".into()]), Some(9));
    }
    /// Gestore finto: testa e due blocchi, uno nella zona comune e uno per conto suo.
    #[test]
    fn interruttori() {
        let mut m = vec![0usize; 0x400];
        let b = m.as_mut_ptr() as usize;
        let (testa, sette, nove, zona, suo) = (b + 0x100, b + 0x200, b + 0x300, b + 0x800, b + 0x1000);
        let w = |a: usize, v: usize| unsafe { (a as *mut usize).write(v) };
        w(b + 0x18, 1000 << 32);
        w(b + 0x20, 125);
        w(b + 0x28, zona);
        w(b + 0x38, testa);
        w(testa + 8, sette);
        w(testa + 0x18, 1 << 8);
        for (n, k, t, d, s) in [(sette, 7, 1, 1, testa), (nove, 9, 2, suo, testa)] {
            w(n, s);
            w(n + 0x10, testa);
            w(n + 0x20, k);
            w(n + 0x28, t);
            w(n + 0x30, d);
        }
        w(sette + 0x10, nove);
        assert_eq!(posto(b, 7500), Some((zona + 125 + 62, 3)));
        assert_eq!(posto(b, 9052), Some((suo + 6, 3)));
        assert_eq!((posto(b, 8000), posto(b, 10_000), posto(b, 0)), (None, None, None));
        assert!(metti(b, 7566, true) && metti(b, MENU, true));
        assert_eq!((acceso(b, MENU), acceso(b, 7559), acceso(b, 7566), acceso(b, 8000)), (Some(true), Some(false), Some(true), None));
        assert!(metti(b, MENU, false) && acceso(b, 7566) == Some(true) && acceso(b, MENU) == Some(false) && metti(b, 7566, false));
        assert_eq!(posto(0, 7500), None);
        // quelli scritti dal gioco stanno in altri byte
        let miei: Vec<u32> = da_accendere(None).into_iter().map(|x| x.0).chain([MENU]).collect();
        let suoi: Vec<u32> = [ARENA, COLOSSEO, DAVANTI, SPEDIZIONE, SALTO, DAL_BOSS, TREGUA].into_iter().chain(ALTARI).chain(INVASIONI).chain(CADUTI).chain(BOSS).chain(GRADO).chain(TUA).collect();
        assert!(miei.iter().all(|a| suoi.iter().all(|b| a / 8 != b / 8)) && miei.len() == 38);

        // MENU per ultimo, un giro dopo gli altri; se il gioco azzera tutto si ricomincia da capo
        let s = Sfida { boss: 0b1010_0101, grado: 5, colosseo: true, tua: [1, 0b1000_0010, 214] };
        let mia = Some(Mia { sfida: s, segue: true, riga: None });
        let visti = |n: u32| acceso(b, n) == Some(true);
        for _ in 0..2 {
            accendi(b, mia);
            assert!(!visti(MENU) && visti(MENU_SEGUE) && visti(MENU_COLOSSEO) && visti(7576) && !visti(7577) && visti(7583) && visti(7562) && !visti(7563));
            accendi(b, mia);
            assert!(visti(MENU));
            // gli eventi copiano quelli di chi ospita su quelli del gruppo
            for (da, a) in MENU_BOSS.zip(BOSS).chain(MENU_GRADO.zip(GRADO)).chain(MENU_TUA.zip(TUA)).chain([(MENU_COLOSSEO, COLOSSEO)]) {
                metti(b, a, visti(da));
            }
            assert_eq!(del_gruppo(visti), s);
            (0..125).for_each(|k| unsafe { ((zona + 125 + k) as *mut u8).write(0) });
        }
        accendi(b, mia);
        accendi(b, mia);
        accendi(b, None);
        assert!(!miei.iter().any(|n| visti(*n)));

        // il compagno di prova decide per il gruppo: prima la sfida, un giro dopo l'arena
        accendi_gruppo(b, s);
        assert!(!visti(ARENA) && del_gruppo(visti) == s);
        accendi_gruppo(b, s);
        assert!(visti(ARENA) && !visti(MENU));

        // in una spedizione normale si spegne quello dell'arena e si lascia quello del gioco
        suoi.iter().for_each(|n| assert!(metti(b, *n, true)));
        spegni_gruppo(b);
        let restano: Vec<u32> = suoi.iter().copied().filter(|n| visti(*n)).collect();
        assert_eq!(restano, [DAVANTI, SPEDIZIONE, SALTO, DAL_BOSS]);
    }
    /// Comanda chi ospita, anche se gli altri hanno scelto altro; "Lo sceglie un compagno" passa la mano.
    #[test]
    fn comanda_chi_ospita() {
        let m = |segue, riga| Mia { sfida: Sfida { boss: 1, ..Default::default() }, segue, riga };
        let t = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!([m(false, Some(10)), m(false, None), m(true, Some(3))].map(|m| dice(&m)), ["r10", "c", "s"]);
        for altri in [t(&[]), t(&["r4"]), t(&["c", "r4"])] {
            assert_eq!((fra(&m(false, Some(10)), &altri), fra(&m(false, None), &altri)), (Some(10), None));
        }
        let lascia = m(true, Some(3));
        assert_eq!([t(&["r4"]), t(&["s", "r12"]), t(&["c", "r4"])].map(|a| fra(&lascia, &a)), [Some(4), Some(12), None]);
        // nessuno ha scelto, o arriva qualcosa di strano: il suo a caso
        assert_eq!([t(&[]), t(&["s"]), t(&["r", "rx", "boh", "r-1"])].map(|a| fra(&lascia, &a)), [Some(3); 3]);
    }
    /// Chi preme solo "Pronto" va dove lo porta il capo; da soli e alla Tavola Rotonda si spengono i resti.
    #[test]
    fn segue_il_capo() {
        for arena in [false, true] {
            assert_eq!([(true, true), (true, false), (false, false)].map(|(soli, sped)| del_compagno(soli, sped, arena)), [Gruppo::Spegni; 3]);
        }
        assert_eq!((del_compagno(false, true, false), del_compagno(false, true, true)), (Gruppo::Aspetta, Gruppo::Segui));
    }
    /// Heolstor e l'ultimo del DLC escono nella Boss Rush solo dopo averli battuti nella storia; gli altri sempre.
    #[test]
    fn finale_della_storia() {
        assert!((0..19).all(|r| apre_il_finale(r, |_| false) == [7, 9].contains(&r)) && (0..19).all(|r| !apre_il_finale(r, |_| true)));
        assert!(apre_il_finale(7, |n| n == 162) && !apre_il_finale(7, |n| n == 160));
        assert_eq!([907580001, 907630000].map(|b| boss::cerca(b).unwrap().dove), FINALI.map(|f| Dove::SuaArena(f.0)));
    }
    /// Gli interruttori sono gli stessi che copia lo script degli eventi.
    #[test]
    fn come_negli_eventi() {
        let py = include_str!("../../strumenti/crea_salto_arena.py");
        assert!(py.contains(&format!("MENU, ARENA, SALTO, FINE, DENTRO = {MENU}, {ARENA}, {SALTO}, {DAL_BOSS}, 9052")));
        assert!(py.contains(&format!("MENU_COLOSSEO, COLOSSEO, ARRIVATI, DAVANTI = {MENU_COLOSSEO}, {COLOSSEO}, 7527, {DAVANTI}")));
        assert!(py.contains(&format!("\nSEGUE = {MENU_SEGUE}\n")));
        assert!(py.contains(&format!("COPIE = [({} + k, {} + k) for k in range({})] + [({} + k, {} + k) for k in range({})] + [({} + k, {} + k) for k in range({})]", MENU_BOSS.start, BOSS.start, BOSS.len(), MENU_GRADO.start, GRADO.start, GRADO.len(), MENU_TUA.start, TUA.start, TUA.len())));
        assert!(TUA.len() == 24 && MENU_TUA.len() == 24 && TUA.start % 8 == 0 && MENU_TUA.start % 8 == 0 && BOSS.len() == MENU_BOSS.len() && GRADO.len() == MENU_GRADO.len());
        let py = include_str!("../../strumenti/crea_boss_rush.py");
        assert!(py.contains(&format!("CADUTI = tuple(range({}, {}))\nTREGUA = {TREGUA}\n", CADUTI[0], CADUTI[5] + 1)) && CADUTI[..6].windows(2).all(|x| x[1] == x[0] + 1));
        let py = include_str!("../../strumenti/crea_torre.py");
        assert!(py.contains(&format!("INVASIONI = ({}, {}, {})\n", INVASIONI[0], INVASIONI[1], INVASIONI[2])) && py.contains(&format!("ALTARI, TOCCA = ({}, {}), ", ALTARI[0], ALTARI[1])));
        assert!(py.contains(&format!("CADUTI = (*range({}, {}), {}, {}, {})\nTREGUA = {TREGUA}\n", CADUTI[0], CADUTI[5] + 1, CADUTI[6], CADUTI[7], CADUTI[8])));
        assert!(CADUTI.into_iter().chain([TREGUA]).all(|n| !GRADO.contains(&n) && !BOSS.contains(&n)) && !CADUTI.contains(&TREGUA));
    }
    /// Boss Rush: la serie scelta o una a caso, sempre al Colosseo; le scelte dell'arena non contano, nemmeno se sbagliate.
    #[test]
    fn serie_scelta_o_a_caso() {
        let c = arena_dati::prove::catalogo(true);
        let mut s = Scelta::vuota(&c);
        (s.rush, s.segue) = (true, true);
        let mut visti = std::collections::HashSet::new();
        for _ in 0..200 {
            let m = quale_rush(&s, &c, 3).unwrap();
            assert!(m.sfida.colosseo && m.sfida.grado == 3 && !m.segue && m.riga.is_some() && m.sfida.serie(false).is_some());
            // il Signore della spedizione e' quello che viaggia nel gruppo
            assert_eq!(boss::col_numero(m.sfida.boss).unwrap().dove, Dove::SuaArena(m.riga.unwrap()));
            visti.insert(m.sfida.tua);
        }
        assert!(visti.len() > 180, "ogni partenza una serie diversa: {}", visti.len());
        // il compagno di prova fa la Boss Rush anche lui, ma un'altra serie
        let (lui, nome) = altra(&s, &c).unwrap();
        assert!(lui.sfida.serie(false).is_some() && lui.sfida.grado == 2 && nome.contains("Boss Rush"));
        // la propria serie arriva al gruppo coi suoi tre boss, e quelli a caso si decidono una volta sola
        let (a, b) = (904580600, 904270600);
        (s.serie, s.tua) = (Quale::Tua, [Some(a), Some(b), None]);
        let m = quale_rush(&s, &c, 3).unwrap().sfida;
        let accesi: Vec<u32> = da_accendere(Some(Mia { sfida: m, segue: false, riga: None })).into_iter().filter(|x| x.1).map(|x| x.0).collect();
        let copia = |n: u32| MENU_BOSS.zip(BOSS).chain(MENU_GRADO.zip(GRADO)).chain(MENU_TUA.zip(TUA)).chain([(MENU_COLOSSEO, COLOSSEO)]).any(|(da, a)| a == n && accesi.contains(&da));
        assert_eq!(del_gruppo(copia), m);
        let t = del_gruppo(copia).serie(false).unwrap();
        assert!(t[0].id == a && t[1].id == b && t[2].id != a && t[2].id != b);
        assert!(altra(&s, &c).unwrap().0.sfida.serie(false).is_some());
        // un Signore della Notte da solo, senza Colosseo, resta un'arena
        assert!(Mia::da(boss::cerca(907500000).unwrap(), 0, false, &c).sfida.serie(false).is_none());
        s.tua[1] = Some(907500000);
        assert!(quale_rush(&s, &c, 3).is_err());
    }
    #[test]
    fn boss_scelto_o_a_caso() {
        let c = arena_dati::prove::catalogo(true);
        let mut s = Scelta::vuota(&c);
        s.boss = Some(907500000);
        assert_eq!(scegli(&s, &c, |r| r == 0).unwrap().dove, Dove::SuaArena(0));
        assert!(scegli(&s, &c, |r| r != 0).unwrap_err().contains("sbloccata"));
        s.boss = Some(902500300);
        assert!(matches!(scegli(&s, &c, |_| false).unwrap().dove, Dove::Colosseo("c2500", ..)));
        // a caso: mai una spedizione chiusa
        s.boss = None;
        assert!((0..300).all(|_| matches!(scegli(&s, &c, |_| false).unwrap().dove, Dove::Colosseo(..))));
        assert!((0..300).any(|_| matches!(scegli(&s, &c, |_| true).unwrap().dove, Dove::SuaArena(_))));
        assert!(scegli(&s, &arena_dati::prove::catalogo(false), |_| true).is_err());
        // chi segue va bene con tutte; il Signore della Notte solo con la sua; il Colosseo sempre con la prima
        let aperte = [0, 1, 7, 12];
        assert_eq!((quali(&aperte, true, None), quali(&aperte, false, Some(7)), quali(&aperte, false, None)), (aperte.to_vec(), vec![7], vec![0]));
        assert_eq!((quali(&aperte, false, Some(3)), quali(&[], true, None)), (vec![0], vec![]));
    }
    #[test]
    fn fasi() {
        let v = |partita, arena, spedizione, salto, boss| Visto { partita, arena, spedizione, salto, boss };
        let f = |x| arena_dati::Motore::da(&testo(x)).unwrap().fase;
        assert_eq!(f(v(false, false, false, false, false)), "pronta");
        assert_eq!(f(v(true, false, false, false, false)), "pronta");
        assert_eq!(f(v(false, true, true, false, false)), "in_viaggio", "anche per chi segue chi ospita");
        assert_eq!(f(v(true, true, true, true, true)), "dal_boss");
        // giorno 3 normale: niente arena
        assert_eq!(f(v(false, false, true, true, true)), "pronta");
    }
}
