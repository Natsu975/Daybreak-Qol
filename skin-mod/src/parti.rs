//! Parti della skin mostrata e colore scelto per ognuna.
use crate::{capelli, colore::{da_hex, hex, Rgb}, gioco::*, preset, scrivi, tinta, zone};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Condvar, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Parte {
    pub etichetta: String,
    /// Texture, texture#zona, oppure @capelli e simili. Piu' di uno se la voce e' un gruppo.
    pub membri: Vec<String>,
    pub gruppo: char,
    /// Se la voce e' un gruppo, le parti che ci stanno dentro.
    pub apre: Option<char>,
    /// Se e' un dettaglio, la parte a cui appartiene.
    pub padre: Option<usize>,
    /// Dettagli della parte: colore e chiavi.
    pub dettagli: Vec<(&'static str, Vec<String>)>,
}
impl Parte {
    pub fn nuova(etichetta: &str, nome: &str) -> Self {
        Parte { etichetta: etichetta.into(), membri: vec![nome.into()], gruppo: 'A', apre: None, padre: None, dettagli: vec![] }
    }
}

fn classe(p: usize) -> usize {
    leggi(p).wrapping_sub(rva(0))
}
pub fn testo(p: usize) -> String {
    let mut v: Vec<u16> = vec![];
    for i in 0..24 {
        for c in leggi(p + i * 8).to_le_bytes().chunks(2) {
            let c = u16::from_le_bytes([c[0], c[1]]);
            if c == 0 {
                return String::from_utf16_lossy(&v);
            }
            v.push(c);
        }
    }
    String::new()
}
/// Nome leggibile ricavato da quello della texture, per esempio BD_M_5120_legend[cape]_a.
fn etichetta(nome: &str) -> String {
    let n = nome.to_lowercase();
    let zona = n.split_once('[').and_then(|x| x.1.split_once(']')).map(|x| x.0.trim_matches('_').to_string());
    let z = zona.clone().unwrap_or_else(|| n.trim_end_matches("_a").rsplit('_').next().unwrap_or("").to_string());
    for (chiave, voce) in [
        ("hd", "Testa"), ("parts", "Dettagli"), ("other", "Dettagli"), ("cloth", "Vestiti"), ("robe", "Veste"), ("farbric", "Stoffa"), ("fabric", "Stoffa"), ("cape", "Mantello"), ("mantle", "Mantello"), ("head", "Testa"), ("cloak", "Mantello"), ("manteau", "Mantello"), ("hat", "Cappello"), ("hood", "Cappuccio"), ("helm", "Elmo"), ("mask", "Maschera"),
        ("face", "Volto"), ("hair", "Capelli"), ("beard", "Barba"), ("eyelash", "Ciglia"), ("eye", "Occhi"), ("upper", "Busto"), ("lower", "Gambe"), ("leg", "Gambe"),
        ("arm", "Braccia"), ("hand", "Mani"), ("glove", "Guanti"), ("boot", "Stivali"), ("shoe", "Scarpe"), ("fur", "Pelliccia"), ("braid", "Trecce"), ("stencil", "Decorazioni"), ("skin", "Pelle"), ("color", "Capelli"), ("leather", "Cuoio"), ("bone", "Ossa"),
        ("dress", "Veste"), ("skirt", "Gonna"), ("pattern", "Decorazioni"), ("quiver", "Faretra"), ("arrow", "Frecce"), ("metal", "Metallo"), ("feather", "Piume"), ("body", "Corpo"),
    ] {
        if z.contains(chiave) {
            return voce.into();
        }
    }
    match zona {
        Some(z) => z[..1].to_uppercase() + &z[1..],
        None if n.starts_with("wp_") => "Arma".into(),
        None => "Armatura".into(),
    }
}
/// Nomi salvati che non si usano piu': i materiali comuni a tutti i personaggi (AAT100_Fabric_01_a) e le zone di elenchi vecchi.
pub fn comune(nome: &str) -> bool {
    nome.to_lowercase().starts_with("aat") || zone::sparita(nome.trim_start_matches('='))
}
/// Texture di colore di un modello.
pub struct Trama {
    /// Sempre quello del modello normale, cosi' i colori valgono per entrambi.
    pub nome: String,
    pub gx: usize,
    /// Del modello semplificato, che il gioco usa per gli altri giocatori: li' il nome finisce con _a_l.
    pub semplice: bool,
}
fn senza_l(nome: &str) -> Option<(String, bool)> {
    let b = nome.to_lowercase();
    let colora = |b: &str| b.ends_with("_a") || luminosa(b) || di_colore(b).is_some();
    match b.strip_suffix("_l").filter(|x| colora(x)) {
        Some(x) => Some((nome[..x.len()].to_string(), true)),
        None => colora(&b).then(|| (nome.to_string(), false)),
    }
}
/// Texture della luce (_em) che si puo' colorare: solo quelle in zone.txt, come le rune sotto il cappello della Reclusa.
pub fn luminosa(nome: &str) -> bool {
    nome.to_lowercase().ends_with("_em") && zone::di(nome).is_some()
}
/// Per una texture dei rilievi (BD_M_5000_n), che dice anche quanto e' lucido ogni punto, la texture di colore che le sta sopra.
pub fn di_colore(nome: &str) -> Option<String> {
    nome.to_lowercase().ends_with("_n").then(|| format!("{}a", &nome[..nome.len() - 1]))
}
/// Dove si salva la lucidita' di un pezzo: la chiave del suo colore, minuscola, con un = davanti. Vale per il pezzo intero, dettagli compresi.
/// Capelli tinti, luci, macchie e strisce di pelo non ne hanno una.
fn chiave_lucida(chiave: &str) -> Option<String> {
    let k = chiave.split('~').next()?;
    let t = k.split('#').next()?.to_lowercase();
    let liscia = t.ends_with("_a") && !["_color_a", "_fur_a", "_furbase_a"].iter().any(|x| t.ends_with(x));
    (liscia && zona_di(k).is_none_or(|z| z.gruppo != 'S')).then(|| format!("={}", k.to_lowercase()))
}
/// La bestia in cui si trasforma il Giustiziere: una sola per tutte le sue skin.
pub const BESTIA: [&str; 3] = ["c0010_a", "c0010_fur_a", "c0010_shoulder_horn_a"];
/// Skin del Giustiziere: BD_M_5070, 5170, 5270...
pub fn giustiziere<'a>(mut nomi: impl Iterator<Item = &'a str>) -> bool {
    nomi.any(|n| n.get(..9).is_some_and(|x| x.to_lowercase().starts_with("bd_m_5") && x.ends_with("70")))
}
/// Colori scelti per ogni gruppo della skin e quante parti li usano.
fn per_gruppo(c: &BTreeMap<String, Rgb>) -> Vec<(char, Rgb, usize)> {
    // quante volte ogni gruppo usa ogni colore; a parita' vince il primo
    let mut conta: Vec<(char, Rgb, usize)> = vec![];
    for (k, x) in c.iter().filter(|x| !x.0.contains('~') && !x.0.starts_with("c0010")) {
        let texture = k.split('#').next().unwrap();
        let gruppi: Vec<char> = match zone::di(texture) {
            _ if k.starts_with('@') => capelli::CHIAVI.iter().filter(|x| x.0 == k && (x.2 != 'H' || k == "@capelli")).map(|x| x.2).collect(),
            Some(t) => (0..t.zone.len()).filter(|i| !k.contains('#') || chiave_zona(texture, t, *i) == *k).map(|i| t.zone[i].gruppo).collect(),
            None => vec![],
        };
        for g in gruppi {
            match conta.iter_mut().find(|y| y.0 == g && y.1 == *x) {
                Some(y) => y.2 += 1,
                None => conta.push((g, *x, 1)),
            }
        }
    }
    conta
}
/// Il piu' usato di un gruppo; a parita' vince il primo.
fn piu_usato(conta: &[(char, Rgb, usize)], g: char) -> Option<Rgb> {
    conta.iter().filter(|x| x.0 == g).rev().max_by_key(|x| x.2).map(|x| x.1)
}
/// Colore di fiamme e spiriti della Rediviva: quello scelto apposta, altrimenti dalla palette della skin.
/// Una luce scura non si vede: si tiene la tinta e si ravviva.
pub fn colore_effetto(chiave: &str, c: &BTreeMap<String, Rgb>) -> Option<Rgb> {
    c.get(chiave).copied().or_else(|| {
        let conta = per_gruppo(c);
        let ordine = if chiave == crate::effetti::SPIRITI { ['A', 'V', 'M'] } else { ['V', 'A', 'M'] };
        Some(accesa(ordine.into_iter().find_map(|g| piu_usato(&conta, g))?))
    })
}
/// La stessa tinta come luce: viva e ben chiara, il grigio resta grigio.
fn accesa(c: Rgb) -> Rgb {
    let (h, s, v) = crate::colore::in_hsv(c);
    crate::colore::da_hsv(h, if s > 0.12 { (s * 1.15).clamp(0.45, 0.9) } else { s }, v.max(0.9))
}
/// Il pelo della bestia non e' di un colore solo: sul dorso va verso la maschera, sotto verso le zampe, sempre a partire dal suo.
/// Zona, verso quale altra, quanto, e quanta luce.
const SFUMATE: [(&str, &str, f32, f32); 2] = [("Dorso", "Maschera della bestia", 0.3, 1.0), ("Petto e ventre", "Zampe e coda", 0.42, 0.74)];
/// Da quali gruppi della skin prende il colore ogni zona della bestia, in ordine di preferenza.
fn gruppi_bestia(zona: &str) -> &'static [char] {
    match zona {
        "Pelliccia della bestia" => &['V', 'M', 'C'],
        "Zampe e coda" | "Base delle corna" => &['C', 'V', 'M'],
        "Maschera della bestia" | "Corna" => &['M', 'W', 'A'],
        "Cresta" => &['A', 'M', 'V'],
        "Criniera" => &['H', 'V', 'M'],
        _ => &[], // la bocca resta naturale
    }
}
/// Colori della bestia: quelli scelti apposta, altrimenti la palette della skin, zona per zona.
/// Si ricavano da quelli della skin, cosi' anche gli amici la vedono uguale.
pub fn tinte_bestia(nome: &str, c: &BTreeMap<String, Rgb>) -> Tinte {
    let nome = nome.to_lowercase();
    let Some(t) = zone::di(&nome) else { return vec![] };
    let conta = per_gruppo(c);
    let di_gruppo = |g: &char| piu_usato(&conta, *g);
    let tutta = c.get(&nome).copied();
    let suo = |z: &str| {
        // nell'originale le corna sono piu' scure della maschera: lo restano anche con lo stesso colore
        let forza = if z == "Cresta" { 0.75 } else { 1.0 };
        let scelto = c.get(&if t.zone.len() == 1 { nome.clone() } else { format!("{nome}#{z}") }).copied();
        scelto.or(tutta).or_else(|| gruppi_bestia(z).iter().find_map(di_gruppo).map(|x| x.map(|y| (y as f32 * forza).round() as u8)))
    };
    let v: Tinte = (0..t.zone.len())
        .flat_map(|i| {
            let z = t.zone[i].nome;
            let c = match SFUMATE.iter().find(|x| x.0 == z) {
                Some(&(_, altra, quanto, luce)) => c.get(&chiave_zona(&nome, t, i)).copied().or_else(|| {
                    let pelo = suo("Pelliccia della bestia")?;
                    Some(crate::colore::verso(pelo, suo(altra).unwrap_or(pelo), quanto, luce))
                }),
                None => suo(z),
            };
            [c].into_iter().chain([None; zone::PER_ZONA - 1])
        })
        .collect();
    if v.iter().all(|x| x.is_none()) { vec![] } else { v }
}
/// Aquila che porta in partita: per il gioco e' un'arma in mano al giocatore, la stessa per tutta la squadra.
pub fn aquila(nome: &str) -> bool {
    nome.to_lowercase().starts_with("wp_a_6000_")
}
/// Texture che danno il colore all'aquila: le due luci e la sfumatura delle ali. Il corpo e' grigio e va bene con tutti.
fn luce_aquila(nome: &str) -> Option<(String, bool)> {
    let b = nome.to_lowercase();
    let (intero, semplice) = b.strip_suffix("_l").map_or((b.as_str(), false), |x| (x, true));
    ["wp_a_6000_body_em", "wp_a_6000_body_grad_em", "wp_a_6000_body_grad_a"].contains(&intero).then(|| (nome[..intero.len()].to_string(), semplice))
}
fn di_personaggio(nome: &str) -> bool {
    let b = nome.to_lowercase();
    ["bd_", "wp_", "hd_", "fc_"].iter().any(|x| b.starts_with(x))
}
/// Archivio delle texture caricate dal gioco (TexRepositoryImp). Gli altri personaggi mostrano la texture leggera _a_l,
/// che sta solo qui: nel loro modello c'e' il nome della normale, non caricata.
pub fn archivio() -> Vec<Trama> {
    let mut v = vec![];
    scorri_archivio(|nome, gx| {
        if di_personaggio(nome) || nome.to_lowercase().starts_with("c0010_") {
            if let Some((nome, semplice)) = if aquila(nome) { luce_aquila(nome) } else { senza_l(nome) } {
                v.push(Trama { nome, gx, semplice });
            }
        }
    });
    v
}
/// Nome e texture di ogni voce dell'archivio.
pub fn scorri_archivio(mut fai: impl FnMut(&str, usize)) {
    let a = leggi(rva(0x3c1c428));
    if classe(a) != 0x2c95478 {
        return;
    }
    let (n, caselle) = (leggi(a + 0x90) >> 32, leggi(a + 0x98));
    if n == 0 || n > 0x10000 {
        return;
    }
    for mut voce in blocco(caselle, n) {
        for _ in 0..64 {
            if voce == 0 {
                break;
            }
            let c = blocco(voce, 16);
            if c.len() < 16 || c[0] != rva(0x2c95730) {
                break;
            }
            // nome corto: scritto dentro la voce
            let nome = testo(if c[6] > 7 { c[3] } else { voce + 0x18 });
            fai(&nome, c[15]);
            voce = c[10];
        }
    }
}
/// Dati di ogni pezzo del modello (CSFD4FlverModelData).
pub fn dati_dei_pezzi(m: usize) -> Vec<usize> {
    let pezzi: Vec<usize> = match m {
        0 => vec![],
        _ if classe(m) == 0x2c70540 => blocco(m + 0x28, 31).into_iter().filter(|p| *p != 0).collect(),
        _ => vec![m],
    };
    pezzi.into_iter().map(|p| leggi(p + 0x10)).filter(|e| classe(*e) == 0x2c932b8).map(|e| leggi(e + 0x70)).filter(|d| *d != 0).collect()
}
/// Tutte le texture di colore del modello, anche quelle non ancora caricate.
pub fn texture(m: usize) -> Vec<Trama> {
    let mut v = vec![];
    for dati in dati_dei_pezzi(m) {
        let (da, a) = (leggi(dati + 0x418), leggi(dati + 0x420));
        if da == 0 || a <= da || a - da > 0x1000 {
            continue;
        }
        for voce in blocco(da, (a - da) / 8) {
            let Some((nome, semplice)) = senza_l(&testo(leggi(voce + 0x20))) else { continue };
            if di_personaggio(&nome) {
                v.push(Trama { nome, gx: leggi(voce + 0x50), semplice });
            }
        }
    }
    v
}
/// Nome con cui si salva il colore di una zona: quello della texture se e' tutta una zona, un numero distingue le omonime.
/// Per i dettagli si aggiunge ~1, ~2...
fn chiave_zona(nome: &str, t: &zone::Trama, i: usize) -> String {
    if t.zone.len() == 1 {
        return nome.into();
    }
    let z = &t.zone[i];
    let prima = t.zone[..i].iter().filter(|x| x.nome == z.nome).count();
    if prima == 0 { format!("{nome}#{}", z.nome) } else { format!("{nome}#{}{}", z.nome, prima + 1) }
}
/// Zone che il colore di tutta la skin non tocca: le macchie di sangue e, sulla bestia, le sfumature del pelo.
fn a_parte(chiave: &str) -> bool {
    chiave.split_once('#').is_some_and(|(t, z)| SFUMATE.iter().any(|x| x.0 == z) || zone::di(t).is_some_and(|t| t.zone.iter().any(|x| x.gruppo == 'S' && x.nome == z)))
}
fn gruppo_di(etichetta: &str, nome: &str) -> char {
    if nome.to_lowercase().starts_with("wp_") {
        return 'W';
    }
    match etichetta {
        "Volto" | "Corpo" | "Pelle" | "Occhi" => 'P',
        "Capelli" | "Barba" | "Ciglia" | "Trecce" => 'H',
        "Mantello" | "Cappello" | "Cappuccio" | "Veste" | "Gonna" | "Vestiti" | "Stoffa" | "Pelliccia" | "Decorazioni" => 'V',
        "Cuoio" | "Guanti" | "Stivali" | "Scarpe" => 'C',
        "Dettagli" | "Maschera" | "Ossa" | "Piume" => 'A',
        _ => 'M',
    }
}
const GRUPPI: [(char, &str); 11] = [('V', "Vestiti"), ('M', "Armatura"), ('C', "Cuoio"), ('P', "Pelle"), ('H', "Capelli"), ('A', "Accessori"), ('W', "Armi"), ('B', "Abilità"), ('Z', "Bestia"), ('R', "Rune"), ('S', "Sangue")];
/// Voci della finestra: prima i gruppi, poi ogni zona del modello.
pub fn elenca_modello(m: usize) -> Vec<Parte> {
    let tutte: Vec<Trama> = texture(m).into_iter().filter(|t| di_colore(&t.nome).is_none()).collect();
    if !tutte.iter().any(|t| tinta::risorsa(t.gx).is_some()) {
        return vec![]; // sta ancora caricando
    }
    let mut nomi: Vec<&str> = vec![];
    for t in &tutte {
        // quelle note si elencano anche se arrivano tardi
        if !nomi.contains(&t.nome.as_str()) && (zone::di(&t.nome).is_some() || tinta::risorsa(t.gx).is_some()) {
            nomi.push(&t.nome);
        }
    }
    if giustiziere(nomi.iter().copied()) {
        nomi.extend(BESTIA);
    }
    let capelli: Vec<&str> = capelli::trova(m).into_iter().map(|x| x.chiave).collect();
    voci(&nomi, &capelli)
}
#[cfg(test)]
pub fn da_nomi(nomi: &[&str]) -> Vec<Parte> {
    voci(nomi, &["@capelli"])
}
fn voci(nomi: &[&str], capelli: &[&str]) -> Vec<Parte> {
    // nome, gruppo, di che e' fatta, chiavi: la stessa cosa su due texture e' una voce sola
    type Voce = (String, char, &'static str, Vec<String>, Vec<(&'static str, Vec<String>)>);
    let mut v: Vec<Voce> = vec![];
    let mut metti = |e: &str, g: char, f: &'static str, k: String, d: &[Option<zone::Dettaglio>]| {
        let i = v.iter().position(|x| g != 'W' && x.0 == e && x.1 == g && x.2 == f).unwrap_or_else(|| {
            v.push((e.into(), g, f, vec![], vec![]));
            v.len() - 1
        });
        for (j, c) in d.iter().enumerate().filter_map(|(j, d)| Some((j, d.filter(|d| !d.ombra)?.colore))) {
            let (nome, k) = (zone::nome_colore(c), format!("{k}~{}", j + 1));
            match v[i].4.iter_mut().find(|x| x.0 == nome) {
                Some(x) => x.1.push(k),
                None => v[i].4.push((nome, vec![k])),
            }
        }
        v[i].3.push(k);
    };
    // dove il materiale non si sa si va col gruppo: i guanti di ferro e quelli di cuoio non diventano "Guanti 1" e "Guanti 2"
    let materia = |z: &zone::Zona| match (z.fatta, z.gruppo) {
        ("", 'V') if z.nome != "Pelliccia" => "di stoffa",
        ("", 'C') => "di cuoio",
        ("", 'M') => "di metallo",
        (f, _) => f,
    };
    for n in nomi {
        match zone::di(n) {
            Some(t) => {
                for (i, z) in t.zone.iter().enumerate() {
                    metti(z.nome, z.gruppo, materia(z), chiave_zona(n, t, i), &z.dettagli);
                }
            }
            None => {
                let e = etichetta(n);
                metti(&e, gruppo_di(&e, n), "", n.to_string(), &[]);
            }
        }
    }
    for (k, e, g) in capelli::CHIAVI {
        if capelli.contains(&k) {
            metti(e, g, "", k.into(), &[]);
        }
    }
    if crate::effetti::rediviva(nomi.iter().copied()) {
        for (k, e) in crate::effetti::CHIAVI {
            metti(e, 'B', "", k.into(), &[]);
        }
    }
    // nomi ripetuti: prima si dice di che e' fatto, poi un numero
    let doppi = |v: &[Voce]| -> Vec<bool> { v.iter().map(|p| v.iter().filter(|q| q.0 == p.0).count() > 1).collect() };
    for (i, d) in doppi(&v).into_iter().enumerate() {
        if d && !v[i].2.is_empty() {
            v[i].0 = format!("{} {}", v[i].0, v[i].2);
        }
    }
    let (nomi, d) = (v.iter().map(|p| p.0.clone()).collect::<Vec<_>>(), doppi(&v));
    for i in (0..v.len()).filter(|i| d[*i]) {
        v[i].0 = format!("{} {}", nomi[i], nomi[..=i].iter().filter(|x| **x == nomi[i]).count());
    }
    let foglie: Vec<Parte> = v.into_iter().map(|p| Parte { etichetta: p.0, gruppo: p.1, membri: p.3, apre: None, padre: None, dettagli: p.4 }).collect();
    con_gruppi("Tutta la skin", &GRUPPI, foglie)
}
/// Mette davanti la voce che vale per tutto e quella di ogni gruppo.
pub fn con_gruppi(tutto: &str, gruppi: &[(char, &str)], foglie: Vec<Parte>) -> Vec<Parte> {
    let mut r = vec![Parte { etichetta: tutto.into(), membri: foglie.iter().flat_map(|p| p.membri.clone()).filter(|k| !a_parte(k)).collect(), gruppo: 'T', ..Parte::nuova(tutto, "") }];
    for (g, e) in gruppi {
        let sue: Vec<&Parte> = foglie.iter().filter(|p| p.gruppo == *g).collect();
        if !sue.is_empty() {
            let membri = sue.iter().flat_map(|p| p.membri.clone()).filter(|k| *g == 'S' || !a_parte(k)).collect();
            r.push(Parte { etichetta: e.to_string(), membri, gruppo: *g, apre: Some(*g), ..Parte::nuova(e, "") });
        }
        for p in sue {
            let padre = r.len();
            r.push(p.clone());
            for (c, k) in &p.dettagli {
                r.push(Parte { etichetta: format!("Dettagli {c}"), membri: k.clone(), gruppo: 'd', padre: Some(padre), ..Parte::nuova("", "") });
            }
        }
    }
    r
}
pub fn firma_nomi<'a>(v: impl Iterator<Item = &'a str>) -> String {
    let mut n: Vec<&str> = v.filter(|n| n.to_lowercase().ends_with("_a") && !n.to_lowercase().starts_with("wp_") && !n.to_lowercase().starts_with("aat")).collect();
    n.sort();
    n.dedup();
    n.join("|")
}
/// Riconosce la skin da tutti i nomi delle sue texture, anche non caricate: cosi' non cambia mentre il gioco carica.
/// I colori salvati quando contavano solo le caricate si ritrovano per somiglianza, una volta.
pub fn chiave(m: usize) -> String {
    let k = firma_nomi(texture(m).iter().map(|x| x.nome.as_str()));
    static VISTE: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    if !k.is_empty() && !SCELTE.lock().unwrap().is_empty() && VISTE.lock().unwrap().insert(k.clone()) {
        let mut s = SCELTE.lock().unwrap();
        let vecchie: BTreeSet<String> = s.keys().map(|x| x.0.clone()).chain(preset::skin()).collect();
        if let Some(v) = (!vecchie.contains(&k)).then(|| somigliante(&k, &vecchie)).flatten() {
            let copie: Vec<_> = s.iter().filter(|x| x.0 .0 == v).map(|x| ((k.clone(), x.0 .1.clone()), *x.1)).collect();
            s.extend(copie);
            drop(s);
            preset::copia(&v, &k);
            DA_SALVARE.store(true, SeqCst);
            scrivi(&format!("[colori] ritrovati quelli salvati per {k}"));
        }
    }
    k
}
fn somigliante(k: &str, vecchie: &BTreeSet<String>) -> Option<String> {
    let nomi: BTreeSet<&str> = k.split('|').collect();
    let mut v: Vec<(usize, &String)> = vecchie.iter().filter(|x| x.split('|').all(|n| nomi.contains(n))).map(|x| (x.split('|').count(), x)).filter(|x| x.0 * 2 >= nomi.len()).collect();
    v.sort();
    v.pop().map(|x| x.1.clone())
}

