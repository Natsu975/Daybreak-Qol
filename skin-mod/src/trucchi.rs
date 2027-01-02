//! Mod menu (Ctrl+Alt+F9), dentro una spedizione qualsiasi, da soli o in gruppo: cinque pagine di trucchi. Si parte sempre con tutto normale
//! e niente viene salvato: chiuso il gioco non resta niente.
//! Funzioni e indirizzi vengono da "Nightreign Tool" di Recycle (licenza MIT, vedi LICENZE-DI-ALTRI.md), riscritti qui dentro.
//! Volo e no clip toccano la fisica del personaggio un fotogramma per volta, con interruttori che il gioco rimette a zero da solo.
use crate::{azione, comando::Comando, finestra::{self, *}, fuoco, gioco::*, lista::Riquadro, scrivi, suoni, tabelle, tasti};
use std::{
    ffi::c_void,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst}, Mutex},
    time::{Duration, Instant},
};

/// Una riga del menu. Le voci da `azioni` in poi si fanno e basta; prima se ne sceglie una, o quante si vuole se `tante`.
struct Riga {
    nome: &'static str,
    cosa: &'static str,
    voci: &'static [&'static str],
    tante: bool,
    azioni: usize,
    normale: u8,
}
const fn una(nome: &'static str, cosa: &'static str, normale: u8, voci: &'static [&'static str]) -> Riga {
    Riga { nome, cosa, voci, tante: false, azioni: voci.len(), normale }
}
const fn tante(nome: &'static str, cosa: &'static str, voci: &'static [&'static str]) -> Riga {
    Riga { nome, cosa, voci, tante: true, azioni: voci.len(), normale: 0 }
}
const fn subito(nome: &'static str, cosa: &'static str, voci: &'static [&'static str]) -> Riga {
    Riga { nome, cosa, voci, tante: false, azioni: 0, normale: 0 }
}
/// Pagina e riga.
type Posto = (usize, usize);
const DANNI: Posto = (0, 0);
const DIFESE: Posto = (0, 1);
const PROTEZIONI: Posto = (0, 2);
const INFINITI: Posto = (0, 3);
const SUBITO: Posto = (0, 4);
const NOTANO: Posto = (1, 0);
const FERMI: Posto = (1, 1);
const RESISTONO: Posto = (1, 2);
const VICINI: Posto = (1, 3);
const BERSAGLIO: usize = 2;
const VITA: Posto = (BERSAGLIO, 0);
const BLOCCATO: Posto = (BERSAGLIO, 1);
const SUA_VELOCITA: Posto = (BERSAGLIO, 2);
const MOTO: Posto = (3, 0);
const IN_ARIA: Posto = (3, 1);
const VELOCITA: Posto = (3, 2);
const POSIZIONE_1: Posto = (3, 3);
const POSIZIONE_2: Posto = (3, 4);
const GIOCO: Posto = (4, 0);
const CERCHIO: Posto = (4, 1);
const DISTANZA: Posto = (4, 2);
const CAMPO: Posto = (4, 3);
const CAMERA: Posto = (4, 4);
const TOLTI: Posto = (4, 5);
const PAGINE: [(&str, &[Riga]); 5] = [
    ("Giocatore", &[
        una("Danni che fai", "Armi, abilità e incantesimi", 0, &["Normali", "x2", "x5", "x10", "Un colpo"]),
        una("Danni che prendi", "Quanto ti fanno male i colpi", 0, &["Normali", "Metà", "Un quinto", "Un decimo", "Nessuno"]),
        tante("Protezioni", "Morte, colpi, veleno e simili, rune perse", &["Non muori", "Intoccabile", "Niente stati", "Rune salve"]),
        tante("Non finiscono mai", "Quello che resta sempre pieno o pronto", &["Stamina", "PA", "Oggetti", "Abilità", "Arte suprema"]),
        subito("Subito", "L'ultimo spegne tutto quello che hai acceso", &["PV pieni", "PA pieni", "Ampolle", "Tutto normale"]),
    ]),
    ("Nemici", &[
        tante("Non ti notano", "Se non ti notano non ti attaccano", &["Vista", "Udito"]),
        tante("Tutti fermi", "Cosa smettono di fare tutti i nemici", &["Attacchi", "Movimento", "Tutto"]),
        tante("Resistono", "Per provare le armi senza ucciderli", &["Non muoiono", "Senza danni", "Intoccabili"]),
        subito("Subito", "I boss all'aperto solo entro 100 metri", &["Uccidi vicini"]),
    ]),
    ("Bersaglio", &[
        subito("La sua vita", "Uccidi funziona anche coi boss", &["Uccidi", "Metà", "Piena"]),
        tante("Bloccato", "Cosa non può fare o subire", &["Attacchi", "Movimento", "Tutto", "Danni"]),
        una("La sua velocità", "Quanto si muove e colpisce in fretta", 2, &["x0,25", "x0,5", "Normale", "x1,5", "x2"]),
    ]),
    ("Movimento", &[
        una("Movimento", "In volo i muri ti fermano, col no clip li attraversi", 0, &["Normale", "Volo", "No clip"]),
        una("Velocità in aria", "Freccia su per salire, freccia giù per scendere", 1, &["Lenta", "Normale", "Veloce"]),
        una("La tua velocità", "Quanto corri e colpisci in fretta", 0, &["Normale", "x1,25", "x1,5", "x2", "x3"]),
        subito("Posizione 1", "Ricorda dove sei, per tornarci dopo", &["Salva", "Torna"]),
        subito("Posizione 2", "Un secondo posto da ricordare", &["Salva", "Torna"]),
    ]),
    ("Mondo", &[
        una("Velocità del gioco", "Tutto più lento o più veloce", 1, &["x0,5", "Normale", "x1,5", "x2", "x3"]),
        una("Cerchio della notte", "Quanto corre il tempo della spedizione", 2, &["Fermo", "Lento", "Normale", "Veloce"]),
        una("Distanza della visuale", "Quanto la telecamera sta lontana da te", 1, &["Vicina", "Normale", "Lontana", "Lontanissima"]),
        una("Campo visivo", "Quanto mondo vedi in una volta", 0, &["Normale", "Largo", "Larghissimo"]),
        Riga { nome: "Camera libera", cosa: "Vola da sola; gli ultimi due spostano lei o te", voci: &["Spenta", "Accesa", "E cammini", "Vieni qui", "Portami lì"], tante: false, azioni: 3, normale: 0 },
        tante("Togli", "Le ondate di pioggia, il paesaggio, i personaggi", &["Pioggia", "Mappa", "Personaggi"]),
    ]),
];
const RIGHE: usize = 6;
/// Per ogni riga: quale voce, o un bit per voce se sono `tante`.
type Scelte = [[u8; RIGHE]; PAGINE.len()];
/// Tutto normale.
const INIZIO: Scelte = {
    let mut s = [[0; RIGHE]; PAGINE.len()];
    let mut p = 0;
    while p < s.len() {
        let mut r = 0;
        while r < PAGINE[p].1.len() {
            s[p][r] = PAGINE[p].1[r].normale;
            r += 1;
        }
        p += 1;
    }
    s
};
static SCELTE: Mutex<Scelte> = Mutex::new(INIZIO);
fn quale(s: &Scelte, p: Posto) -> usize {
    s[p.0][p.1] as usize
}
fn ha(s: &Scelte, p: Posto, voce: usize) -> bool {
    s[p.0][p.1] >> voce & 1 != 0
}
/// L'ultima voce di danni fatti e presi non e' un moltiplicatore.
const FATTI: [f32; 4] = [1.0, 2.0, 5.0, 10.0];
const PRESI: [f32; 4] = [1.0, 0.5, 0.2, 0.1];
/// Metri al secondo.
const PASSO: [f32; 3] = [6.0, 15.0, 40.0];
const CORSA: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 3.0];
const CORSA_SUA: [f32; 5] = [0.25, 0.5, 1.0, 1.5, 2.0];
const TEMPO: [f32; 5] = [0.5, 1.0, 1.5, 2.0, 3.0];
const NOTTE: [f32; 4] = [0.0, 0.5, 1.0, 3.0];
const LONTANO: [f32; 4] = [0.6, 1.0, 1.6, 2.4];
const LARGO: [f32; 3] = [1.0, 1.2, 1.45];
/// Si gioca con altri: la finestra avvisa.
static GRUPPO: AtomicBool = AtomicBool::new(false);
/// C'e' un personaggio, vivo o a terra.
static DENTRO: AtomicBool = AtomicBool::new(false);

// ---- danni moltiplicati ----
/// Due effetti del gioco che non si vedono mai (nove e dieci invasori sconfitti: ne arrivano quattro): si cambiano finche' un moltiplicatore e' acceso e poi si rimettono.
const EFFETTI: [i32; 2] = [7069210, 7069209];
const COM_ERANO: [f32; 2] = [1.9672, 1.8385];
const DURATA: usize = 8;
const COLPI_FATTI: [usize; 5] = [0x38, 0x3c, 0x40, 0x44, 0x1dc];
const COLPI_PRESI: [usize; 8] = [0x1c, 0x20, 0x24, 0x28, 0x2c, 0x30, 0x34, 0x1d0];
#[derive(Default)]
struct Toccate {
    righe: [usize; 2],
    /// Indirizzo e com'era.
    prima: Vec<(usize, f32)>,
    finita: Option<Instant>,
}
static TOCCATE: Mutex<Option<Toccate>> = Mutex::new(None);
/// I due effetti sono pronti; o non sono quelli che conosciamo, e i moltiplicatori non si usano.
static PRONTI: AtomicBool = AtomicBool::new(false);
static GUASTI: AtomicBool = AtomicBool::new(false);

