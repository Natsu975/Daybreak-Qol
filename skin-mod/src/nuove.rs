//! Skin in piu' nello specchio: riga dell'elenco -> oggetto -> aspetto -> pezzi -> file parts/bd_m_NNNN.
use crate::{gioco::*, penombra, scrivi, tabelle::*, tinta};
use std::sync::{atomic::{AtomicU32, Ordering::SeqCst}, OnceLock};

pub struct Skin {
    /// 0..9, nell'ordine del gioco.
    pub eroe: i32,
    /// Posto libero dopo le skin originali: 0..2.
    pub posto: i32,
    pub modello: u16,
}
/// La skin del drago: l'unica con nome e ritratto suoi.
const DRAGO: u16 = 7000;
/// Il suo ritratto fra quelli degli oggetti. Ogni skin ne ha due: quello quadrato col suo numero e quello largo col numero dopo.
/// I posti sono scritti in 01_common_h/l.sblytbnd (`crea_intro.py`), le immagini ce le mettiamo noi.
const RITRATTO: u16 = 9007;
const FOGLIO: &str = "SB_ItemIcon_1";
const FOGLIO_MISURE: [u32; 2] = [4096, 4096];
/// Angolo, misure e immagine in BC7.
static RITRATTI: [([u32; 2], [u32; 2], &[u8]); 2] = [
    ([2568, 2824], [160, 160], include_bytes!("../dati/icona_drago.bin")),
    ([2960, 2216], [420, 220], include_bytes!("../dati/icona_drago_larga.bin")),
];
/// Il suo numero fra gli oggetti; 0 se non c'e'.
static OGGETTO: AtomicU32 = AtomicU32::new(0);
/// I testi coi nomi degli oggetti.
const NOMI: u32 = 10;
fn nome() -> usize {
    static N: OnceLock<Vec<u16>> = OnceLock::new();
    N.get_or_init(|| "Drago antico\0".encode_utf16().collect()).as_ptr() as usize
}
/// Ogni testo del gioco passa di qui: il suo non c'e' in nessun file.
unsafe extern "system" fn testo(elenco: usize, numero: u32, categoria: u32) -> usize {
    let r = f::<unsafe extern "system" fn(usize, u32) -> usize>(0x27f5710)(elenco, numero);
    if r == 0 && categoria == NOMI && numero != 0 && numero == OGGETTO.load(SeqCst) { nome() } else { r }
}
/// Il foglio dei ritratti resta sempre caricato: basta una volta.
fn metti_ritratto() {
    for _ in 0..600 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let Some(r) = penombra::cerca(FOGLIO) else { continue };
        let messi = RITRATTI.iter().try_for_each(|(dove, misure, b)| tinta::metti_pezzo(r, FOGLIO_MISURE, *dove, *misure, b));
        scrivi(&format!("[nuove] ritratti del drago: {}", messi.err().unwrap_or("messi".into())));
        return;
    }
}
fn scrivi_i32(d: &mut [u8], o: usize, v: i32) {
    d[o..o + 4].copy_from_slice(&v.to_le_bytes());
}
type Righe = Vec<(i32, Vec<u8>)>;
/// Le righe nuove si ricavano da quelle della prima skin dello stesso personaggio.
fn righe(s: &Skin, t: &[Vec<u8>; 4]) -> Option<[Righe; 4]> {
    let e = s.eroe;
    let elenco = if e < 8 { 11100 + 100 * e } else { 11900 + 50 * (e - 8) };
    let (sk, pezzo) = (7 + s.posto, 5_000_000 + 1000 * e);
    let nuovo = 5_070_000 + 1000 * (e + 10 * s.posto);
    let nuovo = if nuovo >= 5_078_000 { nuovo + 100_000 } else { nuovo };
    let (oggetto, aspetto) = (40000 + 100 * e + 10 * sk, 50091 + 100 * e + s.posto); // 50570 e' gia' del gioco
    let mut n = riga(&t[0], elenco)?;
    scrivi_i32(&mut n, 4, oggetto);
    scrivi_i32(&mut n, 8, 0);
    // senza questi due, vale come la skin copiata: se la si possiede gia', lo specchio nasconde anche la nuova
    scrivi_i32(&mut n, 0x10, 0);
    scrivi_i32(&mut n, 0x14, 0);
    let mut o = riga(&t[1], 40000 + 100 * e + 50)?;
    scrivi_i32(&mut o, 0x20, oggetto);
    scrivi_i32(&mut o, 0xa8, aspetto);
    if s.modello == DRAGO {
        o[0x30..0x32].copy_from_slice(&RITRATTO.to_le_bytes());
    }
    let mut a = riga(&t[2], 50000 + 100 * e)?;
    let mut p = vec![];
    for i in 0..4 {
        let mut x = riga(&t[3], pezzo + 100 * i)?;
        if x[0xa4] != 0 || x[0xa5] != 0 {
            x[0xa4..0xa6].copy_from_slice(&s.modello.to_le_bytes());
        }
        p.push((nuovo + 100 * i, x));
        scrivi_i32(&mut a, 0x1c + 4 * i as usize, nuovo + 100 * i);
    }
    Some([vec![(elenco + 40 + 10 * s.posto, n)], vec![(oggetto, o)], vec![(aspetto, a)], p])
}
/// Aspetta che il gioco carichi le tabelle, poi aggiunge tutte le skin in una volta: prima i pezzi, per ultimo l'elenco.
pub fn avvia(skin: Vec<Skin>) {
    if skin.is_empty() {
        return;
    }
    if let Some(s) = skin.iter().find(|s| s.modello == DRAGO) {
        OGGETTO.store((40070 + 100 * s.eroe + 10 * s.posto) as u32, SeqCst);
        if let Err(e) = devia_salto(0x27f4d49, 0x27f5710, testo as *const () as usize) {
            scrivi(&format!("[nuove] il drago resta senza nome: {e}"));
        }
        std::thread::spawn(metti_ritratto);
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let q = [NEGOZIO, OGGETTI, ASPETTI, PEZZI];
        let Some(t) = q.iter().map(|x| copia_di(*x)).collect::<Option<Vec<_>>>() else { continue };
        let t: [Vec<u8>; 4] = t.try_into().unwrap();
        let mut tutte: [Righe; 4] = Default::default();
        for s in &skin {
            match righe(s, &t) {
                Some(r) => tutte.iter_mut().zip(r).for_each(|(a, b)| a.extend(b)),
                None => scrivi(&format!("[nuove] righe mancanti per personaggio {}", s.eroe)),
            }
        }
        // prima si controllano tutte: mai un elenco che porta a righe mancanti
        let ok = (0..4).all(|i| unisci(&t[i], &tutte[i]).is_some()) && (0..4).rev().all(|i| installa(q[i], &tutte[i]));
        scrivi(&format!("[nuove] {} skin in piu': {}", skin.len(), if ok { "aggiunte" } else { "tabelle rifiutate" }));
        return;
    });
}
/// `skin_nuove.txt`: una skin per riga, `personaggio posto modello`.
pub fn da_testo(t: &str) -> Vec<Skin> {
    let mut v: Vec<Skin> = vec![];
    for l in t.lines() {
        let n: Vec<i32> = l.split_whitespace().map_while(|x| x.parse().ok()).collect();
        if let [eroe @ 0..=9, posto @ 0..=2, m @ 1..=65535] = n[..] {
            if !v.iter().any(|s| s.eroe == eroe && s.posto == posto) {
                v.push(Skin { eroe, posto, modello: m as u16 });
            }
        }
    }
    v
}

#[cfg(test)]
mod prove {
    /// BC7: sedici byte ogni quattro per quattro, e gli angoli vanno a quattro a quattro.
    #[test]
    fn ritratto() {
        for (dove, misure, b) in super::RITRATTI {
            assert_eq!(b.len() as u32, misure[0] * misure[1]);
            assert!(dove.iter().zip(misure).all(|(x, l)| x % 4 == 0 && l % 4 == 0 && x + l <= 4096));
        }
    }
    #[test]
    fn legge_elenco() {
        let v = super::da_testo("2 0 7190\n# nota\n2 0 7191\n12 0 5\n5 1 7190 nome\n");
        assert_eq!(v.iter().map(|s| (s.eroe, s.posto, s.modello)).collect::<Vec<_>>(), [(2, 0, 7190), (5, 1, 7190)]);
    }
}
