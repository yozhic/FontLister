//! The Settings tab: the theme colours of the light and the dark theme in a
//! table (Scope, Light, Dark, Info), the switch of the explanations (ⓘ) at
//! the top right. Drawing and the mouse; the viewer edits the codes and opens
//! the colour dialog.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::config::{THEME_COLORS, hex};
use crate::gdi::{self, Canvas, Palette, draw_text, fill, in_rect, rect, scale, text_width, with_font};
use crate::i18n::tr;
use crate::icons;
use crate::widgets;

/// Fonts of the page (owned by the viewer).
#[derive(Clone, Copy)]
pub struct PageFonts {
    pub ui: HFONT,
    pub bold: HFONT,
    pub code: HFONT,
}

/// What is under the mouse: the ⓘ switch, a code or a swatch (row, theme:
/// 0 light, 1 dark).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hover {
    #[default]
    None,
    Info,
    Code(usize, usize),
    Swatch(usize, usize),
}

/// What a click asks the viewer for.
#[derive(Clone, Copy)]
pub enum Action {
    None,
    ToggleInfo,
    /// Edit the code in place.
    EditCode(usize, usize),
    /// The colour dialog.
    PickColor(usize, usize),
}

/// Translation keys of the colour names and their explanations, in the
/// order of THEME_COLORS.
pub const NAMES: [(&str, &str); 13] = [
    ("ColorBack", "ColorBackInfo"),
    ("ColorText", "ColorTextInfo"),
    ("ColorDim", "ColorDimInfo"),
    ("ColorLine", "ColorLineInfo"),
    ("ColorBar", "ColorBarInfo"),
    ("ColorHead", "ColorHeadInfo"),
    ("ColorBoxed", "ColorBoxedInfo"),
    ("ColorAccent", "ColorAccentInfo"),
    ("ColorHover", "ColorHoverInfo"),
    ("ColorFound", "ColorFoundInfo"),
    ("ColorWarn", "ColorWarnInfo"),
    ("ColorOk", "ColorOkInfo"),
    ("ColorCaution", "ColorCautionInfo"),
];

#[derive(Clone)]
struct Geo {
    page: RECT,
    /// Page coordinates (0 = the top of the page, before scrolling).
    info_btn: RECT,
    title: RECT,
    header: RECT,
    /// Left edges of the columns Scope, Light, Dark, Info and the right end.
    cols: [i32; 5],
    rows: Vec<(i32, i32)>,
    info_on: bool,
}

#[derive(Default)]
pub struct SettingsView {
    pub top: i32,
    height: i32,
    geo: Option<Geo>,
    pub hover: Hover,
}

fn pad(dpi: i32) -> i32 {
    scale(20, dpi)
}

fn swatch(dpi: i32) -> i32 {
    scale(20, dpi)
}

impl SettingsView {
    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn page_rect(&self) -> Option<RECT> {
        self.geo.as_ref().map(|g| g.page)
    }

    pub fn layout(&mut self, dc: HDC, client: &RECT, bar_h: i32, dpi: i32, sb: i32, f: &PageFonts, info_on: bool) {
        let p = pad(dpi);
        let page = rect(0, bar_h, client.right, client.bottom.max(bar_h));
        let view_h = page.bottom - page.top;
        let head_h = scale(36, dpi);
        let bs = scale(28, dpi);
        let lh = with_font(dc, f.ui, || gdi::line_height(dc));
        let name_w = with_font(dc, f.ui, || NAMES.iter().map(|(k, _)| text_width(dc, &tr(k))).max().unwrap_or(0)).max(with_font(dc, f.bold, || text_width(dc, &tr("ColScope"))));
        let code_w = with_font(dc, f.code, || text_width(dc, "#DDDDDD"));
        let gap = scale(24, dpi);
        let color_w = (swatch(dpi) + scale(10, dpi) + code_w + scale(12, dpi)).max(with_font(dc, f.bold, || text_width(dc, &tr("ColLight")).max(text_width(dc, &tr("ColDark")))));
        let mut built = None;
        // Without and with the scroll bar.
        for bar in [0, sb] {
            let right = client.right - bar - p;
            let c0 = p;
            let c1 = c0 + name_w + gap;
            let c2 = c1 + color_w + gap;
            let c3 = c2 + color_w + gap;
            let end = if info_on { right.max(c3 + scale(200, dpi)) } else { c3 - gap };
            let cols = [c0, c1, c2, c3, end];
            let mut y = scale(12, dpi);
            let info_btn = rect(right - bs, y + (head_h - bs) / 2, right, y + (head_h - bs) / 2 + bs);
            let title = rect(p, y, info_btn.left - scale(8, dpi), y + head_h);
            y += head_h + scale(4, dpi);
            let header = rect(p, y, end, y + lh + scale(12, dpi));
            y = header.bottom + 1;
            let mut rows = Vec::new();
            for (_, info) in NAMES {
                let text_h = if info_on { with_font(dc, f.ui, || gdi::text_height(dc, &tr(info), (end - c3).max(1))) } else { lh };
                let h = (text_h + scale(16, dpi)).max(scale(40, dpi));
                rows.push((y, h));
                y += h + 1;
            }
            let height = y + p;
            built = Some((Geo { page, info_btn, title, header, cols, rows, info_on }, height));
            if height <= view_h {
                break;
            }
        }
        if let Some((g, h)) = built {
            self.geo = Some(g);
            self.height = h;
        }
        self.top = self.top.clamp(0, (self.height - view_h).max(0));
    }

