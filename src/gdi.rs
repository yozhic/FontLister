//! Small GDI helpers: fonts, text, fills, clipboard, colours.

use windows_sys::Win32::Foundation::{GlobalFree, HWND, LPARAM, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::UI::WindowsAndMessaging::{NONCLIENTMETRICSW, SPI_GETCLIENTAREAANIMATION, SPI_GETNONCLIENTMETRICS, SystemParametersInfoW};

/// 0x00BBGGRR from #RRGGBB.
pub const fn rgb(v: u32) -> u32 {
    ((v & 0xFF) << 16) | (v & 0xFF00) | ((v >> 16) & 0xFF)
}

pub fn scale(v: i32, dpi: i32) -> i32 {
    (v * dpi + 48) / 96
}

pub fn rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: r, bottom: b }
}

pub fn in_rect(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub fn fill(dc: HDC, r: &RECT, color: u32) {
    unsafe {
        let b = CreateSolidBrush(color);
        FillRect(dc, r, b);
        DeleteObject(b);
    }
}

/// One-pixel frame.
pub fn frame(dc: HDC, r: &RECT, color: u32) {
    unsafe {
        let b = CreateSolidBrush(color);
        FrameRect(dc, r, b);
        DeleteObject(b);
    }
}

pub fn screen_dpi() -> i32 {
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let dpi = GetDeviceCaps(dc, LOGPIXELSY as _);
        ReleaseDC(std::ptr::null_mut(), dc);
        if dpi > 0 { dpi } else { 96 }
    }
}

/// The Windows message font (face name, height in pixels at the screen DPI).
pub fn message_font() -> (String, i32) {
    let mut ncm: NONCLIENTMETRICSW = unsafe { std::mem::zeroed() };
    ncm.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
    let ok = unsafe { SystemParametersInfoW(SPI_GETNONCLIENTMETRICS, ncm.cbSize, &mut ncm as *mut _ as *mut _, 0) };
    if ok == 0 {
        return ("Segoe UI".into(), -12);
    }
    let lf = &ncm.lfMessageFont;
    let end = lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32);
    (String::from_utf16_lossy(&lf.lfFaceName[..end]), lf.lfHeight)
}

/// Font height in pixels for a size in points.
/// Windows animates controls and elements inside windows (Settings →
/// Accessibility → Visual effects → Animation effects).
pub fn animations_on() -> bool {
    let mut on: i32 = 1;
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut _, 0) };
    ok == 0 || on != 0
}

pub fn pt_to_px(pt: i32, dpi: i32) -> i32 {
    -((pt * dpi + 36) / 72)
}

pub fn make_font(face: &str, height: i32, weight: i32, underline: bool) -> HFONT {
    let mut lf: LOGFONTW = unsafe { std::mem::zeroed() };
    lf.lfHeight = height;
    lf.lfWeight = weight;
    lf.lfUnderline = underline as u8;
    lf.lfCharSet = DEFAULT_CHARSET as _;
    lf.lfOutPrecision = OUT_DEFAULT_PRECIS as _;
    lf.lfClipPrecision = CLIP_DEFAULT_PRECIS as _;
    lf.lfQuality = CLEARTYPE_QUALITY as _;
    for (i, c) in face.encode_utf16().take(31).enumerate() {
        lf.lfFaceName[i] = c;
    }
    unsafe { CreateFontIndirectW(&lf) }
}

/// A font of `face` in `weight`. Windows keeps some weights as families of
/// their own ("Segoe UI Light", "Segoe UI Black"), and a font of the face
/// alone gets only the weights of its family: the nearest weight of the
/// face and of these families, by the rules of CSS.
pub fn style_font(face: &str, height: i32, weight: i32) -> HFONT {
    let (name, w) = weight_face(face, weight);
    make_font(&name, height, w, false)
}

/// The family and weight for `face` in `weight` (kept for the process).
pub fn weight_face(face: &str, weight: i32) -> (String, i32) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static FOUND: OnceLock<Mutex<HashMap<(String, i32), (String, i32)>>> = OnceLock::new();
    let key = (face.to_lowercase(), weight);
    let found = FOUND.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = found.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return v;
    }
    let v = find_weight_face(face, weight);
    if let Ok(mut m) = found.lock() {
        m.insert(key, v.clone());
    }
    v
}

