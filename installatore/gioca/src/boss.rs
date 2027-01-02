//! Daybreak come aggiunta: si prepara sul PC di chi gioca, dalla sua copia. Con la mod viaggiano solo l'elenco dei file,
//! le impronte e le nostre differenze (skin/boss_e_armi.dat). Daybreak si legge e basta, e dopo non serve piu'.
use std::{fs, path::{Path, PathBuf}};
use windows::{core::{s, HSTRING}, Win32::{Foundation::HMODULE, Security::Cryptography::*, System::LibraryLoader::{GetProcAddress, LoadLibraryW}}};

use super::archivi::Archivi;

pub const VERSIONE_DAYBREAK: &str = "2.1.9 Hotfix-1";
pub const CARTELLA: &str = "boss e armi/mod";
pub const FERMATO: &str = "Fermato: non e' cambiato niente.";
const ELENCO: &str = "arena/boss_aggiunti.txt";
/// Fino alla 2.0.5 c'erano solo boss e armi: quel pacchetto va rifatto.
const FATTO: &str = "boss e armi/versione.txt";
pub(crate) const QUALE: &str = "3";
/// Quanto serve libero sul disco, in GB.
pub const SPAZIO: u64 = 7;
/// Il salvataggio di quando Daybreak e' acceso: ha reliquie ed effetti che il gioco da solo non conosce.
pub const SALVATAGGIO: &str = "NR0000.cb2";
/// Le librerie di Daybreak, com'erano quando l'abbiamo provato, e le loro impostazioni (senza impronta: uno puo' averle cambiate).
pub const LIBRERIE: [(&str, &str); 3] = [
    ("dll/custom_drop_fxrs.dll", "477933c2c30722ecf281b11514102bbec1be86409be2e77659a2a9be7385f921"),
    ("dll/unlock_wwise_states_nr.dll", "c9e13a2226c6eaca8c7cf8bc00a2f78865892cce9f65ef77c1fdd65ea1642db1"),
    ("tools/ChanceSetter.dll", "cf33fa2ece515b2635308b6524a1af7cce3bda2af94765ac8b5f6c53ac5775d4"),
];
const IMPOSTAZIONI: [&str; 3] = ["dll/custom_drop_fxrs.yaml", "dll/unlock_wwise_states_nr.yaml", "tools/ChanceSetter.ini"];
/// Dove stanno librerie e impostazioni, accanto ai file.
pub const ACCANTO: &str = "boss e armi";
const BLOCCO: usize = 0x40000;
const SEGNO: &[u8; 8] = b"CABOSS01";
/// Chiave di regulation.bin, la stessa per tutti i giochi.
const CHIAVE: [u8; 32] = *b"\x9a\x8e\xe9\x0c\x4c\x01\xa4\x31\x68\xa1\x7d\x9d\x75\xe4\xa7\xd0\x21\x07\xeb\xcf\x43\xd5\xac\xb0\x55\x4f\x94\x16\x01\xb5\x79\x18";

pub fn impronta(d: &[u8]) -> [u8; 32] {
    let mut h = [0u8; 32];
    let r = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, d, &mut h) };
    assert!(r.is_ok());
    h
}
/// AES-256-CBC senza riempimento.
fn aes(d: &[u8], iv: [u8; 16], chiudi: bool) -> Option<Vec<u8>> {
    let (mut iv, mut r, mut n, mut k) = (iv, vec![0u8; d.len()], 0u32, BCRYPT_KEY_HANDLE::default());
    unsafe {
        BCryptGenerateSymmetricKey(BCRYPT_AES_CBC_ALG_HANDLE, &mut k, None, &CHIAVE, 0).ok().ok()?;
        let e = if chiudi { BCryptEncrypt(k, Some(d), None, Some(&mut iv), Some(&mut r), &mut n, BCRYPT_FLAGS(0)) } else { BCryptDecrypt(k, Some(d), None, Some(&mut iv), Some(&mut r), &mut n, BCRYPT_FLAGS(0)) };
        let _ = BCryptDestroyKey(k);
        (e.is_ok() && n as usize == d.len()).then_some(r)
    }
}

