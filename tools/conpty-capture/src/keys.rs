//! Key and text encoding for pseudo console input.
//!
//! When the pseudo console has requested win32-input-mode (DECSET 9001), keys are
//! sent as `CSI Vk;Sc;Uc;Kd;Cs;Rc _` records, which carry modifiers that plain VT
//! cannot express (for example Shift+Enter). Otherwise xterm-style bytes are sent.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, VkKeyScanW, MAPVK_VK_TO_VSC,
};

const SHIFT: u32 = 0x10;
const LEFT_CTRL: u32 = 0x08;
const LEFT_ALT: u32 = 0x02;
const ENHANCED: u32 = 0x100;

#[derive(Default, Clone, Copy)]
struct Mods {
    shift: bool,
    ctrl: bool,
    alt: bool,
}

impl Mods {
    fn xterm(self) -> u32 {
        1 + self.shift as u32 + 2 * self.alt as u32 + 4 * self.ctrl as u32
    }
}

fn record(vk: u16, sc: u16, uc: u16, down: bool, cs: u32) -> String {
    format!("\x1b[{vk};{sc};{uc};{};{cs};1_", down as u8)
}

fn scan_code(vk: u16) -> u16 {
    unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 }
}

/// Press and release one key with the given modifiers held, as Windows Terminal does.
fn press(vk: u16, sc: u16, uc: u16, extra: u32, mods: Mods) -> String {
    let mut out = String::new();
    let mut held = 0u32;
    let modifier_keys = [
        (mods.ctrl, 0x11u16, 0x1du16, LEFT_CTRL),
        (mods.alt, 0x12, 0x38, LEFT_ALT),
        (mods.shift, 0x10, 0x2a, SHIFT),
    ];
    for (on, mvk, msc, flag) in modifier_keys {
        if on {
            held |= flag;
            out.push_str(&record(mvk, msc, 0, true, held));
        }
    }
    out.push_str(&record(vk, sc, uc, true, held | extra));
    out.push_str(&record(vk, sc, uc, false, held | extra));
    for (on, mvk, msc, flag) in modifier_keys.iter().rev() {
        if *on {
            held &= !flag;
            out.push_str(&record(*mvk, *msc, 0, false, held));
        }
    }
    out
}

struct Named {
    vk: u16,
    uc: u16,
    enhanced: bool,
    /// xterm final byte or tilde code
    vt: Vt,
}

