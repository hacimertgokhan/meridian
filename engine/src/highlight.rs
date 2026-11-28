//! Calisilan tarayici penceresini isaretleyen parlayan cerceve.
//!
//! Hedef pencerenin uzerine, tiklamalari gecirgen (click-through), odak almayan,
//! katmanli (per-pixel alpha) bir pencere koyar:
//! - cercevenin disina ve icine yumusak bir isilti
//! - ince parlak bir kenar cizgisi
//! - tum pencere uzerinde cok hafif bir renk tonu
//! Pencere hareket ederse / boyutu degisirse takip eder, kucultulurse gizlenir.
//! Not: OCR icin yapilan PrintWindow yakalamasi bu katmani gormez.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetWindow, IsIconic, IsWindow,
    SetWindowPos, GW_HWNDPREV, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    IsWindowVisible, PeekMessageW, RegisterClassW, ShowWindow, TranslateMessage,
    UpdateLayeredWindow, MSG, PM_REMOVE, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::window::{frame_bounds, Rect};

/// Disa tasan isilti genisligi (px).
const GLOW_OUT: i32 = 18;
/// Ice dogru isilti genisligi (px).
const GLOW_IN: f32 = 14.0;
/// Pencere uzerindeki hafif renk tonunun opakligi (0-255).
const TINT_ALPHA: f32 = 14.0;

pub const COLOR_RUNNING: u32 = 0x00C8FF; // camgobegi
pub const COLOR_OK: u32 = 0x3DDC84; // yesil
pub const COLOR_ERROR: u32 = 0xFF4D4D; // kirmizi
pub const COLOR_PAUSED: u32 = 0xFFC107; // sari
pub const COLOR_PICK: u32 = 0xB388FF; // lila (secici)

/// Protokoldeki durum adini renge cevirir. "#RRGGBB" de kabul edilir.
pub fn color_for(state: &str) -> Option<u32> {
    Some(match state {
        "active" | "running" => COLOR_RUNNING,
        "paused" => COLOR_PAUSED,
        "success" => COLOR_OK,
        "error" => COLOR_ERROR,
        "pick" => COLOR_PICK,
        hex if hex.starts_with('#') && hex.len() == 7 => u32::from_str_radix(&hex[1..], 16).ok()?,
        _ => return None,
    })
}

pub struct Highlight {
    stop: Arc<AtomicBool>,
    color: Arc<AtomicU32>,
    thread: Option<JoinHandle<()>>,
}

impl Highlight {
    /// Hedef pencerenin etrafinda parlamayi baslatir (arka plan is parcacigi).
    pub fn show(target: HWND, rgb: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let color = Arc::new(AtomicU32::new(rgb));
        let (s, c) = (stop.clone(), color.clone());
        let target = target.0 as isize;
        let thread = std::thread::spawn(move || unsafe { run(HWND(target as *mut _), s, c) });
        Highlight { stop, color, thread: Some(thread) }
    }

    pub fn set_color(&self, rgb: u32) {
        self.color.store(rgb, Ordering::Relaxed);
    }
}

impl Drop for Highlight {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

unsafe extern "system" fn wnd_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

unsafe fn run(target: HWND, stop: Arc<AtomicBool>, color: Arc<AtomicU32>) {
    let Ok(module) = GetModuleHandleW(None) else { return };
    let class = w!("MeridianGlow");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: module.into(),
        lpszClassName: class,
        ..Default::default()
    };
    RegisterClassW(&wc); // ikinci kez kaydedilirse hata verir, sorun degil

