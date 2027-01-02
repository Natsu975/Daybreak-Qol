//! Finestra dell'arena: boss, difficolta' e armi prima di partire. Sta nella stessa schermata della finestra dei colori
//! (gruppo "Arena" di 01_071_SkinEditor) e usa gli stessi pezzi del gioco. Col motore parla solo coi file di `arena_dati`.
use crate::{arena_dati::*, arena_numeri::{lettera, Numeri, Schede, SCALE, STATI, TIPI}, azione, boss::da_serie, compagno::{self, Parte}, finestra::{self, *}, fuoco, gioco::*, lista::Riquadro, passive::{self, Addosso, Passiva, CONTEGGI, CONTI, GRUPPI}, penombra::{self, Penombra}, poteri::{Serie, RARITA}, scrivi};
use std::{ffi::c_void, sync::Mutex};

type Tela = finestra::Tela<Az>;
type Vista = finestra::Vista<Az>;

/// Il punto da cui si allarga: il bottone "Arena" in fondo alla lista delle spedizioni.
const NASCE: Riquadro = [85.0, 842.0, 470.0, 68.0];
const NOMI_MENU: [&str; 4] = ["Boss", "Difficoltà", "Armi", "Passive"];
/// I pannelli della Boss Rush, sempre aperti, e quanto sono larghi: sono tre, il quarto si chiude.
const NOMI_RUSH: [&str; 4] = ["Serie", "Penombra", "Come funziona", ""];
const LARGHI_RUSH: [f32; 4] = [4.6, 1.7, 2.7, 0.0];
/// Mentre si sceglie un boss della propria serie: al posto di "Come funziona" c'e' l'elenco, e gli serve spazio.
const LARGHI_TUA: [f32; 4] = [4.1, 1.5, 3.4, 0.0];
const QUALE_BOSS: [&str; 3] = ["Il tuo primo boss", "Il tuo secondo boss", "Il tuo terzo boss"];
/// Un pannello piu' stretto di cosi' non si disegna.
const STRETTO: f32 = 60.0;
const COME_RUSH: [(&str, &str); 6] = [
    ("Tre piani, poi il Signore della Notte", "Tre boss per piano, sempre più forti"),
    ("Parti dal livello 2", "Con le armi del tuo personaggio e 3 ampolle"),
    ("Grazia e mercante nelle pause", "Dopo ogni boss, una quindicina di secondi per prendere i premi"),
    ("Rune dopo ogni boss", "Per salire di livello o per il mercante: per tutti e due non bastano"),
    ("Da soli, due premi per boss", "Un potenziamento e un'arma; tre premi a fine piano"),
    ("Più punti, più Profondità", "La difficoltà sale da sola con la Penombra"),
];

/// Le due righe della Boss Rush: 0 a caso, e quella del giocatore.
const LA_TUA: usize = 1;
const QUANTE_RELIQUIE: [&str; 2] = ["3 reliquie", "6 reliquie"];
/// Quanto resta ogni riga dell'incontro col compagno di prova.
const LEGGI: f32 = 1.3;
/// Quanto ci mettono i numeri dell'arma a passare dai vecchi ai nuovi.
const CONTA: f32 = 0.45;
/// Altezza della scheda con immagine, numeri e abilita'.
const SCHEDA: f32 = 170.0;
/// Cosa succede a quello che non si sceglie.
const CASO: &str = "A caso, come in partita";
/// Un posto per gli effetti lasciato vuoto.
fn nessuno(posto: usize) -> &'static str {
    if posto == POSTO_MALUS { "Nessun malus" } else { "Nessun effetto" }
}
/// Come gli sfondi delle armi nel gioco: grigio, blu, viola e oro.
const COLORI_RARITA: [&str; 4] = ["#b4b6b8", "#74aee8", "#b98cf0", ORO];
/// Le armi rosse della Profondita': immagine dello sfondo e nome.
const ROSSA: usize = 10;
const PROFONDITA: &str = "Profondità";
fn nome_rarita(k: usize) -> &'static str {
    RARITA.get(k).copied().unwrap_or(PROFONDITA)
}
fn colore_rarita(k: usize) -> &'static str {
    COLORI_RARITA.get(k).copied().unwrap_or(ROSSO)
}
fn icona_elemento(e: &str) -> &'static str {
    match e {
        "magia" => "MENU_PropertyIcon_40146",
        "fuoco" => "MENU_PropertyIcon_40148",
        "fulmine" => "MENU_PropertyIcon_40150",
        "sacro" => "MENU_PropertyIcon_40145",
        "veleno" => "MENU_PropertyIcon_31230",
        "sangue" => "MENU_PropertyIcon_31232",
        "gelo" => "MENU_PropertyIcon_31233",
        _ => "MENU_PropertyIcon_34101",
    }
}
/// L'arma sul suo sfondo dentro `r`, con l'elemento nell'angolo; `lato` e' la grandezza dell'arma.
fn ritratto(z: &mut Tela, r: Riquadro, lato: f32, rarita: usize, icona: &str, elemento: Option<&str>) {
    let [x, y, w, h] = r;
    sfondo(z, r, rarita);
    if !icona.is_empty() {
        z.icona(x + (w - lato) / 2.0, y + (h - lato) / 2.0, lato, icona);
    }
    if let Some(e) = elemento {
        let l = if w > 80.0 { 30.0 } else { 20.0 };
        z.icona(x + w - l * 0.85, y + h - l * 0.85, l, icona_elemento(e));
    }
}
/// Sfondo della rarita' dentro `r`; il suo fumo esce in alto a destra, come nel gioco.
fn sfondo(z: &mut Tela, [x, y, w, h]: Riquadro, rarita: usize) {
    // l'immagine e' 392x356: la parte piena va da (0, 78) a (245, 355)
    let (kx, ky) = (w / 245.0, h / 277.0);
    z.immagine([x, y - 78.0 * ky, 392.0 * kx, 356.0 * ky], &format!("MENU_In_RaritySlot_{rarita:02}"));
}
/// Una spiegazione comincia maiuscola e finisce col punto: nel gioco e nel catalogo non sempre e' cosi'.
fn frase(t: &str) -> String {
    let t = t.trim();
    let Some(c) = t.chars().next() else { return String::new() };
    let fine = if t.ends_with(['.', '!', '?', ':', '…']) { "" } else { "." };
    format!("{}{}{fine}", c.to_uppercase(), &t[c.len_utf8()..])
}
/// Un numero della scheda, da [adesso, alla fine, confronto]: verde se migliora, rosso se peggiora.
fn numero([ora, fine, base]: [f32; 3]) -> (&'static str, String) {
    let colore = if (fine - base).abs() < 0.5 { "" } else if fine > base { VERDE } else { ROSSO };
    (colore, format!("{ora:.0}"))
}

/// In che mano finisce l'arma di un posto: prima le tre della destra.
fn mano(posto: usize) -> String {
    format!("{} {}", if posto < 3 { "Destra" } else { "Sinistra" }, posto % 3 + 1)
}