enum Vt {
    Bytes(&'static str),
    Cursor(char),
    Tilde(u16),
    Ss3(char),
}

fn named(name: &str) -> Option<Named> {
    let n = |vk, uc, enhanced, vt| {
        Some(Named {
            vk,
            uc,
            enhanced,
            vt,
        })
    };
    match name.to_ascii_lowercase().as_str() {
        "enter" | "return" => n(0x0d, 13, false, Vt::Bytes("\r")),
        "esc" | "escape" => n(0x1b, 27, false, Vt::Bytes("\x1b")),
        "tab" => n(0x09, 9, false, Vt::Bytes("\t")),
        "backspace" => n(0x08, 8, false, Vt::Bytes("\x7f")),
        "space" => n(0x20, 32, false, Vt::Bytes(" ")),
        "up" => n(0x26, 0, true, Vt::Cursor('A')),
        "down" => n(0x28, 0, true, Vt::Cursor('B')),
        "right" => n(0x27, 0, true, Vt::Cursor('C')),
        "left" => n(0x25, 0, true, Vt::Cursor('D')),
        "home" => n(0x24, 0, true, Vt::Cursor('H')),
        "end" => n(0x23, 0, true, Vt::Cursor('F')),
        "insert" => n(0x2d, 0, true, Vt::Tilde(2)),
        "delete" => n(0x2e, 0, true, Vt::Tilde(3)),
        "pageup" => n(0x21, 0, true, Vt::Tilde(5)),
        "pagedown" => n(0x22, 0, true, Vt::Tilde(6)),
        "f1" => n(0x70, 0, false, Vt::Ss3('P')),
        "f2" => n(0x71, 0, false, Vt::Ss3('Q')),
        "f3" => n(0x72, 0, false, Vt::Ss3('R')),
        "f4" => n(0x73, 0, false, Vt::Ss3('S')),
        "f5" => n(0x74, 0, false, Vt::Tilde(15)),
        "f6" => n(0x75, 0, false, Vt::Tilde(17)),
        "f7" => n(0x76, 0, false, Vt::Tilde(18)),
        "f8" => n(0x77, 0, false, Vt::Tilde(19)),
        "f9" => n(0x78, 0, false, Vt::Tilde(20)),
        "f10" => n(0x79, 0, false, Vt::Tilde(21)),
        "f11" => n(0x7a, 0, false, Vt::Tilde(23)),
        "f12" => n(0x7b, 0, false, Vt::Tilde(24)),
        _ => None,
    }
}

/// Encode a key such as `Enter`, `Shift+Enter`, `Ctrl+C`, `Alt+Left` or `a`.
pub fn encode_key(spec: &str, win32: bool, application_cursor: bool) -> Result<String, String> {
    let mut mods = Mods::default();
    let parts: Vec<&str> = spec.split('+').collect();
    let (base, prefixes) = if spec.ends_with("++") {
        ("+", &parts[..parts.len() - 2])
    } else {
        (*parts.last().unwrap(), &parts[..parts.len() - 1])
    };
    for m in prefixes {
        match m.to_ascii_lowercase().as_str() {
            "shift" => mods.shift = true,
            "ctrl" | "control" => mods.ctrl = true,
            "alt" | "meta" => mods.alt = true,
            other => return Err(format!("unknown modifier {other:?} in {spec:?}")),
        }
    }
    if let Some(key) = named(base) {
        if win32 {
            let mut uc = key.uc;
            if mods.ctrl && key.vk == 0x0d {
                uc = 10;
            } else if mods.ctrl && key.vk == 0x08 {
                uc = 0x7f;
            }
            let extra = if key.enhanced { ENHANCED } else { 0 };
            return Ok(press(key.vk, scan_code(key.vk), uc, extra, mods));
        }
        let m = mods.xterm();
        return Ok(match key.vt {
            Vt::Bytes(b) => {
                let core = match (b, mods.shift, mods.ctrl) {
                    ("\t", true, _) => "\x1b[Z".to_string(),
                    ("\x7f", _, true) => "\x08".to_string(),
                    _ => b.to_string(),
                };
                if mods.alt {
                    format!("\x1b{core}")
                } else {
                    core
                }
            }
            Vt::Cursor(f) if m == 1 => {
                if application_cursor && matches!(f, 'A' | 'B' | 'C' | 'D' | 'H' | 'F') {
                    format!("\x1bO{f}")
                } else {
                    format!("\x1b[{f}")
                }
            }
            Vt::Cursor(f) => format!("\x1b[1;{m}{f}"),
            Vt::Tilde(c) if m == 1 => format!("\x1b[{c}~"),
            Vt::Tilde(c) => format!("\x1b[{c};{m}~"),
            Vt::Ss3(f) if m == 1 => format!("\x1bO{f}"),
            Vt::Ss3(f) => format!("\x1b[1;{m}{f}"),
        });
    }
    let mut chars = base.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return Err(format!("unknown key {spec:?}"));
    };
    if win32 {
        let unit = c as u32;
        if unit > 0xffff {
            return Err(format!("modified key outside the BMP: {spec:?}"));
        }
        let scan = unsafe { VkKeyScanW(unit as u16) } as u16;
        let vk = if scan == 0xffff { 0 } else { scan & 0xff };
        let mut uc = c as u16;
        if mods.ctrl && c.is_ascii_alphabetic() {
            uc = (c.to_ascii_uppercase() as u16) & 0x1f;
        } else if mods.ctrl && matches!(c, '@' | ' ' | '2') {
            uc = 0;
        } else if mods.ctrl && matches!(c, '[' | '\\' | ']' | '^' | '_') {
            uc = (c as u16) & 0x1f;
        }
        let sc = if vk == 0 { 0 } else { scan_code(vk) };
        return Ok(press(vk, sc, uc, 0, mods));
    }
    let core = if mods.ctrl {
        match c {
            'a'..='z' | 'A'..='Z' => ((c.to_ascii_uppercase() as u8) & 0x1f) as char,
            '@' | ' ' | '2' => '\0',
            '[' | '\\' | ']' | '^' | '_' => ((c as u8) & 0x1f) as char,
            _ => return Err(format!("no VT encoding for {spec:?}")),
        }
        .to_string()
    } else if mods.shift {
        c.to_uppercase().collect()
    } else {
        c.to_string()
    };
    Ok(if mods.alt {
        format!("\x1b{core}")
    } else {
        core
    })
}

/// Encode typed text. Each UTF-16 unit is one key press in win32-input-mode.
pub fn encode_text(text: &str, win32: bool) -> String {
    if !win32 {
        return text.to_string();
    }
    let mut out = String::new();
    let mut buf = [0u16; 2];
    for c in text.chars() {
        let units = c.encode_utf16(&mut buf);
        if units.len() == 1 {
            let scan = unsafe { VkKeyScanW(units[0]) } as u16;
            if scan != 0xffff && (scan >> 8) & 0x6 == 0 {
                let vk = scan & 0xff;
                let cs = if (scan >> 8) & 1 == 1 { SHIFT } else { 0 };
                let sc = scan_code(vk);
                out.push_str(&record(vk, sc, units[0], true, cs));
                out.push_str(&record(vk, sc, units[0], false, cs));
                continue;
            }
        }
        for unit in units.iter() {
            out.push_str(&record(0, 0, *unit, true, 0));
            out.push_str(&record(0, 0, *unit, false, 0));
        }
    }
    out
}