    /// Page coordinates to window.
    fn win(&self, g: &Geo, r: &RECT) -> RECT {
        let dy = g.page.top - self.top;
        rect(r.left, r.top + dy, r.right, r.bottom + dy)
    }

    /// The swatch and the code of a colour cell (window coordinates).
    fn cell(&self, g: &Geo, row: usize, theme: usize, dpi: i32) -> (RECT, RECT) {
        let (y, h) = g.rows[row];
        let x = g.cols[1 + theme];
        let s = swatch(dpi);
        let top = y + (h - s) / 2;
        let sw = rect(x, top, x + s, top + s);
        let code_h = scale(26, dpi);
        let ct = y + (h - code_h) / 2;
        let code = rect(sw.right + scale(4, dpi), ct, g.cols[2 + theme] - scale(16, dpi), ct + code_h);
        (self.win(g, &sw), self.win(g, &code))
    }

    /// The code of a colour cell (window coordinates); None: off the page.
    pub fn code_rect(&self, dpi: i32, row: usize, theme: usize) -> Option<RECT> {
        let g = self.geo.as_ref()?;
        if row >= g.rows.len() {
            return None;
        }
        let r = self.cell(g, row, theme, dpi).1;
        (r.top >= g.page.top && r.bottom <= g.page.bottom).then_some(r)
    }

    pub fn hover_at(&self, dpi: i32, x: i32, y: i32) -> Hover {
        let Some(g) = &self.geo else { return Hover::None };
        if !in_rect(&g.page, x, y) {
            return Hover::None;
        }
        if in_rect(&self.win(g, &g.info_btn), x, y) {
            return Hover::Info;
        }
        for row in 0..g.rows.len() {
            for theme in 0..2 {
                let (sw, code) = self.cell(g, row, theme, dpi);
                if in_rect(&sw, x, y) {
                    return Hover::Swatch(row, theme);
                }
                if in_rect(&code, x, y) {
                    return Hover::Code(row, theme);
                }
            }
        }
        Hover::None
    }

    /// Something to click under the mouse (the hand cursor).
    pub fn is_button(&self) -> bool {
        self.hover != Hover::None
    }

    pub fn click(&self, dpi: i32, x: i32, y: i32) -> Action {
        match self.hover_at(dpi, x, y) {
            Hover::Info => Action::ToggleInfo,
            Hover::Code(r, t) => Action::EditCode(r, t),
            Hover::Swatch(r, t) => Action::PickColor(r, t),
            Hover::None => Action::None,
        }
    }

