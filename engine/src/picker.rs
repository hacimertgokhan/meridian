//! Etkilesimli pencere secici.
//!
//! Fare hangi pencerenin uzerindeyse o pencere parlar; tiklayinca secilir.
//! Secim tiklamasi pencereye ULASMAZ (dusuk seviye fare kancasiyla yutulur).
//! Esc ya da sag tik iptal eder.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::Result;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, PeekMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, MSG, MSLLHOOKSTRUCT, PM_REMOVE, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_RBUTTONDOWN, WM_RBUTTONUP,
};

use crate::error::{err, Code};
use crate::highlight::{Highlight, COLOR_PICK};
use crate::window::{self, WindowInfo};

static PICKED: AtomicIsize = AtomicIsize::new(0);
static CANCELLED: AtomicBool = AtomicBool::new(false);
static SWALLOW_UP: AtomicBool = AtomicBool::new(false);
static BROWSERS_ONLY: AtomicBool = AtomicBool::new(true);

fn acceptable(hwnd: HWND) -> bool {
    match window::info(hwnd.0 as isize) {
        Ok(w) => !BROWSERS_ONLY.load(Ordering::Relaxed) || w.is_browser(),
        Err(_) => false,
    }
}

unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        let msg = wparam.0 as u32;
        match msg {
            WM_LBUTTONDOWN => {
                if let Some(root) = window::root_at(info.pt.x, info.pt.y) {
                    if acceptable(root) {
                        PICKED.store(root.0 as isize, Ordering::SeqCst);
                        SWALLOW_UP.store(true, Ordering::SeqCst);
                        return LRESULT(1);
                    }
                }
            }
            WM_LBUTTONUP if SWALLOW_UP.swap(false, Ordering::SeqCst) => return LRESULT(1),
            WM_RBUTTONDOWN => {
                CANCELLED.store(true, Ordering::SeqCst);
                SWALLOW_UP.store(true, Ordering::SeqCst);
                return LRESULT(1);
            }
            WM_RBUTTONUP if SWALLOW_UP.swap(false, Ordering::SeqCst) => return LRESULT(1),
            _ => {}
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Kullanicinin bir pencere secmesini bekler.
/// `browsers_only`: yalnizca tarayici pencereleri secilebilir.
pub fn pick(browsers_only: bool, timeout: Option<Duration>) -> Result<WindowInfo> {
    PICKED.store(0, Ordering::SeqCst);
    CANCELLED.store(false, Ordering::SeqCst);
    SWALLOW_UP.store(false, Ordering::SeqCst);
    BROWSERS_ONLY.store(browsers_only, Ordering::SeqCst);

    unsafe {
        let module = GetModuleHandleW(None)?;
        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), Some(module.into()), 0)?;
        // Esc'nin onceki basimini temizle
        GetAsyncKeyState(VK_ESCAPE.0 as i32);

        let start = Instant::now();
        let mut hovered: isize = 0;
        let mut glow: Option<Highlight> = None;
        let mut msg = MSG::default();

        let result = loop {
            // Kanca mesajlari bu is parcaciginda islenir: pompalamak zorunlu
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let picked = PICKED.load(Ordering::SeqCst);
            if picked != 0 {
                break window::info(picked);
            }
            if CANCELLED.load(Ordering::SeqCst) || (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000) != 0 {
                break Err(err(Code::Cancelled, "pencere secimi iptal edildi"));
            }
            if timeout.is_some_and(|t| start.elapsed() > t) {
                break Err(err(Code::Timeout, "pencere secilmedi (sure doldu)"));
            }

            // Fare altindaki pencereyi parlat
            let (x, y) = crate::input::cursor();
            let under = window::root_at(x, y).filter(|h| acceptable(*h)).map(|h| h.0 as isize).unwrap_or(0);
            if under != hovered {
                hovered = under;
                glow = (under != 0).then(|| Highlight::show(window::to_hwnd(under), COLOR_PICK));
            }
            std::thread::sleep(Duration::from_millis(15));
        };

        drop(glow);
        let _ = UnhookWindowsHookEx(hook);
        result
    }
}