fn find_weight_face(face: &str, weight: i32) -> (String, i32) {
    // (name, weight, italic) of every style the enumeration gives.
    unsafe extern "system" fn each(lf: *const LOGFONTW, _tm: *const TEXTMETRICW, _kind: u32, data: LPARAM) -> i32 {
        let out = unsafe { &mut *(data as *mut Vec<(String, i32, bool)>) };
        let lf = unsafe { &*lf };
        let end = lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32);
        out.push((String::from_utf16_lossy(&lf.lfFaceName[..end]), lf.lfWeight, lf.lfItalic != 0));
        1
    }
    if face.is_empty() {
        return (face.to_string(), weight);
    }
    let dc = unsafe { GetDC(std::ptr::null_mut()) };
    let styles = |name: &str| -> Vec<(String, i32, bool)> {
        let mut v = Vec::new();
        let mut lf: LOGFONTW = unsafe { std::mem::zeroed() };
        lf.lfCharSet = DEFAULT_CHARSET as u8;
        for (d, c) in lf.lfFaceName.iter_mut().zip(name.encode_utf16().take(31)) {
            *d = c;
        }
        unsafe { EnumFontFamiliesExW(dc, &lf, Some(each), &mut v as *mut Vec<(String, i32, bool)> as LPARAM, 0) };
        v
    };
    // The families of the face first; upright styles (italic ones when
    // there are no others).
    let mut have: Vec<(String, i32)> = Vec::new();
    let mut add = |list: Vec<(String, i32, bool)>, name: &str| {
        let upright = list.iter().any(|s| !s.2);
        for (_, w, it) in list {
            if (!it || !upright) && !have.iter().any(|(n, hw)| n == name && *hw == w) {
                have.push((name.to_string(), w));
            }
        }
    };
    let own = styles(face);
    if own.is_empty() {
        unsafe { ReleaseDC(std::ptr::null_mut(), dc) };
        return (face.to_string(), weight);
    }
    add(own, face);
    // The installed families, once for the process.
    static ALL: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| {
        let mut v: Vec<String> = styles("").into_iter().map(|s| s.0).collect();
        v.sort();
        v.dedup();
        v
    });
    for f in all.iter().filter(|n| crate::config::is_weight_family(face, n)) {
        add(styles(f), f);
    }
    unsafe { ReleaseDC(std::ptr::null_mut(), dc) };
    let weights: Vec<i32> = have.iter().map(|h| h.1).collect();
    let Some(w) = crate::config::nearest_weight(weight, &weights) else { return (face.to_string(), weight) };
    let name = have.iter().find(|h| h.1 == w).map_or(face.to_string(), |h| h.0.clone());
    // No heavier style: Windows makes the face bolder itself.
    if name == face && weight >= 600 && w < weight - 100 {
        return (name, weight);
    }
    (name, w)
}

/// An italic font.
pub fn make_font_italic(face: &str, height: i32, weight: i32) -> HFONT {
    let mut lf: LOGFONTW = unsafe { std::mem::zeroed() };
    lf.lfHeight = height;
    lf.lfWeight = weight;
    lf.lfItalic = 1;
    lf.lfCharSet = DEFAULT_CHARSET as _;
    lf.lfOutPrecision = OUT_DEFAULT_PRECIS as _;
    lf.lfClipPrecision = CLIP_DEFAULT_PRECIS as _;
    lf.lfQuality = CLEARTYPE_QUALITY as _;
    for (i, c) in face.encode_utf16().take(31).enumerate() {
        lf.lfFaceName[i] = c;
    }
    unsafe { CreateFontIndirectW(&lf) }
}

pub fn delete_font(f: HFONT) {
    if !f.is_null() {
        unsafe { DeleteObject(f) };
    }
}

pub fn with_font<T>(dc: HDC, f: HFONT, op: impl FnOnce() -> T) -> T {
    let old = unsafe { SelectObject(dc, f) };
    let r = op();
    unsafe { SelectObject(dc, old) };
    r
}

pub fn text_color(dc: HDC, color: u32) {
    unsafe { SetTextColor(dc, color) };
}

/// Finish GDI drawing before pixels are written through `Canvas`.
pub fn flush() {
    unsafe { GdiFlush() };
}

/// Clip drawing to `r` until `unclip`.
pub fn clip(dc: HDC, r: &RECT) {
    unsafe {
        SaveDC(dc);
        IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
    }
}

pub fn unclip(dc: HDC) {
    unsafe { RestoreDC(dc, -1) };
}

pub fn text_width(dc: HDC, s: &str) -> i32 {
    if s.is_empty() {
        return 0;
    }
    let w: Vec<u16> = s.encode_utf16().collect();
    let mut sz = SIZE { cx: 0, cy: 0 };
    unsafe { GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut sz) };
    sz.cx
}