type V = *const std::ffi::c_void;
type Apri = unsafe extern "system" fn(*const u8, usize, *mut u8, usize, i32, i32, i32, V, usize, V, V, V, usize, i32) -> isize;
type Chiudi = unsafe extern "system" fn(i32, *const u8, isize, *mut u8, i32, V, V, V, V, isize) -> isize;
type Scelte = unsafe extern "system" fn(i32, i32) -> *const i32;
/// La libreria con cui il gioco comprime i suoi file: si prende dalla cartella del gioco.
pub struct Oodle(Apri, Chiudi, Scelte);
impl Oodle {
    pub fn nuova(gioco: &Path) -> Result<Self, String> {
        unsafe {
            let m: HMODULE = LoadLibraryW(&HSTRING::from(gioco.with_file_name("oo2core_9_win64.dll").as_path())).map_err(|_| "manca un file del gioco: oo2core_9_win64.dll")?;
            let f = |n| GetProcAddress(m, n).ok_or("una libreria del gioco e' diversa dal previsto");
            Ok(Self(std::mem::transmute::<_, Apri>(f(s!("OodleLZ_Decompress"))?), std::mem::transmute::<_, Chiudi>(f(s!("OodleLZ_Compress"))?), std::mem::transmute::<_, Scelte>(f(s!("OodleLZ_CompressOptions_GetDefault"))?)))
        }
    }
    /// Un archivio DCX aperto, con la sua testata.
    pub fn apri(&self, d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
        let be = |o: usize| Some(u32::from_be_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize);
        let da = d.get(..0x100.min(d.len()))?.windows(4).position(|x| x == b"DCA\0")? + 8;
        let (n, c) = (be(0x1c)?, d.get(da..da + be(0x20)?)?);
        if !d.starts_with(b"DCX\0") || d.get(0x28..0x2c)? == b"DFLT" {
            return miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(c, n).ok().filter(|r| d.starts_with(b"DCX\0") && r.len() == n).map(|r| (r, d[..da].to_vec()));
        }
        if d.get(0x28..0x2c)? == b"ZSTD" {
            let mut r = Vec::with_capacity(n);
            std::io::Read::read_to_end(&mut ruzstd::decoding::StreamingDecoder::new(c).ok()?, &mut r).ok()?;
            return (r.len() == n).then(|| (r, d[..da].to_vec()));
        }
        if d.get(0x28..0x2c)? != b"KRAK" {
            return None;
        }
        let mut r = vec![0u8; n];
        let k = unsafe { self.0(c.as_ptr(), c.len(), r.as_mut_ptr(), n, 1, 0, 0, null(), 0, null(), null(), null(), 0, 3) };
        (k == n as isize).then(|| (r, d[..da].to_vec()))
    }
    /// Ogni blocco da 256 KB riparte da zero: il gioco li apre ciascuno per conto suo. Cosi' i pezzi si possono anche fare insieme.
    fn pezzo(&self, d: &[u8], livello: i32) -> Option<Vec<u8>> {
        let mut c = vec![0u8; d.len() + d.len() / 1024 + 0x10000];
        let mut o = [0i32; 32];
        unsafe {
            let b = self.2(8, livello);
            if b.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(b, o.as_mut_ptr(), 12);
        }
        (o[2], o[3]) = (1, BLOCCO as i32);
        let k = unsafe { self.1(8, d.as_ptr(), d.len() as isize, c.as_mut_ptr(), livello, o.as_ptr().cast(), null(), null(), null(), 0) };
        (k > 0).then(|| {
            c.truncate(k as usize);
            c
        })
    }
    /// `avanti` riceve quanto e' fatto; `None` anche se dice di fermarsi.
    pub fn chiudi(&self, d: &[u8], testa: &[u8], livello: i32, allinea: bool, avanti: &mut dyn FnMut(f32) -> bool) -> Option<Vec<u8>> {
        let mut r = testa.to_vec();
        let insieme = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 8));
        let pezzi: Vec<&[u8]> = d.chunks(64 * BLOCCO).collect();
        for (i, g) in pezzi.chunks(insieme).enumerate() {
            if !avanti((i * insieme) as f32 / pezzi.len() as f32) {
                return None;
            }
            let fatti: Vec<_> = std::thread::scope(|s| g.iter().map(|p| s.spawn(move || self.pezzo(p, livello))).collect::<Vec<_>>().into_iter().map(|t| t.join().ok()?).collect::<Option<Vec<_>>>())?;
            fatti.iter().for_each(|f| r.extend(f));
        }
        let k = r.len() - testa.len();
        r[0x1c..0x20].copy_from_slice(&(d.len() as u32).to_be_bytes());
        r[0x20..0x24].copy_from_slice(&(k as u32).to_be_bytes());
        if allinea {
            r.resize(r.len().next_multiple_of(16), 0);
        }
        Some(r)
    }
}
fn null() -> V {
    std::ptr::null()
}
/// Un file originale del gioco, com'e' sul disco. `None` se non c'e' (le traduzioni e i file nuovi di Daybreak).
pub fn originale(a: &Archivi, gioco: &Path, nome: &str) -> Option<Vec<u8>> {
    if nome == "regulation.bin" { fs::read(gioco.with_file_name(nome)).ok() } else { a.leggi(&format!("/{nome}")) }
}
/// Il contenuto vero di un file, e come richiuderlo.
pub fn dentro(o: &Oodle, nome: &str, d: &[u8]) -> Option<Vec<u8>> {
    if nome == "regulation.bin" {
        let t = aes(d.get(16..)?, d[..16].try_into().ok()?, false)?;
        return Some(o.apri(&t)?.0);
    }
    Some(o.apri(d)?.0)
}

