//! Small controls drawn by the plugin: switches, icons, the filter field,
//! progress bars. Shared by the Glyphs and the Coverage tabs.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{HDC, HFONT};

use crate::gdi::{self, Canvas, Palette, draw_text, fill, rect, scale, text_width, with_font};
use crate::icons;

/// A switch ("pill") with its label on the right.
#[allow(clippy::too_many_arguments)]
pub fn switch(dc: HDC, canvas: Canvas, font: HFONT, pal: &Palette, dpi: i32, r: &RECT, on: bool, enabled: bool, label: &str, hover: bool) {
    let (w, h) = (scale(28, dpi) as f32, scale(14, dpi) as f32);
    let l = r.left as f32;
    let t = (r.top + r.bottom) as f32 / 2.0 - h / 2.0;
    gdi::flush();
    let clip = *r;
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

/// A progress bar, `percent` 0–100. Call `gdi::flush` before.
pub fn progress(canvas: Canvas, pal: &Palette, r: &RECT, percent: u32, clip: &RECT) {
    let (l, t, rr, b) = (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
    if rr - l < 4.0 {
        return;
    }
    let rad = (b - t) / 2.0;
    canvas.round_rect(l, t, rr, b, rad, pal.line, clip);
    if percent > 0 {
        // The filled part is at least a dot.
        let w = ((rr - l) * percent as f32 / 100.0).max(b - t);
        canvas.round_rect(l, t, l + w, b, rad, pal.accent, clip);
    }
}

fn filter_icon(dpi: i32) -> i32 {
    scale(14, dpi)
}

/// The clear button at the right end of a filter field.
pub fn filter_clear_rect(f: &RECT, dpi: i32) -> RECT {
    let b = scale(22, dpi).min(f.bottom - f.top - 4).max(8);
    let top = (f.top + f.bottom - b) / 2;
    rect(f.right - scale(4, dpi) - b, top, f.right - scale(4, dpi), top + b)
}

/// Where the EDIT control of a filter field goes.
pub fn filter_edit_rect(f: &RECT, dpi: i32, font_h: i32) -> RECT {
    let left = f.left + scale(8, dpi) + filter_icon(dpi) + scale(6, dpi);
    let right = filter_clear_rect(f, dpi).left - scale(4, dpi);
    let h = (font_h + scale(4, dpi)).min(f.bottom - f.top - 2);
    let top = (f.top + f.bottom - h) / 2;
    rect(left, top, right.max(left + 1), top + h)
}

/// The funnel on the left and, with text in the field, the clear cross.
pub fn filter_icons(dc: HDC, canvas: Canvas, pal: &Palette, dpi: i32, f: &RECT, has_text: bool, clear_hover: bool) {
    let size = filter_icon(dpi);
    let c = filter_clear_rect(f, dpi);
    if has_text && clear_hover {
        fill(dc, &c, pal.hover);
    }
    gdi::flush();
    let left = f.left + scale(8, dpi);
    icon(canvas, icons::FUNNEL, &rect(left, f.top, left + size, f.bottom), size, pal.dim, f);
    if has_text {
        icon(canvas, icons::X, &c, size, if clear_hover { pal.text } else { pal.dim }, f);
    }
}
