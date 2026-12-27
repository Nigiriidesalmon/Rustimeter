//! One premultiplied BGRA DIB shared by GDI+ and UpdateLayeredWindow.
use crate::config::Language;
use std::{
    cell::Cell,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT, SIZE},
        Graphics::{Gdi::*, GdiPlus::*},
        UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
    },
    core::{GUID, w},
};

pub struct Runtime(usize);
impl Runtime {
    pub fn start(lang: Language) -> Result<Self, String> {
        let mut token = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            SuppressExternalCodecs: 1,
            ..Default::default()
        };
        if unsafe { GdiplusStartup(&mut token, &input, null_mut()) } != 0 {
            return Err(lang
                .text("No se pudo iniciar GDI+.", "Could not start GDI+.")
                .into());
        }
        Result::Ok(Self(token))
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe {
            GdiplusShutdown(self.0);
        }
    }
}
#[derive(Default)]
pub struct Canvas {
    dc: HDC,
    dib: HBITMAP,
    previous: HGDIOBJ,
    image: *mut GpBitmap,
    g: *mut GpGraphics,
    family: *mut GpFontFamily,
    format: *mut GpStringFormat,
    width: i32,
    height: i32,
    shadow: Cell<bool>,
}
struct Stroke(*mut GpPen);
impl Drop for Stroke {
    fn drop(&mut self) {
        unsafe {
            GdipDeletePen(self.0);
        }
    }
}
struct Fill(*mut GpSolidFill);
impl Drop for Fill {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteBrush(self.0.cast());
        }
    }
}
fn stroke(color: u32, weight: f32) -> Stroke {
    let mut pen = null_mut();
    unsafe {
        GdipCreatePen1(color, weight, UnitWorld, &mut pen);
        GdipSetPenStartCap(pen, LineCapRound);
        GdipSetPenEndCap(pen, LineCapRound);
        GdipSetPenLineJoin(pen, LineJoinRound);
    }
    Stroke(pen)
}
fn fill(color: u32) -> Fill {
    let mut brush = null_mut();
    unsafe {
        GdipCreateSolidFill(color, &mut brush);
    }
    Fill(brush)
}