/// Differenza: pezzi presi dal file di partenza o scritti qui. Ogni voce: quanti byte nuovi, quanti da copiare, da dove.
pub fn applica(vecchio: &[u8], voci: &[u8], nuovi: &[u8], lungo: usize) -> Option<Vec<u8>> {
    let (mut r, mut n) = (Vec::with_capacity(lungo), 0usize);
    for v in voci.chunks_exact(12) {
        let g = |i: usize| u32::from_le_bytes(v[i..i + 4].try_into().unwrap()) as usize;
        let (a, b, da) = (g(0), g(4), g(8));
        r.extend_from_slice(nuovi.get(n..n + a)?);
        n += a;
        r.extend_from_slice(vecchio.get(da..da.checked_add(b)?)?);
        if r.len() > lungo {
            return None;
        }
    }
    (r.len() == lungo).then_some(r)
}

struct Lettore<'a>(&'a [u8]);
impl<'a> Lettore<'a> {
    fn n(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.n(4)?.try_into().ok()?) as usize)
    }
    fn testo(&mut self) -> Option<&'a str> {
        let n = self.u()?;
        std::str::from_utf8(self.n(n)?).ok()
    }
}
pub struct Diverso<'a> {
    /// dell'originale del gioco da attaccare in coda a quello di Daybreak; tutta a zero se non serve
    gioco: &'a [u8],
    pub lungo: usize,
    pub testa: &'a [u8],
    pub livello: i32,
    pub voci: &'a [u8],
    pub nuovi: &'a [u8],
}
pub struct Uno<'a> {
    pub nome: &'a str,
    pub da: &'a str,
    /// del file di partenza, com'e' sul disco
    pub impronta: &'a [u8],
    /// del contenuto finale, prima di comprimerlo
    pub finale: &'a [u8],
    pub diverso: Option<Diverso<'a>>,
}
pub fn leggi(d: &[u8]) -> Option<(&str, Vec<Uno<'_>>)> {
    let mut l = Lettore(d);
    if l.n(8)? != SEGNO {
        return None;
    }
    let (elenco, n) = (l.testo()?, l.u()?);
    let v = (0..n).map(|_| {
        let (nome, da, impronta, finale) = (l.testo()?, l.testo()?, l.n(32)?, l.n(32)?);
        let diverso = if l.u()? == 0 { None } else {
            let (gioco, lungo, livello, a) = (l.n(32)?, l.u()?, l.u()? as i32, l.u()?);
            let testa = l.n(a)?;
            let a = l.u()?;
            let voci = l.n(a)?;
            let a = l.u()?;
            Some(Diverso { gioco, lungo, testa, livello, voci, nuovi: l.n(a)? })
        };
        // mai fuori dalla cartella del pacchetto
        (!nome.contains("..") && !nome.contains(':') && !nome.starts_with(['/', '\\']) && !da.contains("..") && !da.contains(':')).then_some(Uno { nome, da, impronta, finale, diverso })
    }).collect::<Option<Vec<_>>>()?;
    Some((elenco, v))
}

