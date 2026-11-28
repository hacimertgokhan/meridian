//! Satir tabanli JSON-RPC sunucusu (stdin/stdout).
//!
//! Istek : {"id": 1, "method": "window.click", "params": {"window": 1234, "x": 10, "y": 20}}
//! Yanit : {"id": 1, "result": ...}  ya da  {"id": 1, "error": {"code": "TARGET_OCCLUDED", "message": "..."}}
//! Olay  : {"event": "ready", "version": "0.1.0"}
//!
//! stdout yalnizca protokole aittir; tani mesajlari stderr'e yazilir.
//! stdin kapaninca (TypeScript sureci bitince) motor da kapanir ve isaretler kalkar.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::panic::AssertUnwindSafe;
use std::time::Duration;

use anyhow::Result;
use base64::Engine as _;
use serde_json::{json, Value};

use crate::error::{code_of, err, Code};
use crate::find::Match;
use crate::highlight::{self, Highlight};
use crate::input::Button;
use crate::ocr::{self, OcrOptions};
use crate::session::Session;
use crate::window::{self, WindowInfo};

pub const PROTOCOL_VERSION: u32 = 1;

fn emit(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

pub fn serve() -> Result<()> {
    emit(&json!({ "event": "ready", "version": env!("CARGO_PKG_VERSION"), "protocol": PROTOCOL_VERSION }));
    let mut glows: HashMap<isize, Highlight> = HashMap::new();

    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let line = line.trim_start_matches('\u{feff}');
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                emit(&json!({ "id": null, "error": { "code": "INVALID_PARAMS", "message": format!("gecersiz JSON: {e}") } }));
                continue;
            }
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| dispatch(&method, &P(&params), &mut glows)));
        let reply = match outcome {
            Ok(Ok(result)) => json!({ "id": id, "result": result }),
            Ok(Err(e)) => json!({ "id": id, "error": { "code": code_of(&e).as_str(), "message": format!("{e:#}") } }),
            Err(_) => json!({ "id": id, "error": { "code": "ENGINE_ERROR", "message": format!("'{method}' islenirken motor coktu") } }),
        };
        emit(&reply);
    }
    Ok(())
}

/// Parametre okuyucu.
struct P<'a>(&'a Value);

impl P<'_> {
    fn get(&self, k: &str) -> Option<&Value> {
        self.0.get(k).filter(|v| !v.is_null())
    }
    fn str(&self, k: &str) -> Result<&str> {
        self.get(k).and_then(Value::as_str).ok_or_else(|| err(Code::InvalidParams, format!("'{k}' (metin) gerekli")))
    }
    fn opt_str(&self, k: &str) -> Option<&str> {
        self.get(k).and_then(Value::as_str)
    }
    fn int(&self, k: &str) -> Result<i64> {
        self.opt_int(k).ok_or_else(|| err(Code::InvalidParams, format!("'{k}' (sayi) gerekli")))
    }
    fn opt_int(&self, k: &str) -> Option<i64> {
        self.get(k).and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64)))
    }
    fn opt_f64(&self, k: &str) -> Option<f64> {
        self.get(k).and_then(Value::as_f64)
    }
    fn opt_bool(&self, k: &str) -> Option<bool> {
        self.get(k).and_then(Value::as_bool)
    }
    fn ms(&self, k: &str, default: u64) -> Duration {
        Duration::from_millis(self.opt_int(k).map(|v| v.max(0) as u64).unwrap_or(default))
    }
    fn session(&self) -> Result<Session> {
        Session::new(self.int("window")? as isize)
    }
    fn ocr(&self) -> OcrOptions {
        OcrOptions {
            lang: self.opt_str("lang").map(str::to_string),
            scale: self.opt_f64("scale").unwrap_or(2.0) as f32,
        }
    }
    fn button(&self) -> Result<Button> {
        Ok(match self.opt_str("button").unwrap_or("left") {
            "left" => Button::Left,
            "right" => Button::Right,
            "middle" => Button::Middle,
            b => return Err(err(Code::InvalidParams, format!("bilinmeyen tus: {b}"))),
        })
    }
}

fn win_json(w: &WindowInfo) -> Value {
    json!({
        "id": w.id,
        "title": w.title,
        "process": w.process,
        "pid": w.pid,
        "browser": w.is_browser(),
        "minimized": w.minimized,
        "bounds": { "x": w.bounds.left, "y": w.bounds.top, "width": w.bounds.width(), "height": w.bounds.height() },
    })
}

fn match_json(m: &Match) -> Value {
    json!({
        "text": m.text,
        "x": m.x.round() as i32,
        "y": m.y.round() as i32,
        "width": m.w.round() as i32,
        "height": m.h.round() as i32,
        "score": m.score,
    })
}

