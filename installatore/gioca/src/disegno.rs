//! L'aspetto del launcher, dal progetto su Figma. Misure in punti, come nel progetto: la finestra le ingrandisce secondo lo schermo.
use windows::{core::{w, Interface, Result, HSTRING}, Win32::{Foundation::*, Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::*, Gdi::HDC, Imaging::*}, System::Com::*}};
use windows_numerics::{Matrix3x2, Vector2};

pub const LARGA: f32 = 1080.;
pub const ALTA: f32 = 760.;
const TITOLO: (f32, f32) = (1285., 118.);
const EMBLEMA: (f32, f32) = (300., 345.);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cosa {
    Gioca,
    Aggiorna,
    Boss,
    Riduci,
    Ingrandisci,
    Chiudi,
    Log,
    /// i passaggi per aggiungere boss e armi, e il pulsante che li chiude
    Aiuto,
    Capito,
    /// una risposta a una domanda: quale, e quante sono
    Scelta(u8, u8),
}
use Cosa::*;
pub const TUTTI: [Cosa; 8] = [Gioca, Aggiorna, Boss, Aiuto, Log, Riduci, Ingrandisci, Chiudi];
/// Quelli che si possono usare coi passaggi aperti.
pub const COI_PASSI: [Cosa; 4] = [Capito, Riduci, Ingrandisci, Chiudi];

#[derive(Clone, Copy, PartialEq)]
pub enum Icona {
    Aggiorna,
    Scarica,
    Gioca,
    Piu,
    Si,
    Ferma,
}
/// Il liquido verde che riempie un pulsante mentre lavora.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Liquido {
    pub dove: Cosa,
    /// da 0 (vuoto) a 1 (pieno)
    pub quanto: f32,
    pub forte: f32,
    /// secondi da quando si muove
    pub tempo: f32,
}
/// Quello che si vede adesso.
pub struct Vista {
    pub grande: bool,
    pub sopra: Option<Cosa>,
    /// scelto con tastiera o controller
    pub scelto: Option<Cosa>,
    pub aggiorna: (Icona, String),
    pub boss: (Icona, String),
    pub gioca: (Icona, String),
    pub spenti: [bool; 3],
    pub stato: String,
    pub fatto: Option<f32>,
    pub versione: String,
    /// i passaggi per aggiungere boss e armi sono aperti
    pub aiuto: bool,
    pub liquido: Option<Liquido>,
    pub domanda: Option<std::sync::Arc<Domanda>>,
}
/// Una domanda a chi gioca: compare sopra a tutto e aspetta la risposta.
pub struct Domanda {
    pub titolo: &'static str,
    pub testo: &'static str,
    /// la prima e' quella consigliata
    pub scelte: Vec<(Icona, &'static str)>,
}

pub fn r(x: f32, y: f32, l: f32, a: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + l, bottom: y + a }
}
fn c(rgba: u32) -> D2D1_COLOR_F {
    let f = |s: u32| (rgba >> s & 255) as f32 / 255.;
    D2D1_COLOR_F { r: f(24), g: f(16), b: f(8), a: f(0) }
}
/// Dove sta ogni pulsante, per disegnarlo e per il mouse.
pub fn posto(q: Cosa, l: f32, a: f32) -> D2D_RECT_F {
    let (x, y) = (l / 2. - 213., cima(l, a).3);
    match q {
        Gioca => r(x, y, 426., 58.),
        Aggiorna => r(x, y + 72., 205., 58.),
        Boss => r(x + 221., y + 72., 205., 58.),
        Riduci => r(l - 36. - 132., 15.5, 44., 44.),
        Ingrandisci => r(l - 36. - 88., 15.5, 44., 44.),
        Chiudi => r(l - 36. - 44., 15.5, 44., 44.),
        Log => r(l - 36. - 76., a - 48., 76., 34.),
        Aiuto => r(l / 2. - 128., y + 148., 256., 38.),
        Scelta(i, n) => {
            let (p, largo) = (foglio_domanda(l, a), (520. - 14. * (n as f32 - 1.)) / n as f32);
            r(p.left + 40. + (largo + 14.) * i as f32, p.bottom - 74., largo, 46.)
        }
        Capito => { let p = foglio(l, a); r(l / 2. - 90., p.bottom - 72., 180., 46.) }
    }
}
/// Il riquadro dei passaggi.
pub fn foglio(l: f32, a: f32) -> D2D_RECT_F {
    r(l / 2. - 300., (a - 452.) / 2., 600., 452.)
}
/// Emblema, titolo, scritta e pulsanti: una colonna al centro fra testata e piede.
fn cima(l: f32, a: f32) -> (f32, D2D_RECT_F, f32, f32) {
    let largo = (l.max(a * 1344. / 756.) * 0.45).round().min(l - 40.);
    let alto = largo * TITOLO.1 / TITOLO.0;
    let tutto = 250. + 14. + alto + 18. + 20. + 34. + 186.;
    let y = 76. + ((a - 76. - 61.) - tutto) / 2.;
    (y, r((l - largo) / 2., y + 264., largo, alto), y + 264. + alto + 18., y + tutto - 186.)
}