/// La cartella `mod` di Daybreak, da quella che uno sceglie: lei, una dentro o quella sopra.
pub fn daybreak(p: &Path) -> Option<PathBuf> {
    let giusta = |d: &Path| (d.join("regulation.bin").is_file() && d.join("parts").is_dir() && d.join("shader/shaderbdle.shaderbdlebnd.dcx").is_file()).then(|| d.to_path_buf());
    giusta(p).or_else(|| giusta(&p.join("mod"))).or_else(|| fs::read_dir(p).ok()?.flatten().find_map(|x| giusta(&x.path().join("mod"))))
}
/// Le copie di Daybreak vicine alla mod: e' li' che di solito stanno.
pub fn vicine(d: &Path) -> Option<PathBuf> {
    d.ancestors().skip(1).take(2).filter(|p| p.parent().is_some()).find_map(|p| fs::read_dir(p).ok()?.flatten().filter(|x| x.file_name().to_string_lossy().to_lowercase().contains("daybreak")).find_map(|x| daybreak(&x.path())))
}
pub fn pronto(d: &Path) -> bool {
    c_e(d) && fs::read_to_string(d.join(FATTO)).is_ok_and(|t| t.trim() == QUALE) && LIBRERIE.iter().all(|l| d.join(ACCANTO).join(l.0).is_file())
}
fn c_e(d: &Path) -> bool {
    d.join(CARTELLA).join("regulation.bin").is_file() && d.join(ELENCO).is_file()
}
/// C'e' il pacchetto di una versione di prima.
pub fn vecchio(d: &Path) -> bool {
    c_e(d) && !pronto(d)
}
/// ChanceSetter cerca il salvataggio dall'estensione: deve guardare quello di quando Daybreak e' acceso.
fn col_nostro_salvataggio(t: &str) -> Option<String> {
    let mut fatto = false;
    let r = t.split_inclusive('\n').map(|l| {
        if l.split('=').next().is_some_and(|n| n.trim() == "autoExtension") {
            fatto = true;
            format!("autoExtension = .{}{}", SALVATAGGIO.rsplit('.').next().unwrap(), if l.ends_with("\r\n") { "\r\n" } else { "\n" })
        } else { l.into() }
    }).collect();
    fatto.then_some(r)
}
/// Librerie e impostazioni, lette dalla copia di Daybreak: `da` e' la sua cartella mod.
fn librerie(da: &Path) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let su = da.parent().unwrap_or(da);
    let leggi = |n: &str| fs::read(su.join(n)).map_err(|_| format!("Nella cartella di Daybreak manca {n}.\nServe tutta la {VERSIONE_DAYBREAK}, non solo la cartella mod."));
    let mut r = vec![];
    for (n, io) in LIBRERIE {
        let t = leggi(n)?;
        if impronta(&t).iter().map(|x| format!("{x:02x}")).collect::<String>() != io {
            return Err(format!("Questa copia di Daybreak e' diversa da quella che serve: {VERSIONE_DAYBREAK}.\nIl file diverso e' {n}."));
        }
        r.push((n, t));
    }
    for n in IMPOSTAZIONI {
        let t = leggi(n)?;
        r.push((n, if n.ends_with(".ini") { String::from_utf8(t).ok().and_then(|t| col_nostro_salvataggio(&t)).ok_or(format!("Non riesco a leggere {n}."))?.into_bytes() } else { t }));
    }
    Ok(r)
}
#[cfg(test)]
fn si_puo(d: &Path) -> bool {
    d.join("skin/boss_e_armi.dat").is_file()
}

