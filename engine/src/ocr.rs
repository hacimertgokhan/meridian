use anyhow::{anyhow, Result};
use image::{imageops, ImageBuffer, Rgba};
use windows::core::HSTRING;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

use crate::capture::Frame;

/// Tek bir kelime ve karedeki kutusu (kare koordinatlari).
#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub line: usize,
}

impl Word {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

#[derive(Debug, Clone, Default)]
pub struct OcrResult {
    pub words: Vec<Word>,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct OcrOptions {
    /// BCP-47 dil kodu ("tr", "en-US"). None -> kullanici profilindeki diller.
    pub lang: Option<String>,
    /// Kucuk yazilari daha iyi okumak icin buyutme katsayisi (1.0 - 3.0 arasi mantikli).
    pub scale: f32,
}

impl Default for OcrOptions {
    fn default() -> Self {
        OcrOptions { lang: None, scale: 2.0 }
    }
}

/// Makinede kurulu OCR dilleri.
pub fn available_languages() -> Result<Vec<String>> {
    let langs = OcrEngine::AvailableRecognizerLanguages()?;
    Ok(langs.into_iter().filter_map(|l| l.LanguageTag().ok()).map(|s| s.to_string()).collect())
}

/// Kareyi Windows.Media.Ocr ile okur.
pub fn recognize(frame: &Frame, opts: &OcrOptions) -> Result<OcrResult> {
    let scale = opts.scale.clamp(0.25, 4.0);
    let (mut w, mut h, mut pixels) = (frame.width, frame.height, frame.bgra.clone());

    let max = OcrEngine::MaxImageDimension()? as f32;
    let mut eff_scale = scale;
    if (w as f32 * eff_scale).max(h as f32 * eff_scale) > max {
        eff_scale = max / (w.max(h) as f32);
    }
    if (eff_scale - 1.0).abs() > 0.01 {
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_raw(w, h, pixels).ok_or_else(|| anyhow!("gecersiz kare"))?;
        let nw = (w as f32 * eff_scale).round() as u32;
        let nh = (h as f32 * eff_scale).round() as u32;
        let resized = imageops::resize(&img, nw, nh, imageops::FilterType::Triangle);
        w = nw;
        h = nh;
        pixels = resized.into_raw();
    }

    let writer = DataWriter::new()?;
    writer.WriteBytes(&pixels)?;
    let buffer = writer.DetachBuffer()?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, w as i32, h as i32)?;

    let engine = match &opts.lang {
        Some(tag) => {
            let lang = Language::CreateLanguage(&HSTRING::from(tag.as_str()))?;
            if !OcrEngine::IsLanguageSupported(&lang)? {
                return Err(anyhow!(
                    "'{tag}' OCR dili kurulu degil. Kurulu diller: {:?}",
                    available_languages().unwrap_or_default()
                ));
            }
            OcrEngine::TryCreateFromLanguage(&lang)?
        }
        None => OcrEngine::TryCreateFromUserProfileLanguages()?,
    };

    let result = engine.RecognizeAsync(&bitmap)?.get()?;
    let mut out = OcrResult::default();
    for (li, line) in result.Lines()?.into_iter().enumerate() {
        out.lines.push(line.Text()?.to_string());
        for word in line.Words()? {
            let r = word.BoundingRect()?;
            out.words.push(Word {
                text: word.Text()?.to_string(),
                x: r.X / eff_scale,
                y: r.Y / eff_scale,
                w: r.Width / eff_scale,
                h: r.Height / eff_scale,
                line: li,
            });
        }
    }
    Ok(out)
}