/// (skin, texture) -> colore scelto; se manca, la texture resta originale.
static SCELTE: Mutex<BTreeMap<(String, String), Rgb>> = Mutex::new(BTreeMap::new());
/// Colore di ogni zona di una texture; vuoto = originale.
pub type Tinte = Vec<Option<Rgb>>;
/// Una texture appena comparsa puo' non essere ancora arrivata sulla scheda video: copiarla subito darebbe un originale rovinato.
const ATTESA: Duration = Duration::from_millis(150);
/// Una texture del gioco, come si e' vista l'ultima volta.
struct Vista {
    da: Instant,
    /// Chi l'ha vista (lo specchio o il mondo) e in quale suo giro.
    giro: (usize, u64),
    gx: usize,
    nome: String,
}
/// Cosa si sa delle texture del gioco e cosa resta da fare, per indirizzo della risorsa.
struct Registro {
    /// Giri fatti dallo specchio e dal mondo.
    giri: [u64; 2],
    viste: BTreeMap<usize, Vista>,
    /// Colori che hanno adesso; chi manca e' originale.
    messi: BTreeMap<usize, Tinte>,
    /// Lavori per la scheda video: per ogni texture conta solo l'ultimo.
    coda: BTreeMap<usize, (usize, Lavoro)>,
    in_corso: Option<(usize, Tinte)>,
}
static REGISTRO: (Mutex<Registro>, Condvar) = (Mutex::new(Registro::nuovo()), Condvar::new());
impl Registro {
    const fn nuovo() -> Self {
        Registro { giri: [0; 2], viste: BTreeMap::new(), messi: BTreeMap::new(), coda: BTreeMap::new(), in_corso: None }
    }
    /// Si vede questa texture e la si vuole di questi colori: se non li ha gia' mette in coda il lavoro.
    /// `tenuta`: ne abbiamo la copia originale, quindi il suo indirizzo non puo' essere passato a un'altra.
    fn vuole(&mut self, chi: usize, gx: usize, r: usize, nome: &str, c: Tinte, ora: Instant, tenuta: bool) -> bool {
        let giro = (chi, self.giri[chi]);
        if !tenuta && !self.viste.get(&r).is_some_and(|v| v.gx == gx && v.nome == nome && v.giro.0 == chi && v.giro.1 + 1 >= giro.1) {
            // se qui ce n'era una e' stata buttata: questa e' un'altra e deve ancora finire di arrivare
            self.dimentica_una(r);
        }
        let v = self.viste.entry(r).or_insert_with(|| Vista { da: ora, giro, gx, nome: nome.into() });
        v.giro = giro;
        let adesso = match (self.coda.get(&r), &self.in_corso) {
            (Some(x), _) => x.1.colori(),
            (_, Some(x)) if x.0 == r => &x.1,
            _ => self.messi.get(&r).map_or(&[][..], |x| x),
        };
        if adesso == c || ora - v.da < ATTESA {
            return false;
        }
        self.coda.insert(r, (gx, if c.is_empty() { Lavoro::Originale } else { Lavoro::Skin(nome.into(), c) }));
        true
    }
    fn prossimo(&mut self) -> Option<(usize, (usize, Lavoro))> {
        let x = self.coda.pop_first()?;
        self.in_corso = Some((x.0, x.1 .1.colori().to_vec()));
        Some(x)
    }
    /// Com'e' andato il lavoro. Se non e' riuscito non si segna niente: rivedendo la texture si riprova.
    fn finito(&mut self, r: usize, l: &Lavoro, esito: &Result<(), String>, ora: Instant) {
        self.in_corso = None;
        if esito.as_ref().is_err_and(|x| !x.contains("non gestit")) {
            if let Some(v) = self.viste.get_mut(&r) {
                v.da = ora;
            }
        } else if l.colori().is_empty() {
            self.messi.remove(&r);
        } else {
            self.messi.insert(r, l.colori().to_vec());
        }
    }
    fn dimentica_una(&mut self, r: usize) {
        self.viste.remove(&r);
        self.messi.remove(&r);
        self.coda.remove(&r);
    }
    /// `via`: texture che il gioco ha buttato e di cui abbiamo appena lasciato la copia.
    fn dimentica(&mut self, via: &[usize]) {
        via.iter().for_each(|r| self.dimentica_una(*r));
        let giri = self.giri;
        self.viste.retain(|_, v| v.giro.1 == giri[v.giro.0]);
    }
}