/// Prepara tutto in una cartella accanto e la mette al suo posto solo alla fine. `avanti`: quanto e' fatto, da 0 a 1; `false` = fermati.
pub fn prepara(d: &Path, gioco: &Path, da: &Path, avanti: &mut dyn FnMut(f32, &str) -> bool) -> Result<(), String> {
    let dati = fs::read(d.join("skin/boss_e_armi.dat")).map_err(|_| "Manca un file della mod: premi Aggiorna o riapri l'installatore.")?;
    let (elenco, v) = leggi(&dati).ok_or("Un file della mod e' rovinato: riapri l'installatore.")?;
    let accanto = librerie(da)?;
    let o = Oodle::nuova(gioco)?;
    let a = Archivi::nuovi(gioco).ok_or("Non riesco a leggere gli archivi del gioco.")?;
    let pesa = |u: &Uno| fs::metadata(da.join(u.da)).map(|m| m.len() * if u.diverso.is_some() { 4 } else { 1 }).unwrap_or(0) + 1;
    let (tutto, mut fatto) = (v.iter().map(pesa).sum::<u64>() as f32, 0u64);
    let (qui, finale) = (d.join("boss e armi/in corso"), d.join(CARTELLA));
    let via = |p: &Path| if p.exists() { fs::remove_dir_all(p) } else { Ok(()) };
    via(&qui).map_err(|e| format!("Non riesco a preparare la cartella: {e}"))?;
    let libero = spazio(d);
    if libero.is_some_and(|x| x < SPAZIO * 1_000_000_000) {
        return Err(format!("Servono {SPAZIO} GB liberi sul disco della mod."));
    }
    let r = (|| {
        for u in &v {
            if !avanti(fatto as f32 / tutto, u.nome) {
                return Err(FERMATO.to_string());
            }
            let t = fs::read(da.join(u.da)).map_err(|_| format!("Nella cartella di Daybreak manca {}.\nServe la versione {VERSIONE_DAYBREAK}.", u.da))?;
            if impronta(&t) != u.impronta {
                return Err(format!("Questa copia di Daybreak e' diversa da quella che serve: {VERSIONE_DAYBREAK}.\nIl primo file diverso e' {}.", u.da));
            }
            let esce = match &u.diverso {
                None => t,
                Some(x) => {
                    let male = || format!("Non riesco a preparare {}.", u.nome);
                    let mut vecchio = dentro(&o, u.da, &t).ok_or_else(male)?;
                    drop(t);
                    if x.gioco != [0; 32] {
                        let g = originale(&a, gioco, u.nome).ok_or_else(male)?;
                        if impronta(&g) != x.gioco {
                            return Err("Il gioco e' stato aggiornato: per Daybreak serve una versione nuova della mod.".into());
                        }
                        vecchio.extend(dentro(&o, u.nome, &g).ok_or_else(male)?);
                    }
                    let nuovo = applica(&vecchio, x.voci, x.nuovi, x.lungo).ok_or_else(male)?;
                    drop(vecchio);
                    if impronta(&nuovo) != u.finale {
                        return Err(male());
                    }
                    let (pesa, mut ferma) = (pesa(u) as f32, false);
                    let c = o.chiudi(&nuovo, x.testa, x.livello, u.nome == "regulation.bin", &mut |q| { ferma |= !avanti((fatto as f32 + pesa * q) / tutto, u.nome); !ferma });
                    let c = c.ok_or_else(|| if ferma { FERMATO.into() } else { male() })?;
                    if u.nome == "regulation.bin" { [vec![0; 16], aes(&c, [0; 16], true).ok_or_else(male)?].concat() } else { c }
                }
            };
            let p = qui.join(u.nome);
            fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(&p, esce)).map_err(|e| format!("Non riesco a scrivere {}: {e}", u.nome))?;
            fatto += pesa(u);
        }
        let _ = avanti(1., "");
        // da qui finche' non e' tutto al suo posto il pacchetto non vale
        let _ = fs::remove_file(d.join(FATTO));
        for (n, t) in &accanto {
            let p = d.join(ACCANTO).join(n);
            fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(&p, t)).map_err(|e| format!("Non riesco a scrivere {n}: {e}"))?;
        }
        via(&finale).and_then(|_| fs::rename(&qui, &finale)).and_then(|_| fs::create_dir_all(d.join("arena"))).and_then(|_| fs::write(d.join(ELENCO), elenco)).and_then(|_| fs::write(d.join(FATTO), QUALE)).map_err(|e| format!("Non riesco a mettere i file al loro posto: {e}.\nSe il gioco e' aperto chiudilo."))
    })();
    if r.is_err() {
        let _ = via(&qui);
    }
    r
}
fn spazio(d: &Path) -> Option<u64> {
    let mut n = 0;
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&HSTRING::from(d), Some(&mut n), None, None).ok()? };
    Some(n)
}

