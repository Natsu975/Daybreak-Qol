//! Ricolora dal vivo una texture del gioco, partendo sempre dalla copia originale.
use crate::{colore::{lab, vivo, Rgb}, gioco::*, parti::Lavoro, scrivi, zone};
use std::{collections::HashMap, ffi::c_void, mem::ManuallyDrop, sync::Mutex};
use windows::{
    core::{s, Interface, Result, PCSTR},
    Win32::{
        Foundation::{CloseHandle, E_FAIL},
        Graphics::{
            Direct3D::{Fxc::D3DCompile, ID3DBlob},
            Direct3D12::*,
            Dxgi::Common::*,
        },
        System::Threading::{CreateEventW, WaitForSingleObject},
    },
};

struct Gpu {
    dev: ID3D12Device,
    coda: ID3D12CommandQueue,
    firma: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    /// Cambia la lucidita' invece del colore.
    lucida: ID3D12PipelineState,
}
unsafe impl Send for Gpu {}
/// Copia e risorsa del gioco: tenendola viva, il suo indirizzo non puo' passare a un'altra texture.
struct Copia(ID3D12Resource, #[allow(dead_code)] ID3D12Resource);
unsafe impl Send for Copia {}
static GPU: Mutex<Option<Gpu>> = Mutex::new(None);
/// Copie originali: indirizzo della risorsa del gioco -> copia.
static ORIGINALI: Mutex<Option<HashMap<usize, Copia>>> = Mutex::new(None);

/// Risorse di cui abbiamo la copia: finche' le teniamo, il loro indirizzo non cambia padrone.
static TENUTE: Mutex<std::collections::BTreeSet<usize>> = Mutex::new(std::collections::BTreeSet::new());
pub fn tenuta(r: usize) -> bool {
    TENUTE.lock().unwrap().contains(&r)
}

const LETTURA: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATES(0xc0); // pixel + non pixel shader resource

/// CSGxTexture -> risorsa D3D12, controllando ogni classe lungo la strada.
pub fn risorsa(gx: usize) -> Option<usize> {
    let t = leggi(gx + 0x10);
    let w = leggi(t + 0x40);
    (leggi(gx) == rva(0x2c94d20) && leggi(t) == rva(0x2febca8) && leggi(w) == rva(0x3163b70)).then(|| leggi(w + 0x20)).filter(|r| *r != 0)
}

/// Butta le copie delle texture che ormai teniamo vive solo noi e ne restituisce gli indirizzi.
pub fn libera() -> Vec<usize> {
    let Ok(mut m) = ORIGINALI.try_lock() else { return vec![] };
    let Some(m) = m.as_mut() else { return vec![] };
    let via: Vec<usize> = m.iter().filter(|(_, c)| riferimenti(&c.1) == 1).map(|(r, _)| *r).collect();
    for r in &via {
        m.remove(r);
        TENUTE.lock().unwrap().remove(r);
    }
    via
}
/// Quanti tengono viva la risorsa: Release restituisce il conto rimasto.
fn riferimenti(r: &ID3D12Resource) -> u32 {
    let p = r.clone().into_raw();
    unsafe {
        let v = *(p as *const *const windows::core::IUnknown_Vtbl);
        ((*v).Release)(p)
    }
}

fn blob(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }
}
unsafe fn crea_gpu(dev: ID3D12Device) -> Result<Gpu> {
    let sorg = include_str!("colora.hlsl");
    #[cfg(test)]
    let sorg = &std::env::var("SHADER").ok().map_or(sorg.to_string(), |f| std::fs::read_to_string(f).unwrap());
    let compila = |sorg: &str| -> Result<ID3DBlob> {
        let (mut cs, mut err) = (None, None);
        if let Err(x) = D3DCompile(sorg.as_ptr() as _, sorg.len(), PCSTR::null(), None, None, s!("main"), s!("cs_5_0"), 1 << 15, 0, &mut cs, Some(&mut err)) {
            if let Some(e) = &err {
                scrivi(&format!("[tinta] shader: {}", String::from_utf8_lossy(blob(e))));
            }
            return Err(x);
        }
        cs.ok_or(E_FAIL.into())
    };
    let (cs, cs_lucida) = (compila(sorg)?, compila(include_str!("lucida.hlsl"))?);
    let srv = D3D12_DESCRIPTOR_RANGE { RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV, NumDescriptors: 1, ..Default::default() };
    let par = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 { Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: COSTANTI as u32 } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 1, pDescriptorRanges: &srv } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_UAV,
            Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: 0, RegisterSpace: 0 } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_SRV,
            Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: 1, RegisterSpace: 0 } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
    ];
    let rd = D3D12_ROOT_SIGNATURE_DESC { NumParameters: 4, pParameters: par.as_ptr(), ..Default::default() };
    let mut fb = None;
    D3D12SerializeRootSignature(&rd, D3D_ROOT_SIGNATURE_VERSION_1, &mut fb, None)?;
    let firma: ID3D12RootSignature = dev.CreateRootSignature(0, blob(&fb.ok_or(E_FAIL)?))?;
    let pso = |cs: &ID3DBlob| {
        let mut pd = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: ManuallyDrop::new(Some(firma.clone())),
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: cs.GetBufferPointer(), BytecodeLength: cs.GetBufferSize() },
            ..Default::default()
        };
        let pso = dev.CreateComputePipelineState(&pd);
        ManuallyDrop::drop(&mut pd.pRootSignature);
        pso
    };
    let (pso, lucida) = (pso(&cs)?, pso(&cs_lucida)?);
    let coda = dev.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() })?;
    Ok(Gpu { pso, lucida, dev, coda, firma })
}
unsafe fn passa(l: &ID3D12GraphicsCommandList, r: &ID3D12Resource, da: D3D12_RESOURCE_STATES, a: D3D12_RESOURCE_STATES) {
    let mut b = [D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: ManuallyDrop::new(Some(r.clone())),
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: da,
                StateAfter: a,
            }),
        },
    }];
    l.ResourceBarrier(&b);
    ManuallyDrop::drop(&mut (*b[0].Anonymous.Transition).pResource);
}
impl Gpu {
    /// Registra i comandi con `fai`, li esegue e aspetta la fine.
    unsafe fn esegui(&self, fai: impl FnOnce(&ID3D12GraphicsCommandList) -> Result<()>) -> Result<()> {
        let al: ID3D12CommandAllocator = self.dev.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let l: ID3D12GraphicsCommandList = self.dev.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &al, None)?;
        fai(&l)?;
        l.Close()?;
        self.coda.ExecuteCommandLists(&[Some(l.cast::<ID3D12CommandList>()?)]);
        let rec: ID3D12Fence = self.dev.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let ev = CreateEventW(None, false, false, None)?;
        self.coda.Signal(&rec, 1)?;
        rec.SetEventOnCompletion(1, ev)?;
        WaitForSingleObject(ev, 5000);
        let _ = CloseHandle(ev);
        if rec.GetCompletedValue() == 1 {
            Ok(())
        } else {
            // la scheda video potrebbe usarli ancora: meglio non liberarli
            std::mem::forget((al, l));
            scrivi(&format!("[tinta] la scheda video non ha finito: {:?}", self.dev.GetDeviceRemovedReason()));
            Err(E_FAIL.into())
        }
    }
}