/// Cosa si sceglie nella parte destra del menu delle armi.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lato {
    Arma,
    /// Abilita' e incantesimi.
    Poteri,
    Effetti,
}
/// Tutto quello che si puo' premere. E' anche il posto del riquadro di tastiera e controller.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Az {
    Salva,
    Capo(usize),
    Categoria(usize),
    Cerca,
    Riga(usize),
    Diff(usize),
    Livello(u32),
    Modo(usize),
    Posto(usize),
    TutteCasuali,
    Svuota,
    /// Via tutte le scelte, di ogni menu; premuto di nuovo le rimette.
    SvuotaTutto,
    Lato(Lato),
    /// Tipo di arma o categoria di effetti: prima, elenco, dopo.
    Giro(i32),
    Elemento(usize),
    /// 0 l'abilita', 1 e 2 gli incantesimi.
    PostoPotere(usize),
    PostoEffetto(usize),
    /// Una delle rarita' possibili dell'arma.
    Rarita(usize),
    VuotaPosto(usize),
    /// Mette a posto quello che in partita non si trova.
    Aggiusta,
    /// Gruppo di passive.
    Gruppo(usize),
    /// Un conteggio in su o in giu'.
    Conta(usize, bool),
    TogliPassive,
    /// Tutte e sei le reliquie, o solo tre.
    Reliquie(bool),
    Respawn(bool),
    /// Arena con un boss, o Boss Rush.
    Rush(bool),
    /// Una serie della Boss Rush: 0 a caso, o `LA_TUA`.
    Serie(usize),
    /// Un posto della propria serie: apre l'elenco dei boss.
    Tuo(usize),
    /// Che parte fa il compagno di prova.
    Prova(Parte),
    Conferma,
}
/// Perche' l'arma scelta in partita non si trova, e come fare.
#[derive(Clone, PartialEq, Debug)]
struct Guaio {
    problema: String,
    rimedio: String,
    fare: Option<Rimedio>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Rimedio {
    Rarita(Rarita),
    /// In questo posto metti quest'altro effetto, o lascia fare al gioco.
    Effetto(usize, Option<u32>),
    /// Tutti gli effetti di nuovo a caso.
    Tutti,
    Normale(u32),
}
/// Cosa succede scegliendo una riga dell'elenco aperto.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cosa {
    Boss(Option<u32>),
    /// Boss e difficolta' li sceglie un altro del gruppo.
    Compagno,
    Arma(Posto),
    Tipo(usize),
    Potere(Option<u32>),
    Effetto(Option<u32>),
    Passiva(u32),
}
struct Riga {
    testo: String,
    scelta: bool,
    spenta: bool,
    cosa: Cosa,
}
pub struct Stato {
    c: Catalogo,
    s: Scelta,
    salvata: Scelta,
    /// Com'era prima di "Svuota tutto".
    svuotata: Option<Scelta>,
    motore: Option<Motore>,
    menu: Option<usize>,
    categoria: usize,
    /// Quale boss della propria serie si sta scegliendo.
    tuo: usize,
    tipo: usize,
    tipi: bool,
    posto: usize,
    lato: Lato,
    posto_potere: usize,
    /// Cosa accendono le reliquie addosso: per i conteggi.
    addosso: Addosso,
    posto_effetto: usize,
    cat_effetti: usize,
    passive: Vec<Passiva>,
    gruppo: usize,
    testo: String,
    scrive: bool,
    scorri: usize,
    fuoco: Option<Az>,
    fonte: Fonte,
    avviso: String,
    uscita: bool,
    /// Premuto Avvia, e la scelta e' salvata: la finestra si chiude e si parte.
    avvia: bool,
    ps: bool,
    /// Larghezze dei menu prima dell'ultimo cambio e a che punto e' il passaggio.
    da: [f32; 4],
    t: f32,
    nata: f32,
    /// Trascinando la barra: distanza fra il puntatore e la cima del cursore.
    presa: Option<f32>,
    tabella: Schede,
    /// C'e' il tasto del compagno di prova.
    prova: bool,
    /// L'incontro col compagno di prova, da mostrare prima di partire: le righe e da quanti secondi si leggono.
    incontro: Option<(Vec<String>, f32)>,
    /// Statistiche mostrate: da dove, verso dove e a che punto.
    conta: (Numeri, Numeri, f32),
    /// La graduatoria di questo PC, e se il suo simbolo e' pronto da mostrare.
    penombra: Penombra,
    simbolo: bool,
}
impl Stato {
    pub fn nuovo(c: Catalogo, scelta: Option<Scelta>, motore: Option<Motore>) -> Self {
        let s = scelta.unwrap_or_else(|| Scelta::vuota(&c));
        let mut r = Stato {
            salvata: s.clone(),
            svuotata: None,
            s,
            motore,
            menu: None,
            categoria: 0,
            tuo: 0,
            tipo: 0,
            tipi: false,
            posto: 0,
            lato: Lato::Arma,
            posto_potere: 0,
            posto_effetto: 0,
            addosso: vec![],
            cat_effetti: 0,
            passive: vec![],
            gruppo: 0,
            testo: String::new(),
            scrive: false,
            scorri: 0,
            fuoco: None,
            fonte: Fonte::Mouse,
            avviso: String::new(),
            uscita: false,
            avvia: false,
            ps: false,
            da: [0.0; 4],
            t: 1.0,
            nata: 0.0,
            presa: None,
            tabella: Schede::default(),
            prova: false,
            incontro: None,
            conta: (Numeri::default(), Numeri::default(), 1.0),
            penombra: Penombra::default(),
            simbolo: false,
            c,
        };
        r.da = r.larghezze_finali();
        r
    }
    /// Con le tabelle del gioco si sa anche quali abilita' e incantesimi puo' avere ogni arma.
    fn con_tabella(mut self, t: Schede, passive: Vec<Passiva>) -> Self {
        (self.tabella, self.passive) = (t, passive);
        self.sistema();
        (self.salvata.poteri, self.salvata.rarita, self.salvata.passive) = (self.s.poteri.clone(), self.s.rarita.clone(), self.s.passive.clone());
        self
    }
    /// Toglie dalla scelta quello che non si puo' avere.
    fn sistema(&mut self) {
        self.s.sistema(&self.c);
        if self.tabella.armi.is_empty() {
            return;
        }
        for (p, r) in self.s.armi.iter().zip(&mut self.s.rarita) {
            let puo = if let Posto::Arma(a) = p { self.tabella.poteri.rarita(*a, self.c.arma(*a).map_or(0, |a| a.livello)) } else { vec![] };
            if !puo.contains(r) {
                *r = Rarita::Sua;
            }
        }
        let ci_sono = &self.passive;
        self.s.passive.retain(|p| ci_sono.iter().any(|x| x.id == *p));
        for (p, v) in self.s.armi.iter().zip(&mut self.s.poteri) {
            self.tabella.poteri.sistema(if let Posto::Arma(a) = p { Some(*a) } else { None }, v);
        }
    }
    // ---- scheda dell'arma ----
    /// La riga dell'elenco sotto il puntatore.
    fn sotto(&self) -> Option<Cosa> {
        if let Some(Az::Riga(i)) = self.fuoco { self.righe().get(i).map(|r| r.cosa) } else { None }
    }
    /// L'arma mostrata nella scheda: quella sotto il puntatore, altrimenti quella del posto.
    fn in_scheda(&self) -> Posto {
        let mia = self.s.armi[self.posto];
        if self.menu != Some(2) || self.s.modo != SCELTE || self.lato != Lato::Arma {
            return mia;
        }
        if let Some(Az::Elemento(k)) = self.fuoco {
            return self.versione(k).map_or(mia, Posto::Arma);
        }
        match self.sotto() {
            Some(Cosa::Arma(p)) if !self.la_stessa(p) => p,
            _ => mia,
        }
    }
    /// E' l'arma del posto, magari con un altro elemento?
    fn la_stessa(&self, p: Posto) -> bool {
        match p {
            Posto::Arma(i) => self.arma().is_some_and(|a| a.id == i || a.varianti.iter().any(|v| v.0 == i)),
            p => p == self.s.armi[self.posto],
        }
    }
    /// Quelli scelti e, nel posto aperto, quello sotto il puntatore.
    fn effetti_in_scheda(&self) -> [Option<u32>; 3] {
        let mut e = self.s.effetti[self.posto];
        if let Some(Cosa::Effetto(x)) = self.sotto() {
            if x.is_none_or(|x| !contrasta(&self.c, &e, self.posto_effetto, x)) {
                e[self.posto_effetto] = x;
            }
        }
        e
    }
    fn numeri_di(&self, p: Posto) -> Numeri {
        let Posto::Arma(a) = p else { return Numeri::default() };
        let (effetti, gradini) = if self.la_stessa(p) { (self.effetti_in_scheda(), self.s.rarita[self.posto].gradino()) } else { ([None; 3], 0) };
        self.tabella.con_gradini(a, gradini, &effetti).unwrap_or_default()
    }
    // ---- rarita', e se in partita si trova ----
    fn rarita_possibili(&self) -> Vec<Rarita> {
        let Posto::Arma(a) = self.s.armi[self.posto] else { return vec![] };
        self.tabella.poteri.rarita(a, self.arma().map_or(0, |a| a.livello))
    }
    /// Quale sfondo, nome e colore ha un'arma con questa rarita'.
    fn che_rarita(&self, arma: u32, r: Rarita) -> usize {
        if r == Rarita::Rossa { ROSSA } else { (self.tabella.poteri.di(arma).rarita + r.gradino() as usize).min(3) }
    }
    /// L'arma di un posto con questa rarita' e questi effetti esce, in partita?
    fn esce(&self, r: Rarita, e: &[Option<u32>; 3]) -> bool {
        matches!(self.s.armi[self.posto], Posto::Arma(a) if self.tabella.poteri.uscite.esce(a, r, e))
    }
    fn sbaglia(&self, k: usize) -> String {
        match self.s.effetti[self.posto][k] {
            Some(0) => nessuno(k).into(),
            e => e.and_then(|e| self.c.effetto(e)).map_or("?".into(), |e| format!("«{}»", e.nome)),
        }
    }
    /// Niente se quest'arma cosi' com'e' in partita si puo' trovare.
    fn guaio(&self) -> Option<Guaio> {
        let Posto::Arma(id) = self.s.armi[self.posto] else { return None };
        let (u, r, e) = (&self.tabella.poteri.uscite, self.s.rarita[self.posto], self.s.effetti[self.posto]);
        if u.vuote() || u.esce(id, r, &e) {
            return None;
        }
        let guaio = |problema: String, rimedio: &str, fare| Some(Guaio { problema, rimedio: rimedio.into(), fare });
        let sua = nome_rarita(self.che_rarita(id, Rarita::Sua));
        if !u.c_e(id) {
            let normale = self.arma().map(|a| a.id).filter(|b| *b != id && u.c_e(*b));
            return match normale {
                Some(b) => guaio("La versione con questo elemento non esce mai".into(), "metti quella normale, l'elemento può darlo un effetto", Some(Rimedio::Normale(b))),
                None => guaio("In partita quest'arma non esce mai".into(), "è di un personaggio, scegline un'altra", None),
            };
        }
        if let Rarita::Piu(_) = r {
            if u.esce(id, Rarita::Sua, &e) {
                return guaio(format!("In partita quest'arma è sempre {}", sua.to_lowercase()), "rimetti la sua rarità", Some(Rimedio::Rarita(Rarita::Sua)));
            }
        }
        // le altre rarita' con cui questi effetti escono
        if r != Rarita::Rossa && u.esce(id, Rarita::Rossa, &e) {
            return guaio("Questi effetti escono solo sulle armi rosse".into(), "scegli la rarità Profondità", Some(Rimedio::Rarita(Rarita::Rossa)));
        }
        let con = |k: usize, x: Option<u32>| {
            let mut e = e;
            e[k] = x;
            e
        };
        if r == Rarita::Rossa && e[POSTO_MALUS] == Some(0) && u.esce(id, r, &con(POSTO_MALUS, None)) {
            return guaio("Un'arma rossa ha sempre un malus".into(), "lascialo a caso, o scegline uno", Some(Rimedio::Effetto(POSTO_MALUS, None)));
        }
        if r == Rarita::Rossa && u.esce(id, Rarita::Sua, &e) {
            return guaio("Rossa, con questi effetti non esce".into(), "rimetti la sua rarità", Some(Rimedio::Rarita(Rarita::Sua)));
        }
        let r = if r == Rarita::Rossa { r } else { Rarita::Sua };
        let scelti: Vec<usize> = (0..3).filter(|k| e[*k].is_some()).collect();
        // lo stesso effetto, ma della forza giusta per quest'arma
        for k in &scelti {
            let Some(x) = e[*k].and_then(|x| self.c.effetto(x)) else { continue };
            let a = self.arma()?;
            if let Some(y) = self.c.effetti.iter().find(|y| y.nome == x.nome && y.id != x.id && a.gruppo.contains(&y.id) && u.esce(id, r, &con(*k, Some(y.id)))) {
                return guaio(format!("{} qui esce con un'altra forza", self.sbaglia(*k)), "metti quella giusta per quest'arma", Some(Rimedio::Effetto(*k, Some(y.id))));
            }
        }
        // prima si tocca quello che da solo non esce, poi l'ultimo scelto
        let da_solo = |k: usize| {
            let mut s = [None; 3];
            s[k] = e[k];
            u.esce(id, r, &s)
        };
        let mut ordine = scelti.clone();
        ordine.sort_by_key(|k| (da_solo(*k), 3 - k));
        if let Some(k) = ordine.into_iter().find(|k| u.esce(id, r, &con(*k, None))) {
            let nome = self.sbaglia(k);
            let perche = if e[k] == Some(0) { format!("Nel posto {} in partita c'è sempre un effetto", k + 1) } else if !da_solo(k) { format!("{nome} su quest'arma non esce") } else if r != Rarita::Rossa && scelti.iter().filter(|k| e[**k] != Some(0)).count() > 1 { format!("{nome} non esce insieme agli altri") } else { format!("{nome} non esce con queste scelte") };
            let cambia = if k == POSTO_MALUS { "cambia il malus, o lascialo a caso".into() } else { format!("cambia l'effetto {}, o lascialo a caso", k + 1) };
            return guaio(perche, &cambia, Some(Rimedio::Effetto(k, None)));
        }
        guaio("Questi effetti insieme non escono".into(), "rimettili a caso e sceglili di nuovo", Some(Rimedio::Tutti))
    }
    /// Un effetto dell'elenco, messo nel posto aperto, va bene per la partita?
    fn effetto_esce(&self, x: Option<u32>) -> bool {
        let (r, mut e) = (self.s.rarita[self.posto], self.s.effetti[self.posto]);
        let r = if r == Rarita::Rossa { r } else { Rarita::Sua };
        e[self.posto_effetto] = None;
        if !self.esce(r, &e) {
            e = [None; 3]; // sbagliano gia' gli altri: questo si guarda da solo
        }
        e[self.posto_effetto] = x;
        self.esce(r, &e)
    }
    // ---- passive ----
    fn passiva(&self, id: u32) -> Option<&Passiva> {
        self.passive.iter().find(|p| p.id == id)
    }
    fn quante_passive(&self) -> usize {
        self.s.passive.len() + self.s.conteggi.iter().filter(|n| **n > 0).count()
    }
    fn numeri(&self) -> Numeri {
        self.numeri_di(self.in_scheda())
    }
    fn numeri_ora(&self) -> Numeri {
        self.conta.0.verso(&self.conta.1, morbido(self.conta.2))
    }
    fn icona_di(&self, p: Posto) -> String {
        if let Posto::Arma(a) = p { self.tabella.icona(a) } else { String::new() }
    }
    // ---- regole ----
    fn solo_ospite(&self) -> bool {
        self.motore.as_ref().is_some_and(|m| m.ospite == Some(false)) || crate::spedizioni::decide_il_capo()
    }
    /// Chi decide la difficolta', se non e' chi guarda.
    fn altri(&self) -> Option<&'static str> {
        if self.solo_ospite() { Some("Decide chi ospita") } else { Some("Decide il compagno").filter(|_| self.s.segue) }
    }
    fn qualcuno(&self) -> bool {
        self.c.boss.iter().any(|b| b.pronto && b.difficolta.contains(&self.s.difficolta))
    }
    /// Perche' non si puo' confermare.
    fn perche(&self) -> &'static str {
        if self.solo_ospite() || self.s.rush {
            return "";
        }
        match self.s.boss.and_then(|b| self.c.boss(b)) {
            None if !self.qualcuno() => "Nessun boss è ancora pronto",
            Some(b) if !b.pronto => "Il boss scelto non è ancora pronto",
            _ => "",
        }
    }
    /// Perche' non si puo' partire: oltre al boss servono le armi, che ognuno sceglie sul suo PC.
    fn fermo_qui(&self) -> &'static str {
        Some(self.perche()).filter(|p| !p.is_empty()).unwrap_or(self.manca())
    }
    /// Nella Boss Rush le armi non si scelgono.
    fn manca(&self) -> &'static str {
        if self.s.rush { "" } else { self.s.manca() }
    }
    fn cambiata(&self) -> bool {
        self.s != self.salvata
    }
    /// Senza nessuna scelta. Boss e difficolta' restano se li decide chi ospita.
    fn da_zero(&self) -> Scelta {
        let mut v = Scelta::vuota(&self.c);
        (v.serie, v.tua) = (self.s.serie, self.s.tua);
        if self.solo_ospite() {
            (v.boss, v.segue, v.difficolta) = (self.s.boss, self.s.segue, self.s.difficolta);
        }
        v
    }
    /// Appena svuotato tutto: si puo' ancora rimettere com'era.
    fn si_rimette(&self) -> bool {
        self.svuotata.is_some() && self.s == self.da_zero()
    }
    fn svuota_tutto(&mut self) {
        let zero = self.da_zero();
        let (nuova, prima, dice) = if self.si_rimette() {
            (self.svuotata.take().unwrap_or(zero), None, "Tutto rimesso com'era")
        } else if self.s == zero {
            return self.nega("È già tutto vuoto");
        } else {
            (zero, Some(self.s.clone()), "Svuotato tutto. Premi «Rimetti» per tornare com'era")
        };
        self.allarga(None);
        (self.s, self.svuotata) = (nuova, prima);
        (self.categoria, self.posto, self.lato, self.posto_potere, self.posto_effetto) = (0, 0, Lato::Arma, 0, 0);
        self.vai(Az::SvuotaTutto);
        self.dice(dice);
    }
    fn arma(&self) -> Option<&Arma> {
        match self.s.armi[self.posto] {
            Posto::Arma(a) => self.c.arma(a),
            _ => None,
        }
    }
    /// Numero della versione dell'arma: 0 quella normale, poi gli elementi.
    fn versione(&self, k: usize) -> Option<u32> {
        let a = self.arma()?;
        if k == 0 { Some(a.id) } else { a.varianti.get(k - 1).map(|v| v.0) }
    }
    /// Nome dell'arma, elemento compreso, e sotto il suo tipo.
    fn descrivi(&self, p: Posto) -> (String, String) {
        match p {
            Posto::Vuoto => ("Vuoto".into(), "Nessuna arma".into()),
            Posto::Caso => ("Casuale".into(), "Un'arma a caso".into()),
            Posto::Arma(i) => self.c.arma(i).map_or(("?".into(), String::new()), |a| (a.nome_di(i).into(), self.c.tipi[a.tipo].clone())),
        }
    }
    /// Elemento di un'arma, se non e' quella normale.
    fn elemento(&self, p: Posto) -> Option<&str> {
        let Posto::Arma(i) = p else { return None };
        self.c.arma(i)?.varianti.iter().find(|v| v.0 == i).map(|v| v.1.as_str())
    }
    /// Cosa c'e' di serie in un posto per gli effetti.
    fn di_serie(&self, k: usize) -> Serie {
        if let Posto::Arma(a) = self.s.armi[self.posto] { self.tabella.poteri.serie(a, self.s.rarita[self.posto])[k] } else { Serie::Niente }
    }
    fn nome_effetto(&self, k: usize, e: Option<u32>) -> String {
        let nome = |e: u32| self.c.effetto(e).map(|e| e.nome.clone());
        match (e, self.di_serie(k)) {
            (None, Serie::Caso) => CASO.into(),
            (None, Serie::Uno(e)) => nome(e).unwrap_or("Quello dell'arma".into()),
            (None | Some(0), _) => nessuno(k).into(),
            (Some(e), _) => nome(e).unwrap_or("?".into()),
        }
    }
    /// Posti per abilita' e incantesimi dell'arma scelta.
    fn posti_poteri(&self) -> Vec<usize> {
        if let Posto::Arma(a) = self.s.armi[self.posto] { self.tabella.poteri.posti(a) } else { vec![] }
    }
    /// Immagine, nome e se e' solo un'indicazione, per un'abilita' (posto 0) o un incantesimo.
    fn potere(&self, arma: u32, posto: usize, scelto: Option<u32>) -> (String, String, bool) {
        let p = &self.tabella.poteri;
        let serie = if posto == 0 { p.di(arma).abilita } else { Serie::Caso };
        match scelto.or(if let Serie::Uno(x) = serie { Some(x) } else { None }).and_then(|x| p.cerca(posto, x)) {
            Some(x) => (x.immagine(), x.nome.clone(), false),
            None => (String::new(), format!("{} a caso, fra {}", if posto == 0 { "Abilità" } else { "Incantesimo" }, p.quali(arma, posto).len()), true),
        }
    }
    fn cerca(&self) -> bool {
        !self.testo.trim().is_empty()
    }
    fn trovato(&self, t: &str) -> bool {
        let (t, cosa) = (semplice(t), semplice(&self.testo));
        cosa.split_whitespace().all(|p| t.contains(p))
    }
    /// Gli effetti che l'arma puo' avere nel posto aperto: bonus nei primi due, malus nel terzo.
    fn effetti_ammessi(&self) -> impl Iterator<Item = &Effetto> {
        let a = self.arma();
        self.c.effetti.iter().filter(move |e| a.is_some_and(|a| a.gruppo.contains(&e.id)) && self.c.va_nel_posto(self.posto_effetto, e))
    }
    /// Categorie che hanno almeno un effetto per il posto aperto.
    fn categorie_effetti(&self) -> Vec<usize> {
        (0..self.c.categorie_effetti.len()).filter(|k| self.effetti_ammessi().any(|e| e.categoria == *k)).collect()
    }
    /// Il boss scelto nell'elenco aperto: quello dell'arena, o un posto della propria serie.
    fn boss_ora(&self) -> Option<u32> {
        if self.s.rush { self.s.tua[self.tuo] } else { self.s.boss }
    }
    /// Nella propria serie ci vanno solo i boss del Colosseo.
    fn boss_ammesso(&self, b: &Boss) -> bool {
        !self.s.rush || da_serie(b.id).is_some()
    }
    fn categorie_boss(&self) -> Vec<usize> {
        (0..self.c.categorie.len()).filter(|k| !self.s.rush || self.c.della(*k).iter().any(|(b, _)| self.boss_ammesso(b))).collect()
    }
    fn gira_categoria(&mut self, v: i32) {
        let ci_sono = self.categorie_boss();
        let ora = ci_sono.iter().position(|k| *k == self.categoria).unwrap_or(0) as i32;
        self.cambia_categoria(ci_sono[(ora + v).rem_euclid(ci_sono.len() as i32) as usize]);
    }
    /// L'elenco aperto. Cercando si guarda in tutte le categorie.
    fn righe(&self) -> Vec<Riga> {
        let riga = |testo: String, scelta, spenta, cosa| Riga { testo, scelta, spenta, cosa };
        match self.menu {
            Some(0) => {
                let di = |b: &Boss, n: String| riga(n, self.boss_ora() == Some(b.id), !b.pronto || self.solo_ospite(), Cosa::Boss(Some(b.id)));
                if self.cerca() {
                    let mut visti = vec![];
                    return (0..self.c.categorie.len()).flat_map(|k| self.c.della(k)).filter(|(b, n)| self.boss_ammesso(b) && self.trovato(n) && !visti.contains(&b.id) && {
                        visti.push(b.id);
                        true
                    }).map(|(b, n)| di(b, n)).collect();
                }
                if self.s.rush {
                    let v = self.c.della(self.categoria).into_iter().filter(|(b, _)| self.boss_ammesso(b)).map(|(b, n)| di(b, n));
                    return std::iter::once(riga("A caso".into(), self.boss_ora().is_none(), self.solo_ospite(), Cosa::Boss(None))).chain(v).collect();
                }
                let mut v = vec![
                    riga("Casuale".into(), self.s.boss.is_none() && !self.s.segue, !self.qualcuno() || self.solo_ospite(), Cosa::Boss(None)),
                    riga("Lo sceglie un compagno".into(), self.s.segue, self.solo_ospite(), Cosa::Compagno),
                ];
                v.extend(self.c.della(self.categoria).into_iter().map(|(b, n)| di(b, n)));
                v
            }
            Some(2) if self.s.modo != SCELTE => vec![],
            Some(2) if self.tipi => self.c.tipi.iter().enumerate().map(|(i, t)| riga(format!("{t} ({})", self.c.armi.iter().filter(|a| a.tipo == i).count()), i == self.tipo, false, Cosa::Tipo(i))).collect(),
            Some(2) if self.lato == Lato::Poteri => {
                let Posto::Arma(arma) = self.s.armi[self.posto] else { return vec![] };
                let (p, k, ora) = (&self.tabella.poteri, self.posto_potere, self.s.poteri[self.posto]);
                let quali = p.quali(arma, k);
                if quali.is_empty() || !p.posti(arma).contains(&k) {
                    return vec![];
                }
                // lo stesso incantesimo due volte non serve
                let altro = if k == 0 { None } else { ora[3 - k] };
                let voci = quali.iter().filter_map(|x| Some((*x, p.cerca(k, *x)?)));
                let di = |(x, v): (u32, &crate::poteri::Potere)| riga(v.nome.clone(), ora[k] == Some(x), altro == Some(x), Cosa::Potere(Some(x)));
                if self.cerca() {
                    return voci.filter(|(_, v)| self.trovato(&format!("{} {}", v.nome, v.info))).map(di).collect();
                }
                std::iter::once(riga(CASO.into(), ora[k].is_none(), false, Cosa::Potere(None))).chain(voci.map(di)).collect()
            }
            Some(2) if self.lato == Lato::Effetti => {
                if self.arma().is_none_or(|a| a.effetti == 0) {
                    return vec![];
                }
                let ora = &self.s.effetti[self.posto];
                let k = self.posto_effetto;
                let qui = ora[k];
                let di = |e: &Effetto| riga(e.nome.clone(), qui == Some(e.id), contrasta(&self.c, ora, k, e.id), Cosa::Effetto(Some(e.id)));
                let ammessi = self.effetti_ammessi();
                if self.cerca() {
                    return ammessi.filter(|e| self.trovato(&format!("{} {}", e.nome, e.info))).map(di).collect();
                }
                let senza = self.di_serie(k) == Serie::Niente;
                let mut v = vec![riga(self.nome_effetto(k, None), qui.is_none() || senza && qui == Some(0), false, Cosa::Effetto(None))];
                if !senza {
                    v.push(riga(nessuno(k).into(), qui == Some(0), false, Cosa::Effetto(Some(0))));
                }
                v.extend(ammessi.filter(|e| e.categoria == self.cat_effetti).map(di));
                v
            }
            Some(2) => {
                let (posto, qui) = (self.s.armi[self.posto], self.arma().map(|a| a.id));
                let di = |a: &Arma| riga(a.nome.clone(), qui == Some(a.id), false, Cosa::Arma(Posto::Arma(a.id)));
                if self.cerca() {
                    return self.c.armi.iter().filter(|a| self.trovato(&a.nome)).map(di).collect();
                }
                let mut v = vec![riga("Casuale".into(), posto == Posto::Caso, false, Cosa::Arma(Posto::Caso)), riga("Vuoto".into(), posto == Posto::Vuoto, false, Cosa::Arma(Posto::Vuoto))];
                v.extend(self.c.armi.iter().filter(|a| a.tipo == self.tipo).map(di));
                v
            }
            Some(3) if self.gruppo == CONTEGGI && !self.cerca() => vec![],
            Some(3) => self.passive.iter().filter(|p| if self.cerca() { self.trovato(&format!("{} {}", p.nome, p.info)) } else { p.gruppo == self.gruppo }).map(|p| riga(p.nome.clone(), self.s.passive.contains(&p.id), false, Cosa::Passiva(p.id))).collect(),
            _ => vec![],
        }
    }
    // ---- azioni ----
    /// Come `dice`, per quello che non si puo' fare: si sente anche.
    fn nega(&mut self, t: impl Into<String>) {
        crate::suoni::nega();
        self.dice(t);
    }
    fn dice(&mut self, t: impl Into<String>) {
        self.avviso = t.into();
    }
    fn coi_tasti(&self) -> bool {
        self.fonte != Fonte::Mouse
    }
    /// Mostra la riga scelta, circa a meta' dell'elenco.
    fn alla_scelta(&mut self) -> usize {
        let i = self.righe().iter().position(|r| r.scelta).unwrap_or(0);
        self.scorri = i.saturating_sub(3);
        i
    }
    fn pulisci(&mut self) {
        self.testo.clear();
        self.scrive = false;
        self.scorri = 0;
    }
    fn allarga(&mut self, m: Option<usize>) {
        if m != self.menu {
            self.da = self.larghezze();
            self.t = 0.0;
        }
        self.menu = m;
        self.tipi = false;
        self.pulisci();
        match m {
            Some(0) => {
                let ci_sono = self.categorie_boss();
                if let Some(b) = self.boss_ora().and_then(|b| self.c.boss(b)).filter(|b| !b.categorie.contains(&self.categoria)) {
                    self.categoria = b.categorie[0];
                } else if !ci_sono.contains(&self.categoria) {
                    self.categoria = ci_sono.first().copied().unwrap_or(0);
                }
                let i = self.alla_scelta();
                self.vai(Az::Riga(i));
            }
            Some(1) => self.vai(Az::Diff(self.s.difficolta)),
            Some(2) => {
                self.al_posto();
                self.vai(Az::Modo(self.s.modo));
            }
            Some(_) => self.vai(Az::Gruppo(self.gruppo)),
            None => self.vai(self.inizio()),
        }
    }
    /// Si e' cambiato posto o arma: l'elenco mostra quello che c'e' dentro.
    fn al_posto(&mut self) {
        self.tipi = false;
        self.pulisci();
        if let Some(t) = self.arma().map(|a| a.tipo) {
            self.tipo = t;
        }
        self.posto_effetto = self.posto_effetto.min(self.arma().map_or(1, |a| a.effetti.max(1)) - 1);
        let posti = self.posti_poteri();
        if !posti.contains(&self.posto_potere) {
            self.posto_potere = posti.first().copied().unwrap_or(0);
        }
        if self.lato == Lato::Effetti {
            self.all_effetto();
        } else {
            self.alla_scelta();
        }
    }
    /// Dal nome del lato alla prima cosa da scegliere, se c'e'.
    fn al_lato(&mut self) {
        match self.lato {
            Lato::Poteri if !self.posti_poteri().is_empty() => self.vai(Az::PostoPotere(self.posto_potere)),
            Lato::Effetti if self.arma().is_some_and(|a| a.effetti > 0) => self.vai(Az::PostoEffetto(self.posto_effetto)),
            _ => {}
        }
    }
    fn all_effetto(&mut self) {
        self.pulisci();
        let cat = self.s.effetti[self.posto][self.posto_effetto].and_then(|e| self.c.effetto(e)).map(|e| e.categoria);
        let ci_sono = self.categorie_effetti();
        self.cat_effetti = cat.or(ci_sono.contains(&self.cat_effetti).then_some(self.cat_effetti)).or(ci_sono.first().copied()).unwrap_or(0);
        self.alla_scelta();
    }
    fn prossimo(&mut self) {
        if self.posto + 1 < self.s.armi.len() {
            self.posto += 1;
            self.lato = Lato::Arma;
            self.al_posto();
            self.vai(Az::Posto(self.posto));
        } else {
            self.vai(Az::Conferma);
        }
    }
    fn gira(&mut self, v: i32) {
        self.pulisci();
        let gira = |v_: &[usize], ora: usize| v_.iter().position(|k| *k == ora).map_or(ora, |k| v_[(k as i32 + v).rem_euclid(v_.len() as i32) as usize]);
        match self.lato {
            Lato::Effetti => self.cat_effetti = gira(&self.categorie_effetti(), self.cat_effetti),
            Lato::Poteri => {
                self.posto_potere = gira(&self.posti_poteri(), self.posto_potere);
                self.alla_scelta();
            }
            Lato::Arma => {
                self.tipi = false;
                self.tipo = (self.tipo as i32 + v).rem_euclid(self.c.tipi.len() as i32) as usize;
            }
        }
        if matches!(self.fuoco, Some(Az::Riga(_))) {
            self.vai(Az::Riga(0));
        }
    }
    fn cambia_gruppo(&mut self, k: usize) {
        self.gruppo = k;
        self.pulisci();
        if matches!(self.fuoco, Some(Az::Riga(_) | Az::Conta(..))) {
            self.vai(Az::Gruppo(k));
        }
    }
    /// Svuota un posto delle armi: anche effetti, abilita' e rarita'.
    fn vuota(&mut self, i: usize) {
        self.s.armi[i] = Posto::Vuoto;
        (self.s.effetti[i], self.s.poteri[i], self.s.rarita[i]) = ([None; 3], [None; 3], Rarita::Sua);
        self.posto = i;
        self.al_posto();
        self.vai(Az::Posto(i));
    }
    fn cambia_categoria(&mut self, k: usize) {
        self.categoria = k;
        self.pulisci();
        if matches!(self.fuoco, Some(Az::Riga(_))) {
            self.vai(Az::Riga(0));
        }
    }
    /// Un boss nella propria serie. Riempiendola si passa da soli al posto dopo, se e' ancora da scegliere.
    fn metti_tuo(&mut self, id: Option<u32>) {
        let k = self.tuo;
        self.s.tua[k] = id;
        self.s.serie = Quale::Tua;
        if id.is_some() && k < 2 && self.s.tua[k + 1].is_none() {
            self.tuo = k + 1;
            self.allarga(Some(0));
            self.dice(format!("{} scelto. {}", ["Primo", "Secondo"][k], ["Ora il secondo", "Ora il terzo"][k]));
        } else if self.coi_tasti() {
            self.allarga(None);
            self.vai(Az::Tuo(k));
        }
    }
    fn scegli(&mut self, cosa: Cosa) {
        match cosa {
            Cosa::Boss(id) => {
                if self.solo_ospite() {
                    return self.nega("Boss e difficoltà li decide chi ospita");
                }
                match id.and_then(|i| self.c.boss(i)) {
                    None if !self.qualcuno() => return self.nega("Nessun boss è ancora pronto"),
                    Some(b) if !b.pronto => return self.nega("Questo boss non è ancora pronto"),
                    _ => {}
                }
                if self.s.rush {
                    return self.metti_tuo(id);
                }
                let prima = self.s.difficolta;
                (self.s.boss, self.s.segue) = (id, false);
                self.s.sistema(&self.c);
                if self.s.difficolta != prima {
                    let nome = |k: usize| self.c.difficolta[k].1.clone();
                    self.dice(format!("Questo boss non ha \"{}\": messa \"{}\"", nome(prima), nome(self.s.difficolta)));
                }
                if self.coi_tasti() {
                    self.allarga(Some(1));
                }
            }
            Cosa::Compagno if self.solo_ospite() => self.nega("Boss e difficoltà li decide chi ospita"),
            Cosa::Compagno => {
                (self.s.boss, self.s.segue) = (None, true);
                if self.coi_tasti() {
                    self.allarga(Some(1));
                }
            }
            Cosa::Tipo(i) => {
                self.tipo = i;
                self.tipi = false;
                self.pulisci();
                self.vai(Az::Riga(0));
            }
            Cosa::Arma(p) => {
                let prima = self.arma().map(|a| a.id);
                if prima.is_none() || Posto::Arma(prima.unwrap()) != p {
                    self.s.armi[self.posto] = p;
                    let (e, q) = (std::mem::take(&mut self.s.effetti[self.posto]), std::mem::take(&mut self.s.poteri[self.posto]));
                    self.s.rarita[self.posto] = Rarita::Sua;
                    if (e, q) != ([None; 3], [None; 3]) {
                        self.dice("Arma cambiata: abilità ed effetti sono di nuovo quelli di serie");
                    }
                    if self.cerca() {
                        self.al_posto();
                    }
                }
                match self.arma().map(|a| a.varianti.is_empty()) {
                    Some(true) => self.vai(Az::Lato(self.dopo_arma())),
                    Some(false) => self.vai(Az::Elemento(0)),
                    None if self.coi_tasti() => self.prossimo(),
                    None => {}
                }
            }
            Cosa::Passiva(id) => {
                let c_era = self.s.passive.contains(&id);
                let prima = self.s.passive.len();
                self.s.passive.retain(|p| *p != id);
                if !c_era {
                    if self.s.passive.len() < prima {
                        self.dice("Di reincarnazioni se ne può avere una sola: tolta quella di prima");
                    }
                    self.s.passive.push(id);
                }
            }
            Cosa::Potere(x) => {
                let (k, ora) = (self.posto_potere, &mut self.s.poteri[self.posto]);
                if k > 0 && x.is_some() && ora[3 - k] == x {
                    return self.nega("Questo incantesimo c'è già nell'altro posto");
                }
                ora[k] = x;
                if self.cerca() {
                    self.al_posto();
                }
                self.vai(Az::PostoPotere(k));
            }
            Cosa::Effetto(e) => {
                if e.is_some_and(|e| contrasta(&self.c, &self.s.effetti[self.posto], self.posto_effetto, e)) {
                    return self.nega("Non può stare insieme a un effetto già scelto");
                }
                self.s.effetti[self.posto][self.posto_effetto] = e;
                if self.cerca() {
                    self.all_effetto();
                }
                self.vai(Az::PostoEffetto(self.posto_effetto));
            }
        }
    }
    /// Dove si va dopo l'arma: all'abilita' se si puo' scegliere, altrimenti agli effetti.
    fn dopo_arma(&self) -> Lato {
        let Posto::Arma(a) = self.s.armi[self.posto] else { return Lato::Arma };
        if self.posti_poteri().iter().any(|k| !self.tabella.poteri.quali(a, *k).is_empty()) { Lato::Poteri } else { Lato::Effetti }
    }
    /// Un clic, o A sul riquadro. Restituisce la scelta da salvare.
    fn usa(&mut self, a: Az) -> Option<Scelta> {
        self.avviso.clear();
        self.uscita = false;
        if a != Az::Cerca {
            self.scrive = false;
        }
        match a {
            Az::Capo(m) => self.allarga(Some(m).filter(|_| self.menu != Some(m))),
            Az::Categoria(k) => self.cambia_categoria(k),
            Az::Cerca if self.fonte == Fonte::Controller => self.nega(format!("La ricerca si scrive con la tastiera: qui usa {}", if self.ps { "L2 e R2" } else { "LT e RT" })),
            Az::Cerca => self.scrive = true,
            Az::Riga(i) => {
                if let Some(cosa) = self.righe().get(i).map(|r| r.cosa) {
                    self.scegli(cosa);
                }
            }
            Az::Rush(si) => {
                if si != self.s.rush {
                    let larghe = self.larghezze();
                    self.allarga(None);
                    self.s.rush = si;
                    (self.da, self.t) = (larghe, 0.0);
                    // il compagno di prova sceglie sempre lo stesso tipo di partita
                    if self.prova && compagno::acceso() {
                        compagno::metti(compagno::parte(), &self.s, &self.c);
                    }
                }
                self.vai(Az::Rush(si));
            }
            Az::Serie(_) | Az::Tuo(_) if self.s.rush && self.solo_ospite() => self.nega("La serie la decide chi ospita"),
            Az::Serie(k) => {
                self.s.serie = if k == LA_TUA { Quale::Tua } else { Quale::Caso };
                // la propria, ancora vuota: si comincia subito a riempirla
                if self.s.serie == Quale::Tua && self.s.tua == [None; 3] && self.menu.is_none() {
                    return self.usa(Az::Tuo(0));
                }
                self.allarga(None);
                self.vai(Az::Conferma);
            }
            // toccare di nuovo il posto aperto chiude l'elenco
            Az::Tuo(k) => {
                let aperto = self.menu.is_some() && self.tuo == k;
                (self.s.serie, self.tuo) = (Quale::Tua, k);
                self.allarga(Some(0).filter(|_| !aperto));
                if aperto {
                    self.vai(a);
                }
            }
            Az::Diff(_) if self.solo_ospite() => self.nega("Boss e difficoltà li decide chi ospita"),
            Az::Diff(_) if self.s.segue => {
                self.nega("La difficoltà la decide il compagno che sceglie il boss");
                self.vai(Az::Livello(self.s.livello));
            }
            Az::Diff(k) => {
                self.s.difficolta = k;
                self.vai(Az::Livello(self.s.livello));
            }
            Az::Livello(l) => {
                self.s.livello = l;
                if self.coi_tasti() {
                    self.allarga(Some(2));
                }
            }
            Az::Modo(m) => {
                let larghe = self.larghezze();
                (self.s.modo, self.s.confermate) = (m, true);
                if larghe != self.larghezze_finali() {
                    (self.da, self.t) = (larghe, 0.0);
                }
                self.al_posto();
                self.vai(if m == SCELTE { Az::Posto(self.posto) } else { Az::Conferma });
            }
            Az::Posto(i) => {
                self.posto = i;
                self.al_posto();
                let ci_sono = match self.lato {
                    Lato::Arma => false,
                    Lato::Poteri => !self.posti_poteri().is_empty(),
                    Lato::Effetti => self.arma().is_some_and(|a| a.effetti > 0),
                };
                if ci_sono {
                    self.al_lato();
                } else if self.coi_tasti() {
                    self.lato = Lato::Arma;
                    self.al_posto();
                    let r = self.alla_scelta();
                    self.vai(Az::Riga(r));
                }
            }
            Az::VuotaPosto(i) => self.vuota(i),
            Az::Rarita(k) => {
                if let Some(r) = self.rarita_possibili().get(k) {
                    self.s.rarita[self.posto] = *r;
                }
            }
            Az::Aggiusta => {
                let Some(r) = self.guaio().and_then(|g| g.fare) else { return None };
                let i = self.posto;
                match r {
                    Rimedio::Rarita(r) => self.s.rarita[i] = r,
                    Rimedio::Effetto(k, e) => self.s.effetti[i][k] = e.filter(|e| !contrasta(&self.c, &self.s.effetti[i], k, *e)),
                    Rimedio::Tutti => self.s.effetti[i] = [None; 3],
                    Rimedio::Normale(a) => {
                        self.s.armi[i] = Posto::Arma(a);
                        self.sistema();
                    }
                }
                let bene = self.guaio().is_none();
                self.dice(if bene { "Sistemata: ora in partita si può trovare" } else { "Un problema in meno: guarda se ne resta un altro" });
                if bene && self.fonte != Fonte::Mouse {
                    self.vai(Az::Posto(i));
                }
            }
            Az::Gruppo(k) => self.cambia_gruppo(k),
            Az::Conta(k, su) => {
                let n = &mut self.s.conteggi[k];
                *n = if su { (*n + 1).min(CONTI[k].massimo) } else { n.saturating_sub(1) };
            }
            Az::Reliquie(si) => self.s.sei_reliquie = si,
            Az::Respawn(_) if self.s.rush => self.nega("Nella Boss Rush le vite infinite non ci sono"),
            Az::Respawn(si) => {
                self.s.respawn = si;
                self.dice(if si { "Vite infinite accese: a terra ti rialzi da solo. Salva o avvia per usarle" } else { "Vite infinite spente" });
            }
            Az::Prova(p) => {
                compagno::metti(p, &self.s, &self.c);
                self.dice(if compagno::acceso() { "Compagno di prova acceso per una partita: non si cerca nessuno online" } else { "Compagno di prova spento" });
            }
            Az::TogliPassive => {
                self.s.passive.clear();
                self.s.conteggi = Default::default();
            }
            Az::TutteCasuali | Az::Svuota => {
                let p = if a == Az::Svuota { Posto::Vuoto } else { Posto::Caso };
                self.s.armi.fill(p);
                self.s.effetti.fill([None; 3]);
                self.s.poteri.fill([None; 3]);
                self.s.rarita.fill(Rarita::Sua);
                self.al_posto();
            }
            Az::SvuotaTutto => self.svuota_tutto(),
            Az::Lato(l) => {
                self.lato = l;
                self.al_posto();
                self.al_lato();
            }
            Az::Giro(0) if self.lato == Lato::Arma => {
                self.tipi = !self.tipi;
                self.pulisci();
                if self.tipi {
                    let r = self.alla_scelta();
                    self.vai(Az::Riga(r));
                }
            }
            Az::Giro(v) => self.gira(if v < 0 { -1 } else { 1 }),
            Az::Elemento(k) => {
                if let Some(id) = self.versione(k) {
                    self.s.armi[self.posto] = Posto::Arma(id);
                    let prima = self.s.poteri[self.posto];
                    self.sistema();
                    if prima != self.s.poteri[self.posto] {
                        self.dice("Con questo elemento l'abilità di prima non c'è: è di nuovo a caso");
                    }
                    self.vai(Az::Lato(self.dopo_arma()));
                }
            }
            Az::PostoPotere(k) => {
                self.posto_potere = k;
                self.pulisci();
                let r = self.alla_scelta();
                if !self.righe().is_empty() {
                    self.vai(Az::Riga(r));
                }
            }
            Az::PostoEffetto(k) => {
                self.posto_effetto = k;
                self.all_effetto();
                let r = self.alla_scelta();
                self.vai(Az::Riga(r));
            }
            Az::Conferma | Az::Salva => {
                let p = self.perche();
                if !p.is_empty() {
                    self.nega(p);
                } else if a == Az::Conferma && !self.manca().is_empty() {
                    self.allarga(Some(2));
                    self.nega(self.manca());
                } else if a == Az::Conferma && !crate::motore::pronto() {
                    self.nega("Il salto al Colosseo non è installato: riavvia l'installatore");
                } else {
                    self.sistema();
                    if a == Az::Conferma {
                        if let Err(e) = crate::motore::prepara(&self.s, &self.c) {
                            self.nega(e);
                            return None;
                        }
                        if self.prova && compagno::acceso() {
                            match compagno::incontro() {
                                Ok(r) => self.incontro = Some((r, 0.0)),
                                Err(e) => {
                                    self.nega(e);
                                    return None;
                                }
                            }
                        }
                    }
                    self.avvia = a == Az::Conferma;
                    return Some(self.s.clone());
                }
            }
        }
        None
    }
    fn scrivi_scelta(&mut self, s: Option<Scelta>) {
        if let Some(s) = s {
            let r = salva(&s.testo(&self.c));
            self.salvato(r);
        }
    }
    /// Il file e' stato scritto davvero?
    fn salvato(&mut self, r: Result<(), String>) {
        match r {
            Ok(()) => {
                self.salvata = self.s.clone();
                self.allarga(None);
                self.vai(Az::Conferma);
                self.dice(if self.avvia { "Si parte" } else { "Scelta salvata" });
            }
            Err(e) => {
                scrivi(&format!("[arena] scelta non salvata: {e}"));
                self.avvia = false;
                self.nega("Non riesco a salvare la scelta");
            }
        }
    }
    /// Indietro chiude la finestra solo da fuori dai menu e senza modifiche appese.
    fn fuori_dai_menu(&self) -> bool {
        self.menu.is_none() && !self.scrive && (self.uscita || !self.cambiata())
    }
    fn torna(&mut self) {
        self.avviso.clear();
        let f = self.fuoco;
        if self.scrive || self.cerca() {
            self.pulisci();
            self.vai(Az::Cerca);
        } else if self.tipi {
            self.tipi = false;
            self.scorri = 0;
            self.vai(Az::Giro(0));
        } else if self.lato != Lato::Arma && self.coi_tasti() && self.menu == Some(2) && matches!(f, Some(Az::Riga(_) | Az::Giro(_) | Az::Cerca)) {
            self.al_lato();
        } else if self.coi_tasti() && self.menu == Some(2) && matches!(f, Some(Az::PostoPotere(_) | Az::PostoEffetto(_) | Az::Riga(_) | Az::Giro(_) | Az::Cerca | Az::Elemento(_) | Az::Rarita(_) | Az::Lato(_))) {
            self.lato = Lato::Arma;
            self.al_posto();
            self.vai(Az::Posto(self.posto));
        } else if let Some(m) = self.menu {
            self.allarga(None);
            self.vai(if self.s.rush { Az::Tuo(self.tuo) } else { Az::Capo(m) });
        } else if self.cambiata() && !self.uscita {
            self.uscita = true;
            self.dice("Modifiche non salvate. Indietro di nuovo per uscire");
        }
    }
    /// Il posto che svuota X: quello dove si e' passati, o quello aperto.
    fn da_svuotare(&self) -> usize {
        if let Some(Az::Posto(i) | Az::VuotaPosto(i)) = self.fuoco { i } else { self.posto }
    }
    /// Tasti appena premuti, da tastiera o controller. Restituisce la scelta da salvare.
    pub fn tasti(&mut self, m: u32) -> Option<Scelta> {
        if m == 0 {
            return None;
        }
        self.avviso.clear();
        if self.fuoco.is_none() {
            // il primo tasto accende il riquadro e basta, ma indietro vale subito
            self.fuoco = Some(self.inizio());
            if m & fuoco::B == 0 {
                return None;
            }
        }
        for v in [fuoco::SU, fuoco::GIU, fuoco::SINISTRA, fuoco::DESTRA] {
            if m & v != 0 {
                self.uscita = false;
                self.muovi(v);
            }
        }
        if m & fuoco::B != 0 {
            self.indietro();
        } else if m & fuoco::A != 0 {
            return self.fuoco.and_then(|a| self.usa(a));
        } else if m & fuoco::Y != 0 {
            return self.usa(Az::Salva);
        } else if self.s.rush {
            // niente menu da girare e niente da svuotare: solo le categorie dei boss, se l'elenco e' aperto
            if self.menu.is_some() && m & (LT | RT) != 0 {
                self.gira_categoria(if m & RT != 0 { 1 } else { -1 });
            }
        } else if m & fuoco::X != 0 {
            if self.menu == Some(2) && self.s.modo == SCELTE {
                return self.usa(Az::VuotaPosto(self.da_svuotare()));
            }
            return self.usa(Az::SvuotaTutto);
        } else if m & (fuoco::LB | RB) != 0 {
            let avanti = m & RB != 0;
            self.allarga(Some(match self.menu {
                None => if avanti { 0 } else { 3 },
                Some(k) => (k + if avanti { 1 } else { 3 }) % 4,
            }));
        } else if m & (LT | RT) != 0 {
            let v = if m & RT != 0 { 1 } else { -1 };
            match self.menu {
                Some(0) => self.gira_categoria(v),
                Some(2) if self.s.modo == SCELTE => self.gira(v),
                Some(3) => self.cambia_gruppo((self.gruppo as i32 + v).rem_euclid(GRUPPI.len() as i32) as usize),
                _ => {}
            }
        }
        None
    }
    /// Un tasto mentre i due si cercano: come annullare la ricerca.
    fn annulla(&mut self) -> bool {
        let si = self.incontro.take().is_some();
        if si {
            self.avvia = false;
            self.dice("Prova annullata");
        }
        si
    }
    fn avanza(&mut self, dt: f32) -> bool {
        if let Some((righe, t)) = &mut self.incontro {
            *t += dt;
            let k = (*t / LEGGI) as usize;
            if k < righe.len() {
                self.avviso = format!("{} di {}: {}", k + 1, righe.len(), righe[k]);
            } else {
                self.incontro = None;
            }
            return true;
        }
        let prima = (self.nata, self.t);
        self.nata = (self.nata + dt / APERTURA).min(1.0);
        self.t = (self.t + dt / ALLARGA).min(1.0);
        let nuovi = self.numeri();
        if nuovi != self.conta.1 {
            self.conta = (self.numeri_ora(), nuovi, 0.0);
        }
        let conta = self.conta.2;
        self.conta.2 = (conta + dt / CONTA).min(1.0);
        prima != (self.nata, self.t) || conta != self.conta.2
    }
    // ---- come si vede ----
    fn larghezze_finali(&self) -> [f32; 4] {
        if self.s.rush {
            let larghi = if self.menu.is_some() { LARGHI_TUA } else { LARGHI_RUSH };
            let tot: f32 = larghi.iter().sum();
            return larghi.map(|p| (FINESTRA[2] - 48.0 - 2.0 * SPAZIO) * p / tot);
        }
        let peso = |m: usize| if self.menu == Some(m) { [4.2, 2.1, if self.s.modo == SCELTE { 7.0 } else { 2.7 }, 4.6][m] } else { 1.0 };
        let tot: f32 = (0..4).map(peso).sum();
        std::array::from_fn(|m| (FINESTRA[2] - 48.0 - 3.0 * SPAZIO) * peso(m) / tot)
    }
    fn larghezze(&self) -> [f32; 4] {
        let (a, k) = (self.larghezze_finali(), morbido(self.t));
        std::array::from_fn(|m| misto(self.da[m], a[m], k))
    }
    /// Il menu stretto mostra solo cosa si e' scelto.
    fn breve(&self, z: &mut Tela, m: usize, x: f32, mut y: f32, w: f32) -> f32 {
        let grande = |z: &mut Tela, y: &mut f32, t: &str| {
            for r in a_capo(t, 23.0, w, 3) {
                z.scritta(x, *y + 15.0, w, 23.0, false, &r);
                *y += 30.0;
            }
        };
        match m {
            1 => {
                grande(z, &mut y, self.altri().unwrap_or(&self.c.difficolta[self.s.difficolta].1));
                z.scritta(x, y + 14.0, w, 17.0, true, &format!("Tu al livello {}", self.s.livello));
                y += 23.0;
            }
            0 if self.solo_ospite() => grande(z, &mut y, "Decide chi ospita"),
            0 if self.s.segue => {
                grande(z, &mut y, "Lo sceglie un compagno");
                for r in a_capo("Se non lo fa nessuno, uno a caso", 17.0, w, 2) {
                    z.scritta(x, y + 14.0, w, 17.0, true, &r);
                    y += 23.0;
                }
            }
            0 => {
                grande(z, &mut y, &self.c.nome_boss(self.s.boss));
                let sotto = self.s.boss.and_then(|b| self.c.boss(b)).map_or("Diverso a ogni partenza".into(), |b| b.categorie.iter().map(|k| self.c.categorie[*k].as_str()).collect::<Vec<_>>().join(", "));
                for r in a_capo(&sotto, 17.0, w, 2) {
                    z.scritta(x, y + 14.0, w, 17.0, true, &r);
                    y += 23.0;
                }
            }
            3 => {
                let n = self.quante_passive();
                grande(z, &mut y, &match n { 0 => "Nessuna".into(), 1 => "1 attiva".into(), n => format!("{n} attive") });
                z.scritta(x, y + 14.0, w, 17.0, true, QUANTE_RELIQUIE[self.s.sei_reliquie as usize]);
                y += 30.0;
                let nomi = self.s.passive.iter().filter_map(|p| self.passiva(*p)).map(|p| p.nome.as_str());
                let conti = CONTI.iter().zip(&self.s.conteggi).filter(|x| *x.1 > 0).map(|x| x.0.nome);
                for t in nomi.chain(conti).take(12) {
                    z.scritta(x, y + 14.0, w, 16.0, true, t);
                    y += 24.0;
                }
            }
            _ if !self.s.confermate => {
                grande(z, &mut y, "Da scegliere");
                z.scritta(x, y + 14.0, w, 17.0, true, "Servono per partire");
            }
            // stretto stretto ci stanno solo le immagini
            _ if self.s.modo == SCELTE && w < 170.0 => {
                for (i, p) in self.s.armi.iter().enumerate() {
                    let r = [x + (i % 2) as f32 * 62.0, y + (i / 2) as f32 * 62.0, 54.0, 54.0];
                    z.cornice(P::Casella, r);
                    match p {
                        Posto::Arma(_) => z.icona(r[0] + 3.0, r[1] + 3.0, 48.0, &self.icona_di(*p)),
                        p => z.centro(r, 20.0, if *p == Posto::Caso { "?" } else { "" }),
                    }
                }
                y += 186.0;
            }
            _ if self.s.modo == SCELTE => {
                for p in &self.s.armi {
                    let (nome, icona) = (self.descrivi(*p).0, self.icona_di(*p));
                    if !icona.is_empty() {
                        z.icona(x - 2.0, y - 2.0, 34.0, &icona);
                    }
                    z.scritta(x + 40.0, y + 15.0, w - 40.0, misura(&nome, w - 40.0, &[18.0, 15.5]), icona.is_empty(), &nome);
                    y += 38.0;
                }
            }
            _ => {
                grande(z, &mut y, MODI[self.s.modo].1);
                let t = if self.s.modo == 1 { format!("{} armi, ognuna con la sua rarità", self.c.posti) } else { "Le armi del personaggio".into() };
                for r in a_capo(&t, 17.0, w, 3) {
                    z.scritta(x, y + 14.0, w, 17.0, true, &r);
                    y += 23.0;
                }
            }
        }
        y
    }
    fn barra_cerca(&self, z: &mut Tela, r: Riquadro, cosa: &str) {
        z.barra_cerca(r, self.scrive, &self.testo, cosa, Az::Cerca);
    }
    fn elenco(&self, z: &mut Tela, x: f32, y: f32, w: f32, fondo: f32) -> Elenco {
        // se in partita esce si guarda solo per le righe che si vedono
        let conta = self.lato == Lato::Effetti && !self.tabella.poteri.uscite.vuote() && matches!(self.s.armi[self.posto], Posto::Arma(a) if self.tabella.poteri.uscite.c_e(a));
        let righe: Vec<_> = self.righe().into_iter().enumerate().map(|(i, r)| {
            let (icona, nota) = match r.cosa {
                Cosa::Arma(p) => (self.icona_di(p), if let Posto::Arma(a) = p { let k = self.tabella.poteri.di(a).rarita; (RARITA[k], COLORI_RARITA[k]) } else { ("", ORO) }),
                Cosa::Potere(Some(x)) => (self.tabella.poteri.cerca(self.posto_potere, x).map_or(String::new(), |p| p.immagine()), ("", ORO)),
                Cosa::Effetto(e) => {
                    let no = conta && !r.spenta && (self.scorri.saturating_sub(12)..self.scorri + 24).contains(&i) && !self.effetto_esce(e);
                    (e.map_or(String::new(), |e| self.tabella.icona_effetto(e)), if no { ("non esce", ROSSO) } else { ("", ORO) })
                }
                Cosa::Passiva(p) => (self.passiva(p).map_or(String::new(), |p| p.immagine()), ("", ORO)),
                _ => (String::new(), ("", ORO)),
            };
            Voce { icona, testo: r.testo, nota, destra: 0.0, scelta: r.scelta, spenta: r.spenta }
        }).collect();
        z.elenco([x, y, w, fondo - y], &righe, self.scorri, Az::Riga)
    }
    fn largo_boss(&self, z: &mut Tela, [x, y, w, h]: Riquadro) -> Option<Elenco> {
        let sin = (w - 44.0) * 0.6;
        z.titolo(x, y, sin, "Categoria");
        let v: Vec<_> = self.c.categorie.iter().enumerate().map(|(i, n)| (n.clone(), i == self.categoria && !self.cerca(), Az::Categoria(i))).collect();
        let y1 = z.fila(x, y + 46.0, sin, &v) + 4.0;
        self.barra_cerca(z, [x, y1, sin, 34.0], "un boss");
        let e = self.elenco(z, x, y1 + 44.0, sin, y + h);
        z.filo(x + sin + 22.0, y, h);
        let (dx, dw) = (x + sin + 44.0, w - sin - 44.0);
        z.titolo(dx, y, dw, "Scelto");
        let mut y2 = self.breve(z, 0, dx, y + 48.0, dw) + 10.0;
        if let Some(b) = self.s.boss.and_then(|b| self.c.boss(b)) {
            let suo = matches!(crate::boss::cerca(b.id), Some(crate::boss::Voce { dove: crate::boss::Dove::SuaArena(_), .. }));
            for (si, t) in [(b.pronto && suo, "Nella sua arena"), (b.pronto && !suo, "Al Colosseo"), (!b.pronto, "Non ancora pronto")] {
                if si {
                    z.scritta(dx, y2 + 14.0, dw, 17.0, false, t);
                    y2 += 26.0;
                }
            }
        }
        if self.solo_ospite() {
            z.scritta(dx, y + h - 14.0, dw, 17.0, true, "Tu scegli le armi");
        }
        Some(e)
    }
    /// Immagine sulla sua rarita', numeri e abilita' dell'arma. Verde o rosso: l'hanno cambiata gli effetti oppure, per
    /// un'arma ancora da scegliere, e' meglio o peggio di quella che c'e'.
    fn scheda(&self, z: &mut Tela, [x, y, w]: [f32; 3]) {
        let (p, mia) = (self.in_scheda(), self.s.armi[self.posto]);
        let quadro = [x, y + 20.0, 122.0, 138.0];
        let (tx, tw) = (x + 144.0, w - 144.0);
        let (nome, tipo) = self.descrivi(p);
        let Posto::Arma(id) = p else {
            z.cornice(P::Casella, quadro);
            z.scritta(tx, y + 34.0, tw, 22.0, false, &nome);
            let t = if p == Posto::Caso { "Le statistiche dipendono dall'arma che esce" } else { "Scegli un'arma dall'elenco per vedere com'è" };
            return z.scritta(tx, y + 62.0, tw, 17.0, true, t);
        };
        let di = self.tabella.poteri.di(id);
        let rarita = self.che_rarita(id, if self.la_stessa(p) { self.s.rarita[self.posto] } else { Rarita::Sua });
        // un'arma nuova si allarga come le finestre
        let nuova = self.conta.0.icona != self.conta.1.icona;
        let lato = if nuova { misto(92.0, 124.0, morbido(self.conta.2)) } else { 124.0 };
        ritratto(z, quadro, lato, rarita, &self.icona_di(p), self.elemento(p));
        let (ora, fine) = (self.numeri_ora(), self.numeri());
        let base = if self.la_stessa(p) || !matches!(mia, Posto::Arma(_)) { self.tabella.con(id, &[]).unwrap_or_default() } else { self.numeri_di(mia) };
        let di_tre = |f: &dyn Fn(&Numeri) -> f32| numero([f(&ora), f(&fine), f(&base)]);
        // di uno scudo conta quanto para, delle altre armi quanto fanno male
        let scudo = tipo.starts_with("Scudi");
        let lt = tw - 98.0;
        z.scritta(tx, y + 13.0, lt, misura(&nome, lt, &[22.0, 19.0, 16.5]), false, &nome);
        z.mista(tx, y + 37.0, 15.5, &[("", format!("{tipo}, ")), (colore_rarita(rarita), nome_rarita(rarita).to_lowercase())]);
        z.scritta(tx + tw - 84.0, y + 10.0, 84.0, 14.0, true, if scudo { "Stabilità" } else { "Attacco" });
        z.mista(tx + tw - 84.0, y + 36.0, 28.0, &[if scudo { di_tre(&|n| n.stabilita) } else { di_tre(&|n| n.totale()) }]);
        let l = tw / 5.0;
        for k in 0..5 {
            let vx = tx + l * k as f32;
            let quanto = |n: &Numeri| if scudo { n.guardia[k] } else { n.attacco[k] };
            let (colore, t) = di_tre(&quanto);
            let v = quanto(&ora);
            z.mista(vx, y + 63.0, 14.5, &[(GRIGIO, format!("{} ", TIPI[k])), (if quanto(&fine) < 0.5 && colore.is_empty() { GRIGIO } else { colore }, t + if scudo { "%" } else { "" })]);
            z.linea(P::Tenue, vx, y + 76.0, l - 12.0);
            if v >= 1.0 {
                z.linea(P::Linea, vx, y + 76.0, (l - 12.0) * (v / if scudo { 100.0 } else { 250.0 }).clamp(0.06, 1.0));
            }
            // sotto ogni danno, un attributo: quanto fa crescere l'arma, con la lettera del gioco
            let (colore, _) = di_tre(&|n| n.scala[k]);
            let t = lettera(fine.scala[k]);
            z.mista(vx, y + 95.0, 14.5, &[(GRIGIO, format!("{} ", SCALE[k])), (if t == "-" { GRIGIO } else { colore }, t.into())]);
        }
        // poi solo gli stati che accumula
        let mut v: Vec<(&str, String)> = vec![];
        let mut coppia = |nome: &str, (colore, t): (&'static str, String)| {
            v.extend([(GRIGIO, format!("{}{nome} ", if v.is_empty() { "" } else { ",  " })), (colore, t)]);
        };
        if scudo {
            coppia("Attacco", di_tre(&|n| n.totale()));
        }
        (0..6).filter(|k| fine.stati[*k] >= 0.5).for_each(|k| coppia(STATI[k], di_tre(&|n| n.stati[k])));
        z.mista(tx, y + 117.0, 14.5, &v);
        // abilita' e incantesimi, scelti o di serie
        let scelti = if self.la_stessa(p) { self.s.poteri[self.posto] } else { [None; 3] };
        let mut voci: Vec<_> = self.tabella.poteri.posti(id).into_iter().map(|k| self.potere(id, k, scelti[k])).collect();
        if di.incantesimi == 2 && scelti[1..] == [None; 2] {
            voci.pop();
            voci.last_mut().unwrap().1 = format!("Due incantesimi a caso, fra {}", di.quali_incantesimi.len());
        }
        if voci.is_empty() {
            voci.push((String::new(), "Nessuna abilità".into(), true));
        }
        let l = tw / voci.len() as f32;
        for (k, (icona, nome, grigio)) in voci.into_iter().enumerate() {
            let vx = tx + l * k as f32;
            let da = if icona.is_empty() { 0.0 } else { 38.0 };
            if da > 0.0 {
                z.icona(vx, y + 131.0, 32.0, &icona);
            }
            z.scritta(vx + da, y + 147.0, l - da - 8.0, misura(&nome, l - da - 8.0, &[17.0, 14.5]), grigio, &nome);
        }
    }
    /// Fila col tipo o la categoria: indietro, quale, avanti.
    fn giro(&self, z: &mut Tela, [x, y, w]: [f32; 3], t: &str, acceso: bool) {
        z.tastino([x, y, 30.0, 30.0], "<", false, Az::Giro(-1));
        z.tastino([x + 37.0, y, w - 74.0, 30.0], t, acceso, Az::Giro(0));
        z.tastino([x + w - 30.0, y, 30.0, 30.0], ">", false, Az::Giro(1));
    }
    /// Righe di spiegazione.
    fn spiega(z: &mut Tela, [x, y, w]: [f32; 3], n: usize, t: &str) {
        for (k, r) in a_capo(&frase(t), 16.0, w, n).iter().enumerate() {
            z.scritta(x, y + 21.0 * k as f32, w, 16.0, true, r);
        }
    }
    /// I sei posti, con immagine, nome e cosa si e' scelto.
    fn posti_armi(&self, z: &mut Tela, x: f32, y: f32, w: f32) {
        for (i, p) in self.s.armi.iter().enumerate() {
            let r = [x, y + i as f32 * 66.0, w, 62.0];
            if i == self.posto {
                z.cornice(P::Cursore, r);
            }
            z.linea(P::Tenue, x + 8.0, r[1] + 62.0, w - 16.0);
            let (nome, tipo) = self.descrivi(*p);
            let nome = format!("{}. {nome}", i + 1);
            let mut da = 14.0;
            if let Posto::Arma(a) = p {
                da = 72.0;
                ritratto(z, [x + 13.0, r[1] + 8.0, 42.0, 47.0], 48.0, self.che_rarita(*a, self.s.rarita[i]), &self.icona_di(*p), self.elemento(*p));
            }
            let piena = *p != Posto::Vuoto;
            let lw = w - da - if piena { 46.0 } else { 12.0 };
            z.scritta(x + da, r[1] + 21.0, lw, misura(&nome, lw, &[20.0, 16.5]), *p == Posto::Vuoto, &nome);
            let (q, n) = (&self.s.poteri[i], self.s.effetti[i].iter().flatten().count());
            let mut sotto = format!("{}, {}", mano(i), tipo.to_lowercase());
            for (si, t) in [(q[0].is_some(), ", abilità scelta"), (q[1].is_some() || q[2].is_some(), ", incantesimi scelti"), (n == 1, ", 1 effetto"), (n > 1, &format!(", {n} effetti"))] {
                sotto += if si { t } else { "" };
            }
            z.scritta(x + da, r[1] + 45.0, lw, 15.0, true, &sotto);
            z.zone.push(([r[0], r[1], if piena { w - 40.0 } else { w }, r[3]], Az::Posto(i)));
            if piena {
                z.tastino([x + w - 36.0, r[1] + 16.0, 28.0, 28.0], "×", false, Az::VuotaPosto(i));
            }
        }
    }
    /// Sotto i posti: l'arma aperta in partita si puo' trovare? Se no, perche' e come fare; un clic la sistema.
    fn dice_se_esce(&self, z: &mut Tela, r: Riquadro) {
        let [x, y, w, _] = r;
        let g = self.guaio();
        let (colore, t) = if g.is_some() { (ROSSO, "In partita non si trova") } else { (VERDE, "In partita si può trovare") };
        z.rombo(x + 14.0, y + 11.0, 13.0, colore);
        z.colorata(x + 28.0, y + 11.0, w - 30.0, 17.0, colore, t);
        let sotto = g.as_ref().map_or("Rarità ed effetti così possono uscire davvero.".into(), |g| format!("{}: {}.{}", g.problema, g.rimedio, if g.fare.is_some() { " Premi qui e lo faccio io." } else { "" }));
        for (k, t) in a_capo(&sotto, 14.5, w - 12.0, 2).iter().enumerate() {
            z.scritta(x + 6.0, y + 31.0 + 18.0 * k as f32, w - 12.0, 14.5, true, t);
        }
        if g.is_some_and(|g| g.fare.is_some()) {
            z.zone.push((r, Az::Aggiusta));
        }
    }
    fn largo_armi(&self, z: &mut Tela, [x, y, w, h]: Riquadro) -> Option<Elenco> {
        let modi: Vec<_> = MODI.iter().enumerate().map(|(i, m)| (m.1.to_string(), i == self.s.modo && self.s.confermate, Az::Modo(i))).collect();
        let sin = if self.s.modo == SCELTE { (w - 44.0) * 0.46 } else { w };
        z.titolo(x, y, sin, "Le tue armi");
        let y1 = z.fila(x, y + 46.0, sin, &modi) + 2.0;
        if self.s.modo != SCELTE {
            let t = match self.s.modo {
                _ if !self.s.confermate => "Con cosa combatti? Scegli, poi si può partire".into(),
                1 => format!("{} armi a caso, ognuna con la sua rarità", self.c.posti),
                _ => "Parti con le armi del personaggio".into(),
            };
            z.scritta(x, y1 + 24.0, sin, 18.0, true, &t);
            return None;
        }
        self.posti_armi(z, x, y1, sin);
        // la storia dell'arma nella scheda, fra i posti e i bottoni
        let mia = self.s.armi[self.posto];
        if matches!(mia, Posto::Arma(_)) && self.la_stessa(self.in_scheda()) && !self.tabella.poteri.uscite.vuote() {
            self.dice_se_esce(z, [x, y + 493.0, sin, 60.0]);
        } else if let Some(a) = if let Posto::Arma(a) = self.in_scheda() { self.c.arma(a) } else { None } {
            for (k, r) in a_capo(self.tabella.poteri.descrizione(a.id), 15.0, sin - 8.0, 3).iter().enumerate() {
                z.scritta(x + 4.0, y + 499.0 + 19.0 * k as f32, sin - 8.0, 15.0, true, r);
            }
        }
        z.fila(x, y + h - 30.0, sin, &[("Tutte casuali".into(), false, Az::TutteCasuali), ("Svuota".into(), false, Az::Svuota)]);
        z.filo(x + sin + 22.0, y, h);
        // parte destra: la scheda, e sotto quello che si sceglie
        let (dx, dw) = (x + sin + 44.0, w - sin - 44.0);
        self.scheda(z, [dx, y, dw]);
        let poteri = if self.posti_poteri().first() == Some(&1) { "Incantesimi" } else { "Abilità" };
        let l = (dw - 14.0) / 3.0;
        for (k, (lato, t)) in [(Lato::Arma, "Arma"), (Lato::Poteri, poteri), (Lato::Effetti, "Effetti")].into_iter().enumerate() {
            z.tastino([dx + (l + 7.0) * k as f32, y + SCHEDA, l, 32.0], t, self.lato == lato, Az::Lato(lato));
        }
        let sotto = [dx, y + SCHEDA + 44.0, dw, h - SCHEDA - 44.0];
        match self.lato {
            Lato::Arma => Some(self.lato_arma(z, sotto)),
            Lato::Poteri => self.lato_poteri(z, sotto),
            Lato::Effetti => self.lato_effetti(z, sotto),
        }
    }
    fn lato_arma(&self, z: &mut Tela, [x, y, w, h]: Riquadro) -> Elenco {
        if self.tipi {
            self.giro(z, [x, y, w], "Scegli il tipo", true);
            return self.elenco(z, x, y + 44.0, w, y + h);
        }
        let meta = (w - 12.0) * 0.56;
        self.giro(z, [x, y + 2.0, meta], &format!("{} ({})", self.c.tipi[self.tipo], self.c.armi.iter().filter(|a| a.tipo == self.tipo).count()), false);
        self.barra_cerca(z, [x + meta + 12.0, y, w - meta - 12.0, 34.0], "un'arma");
        let e = self.elenco(z, x, y + 44.0, w, y + h - 86.0);
        let rarita = self.rarita_possibili();
        if let (Posto::Arma(a), false) = (self.s.armi[self.posto], rarita.is_empty()) {
            let l = (w - 7.0 * 4.0) / 5.0;
            for (k, r) in rarita.into_iter().enumerate() {
                z.tastino([x + (l + 7.0) * k as f32, y + h - 78.0, l, 32.0], nome_rarita(self.che_rarita(a, r)), self.s.rarita[self.posto] == r, Az::Rarita(k));
            }
        }
        let sotto = y + h - 36.0;
        match self.arma().filter(|a| !a.varianti.is_empty()) {
            Some(a) => {
                let quale = if let Some(Az::Elemento(k)) = self.fuoco { self.versione(k).map(Posto::Arma) } else { None }.unwrap_or(self.s.armi[self.posto]);
                let mut nome = String::new();
                let mut vx = x;
                for (k, (id, e)) in std::iter::once((a.id, "normale")).chain(a.varianti.iter().map(|v| (v.0, v.1.as_str()))).enumerate() {
                    let r = [vx, sotto, 36.0, 36.0];
                    z.cornice(P::Casella, r);
                    if self.s.armi[self.posto] == Posto::Arma(id) {
                        z.cornice(P::Cursore, r);
                    }
                    z.icona(vx + 5.0, sotto + 5.0, 26.0, icona_elemento(e));
                    z.zone.push((r, Az::Elemento(k)));
                    if quale == Posto::Arma(id) {
                        nome = format!("Elemento: {e}");
                    }
                    vx += 43.0;
                }
                z.scritta(vx + 10.0, sotto + 18.0, x + w - vx - 10.0, 18.0, false, &nome);
            }
            None => z.scritta(x, sotto + 18.0, w, 17.0, true, if self.arma().is_some() { "Quest'arma non ha altri elementi" } else { "Prima scegli un'arma, poi il suo elemento" }),
        }
        e
    }
    /// Un posto per abilita', incantesimo o effetto.
    fn posto_di(&self, z: &mut Tela, r: Riquadro, aperto: bool, (icona, nome, grigio): (String, String, bool), a: Az) {
        z.cornice(P::Casella, r);
        if aperto {
            z.cornice(P::Cursore, r);
        }
        let da = if icona.is_empty() { 12.0 } else { r[3] + 4.0 };
        if da > 12.0 {
            z.icona(r[0] + 6.0, r[1] + 3.0, r[3] - 6.0, &icona);
        }
        let l = r[2] - da - 10.0;
        z.scritta(r[0] + da, r[1] + r[3] / 2.0, l, misura(&nome, l, &[18.0, 15.0]), grigio, &nome);
        z.zone.push((r, a));
    }
    fn lato_poteri(&self, z: &mut Tela, [x, y, w, h]: Riquadro) -> Option<Elenco> {
        let posti = self.posti_poteri();
        let arma = match self.s.armi[self.posto] {
            Posto::Arma(a) if !posti.is_empty() => a,
            p => {
                Self::spiega(z, [x, y + 14.0, w], 3, match p {
                    Posto::Vuoto => "Prima scegli un'arma: l'abilità si sceglie su quella.",
                    Posto::Caso => "Con un'arma casuale l'abilità non si può scegliere.",
                    _ => "Quest'arma non ha abilità.",
                });
                return None;
            }
        };
        let (p, scelti, qui) = (&self.tabella.poteri, self.s.poteri[self.posto], self.posto_potere);
        let mut y1 = y;
        for k in posti {
            self.posto_di(z, [x, y1, w, 38.0], k == qui, self.potere(arma, k, scelti[k]), Az::PostoPotere(k));
            y1 += 43.0;
        }
        // spiegazione della riga sotto il puntatore, altrimenti di quella scelta
        let sopra = if let Some(Cosa::Potere(x)) = self.sotto() { x } else { scelti[qui] };
        let di_serie = if let (0, Serie::Uno(x)) = (qui, p.di(arma).abilita) { Some(x) } else { None };
        let info = sopra.or(di_serie).and_then(|x| p.cerca(qui, x)).map_or("", |x| &x.info);
        if di_serie.is_some() {
            z.scritta(x, y1 + 14.0, w, 17.0, false, "Quest'arma ha sempre questa abilità");
            Self::spiega(z, [x, y1 + 42.0, w], 9, info);
            return None;
        }
        self.barra_cerca(z, [x, y1 + 3.0, w, 34.0], if qui == 0 { "un'abilità" } else { "un incantesimo" });
        let e = self.elenco(z, x, y1 + 47.0, w, y + h - 72.0);
        let info = if info.is_empty() { if qui == 0 { "Quando ricevi l'arma, il gioco sceglie una delle abilità che può avere." } else { "Quando ricevi l'arma, il gioco sceglie un incantesimo fra quelli che può avere." } } else { info };
        Self::spiega(z, [x, y + h - 54.0, w], 3, info);
        Some(e)
    }
    fn lato_effetti(&self, z: &mut Tela, [x, y, w, h]: Riquadro) -> Option<Elenco> {
        let quanti = self.arma().map_or(0, |a| a.effetti.min(self.c.posti_effetti));
        if quanti == 0 {
            Self::spiega(z, [x, y + 14.0, w], 3, match self.s.armi[self.posto] {
                Posto::Vuoto => "Prima scegli un'arma: gli effetti si mettono su quella.",
                Posto::Caso => "Con un'arma casuale gli effetti non si possono scegliere.",
                _ => "Quest'arma non può avere effetti.",
            });
            return None;
        }
        let mut y1 = y;
        for k in 0..quanti {
            let e = self.s.effetti[self.posto][k];
            let icona = e.or(if let Serie::Uno(x) = self.di_serie(k) { Some(x) } else { None }).map_or(String::new(), |e| self.tabella.icona_effetto(e));
            self.posto_di(z, [x, y1, w, 34.0], k == self.posto_effetto, (icona, self.nome_effetto(k, e), e.is_none_or(|e| e == 0)), Az::PostoEffetto(k));
            y1 += 38.0;
        }
        if self.posto_effetto == POSTO_MALUS {
            self.barra_cerca(z, [x, y1 + 4.0, w, 34.0], "un malus");
        } else {
            let meta = (w - 12.0) * 0.6;
            self.giro(z, [x, y1 + 6.0, meta], self.c.categorie_effetti.get(self.cat_effetti).map_or("", |c| c), false);
            self.barra_cerca(z, [x + meta + 12.0, y1 + 4.0, w - meta - 12.0, 34.0], "un effetto");
        }
        let e = self.elenco(z, x, y1 + 47.0, w, y + h - 48.0);
        let k = self.posto_effetto;
        let quale = if let Some(Cosa::Effetto(e)) = self.sotto() { e } else { self.s.effetti[self.posto][k] };
        let info = match quale.and_then(|e| self.c.effetto(e)) {
            Some(e) => {
                let a_volte = self.tabella.effetti.get(&e.id).map_or(0, |c| c.a_volte);
                if a_volte != 0 { format!("{} ({a_volte:+}%)", e.info) } else { e.info.clone() }
            }
            None if quale.is_none() && self.di_serie(k) == Serie::Caso => "Quando ricevi l'arma, il gioco sceglie uno degli effetti che può avere.".into(),
            None if k == POSTO_MALUS && self.di_serie(k) == Serie::Niente => "In partita il malus ce l'hanno le armi rosse, quelle della Profondità.".into(),
            None => String::new(),
        };
        Self::spiega(z, [x, y + h - 33.0, w], 2, &info);
        Some(e)
    }
    fn largo_passive(&self, z: &mut Tela, [x, y, w, h]: Riquadro) -> Option<Elenco> {
        let sin = (w - 44.0) * 0.62;
        z.titolo(x, y, sin, "Da avere prima del boss");
        let v: Vec<_> = GRUPPI.iter().enumerate().map(|(i, n)| (n.to_string(), i == self.gruppo && !self.cerca(), Az::Gruppo(i))).collect();
        let y1 = z.fila(x, y + 46.0, sin, &v) + 4.0;
        self.barra_cerca(z, [x, y1, sin, 34.0], "una passiva");
        let y2 = y1 + 44.0;
        let ha = passive::accese(&self.addosso, self.s.sei_reliquie);
        let mut elenco = None;
        if self.gruppo == CONTEGGI && !self.cerca() {
            for (k, (c, n)) in CONTI.iter().zip(self.s.conteggi).enumerate() {
                let r = y2 + 45.0 * k as f32;
                z.linea(P::Tenue, x + 8.0, r + 43.0, sin - 16.0);
                z.scritta(x + 12.0, r + 21.0, sin - 356.0, misura(c.nome, sin - 356.0, &[19.0, 16.0]), n == 0 || !c.vale(&ha), c.nome);
                let vale = c.dice(n, &ha);
                if !c.vale(&ha) {
                    z.scritta(x + sin - 338.0, r + 21.0, 180.0, 16.0, true, "Serve la reliquia");
                } else if n > 0 {
                    z.colorata(x + sin - 338.0, r + 21.0, 180.0, misura(&vale, 180.0, &[16.0, 14.5]), VERDE, &vale);
                }
                z.tastino([x + sin - 150.0, r + 5.0, 34.0, 32.0], "−", false, Az::Conta(k, false));
                z.centro([x + sin - 112.0, r + 5.0, 70.0, 32.0], 18.0, &format!("{n} / {}", c.massimo));
                z.tastino([x + sin - 38.0, r + 5.0, 34.0, 32.0], "+", false, Az::Conta(k, true));
            }
        } else {
            elenco = Some(self.elenco(z, x, y2, sin, y + h));
        }
        z.filo(x + sin + 22.0, y, h);
        // a destra cosa si e' scelto, e cosa fa quella sotto il puntatore
        let (dx, dw) = (x + sin + 44.0, w - sin - 44.0);
        z.titolo(dx, y, dw, "Le tue reliquie");
        let l = (dw - 8.0) / 2.0;
        for (k, si) in [false, true].into_iter().enumerate() {
            z.tastino([dx + (l + 8.0) * k as f32, y + 46.0, l, 34.0], QUANTE_RELIQUIE[k], self.s.sei_reliquie == si, Az::Reliquie(si));
        }
        z.titolo(dx, y + 96.0, dw, "Attive");
        let mut v: Vec<(String, String)> = vec![];
        v.extend(CONTI.iter().zip(self.s.conteggi).map(|(c, n)| c.dice(n, &ha)).filter(|t| !t.is_empty()).map(|t| (String::new(), format!("{t} dai conteggi"))));
        // davanti quello che si sta scegliendo: l'elenco e' corto
        let conti = v.len();
        v.extend(self.s.passive.iter().filter_map(|p| self.passiva(*p)).map(|p| (p.immagine(), p.nome.clone())));
        if self.gruppo != CONTEGGI {
            v.rotate_left(conti);
        }
        let posti = 6;
        for (k, (icona, nome)) in v.iter().take(if v.len() > posti { posti - 1 } else { posti }).enumerate() {
            let r = y + 144.0 + 34.0 * k as f32;
            if !icona.is_empty() {
                z.icona(dx, r, 28.0, icona);
            }
            z.scritta(dx + 36.0, r + 14.0, dw - 36.0, misura(nome, dw - 36.0, &[17.0, 14.5]), false, nome);
        }
        if v.is_empty() {
            Self::spiega(z, [dx, y + 156.0, dw], 4, "Nessuna. Quelle che scegli ti arrivano addosso nella stanza prima del boss.");
        } else if v.len() > posti {
            z.scritta(dx + 36.0, y + 158.0 + 34.0 * (posti - 1) as f32, dw - 36.0, 17.0, true, &format!("e altre {}", v.len() - posti + 1));
        }
        if let Some(p) = if let Some(Cosa::Passiva(p)) = self.sotto() { self.passiva(p) } else { None } {
            for (k, t) in a_capo(&p.nome, 17.0, dw, 2).iter().enumerate() {
                z.scritta(dx, y + 384.0 + 21.0 * k as f32, dw, 17.0, false, t);
            }
            Self::spiega(z, [dx, y + 430.0, dw], 5, &p.info);
        } else if self.gruppo == CONTEGGI && !self.cerca() {
            // di quale reliquia ha bisogno il conteggio sotto il puntatore
            let nomi = |k: usize| crate::reliquie::dati().and_then(|d| Some(format!("«{}»", d.eff(CONTI[k].reliquia)?.nome))).unwrap_or_default();
            let (capo, t) = if let Some(Az::Conta(k, _)) = self.fuoco { ("Vale con la reliquia", nomi(k)) } else { ("Come in partita", format!("Ogni conteggio vale solo con la sua reliquia addosso, fra le {} che porti.", if self.s.sei_reliquie { "sei" } else { "tre" })) };
            z.scritta(dx, y + 384.0, dw, 17.0, false, capo);
            Self::spiega(z, [dx, y + 409.0, dw], 6, &t);
        }
        if !v.is_empty() {
            z.tastino([dx, y + h - 34.0, dw, 32.0], "Togli tutte", false, Az::TogliPassive);
        }
        elenco
    }
    /// I tasti in piu': OK e Indietro li scrive gia' il gioco, nella sua barra li' accanto.
    fn guida(&self) -> Vec<Guida> {
        if self.scrive {
            return vec![(vec!["Invio"], "Vai all'elenco"), (vec!["Esc"], "Annulla")];
        }
        let t = nomi_tasti(self.fonte, self.ps);
        let mut v = if self.s.rush { vec![] } else { vec![(vec![t.lb, t.rb], "Menu")] };
        match self.menu {
            Some(0) => v.push((vec![t.lt, t.rt], "Categoria")),
            Some(2) if self.s.modo == SCELTE => match self.lato {
                Lato::Arma => v.push((vec![t.lt, t.rt], "Tipo")),
                Lato::Poteri if self.posti_poteri().len() > 1 => v.push((vec![t.lt, t.rt], "Posto")),
                Lato::Poteri => {}
                Lato::Effetti => v.push((vec![t.lt, t.rt], "Categoria")),
            },
            Some(3) => v.push((vec![t.lt, t.rt], "Gruppo")),
            _ => {}
        }
        if self.s.rush {
            // qui non c'e' niente da svuotare
        } else if self.menu != Some(2) || self.s.modo != SCELTE {
            v.push((vec![t.x], if self.si_rimette() { "Rimetti" } else { "Svuota tutto" }));
        } else if self.s.armi[self.da_svuotare()] != Posto::Vuoto {
            v.push((vec![t.x], "Svuota il posto"));
        }
        v.push((vec![t.y], "Salva"));
        if self.fonte == Fonte::Mouse {
            v.push((vec!["Tasto destro"], "Indietro"));
        }
        v
    }
    fn vista_a(&self, t: f32) -> Vista {
        let mut z = Tela::nuova();
        let k = morbido(self.nata);
        let [x, y, w, h]: Riquadro = std::array::from_fn(|i| misto(NASCE[i], FINESTRA[i], k));
        z.q.scala("Velo", x + 3.0, y + 3.0, (w - 6.0) / 100.0, (h - 6.0) / 100.0);
        z.cornice(P::Pannello, [x, y, w, h]);
        let mut elenco = None;
        if self.nata >= 1.0 {
            z.scritta(x + 24.0, y + 40.0, 90.0, 30.0, false, "Arena");
            for (k, (t, si)) in [("Un boss", false), ("Boss Rush", true)].into_iter().enumerate() {
                z.tastino([x + 120.0 + 134.0 * k as f32, y + 22.0, 128.0, 34.0], t, self.s.rush == si, Az::Rush(si));
            }
            let r = [x + w - 24.0 - 210.0, y + 18.0, 210.0, 42.0];
            z.cornice(P::Bottone, r);
            z.centro(r, 19.0, "Salva");
            z.zone.push((r, Az::Salva));
            let mut r = r;
            if !self.s.rush {
                r = [r[0] - 12.0 - 180.0, r[1], 180.0, r[3]];
                z.cornice(P::Bottone, r);
                z.centro(r, 19.0, if self.si_rimette() { "Rimetti" } else { "Svuota tutto" });
                z.zone.push((r, Az::SvuotaTutto));
            }
            let sinistra = self.vite(&mut z, [r[0] - 40.0, r[1], r[3]]);
            if self.prova {
                let v = compagno::PARTI.map(|(p, t)| (t, compagno::parte() == p, Az::Prova(p)));
                Self::in_alto(&mut z, [sinistra - 40.0, r[1], r[3]], 88.0, "Prova in due", &v);
            }
            z.linea(P::Linea, x + 24.0, y + 70.0, w - 48.0);
            let (fine, k) = (self.larghezze_finali(), morbido(t));
            let mut mx = x + 24.0;
            for m in 0..4 {
                let l = misto(self.da[m], fine[m], k);
                if l < STRETTO {
                    continue;
                }
                let alto = MENU_Y[1] - MENU_Y[0];
                z.cornice(P::Pannello, [mx, MENU_Y[0], l, alto]);
                let capo = [mx + 6.0, MENU_Y[0] + 6.0, l - 12.0, 46.0];
                // nella Boss Rush l'elenco dei boss si apre nel terzo pannello
                let scelgo = self.s.rush && self.menu.is_some() && m == 2;
                if scelgo || !self.s.rush && self.menu == Some(m) {
                    z.cornice(P::Cursore, capo);
                }
                let nome = if scelgo { QUALE_BOSS[self.tuo] } else if self.s.rush { NOMI_RUSH[m] } else { NOMI_MENU[m] };
                z.scritta(mx + 20.0, MENU_Y[0] + 29.0, l - 40.0, 24.0, false, nome);
                z.linea(P::Linea, mx + 14.0, MENU_Y[0] + 54.0, l - 28.0);
                let interno = [mx + 20.0, MENU_Y[0] + 68.0, l - 40.0, alto - 86.0];
                mx += l + SPAZIO;
                if self.s.rush {
                    if t > 0.7 && scelgo {
                        elenco = Some(self.scegli_tuo(&mut z, interno));
                    } else if t > 0.7 {
                        self.boss_rush(&mut z, m, interno);
                    }
                    continue;
                }
                z.zone.push((capo, Az::Capo(m)));
                if self.menu != Some(m) {
                    self.breve(&mut z, m, interno[0], interno[1], interno[2]);
                } else if t > 0.7 {
                    match m {
                        0 => elenco = self.largo_boss(&mut z, interno),
                        1 => {
                            z.titolo(interno[0], interno[1], interno[2], self.altri().unwrap_or("Quanto è forte"));
                            for (n, d) in self.difficolta().into_iter().enumerate() {
                                let r = [interno[0], interno[1] + 48.0 + n as f32 * 54.0, interno[2], 48.0];
                                self.riga_difficolta(&mut z, r, &self.c.difficolta[d].1, d == self.s.difficolta && !self.s.segue, self.altri().is_some(), d);
                            }
                            self.livelli(&mut z, interno);
                        }
                        2 => elenco = self.largo_armi(&mut z, interno),
                        _ => elenco = self.largo_passive(&mut z, interno),
                    }
                }
            }
            // in fondo: cosa succede adesso, il motore, i tasti e la conferma
            let perche = self.fermo_qui();
            let (t, grigio) = if !self.avviso.is_empty() { (self.avviso.as_str(), false) } else if !perche.is_empty() { (perche, false) } else if self.cambiata() { ("Hai modifiche da salvare", true) } else { ("Scelta salvata", true) };
            z.scritta(x + 24.0, 896.0, 1200.0, 20.0, grigio, t);
            let decide = if self.s.rush { "La serie la" } else { "Il boss lo" };
            let sotto = if let Some(t) = compagno::racconta(self.s.segue && !self.s.rush) { t } else if crate::spedizioni::da_solo() || !crate::motore::pronto() { Motore::dice(&self.motore) } else if crate::spedizioni::in_squadra() { "In squadra si parte quando siete tutti «Pronto»".into() } else { format!("Si cerca in {}. {decide} decide chi ospita", if crate::spedizioni::in_due() { "due" } else { "tre" }) };
            z.scritta(x + 24.0, 921.0, 540.0, misura(&sotto, 540.0, &[16.0, 14.0, 12.5]), true, &sotto);
            z.guida(&self.guida());
            let r = [x + w - 24.0 - 210.0, 896.0, 210.0, 46.0];
            z.cornice(P::Bottone, r);
            if perche.is_empty() {
                z.cornice(P::Cursore, r);
            }
            z.centro(r, 20.0, "Avvia");
            z.zone.push((r, Az::Conferma));
        }
        let coi_tasti = self.coi_tasti();
        z.finita(self.fuoco, coi_tasti, elenco)
    }
    /// L'elenco per un boss della propria serie, con le categorie e la ricerca dell'arena.
    fn scegli_tuo(&self, z: &mut Tela, [x, y, w, h]: Riquadro) -> Elenco {
        let v: Vec<_> = self.categorie_boss().into_iter().map(|k| (self.c.categorie[k].clone(), k == self.categoria && !self.cerca(), Az::Categoria(k))).collect();
        let y1 = z.fila(x, y, w, &v) + 4.0;
        self.barra_cerca(z, [x, y1, w, 34.0], "un boss");
        let e = self.elenco(z, x, y1 + 44.0, w, y + h - 48.0);
        z.tastino([x, y + h - 38.0, w, 38.0], "Fatto", false, Az::Capo(0));
        e
    }
    /// Una riga della Boss Rush: in alto il nome, sotto i tre boss nei loro posti. `true` = in grigio, non scelto da nessuno.
    fn riga_serie(&self, z: &mut Tela, r: Riquadro, scelta: bool, [nome, sotto]: [&str; 2], tre: [(String, bool); 3]) -> [Riquadro; 3] {
        let [x, y, w, h] = r;
        z.cornice(P::Casella, r);
        if scelta {
            z.cornice(P::Cursore, r);
        }
        z.scritta(x + 20.0, y + 21.0, 90.0, 22.0, false, nome);
        z.scritta(x + 110.0, y + 22.0, w - 130.0, 17.0, true, sotto);
        let (l, alto) = (w - 24.0, (h - 50.0 - 16.0) / 3.0);
        let mut k = 0;
        tre.map(|(t, grigio)| {
            let q = [x + 12.0, y + 40.0 + (alto + 8.0) * k as f32, l, alto];
            k += 1;
            z.cornice(P::Casella, q);
            let mezzo = q[1] + q[3] / 2.0;
            z.colorata(q[0] + 12.0, mezzo, 20.0, 24.0, ORO, &k.to_string());
            if grigio {
                z.scritta(q[0] + 36.0, mezzo, l - 44.0, 20.0, true, &t);
            } else {
                z.nome_lungo([q[0] + 36.0, q[1], l - 44.0, q[3]], 20.0, None, &t);
            }
            q
        })
    }
    /// La serie del giocatore: i tre boss si cambiano uno per uno.
    fn riga_tua(&self, z: &mut Tela, r: Riquadro, scelta: bool) {
        let tre = self.s.tua.map(|b| b.map_or(("A caso".into(), true), |_| (self.c.nome_boss(b), false)));
        let posti = self.riga_serie(z, r, scelta, ["La tua", "Il primo piano, coi boss che vuoi"], tre);
        z.zone.push(([r[0], r[1], r[2], 38.0], Az::Serie(LA_TUA)));
        for (k, q) in posti.into_iter().enumerate() {
            if self.menu.is_some() && self.tuo == k {
                z.cornice(P::Cursore, q);
            }
            z.zone.push((q, Az::Tuo(k)));
        }
    }
    /// I tre pannelli della Boss Rush: le serie coi loro boss in ordine, la difficolta' e come si gioca.
    fn boss_rush(&self, z: &mut Tela, m: usize, [x, y, w, h]: Riquadro) {
        let ospite = self.solo_ospite();
        match m {
            0 => {
                let alto = (h - 8.0) / 2.0;
                let (caso, tua) = ([x, y, w, alto], [x, y + alto + 8.0, w, alto]);
                let mia = self.s.serie == Quale::Tua;
                let gruppi = ["Un boss della mappa", "Un boss della mappa", "Un boss della mappa più forte"].map(|t| (t.to_string(), true));
                self.riga_serie(z, caso, !ospite && !mia, ["Casuale", "Il primo piano, a sorte a ogni partenza"], gruppi);
                z.zone.push((caso, Az::Serie(0)));
                self.riga_tua(z, tua, !ospite && mia);
            }
            1 => self.graduatoria(z, [x, y, w, h]),
            _ => {
                let mut y1 = y + 8.0;
                for (k, (t, sotto)) in COME_RUSH.iter().enumerate() {
                    z.colorata(x, y1 + 8.0, 20.0, 22.0, ORO, &(k + 1).to_string());
                    z.scritta(x + 30.0, y1 + 8.0, w - 30.0, 20.0, false, t);
                    y1 += 34.0;
                    for r in a_capo(sotto, 17.0, w - 30.0, 2) {
                        z.scritta(x + 30.0, y1, w - 30.0, 17.0, true, &r);
                        y1 += 22.0;
                    }
                    y1 += 14.0;
                }
                let y1 = y + h - 88.0;
                z.titolo(x, y1, w, "Reliquie che valgono");
                let l = (w - 8.0) / 2.0;
                for (k, si) in [false, true].into_iter().enumerate() {
                    z.tastino([x + (l + 8.0) * k as f32, y1 + 48.0, l, 40.0], QUANTE_RELIQUIE[k], self.s.sei_reliquie == si, Az::Reliquie(si));
                }
            }
        }
    }
    /// Simbolo, punti e i gradi uno sotto l'altro. La difficolta' non si sceglie: e' la Profondita' del proprio grado, e in
    /// gruppo quella di chi ospita.
    fn graduatoria(&self, z: &mut Tela, [x, y, w, h]: Riquadro) {
        const L: f32 = 176.0;
        let p = &self.penombra;
        let mut y1 = y;
        if self.simbolo {
            z.immagine([x + (w - L) / 2.0, y - 6.0, L, L], &penombra::immagine(p.simbolo()));
            y1 += L - 6.0;
        }
        let ultima = p.ultima.map_or(String::new(), |u| format!(" ({u:+})"));
        z.centro([x, y1, w, 30.0], 24.0, &format!("{} punti{ultima}", p.punti));
        let manca = p.mancano().map_or("Il simbolo più alto".into(), |m| format!("{m} al prossimo"));
        z.centro([x, y1 + 28.0, w, 24.0], 17.0, &manca);
        y1 += 62.0;
        let gradi = penombra::SOGLIE.iter().enumerate().map(|(k, s)| (self.c.difficolta[k + 1].1.as_str(), *s)).chain([("Il sesto simbolo", penombra::MASSIMO)]);
        for (k, (nome, soglia)) in gradi.enumerate() {
            let r = [x, y1 + 40.0 * k as f32, w, 36.0];
            let (mio, mezzo, n) = (p.simbolo() as usize == k + 1, r[1] + 18.0, soglia.to_string());
            if mio {
                z.cornice(P::Cursore, r);
            }
            z.scritta(x + 12.0, mezzo, w - 80.0, 18.0, !mio, nome);
            z.scritta(x + w - 12.0 - largo(&n, 18.0), mezzo, largo(&n, 18.0) + 4.0, 18.0, !mio, &n);
        }
        let grado = p.grado();
        let sotto = if self.solo_ospite() { "Vale la Profondità di chi ospita".into() } else { format!("Se vinci: +{}", p.se_vinci(grado)) };
        z.centro([x, y + h - 28.0, w, 24.0], 17.0, &sotto);
    }
    fn riga_difficolta(&self, z: &mut Tela, r: Riquadro, nome: &str, scelta: bool, grigia: bool, d: usize) {
        if scelta {
            z.cornice(P::Cursore, r);
        }
        z.linea(P::Tenue, r[0] + 8.0, r[1] + 50.0, r[2] - 16.0);
        z.scritta(r[0] + 16.0, r[1] + 24.0, r[2] - 30.0, 20.0, grigia, nome);
        z.zone.push((r, Az::Diff(d)));
    }
    /// In alto, sempre in vista, ma solo contro un boss: nella Boss Rush non si puo'. A terra ci si rialza da soli, quante volte si vuole.
    /// `dove`: dove finisce, a destra.
    fn vite(&self, z: &mut Tela, dove: [f32; 3]) -> f32 {
        if self.s.rush {
            return dove[0] + 40.0;
        }
        Self::in_alto(z, dove, 90.0, "Vite infinite", &[("Spente", false), ("Accese", true)].map(|(t, si)| (t, self.s.respawn == si, Az::Respawn(si))))
    }
    /// Un nome e i suoi tastini, che finiscono in `x`. Restituisce dove comincia.
    fn in_alto(z: &mut Tela, [x, y, h]: [f32; 3], l: f32, t: &str, v: &[(&str, bool, Az)]) -> f32 {
        let da = x - (l + 6.0) * v.len() as f32 + 6.0;
        let inizio = da - 14.0 - largo(t, 20.0);
        z.scritta(inizio, y + h / 2.0, largo(t, 20.0) + 4.0, 20.0, false, t);
        for (k, (t, acceso, a)) in v.iter().enumerate() {
            z.tastino([da + (l + 6.0) * k as f32, y + 4.0, l, h - 8.0], t, *acceso, *a);
        }
        inizio
    }
    /// Sotto le difficolta', in fondo: sta sempre nello stesso punto, qualunque sia il boss.
    fn livelli(&self, z: &mut Tela, [x, y, w, h]: Riquadro) {
        let y = y + h - 132.0;
        z.titolo(x, y, w, "Il tuo livello");
        let n = self.c.livelli;
        let l = (w - 6.0 * (n - 1) as f32) / n as f32;
        for k in 1..=n {
            z.tastino([x + (l + 6.0) * (k - 1) as f32, y + 48.0, l, 40.0], &k.to_string(), k == self.s.livello, Az::Livello(k));
        }
        z.scritta(x, y + 112.0, w, 17.0, true, "Vale solo per te: in gruppo ognuno sceglie il suo");
    }
    fn difficolta(&self) -> Vec<usize> {
        self.s.boss.and_then(|b| self.c.boss(b)).map_or((0..self.c.difficolta.len()).collect(), |b| b.difficolta.clone())
    }
}
impl Schermo for Stato {
    type Az = Az;
    const NOME: &'static str = "arena";
    fn mani(&mut self) -> Mani<'_, Az> {
        Mani { fonte: &mut self.fonte, fuoco: &mut self.fuoco, ps: &mut self.ps, presa: &mut self.presa, scrive: &mut self.scrive, testo: &mut self.testo, scorri: &mut self.scorri }
    }
    fn vista(&self) -> Vista {
        self.vista_a(self.t)
    }
    fn finale(&self) -> Vista {
        self.vista_a(1.0)
    }
    fn passa(&mut self, dt: f32) -> bool {
        self.avanza(dt)
    }
    fn nata(&self) -> bool {
        self.nata >= 1.0
    }
    fn premi(&mut self, tasti: u32) {
        if tasti != 0 && self.annulla() {
            return;
        }
        let s = self.tasti(tasti);
        self.scrivi_scelta(s);
    }
    fn clicca(&mut self, a: Az) {
        if self.annulla() {
            return;
        }
        let s = self.usa(a);
        self.scrivi_scelta(s);
    }
    fn indietro(&mut self) {
        if !self.annulla() {
            self.torna();
        }
    }
    fn fuori(&self) -> bool {
        self.incontro.is_none() && self.fuori_dai_menu()
    }
    fn parte(&mut self) -> bool {
        self.incontro.is_none() && std::mem::take(&mut self.avvia)
    }
    fn ogni_secondo(&mut self) -> bool {
        let m = leggi_file("stato.json").and_then(|t| Motore::da(&t));
        let simbolo = penombra::c_e_il_simbolo();
        let cambiato = m != self.motore || simbolo != self.simbolo;
        (self.motore, self.simbolo) = (m, simbolo);
        cambiato
    }
    fn quante_righe(&self) -> usize {
        self.righe().len()
    }
    fn riga(i: usize) -> Az {
        Az::Riga(i)
    }
    fn numero_riga(a: Az) -> Option<usize> {
        if let Az::Riga(i) = a { Some(i) } else { None }
    }
    fn casella_cerca() -> Az {
        Az::Cerca
    }
    fn inizio(&self) -> Az {
        if self.s.rush {
            return Az::Serie(if self.s.serie == Quale::Tua { LA_TUA } else { 0 });
        }
        Az::Capo(self.menu.unwrap_or(0))
    }
}
static APERTA: Mutex<Option<Aperta<Stato>>> = Mutex::new(None);
/// La finestra e' sullo schermo? Nel dubbio, mentre si sta disegnando, si'.
pub fn aperta() -> bool {
    APERTA.try_lock().map_or(true, |a| a.is_some())
}

