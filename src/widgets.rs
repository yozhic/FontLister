//! Small controls drawn by the plugin: switches, check boxes, segmented
//! buttons, icons, the filter field and row, progress bars, the shadow of a
//! panel. Shared by the Glyphs, Coverage and Info tabs.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{HDC, HFONT};

use crate::gdi::{self, Canvas, Palette, draw_text, fill, rect, scale, text_width, with_font};
use crate::icons;

thread_local! {
    /// A region the pixel drawing of switches and sliders stays inside (a
    /// scrolled panel); GDI text is clipped with `gdi::clip`.
    static LIMIT: std::cell::Cell<Option<RECT>> = const { std::cell::Cell::new(None) };
}

/// Keep the pixels of switches and sliders inside `r` (None: no limit).
pub fn limit(r: Option<RECT>) {
    LIMIT.with(|l| l.set(r));
}

/// `r` cut to the limit.
fn limited(r: &RECT) -> RECT {
    match LIMIT.with(|l| l.get()) {
        Some(c) => rect(r.left.max(c.left), r.top.max(c.top), r.right.min(c.right), r.bottom.min(c.bottom)),
        None => *r,
    }
}

/// A switch ("pill") with its label on the right.
#[allow(clippy::too_many_arguments)]
pub fn switch(dc: HDC, canvas: Canvas, font: HFONT, pal: &Palette, dpi: i32, r: &RECT, on: bool, enabled: bool, label: &str, hover: bool) {
    let (w, h) = (scale(28, dpi) as f32, scale(14, dpi) as f32);
    let l = r.left as f32;
    let t = (r.top + r.bottom) as f32 / 2.0 - h / 2.0;
    gdi::flush();
    let clip = limited(r);
    let track = if !enabled {
        pal.line
    } else if on {
        pal.accent
    } else if hover {
        pal.text
    } else {
        pal.dim
    };
    if on {
        canvas.round_rect(l, t, l + w, t + h, h / 2.0, track, &clip);
        canvas.circle(l + w - h / 2.0, t + h / 2.0, h / 2.0 - scale(3, dpi) as f32, pal.back, &clip);
    } else {
        canvas.round_rect(l, t, l + w, t + h, h / 2.0, track, &clip);
        canvas.round_rect(l + 1.0, t + 1.0, l + w - 1.0, t + h - 1.0, h / 2.0 - 1.0, pal.bar, &clip);
        canvas.circle(l + h / 2.0, t + h / 2.0, h / 2.0 - scale(3, dpi) as f32, track, &clip);
    }
    with_font(dc, font, || {
        gdi::text_color(dc, if enabled { pal.text } else { pal.dim });
        draw_text(dc, label, &rect(r.left + w as i32 + scale(8, dpi), r.top, r.right, r.bottom), gdi::LINE);
    });
}

/// Width of a switch with its label.
pub fn switch_width(dc: HDC, font: HFONT, dpi: i32, label: &str) -> i32 {
    scale(38, dpi) + with_font(dc, font, || text_width(dc, label))
}

/// A Lucide icon centred in `r`. Call `gdi::flush` before.
pub fn icon(canvas: Canvas, shape: icons::Icon, r: &RECT, size: i32, color: u32, clip: &RECT) {
    let (x0, y0) = (r.left + (r.right - r.left - size) / 2, r.top + (r.bottom - r.top - size) / 2);
    for (x, y, a) in icons::raster(shape, x0, y0, size) {
        canvas.blend(x, y, color, a as u32, clip);
    }
}