/// Quello che c'era in un foglio del gioco prima di `metti_pezzi`: tiene vivo il foglio, che cosi' non cambia indirizzo.
pub struct Tolti {
    foglio: ID3D12Resource,
    copia: ID3D12Resource,
    dove: Vec<[u32; 2]>,
    pezzo: [u32; 2],
}
unsafe impl Send for Tolti {}
/// Mette pezzi quadrati, in BC7, sopra un foglio di icone del gioco (`misure`), negli angoli `dove`. Restituisce quello che
/// c'era prima, da ridare a `rimetti`.
pub fn metti_pezzi(r: usize, misure: [u32; 2], dove: &[[u32; 2]], lato: u32, blocchi: &[&[u8]]) -> std::result::Result<Tolti, String> {
    const BC7: [DXGI_FORMAT; 3] = [DXGI_FORMAT_BC7_TYPELESS, DXGI_FORMAT_BC7_UNORM, DXGI_FORMAT_BC7_UNORM_SRGB];
    unsafe { posa(r, misure, &BC7, dove, [lato; 2], blocchi, true) }.map_err(|x| x.to_string())?.and_then(|t| t.ok_or("copia mancante".into()))
}
/// Mette un pezzo solo, anche non quadrato, in BC7.
pub fn metti_pezzo(r: usize, misure: [u32; 2], dove: [u32; 2], pezzo: [u32; 2], blocchi: &[u8]) -> std::result::Result<(), String> {
    const BC7: [DXGI_FORMAT; 3] = [DXGI_FORMAT_BC7_TYPELESS, DXGI_FORMAT_BC7_UNORM, DXGI_FORMAT_BC7_UNORM_SRGB];
    unsafe { posa(r, misure, &BC7, &[dove], pezzo, &[blocchi], false) }.map_err(|x| x.to_string())?.map(|_| ())
}
/// Riempie tutto un foglio del gioco, in BC7.
pub fn metti_foglio(r: usize, misure: [u32; 2], blocchi: &[u8]) -> std::result::Result<(), String> {
    const BC7: [DXGI_FORMAT; 3] = [DXGI_FORMAT_BC7_TYPELESS, DXGI_FORMAT_BC7_UNORM, DXGI_FORMAT_BC7_UNORM_SRGB];
    unsafe { posa(r, misure, &BC7, &[[0, 0]], misure, &[blocchi], false) }.map_err(|x| x.to_string())?.map(|_| ())
}
/// Come `metti_foglio`, ma restituisce quello che c'era prima, da ridare a `rimetti`.
pub fn cambia_foglio(r: usize, misure: [u32; 2], blocchi: &[u8]) -> std::result::Result<Tolti, String> {
    const BC7: [DXGI_FORMAT; 3] = [DXGI_FORMAT_BC7_TYPELESS, DXGI_FORMAT_BC7_UNORM, DXGI_FORMAT_BC7_UNORM_SRGB];
    unsafe { posa(r, misure, &BC7, &[[0, 0]], misure, &[blocchi], true) }.map_err(|x| x.to_string())?.and_then(|t| t.ok_or("copia mancante".into()))
}
pub fn rimetti(t: Tolti) -> std::result::Result<(), String> {
    unsafe { ridai(&t) }.map_err(|x| {
        // la scheda video potrebbe leggerla ancora
        std::mem::forget(t);
        x.to_string()
    })
}
/// Come sta un pezzo dentro un buffer: righe allineate a 256 byte, pezzi a 512.
fn impronta(formato: DXGI_FORMAT, [w, h]: [u32; 2], k: usize) -> (D3D12_PLACED_SUBRESOURCE_FOOTPRINT, u64) {
    let riga = (w * 4).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
    let lungo = ((riga * h / 4) as u64).next_multiple_of(D3D12_TEXTURE_DATA_PLACEMENT_ALIGNMENT as u64);
    (D3D12_PLACED_SUBRESOURCE_FOOTPRINT { Offset: lungo * k as u64, Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: formato, Width: w, Height: h, Depth: 1, RowPitch: riga } }, lungo)
}
unsafe fn buffer(dev: &ID3D12Device, tipo: D3D12_HEAP_TYPE, stato: D3D12_RESOURCE_STATES, lungo: u64) -> Result<ID3D12Resource> {
    let db = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_BUFFER, Width: lungo, Height: 1, DepthOrArraySize: 1, MipLevels: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ..Default::default() };
    let mut buf: Option<ID3D12Resource> = None;
    dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: tipo, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &db, stato, None, &mut buf)?;
    buf.ok_or(E_FAIL.into())
}
/// Un pezzo fra il foglio (all'angolo dato) e il buffer, in un verso o nell'altro.
unsafe fn sposta(l: &ID3D12GraphicsCommandList, foglio: &ID3D12Resource, [x, y]: [u32; 2], buf: &ID3D12Resource, f: D3D12_PLACED_SUBRESOURCE_FOOTPRINT, nel_foglio: bool) {
    let mut b = D3D12_TEXTURE_COPY_LOCATION { pResource: ManuallyDrop::new(Some(buf.clone())), Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: f } };
    let mut t = D3D12_TEXTURE_COPY_LOCATION { pResource: ManuallyDrop::new(Some(foglio.clone())), Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 } };
    if nel_foglio {
        l.CopyTextureRegion(&t, x, y, 0, &b, None);
    } else {
        l.CopyTextureRegion(&b, 0, 0, 0, &t, Some(&D3D12_BOX { left: x, top: y, front: 0, right: x + f.Footprint.Width, bottom: y + f.Footprint.Height, back: 1 }));
    }
    ManuallyDrop::drop(&mut b.pResource);
    ManuallyDrop::drop(&mut t.pResource);
}
unsafe fn posa(r: usize, [w, h]: [u32; 2], formati: &[DXGI_FORMAT], dove: &[[u32; 2]], pezzo: [u32; 2], blocchi: &[&[u8]], tieni: bool) -> Result<std::result::Result<Option<Tolti>, String>> {
    let p = r as *mut c_void;
    let res = ID3D12Resource::from_raw_borrowed(&p).ok_or(E_FAIL)?.clone();
    let d = res.GetDesc();
    let riga = (pezzo[0] * 4) as usize;
    let dentro = dove.iter().all(|q| q.iter().zip(pezzo).zip([w, h]).all(|((a, l), m)| a % 4 == 0 && l % 4 == 0 && a + l <= m));
    let interi = blocchi.len() == dove.len() && blocchi.iter().all(|b| b.len() == riga * (pezzo[1] / 4) as usize);
    if !formati.contains(&d.Format) || (d.Width, d.Height, d.MipLevels, d.DepthOrArraySize) != (w as u64, h, 1, 1) || d.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || !dentro || !interi {
        return Ok(Err(format!("texture diversa dal previsto: {}x{} mip {} formato {}", d.Width, d.Height, d.MipLevels, d.Format.0)));
    }
    let mut g = GPU.lock().unwrap();
    if g.is_none() {
        let mut dev: Option<ID3D12Device> = None;
        res.GetDevice(&mut dev)?;
        *g = Some(crea_gpu(dev.ok_or(E_FAIL)?)?);
    }
    let g = g.as_ref().unwrap();
    let lungo = impronta(d.Format, pezzo, 0).1 * dove.len() as u64;
    let buf = buffer(&g.dev, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ, lungo)?;
    let prima = if tieni { Some(buffer(&g.dev, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON, lungo)?) } else { None };
    let mut dati = std::ptr::null_mut();
    buf.Map(0, None, Some(&mut dati))?;
    for (k, b) in blocchi.iter().enumerate() {
        let f = impronta(d.Format, pezzo, k).0;
        for (i, x) in b.chunks_exact(riga).enumerate() {
            std::ptr::copy_nonoverlapping(x.as_ptr(), (dati as *mut u8).add(f.Offset as usize + i * f.Footprint.RowPitch as usize), riga);
        }
    }
    buf.Unmap(0, None);
    let esito = g.esegui(|l| {
        let mut stato = LETTURA;
        if let Some(prima) = &prima {
            passa(l, &res, stato, D3D12_RESOURCE_STATE_COPY_SOURCE);
            stato = D3D12_RESOURCE_STATE_COPY_SOURCE;
            for (k, q) in dove.iter().enumerate() {
                sposta(l, &res, *q, prima, impronta(d.Format, pezzo, k).0, false);
            }
        }
        passa(l, &res, stato, D3D12_RESOURCE_STATE_COPY_DEST);
        for (k, q) in dove.iter().enumerate() {
            sposta(l, &res, *q, &buf, impronta(d.Format, pezzo, k).0, true);
        }
        passa(l, &res, D3D12_RESOURCE_STATE_COPY_DEST, LETTURA);
        Ok(())
    });
    if let Err(x) = esito {
        // la scheda video potrebbe leggerli ancora
        std::mem::forget((buf, prima));
        return Err(x);
    }
    Ok(Ok(prima.map(|copia| Tolti { foglio: res, copia, dove: dove.to_vec(), pezzo })))
}
unsafe fn ridai(t: &Tolti) -> Result<()> {
    let g = GPU.lock().unwrap();
    let formato = t.foglio.GetDesc().Format;
    g.as_ref().ok_or(E_FAIL)?.esegui(|l| {
        passa(l, &t.foglio, LETTURA, D3D12_RESOURCE_STATE_COPY_DEST);
        for (k, q) in t.dove.iter().enumerate() {
            sposta(l, &t.foglio, *q, &t.copia, impronta(formato, t.pezzo, k).0, true);
        }
        passa(l, &t.foglio, D3D12_RESOURCE_STATE_COPY_DEST, LETTURA);
        Ok(())
    })
}

