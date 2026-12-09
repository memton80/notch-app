//! Dessin : Direct2D dans une image en mémoire, puis `UpdateLayeredWindow`.
//!
//! La fenêtre est une fenêtre superposée à transparence par pixel : les pixels
//! totalement transparents laissent passer les clics vers les fenêtres du dessous.

use std::mem::ManuallyDrop;

use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL,
    D2D1_BITMAP_PROPERTIES, D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_LAYER_OPTIONS_NONE,
    D2D1_LAYER_PARAMETERS, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap, ID2D1Brush, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1Geometry, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteFontCollection, IDWriteTextFormat, IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::{BOOL, Interface, PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::imaging::Image;
use crate::log;
use crate::theme::C;

/// Rectangle en pixels indépendants de la résolution (DIP).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl R {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// 12 px, échelle Windows « Caption ».
    Caption,
    /// 14 px, « Body ».
    Body,
    /// 14 px semi-gras, « Body Strong ».
    Strong,
    /// Icônes Segoe Fluent Icons, 16 px.
    Icon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

fn color(c: C) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

fn rounded(r: R, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: r.d2d(),
        radiusX: radius,
        radiusY: radius,
    }
}

pub struct Gfx {
    factory: ID2D1Factory,
    dw: IDWriteFactory,
    formats: [IDWriteTextFormat; 4],
    round_cap: ID2D1StrokeStyle,
    rt: Option<ID2D1DCRenderTarget>,
    brush: Option<ID2D1SolidColorBrush>,
    bitmaps: Vec<(u64, ID2D1Bitmap)>,
    dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    px_w: i32,
    px_h: i32,
    dpi: f32,
}

impl Gfx {
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let ui = first_font(&dw, &[w!("Segoe UI Variable Text"), w!("Segoe UI")]);
            let icons = first_font(&dw, &[w!("Segoe Fluent Icons"), w!("Segoe MDL2 Assets")]);
            log!(
                "polices : texte {}, icônes {}",
                ui.to_string().unwrap_or_default(),
                icons.to_string().unwrap_or_default()
            );

            let fmt = |family: PCWSTR, weight: DWRITE_FONT_WEIGHT, size: f32| {
                dw.CreateTextFormat(
                    family,
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("fr-FR"),
                )
            };
            let formats = [
                fmt(ui, DWRITE_FONT_WEIGHT_NORMAL, 12.0)?,
                fmt(ui, DWRITE_FONT_WEIGHT_NORMAL, 14.0)?,
                fmt(ui, DWRITE_FONT_WEIGHT_SEMI_BOLD, 14.0)?,
                fmt(icons, DWRITE_FONT_WEIGHT_NORMAL, 16.0)?,
            ];