#[cfg_attr(test, derive(Clone))]
pub enum Lavoro {
    Originale,
    /// Nome della texture e colore di ogni zona.
    Skin(String, Tinte),
    /// Solo le tinte blu, tranne che nelle zone indicate; poi i colori dei due compagni e il proprio, e dove stanno.
    Interfaccia(Option<Rgb>, tinta::Ferme, [Option<Rgb>; 3], tinta::Zone),
}
impl Lavoro {
    fn colori(&self) -> &[Option<Rgb>] {
        if let Lavoro::Skin(_, c) = self { c } else { &[] }
    }
}
pub fn in_coda(gx: usize, r: usize, l: Lavoro) {
    REGISTRO.0.lock().unwrap().coda.insert(r, (gx, l));
    REGISTRO.1.notify_one();
}

/// Quanto dev'essere lucida ogni zona di una texture dei rilievi: un grigio, 128 = com'era.
fn lucidita_zone(di_colore: &str, colore: impl Fn(&str) -> Option<Rgb>) -> Tinte {
    let di = |k: &str| colore(&chiave_lucida(k)?);
    let tutta = colore(&format!("={}", di_colore.to_lowercase()));
    let v: Tinte = match zone::di(di_colore) {
        Some(t) => (0..t.zone.len())
            .map(|i| {
                // sulla bestia le sfumature del pelo seguono il pelo
                let pelo = || di(&format!("{di_colore}#Pelliccia della bestia")).filter(|_| SFUMATE.iter().any(|x| x.0 == t.zone[i].nome));
                di(&chiave_zona(di_colore, t, i)).or_else(pelo).or(tutta)
            })
            .collect(),
        None => vec![tutta],
    };
    if v.iter().all(|x| x.is_none()) { vec![] } else { v }
}
/// Colori di una texture, per ogni zona il pezzo e poi i suoi dettagli. Il colore di tutta la texture vale solo per i pezzi.
/// Per quelle dei rilievi, quanto e' lucida ogni zona.
pub fn tinte(nome: &str, colore: impl Fn(&str) -> Option<Rgb>) -> Tinte {
    if let Some(a) = di_colore(nome) {
        return lucidita_zone(&a, colore);
    }
    let tutta = colore(nome);
    let v: Tinte = match zone::di(nome) {
        Some(t) => (0..t.zone.len())
            .flat_map(|i| {
                let k = chiave_zona(nome, t, i);
                let tutta = tutta.filter(|_| t.sangue() != Some(i));
                // i colori salvati per le ombre non contano piu': seguono il pezzo
                std::array::from_fn::<_, { zone::PER_ZONA }, _>(|j| match j {
                    0 => colore(&k).or(tutta),
                    _ => t.zone[i].dettagli[j - 1].filter(|d| !d.ombra).and_then(|_| colore(&format!("{k}~{j}"))),
                })
            })
            .collect(),
        None => vec![tutta],
    };
    if v.iter().all(|x| x.is_none()) { vec![] } else { v }
}
/// Il colore scelto per la prima zona con questo nome.
pub fn di_zona(texture: &str, zona: &str, colore: impl Fn(&str) -> Option<Rgb>) -> Option<Rgb> {
    let i = zone::di(texture)?.zone.iter().position(|z| z.nome == zona)?;
    tinte(texture, colore).get(i * zone::PER_ZONA).copied().flatten()
}
/// Se tutte le zone di una texture hanno lo stesso colore basta una riga sola: la capiscono anche le versioni vecchie della mod.
pub fn compatta(c: BTreeMap<String, Rgb>) -> BTreeMap<String, Rgb> {
    let mut r = c.clone();
    for nome in c.keys().filter(|k| !k.contains('~')).filter_map(|k| k.split_once('#')).map(|x| x.0).collect::<BTreeSet<_>>() {
        let fuori = |i: usize| zone::di(nome).is_some_and(|t| t.zone.len() > 1 && a_parte(&chiave_zona(nome, t, i)));
        let t: Tinte = tinte(nome, |k| c.get(k).copied()).into_iter().step_by(zone::PER_ZONA).enumerate().filter(|x| !fuori(x.0)).map(|x| x.1).collect();
        if let Some(Some(x)) = t.first().filter(|a| t.iter().all(|b| b == *a)) {
            r.retain(|k, _| k.contains('~') || k.split_once('#').is_none_or(|k| k.0 != nome) || a_parte(k));
            r.insert(nome.into(), *x);
        }
    }
    r
}
fn di_membro(s: &Scelte, skin: &str, nome: &str) -> Option<Rgb> {
    let cerca = |n: &str| s.get(&(skin.to_string(), n.to_string())).copied();
    cerca(nome).or_else(|| cerca(nome.split_once('#').filter(|_| !nome.contains('~') && !a_parte(nome))?.0))
}
/// Quanto una voce e' piu' lucida (fino a 1) o piu' opaca (fino a -1) di com'era; None se i suoi pezzi sono diversi fra loro.
/// Il secondo valore dice se la si puo' cambiare.
pub fn lucidita(skin: &str, p: &Parte) -> (Option<f32>, bool) {
    let s = SCELTE.lock().unwrap();
    let v: Vec<u8> = p.membri.iter().filter_map(|m| chiave_lucida(m)).map(|k| s.get(&(skin.to_string(), k)).map_or(128, |c| c[0])).collect();
    let primo = v.first().copied().unwrap_or(128);
    (v.iter().all(|x| *x == primo).then_some((primo as f32 - 128.0) / 127.0), !v.is_empty())
}
pub fn scegli_lucidita(skin: &str, p: &Parte, quanto: f32) {
    let v = (128.0 + quanto.clamp(-1.0, 1.0) * 127.0).round() as u8;
    for k in p.membri.iter().filter_map(|m| chiave_lucida(m)) {
        scegli(skin, &k, (v != 128).then_some([v; 3]));
    }
}
/// Colore di una voce; un gruppo ne ha uno solo se tutti i suoi pezzi sono uguali.
pub fn scelta(skin: &str, p: &Parte) -> Option<Rgb> {
    let s = SCELTE.lock().unwrap();
    let primo = di_membro(&s, skin, p.membri.first()?);
    primo.filter(|_| p.membri.iter().all(|m| di_membro(&s, skin, m) == primo))
}
/// Un nome solo, cosi' com'e'.
pub fn scegli(skin: &str, nome: &str, c: Option<Rgb>) {
    let (mut s, k) = (SCELTE.lock().unwrap(), (skin.to_string(), nome.to_string()));
    match c {
        Some(c) => s.insert(k, c),
        None => s.remove(&k),
    };
    DA_SALVARE.store(true, SeqCst);
}
/// Tutti i pezzi della voce; None = originale.
pub fn scegli_parte(skin: &str, p: &Parte, c: Option<Rgb>) {
    for nome in &p.membri {
        if let Some((texture, _)) = nome.split_once('#').filter(|_| !nome.contains('~') && !a_parte(nome)) {
            // la texture aveva un colore unico: passa alle singole zone, poi se ne cambia una
            let unico = SCELTE.lock().unwrap().remove(&(skin.to_string(), texture.to_string()));
            if let (Some(u), Some(t)) = (unico, zone::di(texture)) {
                for k in (0..t.zone.len()).map(|i| chiave_zona(texture, t, i)).filter(|k| !a_parte(k)) {
                    SCELTE.lock().unwrap().entry((skin.to_string(), k)).or_insert(u);
                }
            }
        }
        scegli(skin, nome, c);
        // un gruppo che torna originale porta con se' anche i dettagli e le sfumature
        if c.is_none() && p.membri.len() > 1 {
            (1..zone::PER_ZONA).for_each(|j| scegli(skin, &format!("{nome}~{j}"), None));
            if let Some((texture, _)) = nome.split_once('#').filter(|_| p.gruppo == 'Z') {
                SFUMATE.iter().for_each(|x| scegli(skin, &format!("{texture}#{}", x.0), None));
            }
        }
    }
}
/// Mette esattamente questi colori al posto di quelli che c'erano.
pub fn sostituisci(skin: &str, c: &BTreeMap<String, Rgb>) {
    let mut s = SCELTE.lock().unwrap();
    s.retain(|k, _| k.0 != skin);
    s.extend(c.iter().map(|(n, c)| ((skin.to_string(), n.clone()), *c)));
    DA_SALVARE.store(true, SeqCst);
}
/// Colori in uso, dal piu' usato.
pub fn usati(skin: &str) -> Vec<Rgb> {
    let mut v: Vec<(usize, Rgb)> = vec![];
    for (n, c) in di(skin) {
        if n.starts_with('=') {
            continue;
        }
        match v.iter_mut().find(|x| x.1 == c) {
            Some(x) => x.0 += 1,
            None => v.push((1, c)),
        }
    }
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    v.into_iter().map(|x| x.1).collect()
}
/// Una palette pronta. Pelle e capelli restano quelli veri, o quelli scelti.
pub struct Pronta {
    pub nome: &'static str,
    pub famiglia: usize,
    /// Vestiti, mantello, cuoio, armatura e armi, accessori.
    pub colori: [Rgb; 5],
}
/// Famiglie e palette di dati/palette.txt, sedici per famiglia: le stesse caselle che crea_gfx.py disegna nella finestra.
pub fn pronte() -> &'static (Vec<&'static str>, Vec<Pronta>) {
    static P: std::sync::OnceLock<(Vec<&'static str>, Vec<Pronta>)> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let (mut famiglie, mut v) = (vec![], vec![]);
        for r in include_str!("../dati/palette.txt").lines() {
            if let Some(f) = r.strip_prefix("# ") {
                famiglie.push(f);
                continue;
            }
            let mut x = r.split('|');
            let (Some(nome), Some(famiglia)) = (x.next(), famiglie.len().checked_sub(1)) else { continue };
            if let Ok(colori) = x.filter_map(da_hex).collect::<Vec<_>>().try_into() {
                v.push(Pronta { nome, famiglia, colori });
            }
        }
        (famiglie, v)
    })
}
/// Colori rapidi della pelle: sedici reali e sedici di fantasia.
pub const PELLI: [(&str, Rgb); 32] = [
    ("Porcellana", [0xf6, 0xe1, 0xd6]),
    ("Avorio", [0xf1, 0xd3, 0xbf]),
    ("Rosata", [0xed, 0xbf, 0xae]),
    ("Chiara", [0xe8, 0xb9, 0x9a]),
    ("Pesca", [0xe2, 0xa9, 0x88]),
    ("Sabbia", [0xd8, 0xa5, 0x7c]),
    ("Dorata", [0xcf, 0x9a, 0x66]),
    ("Oliva", [0xbb, 0x8f, 0x62]),
    ("Abbronzata", [0xb5, 0x7a, 0x4e]),
    ("Miele", [0xa8, 0x6e, 0x42]),
    ("Ambra", [0x95, 0x60, 0x3a]),
    ("Castana", [0x80, 0x50, 0x2f]),
    ("Bronzo", [0x6e, 0x43, 0x28]),
    ("Cacao", [0x58, 0x34, 0x21]),
    ("Ebano", [0x42, 0x26, 0x19]),
    ("Notte", [0x2e, 0x1b, 0x14]),
    ("Vampiro", [0xd9, 0xd6, 0xdc]),
    ("Cadavere", [0xa9, 0xb5, 0x9c]),
    ("Spettro", [0xbf, 0xe6, 0xee]),
    ("Ghiaccio", [0x8f, 0xc4, 0xe8]),
    ("Mare", [0x3f, 0x8f, 0xb0]),
    ("Abisso", [0x27, 0x40, 0x6e]),
    ("Elfo oscuro", [0x5a, 0x4a, 0x78]),
    ("Lavanda", [0xb7, 0x9b, 0xe0]),
    ("Orco", [0x6f, 0x8f, 0x45]),
    ("Drago", [0x2f, 0x6b, 0x4a]),
    ("Goblin", [0xa8, 0xc0, 0x4a]),
    ("Demone", [0xa8, 0x26, 0x1f]),
    ("Brace", [0xd9, 0x60, 0x2a]),
    ("Oro", [0xe0, 0xb0, 0x40]),
    ("Argento", [0xb8, 0xbe, 0xc8]),
    ("Ossidiana", [0x1a, 0x1a, 0x22]),
];
/// Colori rapidi dei capelli: sedici reali e sedici di fantasia.
pub const CHIOME: [(&str, Rgb); 32] = [
    ("Platino", [0xef, 0xe6, 0xd2]),
    ("Biondo chiaro", [0xe3, 0xc9, 0x8f]),
    ("Biondo", [0xcf, 0xa4, 0x5a]),
    ("Biondo scuro", [0xa3, 0x7a, 0x42]),
    ("Miele", [0xb8, 0x7a, 0x34]),
    ("Ramato", [0xb5, 0x56, 0x2a]),
    ("Rosso", [0x8f, 0x2f, 0x1a]),
    ("Mogano", [0x5e, 0x24, 0x18]),
    ("Castano chiaro", [0x83, 0x58, 0x3a]),
    ("Castano", [0x5a, 0x3a, 0x26]),
    ("Castano scuro", [0x3a, 0x25, 0x19]),
    ("Corvino", [0x15, 0x13, 0x0f]),
    ("Nero blu", [0x14, 0x1a, 0x2b]),
    ("Grigio", [0x8a, 0x8a, 0x8c]),
    ("Argento", [0xc0, 0xc4, 0xca]),
    ("Bianco", [0xf5, 0xf5, 0xf5]),
    ("Rosa", [0xff, 0x8f, 0xc0]),
    ("Fucsia", [0xe0, 0x21, 0x8a]),
    ("Cremisi", [0xc0, 0x10, 0x2a]),
    ("Fuoco", [0xff, 0x5a, 0x1a]),
    ("Arancio", [0xff, 0x9a, 0x2a]),
    ("Giallo", [0xff, 0xe0, 0x3a]),
    ("Lime", [0xa8, 0xf0, 0x3a]),
    ("Smeraldo", [0x12, 0xa8, 0x60]),
    ("Menta", [0x8f, 0xf0, 0xc8]),
    ("Turchese", [0x1c, 0xc8, 0xc8]),
    ("Azzurro", [0x6a, 0xc4, 0xff]),
    ("Blu elettrico", [0x20, 0x50, 0xff]),
    ("Notte", [0x1f, 0x2a, 0x7a]),
    ("Viola", [0x7a, 0x2f, 0xd0]),
    ("Lilla", [0xc8, 0xa0, 0xff]),
    ("Lavanda grigia", [0x9a, 0x90, 0xb8]),
];
/// Colora in un colpo tutta la pelle o tutti i capelli; gli occhi e i dettagli restano i loro.
pub fn usa_rapido(skin: &str, v: &[Parte], gruppo: char, c: Rgb) {
    for x in v.iter().filter(|x| x.gruppo == gruppo && x.apre.is_none() && x.etichetta != "Occhi" && x.etichetta != "Dettagli del volto") {
        scegli_parte(skin, x, Some(c));
    }
}
/// Quello che si porta sopra il vestito: nelle palette prende il secondo colore. Se la skin non ne ha lo prendono quelle dopo.
const SOPRA: [&[&str]; 3] = [
    &[
        "Mantello", "Orlo del mantello", "Fodera del mantello", "Mantellina", "Cappotto", "Cappuccio", "Scialle", "Sciarpa", "Velo", "Sopravveste", "Sopragonna",
        "Fascia", "Sottoveste", "Cuffia", "Frange",
    ],
    &["Scaglie", "Ali", "Piumaggio"],
    &["Copricapo"],
];
pub fn usa_pronto(skin: &str, v: &[Parte], i: usize) {
    let [vestiti, mantello, cuoio, armi, accessori] = pronte().1[i].colori;
    // chi ha colorato tutta la skin ha colorato anche pelle e capelli: con una palette tornano i loro. Scelti da soli restano
    let sciolte = |g: &'static str| v.iter().filter(move |x| g.contains(x.gruppo) && x.apre.is_none());
    let altri: Vec<Option<Rgb>> = sciolte("VMCAW").map(|x| scelta(skin, x)).collect();
    for x in sciolte("PH") {
        let c = scelta(skin, x);
        if c.is_some() && altri.iter().filter(|y| **y == c).count() * 2 >= altri.len() {
            scegli_parte(skin, x, None);
        }
    }
    let nome = |x: &Parte| x.membri.first().and_then(|m| zona_di(m)).map_or(x.etichetta.clone(), |z| z.nome.into());
    let fatta = |x: &Parte| x.membri.first().and_then(|m| zona_di(m)).map_or("", |z| z.fatta);
    let sopra = SOPRA.iter().find(|s| v.iter().any(|x| "VCM".contains(x.gruppo) && x.apre.is_none() && s.contains(&nome(x).as_str())));
    let tinta = |x: &Parte| match (x.gruppo, nome(x).as_str()) {
        ('V' | 'C' | 'M', n) if sopra.is_some_and(|s| s.contains(&n)) => Some(mantello),
        // ricami e ornamenti cuciti sul vestito sono l'accento, le pellicce stanno col mantello
        ('V', "Decorazioni" | "Ricami") => Some(accessori),
        ('V', n) if n == "Pelliccia" || fatta(x) == "di pelliccia" => Some(mantello),
        ('V', _) => Some(vestiti),
        ('C', _) => Some(cuoio),
        ('A', "Ossa") => Some(armi),
        ('W', "Frecce") => Some(accessori),
        // la faretra e' di cuoio come le cinghie, non di ferro come l'arco
        ('W', _) if fatta(x) == "di cuoio" => Some(cuoio),
        ('M' | 'W', _) => Some(armi),
        ('A', _) => Some(accessori),
        ('R', _) => Some(accesa(accessori)),
        _ => None,
    };
    // pelle e capelli restano quelli veri o quelli scelti; bestia, fiamme, spiriti e sangue pure
    for x in v.iter().filter(|x| !"TBZPHS".contains(x.gruppo) && x.padre.is_none_or(|i| !"BZPHS".contains(v[i].gruppo)) && x.apre.is_none()) {
        if x.gruppo != 'd' {
            scegli_parte(skin, x, tinta(x));
            continue;
        }
        // I dettagli restano piu' chiari o piu' scuri come nell'originale, ma nella tinta del loro pezzo: niente macchie.
        // Ricami, orli e bordi molto piu' chiari della stoffa sono invece l'accento della palette.
        let c = x.padre.and_then(|i| tinta(&v[i]));
        let stoffa = x.padre.is_some_and(|i| v[i].gruppo == 'V');
        for m in &x.membri {
            let ricamo = stoffa && rapporto(m) > 2.0 && dettaglio(m).is_some_and(|(_, d)| luce(d.colore) > 70.0);
            // quelli che gia' seguono il pezzo lo fanno meglio da soli
            let c = c.filter(|_| dettaglio(m).is_none_or(|(_, d)| d.segue.is_none())).map(|c| if ricamo { accessori } else { sfuma(c, rapporto(m)) });
            scegli_parte(skin, &Parte { membri: vec![m.clone()], ..Parte::nuova(&x.etichetta, m) }, c);
        }
    }
}
/// La zona di una chiave (tex, tex#Zona, tex#Zona~1); una texture intera divisa in piu' zone non ne ha una sola.
fn zona_di(chiave: &str) -> Option<&'static zone::Zona> {
    let k = chiave.split('~').next()?;
    let nome = k.split('#').next()?;
    let t = zone::di(nome)?;
    t.zone.get((0..t.zone.len()).find(|i| chiave_zona(nome, t, *i) == k)?)
}
/// Il dettaglio di una chiave (tex#Zona~1) e la zona a cui appartiene.
fn dettaglio(chiave: &str) -> Option<(&'static zone::Zona, zone::Dettaglio)> {
    let (z, n) = (zona_di(chiave)?, chiave.rsplit_once('~')?.1);
    Some((z, (*z.dettagli.get(n.parse::<usize>().ok()?.checked_sub(1)?)?)?))
}
/// Il colore che una voce ha nel gioco; le categorie e le texture intere non ne hanno uno solo.
pub fn originale(p: &Parte) -> Option<Rgb> {
    let k = p.membri.first().filter(|_| p.apre.is_none() && p.gruppo != 'T')?;
    if k.contains('~') {
        return Some(dettaglio(k)?.1.colore);
    }
    zona_di(k)?.medio
}
fn luce(c: Rgb) -> f32 {
    (c[0] as f32 * 0.299 + c[1] as f32 * 0.587 + c[2] as f32 * 0.114).max(12.0)
}
/// Quanto un dettaglio e' piu' chiaro del suo pezzo.
fn rapporto(chiave: &str) -> f32 {
    dettaglio(chiave).and_then(|(z, d)| Some(luce(d.colore) / luce(z.medio?))).unwrap_or(1.0)
}
fn sfuma(c: Rgb, r: f32) -> Rgb {
    let r = r.powf(0.7).clamp(0.45, 1.6).min(255.0 / c.iter().copied().max().unwrap_or(1).max(1) as f32);
    c.map(|x| (x as f32 * r).round() as u8)
}
static DA_SALVARE: AtomicBool = AtomicBool::new(false);
type Scelte = BTreeMap<(String, String), Rgb>;
/// Una riga per parte: skin, texture e colore separati da tabulazioni.
fn in_testo(s: &Scelte) -> String {
    s.iter().map(|((a, b), c)| format!("{a}\t{b}\t{}\n", hex(*c))).collect()
}
fn da_testo(t: &str) -> Scelte {
    t.lines()
        .filter_map(|r| {
            let mut x = r.split('\t');
            Some(((x.next()?.into(), x.next()?.into()), da_hex(x.next()?)?))
        })
        .filter(|x: &((String, String), Rgb)| !comune(&x.0 .1))
        .collect()
}
/// Tiene allineati i colori e skin_colori.txt: salva quelli cambiati nel menu, rilegge il file se cambia da fuori.
pub fn ricorda(p: PathBuf) {
    let data = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    std::thread::spawn(move || {
        let mut vista = None;
        let (mut giro, mut volte) = (0, 0u32);
        loop {
            let ora = crate::GIRO.load(SeqCst);
            let finto = std::fs::read_to_string(p.with_file_name("skin_prova_amico.txt")).ok();
            crate::amici::passo(ora != giro, finto.as_deref());
            crate::ui::passo();
            volte += 1;
            if volte % 20 == 0 {
                pulisci();
            }
            giro = ora;
            if DA_SALVARE.swap(false, SeqCst) {
                let t = in_testo(&SCELTE.lock().unwrap());
                if let Err(x) = std::fs::write(&p, t) {
                    scrivi(&format!("[colori] non salvati: {x}"));
                }
                vista = data(&p);
            } else if data(&p) != vista {
                vista = data(&p);
                if let Ok(t) = std::fs::read_to_string(&p) {
                    let s = da_testo(&t);
                    scrivi(&format!("[colori] letti {}", s.len()));
                    *SCELTE.lock().unwrap() = s;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}
/// Porta il modello mostrato ai colori scelti; se il gioco ha ricaricato qualcosa, lo rifa'.
/// `capelli`: anche la tinta dei capelli, piu' lenta da cercare.
pub fn applica_modello(m: usize, capelli: bool) {
    let c = di(&chiave(m));
    let v: Vec<_> = texture(m).into_iter().map(|t| (tinte(&t.nome, |k| c.get(k).copied()), t.nome, t.gx)).collect();
    porta(SPECCHIO, v);
    if capelli {
        capelli::porta(m, |k| c.get(k).copied(), &mut Default::default());
    }
}
/// Chi guarda le texture: lo specchio e, quando e' chiuso, il mondo.
pub const SPECCHIO: usize = 0;
pub const MONDO: usize = 1;
/// Un giro su tutte le texture che si vedono: mette in coda quelle i cui colori sono cambiati e dice quante sono.
pub fn porta(chi: usize, v: Vec<(Tinte, String, usize)>) -> usize {
    let (mut n, ora) = (0, Instant::now());
    let mut reg = REGISTRO.0.lock().unwrap();
    reg.giri[chi] += 1;
    for (c, nome, gx) in v {
        let Some(r) = tinta::risorsa(gx) else { continue };
        n += reg.vuole(chi, gx, r, &nome, c, ora, tinta::tenuta(r)) as usize;
    }
    drop(reg);
    if n > 0 {
        REGISTRO.1.notify_one();
    }
    n
}
/// Dimentica le texture che il gioco ha gia' buttato: ne liberiamo anche la nostra copia.
fn pulisci() {
    let via = tinta::libera();
    crate::ui::dimentica(&via);
    REGISTRO.0.lock().unwrap().dimentica(&via);
    if !via.is_empty() {
        scrivi(&format!("[tinta] liberate {} texture non piu' usate", via.len()));
    }
}
/// Colori scelti per una skin.
pub fn di(skin: &str) -> BTreeMap<String, Rgb> {
    SCELTE.lock().unwrap().iter().filter(|x| x.0 .0 == skin).map(|((_, n), c)| (n.clone(), *c)).collect()
}
pub fn avvia() {
    std::thread::spawn(|| loop {
        let (r, (gx, l)) = {
            let mut q = REGISTRO.0.lock().unwrap();
            loop {
                if let Some(x) = q.prossimo() {
                    break x;
                }
                q = REGISTRO.1.wait(q).unwrap();
            }
        };
        let esito = esegui(tinta::risorsa(gx), r, || tinta::ricolora(r, &l));
        REGISTRO.0.lock().unwrap().finito(r, &l, &esito, Instant::now());
        let Err(x) = esito else { continue };
        static DETTI: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
        let nome = if let Lavoro::Skin(n, _) = &l { n.as_str() } else { "" };
        if x != CAMBIATA && DETTI.lock().unwrap().insert(format!("{nome} {x}")) {
            scrivi(&format!("[tinta] {gx:#x} {nome}: {x}"));
        }
        if !x.contains("non gestit") {
            crate::ui::riprova(r, matches!(l, Lavoro::Originale));
        }
    });
}
const CAMBIATA: &str = "cambiata mentre aspettava";
/// Mentre il lavoro aspettava, il gioco puo' aver messo un'altra texture al suo posto: quei colori non sono i suoi.
fn esegui(adesso: Option<usize>, r: usize, fai: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    if adesso == Some(r) { fai() } else { Err(CAMBIATA.into()) }
}

#[cfg(test)]
mod prove {
    use super::*;
    /// Le voci di ogni skin: SKIN = file con una skin per riga (nome, tab, texture separate da |). Per controllare i nomi a occhio.
    #[test]
    fn elenco_voci() {
        let Ok(f) = std::env::var("SKIN") else { return };
        for r in std::fs::read_to_string(f).unwrap().lines() {
            let (skin, t) = r.split_once('\t').unwrap();
            let v = voci(&t.split('|').collect::<Vec<_>>(), &[]);
            let nomi: Vec<String> = v.iter().filter(|x| x.apre.is_none() && !"Td".contains(x.gruppo)).map(|x| format!("{}:{}", x.gruppo, x.etichetta)).collect();
            println!("{skin}\t{}", nomi.join(", "));
        }
    }
    #[test]
    fn bestia_segue_la_skin() {
        let skin = "BD_M_5170[Body]_a";
        assert!(giustiziere([skin].into_iter()) && !giustiziere(["BD_M_5150_a", "WP_A_5070_a", "x", "BD_M_1670_a"].into_iter()));
        let mut c = BTreeMap::new();
        assert!(BESTIA.iter().all(|n| tinte_bestia(n, &c).is_empty() && zone::di(n).is_some()));
        // una palette intera: ogni zona prende il colore del suo gruppo, la bocca resta com'e'
        let parti = voci(&[skin, "BD_M_5170[Other]_a", "WP_A_5070_a"], &["@capelli"]);
        usa_pronto("prova bestia", &parti, 0);
        c.extend(di("prova bestia"));
        c.insert("@capelli".into(), [9, 9, 9]);
        let [vestiti, _, cuoio, armi, _] = pronte().1[0].colori;
        let t = tinte_bestia("c0010_a", &c);
        let di_nome = |t: &Tinte, z: &str| t[zone::di("c0010_a").unwrap().zone.iter().position(|x| x.nome == z).unwrap() * zone::PER_ZONA];
        assert_eq!(["Pelliccia della bestia", "Zampe e coda", "Maschera della bestia", "Bocca"].map(|z| di_nome(&t, z)), [Some(vestiti), Some(cuoio), Some(armi), None]);
        // il corpo sfuma: il dorso va verso la maschera, il petto e' piu' scuro del pelo; scelti a mano restano quelli
        let luce = |c: Option<Rgb>| crate::colore::lab(c.unwrap())[0];
        let (dorso, petto) = (di_nome(&t, "Dorso"), di_nome(&t, "Petto e ventre"));
        assert!(dorso != Some(vestiti) && luce(petto) < luce(Some(vestiti)), "{dorso:?} {petto:?}");
        c.insert("c0010_a#Dorso".into(), [3; 3]);
        assert_eq!(di_nome(&tinte_bestia("c0010_a", &c), "Dorso"), Some([3; 3]));
        assert_eq!((tinte_bestia("c0010_shoulder_horn_a", &c)[0], tinte_bestia("c0010_fur_a", &c)[0]), (Some(armi), Some([9, 9, 9])));
        // fiamme: tinta dei vestiti ma ben accesa; senza colori restano del gioco
        let f = colore_effetto(crate::effetti::FIAMME, &c).unwrap();
        assert!(f[0] > 200 && f[1] < 90 && f[2] < 110, "{f:?}");
        assert_eq!(colore_effetto(crate::effetti::FIAMME, &BTreeMap::new()), None);
        c.insert("c0010_a#Bocca".into(), [4; 3]);
        assert_eq!(di_nome(&tinte_bestia("C0010_a", &c), "Bocca"), Some([4; 3]));
        let v = voci(&[&[skin][..], &BESTIA].concat(), &[]);
        let mut sue: Vec<&str> = v.iter().filter(|p| p.gruppo == 'Z').map(|p| p.etichetta.as_str()).collect();
        assert_eq!(sue.remove(0), "Bestia");
        sue.sort();
        assert_eq!(sue, ["Base delle corna", "Bocca", "Corna", "Cresta", "Criniera", "Dorso", "Maschera della bestia", "Pelliccia della bestia", "Petto e ventre", "Zampe e coda"]);
        assert!(GRUPPI.iter().all(|g| crate::misure::NOMI.contains(&g.1)), "manca un tastino");
        // il colore di tutta la bestia lascia la sfumatura, e tornando all'originale se ne va anche quella scelta a mano
        let k = "prova sfumature";
        let voce = |n: &str| v.iter().find(|p| p.etichetta == n).unwrap();
        scegli_parte(k, voce("Bestia"), Some([120, 60, 40]));
        assert_eq!((scelta(k, voce("Bestia")), scelta(k, voce("Dorso"))), (Some([120, 60, 40]), None));
        let t = tinte_bestia("c0010_a", &di(k));
        assert!(di_nome(&t, "Zampe e coda") == Some([120, 60, 40]) && di_nome(&t, "Petto e ventre").is_some_and(|c| c != [120, 60, 40]));
        scegli_parte(k, voce("Dorso"), Some([1; 3]));
        scegli_parte(k, voce("Bestia"), None);
        assert!(di(k).is_empty(), "{:?}", di(k));
    }
    #[test]
    fn colori_salvati() {
        let s: Scelte = [(("BD_M_1[Arm]_a|BD_M_1[Leg]_a".to_string(), "BD_M_1[Arm]_a".to_string()), [1, 171, 255])].into();
        assert_eq!(da_testo(&in_testo(&s)), s);
        assert!(da_testo("a\tAAT100_Fabric_01_a\t#112233\n").is_empty());
        assert!(da_testo("riga rovinata\n\na\tb\tnero\n").is_empty());
    }
    #[test]
    fn modello_semplificato() {
        assert_eq!(senza_l("WP_A_0127_a_l"), Some(("WP_A_0127_a".into(), true)));
        assert_eq!(luce_aquila("WP_A_6000_body_grad_em_l"), Some(("WP_A_6000_body_grad_em".into(), true)));
        assert_eq!((luce_aquila("WP_A_6000_body_a"), luce_aquila("WP_A_6000_body_n_l"), aquila("WP_A_6012_a")), (None, None, false));
        assert_eq!(senza_l("BD_M_5120_a"), Some(("BD_M_5120_a".into(), false)));
        // i rilievi servono per la lucidita', le altre no
        assert_eq!(senza_l("WP_A_0127_n_l"), Some(("WP_A_0127_n".into(), true)));
        assert_eq!((senza_l("WP_A_0127_m_l"), senza_l("BD_M_5120_l"), senza_l("")), (None, None, None));
    }
    #[test]
    fn nomi() {
        for (t, e) in [
            ("BD_M_5120_a", "Armatura"), ("BD_M_5120_Face_a", "Volto"), ("BD_M_5120_legend[cape]_a", "Mantello"), ("BD_M_5120_legend[hat]_a", "Cappello"),
            ("WP_A_5022_Quiver_a", "Faretra"), ("WP_A_5022_Arrow_a", "Frecce"), ("WP_A_5020_a", "Arma"), ("BD_M_5220[_Upper]_a", "Busto"), ("BD_F_1[Xyz]_a", "Xyz"), ("BD_M_5220_darkness_a", "Armatura"),
        ] {
            assert_eq!(etichetta(t), e, "{t}");
        }
    }
    #[test]
    fn zone_e_gruppi() {
        let v = voci(&["BD_M_5000_a", "BD_M_5000_mant_v2_a", "WP_A_1_a", "BD_M_9[Hair]_a", "BD_M_9_hair_a"], &["@capelli"]);
        let nomi: Vec<&str> = v.iter().map(|p| p.etichetta.as_str()).collect();
        for n in ["Tutta la skin", "Vestiti", "Capelli", "Guanti", "Copricapo", "Corazza", "Mantello", "Arma", "Capelli (tinta)"] {
            assert!(nomi.contains(&n), "{n} manca in {nomi:?}");
        }
        // nello stesso sottomenu non ci sono due voci uguali
        assert_eq!(v.iter().map(|p| (&p.etichetta, p.gruppo, p.apre, p.padre)).collect::<BTreeSet<_>>().len(), v.len(), "{nomi:?}");
        let prendi = |n: &str| v.iter().find(|p| p.etichetta == n).unwrap();
        let k = "prova zone";
        // un colore vecchio vale per tutta la texture; cambiando una zona le altre lo tengono
        scegli(k, "BD_M_5000_a", Some([1, 2, 3]));
        assert_eq!(scelta(k, prendi("Guanti")), Some([1, 2, 3]));
        scegli_parte(k, prendi("Guanti"), None);
        assert_eq!((scelta(k, prendi("Guanti")), scelta(k, prendi("Corazza")), scelta(k, prendi("Tutta la skin"))), (None, Some([1, 2, 3]), None));
        let t = tinte("BD_M_5000_a", |n| di(k).get(n).copied());
        assert!(t.len() > 24 && t.iter().step_by(zone::PER_ZONA).filter(|x| x.is_none()).count() == 1);
        // i dettagli restano com'erano quando si colora il pezzo, e si scelgono da soli
        assert!(t.iter().enumerate().all(|(i, x)| i % zone::PER_ZONA == 0 || x.is_none()));
        let d = v.iter().find(|p| p.padre.is_some()).expect("nessun dettaglio");
        scegli_parte(k, d, Some([5; 3]));
        assert_eq!((scelta(k, d), scelta(k, &v[d.padre.unwrap()]) == Some([5; 3])), (Some([5; 3]), false));
        scegli_parte(k, d, None);
        // un gruppo cambia tutti i suoi pezzi e solo quelli
        scegli_parte(k, prendi("Vestiti"), Some([9; 3]));
        assert_eq!((scelta(k, prendi("Vestiti")), scelta(k, prendi("Mantello")), scelta(k, prendi("Corazza"))), (Some([9; 3]), Some([9; 3]), Some([1, 2, 3])));
        assert_eq!(usati(k).into_iter().collect::<BTreeSet<_>>(), [[9; 3], [1, 2, 3]].into());
        // agli amici: una riga sola se la texture e' tutta di un colore
        scegli_parte(k, prendi("Tutta la skin"), Some([7; 3]));
        let c = compatta(di(k));
        assert!(c.contains_key("BD_M_5000_a") && c.keys().all(|n| !n.contains('#')), "{c:?}");
        for (i, p) in pronte().1.iter().enumerate() {
            usa_pronto(k, &v, i);
            assert_eq!(["Copricapo", "Mantello", "Corazza", "Capelli (tinta)"].map(|n| scelta(k, prendi(n))), [Some(p.colori[0]), Some(p.colori[1]), Some(p.colori[3]), None]);
        }
        // i capelli scelti da soli restano quelli
        scegli_parte(k, prendi("Capelli (tinta)"), Some([8; 3]));
        usa_pronto(k, &v, 0);
        assert_eq!(scelta(k, prendi("Capelli (tinta)")), Some([8; 3]));
        scegli_parte(k, prendi("Tutta la skin"), None);
        assert!(di(k).is_empty() && tinte("BD_M_5000_a", |n| di(k).get(n).copied()).is_empty());
    }
    /// Un gioco finto che cambia skin in fretta: butta le texture e ne carica altre, spesso agli stessi indirizzi.
    /// Alla fine ogni texture deve avere i colori della sua skin, partendo da un originale arrivato per intero.
    #[test]
    fn cambi_veloci() {
        struct Tex {
            r: usize,
            nome: String,
            arriva: u64,
        }
        #[derive(Clone, Default)]
        struct Foglio {
            nome: String,
            messi: Tinte,
            rovinata: bool,
        }
        let mut caso = 12345u64;
        let mut tira = |n: u64| {
            caso = caso.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (caso >> 33) % n
        };
        let inizio = Instant::now();
        let (mut sbagliate, mut rovinate, mut quante, mut colorate) = (0, 0, 0, 0);
        for _ in 0..4000 {
            let mut reg = Registro::nuovo();
            let (mut video, mut tenute) = (BTreeMap::<usize, Foglio>::new(), BTreeSet::<usize>::new());
            let (mut libere, mut modello): (Vec<usize>, Vec<(usize, Tex)>) = ((1..60).rev().collect(), vec![]);
            let (mut skin, mut ms) = (0, 0);
            // colore scelto per ogni skin, che cambia anche mentre la si guarda; 0 = originale
            let mut scelto = [0, 1, 1, 1u8];
            let voluti = |scelto: &[u8; 4], skin: u64, k: usize| if scelto[skin as usize] == 0 { vec![] } else { vec![Some([skin as u8, k as u8, scelto[skin as usize]])] };
            for giro in 0..120 {
                ms += 66;
                if modello.is_empty() {
                    skin = tira(4);
                    for k in 0..6 {
                        let (r, nome) = (libere.pop().unwrap(), format!("BD_M_5{skin}00[{k}]_a"));
                        video.insert(r, Foglio { nome: nome.clone(), ..Default::default() });
                        modello.push((1000 + k, Tex { r, nome, arriva: ms + tira(120) }));
                    }
                } else if giro < 45 && tira(3) == 0 {
                    // il gioco butta la skin: torna libero solo l'indirizzo di chi non teniamo noi
                    libere.extend(modello.drain(..).map(|x| x.1.r).filter(|r| !tenute.contains(r)));
                }
                if tira(20) == 0 {
                    let via: Vec<usize> = tenute.iter().copied().filter(|r| modello.iter().all(|x| x.1.r != *r)).collect();
                    via.iter().for_each(|r| assert!(tenute.remove(r)));
                    reg.dimentica(&via);
                    libere.extend(via);
                }
                if giro < 45 && tira(6) == 0 {
                    scelto[tira(4) as usize] = tira(3) as u8;
                }
                let ora = inizio + Duration::from_millis(ms);
                reg.giri[0] += 1;
                for (k, (gx, t)) in modello.iter().enumerate() {
                    reg.vuole(0, *gx, t.r, &t.nome, voluti(&scelto, skin, k), ora, tenute.contains(&t.r));
                }
                // la scheda video e' lenta: pochi lavori per giro, e ogni tanto uno non riesce
                for _ in 0..tira(4) {
                    let Some((r, (gx, l))) = reg.prossimo() else { break };
                    let adesso = modello.iter().find(|x| x.0 == gx).map(|x| (x.1.r, x.1.arriva));
                    let esito = esegui(adesso.map(|x| x.0), r, || {
                        if tira(10) == 0 {
                            return Err("scheda video occupata".into());
                        }
                        let f = video.get_mut(&r).unwrap();
                        f.rovinata |= tenute.insert(r) && ms < adesso.unwrap().1;
                        if let Lavoro::Skin(n, _) = &l {
                            assert_eq!(*n, f.nome, "colori di un'altra skin");
                        }
                        f.messi = l.colori().to_vec();
                        colorate += 1;
                        Ok(())
                    });
                    reg.finito(r, &l, &esito, ora);
                }
            }
            for (k, (_, t)) in modello.iter().enumerate() {
                quante += 1;
                sbagliate += (video[&t.r].messi != voluti(&scelto, skin, k)) as usize;
                rovinate += video[&t.r].rovinata as usize;
            }
        }
        assert_eq!((sbagliate, rovinate), (0, 0), "su {quante} texture");
        assert!(quante > 20_000 && colorate > 30_000, "{quante} {colorate}");
    }
    #[test]
    fn colori_ritrovati() {
        let v: BTreeSet<String> = ["A_a", "A_a|B_a", "A_a|B_a|C_a", "A_a|Z_a"].map(String::from).into();
        assert_eq!(somigliante("A_a|B_a|C_a|D_a", &v), Some("A_a|B_a|C_a".into()));
        assert_eq!(somigliante("A_a|X_a|Y_a", &v), None);
    }
}
#[cfg(test)]
mod prova_drago {
    /// Macrozone: le ossa delle ali vanno con l'armatura, la membrana con i vestiti.
    #[test]
    fn macrozone_del_drago() {
        let t = crate::zone::di("BD_M_7000_a").unwrap();
        let g = |c| t.zone.iter().filter(|z| z.gruppo == c).map(|z| z.nome).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(g('V'), ["Ali", "Gonna", "Tutina"].into());
        assert_eq!(g('C'), ["Cintura"].into());
        assert!(["Ossa delle ali", "Corna", "Corazza", "Spallacci", "Elmo"].iter().all(|n| g('M').contains(n)));
        assert_eq!(t.zone.len(), 16);
    }
    /// Le palette danno al drago gli stessi colori di Wylder, materiale per materiale.
    #[test]
    fn palette_sul_drago() {
        let [vestiti, mantello, cuoio, armi, _] = super::pronte().1[0].colori;
        let (k, v) = ("prova drago", super::voci(&["BD_M_7000_a"], &[]));
        super::usa_pronto(k, &v, 0);
        let d = super::di(k);
        for (zona, c) in [("Tutina", vestiti), ("Gonna", vestiti), ("Ali", mantello), ("Cintura", cuoio), ("Corazza", armi), ("Ossa delle ali", armi), ("Corna", armi), ("Elmo", armi), ("Guanti", armi)] {
            assert_eq!(d.get(&format!("BD_M_7000_a#{zona}")), Some(&c), "{zona}");
        }
    }
}
