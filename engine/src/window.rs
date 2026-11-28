//! Pencere bulma ve pencereye kilitlenme.
//!
//! Her pencere, kapanana kadar degismeyen bir `id` (HWND) ile temsil edilir.
//! Meridian bir kez secilen pencereye baglanir; liste sirasi degisse de hedef sabit kalir.

use anyhow::Result;
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetAncestor, GetForegroundWindow, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
    SetForegroundWindow, ShowWindow, WindowFromPoint, GA_ROOT, GA_ROOTOWNER, SW_RESTORE,
    SW_SHOWNOACTIVATE,
};

use crate::error::{err, Code};

/// Taninan tarayici surecleri.
pub const BROWSERS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "chromium.exe",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

impl From<RECT> for Rect {
    fn from(r: RECT) -> Self {
        Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }
}

#[derive(Debug, Clone)]
pub struct WindowInfo {
    /// Kalici pencere kimligi (HWND)
    pub id: isize,
    pub title: String,
    pub process: String,
    pub pid: u32,
    /// Gorunen cerceve, ekran koordinatlari
    pub bounds: Rect,
    pub minimized: bool,
}

impl WindowInfo {
    pub fn hwnd(&self) -> HWND {
        to_hwnd(self.id)
    }
    pub fn is_browser(&self) -> bool {
        BROWSERS.contains(&self.process.as_str())
    }
}

pub fn to_hwnd(id: isize) -> HWND {
    HWND(id as *mut _)
}

/// Tum gorunur, baslikli ust seviye pencereler (en ustteki ilk).
pub fn list_windows() -> Vec<WindowInfo> {
    let mut handles: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut handles as *mut _ as isize));
    }
    handles.into_iter().filter_map(|h| info(h.0 as isize).ok()).collect()
}

/// Yalnizca tarayici pencereleri.
pub fn list_browsers() -> Vec<WindowInfo> {
    list_windows().into_iter().filter(|w| w.is_browser()).collect()
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<HWND>);
    if is_candidate(hwnd) {
        out.push(hwnd);
    }
    BOOL(1)
}

/// Kullaniciya gosterilebilecek gercek bir uygulama penceresi mi?
fn is_candidate(hwnd: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) == 0 {
            return false;
        }
        let mut cloaked: u32 = 0;
        let cloaked_ok = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok();
        !(cloaked_ok && cloaked != 0)
    }
}

/// Bir pencerenin guncel bilgisi.
pub fn info(id: isize) -> Result<WindowInfo> {
    let hwnd = to_hwnd(id);
    unsafe {
        if id == 0 || !IsWindow(Some(hwnd)).as_bool() {
            return Err(err(Code::WindowGone, format!("pencere {id} artik yok")));
        }
        let len = GetWindowTextLengthW(hwnd);
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd, &mut buf);
        let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        let pid = pid_of(hwnd);
        Ok(WindowInfo {
            id,
            title,
            process: process_name(pid).unwrap_or_default(),
            pid,
            bounds: frame_bounds(hwnd)?,
            minimized: IsIconic(hwnd).as_bool(),
        })
    }
}

fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn process_name(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size);
        let _ = CloseHandle(h);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        path.rsplit('\\').next().map(|s| s.to_lowercase())
    }
}

pub fn exists(hwnd: HWND) -> bool {
    unsafe { IsWindow(Some(hwnd)).as_bool() }
}

/// Pencerenin tam dikdortgeni (gorunmez kenarliklar dahil).
pub fn window_rect(hwnd: HWND) -> Result<Rect> {
    unsafe {
        if !exists(hwnd) {
            return Err(err(Code::WindowGone, "pencere artik yok"));
        }
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r)?;
        Ok(r.into())
    }
}

/// Pencerenin GORUNEN cercevesi. Pencereye gore koordinatlarin (0,0) noktasi burasidir.
pub fn frame_bounds(hwnd: HWND) -> Result<Rect> {
    unsafe {
        let mut r = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut _ as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok()
        {
            return Ok(r.into());
        }
    }
    window_rect(hwnd)
}

pub fn is_minimized(hwnd: HWND) -> bool {
    unsafe { IsIconic(hwnd).as_bool() }
}

/// Kucultulmus pencereyi odagi calmadan geri yukler.
pub fn restore_no_activate(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            std::thread::sleep(std::time::Duration::from_millis(350));
        }
    }
}

/// Bir pencerenin "ailesi": kendisi ya da ona ait acilir pencereler
/// (select menuleri, otomatik tamamlama vb.). Baska bir tarayici penceresi ayni
/// surecte olsa bile aileden SAYILMAZ.
pub fn belongs_to(candidate: HWND, target: HWND) -> bool {
    if candidate.is_invalid() {
        return false;
    }
    unsafe {
        let root = GetAncestor(candidate, GA_ROOT);
        root == target || GetAncestor(root, GA_ROOTOWNER) == target
    }
}

/// Ekrandaki noktada gercekten hedef pencere mi var?
pub fn owns_point(target: HWND, x: i32, y: i32) -> bool {
    let hit = unsafe { WindowFromPoint(POINT { x, y }) };
    belongs_to(hit, target)
}

/// Fare altindaki ust seviye pencere.
pub fn root_at(x: i32, y: i32) -> Option<HWND> {
    unsafe {
        let hit = WindowFromPoint(POINT { x, y });
        if hit.is_invalid() {
            return None;
        }
        let root = GetAncestor(hit, GA_ROOT);
        is_candidate(root).then_some(root)
    }
}

pub fn is_foreground(target: HWND) -> bool {
    belongs_to(unsafe { GetForegroundWindow() }, target)
}

/// Pencereyi one getirir (simge durumundaysa geri yukler).
pub fn focus(hwnd: HWND) -> Result<()> {
    unsafe {
        if !exists(hwnd) {
            return Err(err(Code::WindowGone, "pencere artik yok"));
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        if is_foreground(hwnd) {
            return Ok(());
        }
        // Windows'un "foreground lock" kisitini, su anki on plan penceresinin girdi
        // kuyruguna gecici olarak baglanarak asariz. (ALT hilesi kullanilmaz: tarayicida
        // tek basina ALT, menuye odaklanir ve sonraki tuslar oraya gider.)
        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, None);
        let me = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(me, fg_thread, false);
        }
        for _ in 0..10 {
            if is_foreground(hwnd) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        Err(err(Code::FocusFailed, "pencere one getirilemedi"))
    }
}

/// CLI icin: sayi -> pencere kimligi, metin -> baslik/surec adinda gecen ilk pencere.
pub fn resolve(selector: &str, all: bool) -> Result<WindowInfo> {
    if let Ok(id) = selector.parse::<isize>() {
        return info(id);
    }
    let q = selector.to_lowercase();
    let list = if all { list_windows() } else { list_browsers() };
    list.into_iter()
        .find(|w| w.title.to_lowercase().contains(&q) || w.process.contains(&q))
        .ok_or_else(|| err(Code::NotFound, format!("'{selector}' ile eslesen pencere yok")))
}