    /// The tooltip under the mouse: (id, text).
    pub fn tip(&self, info_on: bool, theme: &[[u32; 13]; 2]) -> Option<(usize, String)> {
        let id = |n: usize| (9 << 28) + n;
        match self.hover {
            Hover::Info => Some((id(1), tr(if info_on { "SettingsInfoOff" } else { "SettingsInfoOn" }))),
            Hover::Code(r, t) => {
                let def = if t == 0 { THEME_COLORS[r].1 } else { THEME_COLORS[r].2 };
                let changed = theme[t][r] != def;
                let text = tr("ColorCodeTip").replace("%1", &hex(def));
                Some((id(100 + r * 2 + t), if changed { format!("{text}\n{}", tr("ColorChanged")) } else { text }))
            }
            Hover::Swatch(r, t) => Some((id(200 + r * 2 + t), tr("ColorPickTip"))),
            Hover::None => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, theme: &[[u32; 13]; 2], editing: Option<(usize, usize)>) {
        let Some(g) = &self.geo else { return };
        fill(dc, &g.page, pal.back);
        gdi::clip(dc, &g.page);
        widgets::limit(Some(g.page));
        // The title, as the headings of the Typetester panel.
        with_font(dc, f.bold, || {
            gdi::text_color(dc, pal.text);
            draw_text(dc, &tr("ThemeTitle"), &self.win(g, &g.title), gdi::LINE);
        });
        // ⓘ: explanations on (accent) or off.
        let ib = self.win(g, &g.info_btn);
        if self.hover == Hover::Info {
            fill(dc, &ib, pal.hover);
        }
        gdi::flush();
        let icon_c = if g.info_on { pal.accent } else if self.hover == Hover::Info { pal.text } else { pal.dim };
        widgets::icon(canvas, icons::INFO, &ib, scale(18, dpi), icon_c, &g.page);
        // Column titles and the line under them.
        let hd = self.win(g, &g.header);
        let titles = [("ColScope", 0), ("ColLight", 1), ("ColDark", 2), ("ColInfo", 3)];
        with_font(dc, f.bold, || {
            gdi::text_color(dc, pal.dim);
            for (key, c) in titles {
                if c == 3 && !g.info_on {
                    continue;
                }
                draw_text(dc, &tr(key), &rect(g.cols[c], hd.top, g.cols[c + 1], hd.bottom), gdi::LINE);
            }
        });
        let (left, right) = (g.cols[0], g.cols[4]);
        fill(dc, &rect(left, hd.bottom, right, hd.bottom + 1), pal.line);
        let pad_y = scale(8, dpi);
        for (row, &(y, h)) in g.rows.iter().enumerate() {
            let r = self.win(g, &rect(left, y, right, y + h));
            if r.bottom < g.page.top || r.top > g.page.bottom {
                continue;
            }
            let (name, info) = NAMES[row];
            with_font(dc, f.ui, || {
                gdi::text_color(dc, pal.text);
                draw_text(dc, &tr(name), &rect(g.cols[0], r.top, g.cols[1] - scale(8, dpi), r.bottom), gdi::LINE);
                if g.info_on {
                    gdi::text_color(dc, pal.dim);
                    let th = gdi::text_height(dc, &tr(info), (g.cols[4] - g.cols[3]).max(1));
                    let top = r.top + ((h - th) / 2).max(pad_y.min((h - th).max(0)));
                    draw_text(dc, &tr(info), &rect(g.cols[3], top, g.cols[4], r.bottom), gdi::WRAP);
                }
            });
            for t in 0..2 {
                let (sw, code) = self.cell(g, row, t, dpi);
                let c = theme[t][row];
                if self.hover == Hover::Code(row, t) && editing != Some((row, t)) {
                    gdi::flush();
                    canvas.round_rect(code.left as f32, code.top as f32, code.right as f32, code.bottom as f32, scale(4, dpi) as f32, pal.hover, &g.page);
                }
                if editing != Some((row, t)) {
                    with_font(dc, f.code, || {
                        gdi::text_color(dc, pal.text);
                        draw_text(dc, &hex(c), &rect(code.left + scale(6, dpi), code.top, code.right, code.bottom), gdi::LINE);
                    });
                }
                // The swatch: the colour in a thin frame (seen on a page of
                // the same colour); the frame in the accent under the mouse.
                gdi::flush();
                let rr = scale(4, dpi) as f32;
                let frame_c = if self.hover == Hover::Swatch(row, t) { pal.accent } else { icons::mix(pal.back, pal.text, 60) };
                canvas.round_rect(sw.left as f32 - 1.0, sw.top as f32 - 1.0, sw.right as f32 + 1.0, sw.bottom as f32 + 1.0, rr + 1.0, frame_c, &g.page);
                canvas.round_rect(sw.left as f32, sw.top as f32, sw.right as f32, sw.bottom as f32, rr, gdi::rgb(c), &g.page);
            }
            fill(dc, &rect(left, r.bottom, right, r.bottom + 1), pal.line);
        }
        gdi::flush();
        widgets::limit(None);
        gdi::unclip(dc);
    }
}