fn f32_a(a: usize) -> f32 {
    f32::from_bits(leggi(a) as u32)
}
fn metti_f32(a: usize, v: f32) -> Result<(), String> {
    scrivi_memoria(a, &v.to_le_bytes())
}
/// Quali moltiplicatori sono accesi.
fn moltiplica(s: &Scelte) -> [bool; 2] {
    [DANNI, DIFESE].map(|p| (1..FATTI.len()).contains(&quale(s, p)))
}
impl Toccate {
    /// `righe`: dove stanno in memoria i due effetti. Se non sono quelli che conosciamo non si tocca niente.
    fn comincia(&mut self, righe: [usize; 2], s: &Scelte) -> Result<(), String> {
        for (r, v) in righe.into_iter().zip(COM_ERANO) {
            if f32_a(r + DURATA) != -1.0 || COLPI_FATTI.iter().any(|o| (f32_a(r + o) - v).abs() > 0.001) || COLPI_PRESI.iter().any(|o| f32_a(r + o) != 1.0) {
                return Err("effetti diversi dal previsto".into());
            }
        }
        self.righe = righe;
        // durano un secondo e si ridanno di continuo: spenti, se ne vanno da soli
        for (a, v) in righe.into_iter().map(|r| (r + DURATA, 1.0)).chain(COLPI_FATTI.map(|o| (righe[1] + o, 1.0))) {
            self.cambia(a, v)?;
        }
        self.scala(s)
    }
    fn cambia(&mut self, a: usize, v: f32) -> Result<(), String> {
        if !self.prima.iter().any(|p| p.0 == a) {
            self.prima.push((a, f32_a(a)));
        }
        metti_f32(a, v)
    }
    /// I due moltiplicatori scelti.
    fn scala(&mut self, s: &Scelte) -> Result<(), String> {
        let numero = |v: [f32; 4], p| v.get(quale(s, p)).copied().unwrap_or(1.0);
        let [attacco, difesa] = self.righe;
        for (r, posti, v) in [(attacco, &COLPI_FATTI[..], numero(FATTI, DANNI)), (difesa, &COLPI_PRESI[..], numero(PRESI, DIFESE))] {
            posti.iter().try_for_each(|o| self.cambia(r + o, v))?;
        }
        Ok(())
    }
    fn rimetti(&mut self) {
        self.prima.drain(..).for_each(|(a, v)| drop(metti_f32(a, v)));
    }
}
/// Quattro volte al secondo: prepara gli effetti quando servono, li rimette com'erano quando non servono piu'.
pub fn metti(in_gruppo: bool) {
    GRUPPO.store(in_gruppo, SeqCst);
    let s = *SCELTE.lock().unwrap();
    let mut t = TOCCATE.lock().unwrap();
    if moltiplica(&s) == [false; 2] {
        PRONTI.store(false, SeqCst);
        // si rimettono quando quelli addosso sono scaduti di sicuro, se no resterebbero per sempre
        if t.as_mut().is_some_and(|x| x.finita.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(4)) {
            t.take().unwrap().rimetti();
            scrivi("[F9] effetti di nuovo com'erano");
        }
        return;
    }
    if let Some(t) = t.as_mut() {
        t.finita = None;
        return PRONTI.store(true, SeqCst);
    }
    if GUASTI.load(SeqCst) {
        return;
    }
    let mut n = Toccate::default();
    let righe: Option<Vec<usize>> = EFFETTI.iter().map(|e| tabelle::posto_riga(0x4c0, *e)).collect();
    match righe.and_then(|r| r.try_into().ok()).ok_or("effetti non trovati".to_string()).and_then(|r| n.comincia(r, &s)) {
        Ok(()) => {
            *t = Some(n);
            PRONTI.store(true, SeqCst);
        }
        Err(e) => {
            n.rimetti();
            GUASTI.store(true, SeqCst);
            scrivi(&format!("[F9] i moltiplicatori dei danni non si possono usare: {e}"));
        }
    }
}

// ---- scelte ----
/// Azioni da fare nel filo del gioco.
static CHIESTE: Mutex<Vec<(Posto, usize)>> = Mutex::new(vec![]);
/// Falso se non si puo'.
fn scegli(pagina: usize, riga: usize, voce: usize) -> bool {
    let (p, r) = ((pagina, riga), &PAGINE[pagina].1[riga]);
    if !DENTRO.load(SeqCst) || pagina == BERSAGLIO && SUO.load(SeqCst) == 0 || (p == DANNI || p == DIFESE) && (1..FATTI.len()).contains(&voce) && GUASTI.load(SeqCst) {
        return false;
    }
    if (p == POSIZIONE_1 || p == POSIZIONE_2) && voce == 1 && POSTI.lock().unwrap()[riga - POSIZIONE_1.1].is_none() {
        return false;
    }
    scrivi(&format!("[F9] {}: {}", r.nome, r.voci[voce]));
    if (p, voce) == (SUBITO, 3) {
        *SCELTE.lock().unwrap() = INIZIO;
    } else if voce >= r.azioni || pagina == BERSAGLIO {
        CHIESTE.lock().unwrap().push((p, voce));
    } else {
        let s = {
            let mut s = SCELTE.lock().unwrap();
            let v = &mut s[pagina][riga];
            *v = if r.tante { *v ^ 1 << voce } else { voce as u8 };
            *s
        };
        if let Some(Err(e)) = TOCCATE.lock().unwrap().as_mut().filter(|_| p == DANNI || p == DIFESE).map(|t| t.scala(&s)) {
            scrivi(&format!("[F9] {e}"));
        }
    }
    true
}

// ---- in partita ----
const MONDO: usize = 0x3c0f0a8;
/// Dentro il mondo: il personaggio di chi gioca, e l'elenco di quelli caricati (inizio e fine).
const IO: usize = 0x174e8;
const CARICATI: [usize; 2] = [0x17b98, 0x17ba0];
/// Dentro un personaggio: chi ha agganciato, i suoi interruttori, i suoi pezzi, la squadra, la zona.
const AGGANCIATO: usize = 0x768;
const SUOI: usize = 0x550;
const PEZZI: usize = 0x1b8;
const SQUADRA: usize = 0x74;
const ZONA: usize = 0x38;
/// Interruttori del gioco stesso, uno per byte: quali righe li accendono.
const INTERRUTTORI: usize = 0x3c0f2f4;
const UN_COLPO: usize = 1;
const COMANDATI: [(Posto, usize, usize); 12] = [
    (PROTEZIONI, 0, 0), (INFINITI, 0, 3), (INFINITI, 1, 4), (INFINITI, 2, 2), (NOTANO, 0, 5), (NOTANO, 1, 6),
    (FERMI, 0, 10), (FERMI, 1, 11), (FERMI, 2, 12), (RESISTONO, 0, 7), (RESISTONO, 1, 8), (RESISTONO, 2, 9),
];
/// Pioggia, mappa e personaggi: dove, e quanto vale quando si toglie.
const DISEGNATI: [(usize, u8); 3] = [(0x3c12c00, 1), (0x39a8df7, 0), (0x39a8df9, 0)];
/// Codice cambiato finche' la voce e' accesa: dove, com'e', come diventa.
type Toppa = (usize, &'static [u8], &'static [u8]);
const TOPPE: [(Posto, usize, Toppa); 3] = [
    (PROTEZIONI, 3, (0x5c395b, &[0xe8, 0xa0, 0x58, 0x16, 0], &[0x90; 5])),
    (INFINITI, 3, (0x48b570, &[0xfe, 0x49, 0x20], &[0x90; 3])),
    (INFINITI, 4, (0x48b590, &[0x0f, 0xb6, 0x41, 0x30], &[0x90; 4])),
];
const CAMERA_LIBERA: Toppa = (0xf86320, &[0xeb, 0x88, 0x90], &[0xb0, 0x01, 0xc3]);
const CAMPO_DI_GIOCO: usize = 0x3c123f8;
const NOTTE_DI: usize = 0x3c13158;
const OROLOGIO: usize = 0x442fef8;