/// Fino a quattro rettangoli coi colori dei compagni: x, y iniziali e finali.
pub type Zone = [[u32; 4]; 4];
/// Fino a cinque rettangoli da non toccare.
pub type Ferme = [[u32; 4]; 5];
/// Quanti numeri si passano allo shader (Dati in colora.hlsl): il limite di DirectX e' 64, compresi i cinque dei tre buffer.
const COSTANTI: usize = 52;
pub fn ricolora(r: usize, l: &Lavoro) -> std::result::Result<(), String> {
    match unsafe { lavora(r, l) } {
        Ok(x) if x.contains("non gestit") => Err(x),
        Ok(_) => Ok(()),
        Err(x) => Err(x.to_string()),
    }
}
/// La tinta che prende un'ombra del pezzo, come la calcola lo shader (colora): serve dove questa skin ha un altro colore.
fn come_ombra(c: [f32; 3], t: Rgb, b: [f32; 3]) -> ([f32; 3], f32) {
    let ([tx, ty, tz], a) = (lab(t), vivo(t));
    let tx = tx.max(0.02);
    let d = (c[0] - b[0]) * (tx / b[0].max(0.02)).powf(if tx < b[0] { 0.7 } else { 0.3 });
    let posto = if d > 0.0 { (a + (1.0 - a) * 0.3 - tx).max(0.02) } else { tx };
    let l = tx + d.signum() * posto * (1.0 - (-d.abs() / posto).exp());
    ([l, ty * l / tx, tz * l / tx], a)
}
/// Dove comincia la mappa delle zone nei dati per lo shader: prima ci sono le tinte e i colori di partenza di 16 zone.
const MAPPA: usize = 16 * zone::PER_ZONA * 32;
/// Tinte, colori dominanti e mappa delle zone, come li legge lo shader. Il numero dice allo shader come usarli.
fn dati_zone(l: &Lavoro) -> (u32, Vec<u8>) {
    // sempre intero: lo shader puo' leggere la mappa anche quando non la usa, e fuori dal buffer la scheda video si blocca
    let mut v = vec![0u8; MAPPA + zone::LATO * zone::LATO];
    let Lavoro::Skin(nome, tinte) = l else { return (1, v) };
    let t = zone::di(nome);
    let quattro = |v: &mut [u8], o: usize, c: [f32; 3], a: f32| {
        for (i, x) in c.into_iter().chain([a]).enumerate() {
            v[o + i * 4..][..4].copy_from_slice(&x.to_le_bytes());
        }
    };
    // le luci: l'aquila e le rune
    if crate::parti::aquila(nome) || crate::parti::luminosa(nome) {
        if let Some(c) = tinte.first().copied().flatten() {
            quattro(&mut v, 0, c.map(|x| x as f32 / 255.0), 1.0);
        }
        return (3, v);
    }
    for i in 0..16 * zone::PER_ZONA {
        let z = t.and_then(|t| t.zone.get(i / zone::PER_ZONA));
        // certi materiali schiariscono la texture anche tre volte: senza compenso un oro diventa giallo acceso
        // e la stessa tinta cambia tono da un pezzo all'altro
        let k = z.map_or(1.0, |z| (1.5 / z.forza).min(1.0).cbrt());
        if let Some(c) = tinte.get(i).copied().flatten() {
            quattro(&mut v, i * 16, lab(c).map(|x| x * k), vivo(c) * k);
        }
        // fodera bianca invece che nera: la tinta e' quella che avrebbe il nero nella skin di base
        if let Some((nero, z)) = z.and_then(|z| Some((z.dettagli.get((i % zone::PER_ZONA).checked_sub(1)?)?.as_ref()?.come?, z))) {
            if let (Some(c), Some(b)) = (tinte.get(i - i % zone::PER_ZONA).copied().flatten(), z.medio) {
                let (c, a) = come_ombra(lab(nero), c, lab(b));
                quattro(&mut v, i * 16, c.map(|x| x * k), a * k);
            }
        }
        // 1 = colore di partenza con una tinta sua, 2 = segue il pezzo, 3 e 4 = segue il primo o il secondo dettaglio
        let base = z.and_then(|z| match i % zone::PER_ZONA {
            0 => z.medio.map(|c| (c, 1.0)),
            j => z.dettagli[j - 1].map(|d| (d.colore, d.segue.filter(|_| d.come.is_none() && tinte.get(i).copied().flatten().is_none()).map_or(1.0, |k| 2.0 + k as f32))),
        });
        if let Some((c, a)) = base {
            // un quarto in piu' = stoffa o cuoio, dove fili chiari e usura non prendono la tinta
            let stoffa = z.is_some_and(|z| matches!(z.gruppo, 'V' | 'C'));
            quattro(&mut v, MAPPA / 2 + i * 16, lab(c), if stoffa { a + 0.25 } else { a });
        }
    }
    if let Some(p) = t.and_then(|t| t.pesi()) {
        v.truncate(MAPPA);
        v.extend(p);
        return (4, v);
    }
    match t.filter(|_| tinte.len() > zone::PER_ZONA).and_then(|t| t.mappa()) {
        Some(m) => {
            v[MAPPA..].copy_from_slice(&m);
            (2, v)
        }
        None => (0, v),
    }
}
/// Quanto dev'essere lucido ogni punto di una texture dei rilievi: un byte, 128 = com'era.
fn dati_lucidi(nome: &str, t: &[Option<Rgb>]) -> Vec<u8> {
    const N: usize = zone::LATO * zone::LATO;
    let v = |i: usize| t.get(i).copied().flatten().map_or(128, |c| c[0]);
    let z = crate::parti::di_colore(nome).and_then(|a| zone::di(&a));
    if let Some(p) = z.and_then(|z| z.pesi()) {
        // senza bordi netti (la bestia): ogni zona conta quanto pesa in quel punto
        return (0..N).map(|i| (128 + (0..p.len() / N).map(|k| p[k * N + i] as i32 * (v(k) as i32 - 128)).sum::<i32>() / 255).clamp(0, 255) as u8).collect();
    }
    z.and_then(|z| z.mappa()).map_or_else(|| vec![v(0); N], |m| m.into_iter().map(|k| v(k as usize)).collect())
}
unsafe fn lavora(r: usize, lavoro: &Lavoro) -> Result<String> {
    let p = r as *mut c_void;
    let res = ID3D12Resource::from_raw_borrowed(&p).ok_or(E_FAIL)?.clone();
    let d = res.GetDesc();
    let (vista, bc1) = match d.Format {
        DXGI_FORMAT_BC7_TYPELESS | DXGI_FORMAT_BC7_UNORM | DXGI_FORMAT_BC7_UNORM_SRGB => (DXGI_FORMAT_BC7_UNORM, false),
        DXGI_FORMAT_BC1_TYPELESS | DXGI_FORMAT_BC1_UNORM | DXGI_FORMAT_BC1_UNORM_SRGB => (DXGI_FORMAT_BC1_UNORM, true),
        x => return Ok(format!("formato {} non gestito, {}x{}", x.0, d.Width, d.Height)),
    };
    let info = format!("{}x{} mip {} formato {}", d.Width, d.Height, d.MipLevels, d.Format.0);
    if d.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || d.DepthOrArraySize != 1 {
        return Ok(info + " non gestita");
    }
    let mut g = GPU.lock().unwrap();
    if g.is_none() {
        let mut dev: Option<ID3D12Device> = None;
        res.GetDevice(&mut dev)?;
        *g = Some(crea_gpu(dev.ok_or(E_FAIL)?)?);
    }
    let g = g.as_ref().unwrap();
    let locale = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut mappa = ORIGINALI.lock().unwrap();
    let mappa = mappa.get_or_insert_with(HashMap::new);
    if !mappa.contains_key(&r) {
        let mut dc = d;
        dc.Alignment = 0;
        dc.Flags = D3D12_RESOURCE_FLAG_NONE;
        let mut c: Option<ID3D12Resource> = None;
        g.dev.CreateCommittedResource(&locale, D3D12_HEAP_FLAG_NONE, &dc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut c)?;
        let c = c.ok_or(E_FAIL)?;
        let esito = g.esegui(|l| {
            passa(l, &res, LETTURA, D3D12_RESOURCE_STATE_COPY_SOURCE);
            l.CopyResource(&c, &res);
            passa(l, &res, D3D12_RESOURCE_STATE_COPY_SOURCE, LETTURA);
            passa(l, &c, D3D12_RESOURCE_STATE_COPY_DEST, LETTURA);
            Ok(())
        });
        if let Err(x) = esito {
            // la scheda video potrebbe scriverci ancora
            std::mem::forget(c);
            return Err(x);
        }
        mappa.insert(r, Copia(c, res.clone()));
        TENUTE.lock().unwrap().insert(r);
    }
    let orig = &mappa[&r].0;
    let (mut compagni, mut dove_amici) = ([0u32; 3], Zone::default());
    let (tinta, ferme) = match lavoro {
        Lavoro::Interfaccia(c, z, a, d) => {
            compagni = a.map(|c| c.map_or(0, |c| u32::from_be_bytes([1, c[0], c[1], c[2]])));
            dove_amici = *d;
            let v = c.unwrap_or_default().map(|x| x as f32 / 255.0);
            ([v[0], v[1], v[2], c.is_some() as u32 as f32], *z)
        }
        _ => ([0.0; 4], Ferme::default()),
    };
    if let Lavoro::Originale = lavoro {
        g.esegui(|l| {
            passa(l, orig, LETTURA, D3D12_RESOURCE_STATE_COPY_SOURCE);
            passa(l, &res, LETTURA, D3D12_RESOURCE_STATE_COPY_DEST);
            l.CopyResource(&res, orig);
            passa(l, &res, D3D12_RESOURCE_STATE_COPY_DEST, LETTURA);
            passa(l, orig, D3D12_RESOURCE_STATE_COPY_SOURCE, LETTURA);
            Ok(())
        })?;
        return Ok(info + " originale");
    }
    let lucida = match lavoro {
        Lavoro::Skin(nome, t) if crate::parti::di_colore(nome).is_some() => Some(dati_lucidi(nome, t)),
        _ => None,
    };
    if lucida.is_some() && bc1 {
        return Ok(info + " non gestita");
    }
    let di_lucida = lucida.is_some();
    let (modo, dati) = lucida.map_or_else(|| dati_zone(lavoro), |d| (0, d));
    let extra = match lavoro {
        _ if di_lucida => 0,
        // quante zone ha la bestia
        _ if modo == 4 => ((dati.len() - MAPPA) / (zone::LATO * zone::LATO)) as u32,
        // quale zona e' il sangue, contando da 1
        Lavoro::Skin(nome, _) if modo != 3 => zone::di(nome).and_then(|t| t.sangue()).map_or(0, |i| i as u32 + 1),
        _ => 0,
    };
    let n = d.MipLevels as usize;
    let mut piante = vec![D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(); n];
    let mut tot = 0u64;
    g.dev.GetCopyableFootprints(&d, 0, n as u32, 0, Some(piante.as_mut_ptr()), None, None, Some(&mut tot));
    let db = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: (tot + 255) & !255,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let mut buf: Option<ID3D12Resource> = None;
    g.dev.CreateCommittedResource(&locale, D3D12_HEAP_FLAG_NONE, &db, D3D12_RESOURCE_STATE_COMMON, None, &mut buf)?;
    let buf = buf.ok_or(E_FAIL)?;
    let carico = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
    let dz = D3D12_RESOURCE_DESC { Width: dati.len() as u64, Flags: D3D12_RESOURCE_FLAG_NONE, ..db };
    let mut zone: Option<ID3D12Resource> = None;
    g.dev.CreateCommittedResource(&carico, D3D12_HEAP_FLAG_NONE, &dz, D3D12_RESOURCE_STATE_GENERIC_READ, None, &mut zone)?;
    let zone = zone.ok_or(E_FAIL)?;
    let mut dove = std::ptr::null_mut();
    zone.Map(0, None, Some(&mut dove))?;
    std::ptr::copy_nonoverlapping(dati.as_ptr(), dove as *mut u8, dati.len());
    zone.Unmap(0, None);
    let heap: ID3D12DescriptorHeap = g.dev.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
        Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
        NumDescriptors: 1,
        Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
        NodeMask: 0,
    })?;
    let sv = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: vista,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: n as u32, ..Default::default() } },
    };
    g.dev.CreateShaderResourceView(orig, Some(&sv), heap.GetCPUDescriptorHandleForHeapStart());
    // un livello della texture, fra la risorsa e il buffer
    let copia = |l: &ID3D12GraphicsCommandList, tex: &ID3D12Resource, m: usize, verso_buffer: bool| {
        let mut b = D3D12_TEXTURE_COPY_LOCATION {
            pResource: ManuallyDrop::new(Some(buf.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: piante[m] },
        };
        let mut t = D3D12_TEXTURE_COPY_LOCATION {
            pResource: ManuallyDrop::new(Some(tex.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: m as u32 },
        };
        if verso_buffer { l.CopyTextureRegion(&b, 0, 0, 0, &t, None) } else { l.CopyTextureRegion(&t, 0, 0, 0, &b, None) }
        ManuallyDrop::drop(&mut b.pResource);
        ManuallyDrop::drop(&mut t.pResource);
    };
    let esito = g.esegui(|l| {
        if di_lucida {
            // qui servono i blocchi cosi' come sono, non i colori
            passa(l, &buf, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST);
            passa(l, orig, LETTURA, D3D12_RESOURCE_STATE_COPY_SOURCE);
            (0..n).for_each(|m| copia(l, orig, m, true));
            passa(l, orig, D3D12_RESOURCE_STATE_COPY_SOURCE, LETTURA);
            passa(l, &buf, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        } else {
            passa(l, &buf, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        }
        l.SetDescriptorHeaps(&[Some(heap.clone())]);
        l.SetComputeRootSignature(&g.firma);
        l.SetPipelineState(if di_lucida { &g.lucida } else { &g.pso });
        l.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
        l.SetComputeRootUnorderedAccessView(2, buf.GetGPUVirtualAddress());
        l.SetComputeRootShaderResourceView(3, zone.GetGPUVirtualAddress());
        for (m, f) in piante.iter().enumerate() {
            let (w, h) = ((d.Width as u32 >> m).max(1), (d.Height >> m).max(1));
            let mut k = vec![m as u32, w, h, f.Offset as u32, f.Footprint.RowPitch, bc1 as u32, n as u32 - 1, modo, tinta[0].to_bits(), tinta[1].to_bits(), tinta[2].to_bits(), tinta[3].to_bits()];
            k.extend(ferme.iter().chain(&dove_amici).flatten());
            k.extend([compagni[0], compagni[1], compagni[2], extra]);
            assert_eq!(k.len(), COSTANTI);
            l.SetComputeRoot32BitConstants(0, COSTANTI as u32, k.as_ptr() as _, 0);
            l.Dispatch(w.div_ceil(4).div_ceil(8), h.div_ceil(4).div_ceil(8), 1);
        }
        passa(l, &buf, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE);
        passa(l, &res, LETTURA, D3D12_RESOURCE_STATE_COPY_DEST);
        (0..n).for_each(|m| copia(l, &res, m, false));
        passa(l, &res, D3D12_RESOURCE_STATE_COPY_DEST, LETTURA);
        Ok(())
    });
    if let Err(x) = esito {
        // la scheda video potrebbe usarli ancora
        std::mem::forget((buf, zone, heap));
        return Err(x);
    }
    Ok(info)
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::parti::Tinte;
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
    const PESI: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
    fn leggi_blocco(b: u128) -> [[u32; 4]; 16] {
        assert_eq!(b & 127, 64, "modo diverso da 6");
        let mut p = 7;
        let mut g = |n: u32| {
            let v = (b >> p) as u32 & ((1 << n) - 1);
            p += n;
            v
        };
        let mut e = [[0u32; 4]; 2];
        for c in 0..4 {
            e[0][c] = g(7) << 1;
            e[1][c] = g(7) << 1;
        }
        let (a, z) = (g(1), g(1));
        e[0].iter_mut().for_each(|x| *x |= a);
        e[1].iter_mut().for_each(|x| *x |= z);
        std::array::from_fn(|i| {
            let w = PESI[g(if i == 0 { 3 } else { 4 }) as usize];
            std::array::from_fn(|c| (e[0][c] * (64 - w) + e[1][c] * w + 32) >> 6)
        })
    }
    unsafe fn copia(g: &Gpu, tex: &ID3D12Resource, buf: &ID3D12Resource, carica: bool) {
        let d = tex.GetDesc();
        let mut f = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        g.dev.GetCopyableFootprints(&d, 0, 1, 0, Some(&mut f), None, None, None);
        let mut b = D3D12_TEXTURE_COPY_LOCATION { pResource: ManuallyDrop::new(Some(buf.clone())), Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: f } };
        let mut t = D3D12_TEXTURE_COPY_LOCATION { pResource: ManuallyDrop::new(Some(tex.clone())), Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 } };
        g.esegui(|l| {
            if carica { l.CopyTextureRegion(&t, 0, 0, 0, &b, None) } else { l.CopyTextureRegion(&b, 0, 0, 0, &t, None) }
            Ok(())
        }).unwrap();
        ManuallyDrop::drop(&mut b.pResource);
        ManuallyDrop::drop(&mut t.pResource);
    }
    #[test]
    fn bc7_uguale_e_tinto() {
        unsafe {
            const L: u32 = 256;
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut dev).unwrap();
            let g = crea_gpu(dev.unwrap()).unwrap();
            let td = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Width: L as u64, Height: L, DepthOrArraySize: 1, MipLevels: 9, Format: DXGI_FORMAT_BC7_UNORM_SRGB, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, ..Default::default() };
            let mut tex: Option<ID3D12Resource> = None;
            g.dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &td, D3D12_RESOURCE_STATE_COMMON, None, &mut tex).unwrap();
            let tex = tex.unwrap();
            let nb = (L / 4 * L / 4) as usize;
            let bd = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_BUFFER, Width: nb as u64 * 16, Height: 1, DepthOrArraySize: 1, MipLevels: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ..Default::default() };
            let fai = |t, s| {
                let mut b: Option<ID3D12Resource> = None;
                g.dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: t, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &bd, s, None, &mut b).unwrap();
                b.unwrap()
            };
            let (su, giu) = (fai(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ), fai(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST));
            let mut seme = 7u128;
            let blocchi: Vec<u128> = (0..nb).map(|_| {
                seme = seme.wrapping_mul(0x2360ED051FC65DA44385DF649FCCF645).wrapping_add(0x5851F42D4C957F2D14057B7EF767814F);
                let r = seme ^ (seme >> 61);
                (r & !127 & !(1 << 127)) | 64
            }).collect();
            let mut p = std::ptr::null_mut();
            su.Map(0, None, Some(&mut p)).unwrap();
            std::ptr::copy_nonoverlapping(blocchi.as_ptr() as *const u8, p as *mut u8, nb * 16);
            su.Unmap(0, None);
            copia(&g, &tex, &su, true);
            let esito = |l: Lavoro| {
                println!("{}", lavora(tex.as_raw() as usize, &l).unwrap());
                copia(&g, &tex, &giu, false);
                let mut p = std::ptr::null_mut();
                giu.Map(0, None, Some(&mut p)).unwrap();
                let v = std::slice::from_raw_parts(p as *const u128, nb).to_vec();
                giu.Unmap(0, None);
                v
            };
            let v = esito(Lavoro::Skin("BD_X_a".into(), vec![None]));
            let (mut som, mut max) = (0u64, 0);
            for (a, b) in blocchi.iter().zip(&v) {
                for (x, y) in leggi_blocco(*a).iter().zip(leggi_blocco(*b)) {
                    for c in 0..4 { let e = x[c].abs_diff(y[c]); som += e as u64; max = max.max(e); }
                }
            }
            let medio = som as f64 / (nb * 64) as f64;
            println!("forza 0: errore medio {medio:.2}, massimo {max}");
            assert!(medio < 4.0);
            assert!(esito(Lavoro::Originale) == blocchi, "originale non ripristinato");
            let r = tex.as_raw() as usize;
            assert!(!libera().contains(&r), "ancora usata");
            // zone vere: cuoio con ricami blu; si tinge di verde solo il cuoio e i ricami restano blu
            let unito = |c: [u32; 3]| {
                let (mut b, mut p) = (64u128, 7);
                for x in [c[0], c[0], c[1], c[1], c[2], c[2], 255, 255] {
                    b |= ((x >> 1) as u128) << p;
                    p += 7;
                }
                b
            };
            let t = zone::di("BD_M_5000_a").unwrap();
            let ricamo = t.zone.iter().find(|z| z.nome == "Guanti").unwrap().dettagli[0].filter(|d| !d.ombra).map(|d| d.colore.map(|x| x as u32));
            let k = t.zone.iter().position(|z| z.nome == "Guanti").unwrap();
            let cuoio = t.zone[k].medio.unwrap().map(|x| x as u32);
            let fondo: Vec<u128> = (0..nb).map(|i| unito(if i % 5 == 0 { ricamo.unwrap_or([50, 70, 180]) } else { cuoio })).collect();
            drop(tex);
            assert!(libera().contains(&r), "non liberata");
            let mut tex: Option<ID3D12Resource> = None;
            g.dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &td, D3D12_RESOURCE_STATE_COMMON, None, &mut tex).unwrap();
            let tex = tex.unwrap();
            let mut p = std::ptr::null_mut();
            su.Map(0, None, Some(&mut p)).unwrap();
            std::ptr::copy_nonoverlapping(fondo.as_ptr() as *const u8, p as *mut u8, nb * 16);
            su.Unmap(0, None);
            copia(&g, &tex, &su, true);
            let mut tinte = vec![None; t.zone.len() * zone::PER_ZONA];
            tinte[k * zone::PER_ZONA] = Some([20, 200, 20]);
            lavora(tex.as_raw() as usize, &Lavoro::Skin("BD_M_5000_a".into(), tinte)).unwrap();
            copia(&g, &tex, &giu, false);
            let mut p = std::ptr::null_mut();
            giu.Map(0, None, Some(&mut p)).unwrap();
            let v = std::slice::from_raw_parts(p as *const u128, nb).to_vec();
            giu.Unmap(0, None);
            let (m, lato) = (t.mappa().unwrap(), L as usize / 4);
            let (mut dentro, mut fuori) = (0, 0);
            for i in 0..nb {
                let (x, y) = (i % lato * 8, i / lato * 8);
                let q: Vec<u8> = (0..64).map(|j| m[(y + j / 8) * zone::LATO + x + j % 8]).collect();
                if q.iter().all(|z| *z as usize != k) {
                    fuori += 1;
                    assert!(leggi_blocco(v[i])[5].iter().zip(leggi_blocco(fondo[i])[5]).all(|(a, b)| a.abs_diff(b) < 6), "zona non scelta cambiata");
                } else if q.iter().all(|z| *z as usize == k) {
                    dentro += 1;
                    let c = leggi_blocco(v[i])[5];
                    assert!(match ricamo {
                        // un dettaglio riconosciuto e non scelto resta com'era; un ricamo che nessuno ha riconosciuto segue la luce
                        // del pezzo ma resta blu, perche' sul cuoio la tinta prende solo dove c'era quella del cuoio
                        Some(r) if i % 5 == 0 => (0..3).all(|j| r[j].abs_diff(c[j]) < 30),
                        None if i % 5 == 0 => c[2] > c[1] + 40 && c[2] > c[0] + 40,
                        _ => c[1] > c[0] + 40 && c[1] > c[2] + 40,
                    }, "{i}: {c:?}");
                }
            }
            assert!(dentro > 20 && fuori > 50, "{dentro} {fuori}");
            drop(tex);
            libera();
        }
    }
    unsafe fn texture(dev: &ID3D12Device, [w, h]: [u32; 2], formato: DXGI_FORMAT) -> ID3D12Resource {
        let td = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Width: w as u64, Height: h, DepthOrArraySize: 1, MipLevels: 1, Format: formato, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, ..Default::default() };
        let mut tex: Option<ID3D12Resource> = None;
        dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &td, LETTURA, None, &mut tex).unwrap();
        tex.unwrap()
    }
    /// I blocchi di tutta la texture, riga per riga.
    unsafe fn rileggi(g: &Gpu, tex: &ID3D12Resource) -> Vec<u8> {
        let d = tex.GetDesc();
        let (f, lungo) = impronta(d.Format, [d.Width as u32, d.Height], 0);
        let giu = buffer(&g.dev, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST, lungo).unwrap();
        g.esegui(|l| {
            passa(l, tex, LETTURA, D3D12_RESOURCE_STATE_COPY_SOURCE);
            sposta(l, tex, [0, 0], &giu, f, false);
            passa(l, tex, D3D12_RESOURCE_STATE_COPY_SOURCE, LETTURA);
            Ok(())
        }).unwrap();
        let mut p = std::ptr::null_mut();
        giu.Map(0, None, Some(&mut p)).unwrap();
        let v = std::slice::from_raw_parts(p as *const u8, lungo as usize).chunks(f.Footprint.RowPitch as usize).take(d.Height as usize / 4).flat_map(|r| r[..d.Width as usize * 4].to_vec()).collect();
        giu.Unmap(0, None);
        v
    }
    fn a_caso(n: u32, k: usize) -> Vec<u8> {
        (0..n as usize).map(|i| (i * k + i / 251) as u8).collect()
    }
    /// Un foglio tutto blu: diventa rosso, tranne nei rettangoli da salvare, dal primo al quinto.
    #[test]
    fn rettangoli_salvati() {
        unsafe {
            const M: [u32; 2] = [256, 128];
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut dev).unwrap();
            let dev = dev.unwrap();
            let tex = texture(&dev, M, DXGI_FORMAT_BC7_UNORM);
            let r = tex.as_raw() as usize;
            let (mut blu, mut p) = (64u128, 7);
            for x in [40, 40, 90, 90, 220, 220, 255, 255u32] {
                blu |= ((x >> 1) as u128) << p;
                p += 7;
            }
            let mezzo = blu.to_le_bytes().repeat((M[1] * M[1] / 16) as usize);
            let _tolti = metti_pezzi(r, M, &[[0, 0], [M[1], 0]], M[1], &[&mezzo, &mezzo]).unwrap();
            let salvi: Ferme = std::array::from_fn(|k| [k as u32 * 48, 16 * k as u32, k as u32 * 48 + 32, 16 * k as u32 + 24]);
            lavora(r, &Lavoro::Interfaccia(Some([220, 30, 30]), salvi, [None; 3], Zone::default())).unwrap();
            let v = rileggi(&crea_gpu(dev).unwrap(), &tex);
            for (i, b) in v.chunks(16).enumerate() {
                let (x, y) = (i as u32 % (M[0] / 4) * 4, i as u32 / (M[0] / 4) * 4);
                let c = leggi_blocco(u128::from_le_bytes(b.try_into().unwrap()))[5];
                let salvo = salvi.iter().any(|s| (s[0]..s[2]).contains(&x) && (s[1]..s[3]).contains(&y));
                assert!(if salvo { c[2] > 200 && c[0] < 60 } else { c[0] > c[2] + 60 }, "{x} {y} {salvo}: {c:?}");
            }
            drop(tex);
            libera();
        }
    }
    /// Con tutte le palette dell'interfaccia cio' che e' trasparente resta tale, e i bagliori appena visibili non cambiano forza: sugli
    /// sfondi quasi neri dei caricamenti anche 1 su 255 in piu' disegnava un riquadro attorno all'aquila.
    #[test]
    fn vuoto_resta_vuoto() {
        unsafe {
            const M: [u32; 2] = [128, 128];
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut dev).unwrap();
            let dev = dev.unwrap();
            let tex = texture(&dev, M, DXGI_FORMAT_BC7_UNORM);
            let r = tex.as_raw() as usize;
            let blocchi: Vec<u8> = (0..M[0] * M[1] / 16).flat_map(|i| {
                // tre tipi: tutto vuoto, appena visibile, sfumato dal vuoto; azzurri, blu e grigi sempre diversi
                let (da, a) = [(0, 0), (1 + i / 3 % 4, 1 + i / 3 % 4), (0, 20)][i as usize % 3];
                let (mut b, mut p) = (64u128, 7);
                for x in [i * 7 % 60, i * 7 % 60, 20 + i * 11 % 70, 20 + i * 11 % 70, 40 + i * 13 % 88, 40 + i * 13 % 88, da, a] {
                    b |= (x as u128) << p;
                    p += 7;
                }
                // i 16 passi della sfumatura
                b |= (0..16u128).fold(0, |v, k| v | k << if k == 0 { 65 } else { 64 + 4 * k });
                b.to_le_bytes()
            }).collect();
            let _tolti = metti_pezzi(r, M, &[[0, 0]], M[0], &[&blocchi]).unwrap();
            let g = crea_gpu(dev).unwrap();
            for (nome, a, b) in crate::ui::VARIANTI {
                for t in [a, b] {
                    lavora(r, &Lavoro::Interfaccia(Some(t), Ferme::default(), [None; 3], Zone::default())).unwrap();
                    for (i, (b, prima)) in rileggi(&g, &tex).chunks(16).zip(blocchi.chunks(16)).enumerate() {
                        let [dopo, prima] = [b, prima].map(|b| leggi_blocco(u128::from_le_bytes(b.try_into().unwrap())));
                        let scarto = dopo.iter().zip(&prima).map(|(d, p)| d[3].abs_diff(p[3])).max().unwrap();
                        assert!(scarto <= if i % 3 == 2 { 2 } else { 0 }, "{nome} {t:?}, blocco {i}: {prima:?} -> {dopo:?}");
                    }
                }
            }
            drop(tex);
            libera();
        }
    }
    /// Gli emblemi stanno nel foglio solo finche' servono: il resto non cambia, e dopo torna tutto com'era.
    #[test]
    fn pezzi_messi_e_tolti() {
        unsafe {
            const M: [u32; 2] = [1024, 512];
            const L: u32 = 332;
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut dev).unwrap();
            let dev = dev.unwrap();
            let tex = texture(&dev, M, DXGI_FORMAT_BC7_UNORM);
            let r = tex.as_raw() as usize;
            let g = crea_gpu(dev).unwrap();
            let vecchi = rileggi(&g, &tex);
            let (a, b) = (a_caso(L * L, 3), a_caso(L * L, 5));
            let dove = [[4, 8], [692, 180]];
            assert!(metti_pezzi(r, M, &[[4, 8], [696, 180]], L, &[&a, &b]).is_err(), "esce dal foglio");
            assert!(metti_pezzi(r, M, &dove, L, &[&a]).is_err());
            let tolti = metti_pezzi(r, M, &dove, L, &[&a, &b]).unwrap();
            let mut atteso = vecchi.clone();
            for (q, p) in dove.iter().zip([&a, &b]) {
                for (i, riga) in p.chunks_exact(L as usize * 4).enumerate() {
                    let da = (q[1] as usize / 4 + i) * M[0] as usize * 4 + q[0] as usize * 4;
                    atteso[da..da + riga.len()].copy_from_slice(riga);
                }
            }
            assert!(rileggi(&g, &tex) == atteso && atteso != vecchi);
            rimetti(tolti).unwrap();
            assert!(rileggi(&g, &tex) == vecchi);
        }
    }
    /// Lucidita': su blocchi a caso di tutti i modi del BC7 cambia solo il blu, verso l'opaco e verso il lucido, e i rilievi restano identici.
    #[test]
    fn lucida_solo_il_blu() {
        unsafe {
            const L: u32 = 512;
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut dev).unwrap();
            let g = crea_gpu(dev.unwrap()).unwrap();
            const DECODIFICA: &str = "Texture2D<float4> o : register(t0); RWByteAddressBuffer u : register(u0); cbuffer D : register(b0) { uint l; };
                [numthreads(8, 8, 1)] void main(uint3 i : SV_DispatchThreadID) { uint4 q = (uint4)round(saturate(o.Load(int3(i.xy, 0))) * 255); u.Store((i.y * l + i.x) * 4, q.r | q.g << 8 | q.b << 16 | q.a << 24); }";
            let mut cs = None;
            D3DCompile(DECODIFICA.as_ptr() as _, DECODIFICA.len(), PCSTR::null(), None, None, s!("main"), s!("cs_5_0"), 0, 0, &mut cs, None).unwrap();
            let cs = cs.unwrap();
            let mut pd = D3D12_COMPUTE_PIPELINE_STATE_DESC { pRootSignature: ManuallyDrop::new(Some(g.firma.clone())), CS: D3D12_SHADER_BYTECODE { pShaderBytecode: cs.GetBufferPointer(), BytecodeLength: cs.GetBufferSize() }, ..Default::default() };
            let pso: ID3D12PipelineState = g.dev.CreateComputePipelineState(&pd).unwrap();
            ManuallyDrop::drop(&mut pd.pRootSignature);
            let td = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Width: L as u64, Height: L, DepthOrArraySize: 1, MipLevels: 10, Format: DXGI_FORMAT_BC7_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, ..Default::default() };
            let mut tex: Option<ID3D12Resource> = None;
            g.dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &td, D3D12_RESOURCE_STATE_COMMON, None, &mut tex).unwrap();
            let tex = tex.unwrap();
            let punti = (L * L * 4) as u64;
            let fai = |t, s, w, f| {
                let bd = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_BUFFER, Width: w, Height: 1, DepthOrArraySize: 1, MipLevels: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, Flags: f, ..Default::default() };
                let mut b: Option<ID3D12Resource> = None;
                g.dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: t, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &bd, s, None, &mut b).unwrap();
                b.unwrap()
            };
            let nb = (L / 4 * L / 4) as usize;
            let su = fai(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ, nb as u64 * 16, D3D12_RESOURCE_FLAG_NONE);
            let giu = fai(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST, punti, D3D12_RESOURCE_FLAG_NONE);
            let buf = fai(D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON, punti, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
            let mut seme = 11u128;
            let blocchi: Vec<u128> = (0..nb).map(|i| {
                seme = seme.wrapping_mul(0x2360ED051FC65DA44385DF649FCCF645).wrapping_add(0x5851F42D4C957F2D14057B7EF767814F);
                let (r, modo) = (seme ^ (seme >> 61), i % 8);
                r & !((2u128 << modo) - 1) | 1 << modo
            }).collect();
            let mut p = std::ptr::null_mut();
            su.Map(0, None, Some(&mut p)).unwrap();
            std::ptr::copy_nonoverlapping(blocchi.as_ptr() as *const u8, p as *mut u8, nb * 16);
            su.Unmap(0, None);
            copia(&g, &tex, &su, true);
            let heap: ID3D12DescriptorHeap = g.dev.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 1, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 }).unwrap();
            g.dev.CreateShaderResourceView(&tex, None, heap.GetCPUDescriptorHandleForHeapStart());
            let guarda = || {
                g.esegui(|c| {
                    passa(c, &buf, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                    c.SetDescriptorHeaps(&[Some(heap.clone())]);
                    c.SetComputeRootSignature(&g.firma);
                    c.SetPipelineState(&pso);
                    c.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
                    c.SetComputeRootUnorderedAccessView(2, buf.GetGPUVirtualAddress());
                    c.SetComputeRoot32BitConstants(0, 1, [L].as_ptr() as _, 0);
                    c.Dispatch(L / 8, L / 8, 1);
                    passa(c, &buf, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE);
                    c.CopyResource(&giu, &buf);
                    passa(c, &buf, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COMMON);
                    Ok(())
                }).unwrap();
                let mut m = std::ptr::null_mut();
                giu.Map(0, None, Some(&mut m)).unwrap();
                let v = std::slice::from_raw_parts(m as *const [u8; 4], (L * L) as usize).to_vec();
                giu.Unmap(0, None);
                v
            };
            let prima = guarda();
            let r = tex.as_raw() as usize;
            // meta' delle zone cambia, le altre no
            let t = zone::di("BD_M_5000_a").unwrap();
            let mappa = t.mappa().unwrap();
            for v in [1u8, 64, 200, 255] {
                let quali: Tinte = (0..t.zone.len()).map(|i| (i % 2 == 0).then_some([v; 3])).collect();
                lavora(r, &Lavoro::Skin("BD_M_5000_n".into(), quali)).unwrap();
                let (dopo, s) = (guarda(), (v as f32 - 128.0) / 127.0);
                let (mut errore, mut toccati) = (0.0f32, 0);
                for (i, (a, b)) in prima.iter().zip(&dopo).enumerate() {
                    let (x, y) = (i % L as usize, i / L as usize);
                    let modo = (y / 4 * (L as usize / 4) + x / 4) % 8;
                    assert_eq!((a[0], a[1]), (b[0], b[1]), "modo {modo}: rilievo cambiato a {x} {y}");
                    // il blocco segue le zone che ha sotto: si controlla dove ce n'e' una sola
                    let q: Vec<u8> = (0..16).map(|k| mappa[(y / 4 * 4 + k / 4) * zone::LATO + x / 4 * 4 + k % 4]).collect();
                    if q.iter().any(|z| *z != q[0]) {
                        continue;
                    }
                    let blu = a[2] as f32 / 255.0;
                    let atteso = if q[0] % 2 == 1 { blu } else if s < 0.0 { blu * (1.0 + s) } else { blu + (0.7 + 0.28 * blu - blu) * s };
                    let e = (atteso * 255.0 - b[2] as f32).abs();
                    // mezzo gradino del modo (il bit in comune non si tocca) piu' gli arrotondamenti della lettura
                    assert!(e <= [9.5, 3.5, 5.5, 2.5, 5.5, 2.5, 2.5, 5.5][modo], "modo {modo} s {s:.2}: {} -> {} invece di {:.1}", a[2], b[2], atteso * 255.0);
                    errore += e;
                    toccati += (q[0] % 2 == 0) as u32;
                }
                println!("lucidita' {s:.2}: errore medio {:.2} su {toccati} punti", errore / (L * L) as f32);
                assert!(toccati > 40_000);
            }
            lavora(r, &Lavoro::Originale).unwrap();
            assert!(guarda() == prima, "originale non ripristinato");
            drop(tex);
            libera();
        }
    }
    /// Fogli veri dell'interfaccia: FOGLI = cartella con i .dds (BC7), TINTA = #RRGGBB. Scrive accanto prima e dopo, ridotti a un quarto.
    #[test]
    fn fogli_veri() {
        let Ok(dir) = std::env::var("FOGLI") else { return };
        // SKIN: colori veri con la trasparenza, ricolorati a zone come nel gioco
        let skin = std::env::var("SKIN").is_ok();
        // VERA: anche i fogli dell'interfaccia con la loro trasparenza, invece che su un fondo grigio
        let vera = skin || std::env::var("VERA").is_ok();
        let t = crate::colore::da_hex(&std::env::var("TINTA").unwrap_or("#C82020".into())).unwrap();
        const DECODIFICA: &str = "Texture2D<float4> o : register(t0); RWByteAddressBuffer u : register(u0); cbuffer D : register(b0) { uint l, a, vera; };
            [numthreads(8, 8, 1)] void main(uint3 i : SV_DispatchThreadID) { uint2 n = uint2(l, a) / 4; if (i.x >= n.x || i.y >= n.y) return;
            float4 s = 0; for (uint k = 0; k < 16; k++) { float4 c = o.Load(int3(i.xy * 4 + uint2(k & 3, k >> 2), 0)); s += float4(c.rgb * c.a, c.a); }
            s /= 16; if (vera) s.rgb /= max(s.a, 0.004); else s = float4(s.rgb + (1 - s.a) * 0.3, 1); uint4 q = (uint4)round(saturate(s) * 255); u.Store((i.y * n.x + i.x) * 4, q.r | q.g << 8 | q.b << 16 | q.a << 24); }";
        unsafe {
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut dev).unwrap();
            let mut gg = GPU.lock().unwrap();
            *gg = Some(crea_gpu(dev.unwrap()).unwrap());
            drop(gg);
            let mut cs = None;
            D3DCompile(DECODIFICA.as_ptr() as _, DECODIFICA.len(), PCSTR::null(), None, None, s!("main"), s!("cs_5_0"), 0, 0, &mut cs, None).unwrap();
            let cs = cs.unwrap();
            for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|x| x == "dds")) {
                let b = std::fs::read(f.path()).unwrap();
                let n = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
                if &b[84..88] != b"DX10" { continue; }
                let (a, l) = (n(12), n(16));
                let (tex, su, giu, buf, pso, heap);
                {
                    let gg = GPU.lock().unwrap();
                    let g = gg.as_ref().unwrap();
                    let td = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Width: l as u64, Height: a, DepthOrArraySize: 1, MipLevels: 1, Format: DXGI_FORMAT_BC7_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, ..Default::default() };
                    let mut x: Option<ID3D12Resource> = None;
                    g.dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &td, D3D12_RESOURCE_STATE_COMMON, None, &mut x).unwrap();
                    tex = x.unwrap();
                    let fai = |t, s, w: u64, fl| {
                        let bd = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_BUFFER, Width: w, Height: 1, DepthOrArraySize: 1, MipLevels: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, Flags: fl, ..Default::default() };
                        let mut x: Option<ID3D12Resource> = None;
                        g.dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: t, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &bd, s, None, &mut x).unwrap();
                        x.unwrap()
                    };
                    let mut p = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
                    let mut tot = 0;
                    g.dev.GetCopyableFootprints(&td, 0, 1, 0, Some(&mut p), None, None, Some(&mut tot));
                    let fuori = (l / 4 * (a / 4) * 4) as u64;
                    su = fai(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ, tot, D3D12_RESOURCE_FLAG_NONE);
                    giu = fai(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST, fuori, D3D12_RESOURCE_FLAG_NONE);
                    buf = fai(D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON, fuori, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
                    let mut m = std::ptr::null_mut();
                    su.Map(0, None, Some(&mut m)).unwrap();
                    for r in 0..(a / 4) as usize {
                        std::ptr::copy_nonoverlapping(b.as_ptr().add(148 + r * l as usize * 4), (m as *mut u8).add(r * p.Footprint.RowPitch as usize), l as usize * 4);
                    }
                    su.Unmap(0, None);
                    copia(g, &tex, &su, true);
                    let mut pd = D3D12_COMPUTE_PIPELINE_STATE_DESC { pRootSignature: ManuallyDrop::new(Some(g.firma.clone())), CS: D3D12_SHADER_BYTECODE { pShaderBytecode: cs.GetBufferPointer(), BytecodeLength: cs.GetBufferSize() }, ..Default::default() };
                    pso = g.dev.CreateComputePipelineState::<ID3D12PipelineState>(&pd).unwrap();
                    ManuallyDrop::drop(&mut pd.pRootSignature);
                    heap = g.dev.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 1, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 }).unwrap();
                    g.dev.CreateShaderResourceView(&tex, None, heap.GetCPUDescriptorHandleForHeapStart());
                }
                let nome = f.path().with_extension("").to_string_lossy().to_string();
                for dopo in [false, true] {
                    if dopo {
                        let n = f.path().file_stem().unwrap().to_string_lossy().to_string();
                        let l = if skin { Lavoro::Skin(n.clone(), crate::parti::tinte(&n, |k| (!k.contains('~')).then_some(t))) } else { Lavoro::Interfaccia(Some(t), crate::ui::da_salvare(&n), { let [a, b] = crate::ui::contrasto(t); [Some(a), Some(b), std::env::var("IO").ok().and_then(|x| crate::colore::da_hex(&x))] }, crate::ui::dei_compagni(&n)) };
                        lavora(tex.as_raw() as usize, &l).unwrap();
                    }
                    let gg = GPU.lock().unwrap();
                    let g = gg.as_ref().unwrap();
                    g.esegui(|c| {
                        passa(c, &buf, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                        c.SetDescriptorHeaps(&[Some(heap.clone())]);
                        c.SetComputeRootSignature(&g.firma);
                        c.SetPipelineState(&pso);
                        c.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
                        c.SetComputeRootUnorderedAccessView(2, buf.GetGPUVirtualAddress());
                        c.SetComputeRoot32BitConstants(0, 3, [l, a, vera as u32].as_ptr() as _, 0);
                        c.Dispatch((l / 4).div_ceil(8), (a / 4).div_ceil(8), 1);
                        passa(c, &buf, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE);
                        c.CopyResource(&giu, &buf);
                        passa(c, &buf, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COMMON);
                        Ok(())
                    }).unwrap();
                    let mut m = std::ptr::null_mut();
                    giu.Map(0, None, Some(&mut m)).unwrap();
                    let v = std::slice::from_raw_parts(m as *const u8, (l / 4 * (a / 4) * 4) as usize).to_vec();
                    giu.Unmap(0, None);
                    let mut o = [l / 4, a / 4].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
                    o.extend(v);
                    std::fs::write(format!("{nome}_{}.rgba", if dopo { "dopo" } else if skin { "vera" } else { "prima" }), o).unwrap();
                }
                libera();
            }
        }
    }
    /// Texture vere: DDSV = cartella dei .dds, LAVORI = righe "id<TAB>chiave<TAB>#RRGGBB" oppure "id<TAB>@pronta<TAB>nome della variante", USCITA = dove scrivere,
    /// FILTRO = pezzi di nome separati da virgole. Per ognuna scrive nome.orig.rgba e nome.id.rgba (lato al massimo LATOV).
    #[test]
    fn skin_vere() {
        let Ok(dir) = std::env::var("DDSV") else { return };
        let uscita = std::env::var("USCITA").unwrap();
        let filtro: Vec<String> = std::env::var("FILTRO").unwrap_or_default().split(',').filter(|x| !x.is_empty()).map(|x| x.to_lowercase()).collect();
        let latov: u32 = std::env::var("LATOV").ok().and_then(|x| x.parse().ok()).unwrap_or(1024);
        let (fetta, fette): (usize, usize) = std::env::var("FETTA").ok().and_then(|x| x.split_once('/').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).unwrap_or((0, 1));
        let mut lavori: std::collections::BTreeMap<String, std::collections::BTreeMap<String, [u8; 3]>> = Default::default();
        for r in std::fs::read_to_string(std::env::var("LAVORI").unwrap()).unwrap().lines() {
            let x: Vec<&str> = r.split('\t').collect();
            match x[..] {
                // tutte le skin della cartella con una variante pronta
                [id, "@pronta", nome] => {
                    let i = crate::parti::pronte().1.iter().position(|p| p.nome == nome).unwrap_or_else(|| panic!("{nome}"));
                    let mut di_skin: std::collections::BTreeMap<String, Vec<String>> = Default::default();
                    for f in std::fs::read_dir(&dir).unwrap().flatten() {
                        let n = f.path().file_stem().unwrap().to_string_lossy().to_string();
                        di_skin.entry(n.to_lowercase().chars().take(9).collect()).or_default().push(n);
                    }
                    for (k, nomi) in di_skin {
                        let k = format!("prova {k}");
                        crate::parti::usa_pronto(&k, &crate::parti::da_nomi(&nomi.iter().map(|x| x.as_str()).collect::<Vec<_>>()), i);
                        lavori.entry(id.into()).or_default().extend(crate::parti::di(&k));
                    }
                }
                [id, k, c] => {
                    lavori.entry(id.into()).or_default().insert(k.into(), crate::colore::da_hex(c).unwrap());
                }
                _ => {}
            }
        }
        const DECODIFICA: &str = "Texture2D<float4> o : register(t0); RWByteAddressBuffer u : register(u0); cbuffer D : register(b0) { uint l, a, mip; };
            [numthreads(8, 8, 1)] void main(uint3 i : SV_DispatchThreadID) { if (i.x >= l || i.y >= a) return;
            uint4 q = (uint4)round(saturate(o.Load(int3(i.xy, mip))) * 255); u.Store((i.y * l + i.x) * 4, q.r | q.g << 8 | q.b << 16 | q.a << 24); }";
        unsafe {
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut dev).unwrap();
            {
                let mut gg = GPU.lock().unwrap();
                if gg.is_none() { *gg = Some(crea_gpu(dev.unwrap()).unwrap()); }
            }
            let mut cs = None;
            D3DCompile(DECODIFICA.as_ptr() as _, DECODIFICA.len(), PCSTR::null(), None, None, s!("main"), s!("cs_5_0"), 0, 0, &mut cs, None).unwrap();
            let cs = cs.unwrap();
            let mut file: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|x| x == "dds")).collect();
            file.sort();
            let mut n_f = 0;
            for f in file {
                let nome = f.file_stem().unwrap().to_string_lossy().to_string();
                if !filtro.is_empty() && !filtro.iter().any(|x| nome.to_lowercase().contains(x)) { continue; }
                n_f += 1;
                if n_f % fette != fetta { continue; }
                let b = std::fs::read(&f).unwrap();
                let n = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
                assert!(&b[84..88] == b"DX10", "{nome}");
                let (a, l, mips, fmt) = (n(12), n(16), n(28), n(128));
                let blocco = if (70..=72).contains(&fmt) { 8usize } else { 16 };
                let td = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Width: l as u64, Height: a, DepthOrArraySize: 1, MipLevels: mips as u16, Format: DXGI_FORMAT(fmt as i32), SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, ..Default::default() };
                let mut mip = 0;
                while (l >> mip).max(a >> mip) > latov { mip += 1; }
                let (lw, lh) = (l >> mip, a >> mip);
                let (tex, giu, buf, pso, heap);
                {
                    let gg = GPU.lock().unwrap();
                    let g = gg.as_ref().unwrap();
                    let mut x: Option<ID3D12Resource> = None;
                    g.dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &td, D3D12_RESOURCE_STATE_COMMON, None, &mut x).unwrap();
                    tex = x.unwrap();
                    let fai = |t, s, w: u64, fl| {
                        let bd = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_BUFFER, Width: w, Height: 1, DepthOrArraySize: 1, MipLevels: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, Flags: fl, ..Default::default() };
                        let mut x: Option<ID3D12Resource> = None;
                        g.dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: t, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &bd, s, None, &mut x).unwrap();
                        x.unwrap()
                    };
                    let mut p = vec![D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(); mips as usize];
                    let mut tot = 0;
                    g.dev.GetCopyableFootprints(&td, 0, mips, 0, Some(p.as_mut_ptr()), None, None, Some(&mut tot));
                    let fuori = (lw * lh * 4) as u64;
                    let su = fai(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ, tot, D3D12_RESOURCE_FLAG_NONE);
                    giu = fai(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST, fuori, D3D12_RESOURCE_FLAG_NONE);
                    buf = fai(D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON, fuori, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
                    let mut m = std::ptr::null_mut();
                    su.Map(0, None, Some(&mut m)).unwrap();
                    let mut o = 148;
                    for (k, p) in p.iter().enumerate() {
                        let (w, h) = (((l >> k).max(1) as usize).div_ceil(4), ((a >> k).max(1) as usize).div_ceil(4));
                        for r in 0..h {
                            std::ptr::copy_nonoverlapping(b.as_ptr().add(o), (m as *mut u8).add(p.Offset as usize + r * p.Footprint.RowPitch as usize), w * blocco);
                            o += w * blocco;
                        }
                    }
                    su.Unmap(0, None);
                    g.esegui(|c| {
                        for (k, p) in p.iter().enumerate() {
                            let mut da = D3D12_TEXTURE_COPY_LOCATION { pResource: ManuallyDrop::new(Some(su.clone())), Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: *p } };
                            let mut a = D3D12_TEXTURE_COPY_LOCATION { pResource: ManuallyDrop::new(Some(tex.clone())), Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: k as u32 } };
                            c.CopyTextureRegion(&a, 0, 0, 0, &da, None);
                            ManuallyDrop::drop(&mut da.pResource);
                            ManuallyDrop::drop(&mut a.pResource);
                        }
                        Ok(())
                    }).unwrap();
                    let mut pd = D3D12_COMPUTE_PIPELINE_STATE_DESC { pRootSignature: ManuallyDrop::new(Some(g.firma.clone())), CS: D3D12_SHADER_BYTECODE { pShaderBytecode: cs.GetBufferPointer(), BytecodeLength: cs.GetBufferSize() }, ..Default::default() };
                    pso = g.dev.CreateComputePipelineState::<ID3D12PipelineState>(&pd).unwrap();
                    ManuallyDrop::drop(&mut pd.pRootSignature);
                    heap = g.dev.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 1, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 }).unwrap();
                    let sv = D3D12_SHADER_RESOURCE_VIEW_DESC { Format: if blocco == 8 { DXGI_FORMAT_BC1_UNORM } else { DXGI_FORMAT_BC7_UNORM }, ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D, Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING, Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: mips, ..Default::default() } } };
                    g.dev.CreateShaderResourceView(&tex, Some(&sv), heap.GetCPUDescriptorHandleForHeapStart());
                }
                let vedi = |id: &str| {
                    let gg = GPU.lock().unwrap();
                    let g = gg.as_ref().unwrap();
                    g.esegui(|c| {
                        passa(c, &buf, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                        c.SetDescriptorHeaps(&[Some(heap.clone())]);
                        c.SetComputeRootSignature(&g.firma);
                        c.SetPipelineState(&pso);
                        c.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
                        c.SetComputeRootUnorderedAccessView(2, buf.GetGPUVirtualAddress());
                        c.SetComputeRoot32BitConstants(0, 3, [lw, lh, mip].as_ptr() as _, 0);
                        c.Dispatch(lw.div_ceil(8), lh.div_ceil(8), 1);
                        passa(c, &buf, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE);
                        c.CopyResource(&giu, &buf);
                        passa(c, &buf, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COMMON);
                        Ok(())
                    }).unwrap();
                    let mut m = std::ptr::null_mut();
                    giu.Map(0, None, Some(&mut m)).unwrap();
                    let v = std::slice::from_raw_parts(m as *const u8, (lw * lh * 4) as usize).to_vec();
                    giu.Unmap(0, None);
                    let mut o = [lw, lh].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
                    o.extend(v);
                    std::fs::write(format!("{uscita}/{nome}.{id}.rgba"), o).unwrap();
                };
                vedi("orig");
                for (id, c) in &lavori {
                    let t = if nome.starts_with("c0010") { crate::parti::tinte_bestia(&nome, c) } else { crate::parti::tinte(&nome, |k| c.get(k).copied()) };
                    if t.is_empty() { continue; }
                    println!("{nome} {id}: {}", lavora(tex.as_raw() as usize, &Lavoro::Skin(nome.clone(), t)).unwrap());
                    vedi(id);
                }
                drop(tex);
                libera();
            }
        }
    }
}