/// A progress bar in two parts, percent 0–100 each: `own` (characters of
/// the script itself, blue), then `shared` (Cadet Grey). A part that is not 0 is at least a dot.
/// Call `gdi::flush` before.
pub fn progress(canvas: Canvas, pal: &Palette, r: &RECT, own: u32, shared: u32, clip: &RECT) {
    let (l, t, rr, b) = (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
    if rr - l < 4.0 {
        return;
    }
    let (h, rad) = (b - t, (b - t) / 2.0);
    canvas.round_rect(l, t, rr, b, rad, pal.line, clip);
    let width = |p: u32| (rr - l) * p.min(100) as f32 / 100.0;
    let own_w = if own > 0 { width(own).max(h) } else { 0.0 };
    if shared > 0 {
        let all = width(own + shared).max(own_w + h * 0.75).max(h).min(rr - l);
        canvas.round_rect(l, t, l + all, b, rad, pal.shared, clip);
    }
    if own > 0 {
        canvas.round_rect(l, t, l + own_w.min(rr - l), b, rad, pal.own, clip);
    }
}

/// Size of the box of a check box.
fn check_box(dpi: i32) -> i32 {
    scale(16, dpi)
}

/// Width of a check box with its label.
pub fn checkbox_width(dc: HDC, font: HFONT, dpi: i32, label: &str) -> i32 {
    check_box(dpi) + scale(8, dpi) + with_font(dc, font, || text_width(dc, label))
}

/// A check box (Windows 11 look: a blue square with a white tick) with its
/// label on the right.
#[allow(clippy::too_many_arguments)]
pub fn checkbox(dc: HDC, canvas: Canvas, font: HFONT, pal: &Palette, dpi: i32, r: &RECT, on: bool, label: &str, hover: bool) {
    let s = check_box(dpi);
    let (l, t) = (r.left, (r.top + r.bottom - s) / 2);
    gdi::flush();
    let (lf, tf, sf) = (l as f32, t as f32, s as f32);
    let rad = scale(3, dpi) as f32;
    if on {
        canvas.round_rect(lf, tf, lf + sf, tf + sf, rad, if hover { icons::mix(pal.accent, pal.text, 50) } else { pal.accent }, r);
        icon(canvas, icons::CHECK, &rect(l, t, l + s, t + s), s - scale(2, dpi), pal.back, r);
    } else {
        canvas.round_rect(lf, tf, lf + sf, tf + sf, rad, if hover { pal.text } else { pal.dim }, r);
        canvas.round_rect(lf + 1.0, tf + 1.0, lf + sf - 1.0, tf + sf - 1.0, rad - 1.0, pal.back, r);
    }
    with_font(dc, font, || {
        gdi::text_color(dc, pal.text);
        draw_text(dc, label, &rect(l + s + scale(8, dpi), r.top, r.right, r.bottom), gdi::LINE);
    });
}

/// Segmented buttons: the frame and its parts.
#[derive(Clone, Copy)]
pub struct Segmented<const N: usize = 2> {
    pub frame: RECT,
    pub parts: [RECT; N],
}

/// Segmented buttons of equal width for these labels, right edge `right`,
/// vertically centred on `mid`.
pub fn segmented_at<const N: usize>(dc: HDC, font: HFONT, dpi: i32, labels: [&str; N], right: i32, mid: i32) -> Segmented<N> {
    let w = with_font(dc, font, || labels.iter().map(|l| text_width(dc, l)).max().unwrap_or(0)) + scale(32, dpi);
    let (h, inset) = (scale(30, dpi), scale(3, dpi));
    let frame = rect(right - N as i32 * w - 2 * inset, mid - h / 2, right, mid - h / 2 + h);
    let part = |i: i32| rect(frame.left + inset + i * w, frame.top + inset, frame.left + inset + (i + 1) * w, frame.bottom - inset);
    Segmented { frame, parts: std::array::from_fn(|i| part(i as i32)) }
}

/// Draw segmented buttons. `strong`: the chosen part in the accent colour
/// (Character sets); else a grey part (Hyperglot | Unicode).
#[allow(clippy::too_many_arguments)]
pub fn segmented<const N: usize>(dc: HDC, canvas: Canvas, font: HFONT, pal: &Palette, dpi: i32, s: &Segmented<N>, labels: [&str; N], chosen: usize, hover: Option<usize>, strong: bool) {
    gdi::flush();
    let f = &s.frame;
    let rad = scale(6, dpi) as f32;
    let (l, t, r, b) = (f.left as f32, f.top as f32, f.right as f32, f.bottom as f32);
    canvas.round_rect(l, t, r, b, rad, pal.line, f);
    canvas.round_rect(l + 1.0, t + 1.0, r - 1.0, b - 1.0, rad - 1.0, if strong { pal.back } else { pal.bar }, f);
    for (i, p) in s.parts.iter().enumerate() {
        let fill = if i == chosen {
            Some(if strong { pal.accent } else { pal.hover })
        } else if hover == Some(i) {
            Some(icons::mix(if strong { pal.back } else { pal.bar }, pal.hover, 160))
        } else {
            None
        };
        if let Some(c) = fill {
            canvas.round_rect(p.left as f32, p.top as f32, p.right as f32, p.bottom as f32, rad - 2.0, c, f);
        }
    }
    with_font(dc, font, || {
        for (i, p) in s.parts.iter().enumerate() {
            let color = match (i == chosen, strong) {
                (true, true) => pal.back,
                (true, false) => pal.text,
                _ if hover == Some(i) => pal.text,
                _ => pal.dim,
            };
            gdi::text_color(dc, color);
            draw_text(dc, labels[i], p, windows_sys::Win32::Graphics::Gdi::DT_CENTER | gdi::LINE);
        }
    });
}

/// A light shadow around a rounded frame (corner radius `rad`), `band` px
/// wide, darkest (`alpha`, 0–255) next to it; the corners outside the
/// rounding are shaded too (no light corners between the frame and its
/// shadow).
pub fn shadow_round(canvas: Canvas, frame: &RECT, rad: f32, band: i32, alpha: u32, clip: &RECT) {
    let band_f = band.max(1) as f32;
    let (l, t, r, b) = (frame.left as f32, frame.top as f32, frame.right as f32, frame.bottom as f32);
    for y in frame.top - band..frame.bottom + band {
        for x in frame.left - band..frame.right + band {
            let d = round_rect_sd(x as f32 + 0.5, y as f32 + 0.5, l, t, r, b, rad);
            if d <= 0.0 {
                continue;
            }
            let k = (1.0 - (d - 0.5).max(0.0) / band_f).max(0.0);
            let a = (alpha as f32 * k * k) as u32;
            if a > 0 {
                canvas.blend(x, y, 0, a, clip);
            }
        }
    }
}

/// The pixels of `r` (inside the canvas), row by row.
pub fn snapshot(canvas: Canvas, r: &RECT) -> Vec<u32> {
    let r = inside(canvas, r);
    let mut out = Vec::with_capacity(((r.right - r.left).max(0) * (r.bottom - r.top).max(0)) as usize);
    for y in r.top..r.bottom {
        for x in r.left..r.right {
            out.push(unsafe { *canvas.bits.add((y * canvas.w + x) as usize) });
        }
    }
    out
}

/// Mix the pixels of `r` back towards `saved` (from `snapshot`): `alpha` 0
/// gives `saved`, 1 keeps what is drawn now.
pub fn fade_over(canvas: Canvas, r: &RECT, saved: &[u32], alpha: f32) {
    let r = inside(canvas, r);
    let k = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
    let mix = |a: u32, b: u32| -> u32 {
        let ch = |s: u32| ((((a >> s) & 0xFF) * (256 - k) + ((b >> s) & 0xFF) * k) >> 8) << s;
        ch(0) | ch(8) | ch(16)
    };
    let mut i = 0;
    for y in r.top..r.bottom {
        for x in r.left..r.right {
            let Some(&old) = saved.get(i) else { return };
            let p = unsafe { canvas.bits.add((y * canvas.w + x) as usize) };
            unsafe { *p = mix(old, *p) };
            i += 1;
        }
    }
}

fn inside(canvas: Canvas, r: &RECT) -> RECT {
    rect(r.left.max(0), r.top.max(0), r.right.min(canvas.w), r.bottom.min(canvas.h))
}

fn filter_icon(dpi: i32) -> i32 {
    scale(14, dpi)
}

/// The clear button at the right end of a filter field.
fn filter_clear_rect(f: &RECT, dpi: i32) -> RECT {
    let b = scale(22, dpi).min(f.bottom - f.top - 4).max(8);
    let top = (f.top + f.bottom - b) / 2;
    rect(f.right - scale(4, dpi) - b, top, f.right - scale(4, dpi), top + b)
}

/// The clear button at the right end of a filter row.
pub fn filter_row_clear_rect(row: &RECT, dpi: i32) -> RECT {
    let mut r = filter_clear_rect(row, dpi);
    r.left -= scale(12, dpi);
    r.right -= scale(12, dpi);
    r
}

/// Where the EDIT control of a filter row goes: after the funnel at
/// `funnel_x`.
pub fn filter_row_edit_rect(row: &RECT, funnel_x: i32, dpi: i32, font_h: i32) -> RECT {
    let left = funnel_x + filter_icon(dpi) + scale(10, dpi);
    let right = filter_row_clear_rect(row, dpi).left - scale(4, dpi);
    let h = (font_h + scale(4, dpi)).min(row.bottom - row.top - 2);
    let top = (row.top + row.bottom - h) / 2;
    rect(left, top, right.max(left + 1), top + h)
}

/// A filter row: the funnel at `funnel_x` and, with text, the clear cross.
#[allow(clippy::too_many_arguments)]
pub fn filter_row_icons(dc: HDC, canvas: Canvas, pal: &Palette, dpi: i32, row: &RECT, funnel_x: i32, has_text: bool, clear_hover: bool) {
    let size = filter_icon(dpi);
    let c = filter_row_clear_rect(row, dpi);
    if has_text && clear_hover {
        fill(dc, &c, pal.hover);
    }
    gdi::flush();
    icon(canvas, icons::FUNNEL, &rect(funnel_x, row.top, funnel_x + size, row.bottom), size, pal.dim, row);
    if has_text {
        icon(canvas, icons::X, &c, size, if clear_hover { pal.text } else { pal.dim }, row);
    }
}

/// A slider: its label on the left and its value on the right above the
/// rail, the knob at `t` (0–1).
#[allow(clippy::too_many_arguments)]
pub fn slider(dc: HDC, canvas: Canvas, font: HFONT, pal: &Palette, dpi: i32, r: &RECT, label: &str, value: &str, t: f32, hot: bool) {
    let mid = (r.top + r.bottom) / 2;
    with_font(dc, font, || {
        gdi::text_color(dc, pal.dim);
        let flags = windows_sys::Win32::Graphics::Gdi::DT_VCENTER | windows_sys::Win32::Graphics::Gdi::DT_SINGLELINE | windows_sys::Win32::Graphics::Gdi::DT_NOPREFIX;
        // The label stops before the value, cut with an ellipsis.
        let vw = text_width(dc, value);
        let lr = rect(r.left, r.top, (r.right - vw - scale(8, dpi)).max(r.left), mid);
        draw_text(dc, label, &lr, flags | windows_sys::Win32::Graphics::Gdi::DT_LEFT | windows_sys::Win32::Graphics::Gdi::DT_END_ELLIPSIS);
        draw_text(dc, value, &rect(r.left, r.top, r.right, mid), flags | windows_sys::Win32::Graphics::Gdi::DT_RIGHT);
    });
    let ty = (mid + (r.bottom - mid) / 2) as f32;
    let (l, rr) = slider_rail(r, dpi);
    let knob = l as f32 + t.clamp(0.0, 1.0) * (rr - l) as f32;
    gdi::flush();
    let r = &limited(r);
    canvas.round_rect(l as f32, ty - 1.5, rr as f32, ty + 1.5, 1.5, pal.line, r);
    canvas.round_rect(l as f32, ty - 1.5, knob, ty + 1.5, 1.5, pal.accent, r);
    let kr = scale(7, dpi) as f32;
    canvas.circle(knob, ty, kr, if hot { pal.accent } else { pal.dim }, r);
    canvas.circle(knob, ty, kr - 1.5, pal.back, r);
}

/// A slider with a Lucide icon on its left instead of a label (the label
/// goes to its tooltip): the value on the right above the rail.
#[allow(clippy::too_many_arguments)]
pub fn icon_slider(dc: HDC, canvas: Canvas, font: HFONT, pal: &Palette, dpi: i32, r: &RECT, shape: icons::Icon, value: &str, t: f32, hot: bool) {
    let size = scale(18, dpi);
    let rail = rect(r.left + size + scale(8, dpi), r.top, r.right, r.bottom);
    gdi::flush();
    icon(canvas, shape, &rect(r.left, r.top, r.left + size, r.bottom), size, if hot { pal.text } else { pal.dim }, r);
    slider(dc, canvas, font, pal, dpi, &rail, "", value, t, hot);
}

/// The rail of an icon slider: mouse x to 0–1 as `slider_t`.
pub fn icon_slider_t(r: &RECT, dpi: i32, x: i32) -> f32 {
    slider_t(&rect(r.left + scale(18, dpi) + scale(8, dpi), r.top, r.right, r.bottom), dpi, x)
}

/// The label of a slider does not fit before its value (it is cut).
pub fn slider_label_cut(dc: HDC, font: HFONT, dpi: i32, r: &RECT, label: &str, value: &str) -> bool {
    with_font(dc, font, || text_width(dc, label) > r.right - r.left - text_width(dc, value) - scale(8, dpi))
}

/// Ends of the rail: the knob stays inside the slider.
fn slider_rail(r: &RECT, dpi: i32) -> (i32, i32) {
    let k = scale(7, dpi) + 1;
    (r.left + k, (r.right - k).max(r.left + k + 1))
}

/// Position 0–1 of the knob for mouse x.
pub fn slider_t(r: &RECT, dpi: i32, x: i32) -> f32 {
    let (l, rr) = slider_rail(r, dpi);
    ((x - l) as f32 / (rr - l).max(1) as f32).clamp(0.0, 1.0)
}

/// Pop-up menus (`popup_menu`), sizes at 96 dpi: like the menus of
/// Windows 11 — corner radius 4.5 px, the shadow 8 px down, blurred over 5 px.
pub const MENU_RADIUS: f32 = 4.5;
pub const MENU_SHADOW_DY: f32 = 8.0;
pub const MENU_SHADOW_BLUR: f32 = 5.0;

/// Margins of the menu shadow around its body: left and right, top, bottom.
pub fn menu_margins(dpi: i32) -> (i32, i32, i32) {
    let k = dpi as f32 / 96.0;
    let side = (3.0 * MENU_SHADOW_BLUR * k).ceil() as i32;
    (side, (4.0 * k).ceil() as i32, ((MENU_SHADOW_DY + 3.0 * MENU_SHADOW_BLUR) * k).ceil() as i32)
}

/// Standard normal distribution function (erf after Abramowitz–Stegun 7.1.26).
fn phi(x: f32) -> f32 {
    let z = x.abs() / std::f32::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let erf = 1.0 - (((((1.061_405_4 * t - 1.453_152_1) * t) + 1.421_413_7) * t - 0.284_496_74) * t + 0.254_829_6) * t * (-z * z).exp();
    if x >= 0.0 { 0.5 * (1.0 + erf) } else { 0.5 * (1.0 - erf) }
}

/// Signed distance from a point to a rounded rectangle (negative inside).
fn round_rect_sd(px: f32, py: f32, l: f32, t: f32, r: f32, b: f32, rad: f32) -> f32 {
    let (cx, cy) = ((l + r) / 2.0, (t + b) / 2.0);
    let (hx, hy) = ((r - l) / 2.0 - rad, (b - t) / 2.0 - rad);
    let (qx, qy) = ((px - cx).abs() - hx, (py - cy).abs() - hy);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad
}

/// The picture of a layered menu window from its drawn body (opaque
/// 0x00RRGGBB pixels of the whole window, the body at `body` = left, top,
/// width, height): rounded corners with a 1 px frame in `line`, a soft
/// shadow, premultiplied alpha (0xAARRGGBB).
pub fn menu_compose(bits: &mut [u32], w: i32, h: i32, body: (i32, i32, i32, i32), line: u32, dpi: i32, dark: bool) {
    let k = dpi as f32 / 96.0;
    let (l, t) = (body.0 as f32, body.1 as f32);
    let (r, b) = (l + body.2 as f32, t + body.3 as f32);
    let rad = MENU_RADIUS * k;
    let (dy, blur) = (MENU_SHADOW_DY * k, MENU_SHADOW_BLUR * k);
    // Light theme: as Windows 11 (about 11 % black at the lower edge); dark: deeper.
    let strength = if dark { 0.34 } else { 0.11 };
    let frame_w = k.max(1.0).floor();
    let (lr, lg, lb) = ((line & 0xFF) as f32, ((line >> 8) & 0xFF) as f32, ((line >> 16) & 0xFF) as f32);
    let gx: Vec<f32> = (0..w).map(|x| phi((x as f32 + 0.5 - l) / blur) - phi((x as f32 + 0.5 - r) / blur)).collect();
    let gy: Vec<f32> = (0..h).map(|y| phi((y as f32 + 0.5 - t - dy) / blur) - phi((y as f32 + 0.5 - b - dy) / blur)).collect();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let d = round_rect_sd(x as f32 + 0.5, y as f32 + 0.5, l, t, r, b, rad);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            let inner = (0.5 - (d + frame_w)).clamp(0.0, 1.0);
            let shadow = strength * gx[x as usize] * gy[y as usize];
            let p = bits[i];
            let (mut cr, mut cg, mut cb) = (((p >> 16) & 0xFF) as f32, ((p >> 8) & 0xFF) as f32, (p & 0xFF) as f32);
            if cov > 0.0 {
                let ring = ((cov - inner) / cov).clamp(0.0, 1.0);
                cr += (lr - cr) * ring;
                cg += (lg - cg) * ring;
                cb += (lb - cb) * ring;
            }
            let a = cov + shadow * (1.0 - cov);
            let (pr, pg, pb) = ((cr * cov).round() as u32, (cg * cov).round() as u32, (cb * cov).round() as u32);
            bits[i] = (((a * 255.0).round() as u32).min(255) << 24) | (pr.min(255) << 16) | (pg.min(255) << 8) | pb.min(255);
        }
    }
}