/// Serve solo a noi, per scrivere boss_e_armi.dat dal pacchetto fatto e dalla copia di Daybreak.
#[cfg(test)]
pub mod prove {
    use super::*;
    use std::collections::HashMap;
    /// Confronta a blocchi: prima si cercano quelli uguali, poi si allargano avanti e indietro.
    pub fn confronta(vecchio: &[u8], nuovo: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let b = if nuovo.len() > 200 << 20 { 256 } else { 24 };
        let passo = if b == 24 { 8 } else { 256 };
        const P: u64 = 0x9E37_79B9_7F4A_7C15;
        let h = |d: &[u8]| d.iter().fold(0u64, |h, x| h.wrapping_mul(P).wrapping_add(*x as u64 + 1));
        let top = (0..b - 1).fold(1u64, |t, _| t.wrapping_mul(P));
        let mut dove: HashMap<u64, u32> = HashMap::with_capacity(vecchio.len() / passo);
        for i in (0..vecchio.len().saturating_sub(b)).step_by(passo) {
            dove.entry(h(&vecchio[i..i + b])).or_insert(i as u32);
        }
        let (mut voci, mut nuovi, mut i, mut da) = (vec![], vec![], 0usize, 0usize);
        let mut dopo = 0usize;
        let mut metti = |nuovi: &mut Vec<u8>, lit: &[u8], n: usize, da: usize| {
            nuovi.extend_from_slice(lit);
            [lit.len(), n, da].iter().for_each(|x| voci.extend((*x as u32).to_le_bytes()));
        };
        let mut r = (nuovo.len() >= b).then(|| h(&nuovo[..b]));
        while i + b <= nuovo.len() {
            // prima si prova a continuare da dove finiva l'ultimo pezzo
            let c = [Some(dopo + (i - da)), dove.get(&r.unwrap()).map(|x| *x as usize)].into_iter().flatten().find(|&p| vecchio.get(p..p + b) == Some(&nuovo[i..i + b]));
            if let Some(mut p) = c {
                let mut n = b;
                while i + n < nuovo.len() && p + n < vecchio.len() && nuovo[i + n] == vecchio[p + n] {
                    n += 1;
                }
                while i > da && p > 0 && nuovo[i - 1] == vecchio[p - 1] {
                    (i, p, n) = (i - 1, p - 1, n + 1);
                }
                metti(&mut nuovi, &nuovo[da..i], n, p);
                i += n;
                (da, dopo) = (i, p + n);
                r = nuovo.get(i..i + b).map(h);
            } else {
                if i + b < nuovo.len() {
                    r = Some(r.unwrap().wrapping_sub((nuovo[i] as u64 + 1).wrapping_mul(top)).wrapping_mul(P).wrapping_add(nuovo[i + b] as u64 + 1));
                }
                i += 1;
            }
        }
        metti(&mut nuovi, &nuovo[da..], 0, 0);
        (voci, nuovi)
    }
    #[test]
    fn differenze() {
        let a: Vec<u8> = (0..50_000u32).flat_map(|x| x.wrapping_mul(2654435761).to_le_bytes()).collect();
        let b = [&a[70_003..150_001], b"qualcosa di nuovo", &a[10..9_999], &a[199_000..], b"fine"].concat();
        let (v, n) = confronta(&a, &b);
        assert!(applica(&a, &v, &n, b.len()).unwrap() == b && n.len() < 100, "{}", n.len());
        assert!(applica(&a[..1000], &v, &n, b.len()).is_none() && applica(&a, &v, &n, 10).is_none());
        let t = vec![7u8; 64];
        assert!(aes(&aes(&t, [0; 16], true).unwrap(), [0; 16], false).unwrap() == t);
        assert!(leggi(b"CABOSS01").is_none() && leggi(b"altro").is_none());
    }
    #[test]
    fn impostazioni() {
        let t = "; autoExtension\r\n[save]\r\npath = auto\r\nautoExtension = .db2\r\nfine = 1\r\n";
        assert_eq!(col_nostro_salvataggio(t).unwrap(), t.replace(".db2", ".cb2"));
        assert!(col_nostro_salvataggio("[save]\r\n").is_none());
        let d = std::env::temp_dir().join(format!("ca_daybreak_{}", std::process::id()));
        for f in [&format!("{CARTELLA}/regulation.bin"), ELENCO] {
            fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            fs::write(d.join(f), "x").unwrap();
        }
        // quello di prima non vale piu'
        assert!(vecchio(&d) && !pronto(&d));
        fs::remove_dir_all(d).unwrap();
    }
    fn cartella(k: &str) -> PathBuf {
        PathBuf::from(std::env::var(k).unwrap())
    }
    fn tutti(d: &Path, r: &mut Vec<PathBuf>) {
        for x in fs::read_dir(d).unwrap().flatten() {
            if x.path().is_dir() { tutti(&x.path(), r) } else { r.push(x.path()) }
        }
    }
    /// CA_PACCHETTO (boss e armi/mod), CA_DAYBREAK (mod), CA_GIOCO (nightreign.exe), CA_ELENCO (boss_aggiunti.txt), CA_ESCE.
    #[test]
    #[ignore]
    fn scrivi_dati() {
        let (p, day, o) = (cartella("CA_PACCHETTO"), cartella("CA_DAYBREAK"), Oodle::nuova(&cartella("CA_GIOCO")).unwrap());
        let (mut f, mut d) = (vec![], SEGNO.to_vec());
        let exe = cartella("CA_GIOCO");
        let arch = Archivi::nuovi(&exe).unwrap();
        tutti(&p, &mut f);
        f.sort();
        fn u(d: &mut Vec<u8>, n: usize) { d.extend((n as u32).to_le_bytes()) }
        fn b(d: &mut Vec<u8>, t: &[u8]) { u(d, t.len()); d.extend(t) }
        b(&mut d, &fs::read(cartella("CA_ELENCO")).unwrap());
        u(&mut d, f.len());
        for x in f {
            let nome = x.strip_prefix(&p).unwrap().to_str().unwrap().replace('\\', "/");
            let da = if day.join(&nome).is_file() { nome.clone() } else { nome.replace("itait", "engus") };
            let (t, v) = (fs::read(&x).unwrap(), fs::read(day.join(&da)).unwrap());
            b(&mut d, nome.as_bytes());
            b(&mut d, da.as_bytes());
            d.extend(impronta(&v));
            if t == v {
                d.extend(impronta(&t));
                u(&mut d, 0);
                continue;
            }
            let (nuovo, mut vecchio) = (dentro(&o, &nome, &t).unwrap(), dentro(&o, &da, &v).unwrap());
            let g = if nome.starts_with("shader") { None } else { originale(&arch, &cartella("CA_GIOCO"), &nome) };
            if let Some(g) = &g {
                vecchio.extend(dentro(&o, &nome, g).unwrap());
            }
            let testa = if nome == "regulation.bin" { o.apri(&aes(&t[16..], t[..16].try_into().unwrap(), false).unwrap()).unwrap().1 } else { o.apri(&t).unwrap().1 };
            let (voci, nuovi) = confronta(&vecchio, &nuovo);
            assert!(applica(&vecchio, &voci, &nuovi, nuovo.len()).unwrap() == nuovo);
            let lunghi: Vec<(usize, usize)> = voci.chunks_exact(12).scan(0, |o, v| { let a = u32::from_le_bytes(v[..4].try_into().unwrap()) as usize; *o += a; Some((*o - a, a)) }).filter(|x| x.1 >= 200).collect();
            let mut l = lunghi.clone();
            l.sort_by_key(|x| std::cmp::Reverse(x.1));
            l.iter().take(3).for_each(|(a, n)| println!("      {n}: {}", nuovi[a + 48..a + 104].iter().map(|x| format!("{x:02x}")).collect::<String>()));
            println!("   pezzi nuovi da 200 byte in su: {} per {} KB", lunghi.len(), lunghi.iter().map(|x| x.1).sum::<usize>() >> 10);
            println!("{nome}: {} KB, nuovi {} KB, pezzi {}", nuovo.len() >> 10, nuovi.len() >> 10, voci.len() / 12);
            d.extend(impronta(&nuovo));
            u(&mut d, 1);
            d.extend(g.map_or([0; 32], |g| impronta(&g)));
            u(&mut d, nuovo.len());
            u(&mut d, if nome == "regulation.bin" { 9 } else { 6 });
            b(&mut d, &testa);
            b(&mut d, &voci);
            b(&mut d, &nuovi);
        }
        assert!(leggi(&d).is_some());
        fs::write(cartella("CA_ESCE"), &d).unwrap();
        println!("in tutto {} KB", d.len() >> 10);
    }
    /// Come fa chi gioca: CA_ESCE e' il file dei dati, CA_PROVA una cartella vuota. Il pacchetto deve uscire uguale al nostro.
    #[test]
    #[ignore]
    fn prepara_davvero() {
        let (d, p, t) = (cartella("CA_PROVA"), cartella("CA_PACCHETTO"), std::time::Instant::now());
        fs::create_dir_all(d.join("skin")).unwrap();
        fs::copy(cartella("CA_ESCE"), d.join("skin/boss_e_armi.dat")).unwrap();
        assert!(!pronto(&d) && si_puo(&d));
        let mut passi = 0;
        // fermato a meta' non lascia niente
        assert!(prepara(&d, &cartella("CA_GIOCO"), &daybreak(&cartella("CA_DAYBREAK")).unwrap(), &mut |_, _| { passi += 1; passi < 4 }).unwrap_err() == FERMATO && !d.join("boss e armi/in corso").exists() && !pronto(&d));
        let mut prima = 0.;
        prepara(&d, &cartella("CA_GIOCO"), &cartella("CA_DAYBREAK"), &mut |q, _| { assert!(q >= prima && q <= 1.001, "{q} {prima}"); prima = q; true }).unwrap();
        println!("preparato in {:?}", t.elapsed());
        assert!(pronto(&d));
        let (mut a, mut b, o) = (vec![], vec![], Oodle::nuova(&cartella("CA_GIOCO")).unwrap());
        tutti(&p, &mut a);
        tutti(&d.join(CARTELLA), &mut b);
        assert_eq!(a.len(), b.len());
        for x in a {
            let n = x.strip_prefix(&p).unwrap();
            let (q, r) = (fs::read(&x).unwrap(), fs::read(d.join(CARTELLA).join(n)).unwrap());
            if q != r {
                let n = n.to_str().unwrap().replace('\\', "/");
                println!("compresso in modo diverso: {n} {} {}", q.len(), r.len());
                assert!(dentro(&o, &n, &q).unwrap() == dentro(&o, &n, &r).unwrap(), "{n}");
            }
        }
        assert!(fs::read(d.join(ELENCO)).unwrap() == fs::read(cartella("CA_ELENCO")).unwrap());
        let su = cartella("CA_DAYBREAK").parent().unwrap().to_path_buf();
        for n in LIBRERIE.iter().map(|l| l.0).chain(IMPOSTAZIONI) {
            assert_eq!(fs::read(su.join(n)).unwrap() == fs::read(d.join(ACCANTO).join(n)).unwrap(), !n.ends_with(".ini"), "{n}");
        }
        assert!(fs::read_to_string(d.join(ACCANTO).join("tools/ChanceSetter.ini")).unwrap().contains("\nautoExtension = .cb2"));
    }
}