pub fn line_height(dc: HDC) -> i32 {
    let mut tm: TEXTMETRICW = unsafe { std::mem::zeroed() };
    unsafe { GetTextMetricsW(dc, &mut tm) };
    tm.tmHeight.max(1)
}

/// Height above the baseline of the selected font.
pub fn ascent(dc: HDC) -> i32 {
    let mut tm: TEXTMETRICW = unsafe { std::mem::zeroed() };
    unsafe { GetTextMetricsW(dc, &mut tm) };
    tm.tmAscent
}

pub const WRAP: u32 = DT_LEFT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL | DT_EXPANDTABS;
pub const LINE: u32 = DT_LEFT | DT_SINGLELINE | DT_NOPREFIX | DT_VCENTER | DT_END_ELLIPSIS;

/// Draw text. Empty text draws nothing: DrawTextW with length 0 and the
/// dangling pointer of an empty Vec crashed user32 (Bahnschrift.woff, 07.12).
/// The buffer is NUL-terminated so the pointer is always valid.
pub fn draw_text(dc: HDC, s: &str, r: &RECT, flags: u32) {
    if s.is_empty() {
        return;
    }
    let mut w: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let n = w.len() as i32 - 1;
    let mut r = *r;
    unsafe { DrawTextW(dc, w.as_mut_ptr(), n, &mut r, flags) };
}

/// Width of one line as DrawText draws it (with the spacing DrawText uses).
pub fn draw_width(dc: HDC, s: &str) -> i32 {
    if s.is_empty() {
        return 0;
    }
    let mut w: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let n = w.len() as i32 - 1;
    let mut r = rect(0, 0, 0, 0);
    unsafe { DrawTextW(dc, w.as_mut_ptr(), n, &mut r, DT_LEFT | DT_SINGLELINE | DT_NOPREFIX | DT_CALCRECT) };
    r.right - r.left
}

/// Height of wrapped text in `width` pixels.
pub fn text_height(dc: HDC, s: &str, width: i32) -> i32 {
    if s.is_empty() {
        return line_height(dc);
    }
    let mut w: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let n = w.len() as i32 - 1;
    let mut r = rect(0, 0, width.max(1), 0);
    unsafe { DrawTextW(dc, w.as_mut_ptr(), n, &mut r, WRAP | DT_CALCRECT) };
    (r.bottom - r.top).max(line_height(dc))
}

pub fn set_clipboard(hwnd: HWND, text: &str) {
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    let w: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        if !h.is_null() {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                GlobalUnlock(h);
                if SetClipboardData(CF_UNICODETEXT as u32, h).is_null() {
                    GlobalFree(h);
                }
            } else {
                GlobalFree(h);
            }
        }
        CloseClipboard();
    }
}

/// Colours of the interface (COLORREF, 0x00BBGGRR).
#[derive(Clone, Copy)]
pub struct Palette {
    pub back: u32,
    pub text: u32,
    pub dim: u32,
    pub line: u32,
    pub bar: u32,
    /// Also links (Info, the language panel).
    pub accent: u32,
    pub boxed: u32,
    pub head: u32,
    pub hover: u32,
    pub found: u32,
    pub warn: u32,
    /// Coverage bars: characters of the script itself (blue) and shared
    /// ones (Cadet Grey); [Coverage] BaseSet… and AllSets… colours.
    pub own: u32,
    pub shared: u32,
    /// Passed checks (green).
    pub ok: u32,
    /// Caution (red): the reset buttons under the mouse, the characters a
    /// font lacks in the Coverage panels (mixed into the back).
    pub caution: u32,
}

/// The palette of 13 theme colours (0xRRGGBB, the order of
/// config::THEME_COLORS) and the Coverage bar colours `own`, `shared`.
pub const fn palette_of(t: &[u32; 13], own: u32, shared: u32) -> Palette {
    Palette {
        back: rgb(t[0]),
        text: rgb(t[1]),
        dim: rgb(t[2]),
        line: rgb(t[3]),
        bar: rgb(t[4]),
        head: rgb(t[5]),
        boxed: rgb(t[6]),
        accent: rgb(t[7]),
        hover: rgb(t[8]),
        found: rgb(t[9]),
        warn: rgb(t[10]),
        ok: rgb(t[11]),
        caution: rgb(t[12]),
        own: rgb(own),
        shared: rgb(shared),
    }
}

/// Pixels of a 32-bit top-down DIB section (the back buffer): for drawing
/// glyph coverage and anti-aliased shapes directly. Call `GdiFlush` before
/// writing after GDI calls.
#[derive(Clone, Copy)]
pub struct Canvas {
    pub bits: *mut u32,
    pub w: i32,
    pub h: i32,
}