fn rattoppa((dove, vero, nostro): Toppa, si: bool) {
    let (ora, poi) = if si { (vero, nostro) } else { (nostro, vero) };
    if let Err(e) = controlla(dove, ora).and_then(|_| scrivi_memoria(rva(dove), poi)) {
        scrivi(&format!("[F9] {e}"));
    }
}
fn vale(a: usize) -> bool {
    !blocco(a, 1).is_empty()
}
unsafe fn byte(a: usize, v: u8) {
    if vale(a) && *(a as *const u8) != v {
        *(a as *mut u8) = v;
    }
}
unsafe fn numero(a: usize, v: f32) {
    if vale(a) {
        *(a as *mut f32) = v;
    }
}
unsafe fn bit(a: usize, quale: u8, si: bool) {
    if vale(a) {
        let v = *(a as *const u8);
        byte(a, if si { v | quale } else { v & !quale });
    }
}
fn acceso(a: usize, quale: u8) -> bool {
    leggi(a) as u8 & quale != 0
}
/// Un pezzo del personaggio: 0 i dati (vita, PA), 0x20 le resistenze, 0x28 come si muove, 0x68 la fisica.
fn pezzo(corpo: usize, o: usize) -> usize {
    leggi(leggi(corpo + PEZZI) + o)
}
const PV: usize = 0x140;
const PA: usize = 0x150;
/// Quanti ne ha e quanti al massimo.
fn quanti(corpo: usize, o: usize) -> [i32; 2] {
    let v = leggi(pezzo(corpo, 0) + o);
    [v as i32, (v >> 32) as i32]
}
unsafe fn metti_quanti(corpo: usize, o: usize, v: i32) {
    let a = pezzo(corpo, 0) + o;
    if vale(a) {
        *(a as *mut i32) = v;
    }
}
const ANDATURA: usize = 0x1818;
/// Il personaggio con quel numero, se c'e' ancora.
unsafe fn chi(numero: usize) -> Option<usize> {
    let mondo = leggi(rva(MONDO));
    if mondo == 0 || numero as u32 == u32::MAX {
        return None;
    }
    let c = f::<unsafe extern "system" fn(usize, usize) -> usize>(0x4f85c0)(mondo, numero);
    Some(c).filter(|c| leggi(c + 8) == numero && quanti(*c, PV)[0] > 0)
}
/// Squadre di chi ti combatte.
fn nemica(squadra: u8) -> bool {
    matches!(squadra, 6..=9 | 11 | 12 | 16..=22 | 24 | 25 | 27 | 29 | 32..=45 | 48..=76 | 80)
}
/// Dal filo del gioco, ogni fotogramma, finiti i personaggi.
pub unsafe fn giro(io: usize, corpo: usize) {
    static ULTIMO: Mutex<Option<Instant>> = Mutex::new(None);
    let dt = ULTIMO.lock().unwrap().replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32()).min(0.1);
    let dentro = io != 0 && corpo != 0;
    DENTRO.store(dentro, SeqCst);
    let chieste = std::mem::take(&mut *CHIESTE.lock().unwrap());
    if !dentro {
        a_terra();
        return SUO.store(0, SeqCst);
    }
    let bersaglio = guarda_bersaglio(corpo);
    // il resto solo da vivi
    if leggi(corpo + 0x190) == 0 || leggi(io + 0x10) & 0xffff_ffff == 0 {
        return a_terra();
    }
    for (p, voce) in chieste {
        fai(corpo, bersaglio, p, voce);
    }
    uccidi();
    let s = *SCELTE.lock().unwrap();
    applica(&s, corpo);
    let fermo = ha_da_stare_fermo(dt);
    let moto = quale(&s, MOTO);
    let v = if moto == 0 { None } else { vola(corpo, moto == 2, PASSO[quale(&s, IN_ARIA)], dt) };
    if v.is_none() && !fermo {
        return a_terra();
    }
    let fisica = pezzo(corpo, 0x68);
    let mut volo = VOLO.lock().unwrap();
    // la strada non ancora fatta si somma, cosi' non se ne perde
    let resto = if volo.fisica == fisica { volo.strada } else { [0.0; 3] };
    *volo = Volo { fisica, caduta: pezzo(corpo, 0x70), fermo, ..Default::default() };
    match v {
        Some(v) if moto == 2 => (volo.fermo, volo.strada) = (true, std::array::from_fn(|k| resto[k] + v[k] * dt)),
        Some(v) if !fermo => volo.spinta = Some(v),
        _ => {}
    }
    DI_CHI.store(fisica, SeqCst);
}
/// Quello che va messo nella fisica del nostro personaggio: lo prepara `giro`, lo mette `dopo_la_fisica`.
#[derive(Default)]
struct Volo {
    fisica: usize,
    /// Dove il gioco conta da quanto si cade.
    caduta: usize,
    fermo: bool,
    spinta: Option<[f32; 3]>,
    strada: [f32; 3],
}
static VOLO: Mutex<Volo> = Mutex::new(Volo { fisica: 0, caduta: 0, fermo: false, spinta: None, strada: [0.0; 3] });
/// La fisica da toccare, 0 se nessuna: si guarda per ogni personaggio, quindi senza aspettare nessuno.
static DI_CHI: AtomicUsize = AtomicUsize::new(0);
fn a_terra() {
    if DI_CHI.swap(0, SeqCst) != 0 {
        *VOLO.lock().unwrap() = Volo::default();
    }
}
/// Il gioco ha appena finito la fisica di un personaggio e azzerato gli interruttori che durano un fotogramma: messi
/// qui valgono di sicuro per il prossimo.
unsafe extern "system" fn dopo_la_fisica(fisica: usize) -> usize {
    let r = f::<unsafe extern "system" fn(usize) -> usize>(0x42c120)(fisica);
    if fisica != 0 && DI_CHI.load(SeqCst) == fisica {
        if let Some(p) = metti_in_aria(&mut VOLO.lock().unwrap(), fisica) {
            posa(fisica, p);
        }
    }
    r
}
/// Mette gli interruttori e dice dove va spostato, se si va senza ostacoli.
unsafe fn metti_in_aria(v: &mut Volo, fisica: usize) -> Option<[f32; 3]> {
    if v.fisica != fisica {
        return None;
    }
    numero(v.caduta + 0x18, 0.0);
    if v.fermo {
        byte(fisica + FERMO, 1);
    }
    if let Some(s) = v.spinta {
        byte(fisica + SENZA_PESO, 1);
        (0..3).for_each(|k| *((fisica + SPINTA + 4 * k) as *mut f32) += s[k]);
    }
    let d = std::mem::take(&mut v.strada);
    let p = tre(fisica + POSTO);
    (d != [0.0; 3]).then(|| std::array::from_fn(|k| p[k] + d[k]))
}
/// Sposta il personaggio e anche il suo corpo fisico: senza, il gioco lo rimette dov'era.
unsafe fn posa(fisica: usize, [x, y, z]: [f32; 3]) {
    f::<unsafe extern "system" fn(usize, *const Punto)>(0x468060)(fisica, &Punto([x, y, z, f32_a(fisica + POSTO + 12)]));
    f::<unsafe extern "system" fn(usize)>(0x463700)(fisica);
}
/// Porta il gioco a quello che si e' scelto. Quello che non si e' mai acceso non si tocca.
unsafe fn applica(s: &Scelte, corpo: usize) {
    static MESSE: Mutex<Scelte> = Mutex::new(INIZIO);
    static GIRI: AtomicU32 = AtomicU32::new(0);
    let mut messe = MESSE.lock().unwrap();
    let m = std::mem::replace(&mut *messe, *s);
    if m == INIZIO && *s == INIZIO {
        return;
    }
    let ogni_tanto = GIRI.fetch_add(1, SeqCst) % 4 == 0;
    // acceso si rimette a ogni fotogramma, spento una volta sola
    let ora = |p: Posto, v: usize| Some(ha(s, p, v)).filter(|si| *si || ha(&m, p, v));
    let scelta = |p: Posto, v: usize| Some(quale(s, p) == v).filter(|si| *si || quale(&m, p) == v);
    let cambia = |p: Posto| (quale(s, p) != INIZIO[p.0][p.1] as usize || s[p.0][p.1] != m[p.0][p.1]).then(|| quale(s, p));
    for (p, v, o) in COMANDATI {
        if let Some(si) = ora(p, v) {
            byte(rva(INTERRUTTORI + o), si as u8);
        }
    }
    if let Some(si) = scelta(DANNI, FATTI.len()) {
        byte(rva(INTERRUTTORI + UN_COLPO), si as u8);
    }
    if let Some(si) = scelta(DIFESE, PRESI.len()) {
        bit(pezzo(corpo, 0) + 0x189, 8, si);
    }
    if let Some(si) = ora(PROTEZIONI, 1) {
        bit(corpo + SUOI, 8, si);
    }
    if ha(s, PROTEZIONI, 2) && ogni_tanto {
        niente_stati(pezzo(corpo, 0x20) + 0x10);
    }
    for (v, (dove, tolto)) in DISEGNATI.into_iter().enumerate() {
        if let Some(si) = ora(TOLTI, v) {
            byte(rva(dove), if si { tolto } else { 1 - tolto });
        }
    }
    for (p, v, t) in TOPPE {
        if ha(s, p, v) != ha(&m, p, v) {
            rattoppa(t, ha(s, p, v));
        }
    }
    if let Some(v) = cambia(VELOCITA) {
        numero(pezzo(corpo, 0x28) + ANDATURA, CORSA[v]);
    }
    if let Some(v) = cambia(GIOCO) {
        numero(leggi(rva(OROLOGIO)) + 0x2d4, TEMPO[v]);
    }
    let notte = leggi(rva(NOTTE_DI));
    if let Some(v) = cambia(CERCHIO).filter(|_| leggi(notte + 0x159) as u8 == 1) {
        numero(notte + 0x118, f32_a(notte + 0x11c) * NOTTE[v]);
    }
    if [DISTANZA, CAMPO].iter().any(|p| quale(s, *p) != quale(&m, *p)) {
        visuale(LONTANO[quale(s, DISTANZA)], LARGO[quale(s, CAMPO)]);
    }
    let (libera, prima) = (quale(s, CAMERA), quale(&m, CAMERA));
    if (libera == 0) != (prima == 0) {
        rattoppa(CAMERA_LIBERA, libera != 0);
        if libera != 0 {
            camera_da_me(corpo);
        }
    }
    if libera != prima {
        byte(disegno() + 0xa4, [0, 1, 3][libera]);
    }
    if ogni_tanto && PRONTI.load(SeqCst) {
        for (e, _) in EFFETTI.into_iter().zip(moltiplica(s)).filter(|x| x.1) {
            if f::<unsafe extern "system" fn(usize, i32) -> u8>(0x3d2100)(corpo, e) == 0 {
                // solo su questo PC: dagli altri quell'effetto e' ancora quello del gioco, e non finirebbe mai
                f::<unsafe extern "system" fn(usize, i32, u8)>(0x3c7fd0)(corpo, e, 1);
            }
        }
    }
}
/// Quanto manca a veleno, putrefazione e simili: sette numeri che scendono, poi i loro massimi.
unsafe fn niente_stati(a: usize) {
    if blocco(a, 7).len() == 7 {
        let v = a as *mut i32;
        for i in 0..7 {
            let pieno = *v.add(7 + i);
            if pieno > 0 && *v.add(i) < pieno {
                *v.add(i) = pieno;
            }
        }
    }
}
/// Distanza e ampiezza di tutte le telecamere del gioco (LockCamParam), sempre a partire da com'erano.
fn visuale(distanza: f32, ampiezza: f32) {
    static ERANO: Mutex<Vec<(usize, [f32; 2])>> = Mutex::new(vec![]);
    const AMPIEZZA: usize = 0x14;
    let mut erano = ERANO.lock().unwrap();
    if erano.is_empty() {
        *erano = tabelle::posti(0x988, |_| true).into_values().map(|a| (a, [f32_a(a), f32_a(a + AMPIEZZA)])).collect();
    }
    let fatte = erano.iter().filter(|(a, [d, l])| {
        let (d, l) = if (distanza, ampiezza) == (1.0, 1.0) { (*d, *l) } else { nuova_visuale(*d, *l, distanza, ampiezza) };
        metti_f32(*a, d).and_then(|_| metti_f32(a + AMPIEZZA, l)).is_ok()
    });
    scrivi(&format!("[F9] telecamere cambiate: {}", fatte.count()));
}
fn nuova_visuale(d: f32, l: f32, distanza: f32, ampiezza: f32) -> (f32, f32) {
    (if d > 0.0 { (d * distanza).clamp(0.05, d.max(30.0)) } else { d }, if l > 0.0 { (l * ampiezza).clamp(15.0, 110.0) } else { l })
}
fn disegno() -> usize {
    leggi(leggi(rva(CAMPO_DI_GIOCO)) + 0x20)
}
/// Dove sta la telecamera libera.
fn posto_camera() -> usize {
    leggi(disegno() + 0xb0) + 0x40
}
fn tre(a: usize) -> [f32; 3] {
    [f32_a(a), f32_a(a + 4), f32_a(a + 8)]
}
unsafe fn camera_da_me(corpo: usize) {
    let [x, y, z] = tre(pezzo(corpo, 0x68) + POSTO);
    [x, y + 2.5, z].into_iter().enumerate().for_each(|(k, v)| numero(posto_camera() + 4 * k, v));
}