pub fn foglio_domanda(l: f32, a: f32) -> D2D_RECT_F {
    r(l / 2. - 300., (a - 300.) / 2., 600., 300.)
}

enum P {
    M(f32, f32),
    L(f32, f32),
    /// arco di raggio 8; l'ultimo: in senso orario
    A(f32, f32, bool),
    Z,
}
use P::*;

pub struct Disegno {
    d2d: ID2D1Factory,
    scrivi: IDWriteFactory,
    wic: IWICImagingFactory,
    tela: Option<(ID2D1DCRenderTarget, [ID2D1Bitmap; 3])>,
}
impl Disegno {
    pub fn nuovo() -> Result<Self> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            Ok(Self { d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?, scrivi: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?, tela: None })
        }
    }
    fn immagine(&self, t: &ID2D1DCRenderTarget, d: &[u8]) -> Result<ID2D1Bitmap> {
        unsafe {
            let s = self.wic.CreateStream()?;
            s.InitializeFromMemory(d)?;
            let f = self.wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?.GetFrame(0)?;
            let k = self.wic.CreateFormatConverter()?;
            k.Initialize(&f, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
            t.CreateBitmapFromWicBitmap(&k, None)
        }
    }
    /// Disegna tutto su `dc`, grande `l` x `a` pixel, con `k` pixel per punto.
    pub fn fai(&mut self, dc: HDC, l: i32, a: i32, k: f32, v: &Vista) -> Result<()> {
        if self.tela.is_none() {
            let f = D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96., ..Default::default() };
            let t = unsafe { self.d2d.CreateDCRenderTarget(&f)? };
            let b = [self.immagine(&t, include_bytes!("../grafica/sfondo.jpg"))?, self.immagine(&t, include_bytes!("../grafica/titolo.png"))?, self.immagine(&t, include_bytes!("../grafica/emblema.png"))?];
            self.tela = Some((t, b));
        }
        let (t, b) = self.tela.clone().unwrap();
        let fatto = unsafe {
            t.BindDC(dc, &RECT { left: 0, top: 0, right: l, bottom: a })?;
            t.BeginDraw();
            t.Clear(None);
            t.SetTransform(&Matrix3x2 { M11: k, M12: 0., M21: 0., M22: k, M31: 0., M32: 0. });
            t.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let q = Quadro { d: self, t: &t, l: l as f32 / k, a: a as f32 / k, v };
            let r = q.tutto(&b);
            t.EndDraw(None, None).and(r)
        };
        if fatto.is_err() {
            self.tela = None;
        }
        fatto
    }
}