impl Canvas {
    pub fn new(width: f32, height: f32, scale: f32, lang: Language) -> Result<Self, String> {
        let mut c = Self::default();
        c.width = (width * scale).round() as i32;
        c.height = (height * scale).round() as i32;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: c.width,
                biHeight: -c.height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // The DIB backing store stays alive until after the GDI+ image is released.
        let mut pixels = null_mut();
        unsafe {
            c.dc = CreateCompatibleDC(null_mut());
            c.dib = CreateDIBSection(c.dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            if c.dc.is_null() || c.dib.is_null() || pixels.is_null() {
                return Err(lang
                    .text("Error de memoria gráfica.", "Graphics memory error.")
                    .into());
            }
            c.previous = SelectObject(c.dc, c.dib);
            const PARGB32: i32 = 0xE200B;
            if GdipCreateBitmapFromScan0(
                c.width,
                c.height,
                4 * c.width,
                PARGB32,
                pixels.cast(),
                &mut c.image,
            ) != 0
                || GdipGetImageGraphicsContext(c.image.cast(), &mut c.g) != 0
                || GdipCreateFontFamilyFromName(w!("Segoe UI"), null_mut(), &mut c.family) != 0
                || GdipCreateStringFormat(
                    StringFormatFlagsNoWrap | StringFormatFlagsNoClip,
                    0,
                    &mut c.format,
                ) != 0
            {
                return Err(lang
                    .text(
                        "No se pudo preparar el lienzo o la fuente Segoe UI.",
                        "Could not initialize the drawing surface or Segoe UI font.",
                    )
                    .into());
            }
            GdipSetStringFormatLineAlign(c.format, StringAlignmentCenter);
            GdipSetSmoothingMode(c.g, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(c.g, TextRenderingHintAntiAliasGridFit);
            GdipScaleWorldTransform(c.g, scale, scale, MatrixOrderPrepend);
        }
        Result::Ok(c)
    }

    pub fn clear(&self) {
        unsafe {
            GdipGraphicsClear(self.g, 0);
        }
    }
    /// Paint an independent alpha layer. Nested backgrounds never accumulate opacity.
    pub fn background(&self, rect: [f32; 4], radius: f32, rgb: u32, opacity: u8) {
        if opacity == 0 {
            return;
        }
        let [x, y, w, h] = rect;
        let color = (rgb & 0x00ff_ffff) | (((u32::from(opacity) * 255 + 50) / 100) << 24);
        unsafe {
            GdipSetCompositingMode(self.g, CompositingModeSourceCopy);
        }
        self.rect(x, y, w, h, radius, color);
        unsafe {
            GdipSetCompositingMode(self.g, CompositingModeSourceOver);
        }
    }
    pub fn show(&self, window: HWND) -> bool {
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            BlendFlags: 0,
        };
        unsafe {
            GdipFlush(self.g, FlushIntentionSync);
            UpdateLayeredWindow(
                window,
                null_mut(),
                null(),
                &size,
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) != 0
        }
    }

    pub fn save(&self, path: &Path, lang: Language) -> Result<(), String> {
        let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let png = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        let rc = unsafe {
            GdipFlush(self.g, FlushIntentionSync);
            GdipSaveImageToFile(self.image.cast(), file.as_ptr(), &png, null())
        };
        if rc != 0 {
            return Err(format!(
                "{} ({rc}).",
                lang.text("Error de PNG", "PNG error")
            ));
        }
        Result::Ok(())
    }

    pub fn rect(&self, x: f32, y: f32, width: f32, height: f32, radius: f32, color: u32) {
        let brush = fill(color);
        let mut path = null_mut();
        let d = (radius * 2.).min(width).min(height);
        let (right, bottom) = (x + width - d, y + height - d);
        unsafe {
            GdipCreatePath(FillModeWinding, &mut path);
            for (px, py, a) in [
                (x, y, 180.),
                (right, y, 270.),
                (right, bottom, 0.),
                (x, bottom, 90.),
            ] {
                GdipAddPathArc(path, px, py, d, d, a, 90.);
            }
            GdipClosePathFigure(path);
            GdipFillPath(self.g, brush.0.cast(), path);
            GdipDeletePath(path);
        }
    }
    pub fn dot(&self, x: f32, y: f32, r: f32, color: u32) {
        let b = fill(color);
        unsafe {
            GdipFillEllipse(self.g, b.0.cast(), x - r, y - r, r * 2., r * 2.);
        }
    }
    pub fn arc(&self, x: f32, y: f32, r: f32, fraction: f32, weight: f32, color: u32) {
        let p = stroke(color, weight);
        unsafe {
            GdipDrawArc(
                self.g,
                p.0,
                x - r,
                y - r,
                r * 2.,
                r * 2.,
                -90.,
                fraction.clamp(0., 1.) * 360.,
            );
        }
    }
    pub fn line(&self, points: &[(f32, f32)], weight: f32, color: u32) {
        let p = stroke(color, weight);
        let pts: Vec<_> = points.iter().map(|&(x, y)| PointF { X: x, Y: y }).collect();
        unsafe {
            GdipDrawLines(self.g, p.0, pts.as_ptr(), pts.len() as i32);
        }
    }
    pub fn bar(&self, x: f32, y: f32, width: f32, percent: f32, track: u32, accent: u32) {
        self.rect(x, y - 2.5, width, 5., 2.5, track);
        if percent > 0. {
            self.rect(
                x,
                y - 2.5,
                (width * percent / 100.).clamp(2., width),
                5.,
                2.5,
                accent,
            );
        }
    }
    pub fn chart(&self, bounds: [f32; 4], data: &[f32], color: u32, relative: bool) {
        let [x, y, width, h] = bounds;
        if data.len() < 2 {
            return;
        }
        let (a, b) = if relative {
            let lo = data.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = data.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let pad = ((hi - lo) * 0.12).max(0.25);
            (lo - pad, hi + pad)
        } else {
            (0., 100.)
        };
        let pts: Vec<_> = data
            .iter()
            .enumerate()
            .map(|(i, v)| {
                (
                    x + width * i as f32 / (data.len() - 1) as f32,
                    y + h / 2. - (v - a) / (b - a) * h,
                )
            })
            .collect();
        self.line(&pts, 1.65, color);
        if let Some(&(x, y)) = pts.last() {
            self.dot(x, y, 2.1, color);
        }
    }
    pub fn set_shadow(&self, on: bool) {
        self.shadow.set(on);
    }
    pub fn text(&self, x: f32, y: f32, size: f32, bold: bool, color: u32, s: &str) {
        let brush = fill(color);
        let mut font = null_mut();
        let chars: Vec<_> = s.encode_utf16().collect();
        let rect = RectF {
            X: x - size * 0.15,
            Y: y - 16.,
            Width: 400.,
            Height: 32.,
        };
        unsafe {
            if GdipCreateFont(self.family, size, i32::from(bold), UnitPixel, &mut font) == 0 {
                if self.shadow.get() && (color >> 24) > 0x40 {
                    let drop_brush = fill(0xb800_0000);
                    let shadow_rect = RectF {
                        X: rect.X + 1.2,
                        Y: rect.Y + 1.2,
                        ..rect
                    };
                    GdipDrawString(
                        self.g,
                        chars.as_ptr(),
                        chars.len() as i32,
                        font,
                        &shadow_rect,
                        self.format,
                        drop_brush.0.cast(),
                    );
                }
                GdipDrawString(
                    self.g,
                    chars.as_ptr(),
                    chars.len() as i32,
                    font,
                    &rect,
                    self.format,
                    brush.0.cast(),
                );
                GdipDeleteFont(font);
            }
        }
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            if !self.format.is_null() {
                GdipDeleteStringFormat(self.format);
            }
            if !self.family.is_null() {
                GdipDeleteFontFamily(self.family);
            }
            if !self.g.is_null() {
                GdipDeleteGraphics(self.g);
            }
            if !self.image.is_null() {
                GdipDisposeImage(self.image.cast());
            }
            if !self.previous.is_null() {
                SelectObject(self.dc, self.previous);
            }
            if !self.dib.is_null() {
                DeleteObject(self.dib);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}