// ---- il nemico agganciato ----
/// Il numero dell'ultimo agganciato: aprendo il menu l'aggancio puo' perdersi.
static ULTIMO_AGGANCIATO: AtomicUsize = AtomicUsize::new(usize::MAX);
/// Com'e' adesso: 0 nessuno, se no 0x80, un bit per ogni blocco, e dal bit 8 la velocita'.
static SUO: AtomicU32 = AtomicU32::new(0);
/// Dove sono i quattro blocchi, nell'ordine del menu.
fn blocchi(chi: usize) -> [(usize, u8); 4] {
    [(chi + SUOI, 0x10), (chi + SUOI, 0x20), (leggi(leggi(chi + 0x60) + 0xc8) + 0x24, 1), (pezzo(chi, 0) + 0x189, 8)]
}
fn com_e(chi: usize) -> u32 {
    let v = f32_a(pezzo(chi, 0x28) + ANDATURA);
    let passo = (0..CORSA_SUA.len()).min_by(|a, b| (CORSA_SUA[*a] - v).abs().total_cmp(&(CORSA_SUA[*b] - v).abs())).unwrap() as u32;
    blocchi(chi).into_iter().enumerate().fold(0x80 | passo << 8, |n, (i, (a, q))| n | (acceso(a, q) as u32) << i)
}
unsafe fn guarda_bersaglio(corpo: usize) -> Option<usize> {
    let ora = leggi(corpo + AGGANCIATO);
    if ora != 0 && ora as u32 != u32::MAX {
        ULTIMO_AGGANCIATO.store(ora, SeqCst);
    }
    let c = chi(ULTIMO_AGGANCIATO.load(SeqCst)).filter(|c| *c != corpo);
    if c.is_none() {
        ULTIMO_AGGANCIATO.store(usize::MAX, SeqCst);
    }
    SUO.store(c.map_or(0, com_e), SeqCst);
    c
}

// ---- azioni ----
/// Numero e da quando: in gruppo chi lo comanda potrebbe ridargli la vita, si insiste per qualche secondo.
static DA_UCCIDERE: Mutex<Vec<(usize, Instant)>> = Mutex::new(vec![]);
unsafe fn uccidi() {
    DA_UCCIDERE.lock().unwrap().retain(|(n, da)| {
        if let Some(c) = chi(*n) {
            metti_quanti(c, PV, 0);
        }
        da.elapsed() < Duration::from_secs(4)
    });
}
unsafe fn fai(corpo: usize, bersaglio: Option<usize>, p: Posto, voce: usize) {
    let condanna = |c: usize| DA_UCCIDERE.lock().unwrap().push((leggi(c + 8), Instant::now()));
    match (p, voce, bersaglio) {
        (SUBITO, 0, _) => metti_quanti(corpo, PV, quanti(corpo, PV)[1]),
        (SUBITO, 1, _) => metti_quanti(corpo, PA, quanti(corpo, PA)[1]),
        (SUBITO, 2, _) => match controlla(0x60ad60, &[0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x05]) {
            Ok(()) => f::<unsafe extern "system" fn()>(0x60ad60)(),
            Err(e) => scrivi(&format!("[F9] {e}")),
        },
        (VICINI, ..) => {
            let v = vicini(corpo);
            scrivi(&format!("[F9] nemici vicini: {}", v.len()));
            v.into_iter().for_each(condanna);
        }
        (VITA, 0, Some(c)) => condanna(c),
        (VITA, v, Some(c)) => {
            let pieno = quanti(c, PV)[1];
            metti_quanti(c, PV, if v == 1 { (pieno / 2).max(1) } else { pieno });
        }
        (BLOCCATO, v, Some(c)) => {
            let (a, q) = blocchi(c)[v];
            bit(a, q, !acceso(a, q));
        }
        (SUA_VELOCITA, v, Some(c)) => numero(pezzo(c, 0x28) + ANDATURA, CORSA_SUA[v]),
        (POSIZIONE_1 | POSIZIONE_2, 0, _) => salva(corpo, p.1 - POSIZIONE_1.1),
        (POSIZIONE_1 | POSIZIONE_2, _, _) => torna(corpo, p.1 - POSIZIONE_1.1),
        (CAMERA, 3, _) => camera_da_me(corpo),
        (CAMERA, _, _) if vale(posto_camera()) => sposta(corpo, tre(posto_camera())),
        _ => {}
    }
}
/// I nemici caricati, gia' comparsi e vivi. Quelli della squadra dei boss all'aperto solo se sono vicini.
fn vicini(corpo: usize) -> Vec<usize> {
    let mondo = leggi(rva(MONDO));
    let [da, a] = CARICATI.map(|o| leggi(mondo + o));
    let n = a.saturating_sub(da) / 8;
    if da == 0 || n > 4096 {
        return vec![];
    }
    let io = tre(pezzo(corpo, 0x68) + POSTO);
    let lontano = |c: usize| tre(pezzo(c, 0x68) + POSTO).iter().zip(io).map(|(x, y)| (x - y).powi(2)).sum::<f32>().sqrt();
    blocco(da, n).into_iter().filter(|c| {
        let squadra = leggi(c + SQUADRA) as u8;
        *c != corpo && leggi(c + ZONA) as u32 != u32::MAX && nemica(squadra) && acceso(c + 0x1f2, 0x80) && quanti(*c, PV)[0] > 0 && (squadra != 33 || lontano(*c) < 100.0)
    }).collect()
}
#[repr(C, align(16))]
struct Punto([f32; 4]);
/// Le due posizioni salvate: zona della mappa e punto dentro la zona, che non cambia quando il gioco sposta l'origine.
static POSTI: Mutex<[Option<(u32, [f32; 3])>; 2]> = Mutex::new([None; 2]);
/// 0x631740 dalla scena alla zona, 0x631530 dalla zona alla scena.
unsafe fn converti(come: usize, [x, y, z]: [f32; 3], zona: u32) -> Option<[f32; 3]> {
    let mut o = Punto([0.0; 4]);
    let si = f::<unsafe extern "system" fn(*mut Punto, *const Punto, *const u32) -> u8>(come)(&mut o, &Punto([x, y, z, 1.0]), &zona) != 0;
    Some([o.0[0], o.0[1], o.0[2]]).filter(|v| si && v.iter().all(|x| x.is_finite()))
}
unsafe fn salva(corpo: usize, n: usize) {
    let zona = leggi(corpo + 0x5e0) as u32;
    let p = converti(0x631740, tre(pezzo(corpo, 0x68) + POSTO), zona);
    scrivi(&format!("[F9] posizione {}: zona {zona:#x}, {p:?}", n + 1));
    if let Some(p) = p {
        POSTI.lock().unwrap()[n] = Some((zona, p));
    }
}
unsafe fn torna(corpo: usize, n: usize) {
    let Some((zona, p)) = POSTI.lock().unwrap()[n] else { return };
    match converti(0x631530, p, zona) {
        Some(p) => sposta(corpo, p),
        None => scrivi("[F9] quella posizione e' in una zona non caricata"),
    }
}
/// Per quanto si resta fermi dopo uno spostamento, in millesimi: il pavimento lontano ci mette un po' ad arrivare.
static ATTESA: AtomicU32 = AtomicU32::new(0);
fn ha_da_stare_fermo(dt: f32) -> bool {
    let a = ATTESA.load(SeqCst);
    ATTESA.store(a.saturating_sub((dt * 1000.0).ceil() as u32), SeqCst);
    a > 0
}
unsafe fn sposta(corpo: usize, [x, y, z]: [f32; 3]) {
    let fisica = pezzo(corpo, 0x68);
    if leggi(fisica) != rva(FISICA) {
        return scrivi("[F9] spostarsi non e' disponibile");
    }
    let p = tre(fisica + POSTO);
    let lontano = (p[0] - x).hypot(p[1] - y).hypot(p[2] - z) > 60.0;
    ATTESA.store(if lontano { 3000 } else { 200 }, SeqCst);
    posa(fisica, [x, y, z]);
}
/// Le classi della fisica del personaggio e della telecamera, per essere sicuri di toccare la cosa giusta.
const FISICA: usize = 0x2c13720;
const TELECAMERA: usize = 0x2c3b3f8;
const DISEGNO: usize = 0x3c14a70;
/// Dentro la fisica: posizione, velocita' in piu', senza peso, fermo dove lo si mette. Gli ultimi tre valgono un fotogramma.
const POSTO: usize = 0x70;
const SPINTA: usize = 0x170;
const SENZA_PESO: usize = 0x1e8;
const FERMO: usize = 0x1f1;
/// Da che parte e quanto veloce, in metri al secondo. Niente se fisica e telecamera non sono quelle conosciute.
unsafe fn vola(corpo: usize, no_clip: bool, passo: f32, dt: f32) -> Option<[f32; 3]> {
    static DETTO: Mutex<f32> = Mutex::new(0.0);
    let fisica = pezzo(corpo, 0x68);
    let cam = leggi(leggi(leggi(rva(DISEGNO)) + 0x10) + 0x10);
    let bene = leggi(fisica) == rva(FISICA) && leggi(cam) == rva(TELECAMERA);
    let (leva, su) = comandi();
    let mut manca = DETTO.lock().unwrap();
    *manca -= dt;
    // ogni tanto si scrive dove si e', per capire dal registro se ci si muove
    if *manca <= 0.0 && (!bene || leva != [0.0; 2] || su != 0.0) {
        *manca = 3.0;
        scrivi(&if bene {
            format!("[F9] {}: leva {leva:.2?}, su {su}, posizione {:.2?}", if no_clip { "no clip" } else { "volo" }, tre(fisica + POSTO))
        } else {
            format!("[F9] volo e no clip non disponibili: fisica {fisica:#x}, telecamera {cam:#x}")
        });
    }
    bene.then(|| verso(leva, su, tre(cam + 0x10), tre(cam + 0x30)).map(|x| x * passo))
}
/// La levetta come la legge il gioco, con qualunque controller e anche da tastiera: destra e avanti.
unsafe fn leva_del_gioco() -> [f32; 2] {
    let chi = leggi(leggi(leggi(leggi(leggi(rva(0x4707d48)) + 0x30) + 8)) + 0x28);
    if chi == 0 {
        return [0.0; 2];
    }
    let quanto = |n: u32| f::<unsafe extern "system" fn(usize, u32) -> f32>(0x27eb8e0)(chi, n);
    [quanto(0x3fd) + quanto(0x3fe), quanto(0x3fb) + quanto(0x3fc)]
}
/// La prima levetta spostata davvero.
fn quella_mossa(leve: [[f32; 2]; 3]) -> [f32; 2] {
    leve.into_iter().find(|l| (0.2..2.0).contains(&l[0].hypot(l[1]))).unwrap_or_default()
}
/// Levetta o W A S D, e quanto si sale: freccia su e giu', sulla tastiera o sul controller. Niente mentre c'e' una finestra.
unsafe fn comandi() -> ([f32; 2], f32) {
    static PAD: Mutex<Option<Comando>> = Mutex::new(None);
    if !tasti::in_primo_piano() || finestra::viva() {
        return Default::default();
    }
    let ora = windows::Win32::System::SystemInformation::GetTickCount64();
    let pad = PAD.lock().unwrap().get_or_insert_with(Comando::nuovo).leve(ora).unwrap_or_default();
    let t = pad.tasti | tasti::da_steam() | finestra::da_tastiera();
    let leva = quella_mossa([leva_del_gioco(), pad.sinistra, levette_da_tastiera().0]);
    (leva, (t & fuoco::SU != 0) as u8 as f32 - (t & fuoco::GIU != 0) as u8 as f32)
}
/// Da che parte si va, lungo al massimo 1: in piano secondo la telecamera, in alto solo con le frecce.
fn verso(leva: [f32; 2], su: f32, destra: [f32; 3], avanti: [f32; 3]) -> [f32; 3] {
    let piano = |v: [f32; 3]| {
        let n = v[0].hypot(v[2]);
        if n < 1e-3 { [0.0; 2] } else { [v[0] / n, v[2] / n] }
    };
    let (d, a) = (piano(destra), piano(avanti));
    let v = [d[0] * leva[0] + a[0] * leva[1], su, d[1] * leva[0] + a[1] * leva[1]];
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if !n.is_finite() { [0.0; 3] } else { v.map(|x| x / n.max(1.0)) }
}