/// Il bottone si aggiunge solo se il motore ha messo il suo catalogo.
pub fn presente() -> bool {
    cartella().is_some_and(|c| c.join("catalogo.json").is_file())
}
/// `d`: la finestra del gioco da cui si apre. Vero se si apre.
pub unsafe fn apri(d: usize) -> bool {
    let Some(c) = leggi_file("catalogo.json").and_then(|t| Catalogo::del_gioco(&t)) else {
        scrivi("[arena] catalogo.json mancante o rotto");
        return false;
    };
    let scelta = leggi_file("scelta.json").and_then(|t| Scelta::da(&t, &c));
    let motore = leggi_file("stato.json").and_then(|t| Motore::da(&t));
    scrivi(&format!("[arena] {} boss ({} pronti), {} armi, {} effetti, scelta salvata {}, motore {motore:?}", c.boss.len(), c.boss.iter().filter(|b| b.pronto).count(), c.armi.len(), c.effetti.len(), scelta.is_some()));
    let ora = std::time::Instant::now();
    let tabella = Schede::dal_gioco(&c);
    let passive = passive::tutte(&crate::tabelle::Gioco);
    let [armi, abilita, incantesimi, descrizioni] = tabella.poteri.quanti();
    scrivi(&format!("[arena] schede di {} armi e {} effetti; possibili: {armi} armi, {abilita} abilita', {incantesimi} incantesimi, {descrizioni} descrizioni; {} passive; {} ms", tabella.armi.len(), tabella.effetti.len(), passive.len(), ora.elapsed().as_millis()));
    let mut s = Stato::nuovo(c, scelta, motore).con_tabella(tabella, passive);
    s.addosso = passive::addosso();
    s.prova = compagno::permesso();
    s.penombra = penombra::leggi();
    scrivi(&format!("[arena] condizioni accese dalle reliquie: {:?}", s.addosso));
    finestra::apri(&APERTA, d, s, &FOTOGRAMMA);
    // dopo averla aperta: cosi' `spedizioni::guarda` non li toglie
    penombra::nel_menu(true);
    true
}
azione!(FOTOGRAMMA, fotogramma, (_i: *mut c_void, _dt: *const f32, dialogo: usize) -> (), {
    giro_di(&APERTA, dialogo);
});

