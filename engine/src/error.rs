//! Kodlu hatalar. TypeScript tarafinda `MeridianError.code` olarak gorunur.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// Pencere kapandi ya da hic yoktu
    WindowGone,
    /// Hedef nokta baska bir pencerenin altinda kaldi ve one getirilemedi
    TargetOccluded,
    /// Koordinat pencerenin disinda
    OutOfBounds,
    /// Pencere one alinamadi (klavye girdisi guvenli degil)
    FocusFailed,
    /// Aranan yazi bulunamadi / sure doldu
    Timeout,
    NotFound,
    /// Kullanici pencere secimini iptal etti
    Cancelled,
    InvalidParams,
    Engine,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::WindowGone => "WINDOW_GONE",
            Code::TargetOccluded => "TARGET_OCCLUDED",
            Code::OutOfBounds => "OUT_OF_BOUNDS",
            Code::FocusFailed => "FOCUS_FAILED",
            Code::Timeout => "TIMEOUT",
            Code::NotFound => "NOT_FOUND",
            Code::Cancelled => "CANCELLED",
            Code::InvalidParams => "INVALID_PARAMS",
            Code::Engine => "ENGINE_ERROR",
        }
    }
}

#[derive(Debug)]
pub struct MeridianError {
    pub code: Code,
    pub message: String,
}

impl fmt::Display for MeridianError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for MeridianError {}

/// `return Err(err(Code::Timeout, "..."))` kisayolu.
pub fn err(code: Code, message: impl Into<String>) -> anyhow::Error {
    MeridianError { code, message: message.into() }.into()
}

/// Herhangi bir hatanin kodunu cikarir (kodsuzsa ENGINE_ERROR).
pub fn code_of(e: &anyhow::Error) -> Code {
    e.downcast_ref::<MeridianError>().map(|s| s.code).unwrap_or(Code::Engine)
}
