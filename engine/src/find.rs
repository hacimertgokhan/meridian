use crate::ocr::{OcrResult, Word};

/// Bulunan bir metin eslesmesi (kare koordinatlari).
#[derive(Debug, Clone)]
pub struct Match {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// 1.0 = tam esleme, daha dusuk = kismi
    pub score: f32,
}

impl Match {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// OCR hatalarina ve Turkce buyuk/kucuk harf sorunlarina karsi katlama:
/// kucuk harf + aksan/Turkce karakter sadelestirme + noktalama atma.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'ı' | 'i' | 'î' | 'ï' => 'i',
            'ç' => 'c',
            'ş' => 's',
            'ğ' => 'g',
            'ö' => 'o',
            'ü' | 'û' => 'u',
            'â' | 'à' | 'á' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            c => c,
        })
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Sorguyu (tek kelime veya cok kelimeli ifade) OCR sonucunda arar.
/// Ayni satirdaki ardisik kelimeler birlestirilerek ifade eslesmesi yapilir.
/// Sonuclar skora, sonra yukaridan asagi / soldan saga siralanir.
pub fn find_text(ocr: &OcrResult, query: &str) -> Vec<Match> {
    let q = fold(query);
    if q.is_empty() {
        return vec![];
    }
    let q_tokens = q.split(' ').count();

    // Satirlara gore grupla
    let mut lines: Vec<Vec<&Word>> = Vec::new();
    for w in &ocr.words {
        if lines.len() <= w.line {
            lines.resize_with(w.line + 1, Vec::new);
        }
        lines[w.line].push(w);
    }

    let mut out = Vec::new();
    for line in &lines {
        // Sorgu uzunlugu kadar (ve bir fazlasi) pencereler: "Giriş Yap" -> ["Giriş","Yap"]
        for n in q_tokens..=(q_tokens + 1).min(line.len()) {
            for win in line.windows(n) {
                let joined = win.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
                let f = fold(&joined);
                let score = if f == q {
                    1.0
                } else if n == q_tokens && f.contains(&q) {
                    0.8
                } else {
                    continue;
                };
                out.push(union(win, joined, score));
            }
        }
    }

    // Ayni bolgede ust uste binen eslesmeleri ele (en yuksek skorlu kalsin)
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
    let mut dedup: Vec<Match> = Vec::new();
    for m in out {
        if !dedup.iter().any(|d| overlap(d, &m) > 0.5) {
            dedup.push(m);
        }
    }
    dedup.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap()
            .then((a.y as i32 / 8).cmp(&(b.y as i32 / 8)))
            .then(a.x.partial_cmp(&b.x).unwrap())
    });
    dedup
}

fn union(words: &[&Word], text: String, score: f32) -> Match {
    let x0 = words.iter().map(|w| w.x).fold(f32::MAX, f32::min);
    let y0 = words.iter().map(|w| w.y).fold(f32::MAX, f32::min);
    let x1 = words.iter().map(|w| w.x + w.w).fold(f32::MIN, f32::max);
    let y1 = words.iter().map(|w| w.y + w.h).fold(f32::MIN, f32::max);
    Match { text, x: x0, y: y0, w: x1 - x0, h: y1 - y0, score }
}

fn overlap(a: &Match, b: &Match) -> f32 {
    let ix = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let iy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    if ix <= 0.0 || iy <= 0.0 {
        return 0.0;
    }
    let inter = ix * iy;
    inter / (a.w * a.h).min(b.w * b.h).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, x: f32, line: usize) -> Word {
        Word { text: text.into(), x, y: 10.0 * line as f32, w: 40.0, h: 10.0, line }
    }

    #[test]
    fn fold_turkish() {
        assert_eq!(fold("GİRİŞ  Yap!"), "giris yap");
        assert_eq!(fold("Işık"), "isik");
    }

    #[test]
    fn finds_phrase_across_words() {
        let ocr = OcrResult {
            words: vec![w("Hesabına", 0.0, 0), w("Giriş", 50.0, 0), w("Yap", 100.0, 0), w("Yap", 0.0, 1)],
            lines: vec![],
        };
        let m = find_text(&ocr, "giriş yap");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].x, 50.0);
        assert_eq!(m[0].w, 90.0);
        assert_eq!(m[0].score, 1.0);
    }
}
