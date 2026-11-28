use anyhow::{anyhow, Result};
use std::path::Path;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
    SRCCOPY,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};

use crate::window::{frame_bounds, window_rect, Rect};

/// PW_RENDERFULLCONTENT: Chromium/Firefox gibi GPU hizlandirmali icerigi de cizdirir.
const PW_RENDERFULLCONTENT: u32 = 0x2;

/// Yakalanmis bir kare. Pikseller BGRA, ust-alt sirali.
/// `origin`, karenin (0,0) pikselinin ekrandaki konumudur.
#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    pub origin: (i32, i32),
}

impl Frame {
    /// Kare koordinatini ekran koordinatina cevirir.
    pub fn to_screen(&self, x: f32, y: f32) -> (i32, i32) {
        (self.origin.0 + x.round() as i32, self.origin.1 + y.round() as i32)
    }

    pub fn save_png(&self, path: impl AsRef<Path>) -> Result<()> {
        let mut rgba = self.bgra.clone();
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        image::save_buffer(path, &rgba, self.width, self.height, image::ColorType::Rgba8)?;
        Ok(())
    }

    /// PNG olarak bellege kodlar.
    pub fn to_png(&self) -> Result<Vec<u8>> {
        use image::ImageEncoder;
        let mut rgba = self.bgra.clone();
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out).write_image(
            &rgba,
            self.width,
            self.height,
            image::ExtendedColorType::Rgba8,
        )?;
        Ok(out)
    }

    /// Karenin bir bolgesini kirpar (kare koordinatlarinda).
    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Frame {
        let x = x.min(self.width);
        let y = y.min(self.height);
        let w = w.min(self.width - x);
        let h = h.min(self.height - y);
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for row in y..y + h {
            let start = ((row * self.width + x) * 4) as usize;
            out.extend_from_slice(&self.bgra[start..start + (w * 4) as usize]);
        }
        Frame { width: w, height: h, bgra: out, origin: (self.origin.0 + x as i32, self.origin.1 + y as i32) }
    }

    /// Iki kare arasindaki farkli piksel orani (0.0 - 1.0). Sayfa "durdu mu" tespiti icin.
    pub fn diff_ratio(&self, other: &Frame) -> f32 {
        if self.width != other.width || self.height != other.height {
            return 1.0;
        }
        let total = (self.width * self.height) as usize;
        let mut changed = 0usize;
        for (a, b) in self.bgra.chunks_exact(4).zip(other.bgra.chunks_exact(4)) {
            let d = (a[0] as i32 - b[0] as i32).abs()
                + (a[1] as i32 - b[1] as i32).abs()
                + (a[2] as i32 - b[2] as i32).abs();
            if d > 24 {
                changed += 1;
            }
        }
        changed as f32 / total as f32
    }
}

/// Pencereyi yakalar. Once PrintWindow (pencere ortulu olsa bile calisir),
/// basarisiz olursa ekrandan BitBlt.
pub fn capture_window(hwnd: HWND) -> Result<Frame> {
    let r = window_rect(hwnd)?;
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, r.width(), r.height());
        let old = SelectObject(mem, bmp.into());

        let ok = PrintWindow(hwnd, mem, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool();
        if !ok {
            BitBlt(mem, 0, 0, r.width(), r.height(), Some(screen), r.left, r.top, SRCCOPY)?;
        }
        let result = read_bitmap(mem, bmp, r);

        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);

        // Gorunmez kenarliklari kirp: kare (0,0) = pencerenin gorunen sol ust kosesi
        let full = result?;
        let fb = frame_bounds(hwnd).unwrap_or(r);
        let dx = (fb.left - r.left).max(0) as u32;
        let dy = (fb.top - r.top).max(0) as u32;
        Ok(full.crop(dx, dy, fb.width().max(1) as u32, fb.height().max(1) as u32))
    }
}

/// Ekranin bir bolgesini yakalar (ne gorunuyorsa o).
pub fn capture_screen(r: Rect) -> Result<Frame> {
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, r.width(), r.height());
        let old = SelectObject(mem, bmp.into());
        let blt = BitBlt(mem, 0, 0, r.width(), r.height(), Some(screen), r.left, r.top, SRCCOPY);
        let result = blt.map_err(Into::into).and_then(|_| read_bitmap(mem, bmp, r));
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        result
    }
}

unsafe fn read_bitmap(dc: HDC, bmp: HBITMAP, r: Rect) -> Result<Frame> {
    let (w, h) = (r.width(), r.height());
    if w <= 0 || h <= 0 {
        return Err(anyhow!("gecersiz pencere boyutu {w}x{h} (simge durumunda olabilir)"));
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // negatif = ust-alt sirali
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let lines = GetDIBits(dc, bmp, 0, h as u32, Some(buf.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
    if lines == 0 {
        return Err(anyhow!("GetDIBits basarisiz"));
    }
    for px in buf.chunks_exact_mut(4) {
        px[3] = 255;
    }
    Ok(Frame { width: w as u32, height: h as u32, bgra: buf, origin: (r.left, r.top) })
}