// ---- finestra ----
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Az {
    Pagina(usize),
    Voce(usize, usize),
}
type Tela = finestra::Tela<Az>;
type Vista = finestra::Vista<Az>;
/// In basso a sinistra, sopra i comandi del gioco: il resto dello schermo resta libero.
const MENU: Riquadro = [50.0, 375.0, 1140.0, 605.0];
const PRIMA_RIGA: f32 = 475.0;
const ALTA: f32 = 73.0;
/// Dove cominciano le scelte e quanto sono larghe.
const SCELTA: [f32; 3] = [506.0, 124.0, 40.0];
/// Le pagine in alto: dove cominciano, quanto sono larghe.
const PAGINA: [f32; 2] = [240.0, 140.0];
struct Stato {
    pagina: usize,
    scelte: Scelte,
    /// Com'e' il nemico agganciato, come `SUO`.
    suo: u32,
    gruppo: bool,
    nata: f32,
    esce: bool,
    fonte: Fonte,
    fuoco: Option<Az>,
    ps: bool,
    presa: Option<f32>,
    scrive: bool,
    testo: String,
    scorri: usize,
}
impl Stato {
    fn nuovo(pagina: usize) -> Self {
        let mut s = Stato { pagina, scelte: INIZIO, suo: 0, gruppo: false, nata: 0.0, esce: false, fonte: Fonte::Tastiera, fuoco: None, ps: false, presa: None, scrive: false, testo: String::new(), scorri: 0 };
        s.aggiorna();
        s.fuoco = Some(s.inizio());
        s
    }
    fn aggiorna(&mut self) -> bool {
        let ora = (*SCELTE.lock().unwrap(), SUO.load(SeqCst), GRUPPO.load(SeqCst));
        let prima = std::mem::replace(&mut self.scelte, ora.0) != ora.0;
        let suo = std::mem::replace(&mut self.suo, ora.1) != ora.1;
        prima | suo | (std::mem::replace(&mut self.gruppo, ora.2) != ora.2)
    }
    fn accesa(&self, r: usize, v: usize) -> bool {
        let riga = &PAGINE[self.pagina].1[r];
        let suo = [0, self.suo & 0x7f, self.suo >> 8];
        let ora = if self.pagina == BERSAGLIO { suo[r] } else { self.scelte[self.pagina][r] as u32 };
        match () {
            _ if v >= riga.azioni || self.pagina == BERSAGLIO && self.suo == 0 => false,
            _ if riga.tante => ora >> v & 1 != 0,
            _ => ora == v as u32,
        }
    }
    fn usa(&mut self, a: Az) {
        match a {
            Az::Pagina(p) => {
                self.pagina = p;
                ULTIMA_PAGINA.store(p, SeqCst);
            }
            Az::Voce(r, v) => {
                if !scegli(self.pagina, r, v) {
                    suoni::nega();
                }
                self.aggiorna();
            }
        }
    }
    fn avviso(&self) -> &'static str {
        match self.pagina {
            BERSAGLIO if self.suo == 0 => "Nessun nemico agganciato: chiudi, aggancialo e riapri",
            BERSAGLIO => "Vale per l'ultimo nemico che hai agganciato",
            0 | 3 => "Resta acceso finché non lo spegni o chiudi il gioco",
            _ if self.gruppo => "In gruppo qualcosa può cambiare solo nel tuo gioco e non in quello degli altri",
            _ => "Resta acceso finché non lo spegni o chiudi il gioco",
        }
    }
}
static ULTIMA_PAGINA: AtomicUsize = AtomicUsize::new(0);
impl Schermo for Stato {
    type Az = Az;
    const NOME: &'static str = "mod menu";
    fn mani(&mut self) -> Mani<'_, Az> {
        Mani { fonte: &mut self.fonte, fuoco: &mut self.fuoco, ps: &mut self.ps, presa: &mut self.presa, scrive: &mut self.scrive, testo: &mut self.testo, scorri: &mut self.scorri }
    }
    fn vista(&self) -> Vista {
        let mut z = Tela::nuova();
        let [x, y, w, h] = MENU;
        // si apre dal basso
        let k = morbido(self.nata);
        let (y, h) = (y + h * (1.0 - k), h * k.max(0.15));
        z.q.scala("Velo", x + 3.0, y + 3.0, (w - 6.0) / 100.0, (h - 6.0) / 100.0);
        z.cornice(P::Pannello, [x, y, w, h]);
        if self.nata >= 1.0 {
            z.scritta(x + 24.0, y + 36.0, 180.0, 30.0, false, "Mod menu");
            for (p, (nome, _)) in PAGINE.iter().enumerate() {
                z.tastino([PAGINA[0] + (PAGINA[1] + 8.0) * p as f32, y + 18.0, PAGINA[1], 36.0], nome, p == self.pagina, Az::Pagina(p));
            }
            z.linea(P::Linea, x + 24.0, y + 66.0, w - 48.0);
            z.scritta(x + 24.0, y + 84.0, w - 48.0, 16.5, true, self.avviso());
            for (r, riga) in PAGINE[self.pagina].1.iter().enumerate() {
                let q = PRIMA_RIGA + ALTA * r as f32;
                z.scritta(x + 24.0, q + 20.0, 420.0, 21.0, false, riga.nome);
                z.scritta(x + 24.0, q + 46.0, 420.0, 16.5, true, riga.cosa);
                for (v, t) in riga.voci.iter().enumerate() {
                    z.tastino([SCELTA[0] + (SCELTA[1] + 8.0) * v as f32, q + 14.0, SCELTA[1], SCELTA[2]], t, self.accesa(r, v), Az::Voce(r, v));
                }
                z.linea(P::Tenue, x + 24.0, q + ALTA - 3.0, w - 48.0);
            }
            let n = nomi_tasti(self.fonte, self.ps);
            z.guida(&[(vec![n.lb, n.rb], "Pagina"), (vec!["Ctrl", "Alt", "F9"], "Chiudi")]);
        }
        z.finita(self.fuoco, self.fonte != Fonte::Mouse, None)
    }
    fn finale(&self) -> Vista {
        self.vista()
    }
    fn passa(&mut self, dt: f32) -> bool {
        let prima = self.nata;
        self.nata = (self.nata + dt / APERTURA).min(1.0);
        prima != self.nata
    }
    /// Il nemico agganciato cambia mentre la finestra e' aperta.
    fn sempre(&mut self) -> bool {
        self.aggiorna()
    }
    fn nata(&self) -> bool {
        self.nata >= 1.0
    }
    fn premi(&mut self, t: u32) {
        if t & fuoco::B != 0 {
            return self.indietro();
        }
        for (tasto, passo) in [(fuoco::LB, PAGINE.len() - 1), (RB, 1)] {
            if t & tasto != 0 {
                self.usa(Az::Pagina((self.pagina + passo) % PAGINE.len()));
                return self.vai(self.inizio());
            }
        }
        for v in [fuoco::SU, fuoco::GIU, fuoco::SINISTRA, fuoco::DESTRA] {
            if t & v != 0 {
                return self.muovi(v);
            }
        }
        if let Some(a) = self.fuoco.filter(|_| t & fuoco::A != 0) {
            self.usa(a);
        }
    }
    fn clicca(&mut self, a: Az) {
        self.usa(a);
    }
    fn indietro(&mut self) {
        self.esce = true;
    }
    /// Mai: in partita Q, Esc e B fanno altro, e non devono arrivare al gioco. Si chiude da qui.
    fn fuori(&self) -> bool {
        false
    }
    fn esce(&mut self) -> bool {
        std::mem::take(&mut self.esce)
    }
    fn quante_righe(&self) -> usize {
        0
    }
    fn riga(i: usize) -> Az {
        Az::Voce(i, 0)
    }
    fn numero_riga(_: Az) -> Option<usize> {
        None
    }
    fn casella_cerca() -> Az {
        Az::Voce(usize::MAX, 0)
    }
    fn inizio(&self) -> Az {
        let riga = &PAGINE[self.pagina].1[0];
        Az::Voce(0, (0..riga.voci.len()).find(|v| !riga.tante && self.accesa(0, *v)).unwrap_or(0))
    }
}
static APERTA: Mutex<Option<Aperta<Stato>>> = Mutex::new(None);
azione!(FOTOGRAMMA, fotogramma, (_i: *mut c_void, _dt: *const f32, dialogo: usize) -> (), {
    giro_di(&APERTA, dialogo);
});