struct Quadro<'a> {
    d: &'a Disegno,
    t: &'a ID2D1DCRenderTarget,
    l: f32,
    a: f32,
    v: &'a Vista,
}
#[derive(Clone, Copy)]
struct Stile {
    grande: f32,
    peso: DWRITE_FONT_WEIGHT,
    spazio: f32,
    titoli: bool,
}
const NORMALE: Stile = Stile { grande: 14.5, peso: DWRITE_FONT_WEIGHT_NORMAL, spazio: 0., titoli: false };
impl Quadro<'_> {
    fn pieno(&self, col: u32) -> Result<ID2D1SolidColorBrush> {
        unsafe { self.t.CreateSolidColorBrush(&c(col), None) }
    }
    fn sfuma(&self, da: (f32, f32), a: (f32, f32), v: &[(f32, u32)]) -> Result<ID2D1LinearGradientBrush> {
        unsafe { self.t.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: da.0, Y: da.1 }, endPoint: Vector2 { X: a.0, Y: a.1 } }, None, &self.fermate(v)?) }
    }
    fn fermate(&self, v: &[(f32, u32)]) -> Result<ID2D1GradientStopCollection> {
        let v: Vec<_> = v.iter().map(|x| D2D1_GRADIENT_STOP { position: x.0, color: c(x.1) }).collect();
        unsafe { self.t.CreateGradientStopCollection(&v, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }
    }
    fn tondo(q: D2D_RECT_F, dentro: f32, raggio: f32) -> D2D1_ROUNDED_RECT {
        D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: q.left + dentro, top: q.top + dentro, right: q.right - dentro, bottom: q.bottom - dentro }, radiusX: raggio, radiusY: raggio }
    }
    fn bordo(&self, q: D2D_RECT_F, dentro: f32, raggio: f32, grosso: f32, col: u32) -> Result<()> {
        unsafe { self.t.DrawRoundedRectangle(&Self::tondo(q, dentro, raggio), &self.pieno(col)?, grosso, None) };
        Ok(())
    }
    fn linea(&self, x: f32, y: f32, l: f32, b: &ID2D1Brush) {
        unsafe { self.t.FillRectangle(&r(x, y, l, 1.), b) };
    }
    /// Un'immagine intera dentro `q`, senza deformarla.
    fn metti(&self, b: &ID2D1Bitmap, misura: (f32, f32), q: D2D_RECT_F) {
        let (l, a) = (q.right - q.left, q.bottom - q.top);
        let k = (l / misura.0).min(a / misura.1);
        let (x, y) = (misura.0 * k, misura.1 * k);
        unsafe { self.t.DrawBitmap(b, Some(&r(q.left + (l - x) / 2., q.top + (a - y) / 2., x, y)), 1., D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
    }
    fn testo(&self, t: &str, s: Stile, largo: f32) -> Result<(IDWriteTextLayout, f32, f32)> {
        unsafe {
            let f = self.d.scrivi.CreateTextFormat(if s.titoli { w!("Georgia") } else { w!("Segoe UI") }, None, s.peso, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, s.grande, w!("it"))?;
            let u: Vec<u16> = HSTRING::from(t).to_vec();
            let l = self.d.scrivi.CreateTextLayout(&u, &f, largo, 400.)?;
            l.cast::<IDWriteTextLayout1>()?.SetCharacterSpacing(0., s.spazio, 0., DWRITE_TEXT_RANGE { startPosition: 0, length: u.len() as u32 })?;
            let mut m = Default::default();
            l.GetMetrics(&mut m)?;
            Ok((l, m.width, m.height))
        }
    }
    fn scrivi(&self, l: &IDWriteTextLayout, x: f32, y: f32, col: u32) -> Result<()> {
        unsafe { self.t.DrawTextLayout(Vector2 { X: x, Y: y }, l, &self.pieno(col)?, D2D1_DRAW_TEXT_OPTIONS_NONE) };
        Ok(())
    }
    /// Un'icona a linee, disegnata su un quadro di 24 punti (16 per i comandi della finestra).
    fn segno(&self, v: &[P], x: f32, y: f32, k: f32, grosso: f32, tonde: bool, col: u32) -> Result<()> {
        unsafe {
            let g = self.d.d2d.CreatePathGeometry()?;
            let s = g.Open()?;
            let p = |a: f32, b: f32| Vector2 { X: x + a * k, Y: y + b * k };
            let mut aperta = false;
            for q in v {
                match *q {
                    M(a, b) => {
                        if aperta {
                            s.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        s.BeginFigure(p(a, b), D2D1_FIGURE_BEGIN_HOLLOW);
                        aperta = true;
                    }
                    L(a, b) => s.AddLine(p(a, b)),
                    A(a, b, orario) => s.AddArc(&D2D1_ARC_SEGMENT { point: p(a, b), size: D2D_SIZE_F { width: 8. * k, height: 8. * k }, rotationAngle: 0., sweepDirection: if orario { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE }, arcSize: D2D1_ARC_SIZE_SMALL }),
                    Z => {
                        s.EndFigure(D2D1_FIGURE_END_CLOSED);
                        aperta = false;
                    }
                }
            }
            if aperta {
                s.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            s.Close()?;
            let f = if tonde { D2D1_CAP_STYLE_ROUND } else { D2D1_CAP_STYLE_FLAT };
            let st = self.d.d2d.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: f, endCap: f, lineJoin: if tonde { D2D1_LINE_JOIN_ROUND } else { D2D1_LINE_JOIN_MITER }, miterLimit: 10., ..Default::default() }, None)?;
            self.t.DrawGeometry(&g, &self.pieno(col)?, grosso * k, &st);
        }
        Ok(())
    }
    fn icona(&self, i: Icona, x: f32, y: f32, col: u32) -> Result<()> {
        let v: &[P] = match i {
            Icona::Aggiorna => &[M(20., 5.), L(20., 10.), L(15., 10.), M(4., 19.), L(4., 14.), L(9., 14.), M(4.6, 9.3), A(18., 6., true), L(20., 10.), M(4., 14.), L(6., 18.), A(19.4, 14.7, false)],
            Icona::Scarica => &[M(12., 3.), L(12., 15.), M(8., 11.), L(12., 15.), L(16., 11.), M(4., 15.), L(4., 20.), L(20., 20.), L(20., 15.)],
            Icona::Gioca => &[M(7., 4.), L(20., 12.), L(7., 20.), Z],
            Icona::Piu => &[M(12., 5.), L(12., 19.), M(5., 12.), L(19., 12.)],
            Icona::Si => &[M(5., 12.), L(10., 17.), L(20., 7.)],
            Icona::Ferma => &[M(7., 7.), L(17., 7.), L(17., 17.), L(7., 17.), Z],
        };
        self.segno(v, x, y, 20. / 24., 1.6, true, col)
    }
    /// Il pelo dell'acqua a `y`, chiuso fino al fondo di `p`.
    fn onda(&self, p: D2D_RECT_F, y: f32, alta: f32, lunga: f32, fase: f32) -> Result<ID2D1PathGeometry> {
        unsafe {
            let g = self.d.d2d.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(Vector2 { X: p.left, Y: p.bottom }, D2D1_FIGURE_BEGIN_FILLED);
            let n = ((p.right - p.left) / 3.).ceil() as i32;
            for i in 0..=n {
                let x = (p.right - p.left) * i as f32 / n as f32;
                let su = (x / lunga * std::f32::consts::TAU + fase).sin() + 0.35 * (x / lunga * 11. - fase * 1.7).sin();
                s.AddLine(Vector2 { X: p.left + x, Y: y + alta * su });
            }
            s.AddLine(Vector2 { X: p.right, Y: p.bottom });
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            Ok(g)
        }
    }
    fn liquido(&self, p: D2D_RECT_F, v: Liquido) -> Result<()> {
        let (q, t) = (v.quanto.clamp(0., 1.), v.tempo);
        // vicino al fondo e all'orlo si calma: vuoto e' vuoto, pieno e' pieno
        let alta = 2.6 * (q * 8.).min((1. - q) * 8.).clamp(0., 1.);
        let y = p.bottom - (p.bottom - p.top) * q;
        let dietro = self.onda(p, y - 1.5 * alta / 2.6, alta * 1.15, 96., -t * 2.3 + 1.4)?;
        let davanti = self.onda(p, y, alta, 74., t * 3.1)?;
        let scuro = self.pieno(0x58c77a70)?;
        let verde = self.sfuma((0., y), (0., p.bottom.max(y + 1.)), &[(0., 0x37a45cff), (0.35, 0x23803fff), (1., 0x125029ff)])?;
        let (orlo, bolla) = (self.pieno(0xa8f0b8b0)?, self.pieno(0xc9ffd4ff)?);
        let maschera: ID2D1Geometry = unsafe { self.d.d2d.CreateRoundedRectangleGeometry(&Self::tondo(p, 0., 10.))? }.cast()?;
        let mut strato = D2D1_LAYER_PARAMETERS { contentBounds: p, geometricMask: std::mem::ManuallyDrop::new(Some(maschera)), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: v.forte.clamp(0., 1.), ..Default::default() };
        unsafe {
            self.t.PushLayer(&strato, None);
            self.t.FillGeometry(&dietro, &scuro, None);
            self.t.FillGeometry(&davanti, &verde, None);
            if alta > 0. {
                self.t.DrawGeometry(&davanti, &orlo, 1.2, None);
            }
            for i in 0..9 {
                let i = i as f32;
                let su = (t * (0.28 + 0.11 * (i * 0.7).sin().abs()) + i * 0.37).fract();
                let bx = p.left + (p.right - p.left) * (i * 0.381 + 0.07).fract() + 1.6 * (t * 2. + i).sin();
                let raggio = 1. + 1.3 * (i * 0.618).fract();
                bolla.SetOpacity(0.34 * (su * 6.).min((1. - su) * 4.).clamp(0., 1.) * (q * 4.).min(1.));
                let centro = Vector2 { X: bx, Y: p.bottom - (p.bottom - y - 2.).max(0.) * su };
                self.t.FillEllipse(&D2D1_ELLIPSE { point: centro, radiusX: raggio, radiusY: raggio }, &bolla);
            }
            self.t.PopLayer();
            std::mem::ManuallyDrop::drop(&mut strato.geometricMask);
        }
        Ok(())
    }
    fn pulsante(&self, q: Cosa, i: Icona, t: &str, spento: bool) -> Result<()> {
        let p = posto(q, self.l, self.a);
        let (oro, su) = (matches!(q, Gioca | Capito | Scelta(0, _)), self.v.sopra == Some(q) && !spento);
        for (k, a) in [(3., 0x0000_0018), (2., 0x0000_0022), (1., 0x0000_0026)] {
            unsafe { self.t.FillRoundedRectangle(&Self::tondo(D2D_RECT_F { top: p.top + 4., bottom: p.bottom + 4., ..p }, -2. * k, 10. + 2. * k), &self.pieno(a)?) };
        }
        unsafe {
            if oro {
                let b = self.sfuma((0., p.top), (0., p.bottom), if su { &[(0., 0xf6e0afff), (1., 0xd7b67dff)] } else { &[(0., 0xe9ce98ff), (1., 0xc3a16aff)] })?;
                self.t.FillRoundedRectangle(&Self::tondo(p, 0., 10.), &b);
            } else {
                self.t.FillRoundedRectangle(&Self::tondo(p, 0., 10.), &self.pieno(if su { 0x3e3020ff } else { 0x211c14ed })?);
            }
        }
        let pieno = self.v.liquido.filter(|x| x.dove == q);
        if let Some(x) = pieno {
            self.liquido(p, x)?;
        }
        self.bordo(p, 2.5, 7.5, 3., if oro { 0xfae5b333 } else { 0xdfc68f0b })?;
        self.bordo(p, 0.5, 9.5, 1., if oro { 0xead2a1ff } else { 0xa58956ff })?;
        let col = if oro { 0x251a0dff } else { 0xf2dfb8ff } & if spento && pieno.is_none() { 0xffffff80 } else { !0 };
        let (l, lt, at) = self.testo(t, Stile { grande: if oro { 16. } else { 13.5 }, peso: DWRITE_FONT_WEIGHT_BOLD, spazio: 0.2, titoli: false }, 400.)?;
        let x = (p.left + p.right - lt - 30.) / 2.;
        let y = (p.top + p.bottom) / 2.;
        // sull'oro la scritta e' scura, e chiara dove arriva il liquido
        let pelo = pieno.filter(|x| oro && x.forte > 0.5).map_or(p.bottom, |x| p.bottom - (p.bottom - p.top) * x.quanto);
        for (da, a, col) in [(p.top, pelo, col), (pelo, p.bottom, 0xf7eacbff)] {
            if a > da {
                unsafe { self.t.PushAxisAlignedClip(&D2D_RECT_F { top: da, bottom: a, ..p }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
                let fatto = self.icona(i, x, y - 10., col).and_then(|_| self.scrivi(&l, x + 30., y - at / 2., col));
                unsafe { self.t.PopAxisAlignedClip() };
                fatto?;
            }
        }
        if self.v.scelto == Some(q) {
            self.bordo(p, -5., 15., 2., 0xfff0ceff)?;
        }
        Ok(())
    }
    /// Un riquadro sopra a tutto, col suo titolo. Torna da dove si scrive e quanto e' largo.
    fn riquadro(&self, p: D2D_RECT_F, raggio: f32, titolo: &str) -> Result<(f32, f32)> {
        let (x, largo) = (p.left + 40., p.right - p.left - 80.);
        unsafe {
            self.t.FillRoundedRectangle(&Self::tondo(r(0., 0., self.l, self.a), 0., raggio), &self.pieno(0x0a0806b8)?);
            self.t.FillRoundedRectangle(&Self::tondo(p, 0., 16.), &self.pieno(0x1b1711fa)?);
        }
        self.bordo(p, 0.5, 15.5, 1., 0xa58956ff)?;
        self.bordo(p, 6.5, 10., 1., 0xd1b47b30)?;
        let (s, ..) = self.testo(titolo, Stile { grande: 22., peso: DWRITE_FONT_WEIGHT_SEMI_BOLD, spazio: 0.4, titoli: true }, largo)?;
        self.scrivi(&s, x, p.top + 28., 0xf3e3c1ff)?;
        Ok((x, largo))
    }
    fn chiede(&self, raggio: f32, d: &Domanda) -> Result<()> {
        let p = foglio_domanda(self.l, self.a);
        let (x, largo) = self.riquadro(p, raggio, d.titolo)?;
        let (s, ..) = self.testo(d.testo, NORMALE, largo)?;
        self.scrivi(&s, x, p.top + 76., 0xf0e1c3ff)?;
        self.linea(x, p.bottom - 100., largo, &self.pieno(0xd1b47b38)?.cast()?);
        for (i, (icona, t)) in d.scelte.iter().enumerate() {
            self.pulsante(Scelta(i as u8, d.scelte.len() as u8), *icona, t, false)?;
        }
        Ok(())
    }
    /// Daybreak non viaggia con la mod: qui c'e' scritto cosa deve fare chi la vuole.
    fn passi(&self, raggio: f32) -> Result<()> {
        let p = foglio(self.l, self.a);
        let (x, largo) = self.riquadro(p, raggio, "Daybreak, se la vuoi")?;
        let normale = NORMALE;
        let (s, ..) = self.testo("Boss, armi, reliquie ed eventi in più. La aggiungi tu, una volta sola.", normale, largo)?;
        self.scrivi(&s, x, p.top + 62., 0xebcf99ff)?;
        let riga: ID2D1Brush = self.pieno(0xd1b47b38)?.cast()?;
        self.linea(x, p.top + 98., largo, &riga);
        let daybreak = format!("Scarica Daybreak {} dalla pagina di chi lo fa ed estrailo in una cartella.", crate::boss::VERSIONE_DAYBREAK);
        let dove = format!("Aspetta qualche minuto: fa tutto il launcher. Servono {} GB liberi.", crate::boss::SPAZIO);
        for (i, t) in [daybreak.as_str(), "Premi «Aggiungi Daybreak». Se te la chiede, indica quella cartella.", dove.as_str(), "Fatto, premi «Gioca». Quella cartella non serve più: puoi cancellarla."].iter().enumerate() {
            let y = p.top + 132. + 46. * i as f32;
            unsafe {
                let e = D2D1_ELLIPSE { point: Vector2 { X: x + 15., Y: y }, radiusX: 14.5, radiusY: 14.5 };
                self.t.FillEllipse(&e, &self.pieno(0x2b2419ff)?);
                self.t.DrawEllipse(&e, &self.pieno(0xa88d58ff)?, 1., None);
            }
            let (s, l, a) = self.testo(&(i + 1).to_string(), Stile { peso: DWRITE_FONT_WEIGHT_BOLD, ..normale }, 30.)?;
            self.scrivi(&s, x + 15. - l / 2., y - a / 2., 0xe9ce98ff)?;
            let (s, _, a) = self.testo(t, normale, largo - 46.)?;
            self.scrivi(&s, x + 46., y - a / 2., 0xf0e1c3ff)?;
        }
        self.linea(x, p.top + 302., largo, &riga);
        let (s, _, a) = self.testo("Lo stesso pulsante la accende e la spegne. Nel gruppo la scelta dev'essere uguale per tutti.", Stile { grande: 13., ..normale }, largo)?;
        self.scrivi(&s, x, p.top + 332. - a / 2., 0xdcc397ff)?;
        self.pulsante(Capito, Icona::Si, "Ho capito", false)
    }
    fn tutto(&self, b: &[ID2D1Bitmap; 3]) -> Result<()> {
        let (l, a, t) = (self.l, self.a, self.t);
        let raggio = if self.v.grande { 0. } else { 30. };
        let intera = r(0., 0., l, a);
        unsafe {
            let k = (l / 1344.).max(a / 756.);
            let sfondo = t.CreateBitmapBrush(&b[0], Some(&D2D1_BITMAP_BRUSH_PROPERTIES { interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, ..Default::default() }), Some(&D2D1_BRUSH_PROPERTIES { opacity: 1., transform: Matrix3x2 { M11: k, M12: 0., M21: 0., M22: k, M31: (l - 1344. * k) / 2., M32: (a - 756. * k) / 2. } }))?;
            t.FillRoundedRectangle(&Self::tondo(intera, 0., raggio), &sfondo);
            t.FillRoundedRectangle(&Self::tondo(intera, 0., raggio), &self.sfuma((0., 0.), (0., a), &[(0., 0x100e0bc9), (0.25, 0x100e0b29), (0.58, 0x110f0c4d), (1., 0x100e0bd9)])?);
            // l'ombra dietro alla colonna
            let (x, y, lx, ly) = (l / 2., 76. + (a - 137.) / 2., 340., (a - 137.) * 0.55);
            let ombra = t.CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: Vector2 { X: x, Y: y }, gradientOriginOffset: Vector2::default(), radiusX: lx * 1.4142, radiusY: ly * 1.4142 }, None, &self.fermate(&[(0., 0x15120ed9), (0.48, 0x15120e70), (0.73, 0x15120e00)])?)?;
            t.FillRectangle(&r(x - lx, (y - ly).max(0.), lx * 2., (ly * 2.).min(a)), &ombra);
        }
        self.bordo(intera, 0.5, raggio, 1., 0x746343ff)?;
        self.bordo(intera, 7.5, (raggio - 7.).max(0.), 1., 0xd1b47b36)?;

        // testata
        let bordo = self.pieno(0xd1b47b38)?;
        self.linea(36., 75., l - 72., &bordo);
        unsafe {
            let e = D2D1_ELLIPSE { point: Vector2 { X: 52., Y: 37.5 }, radiusX: 15.5, radiusY: 15.5 };
            t.FillEllipse(&e, &self.pieno(0x17140ee6)?);
            t.DrawEllipse(&e, &self.pieno(0xa88d58ff)?, 1., None);
        }
        self.metti(&b[2], EMBLEMA, r(40.5, 26., 23., 23.));
        let (s, _, h) = self.testo("Colourfull Ascension", Stile { grande: 14., peso: DWRITE_FONT_WEIGHT_SEMI_BOLD, spazio: 1.05, titoli: true }, 500.)?;
        self.scrivi(&s, 78., 37.5 - h / 2., 0xf3e3c1ff)?;
        for q in [Riduci, Ingrandisci, Chiudi] {
            let p = posto(q, l, a);
            let v: &[P] = match q {
                Riduci => &[M(3., 8.), L(13., 8.)],
                Ingrandisci if self.v.grande => &[M(6., 5.), L(6., 3.), L(13., 3.), L(13., 10.), L(11., 10.), M(3., 6.), L(10., 6.), L(10., 13.), L(3., 13.), Z],
                Ingrandisci => &[M(3.5, 3.5), L(12.5, 3.5), L(12.5, 12.5), L(3.5, 12.5), Z],
                _ => &[M(4., 4.), L(12., 12.), M(12., 4.), L(4., 12.)],
            };
            self.segno(v, p.left + 14., p.top + 14., 1., 1., false, if self.v.sopra == Some(q) { 0xffffffff } else { 0xf5f5f5d8 })?;
            if self.v.scelto == Some(q) {
                self.bordo(p, 1., 6., 2., 0xfff0ceff)?;
            }
        }

        // colonna
        let (y, titolo, scritta, _) = cima(l, a);
        self.metti(&b[2], EMBLEMA, r(l / 2. - 144., y, 288., 250.));
        self.metti(&b[1], TITOLO, titolo);
        let (s, lt, _) = self.testo("MOD PER NIGHTREIGN", Stile { grande: 14., peso: DWRITE_FONT_WEIGHT_SEMI_BOLD, spazio: 2.8, titoli: false }, 500.)?;
        self.scrivi(&s, (l - lt) / 2. + 1., scritta + 1., 0x100d09c0)?;
        self.scrivi(&s, (l - lt) / 2., scritta, 0xebcf99ff)?;
        let (sx, dx) = ((l - lt) / 2. - 20., (l + lt) / 2. + 20.);
        self.linea(sx - 72., scritta + 10., 72., &self.sfuma((sx - 72., 0.), (sx, 0.), &[(0., 0xbc9b6200), (1., 0xbc9b62ff)])?.cast()?);
        self.linea(dx, scritta + 10., 72., &self.sfuma((dx, 0.), (dx + 72., 0.), &[(0., 0xbc9b62ff), (1., 0xbc9b6200)])?.cast()?);
        let [g, n, m] = self.v.spenti;
        self.pulsante(Gioca, self.v.gioca.0, &self.v.gioca.1, g)?;
        self.pulsante(Aggiorna, self.v.aggiorna.0, &self.v.aggiorna.1, n)?;
        self.pulsante(Boss, self.v.boss.0, &self.v.boss.1, m)?;
        let (p, su) = (posto(Aiuto, l, a), self.v.sopra == Some(Aiuto));
        unsafe { t.FillRoundedRectangle(&Self::tondo(p, 0., 19.), &self.pieno(if su { 0x3e3020ff } else { 0x211c14b0 })?) };
        self.bordo(p, 0.5, 18.5, 1., if su { 0xa58956ff } else { 0xa5895690 })?;
        let piccolo = Stile { grande: 12.5, peso: DWRITE_FONT_WEIGHT_SEMI_BOLD, spazio: 0.2, titoli: false };
        let (s, lt, h) = self.testo("Come aggiungere Daybreak", piccolo, 240.)?;
        let (x, y) = ((p.left + p.right - lt - 26.) / 2., (p.top + p.bottom) / 2.);
        self.scrivi(&s, x + 26., y - h / 2., 0xebcf99ff)?;
        unsafe { t.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x + 9., Y: y }, radiusX: 8.5, radiusY: 8.5 }, &self.pieno(0xebcf99ff)?, 1.2, None) };
        let (s, lt, h) = self.testo("?", Stile { grande: 11.5, peso: DWRITE_FONT_WEIGHT_BOLD, spazio: 0., titoli: false }, 20.)?;
        self.scrivi(&s, x + 9. - lt / 2., y - h / 2., 0xebcf99ff)?;
        if self.v.scelto == Some(Aiuto) {
            self.bordo(p, -5., 24., 2., 0xfff0ceff)?;
        }

        // piede
        self.linea(36., a - 61., l - 72., &bordo);
        if let Some(q) = self.v.fatto {
            self.linea(36., a - 62., (l - 72.) * q.clamp(0., 1.), &self.pieno(0xe2bd7aff)?.cast()?);
            self.linea(36., a - 61., (l - 72.) * q.clamp(0., 1.), &self.pieno(0xe2bd7aff)?.cast()?);
        }
        let s14 = Stile { grande: 14., peso: DWRITE_FONT_WEIGHT_NORMAL, spazio: 0., titoli: false };
        let (s, lt, h) = self.testo(&self.v.versione, Stile { peso: DWRITE_FONT_WEIGHT_SEMI_BOLD, ..s14 }, 400.)?;
        let p = posto(Log, l, a);
        self.scrivi(&s, p.left - 18. - lt, a - 31. - h / 2., 0xdcc397ff)?;
        let largo = p.left - 36. - 18. - lt - 40.;
        let su = self.v.sopra == Some(Log);
        unsafe { t.FillRoundedRectangle(&Self::tondo(p, 0., 8.), &self.pieno(if su { 0x3e3020ff } else { 0x211c14c0 })?) };
        self.bordo(p, 0.5, 7.5, 1., if su { 0xa58956ff } else { 0xa5895690 })?;
        if self.v.scelto == Some(Log) {
            self.bordo(p, -4., 12., 2., 0xfff0ceff)?;
        }
        self.segno(&[M(4., 7.), L(9., 12.), L(4., 17.), M(12., 17.), L(20., 17.)], p.left + 13., a - 39., 16. / 24., 1.8, true, 0xf2dfb8ff)?;
        let (s, _, h) = self.testo("Log", Stile { grande: 13., peso: DWRITE_FONT_WEIGHT_BOLD, spazio: 0.2, titoli: false }, 60.)?;
        self.scrivi(&s, p.left + 37., a - 31. - h / 2., 0xf2dfb8ff)?;
        let mut s = self.testo(&self.v.stato, s14, largo)?;
        if s.2 > 40. {
            s = self.testo(&self.v.stato, Stile { grande: 11., ..s14 }, largo)?;
        }
        unsafe {
            let (x, y) = (39., a - 31.);
            t.SetTransform(&{ let k = { let mut m = Matrix3x2::default(); t.GetTransform(&mut m); m.M11 }; let d = k * std::f32::consts::FRAC_1_SQRT_2; Matrix3x2 { M11: d, M12: d, M21: -d, M22: d, M31: x * k, M32: y * k } });
            t.FillRectangle(&r(-5., -5., 10., 10.), &self.pieno(0xe2bd7a30)?);
            t.FillRectangle(&r(-3., -3., 6., 6.), &self.pieno(0xe2bd7aff)?);
            let k = { let mut m = Matrix3x2::default(); t.GetTransform(&mut m); m.M11 } * std::f32::consts::SQRT_2;
            t.SetTransform(&Matrix3x2 { M11: k, M12: 0., M21: 0., M22: k, M31: 0., M32: 0. });
        }
        self.scrivi(&s.0, 52., a - 31. - s.2 / 2., 0xf0e1c3ff)?;
        match &self.v.domanda {
            Some(d) => self.chiede(raggio, d),
            None if self.v.aiuto => self.passi(raggio),
            None => Ok(()),
        }
    }
}