            let round_cap = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    ..Default::default()
                },
                None,
            )?;

            Ok(Self {
                factory,
                dw,
                formats,
                round_cap,
                rt: None,
                brush: None,
                bitmaps: Vec::new(),
                dc: HDC::default(),
                dib: HBITMAP::default(),
                old: HGDIOBJ::default(),
                px_w: 0,
                px_h: 0,
                dpi: 96.0,
            })
        }
    }

    pub fn scale(&self) -> f32 {
        self.dpi / 96.0
    }

    pub fn px_size(&self) -> (i32, i32) {
        (self.px_w, self.px_h)
    }

    /// Prépare l'image en mémoire pour une surface de `w`×`h` DIP à `dpi`.
    pub fn resize(&mut self, w: f32, h: f32, dpi: u32) -> Result<()> {
        let dpi = dpi.max(96) as f32;
        let px_w = (w * dpi / 96.0).ceil() as i32;
        let px_h = (h * dpi / 96.0).ceil() as i32;
        if px_w == self.px_w && px_h == self.px_h && dpi == self.dpi && !self.dc.is_invalid() {
            return Ok(());
        }
        self.release_surface();
        self.dpi = dpi;
        self.px_w = px_w;
        self.px_h = px_h;
        unsafe {
            self.dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: px_w,
                    biHeight: -px_h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            self.dib = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            self.old = SelectObject(self.dc, self.dib.into());
        }
        self.rt = None;
        self.brush = None;
        self.bitmaps.clear();
        Ok(())
    }

    fn release_surface(&mut self) {
        unsafe {
            if !self.dc.is_invalid() {
                SelectObject(self.dc, self.old);
                let _ = DeleteObject(self.dib.into());
                let _ = DeleteDC(self.dc);
            }
        }
        self.dc = HDC::default();
        self.dib = HBITMAP::default();
    }

    fn ensure_target(&mut self) -> Result<()> {
        if self.rt.is_some() {
            return Ok(());
        }
        unsafe {
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = self.factory.CreateDCRenderTarget(&props)?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = rt.CreateSolidColorBrush(&color(C::hex(0)), None)?;
            self.rt = Some(rt);
            self.brush = Some(brush);
            self.bitmaps.clear();
        }
        Ok(())
    }

    /// Commence une image : tout transparent.
    pub fn begin(&mut self) -> Result<()> {
        self.ensure_target()?;
        let rt = self.rt.as_ref().expect("cible créée");
        unsafe {
            rt.BindDC(
                self.dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: self.px_w,
                    bottom: self.px_h,
                },
            )?;
            rt.BeginDraw();
            rt.SetTransform(&Matrix3x2::identity());
            rt.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
        Ok(())
    }

    pub fn end(&mut self) -> Result<()> {
        let Some(rt) = self.rt.as_ref() else { return Ok(()) };
        let r = unsafe { rt.EndDraw(None, None) };
        if r.is_err() {
            // Cible perdue : on la recrée à la prochaine image.
            self.rt = None;
            self.brush = None;
            self.bitmaps.clear();
        }
        r
    }

    /// Affiche l'image sur l'écran, coin haut-gauche de la fenêtre en (`x`, `y`) pixels.
    pub fn present(&self, hwnd: HWND, x: i32, y: i32) -> Result<()> {
        unsafe {
            let screen = GetDC(None);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let r = UpdateLayeredWindow(
                hwnd,
                Some(screen),
                Some(&POINT { x, y }),
                Some(&SIZE {
                    cx: self.px_w,
                    cy: self.px_h,
                }),
                Some(self.dc),
                Some(&POINT { x: 0, y: 0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            ReleaseDC(None, screen);
            r
        }
    }

    fn rt(&self) -> &ID2D1DCRenderTarget {
        self.rt.as_ref().expect("begin() appelé")
    }

    fn brush(&self, c: C) -> &ID2D1SolidColorBrush {
        let b = self.brush.as_ref().expect("begin() appelé");
        unsafe { b.SetColor(&color(c)) };
        b
    }

    pub fn fill_rrect(&self, r: R, radius: f32, c: C) {
        unsafe { self.rt().FillRoundedRectangle(&rounded(r, radius), self.brush(c)) };
    }

    pub fn stroke_rrect(&self, r: R, radius: f32, c: C, width: f32) {
        unsafe {
            self.rt()
                .DrawRoundedRectangle(&rounded(r, radius), self.brush(c), width, None)
        };
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, radius: f32, c: C) {
        let e = D2D1_ELLIPSE {
            point: Vector2 { x: cx, y: cy },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe { self.rt().FillEllipse(&e, self.brush(c)) };
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, radius: f32, c: C, width: f32) {
        let e = D2D1_ELLIPSE {
            point: Vector2 { x: cx, y: cy },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe { self.rt().DrawEllipse(&e, self.brush(c), width, None) };
    }

    /// Arc de cercle partant du haut, dans le sens horaire, sur `frac` du tour.
    pub fn arc(&self, cx: f32, cy: f32, radius: f32, frac: f32, c: C, width: f32) -> Result<()> {
        let frac = frac.clamp(0.0, 1.0);
        if frac <= 0.001 {
            return Ok(());
        }
        if frac >= 0.999 {
            self.stroke_circle(cx, cy, radius, c, width);
            return Ok(());
        }
        let angle = frac * std::f32::consts::TAU;
        unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(Vector2 { x: cx, y: cy - radius }, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: Vector2 {
                    x: cx + radius * angle.sin(),
                    y: cy - radius * angle.cos(),
                },
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if angle > std::f32::consts::PI {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            self.rt().DrawGeometry(&path, self.brush(c), width, &self.round_cap);
        }
        Ok(())
    }

    fn layout(&self, text: &str, font: Font, w: f32, h: f32, wrap: bool) -> Result<IDWriteTextLayout> {
        let format = &self.formats[font as usize];
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let l = self.dw.CreateTextLayout(&wide, format, w.max(0.0), h.max(0.0))?;
            l.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })?;
            let sign = self.dw.CreateEllipsisTrimmingSign(format)?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            l.SetTrimming(&trimming, &sign)?;
            Ok(l)
        }
    }

    /// Largeur d'un texte sur une ligne.
    pub fn measure(&self, text: &str, font: Font) -> f32 {
        let Ok(l) = self.layout(text, font, 10_000.0, 100.0, false) else {
            return 0.0;
        };
        let mut m = DWRITE_TEXT_METRICS::default();
        match unsafe { l.GetMetrics(&mut m) } {
            Ok(()) => m.widthIncludingTrailingWhitespace,
            Err(_) => 0.0,
        }
    }

    /// Texte sur une ligne, centré verticalement dans `r`, coupé par « … » s'il déborde.
    pub fn text(&self, text: &str, font: Font, r: R, align: Align, c: C) -> Result<()> {
        let l = self.layout(text, font, r.w, r.h, false)?;
        unsafe {
            l.SetTextAlignment(match align {
                Align::Start => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::End => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            self.rt().DrawTextLayout(
                Vector2 { x: r.x, y: r.y },
                &l,
                self.brush(c),
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
        Ok(())
    }

    /// Texte sur plusieurs lignes, coupé à la hauteur de `r`.
    pub fn text_wrap(&self, text: &str, font: Font, r: R, c: C) -> Result<()> {
        let l = self.layout(text, font, r.w, r.h, true)?;
        unsafe {
            l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
            self.rt().DrawTextLayout(
                Vector2 { x: r.x, y: r.y },
                &l,
                self.brush(c),
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
        Ok(())
    }

    /// Image dans un rectangle arrondi (pochette, logo d'appli).
    pub fn image(&mut self, img: &Image, r: R, radius: f32) -> Result<()> {
        let bitmap = self.bitmap(img)?;
        unsafe {
            let rt = self.rt();
            let brush = rt.CreateBitmapBrush(&bitmap, None, None)?;
            let sx = r.w / img.w.max(1) as f32;
            let sy = r.h / img.h.max(1) as f32;
            brush.SetTransform(&(Matrix3x2::scale(sx, sy) * Matrix3x2::translation(r.x, r.y)));
            rt.FillRoundedRectangle(&rounded(r, radius), &brush);
        }
        Ok(())
    }

    fn bitmap(&mut self, img: &Image) -> Result<ID2D1Bitmap> {
        if let Some((_, b)) = self.bitmaps.iter().find(|(id, _)| *id == img.id) {
            return Ok(b.clone());
        }
        let b = unsafe {
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            self.rt().CreateBitmap(
                D2D_SIZE_U {
                    width: img.w,
                    height: img.h,
                },
                Some(img.px.as_ptr() as *const _),
                img.w * 4,
                &props,
            )?
        };
        if self.bitmaps.len() >= 8 {
            self.bitmaps.remove(0);
        }
        self.bitmaps.push((img.id, b.clone()));
        Ok(b)
    }

    /// Limite le dessin à un rectangle arrondi, avec une opacité d'ensemble.
    pub fn push_clip(&self, r: R, radius: f32, opacity: f32) -> Result<()> {
        unsafe {
            let geom: ID2D1Geometry = self
                .factory
                .CreateRoundedRectangleGeometry(&rounded(r, radius))?
                .cast()?;
            let params = D2D1_LAYER_PARAMETERS {
                contentBounds: D2D_RECT_F {
                    left: -1e6,
                    top: -1e6,
                    right: 1e6,
                    bottom: 1e6,
                },
                geometricMask: ManuallyDrop::new(Some(geom)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity,
                opacityBrush: ManuallyDrop::new(None::<ID2D1Brush>),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            self.rt().PushLayer(&params, None);
            let D2D1_LAYER_PARAMETERS {
                geometricMask,
                opacityBrush,
                ..
            } = params;
            drop(ManuallyDrop::into_inner(geometricMask));
            drop(ManuallyDrop::into_inner(opacityBrush));
        }
        Ok(())
    }

    pub fn pop_clip(&self) {
        unsafe { self.rt().PopLayer() };
    }

    /// Agrandit ou réduit ce qui suit autour du point (`cx`, `cy`).
    pub fn scale_around(&self, cx: f32, cy: f32, s: f32) {
        unsafe {
            self.rt()
                .SetTransform(&Matrix3x2::scale_around(s, s, Vector2 { x: cx, y: cy }))
        };
    }

    pub fn reset_transform(&self) {
        unsafe { self.rt().SetTransform(&Matrix3x2::identity()) };
    }
}

impl Drop for Gfx {
    fn drop(&mut self) {
        self.rt = None;
        self.release_surface();
    }
}

/// Première police installée de la liste (la dernière sert de repli).
fn first_font(dw: &IDWriteFactory, names: &[PCWSTR]) -> PCWSTR {
    let mut collection: Option<IDWriteFontCollection> = None;
    if unsafe { dw.GetSystemFontCollection(&mut collection, false) }.is_ok()
        && let Some(c) = collection
    {
        for &name in names {
            let mut index = 0u32;
            let mut exists = BOOL(0);
            if unsafe { c.FindFamilyName(name, &mut index, &mut exists) }.is_ok() && exists.as_bool() {
                return name;
            }
        }
    }
    *names.last().expect("liste non vide")
}