/// COLORREF (0x00BBGGRR) to a DIB pixel (0x00RRGGBB).
fn px_of(c: u32) -> (u32, u32, u32) {
    (c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF)
}

impl Canvas {
    /// Mix `color` over the pixel with coverage `a` (0–255), inside `clip`.
    pub fn blend(&self, x: i32, y: i32, color: u32, a: u32, clip: &RECT) {
        if a == 0 || x < clip.left || y < clip.top || x >= clip.right || y >= clip.bottom || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        unsafe {
            let p = self.bits.add((y * self.w + x) as usize);
            let (r, g, b) = px_of(color);
            let d = *p;
            let (dr, dg, db) = ((d >> 16) & 0xFF, (d >> 8) & 0xFF, d & 0xFF);
            let a = a.min(255);
            let mix = |s: u32, t: u32| (t * (255 - a) + s * a + 127) / 255;
            *p = mix(r, dr) << 16 | mix(g, dg) << 8 | mix(b, db);
        }
    }

    /// Blend a premultiplied BGRA pixel over the destination pixel inside `clip`.
    pub fn blend_premul(&self, x: i32, y: i32, sb: u32, sg: u32, sr: u32, sa: u32, clip: &RECT) {
        if sa == 0 || x < clip.left || y < clip.top || x >= clip.right || y >= clip.bottom || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        unsafe {
            let p = self.bits.add((y * self.w + x) as usize);
            let d = *p;
            let (dr, dg, db) = ((d >> 16) & 0xFF, (d >> 8) & 0xFF, d & 0xFF);
            let inv = 255 - sa.min(255);
            let r = (sr + (dr * inv + 127) / 255).min(255);
            let g = (sg + (dg * inv + 127) / 255).min(255);
            let b = (sb + (db * inv + 127) / 255).min(255);
            *p = (r << 16) | (g << 8) | b;
        }
    }

    /// Glyph coverage (or premultiplied BGRA for color emoji) with its pen
    /// position at (`pen_x`, `base`), each bitmap pixel drawn as `scale`×`scale` pixels.
    pub fn glyph(&self, bm: &crate::render::Bitmap, pen_x: i32, base: i32, color: u32, scale: i32, clip: &RECT) {
        let s = scale.max(1);
        let x0 = pen_x + bm.left * s;
        let y0 = base - bm.top * s;
        if !bm.bgra.is_empty() {
            for y in 0..bm.h as i32 {
                for x in 0..bm.w as i32 {
                    let i = ((y as usize) * bm.w + x as usize) * 4;
                    let (b, g, r, a) = (bm.bgra[i] as u32, bm.bgra[i + 1] as u32, bm.bgra[i + 2] as u32, bm.bgra[i + 3] as u32);
                    if a == 0 {
                        continue;
                    }
                    for dy in 0..s {
                        for dx in 0..s {
                            self.blend_premul(x0 + x * s + dx, y0 + y * s + dy, b, g, r, a, clip);
                        }
                    }
                }
            }
            return;
        }
        for y in 0..bm.h as i32 {
            for x in 0..bm.w as i32 {
                let a = bm.alpha[(y as usize) * bm.w + x as usize] as u32;
                if a == 0 {
                    continue;
                }
                for dy in 0..s {
                    for dx in 0..s {
                        self.blend(x0 + x * s + dx, y0 + y * s + dy, color, a, clip);
                    }
                }
            }
        }
    }

    /// Anti-aliased rounded rectangle with radius `rad` (a pill when rad = h/2).
    pub fn round_rect(&self, l: f32, t: f32, r: f32, b: f32, rad: f32, color: u32, clip: &RECT) {
        for y in t.floor() as i32..b.ceil() as i32 {
            for x in l.floor() as i32..r.ceil() as i32 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                // Distance outside the rounded rectangle (negative inside).
                let qx = (px - (l + r) / 2.0).abs() - ((r - l) / 2.0 - rad);
                let qy = (py - (t + b) / 2.0).abs() - ((b - t) / 2.0 - rad);
                let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
                let cov = (0.5 - out).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(x, y, color, (cov * 255.0) as u32, clip);
                }
            }
        }
    }

    pub fn circle(&self, cx: f32, cy: f32, rad: f32, color: u32, clip: &RECT) {
        self.round_rect(cx - rad, cy - rad, cx + rad, cy + rad, rad, color, clip);
    }
}
