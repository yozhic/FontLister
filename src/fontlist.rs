//! The fonts of Windows as families and styles (`fontstyle`): the Font and
//! Font Style lists of Settings and the fonts of the headings. Read once
//! for the process (a font installed later shows after TC restarts).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::LPARAM;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::fontstyle::{self, Face, StyleOf};
use crate::gdi::make_font;

fn face_name(lf: &LOGFONTW) -> String {
    let end = lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32);
    String::from_utf16_lossy(&lf.lfFaceName[..end])
}

/// EnumFontFamiliesExW of `name` ("": one entry a font name and charset).
fn enumerate(name: &str) -> Vec<Face> {
    unsafe extern "system" fn each(lf: *const LOGFONTW, _tm: *const TEXTMETRICW, _kind: u32, data: LPARAM) -> i32 {
        let out = unsafe { &mut *(data as *mut Vec<Face>) };
        // The enumeration gives ENUMLOGFONTEXW: the style name after the LOGFONT.
        let e = unsafe { &*(lf as *const ENUMLOGFONTEXW) };
        let end = e.elfStyle.iter().position(|&c| c == 0).unwrap_or(e.elfStyle.len());
        let lf = &e.elfLogFont;
        out.push(Face { name: face_name(lf), style: String::from_utf16_lossy(&e.elfStyle[..end]), weight: lf.lfWeight, italic: lf.lfItalic != 0 });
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

/// The families for the Font list: font names without the style words.
pub fn families() -> &'static [String] {
    static FAMILIES: OnceLock<Vec<String>> = OnceLock::new();
    FAMILIES.get_or_init(|| fontstyle::families(names().iter().map(String::as_str)))
}

/// The upright styles of a family, from the lightest.
pub fn styles_of(family: &str) -> Vec<StyleOf> {
    static STYLES: OnceLock<Mutex<HashMap<String, Vec<StyleOf>>>> = OnceLock::new();
    let key = family.to_lowercase();
    let map = STYLES.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = map.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return v;
    }
    let mut faces = Vec::new();
    for n in names().iter().filter(|n| fontstyle::family_of(n).eq_ignore_ascii_case(family)) {
        faces.extend(enumerate(n));
    }
    let v = fontstyle::styles(family, &faces);
    if let Ok(mut m) = map.lock() {
        m.insert(key, v.clone());
    }
    v
}

/// A font of the INI file (face, weight 100–900) as Font and Font Style:
/// the family, its styles, the one shown. None: no such font in Windows.
pub fn resolve(face: &str, weight: i32) -> Option<(String, Vec<StyleOf>, usize)> {
    if face.trim().is_empty() {
        return None;
    }
    fontstyle::resolve(face, weight, families(), styles_of)
}

/// The font of a heading: its Font and Font Style; a font Windows has not:
/// that of the default (`fallback`: face, weight), else the face as it is.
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
