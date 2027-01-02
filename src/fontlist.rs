//! The fonts of Windows as families and styles (`fontstyle`): the Font and
//! Font Style lists of Settings and the fonts of the headings.
//!
//! The names come from the `name` and `fvar` tables of each font
//! (GetFontData), read once and kept until TC restarts (a font installed
//! later shows after that). All the fonts are read in the background when
//! Settings opens (`read_all`); a heading before that reads only the fonts
//! whose name begins with the first word of its family.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::LPARAM;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::fontstyle::{self, Face, Placed, StyleOf, Tables};
use crate::gdi::make_font;

fn wide(s: &[u16]) -> String {
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..end])
}

/// EnumFontFamiliesExW of `name` ("": one entry a font name and charset).
fn enumerate(name: &str) -> Vec<Face> {
    unsafe extern "system" fn each(lf: *const LOGFONTW, _tm: *const TEXTMETRICW, _kind: u32, data: LPARAM) -> i32 {
        let out = unsafe { &mut *(data as *mut Vec<Face>) };
        // The enumeration gives ENUMLOGFONTEXW: the full and the style name after the LOGFONT.
        let e = unsafe { &*(lf as *const ENUMLOGFONTEXW) };
        let lf = &e.elfLogFont;
        let f = Face { name: wide(&lf.lfFaceName), full: wide(&e.elfFullName), style: wide(&e.elfStyle), weight: lf.lfWeight, italic: lf.lfItalic != 0 };
        // Once each font (the enumeration gives one a charset).
        if !out.contains(&f) {
            out.push(f);
        }
        1
    }
    let mut v: Vec<Face> = Vec::new();
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let mut lf: LOGFONTW = std::mem::zeroed();
        lf.lfCharSet = DEFAULT_CHARSET as u8;
        for (d, c) in lf.lfFaceName.iter_mut().zip(name.encode_utf16().take(31)) {
            *d = c;
        }
        EnumFontFamiliesExW(dc, &lf, Some(each), &mut v as *mut Vec<Face> as LPARAM, 0);
        ReleaseDC(std::ptr::null_mut(), dc);
    }
    v
}

/// The font names of Windows (without the vertical @ ones), once each.
fn names() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut v: Vec<String> = enumerate("").into_iter().map(|f| f.name).filter(|n| !n.is_empty() && !n.starts_with('@')).collect();
        v.sort_by_key(|n| n.to_lowercase());
        v.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        v
    })
}

/// The names of a font from its tables; None: a font without them (Type 1,
/// raster).
fn read_tables(f: &Face) -> Option<Tables> {
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let font = make_font(&f.name, -16, f.weight, false);
        let old = SelectObject(dc, font);
        let get = |tag: &[u8; 4]| -> Option<Vec<u8>> {
            let t = u32::from_le_bytes(*tag);
            let n = GetFontData(dc, t, 0, std::ptr::null_mut(), 0);
            if n == GDI_ERROR as u32 || n == 0 {
                return None;
            }
            let mut v = vec![0u8; n as usize];
            (GetFontData(dc, t, 0, v.as_mut_ptr().cast(), n) == n).then_some(v)
        };
        let name = get(b"name");
        let fvar = get(b"fvar");
        SelectObject(dc, old);
        DeleteObject(font);
        DeleteDC(dc);
        fontstyle::tables(&name?, fvar.as_deref())
    }
}

/// The upright fonts of a font name of Windows with their families.
fn placed_of(name: &str) -> Vec<Placed> {
    static BY_NAME: OnceLock<Mutex<HashMap<String, Vec<Placed>>>> = OnceLock::new();
    let key = name.to_lowercase();
    let map = BY_NAME.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = map.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return v;
    }
    let v: Vec<Placed> = enumerate(name)
        .iter()
        .filter(|f| !f.italic)
        .filter_map(|f| fontstyle::place(f, read_tables(f).as_ref()))
        .collect();
    if let Ok(mut m) = map.lock() {
        m.insert(key, v.clone());
    }
    v
}

static ALL: OnceLock<Vec<Placed>> = OnceLock::new();

fn all() -> &'static [Placed] {
    ALL.get_or_init(|| names().iter().flat_map(|n| placed_of(n)).collect())
}

/// Read all the fonts in the background (Settings opens).
pub fn read_all() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_ok() {
        std::thread::spawn(families);
    }
}

/// The families for the Font list.
pub fn families() -> &'static [String] {
    static FAMILIES: OnceLock<Vec<String>> = OnceLock::new();
    FAMILIES.get_or_init(|| fontstyle::families(all()))
}

/// The upright styles of a family, from the lightest.
pub fn styles_of(family: &str) -> Vec<StyleOf> {
    fontstyle::styles(family, all())
}

fn first_word(s: &str) -> String {
    s.split_whitespace().next().unwrap_or("").to_lowercase()
}

/// A font of the INI file (face, weight) as Font and Font Style: the
/// family, its styles, the one shown. None: no such font in Windows.
pub fn resolve(face: &str, weight: i32) -> Option<(String, Vec<StyleOf>, usize)> {
    if face.trim().is_empty() {
        return None;
    }
    // All the fonts are read: from them; else the fonts of the first word
    // (a family not found there: all of them, once).
    if let Some(all) = ALL.get() {
        return fontstyle::resolve(face, weight, all);
    }
    let first = first_word(face);
    let some: Vec<Placed> = names().iter().filter(|n| first_word(n) == first).flat_map(|n| placed_of(n)).collect();
    fontstyle::resolve(face, weight, &some).or_else(|| fontstyle::resolve(face, weight, all()))
}

/// The font of a heading: its Font and Font Style; a font Windows has not:
/// that of the default (`fallback`: face, weight), else the face as it is.
/// GDI gets the name and the weight of the font of the style, not the
/// number of the INI file.
pub fn heading_font(face: &str, weight: i32, height: i32, fallback: (&str, i32)) -> HFONT {
    match resolve(face, weight).or_else(|| resolve(fallback.0, fallback.1)) {
        Some((_, list, i)) => make_font(&list[i].face, height, list[i].weight, false),
        None => make_font(face, height, weight, false),
    }
}

/// Semibold of `face`: its style Semibold, else the nearest to 600 if it
/// is heavier than Medium, else Bold made by Windows.
pub fn semibold_font(face: &str, height: i32) -> HFONT {
    match resolve(face, 600) {
        Some((_, list, i)) if list[i].weight >= 550 => make_font(&list[i].face, height, list[i].weight, false),
        _ => make_font(face, height, FW_BOLD as i32, false),
    }
}