/// The shadow of a panel over the page (the panels of Coverage and the
/// glyph panel): that of the menus (`menu_compose`: blurred over 5 px,
/// 8 px down, 11 % black in the light theme, 34 % in the dark), drawn
/// outside `frame` only, inside `clip`. Call `gdi::flush` before.
pub fn panel_shadow(canvas: Canvas, frame: &RECT, dpi: i32, dark: bool, clip: &RECT) {
    let k = dpi as f32 / 96.0;
    let (dy, blur) = (MENU_SHADOW_DY * k, MENU_SHADOW_BLUR * k);
    let strength = if dark { 0.34 } else { 0.11 };
    let (l, t, r, b) = (frame.left as f32, frame.top as f32, frame.right as f32, frame.bottom as f32);
    let reach = (3.0 * blur).ceil() as i32;
    let (x0, x1) = ((frame.left - reach).max(clip.left).max(0), (frame.right + reach).min(clip.right).min(canvas.w));
    let (y0, y1) = ((frame.top + dy as i32 - reach).max(clip.top).max(0), (frame.bottom + dy.ceil() as i32 + reach).min(clip.bottom).min(canvas.h));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let gx: Vec<f32> = (x0..x1).map(|x| phi((x as f32 + 0.5 - l) / blur) - phi((x as f32 + 0.5 - r) / blur)).collect();
    for y in y0..y1 {
        let gy = phi((y as f32 + 0.5 - t - dy) / blur) - phi((y as f32 + 0.5 - b - dy) / blur);
        for x in x0..x1 {
            if x >= frame.left && x < frame.right && y >= frame.top && y < frame.bottom {
                continue;
            }
            let a = (strength * gx[(x - x0) as usize] * gy * 255.0).round() as u32;
            canvas.blend(x, y, 0, a, clip);
        }
    }
}

