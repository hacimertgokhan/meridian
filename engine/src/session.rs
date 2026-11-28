//! Tek bir pencereye KILITLI otomasyon oturumu.
//!
//! Butun koordinatlar pencereye goredir (sol ust = 0,0). Her girdi oncesi
//! hedefin gercekten o pencere oldugu dogrulanir; degilse girdi GONDERILMEZ:
//! - tiklama: noktadaki pencere hedef (ya da onun acilir penceresi) olmali
//! - klavye : on plandaki pencere hedef olmali

use anyhow::Result;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;

use crate::capture::{capture_window, Frame};
use crate::error::{err, Code};
use crate::find::{find_text, Match};
use crate::input::{self, Button};
use crate::ocr::{recognize, OcrOptions, OcrResult};
use crate::window::{self, Rect, WindowInfo};

pub struct Session {
    pub id: isize,
}

impl Session {
    /// Pencere kimligiyle baglanir.
    pub fn new(id: isize) -> Result<Self> {
        window::info(id)?;
        Ok(Session { id })
    }

    pub fn hwnd(&self) -> HWND {
        window::to_hwnd(self.id)
    }

    pub fn info(&self) -> Result<WindowInfo> {
        window::info(self.id)
    }

    fn alive(&self) -> Result<()> {
        if !window::exists(self.hwnd()) {
            return Err(err(Code::WindowGone, "hedef pencere kapandi"));
        }
        Ok(())
    }

    pub fn bounds(&self) -> Result<Rect> {
        self.alive()?;
        window::frame_bounds(self.hwnd())
    }

    pub fn focus(&self) -> Result<()> {
        window::focus(self.hwnd())
    }

    pub fn capture(&self) -> Result<Frame> {
        self.alive()?;
        window::restore_no_activate(self.hwnd());
        capture_window(self.hwnd())
    }

    pub fn read(&self, ocr: &OcrOptions) -> Result<(Frame, OcrResult)> {
        let f = self.capture()?;
        let r = recognize(&f, ocr)?;
        Ok((f, r))
    }

    /// Yazi arar; sonuclar pencereye gore koordinatlarda.
    pub fn find(&self, query: &str, ocr: &OcrOptions) -> Result<Vec<Match>> {
        let (_, r) = self.read(ocr)?;
        Ok(find_text(&r, query))
    }

    /// Pencereye gore noktayi ekran noktasina cevirir; pencere disiysa hata.
    pub fn to_screen(&self, x: i32, y: i32) -> Result<(i32, i32)> {
        let b = self.bounds()?;
        if x < 0 || y < 0 || x >= b.width() || y >= b.height() {
            return Err(err(
                Code::OutOfBounds,
                format!("({x},{y}) pencerenin disinda (pencere {}x{})", b.width(), b.height()),
            ));
        }
        Ok((b.left + x, b.top + y))
    }

    /// Ekran noktasinda hedef pencere oldugunu garanti eder.
    /// Nokta zaten gorunuyorsa pencereyi one almaya gerek yok: tiklamanin kendisi
    /// pencereyi etkinlestirir.
    fn ensure_point(&self, sx: i32, sy: i32) -> Result<()> {
        if window::owns_point(self.hwnd(), sx, sy) {
            return Ok(());
        }
        self.focus()?;
        std::thread::sleep(Duration::from_millis(60));
        if window::owns_point(self.hwnd(), sx, sy) {
            Ok(())
        } else {
            Err(err(Code::TargetOccluded, format!("({sx},{sy}) noktasinda hedef pencere yok; tiklama gonderilmedi")))
        }
    }

    /// Klavye girdisinin hedefe gidecegini garanti eder.
    fn ensure_keyboard(&self) -> Result<()> {
        self.alive()?;
        if !window::is_foreground(self.hwnd()) {
            self.focus()?;
        }
        if window::is_foreground(self.hwnd()) {
            Ok(())
        } else {
            Err(err(Code::FocusFailed, "hedef pencere on planda degil; tuslar gonderilmedi"))
        }
    }

    /// Pencereye gore koordinata tiklar.
    pub fn click(&self, x: i32, y: i32, button: Button, count: u32) -> Result<()> {
        let (sx, sy) = self.to_screen(x, y)?;
        self.ensure_point(sx, sy)?;
        input::click_at(sx, sy, button, count)
    }

    pub fn type_text(&self, text: &str, delay_ms: u64) -> Result<()> {
        self.ensure_keyboard()?;
        input::type_text(text, delay_ms)
    }

    pub fn press(&self, keys: &str) -> Result<()> {
        self.ensure_keyboard()?;
        input::press(keys)
    }

    /// Tekerlek; nokta verilmezse pencerenin ortasi.
    pub fn scroll(&self, ticks: i32, at: Option<(i32, i32)>) -> Result<()> {
        let b = self.bounds()?;
        let (x, y) = at.unwrap_or((b.width() / 2, b.height() / 2));
        let (sx, sy) = self.to_screen(x, y)?;
        self.ensure_point(sx, sy)?;
        input::move_to(sx, sy)?;
        input::scroll(ticks)
    }

    /// Yaziyi bekler (`visible=false` ise kaybolmasini bekler).
    pub fn wait_text(&self, query: &str, visible: bool, timeout: Duration, ocr: &OcrOptions) -> Result<Option<Match>> {
        let start = Instant::now();
        loop {
            let found = self.find(query, ocr)?.into_iter().next();
            match (visible, found) {
                (true, Some(m)) => return Ok(Some(m)),
                (false, None) => return Ok(None),
                _ => {}
            }
            if start.elapsed() > timeout {
                let what = if visible { "gorunmedi" } else { "kaybolmadi" };
                return Err(err(Code::Timeout, format!("'{query}' {} ms icinde {what}", timeout.as_millis())));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Yaziyi bulup tiklar.
    pub fn click_text(&self, query: &str, nth: usize, button: Button, count: u32, timeout: Duration, ocr: &OcrOptions) -> Result<Match> {
        let start = Instant::now();
        let m = loop {
            if let Some(m) = self.find(query, ocr)?.into_iter().nth(nth) {
                break m;
            }
            if start.elapsed() > timeout {
                return Err(err(Code::NotFound, format!("'{query}' ekranda bulunamadi")));
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        let (cx, cy) = m.center();
        self.click(cx.round() as i32, cy.round() as i32, button, count)?;
        Ok(m)
    }

    /// Adres cubuguna gidip URL yazar (Ctrl+L + klavye).
    pub fn goto(&self, url: &str) -> Result<()> {
        self.press("ctrl+l")?;
        std::thread::sleep(Duration::from_millis(80));
        self.type_text(url, 0)?;
        self.press("enter")
    }

    /// Ekran degismeyi birakana kadar bekler.
    pub fn wait_idle(&self, stable_for: Duration, timeout: Duration) -> Result<()> {
        let start = Instant::now();
        let mut prev = self.capture()?;
        let mut stable_since = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(150));
            let cur = self.capture()?;
            if cur.diff_ratio(&prev) > 0.002 {
                stable_since = Instant::now();
            }
            if stable_since.elapsed() >= stable_for {
                return Ok(());
            }
            if start.elapsed() > timeout {
                return Err(err(Code::Timeout, format!("ekran {} ms icinde durulmadi", timeout.as_millis())));
            }
            prev = cur;
        }
    }
}
