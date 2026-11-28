use anyhow::{anyhow, Result};
use std::thread::sleep;
use std::time::Duration;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SetCursorPos, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

fn send(inputs: &[INPUT]) -> Result<()> {
    let n = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if n as usize != inputs.len() {
        return Err(anyhow!("SendInput basarisiz ({n}/{})", inputs.len()));
    }
    Ok(())
}

fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

/// Ekran pikselini SendInput'un mutlak (0..65535, tum sanal masaustu) birimine cevirir.
fn to_absolute(x: i32, y: i32) -> (i32, i32) {
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2),
            GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2),
        )
    };
    let nx = ((x - vx) as f64 * 65535.0 / (vw - 1) as f64).round() as i32;
    let ny = ((y - vy) as f64 * 65535.0 / (vh - 1) as f64).round() as i32;
    (nx, ny)
}

/// Konumu olay icinde tasiyan fare olayi. Basma/birakma her zaman (x, y)'de olur;
/// imlecin o anda nerede oldugu ya da hareket olaylarinin islenip islenmedigi onemsizdir.
fn mouse_at(x: i32, y: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    let (dx, dy) = to_absolute(x, y);
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: 0,
                dwFlags: flags | MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Imleci hedefe yumusak bir yolla goturur. Hareket gercek fare olaylariyla yapilir
/// (SetCursorPos degil), boylece tarayici imlecin yerini dogru bilir.
pub fn move_to(x: i32, y: i32) -> Result<()> {
    let (sx, sy) = cursor();
    let dist = (((x - sx).pow(2) + (y - sy).pow(2)) as f32).sqrt();
    let steps = (dist / 40.0).clamp(1.0, 25.0) as i32;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let e = t * t * (3.0 - 2.0 * t); // smoothstep
        let px = (sx as f32 + (x - sx) as f32 * e).round() as i32;
        let py = (sy as f32 + (y - sy) as f32 * e).round() as i32;
        send(&[mouse_at(px, py, MOUSE_EVENT_FLAGS(0))])?;
        sleep(Duration::from_millis(6));
    }
    send(&[mouse_at(x, y, MOUSE_EVENT_FLAGS(0))])?;
    // Yuvarlama yuzunden 1 piksel sapma olduysa tam noktaya oturt
    if cursor() != (x, y) {
        unsafe { SetCursorPos(x, y)? };
        send(&[mouse_at(x, y, MOUSE_EVENT_FLAGS(0))])?;
    }
    Ok(())
}

/// Hedefe gidip tiklar. Tus basiliyken imlec hic hareket etmez (surukleme/secim olmaz).
pub fn click_at(x: i32, y: i32, button: Button, count: u32) -> Result<()> {
    let (down, up, vk) = match button {
        Button::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, VK_LBUTTON),
        Button::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, VK_RBUTTON),
        Button::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, VK_MBUTTON),
    };
    // Onceden basili kalmis bir tus varsa birak (aksi halde hareket = surukleme olur)
    if unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000 != 0 {
        send(&[mouse_at(cursor().0, cursor().1, up)])?;
        sleep(Duration::from_millis(30));
    }
    move_to(x, y)?;
    sleep(Duration::from_millis(60));
    for i in 0..count {
        send(&[mouse_at(x, y, down)])?;
        sleep(Duration::from_millis(35));
        send(&[mouse_at(x, y, up)])?;
        if i + 1 < count {
            sleep(Duration::from_millis(60));
        }
    }
    Ok(())
}

/// Tekerlek: pozitif = yukari, negatif = asagi. 1 "tik" = 120.
pub fn scroll(ticks: i32) -> Result<()> {
    let dir = ticks.signum();
    for _ in 0..ticks.abs() {
        send(&[mouse(MOUSEEVENTF_WHEEL, 120 * dir)])?;
        sleep(Duration::from_millis(25));
    }
    Ok(())
}

/// Metni Unicode olarak yazar (klavye duzeninden bagimsiz, Turkce karakterler dahil).
pub fn type_text(text: &str, delay_ms: u64) -> Result<()> {
    for unit in text.encode_utf16() {
        if unit == '\n' as u16 {
            press("enter")?;
        } else {
            send(&[
                key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE),
                key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
            ])?;
        }
        if delay_ms > 0 {
            sleep(Duration::from_millis(delay_ms));
        }
    }
    Ok(())
}

/// Tus veya kombinasyon: "enter", "ctrl+l", "ctrl+shift+t", "alt+f4", "f5", "a".
pub fn press(combo: &str) -> Result<()> {
    let keys: Vec<VIRTUAL_KEY> = combo.split('+').map(|k| parse_key(k.trim())).collect::<Result<_>>()?;
    for k in &keys {
        send(&[key(*k, 0, ext_flag(*k))])?;
    }
    sleep(Duration::from_millis(20));
    for k in keys.iter().rev() {
        send(&[key(*k, 0, ext_flag(*k) | KEYEVENTF_KEYUP)])?;
    }
    sleep(Duration::from_millis(20));
    Ok(())
}

fn ext_flag(k: VIRTUAL_KEY) -> KEYBD_EVENT_FLAGS {
    match k {
        VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_INSERT
        | VK_DELETE => KEYEVENTF_EXTENDEDKEY,
        _ => KEYBD_EVENT_FLAGS(0),
    }
}

fn parse_key(k: &str) -> Result<VIRTUAL_KEY> {
    let lower = k.to_lowercase();
    let vk = match lower.as_str() {
        "ctrl" | "control" => VK_CONTROL,
        "shift" => VK_SHIFT,
        "alt" => VK_MENU,
        "win" | "meta" | "cmd" => VK_LWIN,
        "enter" | "return" => VK_RETURN,
        "tab" => VK_TAB,
        "esc" | "escape" => VK_ESCAPE,
        "space" => VK_SPACE,
        "backspace" => VK_BACK,
        "delete" | "del" => VK_DELETE,
        "insert" => VK_INSERT,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" => VK_PRIOR,
        "pagedown" => VK_NEXT,
        "left" | "arrowleft" => VK_LEFT,
        "right" | "arrowright" => VK_RIGHT,
        "up" | "arrowup" => VK_UP,
        "down" | "arrowdown" => VK_DOWN,
        s if s.len() > 1 && s.starts_with('f') && s[1..].parse::<u16>().is_ok() => {
            let n: u16 = s[1..].parse().unwrap();
            if !(1..=24).contains(&n) {
                return Err(anyhow!("gecersiz tus: {k}"));
            }
            VIRTUAL_KEY(VK_F1.0 + n - 1)
        }
        s if s.chars().count() == 1 => {
            let c = s.chars().next().unwrap().to_ascii_uppercase();
            if c.is_ascii_alphanumeric() {
                VIRTUAL_KEY(c as u16)
            } else {
                return Err(anyhow!("desteklenmeyen tus: {k} (metin icin type kullan)"));
            }
        }
        _ => return Err(anyhow!("bilinmeyen tus: {k}")),
    };
    Ok(vk)
}