#[cfg(test)]
mod prove {
    use super::*;
    use crate::{arena_dati::prove::catalogo, misure::ARENA_PEZZI};
    use std::collections::{BTreeSet, HashSet};

    fn tutte_le_passive() -> Vec<Passiva> {
        crate::poteri::prove::copia().map_or_else(passive::prove::finte, |t| passive::tutte(&t))
    }
    fn pronto(motore: Option<Motore>) -> Stato {
        let c = catalogo(true);
        let tabella = crate::arena_numeri::prove::tabella(&c);
        let mut s = Stato::nuovo(c, None, motore).con_tabella(tabella, tutte_le_passive());
        (s.nata, s.t) = (1.0, 1.0);
        (s.s.confermate, s.salvata.confermate) = (true, true);
        s
    }
    const LATI: [Lato; 3] = [Lato::Arma, Lato::Poteri, Lato::Effetti];
    /// La prima arma di un tipo.
    fn del_tipo(s: &Stato, tipo: &str) -> u32 {
        s.c.armi.iter().find(|a| s.c.tipi[a.tipo] == tipo).unwrap().id
    }
    fn mette(s: &mut Stato, arma: u32) {
        (s.s.modo, s.s.armi[0], s.posto) = (SCELTE, Posto::Arma(arma), 0);
        s.allarga(Some(2));
    }
    /// L'elenco con dentro tutte le scelte possibili per il posto aperto.
    fn poteri_in_elenco(s: &Stato) -> Vec<u32> {
        s.righe().iter().filter_map(|r| if let Cosa::Potere(x) = r.cosa { x } else { None }).collect()
    }
    fn fermo(s: &mut Stato) {
        s.t = 1.0;
        s.da = s.larghezze_finali();
        s.conta = (s.numeri(), s.numeri(), 1.0);
    }
    /// Arma con tre effetti e altre versioni, messa nel primo posto.
    fn con_effetti(s: &mut Stato) -> u32 {
        let a = s.c.armi.iter().find(|a| a.effetti == 3 && a.varianti.len() > 6).unwrap().id;
        s.s.modo = SCELTE;
        s.s.armi[0] = Posto::Arma(a);
        s.allarga(Some(2));
        a
    }
    fn controlla(s: &Stato, dove: &str) {
        let v = s.vista();
        assert_eq!(v.mancati, 0, "{dove}: mancano pezzi");
        let nomi: HashSet<&str> = v.quadro.0.iter().map(|e| e.nome.as_str()).collect();
        assert_eq!(nomi.len(), v.quadro.0.len(), "{dove}: pezzi usati due volte");
        assert_eq!(nomi.len(), ARENA_PEZZI.iter().map(|p| p.1).sum::<usize>() + 3);
        for (i, (r, a)) in v.zone.iter().enumerate() {
            assert!(r[0] >= 50.0 && r[1] >= 112.0 && r[0] + r[2] <= 1870.0 && r[1] + r[3] <= 980.0, "{dove}: {a:?} fuori {r:?}");
            for (q, b) in &v.zone[i + 1..] {
                let sopra = r[0] + 0.5 < q[0] + q[2] && q[0] + 0.5 < r[0] + r[2] && r[1] + 0.5 < q[1] + q[3] && q[1] + 0.5 < r[1] + r[3];
                assert!(!sopra, "{dove}: {a:?} {r:?} sopra {b:?} {q:?}");
            }
        }
    }
    /// Con le quattro direzioni si arriva a tutto quello che si vede.
    fn raggiunge(s: &mut Stato, dove: &str) {
        fermo(s);
        controlla(s, dove);
        s.fonte = Fonte::Tastiera;
        let tutte: Vec<Az> = s.vista().zone.iter().map(|z| z.1).collect();
        let (mut viste, mut coda, scorri): (Vec<Az>, _, _) = (vec![], vec![s.inizio()], s.scorri);
        while let Some(a) = coda.pop() {
            if viste.contains(&a) || !tutte.contains(&a) {
                continue;
            }
            viste.push(a);
            for v in [fuoco::SU, fuoco::GIU, fuoco::SINISTRA, fuoco::DESTRA] {
                (s.fuoco, s.scorri) = (Some(a), scorri);
                s.muovi(v);
                coda.push(s.fuoco.unwrap());
            }
        }
        s.scorri = scorri;
        let mancano: Vec<_> = tutte.iter().filter(|a| !viste.contains(a)).collect();
        assert!(mancano.is_empty(), "{dove}: non si arriva a {mancano:?}");
    }
    /// Il clic che ha aperto la finestra non conta; dopo averlo lasciato, ogni clic vale una volta.
    #[test]
    fn suoni() {
        use crate::suoni::{sentiti, Suono::*};
        let mut a = Aperta::nuova(pronto(None), (0.0, 0.0));
        let fai = |a: &mut Aperta<Stato>, t: u32| {
            a.fai(Fonte::Controller, t);
            sentiti()
        };
        sentiti();
        // il primo tasto accende solo il riquadro
        assert_eq!(fai(&mut a, fuoco::A), [Sposta]);
        assert_eq!((fai(&mut a, fuoco::A), a.s.menu), (vec![Conferma], Some(0)));
        assert_eq!(fai(&mut a, fuoco::GIU), [Sposta]);
        assert_eq!((fai(&mut a, RB), a.s.menu), (vec![Scheda], Some(1)));
        assert_eq!((fai(&mut a, fuoco::B), a.s.menu), (vec![Indietro], None));
        // in cima non si va piu' su
        for _ in 0..30 {
            a.fai(Fonte::Controller, fuoco::SU);
        }
        sentiti();
        assert_eq!(fai(&mut a, fuoco::SU), []);
        // da fuori B chiude la finestra: lo dice chi la chiude, una volta sola
        assert!(a.s.fuori());
        assert_eq!(fai(&mut a, fuoco::B), []);
        // quello che non si puo' fare
        a.s.vai(Az::Cerca);
        assert_eq!(fai(&mut a, fuoco::A), [Errore]);
        // mouse: ci si passa sopra, si clicca, si tiene premuto, si torna indietro
        let r = a.s.vista().zone.iter().find(|z| z.1 == Az::Capo(3)).unwrap().0;
        let m = |sinistro, destro| crate::mouse::Mouse { x: r[0] + r[2] / 2.0, y: r[1] + r[3] / 2.0, sinistro, destro };
        a.col_mouse(m(false, false), true, 0);
        assert_eq!(sentiti(), [Sposta]);
        a.col_mouse(m(false, false), true, 0);
        assert_eq!(sentiti(), []);
        a.col_mouse(m(true, false), false, 0);
        a.col_mouse(m(true, false), false, 0);
        assert_eq!((sentiti(), a.s.menu), (vec![Conferma], Some(3)));
        a.col_mouse(m(false, true), false, 0);
        assert_eq!((sentiti(), a.s.menu), (vec![Indietro], None));
    }
    #[test]
    fn clic_del_mouse() {
        let mut a = Aperta::nuova(pronto(None), (0.0, 0.0));
        let r = a.s.vista().zone.iter().find(|z| z.1 == Az::Capo(0)).unwrap().0;
        let m = |sinistro| crate::mouse::Mouse { x: r[0] + r[2] / 2.0, y: r[1] + r[3] / 2.0, sinistro, destro: false };
        a.col_mouse(m(true), true, 0);
        assert_eq!(a.s.menu, None);
        a.col_mouse(m(false), false, 0);
        a.col_mouse(m(true), false, 0);
        assert_eq!(a.s.menu, Some(0));
        a.s.allarga(None);
        a.col_mouse(m(true), false, 0);
        assert_eq!(a.s.menu, None, "tenuto premuto non riclicca");
    }
    #[test]
    fn si_arriva_dappertutto() {
        let mut s = pronto(None);
        raggiunge(&mut s, "chiusa");
        s.allarga(Some(0));
        for k in 0..s.c.categorie.len() {
            s.cambia_categoria(k);
            raggiunge(&mut s, "boss");
        }
        s.allarga(Some(1));
        raggiunge(&mut s, "difficolta");
        s.s.modo = 1;
        s.allarga(Some(2));
        raggiunge(&mut s, "armi casuali");
        con_effetti(&mut s);
        raggiunge(&mut s, "armi");
        s.tipi = true;
        s.scorri = 0;
        raggiunge(&mut s, "tipi");
        s.tipi = false;
        for tipo in ["Pugnali", "Bastoni", "Sigilli", "Scudi grandi", "Archi"] {
            let a = del_tipo(&s, tipo);
            mette(&mut s, a);
            for lato in LATI {
                s.lato = lato;
                s.al_posto();
                raggiunge(&mut s, &format!("{tipo} {lato:?}"));
            }
        }
        // un posto vuoto e uno a caso non hanno niente da scegliere, ma si gira lo stesso
        for p in [Posto::Vuoto, Posto::Caso] {
            s.s.armi[0] = p;
            for lato in LATI {
                s.lato = lato;
                s.al_posto();
                raggiunge(&mut s, &format!("{p:?} {lato:?}"));
            }
        }
    }
    #[test]
    fn ogni_voce_ci_sta() {
        let mut s = pronto(None);
        s.allarga(Some(0));
        for id in s.c.boss.iter().map(|b| b.id).collect::<Vec<_>>() {
            s.s.boss = Some(id);
            s.allarga(Some(0));
            fermo(&mut s);
            controlla(&s, "boss");
            assert!(s.vista().zone.iter().any(|z| matches!(z.1, Az::Riga(i) if s.righe()[i].scelta)), "la riga scelta si vede");
        }
        s.s.modo = SCELTE;
        for id in s.c.armi.iter().map(|a| a.id).collect::<Vec<_>>() {
            s.s.armi = vec![Posto::Arma(id); 6];
            for lato in LATI {
                s.lato = lato;
                s.allarga(Some(2));
                fermo(&mut s);
                controlla(&s, &format!("arma {id} {lato:?}"));
            }
        }
    }
    /// Tutto coi soli tasti: boss, difficolta', arma, elemento, effetto e conferma.
    #[test]
    fn giro_completo_coi_tasti() {
        for fonte in [Fonte::Tastiera, Fonte::Controller] {
            let mut s = pronto(None);
            s.fonte = fonte;
            assert!(s.fuori());
            s.tasti(fuoco::GIU);
            assert_eq!(s.fuoco, Some(Az::Capo(0)));
            s.tasti(fuoco::A);
            assert!(!s.fuori() && s.menu == Some(0) && s.fuoco == Some(Az::Riga(0)));
            // sotto "Casuale" c'e' il compagno, poi i boss
            s.tasti(fuoco::GIU);
            s.tasti(fuoco::GIU);
            s.tasti(fuoco::A);
            assert!(s.s.boss == Some(s.c.della(0)[0].0.id) && s.menu == Some(1));
            s.tasti(fuoco::GIU);
            s.tasti(fuoco::A);
            assert_eq!((s.s.difficolta, s.menu, s.fuoco), (1, Some(1), Some(Az::Livello(15))));
            s.tasti(fuoco::SINISTRA);
            s.tasti(fuoco::A);
            assert_eq!((s.s.livello, s.menu), (14, Some(2)));
            s.usa(Az::Modo(SCELTE));
            assert_eq!(s.fuoco, Some(Az::Posto(0)));
            s.tasti(fuoco::A);
            assert!(matches!(s.fuoco, Some(Az::Riga(_))));
            let k = s.righe().iter().position(|r| matches!(r.cosa, Cosa::Arma(Posto::Arma(a)) if s.c.arma(a).unwrap().effetti > 0 && !s.c.arma(a).unwrap().varianti.is_empty())).unwrap();
            s.fuoco = Some(Az::Riga(k));
            s.tasti(fuoco::A);
            assert_eq!(s.fuoco, Some(Az::Elemento(0)));
            s.tasti(fuoco::DESTRA);
            s.tasti(fuoco::A);
            assert_eq!(s.fuoco, Some(Az::Lato(Lato::Poteri)));
            s.tasti(fuoco::A);
            assert_eq!(s.fuoco, Some(Az::PostoPotere(0)));
            s.tasti(fuoco::A);
            assert_eq!(s.fuoco, Some(Az::Riga(0)));
            s.tasti(fuoco::GIU);
            s.tasti(fuoco::A);
            assert!(s.s.poteri[0][0].is_some() && s.fuoco == Some(Az::PostoPotere(0)));
            s.tasti(fuoco::SU);
            assert_eq!(s.fuoco, Some(Az::Lato(Lato::Poteri)));
            s.tasti(fuoco::DESTRA);
            s.tasti(fuoco::A);
            assert_eq!(s.fuoco, Some(Az::PostoEffetto(0)));
            s.tasti(fuoco::A);
            s.fuoco = Some(Az::Riga(2));
            s.tasti(fuoco::A);
            assert!(s.s.effetti[0][0].is_some_and(|e| s.arma().unwrap().gruppo.contains(&e)), "{:?}", s.avviso);
            // indietro, un passo alla volta fino a fuori
            for atteso in [Az::Posto(0), Az::Capo(2)] {
                s.tasti(fuoco::B);
                assert_eq!(s.fuoco, Some(atteso));
            }
            s.tasti(fuoco::B);
            assert!(s.uscita && s.fuori() && s.avviso.contains("non salvate"));
            s.fuoco = Some(Az::Conferma);
            let x = s.tasti(fuoco::A).expect("si salva");
            s.salvato(Ok(()));
            assert!(!s.cambiata() && s.fuori() && s.parte() && !s.parte(), "si parte una volta sola");
            s.tasti(fuoco::Y);
            s.salvato(Ok(()));
            assert!(!s.parte(), "Salva non fa partire");
            assert_eq!(Scelta::da(&x.testo(&s.c), &s.c).unwrap(), x);
        }
    }
    /// Boss e difficolta' lasciati a un compagno: la difficolta' non si tocca, il livello si'.
    #[test]
    fn sceglie_il_compagno() {
        let mut s = pronto(None);
        s.allarga(Some(0));
        s.usa(Az::Riga(2));
        assert!(s.s.boss.is_some());
        s.usa(Az::Riga(1));
        assert!(s.s.segue && s.s.boss.is_none() && s.righe().iter().filter(|r| r.scelta).count() == 1);
        for m in [None, Some(0), Some(1)] {
            s.allarga(m);
            fermo(&mut s);
            controlla(&s, "compagno");
            assert!(s.vista().quadro.0.iter().any(|e| e.testo.as_deref().is_some_and(|t| t.contains("compagno"))), "{m:?}");
        }
        s.usa(Az::Diff(3));
        assert!(s.s.difficolta == 0 && s.avviso.contains("compagno"));
        s.usa(Az::Livello(6));
        assert_eq!(s.s.livello, 6);
        assert!(s.usa(Az::Conferma).is_some_and(|x| x.segue));
        // scegliendo un boss, anche a caso, si torna a decidere da qui
        s.allarga(Some(0));
        s.usa(Az::Riga(0));
        assert!(!s.s.segue && s.s.boss.is_none());
    }
    /// Senza armi scelte Avvia non parte e porta nel menu giusto. Salvare si puo' sempre.
    #[test]
    fn senza_armi_non_si_parte() {
        let mut s = pronto(None);
        s.s.confermate = false;
        raggiunge(&mut s, "da scegliere");
        assert!(s.usa(Az::Salva).is_some() && !s.avvia);
        assert!(s.usa(Az::Conferma).is_none() && s.menu == Some(2) && !s.avvia && s.avviso.contains("scegli le tue armi"));
        raggiunge(&mut s, "armi da scegliere");
        // sei posti vuoti non bastano
        s.usa(Az::Modo(SCELTE));
        assert!(s.usa(Az::Conferma).is_none() && s.avviso.contains("almeno un'arma"));
        s.scegli(Cosa::Arma(Posto::Caso));
        assert!(s.usa(Az::Conferma).is_some() && s.avvia);
        // "Di partenza" va bene, se lo si sceglie
        s.avvia = false;
        s.usa(Az::Modo(0));
        assert!(s.usa(Az::Conferma).is_some() && s.avvia);
        assert_eq!([0, 2, 3, 5].map(mano), ["Destra 1", "Destra 3", "Sinistra 1", "Sinistra 3"]);
    }
    /// Un'arma arriva con la sua rarita'; si puo' alzare, e se c'e' anche rossa. La scheda e il file la seguono.
    #[test]
    fn rarita_dell_arma() {
        let mut s = pronto(None);
        let a = s.c.armi.iter().find(|a| a.effetti == 3 && a.livello == 2 && s.tabella.poteri.di(a.id).rossi.is_some() && s.tabella.poteri.di(a.id).rarita == 1).unwrap().id;
        mette(&mut s, a);
        assert_eq!(s.rarita_possibili(), [Rarita::Sua, Rarita::Piu(1), Rarita::Piu(2), Rarita::Rossa]);
        let sfondo = |s: &Stato, n: &str| s.vista().quadro.0.iter().filter(|e| e.testo.as_deref().is_some_and(|t| t.contains(&format!("RaritySlot_{n}'")))).count();
        for (k, n) in ["01", "02", "03", "10"].into_iter().enumerate() {
            s.usa(Az::Rarita(k));
            fermo(&mut s);
            controlla(&s, n);
            assert_eq!(sfondo(&s, n), 2, "{n}: nella scheda e nel posto");
        }
        let x = s.usa(Az::Salva).unwrap();
        assert!(x.rarita[0] == Rarita::Rossa && Scelta::da(&x.testo(&s.c), &s.c).unwrap() == x);
        // rossa ha anche un malus di serie
        assert_ne!(s.di_serie(1), Serie::Niente);
        s.allarga(Some(2));
        s.scegli(Cosa::Arma(Posto::Arma(del_tipo(&s, "Pugnali"))));
        assert_eq!(s.s.rarita[0], Rarita::Sua, "un'arma nuova torna alla sua");
    }
    /// L'indicatore dice il vero e, premuto finche' serve, porta a un'arma che in partita esce.
    #[test]
    fn in_partita_si_trova() {
        let mut s = pronto(None);
        let mut volte = [0usize; 2];
        for (id, gruppo, varianti) in s.c.armi.iter().filter(|a| a.effetti == 3).map(|a| (a.id, a.gruppo.clone(), a.varianti.iter().map(|v| v.0).collect::<Vec<_>>())).step_by(3).collect::<Vec<_>>() {
            mette(&mut s, id);
            s.s.effetti[0] = [None; 3];
            s.s.rarita[0] = Rarita::Sua;
            if !s.tabella.poteri.uscite.c_e(id) {
                assert!(s.guaio().is_some_and(|g| g.fare.is_none()));
                continue;
            }
            assert_eq!(s.guaio(), None, "{id} com'e' in partita si trova");
            for (k, r) in s.rarita_possibili().into_iter().enumerate() {
                for passo in [1, 7, 13] {
                    s.usa(Az::Rarita(k));
                    s.s.armi[0] = Posto::Arma(if passo == 7 { varianti.first().copied().unwrap_or(id) } else { id });
                    s.s.effetti[0] = [gruppo.get(passo).copied(), gruppo.get(passo * 5).copied(), Some(0)];
                    s.sistema();
                    let mut giri = 0;
                    while let Some(g) = s.guaio() {
                        volte[1] += 1;
                        assert!(!g.problema.is_empty() && !g.rimedio.is_empty());
                        fermo(&mut s);
                        controlla(&s, "guaio");
                        assert!(s.vista().zone.iter().any(|z| z.1 == Az::Aggiusta));
                        s.usa(Az::Aggiusta);
                        giri += 1;
                        assert!(giri < 8, "{id} {r:?}: non si sistema, {g:?}");
                    }
                    volte[0] += 1;
                    assert!(s.esce(s.s.rarita[0], &s.s.effetti[0]));
                }
            }
        }
        println!("armi guardate {}, problemi risolti {}", volte[0], volte[1]);
        assert!(volte[1] > 50);
    }
    #[test]
    fn un_posto_solo() {
        let mut s = pronto(None);
        let a = con_effetti(&mut s);
        s.s.armi = vec![Posto::Arma(a); 6];
        s.usa(Az::VuotaPosto(3));
        assert!(s.s.armi[3] == Posto::Vuoto && s.s.armi.iter().filter(|p| **p == Posto::Vuoto).count() == 1 && s.posto == 3);
        // col tasto X si svuota quello su cui si e'
        s.fonte = Fonte::Controller;
        s.fuoco = Some(Az::Posto(5));
        s.s.effetti[5][0] = Some(0);
        s.tasti(fuoco::X);
        assert_eq!((s.s.armi[5], s.s.effetti[5], s.fuoco), (Posto::Vuoto, [None; 3], Some(Az::Posto(5))));
        raggiunge(&mut s, "posti in parte vuoti");
    }
    #[test]
    fn passive_scelte() {
        let mut s = pronto(None);
        for g in 0..GRUPPI.len() {
            s.allarga(Some(3));
            s.usa(Az::Gruppo(g));
            raggiunge(&mut s, GRUPPI[g]);
            (0..s.righe().len().min(7)).for_each(|i| {
                s.usa(Az::Riga(i));
            });
        }
        assert!(s.s.passive.len() > 9 && s.righe().is_empty());
        // premuta di nuovo si toglie
        s.usa(Az::Gruppo(0));
        let n = s.s.passive.len();
        s.usa(Az::Riga(0));
        assert_eq!(s.s.passive.len(), n - 1);
        s.usa(Az::Conta(0, false));
        (0..9).for_each(|_| {
            s.usa(Az::Conta(0, true));
        });
        s.usa(Az::Conta(3, true));
        // senza la sua reliquia un conteggio non vale, e lo si dice
        let c_e = |s: &Stato, t: &str| s.vista().quadro.0.iter().filter(|e| e.testo.as_deref().is_some_and(|x| x.contains(t))).count();
        s.usa(Az::Gruppo(CONTEGGI));
        fermo(&mut s);
        assert_eq!((c_e(&s, "Serve la reliquia"), c_e(&s, "dai conteggi")), (CONTI.len(), 0));
        s.addosso = vec![vec![7060001], vec![], vec![], vec![7060300], vec![], vec![]];
        assert_eq!((c_e(&s, "Serve la reliquia"), c_e(&s, "Attacco +41% dai conteggi"), c_e(&s, "PV +5%")), (5, 1, 0));
        s.usa(Az::Reliquie(true));
        assert_eq!((c_e(&s, "Serve la reliquia"), c_e(&s, "PV +5% dai conteggi")), (4, 1), "la quarta reliquia conta solo se sono sei");
        for k in [0, 3, 5] {
            s.fuoco = Some(Az::Conta(k, true));
            assert_eq!(c_e(&s, "Vale con la reliquia"), 1);
            raggiunge(&mut s, "conteggi");
        }
        s.usa(Az::Respawn(true));
        assert!(s.s.sei_reliquie && s.s.respawn);
        assert_eq!((s.s.conteggi[0], s.s.conteggi[3]), (CONTI[0].massimo, 1));
        s.fuoco = Some(Az::Riga(1));
        for m in [None, Some(0), Some(2), Some(3)] {
            s.allarga(m);
            raggiunge(&mut s, "passive scelte");
        }
        let x = s.usa(Az::Salva).unwrap();
        assert_eq!(Scelta::da(&x.testo(&s.c), &s.c).unwrap(), x);
        s.usa(Az::TogliPassive);
        assert_eq!(s.quante_passive(), 0);
    }
    /// Il tasto delle vite infinite si vede sempre, qualunque menu sia aperto, e dice com'e' messo.
    #[test]
    fn vite_infinite_sempre_in_vista() {
        let mut s = pronto(None);
        for m in [None, Some(0), Some(1), Some(2), Some(3)] {
            s.allarga(m);
            fermo(&mut s);
            for si in [true, false] {
                assert!(s.vista().zone.iter().any(|z| z.1 == Az::Respawn(si)), "{m:?}");
                s.usa(Az::Respawn(si));
                assert!(s.s.respawn == si && s.avviso.contains(if si { "accese" } else { "spente" }));
            }
        }
        // nella Boss Rush no: niente tasto, e nemmeno si cambia
        s.usa(Az::Rush(true));
        fermo(&mut s);
        assert!(!s.vista().zone.iter().any(|z| matches!(z.1, Az::Respawn(_))));
        let prima = s.s.respawn;
        s.usa(Az::Respawn(!prima));
        assert_eq!(s.s.respawn, prima);
    }
    /// La Boss Rush sta nella stessa finestra: si sceglie la serie, la difficolta' e si parte, senza toccare le scelte dell'arena.
    #[test]
    fn boss_rush_nella_finestra() {
        for fonte in [Fonte::Mouse, Fonte::Tastiera] {
            let mut s = pronto(None);
            let a = con_effetti(&mut s);
            (s.s.boss, s.s.difficolta, s.s.confermate) = (Some(907500000), 2, false);
            let arena = s.s.clone();
            s.fonte = fonte;
            s.usa(Az::Rush(true));
            assert!(s.s.rush && s.menu.is_none() && s.t < 1.0);
            // mentre i pannelli si spostano non esce niente
            for t in 0..=10 {
                s.t = t as f32 / 10.0;
                controlla(&s, "verso la Boss Rush");
            }
            for prova in [false, true] {
                s.prova = prova;
                for k in [0, LA_TUA] {
                    s.s.tua = [Some(904290310), None, None];
                    s.usa(Az::Serie(k));
                    assert_eq!(s.s.serie, if k == LA_TUA { Quale::Tua } else { Quale::Caso });
                    assert_eq!(s.inizio(), Az::Serie(k));
                    raggiunge(&mut s, &format!("Boss Rush {k} prova {prova}"));
                }
            }
            s.prova = false;
            s.fonte = fonte;
            // si legge da dove si sorteggia
            let dice = |s: &Stato, t: &str| s.vista().quadro.0.iter().any(|e| e.testo.as_deref() == Some(t));
            assert!(dice(&s, "Un boss della mappa") && dice(&s, "Un boss della mappa più forte"));
            // la difficolta' non si sceglie: e' quella del grado
            assert!(s.vista().zone.iter().all(|z| !matches!(z.1, Az::Diff(_))));
            (s.penombra, s.simbolo) = (Penombra { punti: 2350, ..Default::default() }, true);
            assert!(dice(&s, "2350 punti") && dice(&s, "1650 al prossimo") && dice(&s, "Se vinci: +300") && dice(&s, "9999"));
            controlla(&s, "grado 3");
            s.penombra.punti = penombra::MASSIMO;
            assert!(dice(&s, "Il simbolo più alto"));
            controlla(&s, "9999 punti");
            s.usa(Az::Serie(LA_TUA));
            if fonte != Fonte::Mouse {
                assert_eq!(s.fuoco, Some(Az::Conferma), "scelta la serie si va ad Avvia");
                // i tasti che qui non servono non fanno niente
                let prima = s.s.clone();
                for t in [fuoco::X, fuoco::LB, RB, LT, RT] {
                    s.tasti(t);
                    assert!(s.s == prima && s.menu.is_none());
                }
            }
            // si parte anche senza aver scelto le armi, e il file la ricorda
            let x = s.usa(Az::Conferma).expect("si parte");
            assert!(s.avvia && Scelta::da(&x.testo(&s.c), &s.c).unwrap() == x && x.rush && x.serie == Quale::Tua);
            s.salvato(Ok(()));
            assert!(crate::motore::e_rush());
            // l'arena di prima e' ancora li'
            s.usa(Az::Rush(false));
            assert_eq!(Scelta { serie: Quale::Caso, tua: [None; 3], ..s.s.clone() }, arena);
            assert_eq!(s.s.armi[0], Posto::Arma(a));
            raggiunge(&mut s, "di nuovo arena");
            assert!(s.usa(Az::Conferma).is_none(), "nell'arena le armi servono");
            s.s.confermate = true;
            assert!(s.usa(Az::Conferma).is_some() && !crate::motore::e_rush());
        }
        // chi non ospita non sceglie
        let mut s = pronto(Some(Motore { ospite: Some(false), ..Motore::default() }));
        s.usa(Az::Rush(true));
        s.usa(Az::Serie(LA_TUA));
        s.usa(Az::Tuo(1));
        assert!(s.s.serie == Quale::Caso && s.menu.is_none() && s.avviso.contains("chi ospita"));
        raggiunge(&mut s, "Boss Rush da ospite");
    }
    /// La propria serie: si riempie un posto dopo l'altro, si cambia quello che si vuole e il file la ricorda.
    #[test]
    fn la_tua_serie() {
        let tua = LA_TUA;
        for fonte in [Fonte::Mouse, Fonte::Tastiera] {
            let mut s = pronto(None);
            s.fonte = fonte;
            s.usa(Az::Rush(true));
            // vuota: si comincia dal primo
            s.usa(Az::Serie(tua));
            assert_eq!((s.s.serie, s.menu, s.tuo), (Quale::Tua, Some(0), 0));
            for t in 0..=10 {
                s.t = t as f32 / 10.0;
                controlla(&s, "verso l'elenco");
            }
            for k in 0..3 {
                raggiunge(&mut s, &format!("posto {k}"));
                s.fonte = fonte;
                assert!(s.menu == Some(0) && s.tuo == k);
                // solo boss del Colosseo, in ogni categoria che si vede, con la ricerca e coi tasti
                assert_eq!(s.categorie_boss(), [2, 3, 4, 5, 6, 7, 8], "i giochi in fondo");
                for _ in 0..s.categorie_boss().len() {
                    s.tasti(RT);
                    s.tasti(RT);
                    let v = s.righe();
                    assert!(v.len() > 1 && v.iter().skip(1).all(|r| matches!(r.cosa, Cosa::Boss(Some(b)) if da_serie(b).is_some())), "{}", s.categoria);
                }
                s.testo = "a".into();
                assert!(s.righe().iter().all(|r| matches!(r.cosa, Cosa::Boss(Some(b)) if da_serie(b).is_some())));
                s.testo.clear();
                let i = 3 + k;
                let Cosa::Boss(Some(b)) = s.righe()[i].cosa else { panic!() };
                s.usa(Az::Riga(i));
                assert_eq!(s.s.tua[k], Some(b));
            }
            // l'ultimo: col mouse l'elenco resta, coi tasti si torna al posto
            assert_eq!(s.menu, if fonte == Fonte::Mouse { Some(0) } else { None });
            if fonte == Fonte::Mouse {
                s.usa(Az::Capo(0));
            } else {
                assert_eq!(s.fuoco, Some(Az::Tuo(2)));
            }
            assert_eq!((s.menu, s.inizio()), (None, Az::Serie(tua)));
            raggiunge(&mut s, "la tua serie, piena");
            s.fonte = fonte;
            let testi: String = s.vista().quadro.0.iter().filter_map(|e| e.testo.clone()).collect::<Vec<_>>().join(" ");
            for b in s.s.tua {
                assert!(s.c.nome_boss(b).split_whitespace().all(|p| testi.contains(p)), "{}", s.c.nome_boss(b));
            }
            // i nomi piu' lunghi stanno nel loro posto
            let mut lunghi: Vec<_> = s.c.boss.iter().filter(|b| da_serie(b.id).is_some()).map(|b| (b.nome.chars().count(), b.id)).collect();
            lunghi.sort();
            let prima = s.s.tua;
            s.s.tua = std::array::from_fn(|k| Some(lunghi[lunghi.len() - 1 - k].1));
            for m in [None, Some(0)] {
                s.menu = m;
                fermo(&mut s);
                controlla(&s, "nomi lunghi");
            }
            (s.menu, s.s.tua) = (None, prima);
            // si cambia solo il secondo: gli altri restano, e poi non si salta altrove
            s.usa(Az::Tuo(1));
            assert_eq!((s.menu, s.tuo), (Some(0), 1));
            s.usa(Az::Riga(0));
            assert_eq!(s.s.tua, [prima[0], None, prima[2]]);
            if s.menu.is_some() {
                // scelto col mouse, si torna indietro coi tasti
                s.fonte = Fonte::Tastiera;
                s.torna();
                assert_eq!((s.menu, s.fuoco), (None, Some(Az::Tuo(1))));
                s.fonte = fonte;
            }
            // toccando due volte lo stesso posto l'elenco si richiude
            s.usa(Az::Tuo(2));
            s.usa(Az::Tuo(2));
            assert_eq!(s.menu, None);
            // a caso e ritorno: i boss scelti restano
            s.usa(Az::Serie(0));
            s.usa(Az::Serie(tua));
            assert!(s.menu.is_none() && s.s.serie == Quale::Tua && s.s.tua == [prima[0], None, prima[2]]);
            let x = s.usa(Az::Conferma).expect("si parte");
            let letta = Scelta::da(&x.testo(&s.c), &s.c).unwrap();
            assert!(letta == x && letta.serie == Quale::Tua && letta.tua == s.s.tua && crate::motore::e_rush());
            // nell'arena un signore si puo' ancora scegliere
            s.usa(Az::Tuo(0));
            s.usa(Az::Rush(false));
            s.allarga(Some(0));
            assert!(s.categorie_boss().len() == 11 && s.righe()[1].testo.contains("compagno"));
        }
        // una scelta salvata dalla 1.8 con una serie pronta diventa una a caso, e il resto resta
        let c = catalogo(true);
        let vecchia = Scelta { rush: true, ..Scelta::vuota(&c) };
        let t = vecchia.testo(&c).replace("\"ultimo\": null", "\"ultimo\": 904130700");
        assert!(t.contains("904130700") && Scelta::da(&t, &c).unwrap() == vecchia);
        // un file ritoccato a mano non ci mette un signore della notte
        let mut x = Scelta::vuota(&c);
        (x.serie, x.tua) = (Quale::Tua, [Some(907500000), None, Some(904290310)]);
        assert_eq!(Scelta::da(&x.testo(&c), &c).unwrap().tua, [None, None, Some(904290310)]);
    }
    /// Il compagno di prova: il tasto c'e' solo se richiesto, ci si arriva da ogni menu e dice cosa deve succedere.
    #[test]
    fn compagno_di_prova() {
        let mut s = pronto(None);
        let ci_sono = |s: &Stato| s.vista().zone.iter().filter(|z| matches!(z.1, Az::Prova(_))).count();
        assert_eq!(ci_sono(&s), 0);
        s.prova = true;
        for m in [None, Some(0), Some(1), Some(2), Some(3)] {
            s.allarga(m);
            fermo(&mut s);
            for (p, _) in compagno::PARTI {
                s.usa(Az::Prova(p));
                assert_eq!((ci_sono(&s), compagno::parte()), (5, p));
                let detto = s.vista().quadro.0.iter().any(|e| e.testo.as_deref().is_some_and(|t| t.contains("Prova in due:")));
                assert_eq!(detto, p != Parte::Nessuno, "{m:?} {p:?}");
                raggiunge(&mut s, &format!("compagno di prova {p:?} {m:?}"));
                s.usa(Az::Prova(Parte::Nessuno));
            }
        }
        assert!(!s.cambiata(), "non e' una scelta da salvare");
    }
    /// Prima si legge l'incontro, poi si parte una volta sola; qualunque tasto lo annulla.
    #[test]
    fn incontro_prima_di_partire() {
        let mut s = pronto(None);
        s.prova = true;
        for (p, _) in compagno::PARTI.into_iter().skip(1) {
            for annulla in [false, true] {
                s.usa(Az::Prova(p));
                assert!(s.usa(Az::Conferma).is_some() && s.avvia, "{}", s.avviso);
                assert!(!s.parte() && !s.fuori());
                let mut lette = vec![];
                for giro in 0..4000 {
                    s.passa(0.05);
                    if lette.last() != Some(&s.avviso) {
                        lette.push(s.avviso.clone());
                    }
                    if annulla && giro == 40 {
                        s.indietro();
                        break;
                    }
                    if s.incontro.is_none() {
                        break;
                    }
                }
                assert_eq!(s.parte(), !annulla, "{p:?} {lette:?}");
                assert!(!s.parte());
                if annulla {
                    assert_eq!(s.avviso, "Prova annullata");
                } else {
                    assert!(lette.len() >= 3 && lette.last().unwrap().contains("si parte"), "{lette:?}");
                    assert!(lette.iter().all(|t| largo(t, 22.0) < 1000.0), "{lette:?}");
                }
            }
        }
        s.usa(Az::Prova(Parte::Nessuno));
        assert!(s.usa(Az::Conferma).is_some() && s.parte(), "senza compagno si parte subito");
    }
    /// La guida dice cosa fa X sul posto dove si e' passati, non su quello aperto.
    #[test]
    fn guida_del_posto_giusto() {
        let mut s = pronto(None);
        s.usa(Az::Modo(SCELTE));
        s.allarga(Some(2));
        s.posto = 0;
        s.s.armi[0] = Posto::Vuoto;
        s.s.armi[1] = Posto::Caso;
        let dice = |s: &Stato| s.guida().iter().any(|g| g.1 == "Svuota il posto");
        s.fonte = Fonte::Tastiera;
        s.fuoco = Some(Az::Posto(1));
        assert!(dice(&s));
        s.tasti(fuoco::X);
        assert!(s.s.armi[1] == Posto::Vuoto && !dice(&s));
    }
    /// Da ogni menu, col clic o col tasto X: via tutto, e di nuovo per rimettere.
    #[test]
    fn svuota_tutto_e_rimetti() {
        let mut s = pronto(None);
        for m in [None, Some(0), Some(1), Some(2), Some(3)] {
            for tasto in [false, true] {
                s.fonte = if tasto { Fonte::Controller } else { Fonte::Mouse };
                let a = con_effetti(&mut s);
                let boss = s.c.boss.iter().find(|b| b.difficolta.len() > 2).unwrap().id;
                (s.s.boss, s.s.difficolta, s.s.livello, s.s.confermate) = (Some(boss), 2, 3, true);
                (s.s.armi[4], s.s.effetti[4][0], s.posto) = (Posto::Arma(a), Some(0), 4);
                (s.s.conteggi[0], s.s.sei_reliquie, s.s.respawn) = (2, true, true);
                s.s.passive = s.passive.iter().take(2).map(|p| p.id).collect();
                let prima = s.s.clone();
                s.allarga(m);
                raggiunge(&mut s, &format!("prima di svuotare {m:?}"));
                s.fonte = if tasto { Fonte::Controller } else { Fonte::Mouse };
                s.fuoco = Some(Az::Capo(m.unwrap_or(0)));
                // nelle armi il tasto X svuota un posto solo: li' si usa il bottone
                let preme = |s: &mut Stato| if tasto && m != Some(2) { s.tasti(fuoco::X) } else { s.usa(Az::SvuotaTutto) };
                assert!(preme(&mut s).is_none());
                assert_eq!(s.s, Scelta::vuota(&s.c), "{m:?}");
                assert!(s.menu.is_none() && s.posto == 0 && s.si_rimette() && s.cambiata() && !s.s.manca().is_empty());
                raggiunge(&mut s, &format!("svuotato {m:?}"));
                assert!(preme(&mut s).is_none());
                assert_eq!(s.s, prima, "{m:?}");
                assert!(!s.si_rimette());
            }
        }
        // cambiata una cosa, il bottone torna a svuotare; e su tutto vuoto non fa niente
        s.usa(Az::SvuotaTutto);
        s.usa(Az::Livello(2));
        assert!(!s.si_rimette());
        s.usa(Az::SvuotaTutto);
        assert!(s.s == Scelta::vuota(&s.c) && s.si_rimette());
        s.svuotata = None;
        s.usa(Az::SvuotaTutto);
        assert!(s.avviso.contains("già") && s.s == Scelta::vuota(&s.c));
    }
    /// In gruppo il boss lo decide chi ospita: svuotando le proprie scelte non si tocca.
    #[test]
    fn svuotare_non_tocca_chi_ospita() {
        let mut s = pronto(Some(Motore { ospite: Some(false), ..Motore::default() }));
        let boss = s.c.boss[0].id;
        (s.s.boss, s.s.difficolta, s.s.livello) = (Some(boss), 1, 4);
        s.usa(Az::SvuotaTutto);
        assert_eq!((s.s.boss, s.s.difficolta, s.s.livello), (Some(boss), 1, s.c.livelli));
    }
    /// Nel terzo posto ci sono solo i malus, negli altri due solo i bonus. Le scelte di prima si rimettono a posto.
    #[test]
    fn terzo_posto_solo_malus() {
        let mut s = pronto(None);
        con_effetti(&mut s);
        s.usa(Az::Lato(Lato::Effetti));
        let nomi: Vec<u32> = s.c.effetti.iter().filter(|e| s.c.malus(e)).map(|e| e.id).collect();
        assert!(nomi.len() > 20);
        for k in 0..3 {
            s.usa(Az::PostoEffetto(k));
            let mut quanti = 0;
            for _ in 0..s.categorie_effetti().len() {
                for r in s.righe() {
                    if let Cosa::Effetto(Some(e)) = r.cosa {
                        assert!(e == 0 || nomi.contains(&e) == (k == POSTO_MALUS), "{k}: {}", r.testo);
                        quanti += 1;
                    }
                }
                s.usa(Az::Giro(1));
            }
            assert!(quanti > 10, "{k}: {quanti}");
            s.testo = "riduc".into();
            assert!(s.righe().iter().all(|r| matches!(r.cosa, Cosa::Effetto(Some(e)) if nomi.contains(&e) == (k == POSTO_MALUS))));
            s.pulisci();
            raggiunge(&mut s, "posto degli effetti");
        }
        assert_eq!((s.nome_effetto(0, Some(0)), s.nome_effetto(2, Some(0))), ("Nessun effetto".into(), "Nessun malus".into()));
        let a = s.arma().unwrap();
        let malus = *a.gruppo.iter().find(|e| nomi.contains(e)).unwrap();
        let bonus = *a.gruppo.iter().find(|e| !nomi.contains(e)).unwrap();
        s.s.effetti[0] = [Some(malus), Some(bonus), None];
        s.sistema();
        assert_eq!(s.s.effetti[0], [None, Some(bonus), Some(malus)]);
        s.s.effetti[0] = [None, None, Some(bonus)];
        s.sistema();
        assert_eq!(s.s.effetti[0], [None; 3], "un bonus non puo' stare al posto del malus");
    }
    #[test]
    fn frasi_e_lettere() {
        assert_eq!([frase("aumenta l'attacco"), frase(" Già a posto. "), frase("è così"), frase("")], ["Aumenta l'attacco.", "Già a posto.", "È così.", ""]);
        assert_eq!([0.0, 1.0, 14.9, 15.0, 30.0, 45.0, 60.0, 72.0, 73.0, 200.0].map(lettera), ["-", "E", "E", "D", "C", "B", "A", "A", "S", "S"]);
        // nella scheda ci sono sempre cinque attributi, ognuno con la sua lettera
        let mut s = pronto(None);
        con_effetti(&mut s);
        fermo(&mut s);
        let n = s.numeri();
        for k in 0..5 {
            let t = format!("{}</font>", lettera(n.scala[k]));
            assert!(s.vista().quadro.0.iter().any(|e| e.testo.as_deref().is_some_and(|x| x.contains(&format!("{} ", SCALE[k])) && (x.ends_with(&t) || x.ends_with(lettera(n.scala[k]))))), "{}", SCALE[k]);
        }
    }
    #[test]
    fn effetti_giusti_per_l_arma() {
        let mut s = pronto(None);
        con_effetti(&mut s);
        s.usa(Az::Lato(Lato::Effetti));
        // due della stessa famiglia non stanno insieme
        let a = s.arma().unwrap();
        let (x, y) = a.gruppo.iter().flat_map(|x| a.gruppo.iter().map(move |y| (*x, *y))).find(|(x, y)| x != y && contrasta(&s.c, &[Some(*x)], 9, *y)).unwrap();
        s.scegli(Cosa::Effetto(Some(x)));
        s.usa(Az::PostoEffetto(1));
        s.scegli(Cosa::Effetto(Some(y)));
        assert!(s.s.effetti[0][1].is_none() && s.avviso.contains("insieme"));
        s.scegli(Cosa::Effetto(Some(0)));
        assert_eq!(s.s.effetti[0], [Some(x), Some(0), None]);
        // cambiando elemento restano, cambiando arma no
        s.usa(Az::Elemento(2));
        assert_eq!(s.s.effetti[0][0], Some(x));
        s.scegli(Cosa::Arma(Posto::Caso));
        assert_eq!(s.s.effetti[0], [None; 3]);
        assert!(s.righe().is_empty());
    }
    #[test]
    fn abilita_e_incantesimi() {
        let mut s = pronto(None);
        let a = con_effetti(&mut s);
        s.usa(Az::Lato(Lato::Poteri));
        let v = poteri_in_elenco(&s);
        assert!(v.len() > 1 && s.righe()[0].cosa == Cosa::Potere(None) && s.righe()[0].scelta);
        s.scegli(Cosa::Potere(Some(v[0])));
        assert_eq!(s.s.poteri[0], [Some(v[0]), None, None]);
        // un elemento che non la puo' avere la toglie e lo dice; uno che puo' averla la tiene
        let versioni: Vec<u32> = (0..).map_while(|k| s.versione(k)).collect();
        for (k, id) in versioni.iter().enumerate() {
            s.s.poteri[0][0] = Some(v[0]);
            s.usa(Az::Elemento(k));
            let puo = s.tabella.poteri.quali(*id, 0).contains(&v[0]);
            assert_eq!((s.s.poteri[0][0].is_some(), s.avviso.contains("abilità")), (puo, !puo), "elemento {k}");
        }
        assert!(versioni.iter().any(|id| !s.tabella.poteri.quali(*id, 0).contains(&v[0])));
        // un'altra arma riparte da quelle di serie
        s.usa(Az::Elemento(0));
        s.s.poteri[0][0] = Some(v[0]);
        s.scegli(Cosa::Arma(Posto::Arma(del_tipo(&s, "Bastoni"))));
        assert!(s.s.poteri[0] == [None; 3] && s.avviso.contains("Arma cambiata"));
        // due incantesimi, mai lo stesso due volte
        s.usa(Az::Lato(Lato::Poteri));
        assert_eq!((s.posti_poteri(), s.posto_potere), (vec![1, 2], 1));
        let v = poteri_in_elenco(&s);
        s.scegli(Cosa::Potere(Some(v[3])));
        s.usa(Az::PostoPotere(2));
        assert_eq!(poteri_in_elenco(&s), v, "tutti e due i posti prendono da tutti");
        s.scegli(Cosa::Potere(Some(v[3])));
        assert!(s.s.poteri[0] == [None, Some(v[3]), None] && s.avviso.contains("già nell'altro"));
        s.scegli(Cosa::Potere(Some(v[4])));
        let x = s.usa(Az::Salva).unwrap();
        assert_eq!(x.poteri[0], [None, Some(v[3]), Some(v[4])]);
        assert_eq!(Scelta::da(&x.testo(&s.c), &s.c).unwrap(), x);
        // quello che l'arma non puo' avere non resta nemmeno se era scritto nel file
        let mut y = x.clone();
        y.poteri[0] = [Some(a), Some(1), Some(v[4])];
        let t = std::mem::take(&mut s.tabella);
        let s = Stato::nuovo(catalogo(true), Some(y), None).con_tabella(t, tutte_le_passive());
        assert!(s.s.poteri[0] == [None, None, Some(v[4])] && !s.cambiata());
    }
    /// Passando su una riga la scheda fa vedere quell'arma, o l'arma con quell'effetto. La scelta non cambia.
    #[test]
    fn scheda_sotto_il_puntatore() {
        let mut s = pronto(None);
        let a = con_effetti(&mut s);
        let prima = s.s.clone();
        let altra = s.righe().iter().position(|r| matches!(r.cosa, Cosa::Arma(Posto::Arma(x)) if x != a)).unwrap();
        let Cosa::Arma(p) = s.righe()[altra].cosa else { unreachable!() };
        assert_eq!(s.in_scheda(), Posto::Arma(a));
        s.fuoco = Some(Az::Riga(altra));
        assert_eq!((s.in_scheda(), s.numeri()), (p, s.numeri_di(p)));
        fermo(&mut s);
        controlla(&s, "arma da scegliere");
        s.fuoco = Some(Az::Elemento(1));
        assert_eq!(s.in_scheda(), Posto::Arma(s.versione(1).unwrap()));
        // con un elemento scelto la riga della stessa arma non fa tornare quella normale
        s.s.armi[0] = Posto::Arma(s.versione(1).unwrap());
        let sua = s.righe().iter().position(|r| r.cosa == Cosa::Arma(Posto::Arma(a))).unwrap();
        s.fuoco = Some(Az::Riga(sua));
        assert_eq!(s.in_scheda(), s.s.armi[0]);
        s.s.armi[0] = Posto::Arma(a);
        s.usa(Az::Lato(Lato::Effetti));
        let Some(Cosa::Effetto(Some(e))) = s.righe().last().map(|r| r.cosa) else { unreachable!() };
        s.tabella.effetti.get_mut(&e).unwrap().piu = [50.0, 0.0, 0.0, 0.0, 0.0];
        let senza = s.numeri().attacco[0];
        s.fuoco = Some(Az::Riga(s.righe().len() - 1));
        assert!(s.numeri().attacco[0] > senza);
        s.fuoco = None;
        assert_eq!((s.numeri().attacco[0], &s.s), (senza, &prima));
    }
    /// I numeri partono dai vecchi, si fermano sui nuovi e poi non si ridisegna piu'.
    #[test]
    fn numeri_che_scorrono() {
        let mut s = pronto(None);
        let a = con_effetti(&mut s);
        fermo(&mut s);
        let e = s.arma().unwrap().gruppo[0];
        s.tabella.effetti.insert(e, crate::arena_numeri::Cambio { per: [1.5, 1.0, 1.0, 1.0, 1.0], piu: [0.0; 5], stati: [0.0; 6], a_volte: 0, icona: 0 });
        s.s.effetti[0][0] = Some(e);
        let (prima, dopo) = (s.tabella.armi[&a].attacco[0], s.numeri().attacco[0]);
        assert!(dopo > prima && s.avanza(0.05));
        let meta = s.numeri_ora().attacco[0];
        assert!(prima < meta && meta < dopo, "{prima} {meta} {dopo}");
        while s.avanza(0.05) {}
        assert_eq!(s.numeri_ora(), s.numeri());
        controlla(&s, "numeri cambiati");
    }
    #[test]
    fn ricerca() {
        let mut s = pronto(None);
        s.allarga(Some(0));
        s.usa(Az::Cerca);
        "fulgh".chars().for_each(|c| s.digita(c));
        let v = s.righe();
        assert!(!v.is_empty() && v.iter().all(|r| r.testo.starts_with("Fulghor")));
        s.finito_di_scrivere();
        assert_eq!(s.fuoco, Some(Az::Riga(0)));
        s.tasti(fuoco::B);
        assert!(!s.cerca() && s.menu == Some(0));
        "qqq".chars().for_each(|c| s.digita(c));
        assert!(s.righe().is_empty());
        controlla(&s, "nessun risultato");
        s.finito_di_scrivere();
        assert_eq!(s.fuoco, Some(Az::Cerca));
    }
    #[test]
    fn non_pronti_e_ospite() {
        let mut s = Stato::nuovo(catalogo(false), None, None);
        (s.nata, s.t) = (1.0, 1.0);
        s.allarga(Some(0));
        s.usa(Az::Riga(2));
        assert!(s.s.boss.is_none() && s.avviso.contains("non è ancora pronto"));
        assert!(s.usa(Az::Salva).is_none() && s.avviso.contains("Nessun boss"));
        let mut s = pronto(Some(Motore { fase: "pronta".into(), messaggio: String::new(), ospite: Some(false) }));
        s.allarga(Some(1));
        s.usa(Az::Diff(3));
        assert_eq!(s.s.difficolta, 0);
        s.usa(Az::Livello(9)); // il livello e' di ognuno, anche di chi non ospita
        assert_eq!(s.s.livello, 9);
        for m in 0..4 {
            s.allarga(Some(m));
            raggiunge(&mut s, "ospite");
        }
    }
    /// Mosse a caso con mouse, tastiera, controller e ricerca mescolati: niente si rompe, si copre o esce, e quello
    /// che si salva si rilegge uguale.
    #[test]
    fn mosse_a_caso() {
        let mut n = 0x9e37_79b9_7f4a_7c15u64;
        let mut caso = move |k: usize| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            (n >> 20) as usize % k
        };
        for giro in 0..12 {
            let ospite = [None, Some(true), Some(false)][giro % 3];
            let mut a = Aperta::nuova(pronto(Some(Motore { fase: "pronta".into(), messaggio: String::new(), ospite })), (0.0, 0.0));
            a.col_mouse(crate::mouse::Mouse { x: 0.0, y: 0.0, sinistro: false, destro: false }, false, 0);
            for passo in 0..400 {
                match caso(8) {
                    0..=3 if a.s.scrive => match caso(6) {
                        0 => a.s.finito_di_scrivere(),
                        1 => a.s.torna(),
                        2 => a.s.digita('\u{8}'),
                        _ => a.s.digita(['a', 'e', 'r', ' ', 's', '1'][caso(6)]),
                    },
                    0..=3 => {
                        let t = 1 << [0, 1, 2, 3, 4, 5, 6, 7, 8, 8, 8, 9, 10, 11][caso(14)];
                        // salvare scriverebbe un file: si controlla solo cosa si salverebbe
                        let f = if caso(2) == 0 { Fonte::Tastiera } else { Fonte::Controller };
                        if t != fuoco::A || a.s.fuoco != Some(Az::Conferma) {
                            a.fai(f, t);
                        } else if let Some(x) = a.s.tasti(t) {
                            assert_eq!(Scelta::da(&x.testo(&a.s.c), &a.s.c).unwrap(), x);
                            a.s.salvato(Ok(()));
                        }
                    }
                    4 | 5 => {
                        let v = a.s.finale();
                        let (r, z) = v.zone[caso(v.zone.len())];
                        if z != Az::Conferma {
                            fermo(&mut a.s);
                            let m = |sinistro, destro| crate::mouse::Mouse { x: r[0] + r[2] / 2.0, y: r[1] + r[3] / 2.0, sinistro, destro };
                            let destro = caso(8) == 0;
                            a.col_mouse(m(!destro, destro), true, 0);
                            a.col_mouse(m(false, false), false, 0);
                        }
                    }
                    6 => a.col_mouse(crate::mouse::Mouse { x: 700.0, y: 600.0, sinistro: false, destro: false }, false, caso(9) as i32 - 4),
                    _ => {
                        a.s.avanza(0.1);
                    }
                }
                let s = &mut a.s;
                if passo % 4 == 0 {
                    fermo(s);
                    controlla(s, "a caso");
                    if let (Some(Az::Riga(i)), true) = (s.fuoco, s.coi_tasti()) {
                        assert!(s.vista().zone.iter().any(|z| z.1 == Az::Riga(i)), "riga {i} non in vista: {} righe, da {}", s.righe().len(), s.scorri);
                    }
                }
                assert!(s.posto < s.s.armi.len() && s.posto_effetto < 3 && s.tipo < s.c.tipi.len());
                if let Some(b) = s.s.boss.and_then(|b| s.c.boss(b)) {
                    assert!(b.difficolta.contains(&s.s.difficolta));
                }
                let mut pulita = s.s.clone();
                pulita.sistema(&s.c);
                assert_eq!(pulita, s.s, "la scelta contiene cose non ammesse");
            }
        }
    }
    /// ANTEPRIMA = cartella: scrive com'e' la schermata, per strumenti/vedi.py.
    #[test]
    fn anteprima_arena() {
        let Ok(dove) = std::env::var("ANTEPRIMA") else { return };
        let mut nomi = BTreeSet::new();
        let mut foto = |s: &Stato, nome: &str| {
            assert!(nomi.insert(nome.to_string()));
            let righe: Vec<String> = s.vista().quadro.0.iter().map(|e| format!("{}\t{}\t{}\t{}\t{}\t{}\t{}", e.nome, e.x, e.y, e.sx, e.sy, e.colore.map_or(String::new(), crate::colore::hex), e.testo.clone().unwrap_or("\u{1}".into()))).collect();
            std::fs::write(format!("{dove}/quadro_arena_{nome}.txt"), righe.join("\n")).unwrap();
        };
        let mut s = pronto(Some(Motore { fase: "pronta".into(), messaggio: String::new(), ospite: Some(true) }));
        s.fonte = Fonte::Controller;
        s.allarga(Some(0));
        fermo(&mut s);
        foto(&s, "boss");
        s.usa(Az::Rush(true));
        s.usa(Az::Serie(0));
        s.fuoco = Some(Az::Serie(0));
        (s.penombra, s.simbolo) = (Penombra { punti: 2350, ultima: Some(250), ..Default::default() }, true);
        fermo(&mut s);
        foto(&s, "rush");
        s.usa(Az::Serie(LA_TUA));
        for (k, b) in [904978000, 903050600].into_iter().enumerate() {
            assert_eq!(s.tuo, k);
            s.scegli(Cosa::Boss(Some(b)));
        }
        fermo(&mut s);
        foto(&s, "rush_tua");
        s.torna();
        fermo(&mut s);
        s.prova = true;
        s.usa(Az::Prova(Parte::Ospita));
        foto(&s, "rush_prova");
        s.usa(Az::Prova(Parte::Nessuno));
        s.usa(Az::Rush(false));
        s.allarga(Some(0));
        fermo(&mut s);
        s.prova = true;
        s.usa(Az::Prova(Parte::Ospita));
        foto(&s, "prova");
        s.usa(Az::Prova(Parte::Nessuno));
        (s.prova, s.avviso) = (false, String::new());
        s.usa(Az::Riga(7));
        s.usa(Az::Diff(4));
        con_effetti(&mut s);
        s.s.armi[1] = Posto::Caso;
        let v: Vec<u32> = [90, 200, 333].map(|i| s.c.armi[i].id).into();
        for (p, a) in s.s.armi[2..5].iter_mut().zip(v) {
            *p = Posto::Arma(a);
        }
        s.al_posto();
        s.fuoco = Some(Az::Posto(0));
        fermo(&mut s);
        foto(&s, "armi");
        s.fuoco = Some(Az::Riga(6));
        fermo(&mut s);
        foto(&s, "armi_sopra");
        s.fonte = Fonte::Mouse;
        foto(&s, "mouse");
        s.fonte = Fonte::Controller;
        s.s.armi[0] = Posto::Arma(s.versione(1).unwrap());
        s.usa(Az::Lato(Lato::Poteri));
        let v = poteri_in_elenco(&s);
        s.scegli(Cosa::Potere(Some(v[2])));
        s.fuoco = Some(Az::Riga(4));
        fermo(&mut s);
        foto(&s, "abilita");
        s.fuoco = Some(Az::Posto(0));
        s.posto = 5;
        for (tipo, nome) in [("Bastoni", "incantesimi"), ("Scudi grandi", "scudo")] {
            s.lato = if nome == "scudo" { Lato::Arma } else { Lato::Poteri };
            s.s.armi[5] = Posto::Arma(del_tipo(&s, tipo));
            s.al_posto();
            fermo(&mut s);
            foto(&s, nome);
        }
        s.posto = 0;
        s.usa(Az::Lato(Lato::Effetti));
        s.scegli(Cosa::Effetto(Some(8110702))); // fuoco nell'arma
        s.usa(Az::PostoEffetto(1));
        s.fuoco = Some(Az::Riga(3));
        s.avanza(CONTA * 0.2);
        foto(&s, "effetti_meta");
        fermo(&mut s);
        foto(&s, "effetti");
        s.scegli(Cosa::Effetto(Some(8110702)));
        s.usa(Az::PostoEffetto(2));
        s.fuoco = Some(Az::Riga(4));
        fermo(&mut s);
        foto(&s, "malus");
        s.usa(Az::PostoEffetto(1));
        s.usa(Az::Rarita(1));
        s.fuoco = Some(Az::Aggiusta);
        fermo(&mut s);
        foto(&s, "guaio");
        s.allarga(Some(3));
        (0..6).for_each(|i| {
            s.usa(Az::Riga(i));
        });
        s.addosso = vec![vec![7060001], vec![7060101]];
        s.usa(Az::Conta(0, true));
        s.fuoco = Some(Az::Riga(4));
        fermo(&mut s);
        foto(&s, "passive");
        s.usa(Az::Gruppo(CONTEGGI));
        s.usa(Az::Conta(5, true));
        s.usa(Az::Conta(3, true));
        fermo(&mut s);
        foto(&s, "conteggi");
        s.usa(Az::Respawn(true));
        s.allarga(Some(1));
        fermo(&mut s);
        foto(&s, "difficolta");
        s.nata = 0.35;
        foto(&s, "nasce");
    }
}