fn dispatch(method: &str, p: &P, glows: &mut HashMap<isize, Highlight>) -> Result<Value> {
    Ok(match method {
        "engine.info" => json!({
            "version": env!("CARGO_PKG_VERSION"),
            "protocol": PROTOCOL_VERSION,
            "platform": "windows",
            "ocrLanguages": ocr::available_languages().unwrap_or_default(),
        }),

        "windows.list" => {
            let all = p.opt_bool("all").unwrap_or(false);
            let list = if all { window::list_windows() } else { window::list_browsers() };
            Value::Array(list.iter().map(win_json).collect())
        }

        "windows.pick" => {
            let all = p.opt_bool("all").unwrap_or(false);
            let timeout = p.opt_int("timeoutMs").map(|t| Duration::from_millis(t.max(0) as u64));
            win_json(&crate::picker::pick(!all, timeout)?)
        }

        "window.info" => win_json(&p.session()?.info()?),

        "window.highlight" => {
            let s = p.session()?;
            let state = p.opt_str("state").unwrap_or("active");
            if state == "off" {
                glows.remove(&s.id);
            } else {
                let color = highlight::color_for(state)
                    .ok_or_else(|| err(Code::InvalidParams, format!("bilinmeyen isaret durumu: {state}")))?;
                match glows.get(&s.id) {
                    Some(g) => g.set_color(color),
                    None => {
                        glows.insert(s.id, Highlight::show(s.hwnd(), color));
                    }
                }
            }
            Value::Null
        }

        "window.focus" => {
            p.session()?.focus()?;
            Value::Null
        }

        "window.screenshot" => {
            let f = p.session()?.capture()?;
            match p.opt_str("path") {
                Some(path) => {
                    f.save_png(path)?;
                    json!({ "width": f.width, "height": f.height, "path": path })
                }
                None => json!({
                    "width": f.width,
                    "height": f.height,
                    "png": base64::engine::general_purpose::STANDARD.encode(f.to_png()?),
                }),
            }
        }

        "window.read" => {
            let (f, r) = p.session()?.read(&p.ocr())?;
            let mut lines: Vec<Value> = r.lines.iter().map(|t| json!({ "text": t, "words": [] })).collect();
            for w in &r.words {
                if let Some(Value::Array(words)) = lines.get_mut(w.line).and_then(|l| l.get_mut("words")) {
                    words.push(json!({
                        "text": w.text,
                        "x": w.x.round() as i32,
                        "y": w.y.round() as i32,
                        "width": w.w.round() as i32,
                        "height": w.h.round() as i32,
                    }));
                }
            }
            json!({ "width": f.width, "height": f.height, "lines": lines })
        }

        "window.findText" => {
            let found = p.session()?.find(p.str("text")?, &p.ocr())?;
            Value::Array(found.iter().map(match_json).collect())
        }

        "window.click" => {
            let s = p.session()?;
            let count = p.opt_int("clickCount").unwrap_or(1).clamp(1, 3) as u32;
            s.click(p.int("x")? as i32, p.int("y")? as i32, p.button()?, count)?;
            Value::Null
        }

        "window.clickText" => {
            let s = p.session()?;
            let count = p.opt_int("clickCount").unwrap_or(1).clamp(1, 3) as u32;
            let nth = p.opt_int("nth").unwrap_or(0).max(0) as usize;
            let m = s.click_text(p.str("text")?, nth, p.button()?, count, p.ms("timeoutMs", 5000), &p.ocr())?;
            match_json(&m)
        }

        "window.waitForText" => {
            let s = p.session()?;
            let visible = p.opt_str("state").unwrap_or("visible") != "hidden";
            match s.wait_text(p.str("text")?, visible, p.ms("timeoutMs", 10_000), &p.ocr())? {
                Some(m) => match_json(&m),
                None => Value::Null,
            }
        }

        "window.type" => {
            let s = p.session()?;
            s.type_text(p.str("text")?, p.opt_int("delayMs").unwrap_or(0).max(0) as u64)?;
            Value::Null
        }

        "window.press" => {
            p.session()?.press(p.str("keys")?)?;
            Value::Null
        }

        "window.scroll" => {
            let s = p.session()?;
            let at = match (p.opt_int("x"), p.opt_int("y")) {
                (Some(x), Some(y)) => Some((x as i32, y as i32)),
                _ => None,
            };
            s.scroll(p.int("ticks")? as i32, at)?;
            Value::Null
        }

        "window.goto" => {
            p.session()?.goto(p.str("url")?)?;
            Value::Null
        }

        "window.waitForIdle" => {
            p.session()?.wait_idle(p.ms("stableMs", 600), p.ms("timeoutMs", 15_000))?;
            Value::Null
        }

        other => return Err(err(Code::InvalidParams, format!("bilinmeyen metot: {other}"))),
    })
}
