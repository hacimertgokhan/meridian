//! meridian — gercek tarayicilari ekrandan (DOM olmadan) yoneten otomasyon motoru.
//!
//! Katmanlar:
//! - [`window`]    : pencereleri bul, kalici kimlikle hedefe kilitlen
//! - [`picker`]    : kullanicinin fareyle pencere secmesi
//! - [`capture`]   : pencere goruntusu (BGRA piksel)
//! - [`ocr`]       : Windows.Media.Ocr ile kelime + koordinat
//! - [`find`]      : OCR sonucunda metin/ifade arama
//! - [`input`]     : SendInput ile gercek fare/klavye
//! - [`session`]   : tek pencereye kilitli, korumali ust seviye API
//! - [`highlight`] : calisilan pencerenin parlayan isareti
//! - [`rpc`]       : TypeScript SDK'nin konustugu stdin/stdout protokolu

pub mod capture;
pub mod error;
pub mod find;
pub mod highlight;
pub mod input;
pub mod ocr;
pub mod picker;
pub mod rpc;
pub mod session;
pub mod window;

/// Koordinatlarin fiziksel piksel olmasi icin surec DPI farkindaligini acar.
/// Programin en basinda bir kez cagrilmali.
pub fn init() {
    use windows::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