// ---- il gioco fa girare le sue finestre da qui, anche in partita ----
/// Il gestore dei menu, dove tiene la pila delle finestre e il suo lavoro.
const GESTORE: usize = 0x3c149d8;
const PILA: usize = 0x50;
const LAVORO: usize = 0xa8;
#[repr(C)]
struct Tempo {
    tabella: usize,
    dt: f32,
}
type FaiGirare = unsafe extern "system" fn(usize, *mut Tempo);
/// Il nostro lavoro, accanto a quello del gioco: quando la finestra si chiude il gioco lo azzera.
static NOSTRO: AtomicUsize = AtomicUsize::new(0);
unsafe extern "system" fn lavori(posto: usize, t: *mut Tempo) {
    let dt = (*t).dt;
    f::<FaiGirare>(0x80d6c0)(posto, t);
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let gestore = leggi(rva(GESTORE));
        if gestore != 0 && posto == gestore + LAVORO {
            nota_blocco();
            guarda_f9(gestore + PILA);
        }
        if NOSTRO.load(SeqCst) != 0 {
            finestra::sulla_partita(true);
            f::<FaiGirare>(0x80d6c0)(NOSTRO.as_ptr() as usize, &mut Tempo { tabella: rva(0x2bda590), dt });
            if NOSTRO.load(SeqCst) == 0 {
                *APERTA.lock().unwrap() = None;
                finestra::sulla_partita(false);
                scrivi("[F9] mod menu chiuso");
            }
        }
    }));
}
/// Il gioco e' rimasto fermo fra un fotogramma e l'altro: per quanto, in secondi.
fn fermo(prima: u64, ora: u64) -> Option<f32> {
    Some(ora.saturating_sub(prima)).filter(|t| prima != 0 && *t >= 700).map(|t| t as f32 / 1000.0)
}
/// Scrive nel registro quando il gioco si e' bloccato e per quanto: le righe attorno dicono cosa stava succedendo.
fn nota_blocco() {
    use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
    static PRIMA: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let ora = unsafe { GetTickCount64() };
    if let Some(s) = fermo(PRIMA.swap(ora, SeqCst), ora) {
        let t = unsafe { GetLocalTime() };
        scrivi(&format!("[blocco] gioco fermo {s:.1} s, finito alle {:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond));
    }
}
unsafe fn guarda_f9(pila: usize) {
    // il tasto si legge sempre, cosi' premerlo in un'altra finestra non vale dopo
    let tasto = premuto() && tasti::in_primo_piano();
    let dentro = leggi(leggi(rva(MONDO)) + IO) != 0;
    if NOSTRO.load(SeqCst) != 0 {
        if let Some(a) = APERTA.lock().unwrap().as_mut().filter(|_| tasto || !dentro) {
            a.s.esce = true;
        }
    } else if tasto && !dentro {
        scrivi("[F9] premuto, ma non c'e' ancora un personaggio");
    } else if tasto && !finestra::viva() {
        scrivi(&format!("[F9] mod menu, {}", if GRUPPO.load(SeqCst) { "in gruppo" } else { "da soli" }));
        pronta(&APERTA, Stato::nuovo(ULTIMA_PAGINA.load(SeqCst)));
        NOSTRO.store(crate::lista::prepara_finestra(pila, &FOTOGRAMMA), SeqCst);
    }
}
/// Ctrl+Alt+F9: vale quando si preme F9 con gli altri due gia' giu'.
fn premuto() -> bool {
    static PRIMA: AtomicBool = AtomicBool::new(false);
    let giu = |t: i32| unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(t) } < 0;
    let ora = giu(0x78);
    !PRIMA.swap(ora, SeqCst) && ora && giu(0x11) && giu(0x12)
}
/// Quello che si usa, e i punti in cui il gioco legge e azzera gli interruttori della fisica.
const CODICE: &[(usize, &[u8])] = &[
    (0x80d6c0, &[0x48, 0x89, 0x54, 0x24, 0x10, 0x53, 0x55, 0x56]),
    (0x468060, &[0x0f, 0x28, 0x02, 0x0f, 0x11, 0x41, 0x70]),
    (0x463700, &[0x40, 0x53, 0x48, 0x83, 0xec, 0x40]),
    (0x463715, &[0x80, 0xb9, 0x91, 0, 0, 0, 0]),
    (0x4427db, &[0xf3, 0x0f, 0x11, 0x47, 0x18]),
    (0x27eb8e0, &[0x48, 0x89, 0x5c, 0x24, 0x08, 0x57, 0x48, 0x83]),
    // subito dopo l'azzeramento: la chiamata che si devia
    (0x469d45, &[0xe8, 0xd6, 0x23, 0xfc, 0xff]),
    (0x3d2100, &[0x48, 0x8b, 0x89, 0x90, 0x01, 0, 0]),
    (0x4f85c0, &[0x48, 0x89, 0x54, 0x24, 0x10, 0x53, 0x48, 0x83]),
    (0x631740, &[0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x6c]),
    (0x631530, &[0x48, 0x89, 0x5c, 0x24, 0x10, 0x55, 0x56, 0x57]),
    // chi si aggancia finisce nel personaggio a +0x768
    (0x759345, &[0x48, 0x89, 0x8b, 0x68, 0x07, 0, 0]),
    (0x468d20, &[0x40, 0x38, 0xb7, 0xe8, 0x01, 0, 0]),
    (0x468df6, &[0x66, 0x89, 0xb7, 0xe8, 0x01, 0, 0]),
    (0x468fc1, &[0x80, 0xbf, 0xf1, 0x01, 0, 0, 0]),
    (0x469d2a, &[0xc6, 0x83, 0xf1, 0x01, 0, 0, 0]),
    (0x46fa92, &[0x0f, 0x58, 0x87, 0x70, 0x01, 0, 0]),
];
/// Se il codice del gioco non e' quello previsto non si tocca niente.
pub fn installa() -> Result<(), String> {
    for (r, b) in CODICE {
        controlla(*r, b)?;
    }
    devia_chiamata(0x469d45, 0x42c120, dopo_la_fisica as *const () as usize)?;
    devia_chiamata(0x7b5e6e, 0x80d6c0, lavori as *const () as usize)
}

#[cfg(test)]
mod prove {
    use super::*;
    /// Una riga di prova come quelle del gioco: tutto 1 tranne la durata e i danni fatti.
    fn riga(v: f32) -> Vec<f32> {
        let mut r = vec![1f32; 0x340 / 4];
        r[DURATA / 4] = -1.0;
        COLPI_FATTI.iter().for_each(|o| r[o / 4] = v);
        r
    }
    #[test]
    fn blocchi_da_segnare() {
        assert_eq!([fermo(0, 9000), fermo(1000, 1016), fermo(1000, 1699), fermo(5000, 4000)], [None; 4]);
        assert_eq!([fermo(1000, 1700), fermo(1000, 4100)], [Some(0.7), Some(3.1)]);
    }
    fn aperto(pagina: usize) -> Stato {
        let mut s = Stato::nuovo(pagina);
        s.nata = 1.0;
        s
    }
    /// Si parte da zero: le prove girano una alla volta e usano le stesse scelte.
    fn pulito() {
        *SCELTE.lock().unwrap() = INIZIO;
        CHIESTE.lock().unwrap().clear();
        *POSTI.lock().unwrap() = [None; 2];
        DENTRO.store(true, SeqCst);
        SUO.store(0, SeqCst);
        suoni::negato();
    }
    fn con(p: Posto, v: u8) -> Scelte {
        let mut s = INIZIO;
        s[p.0][p.1] = v;
        s
    }
    /// Cambiano solo i numeri che servono, seguono quello che si sceglie, e alla fine torna tutto com'era.
    #[test]
    fn effetti_e_ritorno() {
        let mut r: Vec<Vec<f32>> = COM_ERANO.map(riga).into();
        let vere = r.clone();
        let posti: [usize; 2] = std::array::from_fn(|i| r[i].as_mut_ptr() as usize);
        let ora = || posti.map(|p| (0..0x340 / 4).map(|k| f32_a(p + 4 * k)).collect::<Vec<_>>()).to_vec();
        let mut t = Toccate::default();
        t.comincia(posti, &INIZIO).unwrap();
        let mut v = ora();
        assert!(v.iter().flatten().all(|x| *x == 1.0));
        let mut s = con(DANNI, 3);
        s[DIFESE.0][DIFESE.1] = 2;
        t.scala(&s).unwrap();
        COLPI_FATTI.iter().for_each(|o| v[0][o / 4] = 10.0);
        COLPI_PRESI.iter().for_each(|o| v[1][o / 4] = 0.2);
        assert_eq!(ora(), v);
        // "Un colpo" e "Nessuno" li fanno gli interruttori del gioco, non gli effetti
        let mut s = con(DANNI, 4);
        s[DIFESE.0][DIFESE.1] = 4;
        assert_eq!(moltiplica(&s), [false; 2]);
        t.scala(&s).unwrap();
        assert!(ora().iter().flatten().all(|x| *x == 1.0));
        // gia' cambiati: non sono piu' quelli del gioco
        assert!(Toccate::default().comincia(posti, &INIZIO).is_err());
        t.rimetti();
        assert_eq!(ora(), vere);
        // uno diverso dal previsto: non se ne tocca nessuno
        r[1][0x1d0 / 4] = 0.5;
        let prima = ora();
        assert!(Toccate::default().comincia(posti, &INIZIO).is_err());
        assert_eq!(ora(), prima);
    }
    #[test]
    fn direzioni() {
        let quasi = |a: [f32; 3], b: [f32; 3]| assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4), "{a:?} {b:?}");
        let (d, a) = ([1.0, 0.0, 0.0], [0.0, -0.6, 0.8]);
        // guardare in basso non fa scendere e non rallenta
        quasi(verso([0.0, 1.0], 0.0, d, a), [0.0, 0.0, 1.0]);
        quasi(verso([-1.0, 0.0], 0.0, d, a), [-1.0, 0.0, 0.0]);
        quasi(verso([0.0, 0.0], -1.0, d, a), [0.0, -1.0, 0.0]);
        // in diagonale non si va piu' forte, con la levetta a meta' si va piu' piano
        quasi(verso([1.0, 1.0], 1.0, d, a), [0.57735, 0.57735, 0.57735]);
        quasi(verso([0.0, 0.5], 0.0, d, a), [0.0, 0.0, 0.5]);
        assert_eq!(verso([0.0; 2], 0.0, d, a), [0.0; 3]);
        assert_eq!(verso([1.0, 0.0], 0.0, [f32::NAN; 3], a), [0.0; 3]);
    }
    /// Ogni voce scelta ha un numero o un interruttore, e nessuna riga e' troppo lunga per la sua casella.
    #[test]
    fn righe_e_numeri() {
        let voci = |p: Posto| PAGINE[p.0].1[p.1].voci.len();
        for (p, n) in [(DANNI, FATTI.len() + 1), (DIFESE, PRESI.len() + 1), (IN_ARIA, PASSO.len()), (VELOCITA, CORSA.len()), (SUA_VELOCITA, CORSA_SUA.len()), (GIOCO, TEMPO.len()), (CERCHIO, NOTTE.len()), (DISTANZA, LONTANO.len()), (CAMPO, LARGO.len()), (TOLTI, DISEGNATI.len()), (BLOCCATO, 4)] {
            assert_eq!(voci(p), n, "{p:?}");
        }
        for (p, v) in [(VELOCITA, CORSA[0]), (SUA_VELOCITA, CORSA_SUA[2]), (GIOCO, TEMPO[1]), (CERCHIO, NOTTE[2]), (DISTANZA, LONTANO[1]), (CAMPO, LARGO[0])] {
            assert_eq!(v, 1.0, "{p:?}");
        }
        assert_eq!([VELOCITA, SUA_VELOCITA, GIOCO, CERCHIO, DISTANZA, CAMPO].map(|p| INIZIO[p.0][p.1]), [0, 2, 1, 2, 1, 0]);
        // ogni interruttore a scelta multipla fa qualcosa
        for p in [PROTEZIONI, INFINITI, NOTANO, FERMI, RESISTONO] {
            for v in 0..voci(p) {
                let fa = COMANDATI.iter().any(|c| (c.0, c.1) == (p, v)) || TOPPE.iter().any(|c| (c.0, c.1) == (p, v)) || p == PROTEZIONI && (v == 1 || v == 2);
                assert!(fa, "{p:?} {v}");
            }
        }
        assert!([6, 33, 48, 80].iter().all(|s| nemica(*s)) && [0, 1, 2, 10, 23, 26, 46, 47, 77].iter().all(|s| !nemica(*s)));
        let (d, l) = nuova_visuale(4.0, 48.0, 2.4, 1.45);
        assert!((d - 9.6).abs() < 1e-3 && (l - 69.6).abs() < 1e-3);
        assert_eq!(nuova_visuale(0.0, 0.0, 2.4, 1.45), (0.0, 0.0));
    }
    /// Il codice che si usa e si cambia e' davvero quello del gioco installato.
    #[test]
    fn codice_del_gioco() {
        let Some(g) = std::env::var_os("GIOCO") else { return };
        let d = std::fs::read(std::path::Path::new(&g).join("nightreign.exe")).unwrap();
        let n = |a: usize, l: usize| d[a..a + l].iter().rev().fold(0usize, |x, b| x << 8 | *b as usize);
        let pe = n(0x3c, 4);
        let sezioni = pe + 24 + n(pe + 20, 2);
        let nel_file = |r: usize| (0..n(pe + 6, 2)).map(|i| sezioni + 40 * i).find(|s| (n(s + 12, 4)..n(s + 12, 4) + n(s + 16, 4)).contains(&r)).map(|s| r - n(s + 12, 4) + n(s + 20, 4)).unwrap();
        let toppe = TOPPE.iter().map(|t| t.2).chain([CAMERA_LIBERA]);
        for (r, b) in CODICE.iter().copied().chain(toppe.map(|t| {
            assert_eq!(t.1.len(), t.2.len());
            (t.0, t.1)
        })) {
            let a = nel_file(r);
            assert_eq!(&d[a..a + b.len()], b, "{r:#x}");
        }
    }
    /// Volo, no clip e fermo mettono solo quello che serve, e solo nella nostra fisica.
    #[test]
    fn in_aria() {
        let (mut m, mut c) = (vec![0f32; 0x200], vec![9f32; 0x10]);
        (0..3).for_each(|k| m[POSTO / 4 + k] = k as f32);
        let (a, caduta) = (m.as_mut_ptr() as usize, c.as_mut_ptr() as usize);
        let b = |o: usize| leggi(a + o) as u8;
        unsafe {
            let mut v = Volo { fisica: a, caduta, spinta: Some([1.0, 2.0, 3.0]), ..Default::default() };
            assert_eq!(metti_in_aria(&mut v, a + 8), None);
            assert_eq!((b(SENZA_PESO), f32_a(caduta + 0x18)), (0, 9.0));
            assert_eq!(metti_in_aria(&mut v, a), None);
            assert_eq!((b(SENZA_PESO), b(FERMO), tre(a + SPINTA), f32_a(caduta + 0x18)), (1, 0, [1.0, 2.0, 3.0], 0.0));
            let mut v = Volo { fisica: a, caduta, fermo: true, strada: [0.5, 1.0, -1.0], ..Default::default() };
            assert_eq!(metti_in_aria(&mut v, a), Some([0.5, 2.0, 1.0]));
            // la strada si fa una volta sola
            assert_eq!((metti_in_aria(&mut v, a), b(FERMO)), (None, 1));
        }
        assert_eq!(quella_mossa([[0.1, 0.0], [0.0; 2], [0.0, 1.0]]), [0.0, 1.0]);
        assert_eq!(quella_mossa([[0.5, 0.0], [0.0, 1.0], [0.0; 2]]), [0.5, 0.0]);
        assert_eq!(quella_mossa([[f32::NAN, 0.0], [0.0; 2], [0.0; 2]]), [0.0; 2]);
    }
    /// Un personaggio finto: vita e PA, blocchi, velocita' e resistenze si leggono e si scrivono al posto giusto.
    #[test]
    fn personaggio_finto() {
        let blocco_di = |n: usize| vec![0u64; n / 8 + 1];
        let (mut corpo, mut pezzi, mut dati, mut andatura, mut resiste, mut ctrl, mut mente) = (blocco_di(0x800), blocco_di(0x200), blocco_di(0x400), blocco_di(0x1900), blocco_di(0x100), blocco_di(0x100), blocco_di(0x40));
        let a = |v: &mut Vec<u64>| v.as_mut_ptr() as u64;
        pezzi[0] = a(&mut dati);
        pezzi[0x20 / 8] = a(&mut resiste);
        pezzi[0x28 / 8] = a(&mut andatura);
        ctrl[0xc8 / 8] = a(&mut mente);
        corpo[PEZZI / 8] = a(&mut pezzi);
        corpo[0x60 / 8] = a(&mut ctrl);
        dati[PV / 8] = 900 << 32 | 250;
        let c = a(&mut corpo) as usize;
        unsafe {
            numero(pezzo(c, 0x28) + ANDATURA, 1.0);
            assert_eq!((quanti(c, PV), com_e(c)), ([250, 900], 0x280));
            fai(0, Some(c), VITA, 1);
            assert_eq!(quanti(c, PV), [450, 900]);
            fai(0, Some(c), VITA, 2);
            assert_eq!(quanti(c, PV), [900, 900]);
            for v in 0..4 {
                fai(0, Some(c), BLOCCATO, v);
                assert_eq!(com_e(c), 0x280 | 1 << v);
                fai(0, Some(c), BLOCCATO, v);
            }
            fai(0, Some(c), SUA_VELOCITA, 4);
            assert_eq!(com_e(c), 0x480);
            // quello che non si e' acceso non si tocca; "Nessuno" e "Intoccabile" si accendono e si spengono
            let prima = (corpo.clone(), dati.clone());
            applica(&INIZIO, c);
            assert_eq!((&corpo, &dati), (&prima.0, &prima.1));
            let mut s = con(DIFESE, 4);
            s[PROTEZIONI.0][PROTEZIONI.1] = 0b10;
            applica(&s, c);
            assert!(acceso(c + SUOI, 8) && acceso(pezzo(c, 0) + 0x189, 8));
            applica(&INIZIO, c);
            assert_eq!((&corpo, &dati), (&prima.0, &prima.1));
            // la velocita' torna normale una volta sola
            applica(&con(VELOCITA, 3), c);
            assert_eq!(f32_a(pezzo(c, 0x28) + ANDATURA), 2.0);
            applica(&INIZIO, c);
            assert_eq!(f32_a(pezzo(c, 0x28) + ANDATURA), 1.0);
            let r = resiste.as_mut_ptr() as *mut i32;
            for (i, v) in [5, 0, 80, 70, 1, 2, 3, 100, 90, 80, 0, 60, 50, 40].into_iter().enumerate() {
                *r.add(4 + i) = v;
            }
            niente_stati(r as usize + 0x10);
            assert_eq!((0..7).map(|i| *r.add(4 + i)).collect::<Vec<_>>(), [100, 90, 80, 70, 60, 50, 40]);
        }
    }
    /// In ogni pagina tutto sta dentro il riquadro, niente sovrapposto, e i testi ci stanno; anche con tutto acceso.
    #[test]
    fn finestra_in_ordine() {
        pulito();
        for p in 0..PAGINE.len() {
            let mut s = aperto(p);
            for tutto in [false, true] {
                if tutto {
                    for (r, riga) in PAGINE[p].1.iter().enumerate().filter(|x| x.1.tante) {
                        s.scelte[p][r] = (1 << riga.voci.len()) - 1;
                    }
                    s.suo = 0x28f;
                }
                let v = s.vista();
                assert_eq!(v.mancati, 0, "pagina {p}");
                assert_eq!(v.zone.len(), PAGINE.len() + PAGINE[p].1.iter().map(|r| r.voci.len()).sum::<usize>());
                for (i, (r, a)) in v.zone.iter().enumerate() {
                    assert!(r[0] >= MENU[0] + 24.0 && r[0] + r[2] <= MENU[0] + MENU[2] - 24.0 && r[1] >= MENU[1] && r[1] + r[3] <= 925.0, "{a:?} fuori {r:?}");
                    for (q, b) in &v.zone[i + 1..] {
                        assert!(r[0] + r[2] <= q[0] || q[0] + q[2] <= r[0] || r[1] + r[3] <= q[1] || q[1] + q[3] <= r[1], "{a:?} sopra {b:?}");
                    }
                }
            }
            for gruppo in [false, true] {
                (s.gruppo, s.suo) = (gruppo, 0);
                assert!(largo(s.avviso(), 16.5) < MENU[2] - 60.0);
            }
        }
        assert!(PAGINE.iter().all(|p| p.1.len() <= RIGHE && largo(p.0, 17.0) < PAGINA[1] - 10.0));
        for r in PAGINE.iter().flat_map(|p| p.1) {
            assert!(largo(r.nome, 21.0) < 420.0 && largo(r.cosa, 16.5) < 420.0, "{}", r.nome);
            r.voci.iter().for_each(|v| assert!(largo(v, 17.0) < SCELTA[1] - 10.0, "{v}"));
        }
    }
    /// Coi tasti si arriva a ogni voce di ogni pagina; una scelta ne spegne un'altra, quelle `tante` no.
    #[test]
    fn si_sceglie_coi_tasti() {
        pulito();
        let mut s = aperto(0);
        for p in 0..PAGINE.len() {
            assert_eq!((s.pagina, s.fuoco), (p, Some(s.inizio())));
            let righe = PAGINE[p].1;
            if p == BERSAGLIO {
                s.premi(fuoco::A);
                assert!(suoni::negato() && CHIESTE.lock().unwrap().is_empty());
                SUO.store(0x280, SeqCst);
                s.sempre();
            }
            for (r, riga) in righe.iter().enumerate() {
                s.fuoco = Some(Az::Voce(0, 0));
                (0..r).for_each(|_| s.premi(fuoco::GIU));
                for v in 0..riga.voci.len() {
                    assert_eq!(s.fuoco, Some(Az::Voce(r, v)));
                    if (p, r, v) != (0, 4, 3) {
                        s.premi(fuoco::A);
                        let chiesta = CHIESTE.lock().unwrap().pop();
                        let torna = [POSIZIONE_1, POSIZIONE_2].contains(&(p, r)) && v == 1;
                        assert_eq!(suoni::negato(), torna);
                        assert_eq!(chiesta, Some(((p, r), v)).filter(|_| !torna && (p == BERSAGLIO || v >= riga.azioni)));
                        assert!(chiesta.is_some() || torna || s.accesa(r, v), "{} {v}", riga.nome);
                    }
                    s.premi(fuoco::DESTRA);
                }
            }
            SUO.store(0, SeqCst);
            s.premi(RB);
        }
        // giro completo, e indietro
        assert_eq!(s.pagina, 0);
        s.premi(fuoco::LB);
        assert_eq!((s.pagina, ULTIMA_PAGINA.load(SeqCst)), (4, 4));
        s.premi(RB);
        assert_eq!((s.scelte[0], quale(&s.scelte, FERMI)), ([4, 4, 0b1111, 0b11111, 0, 0], 0b111));
        // riaccendere una delle tante la spegne; "Tutto normale" spegne ogni cosa
        s.usa(Az::Voce(PROTEZIONI.1, 1));
        assert_eq!(quale(&s.scelte, PROTEZIONI), 0b1101);
        s.usa(Az::Voce(SUBITO.1, 3));
        assert_eq!((s.scelte, *SCELTE.lock().unwrap()), (INIZIO, INIZIO));
        // indietro la chiude una volta sola, e il gioco non deve accorgersene
        assert!(!s.fuori() && !s.esce());
        s.premi(fuoco::B);
        assert!(!s.fuori() && Schermo::esce(&mut s) && !Schermo::esce(&mut s));
        // senza personaggio non si cambia niente
        DENTRO.store(false, SeqCst);
        s.usa(Az::Voce(0, 1));
        assert!(suoni::negato() && s.scelte == INIZIO);
        ULTIMA_PAGINA.store(0, SeqCst);
    }
    #[test]
    fn anteprima_mod_menu() {
        let Ok(dove) = std::env::var("ANTEPRIMA") else { return };
        pulito();
        for p in 0..PAGINE.len() {
            let mut s = aperto(p);
            s.scelte = [[3, 2, 0b101, 0b11011, 0, 0], [0b01, 0b001, 0, 0, 0, 0], INIZIO[2], [2, 1, 1, 0, 0, 0], [1, 0, 2, 1, 1, 0b001]];
            s.suo = 0x285;
            s.fuoco = Some(Az::Voce(1, 2));
            let righe: Vec<String> = s.vista().quadro.0.iter().map(|e| format!("{}\t{}\t{}\t{}\t{}\t{}\t{}", e.nome, e.x, e.y, e.sx, e.sy, e.colore.map_or(String::new(), crate::colore::hex), e.testo.clone().unwrap_or("\u{1}".into()))).collect();
            std::fs::write(format!("{dove}/quadro_menu_{p}.txt"), righe.join("\n")).unwrap();
        }
    }
}