/// The picture of the shadow window of Settings and About (`bits`: w × h,
/// premultiplied 0xAARRGGBB): the shadow of the menus around the window
/// at `body` (left, top, width, height), nothing over the window itself.
pub fn window_shadow(bits: &mut [u32], w: i32, h: i32, body: (i32, i32, i32, i32), dpi: i32, dark: bool) {
    let k = dpi as f32 / 96.0;
    let (dy, blur) = (MENU_SHADOW_DY * k, MENU_SHADOW_BLUR * k);
    let strength = if dark { 0.34 } else { 0.11 };
    let (l, t) = (body.0 as f32, body.1 as f32);
    let (r, b) = (l + body.2 as f32, t + body.3 as f32);
    let gx: Vec<f32> = (0..w).map(|x| phi((x as f32 + 0.5 - l) / blur) - phi((x as f32 + 0.5 - r) / blur)).collect();
    for y in 0..h {
        let gy = phi((y as f32 + 0.5 - t - dy) / blur) - phi((y as f32 + 0.5 - b - dy) / blur);
        for x in 0..w {
            let inside = x >= body.0 && x < body.0 + body.2 && y >= body.1 && y < body.1 + body.3;
            let a = if inside { 0 } else { ((strength * gx[x as usize] * gy * 255.0).round() as u32).min(255) };
            bits[(y * w + x) as usize] = a << 24;
        }
    }
}