    // Sahibi (owner) hedef tarayici: boylece Z-sirasinda hep onun hemen ustunde kalir,
    // baska bir pencere one gelince onunla birlikte arkaya gecer.
    let Ok(overlay) = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class,
        w!(""),
        WS_POPUP,
        0,
        0,
        1,
        1,
        Some(target),
        None,
        Some(module.into()),
        None,
    ) else {
        return;
    };

    let mut last: Option<(Rect, u32)> = None;
    let mut visible = false;
    let mut msg = MSG::default();

    while !stop.load(Ordering::Relaxed) {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let alive = IsWindow(Some(target)).as_bool();
        let shown = alive && IsWindowVisible(target).as_bool() && !IsIconic(target).as_bool();
        if !shown {
            if visible {
                let _ = ShowWindow(overlay, SW_HIDE);
                visible = false;
            }
            if !alive {
                break;
            }
        } else if let Ok(fb) = frame_bounds(target) {
            let rgb = color.load(Ordering::Relaxed);
            if last != Some((fb, rgb)) {
                paint(overlay, fb, rgb);
                last = Some((fb, rgb));
            }
            if !visible {
                let _ = ShowWindow(overlay, SW_SHOWNOACTIVATE);
                visible = true;
            }
            // Z-sirasi: overlay tam olarak hedefin bir ustunde dursun. Hedef baska
            // pencerelerin arkasindaysa isilti de onlarin arkasinda kalir.
            let above = GetWindow(target, GW_HWNDPREV).unwrap_or_default();
            if above != overlay {
                let insert_after = if above.is_invalid() { HWND_TOP } else { above };
                let _ = SetWindowPos(
                    overlay,
                    Some(insert_after),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let _ = DestroyWindow(overlay);
}

/// Isiltiyi per-pixel alpha ile cizip katmanli pencereye basar.
unsafe fn paint(overlay: HWND, fb: Rect, rgb: u32) {
    let g = GLOW_OUT;
    let (w, h) = (fb.width() + 2 * g, fb.height() + 2 * g);
    if w <= 0 || h <= 0 {
        return;
    }
    let (cr, cg, cb) = (((rgb >> 16) & 0xFF) as f32, ((rgb >> 8) & 0xFF) as f32, (rgb & 0xFF) as f32);

    let screen = GetDC(None);
    let mem = CreateCompatibleDC(Some(screen));
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let Ok(dib) = CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        return;
    };
    let old = SelectObject(mem, dib.into());
    let px = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);

    // Ic dikdortgen (pencerenin kendisi) overlay koordinatlarinda: [g, w-g) x [g, h-g)
    let (x0, y0, x1, y1) = (g, g, w - g - 1, h - g - 1);
    for y in 0..h {
        let dy_out = (y0 - y).max(y - y1).max(0) as f32;
        for x in 0..w {
            let dx_out = (x0 - x).max(x - x1).max(0) as f32;
            let a = if dx_out > 0.0 || dy_out > 0.0 {
                // Disari: kenardan uzaklastikca sonen isilti (koselerde yuvarlak)
                let d = (dx_out * dx_out + dy_out * dy_out).sqrt();
                let t = (1.0 - d / g as f32).max(0.0);
                150.0 * t * t * t
            } else {
                // Iceri: kenara mesafe
                let d = (x - x0).min(x1 - x).min(y - y0).min(y1 - y) as f32;
                if d < 2.0 {
                    230.0 // parlak kenar cizgisi
                } else {
                    let t = (1.0 - d / GLOW_IN).max(0.0);
                    (90.0 * t * t).max(TINT_ALPHA)
                }
            };
            let i = ((y * w + x) * 4) as usize;
            let af = a / 255.0;
            // Premultiplied BGRA
            px[i] = (cb * af) as u8;
            px[i + 1] = (cg * af) as u8;
            px[i + 2] = (cr * af) as u8;
            px[i + 3] = a as u8;
        }
    }

    let dst = POINT { x: fb.left - g, y: fb.top - g };
    let size = SIZE { cx: w, cy: h };
    let src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let _ = UpdateLayeredWindow(
        overlay,
        Some(screen),
        Some(&dst),
        Some(&size),
        Some(mem),
        Some(&src),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );

    SelectObject(mem, old);
    let _ = DeleteObject(dib.into());
    let _ = DeleteDC(mem);
    ReleaseDC(None, screen);
}
