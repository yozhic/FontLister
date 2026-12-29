//! The Settings tab. General: the [General] settings (theme, language,
//! number format, interface font and size, the diagnostic log). Theme: the
//! colours of the light and the dark theme (Scope, Light, Dark). The Info
//! column of both explains each row; the switch ⓘ at the top right shows or
//! hides it. Drawing and the mouse; the viewer edits the fields, opens the
//! colour dialog and the language menu.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::config::{THEME_COLORS, UiTheme, hex};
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

/// A text field edited in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The code of a theme colour (row, theme: 0 light, 1 dark).
    Color(usize, usize),
    NumberFormat,
    Font,
    FontSize,
}

/// What is under the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hover {
    #[default]
    None,
    /// The switch ⓘ.
    Info,
    Field(Field),
    /// The swatch of a theme colour (row, theme).
    Swatch(usize, usize),
    /// A part of the theme buttons (Total Commander, Light, Dark).
    UiTheme(usize),
    Language,
    DebugLog,
}

/// What a click asks the viewer for.
#[derive(Clone, Copy)]
pub enum Action {
    None,
    ToggleInfo,
    Edit(Field),
    /// The colour dialog (row, theme).
    PickColor(usize, usize),
    SetUiTheme(UiTheme),
    /// The language menu under this button (window coordinates).
    LanguageMenu(RECT),
    ToggleDebugLog,
}

/// The values of the General rows as the page shows them.
#[derive(Clone, Debug, Default)]
pub struct General {
    pub ui_theme: usize,
    /// The language as the menu names it.
    pub language: String,
    pub number_format: String,
    /// Empty: the Windows font, named in `font_default`.
    pub font: String,
    pub font_default: String,
    /// 0: the Windows size, `size_default`.
    pub font_size: i32,
    pub size_default: i32,
    pub debug_log: bool,
}

/// Translation keys of the General rows and their explanations.
const GENERAL: [(&str, &str); 6] = [
    ("GenTheme", "GenThemeInfo"),
    ("GenLanguage", "GenLanguageInfo"),
    ("GenNumberFormat", "GenNumberFormatInfo"),
    ("GenFont", "GenFontInfo"),
    ("GenFontSize", "GenFontSizeInfo"),
    ("GenDebugLog", "GenDebugLogInfo"),
];

const UI_THEMES: [&str; 3] = ["GenThemeTc", "GenThemeLight", "GenThemeDark"];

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKind {
    General(usize),
    Color(usize),
}

#[derive(Clone, Copy)]
struct Row {
    y: i32,
    h: i32,
    kind: RowKind,
}

#[derive(Clone)]
struct Geo {
    page: RECT,
    /// Page coordinates (0 = the top of the page, before scrolling).
    info_btn: RECT,
    /// Section titles (rect, translation key).
    titles: Vec<(RECT, &'static str)>,
    /// Column header rows: (rect, the Theme table).
    headers: Vec<(RECT, bool)>,
    /// Left edges of Scope, Light (Value), Dark, Info and the right end.
    cols: [i32; 5],
    /// The end of the Value column of General.
    value_end: i32,
    rows: Vec<Row>,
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

fn field_h(dpi: i32) -> i32 {
    scale(26, dpi)
}

impl SettingsView {
    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn page_rect(&self) -> Option<RECT> {
        self.geo.as_ref().map(|g| g.page)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn layout(&mut self, dc: HDC, client: &RECT, bar_h: i32, dpi: i32, sb: i32, f: &PageFonts, info_on: bool) {
        let p = pad(dpi);
        let page = rect(0, bar_h, client.right, client.bottom.max(bar_h));
        let view_h = page.bottom - page.top;
        let head_h = scale(36, dpi);
        let bs = scale(28, dpi);
        let lh = with_font(dc, f.ui, || gdi::line_height(dc));
        let names = GENERAL.iter().chain(NAMES.iter()).map(|(k, _)| tr(k));
        let name_w = with_font(dc, f.ui, || names.map(|n| text_width(dc, &n)).max().unwrap_or(0)).max(with_font(dc, f.bold, || text_width(dc, &tr("ColScope"))));
        let code_w = with_font(dc, f.code, || text_width(dc, "#DDDDDD"));
        let gap = scale(24, dpi);
        let color_w = (swatch(dpi) + scale(10, dpi) + code_w + scale(12, dpi)).max(with_font(dc, f.bold, || text_width(dc, &tr("ColLight")).max(text_width(dc, &tr("ColDark")))));
        let seg_w = with_font(dc, f.ui, || UI_THEMES.iter().map(|k| text_width(dc, &tr(k))).max().unwrap_or(0)) + scale(32, dpi);
        let value_w = (3 * seg_w + scale(6, dpi)).max(2 * color_w + gap).max(scale(240, dpi));
        let mut built = None;
        // Without and with the scroll bar.
        for bar in [0, sb] {
            let right = client.right - bar - p;
            let c0 = p;
            let c1 = c0 + name_w + gap;
            let c2 = c1 + color_w + gap;
            let c3 = (c2 + color_w + gap).max(c1 + value_w + gap);
            let end = if info_on { right.max(c3 + scale(200, dpi)) } else { c3 - gap };
            let cols = [c0, c1, c2, c3, end];
            let mut titles = Vec::new();
            let mut headers = Vec::new();
            let mut rows = Vec::new();
            let mut y = scale(12, dpi);
            let info_btn = rect(right - bs, y + (head_h - bs) / 2, right, y + (head_h - bs) / 2 + bs);
            for (colors, title) in [(false, "GeneralTitle"), (true, "ThemeTitle")] {
                if colors {
                    y += scale(16, dpi);
                }
                titles.push((rect(p, y, info_btn.left - scale(8, dpi), y + head_h), title));
                y += head_h + scale(4, dpi);
                let header = rect(p, y, end, y + lh + scale(12, dpi));
                headers.push((header, colors));
                y = header.bottom + 1;
                let kinds: Vec<RowKind> = if colors { (0..NAMES.len()).map(RowKind::Color).collect() } else { (0..GENERAL.len()).map(RowKind::General).collect() };
                for kind in kinds {
                    let info = match kind {
                        RowKind::General(i) => GENERAL[i].1,
                        RowKind::Color(i) => NAMES[i].1,
                    };
                    let text_h = if info_on { with_font(dc, f.ui, || gdi::text_height(dc, &tr(info), (end - c3).max(1))) } else { lh };
                    let h = (text_h + scale(8, dpi)).max(scale(32, dpi));
                    rows.push(Row { y, h, kind });
                    y += h + 1;
                }
            }
            let height = y + p;
            let geo = Geo { page, info_btn, titles, headers, cols, value_end: c3 - gap, rows, info_on };
            built = Some((geo, height));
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

    fn row(&self, g: &Geo, kind: RowKind) -> Option<Row> {
        g.rows.iter().copied().find(|r| r.kind == kind)
    }

    /// A box of the Value column centred in a row (window coordinates).
    fn value_box(&self, g: &Geo, r: Row, left: i32, right: i32, h: i32) -> RECT {
        let top = r.y + (r.h - h) / 2;
        self.win(g, &rect(left, top, right, top + h))
    }

    /// The swatch and the code of a colour cell (window coordinates).
    fn cell(&self, g: &Geo, row: usize, theme: usize, dpi: i32) -> Option<(RECT, RECT)> {
        let r = self.row(g, RowKind::Color(row))?;
        let x = g.cols[1 + theme];
        let s = swatch(dpi);
        let sw = self.value_box(g, r, x, x + s, s);
        let code = self.value_box(g, r, x + s + scale(4, dpi), g.cols[2 + theme] - scale(16, dpi), field_h(dpi));
        Some((sw, code))
    }

    /// The box of a text field (window coordinates).
    fn field_box(&self, g: &Geo, field: Field, dpi: i32) -> Option<RECT> {
        let (i, w) = match field {
            Field::Color(row, theme) => return self.cell(g, row, theme, dpi).map(|c| c.1),
            Field::NumberFormat => (2, scale(160, dpi)),
            Field::Font => (3, g.value_end - g.cols[1]),
            Field::FontSize => (4, scale(80, dpi)),
        };
        let r = self.row(g, RowKind::General(i))?;
        Some(self.value_box(g, r, g.cols[1], g.cols[1] + w.min(g.value_end - g.cols[1]), field_h(dpi)))
    }

    /// The three theme buttons, left-aligned in the Value column.
    fn ui_theme_buttons(&self, g: &Geo, dc: HDC, f: &PageFonts, dpi: i32) -> Option<widgets::Segmented<3>> {
        let r = self.row(g, RowKind::General(0))?;
        let labels = UI_THEMES.map(tr);
        let mid = self.win(g, &rect(0, r.y, 0, r.y + r.h));
        let s = widgets::segmented_at(dc, f.ui, dpi, labels.each_ref().map(|s| s.as_str()), 0, (mid.top + mid.bottom) / 2);
        let dx = g.cols[1] - s.frame.left;
        let mv = |r: RECT| rect(r.left + dx, r.top, r.right + dx, r.bottom);
        Some(widgets::Segmented { frame: mv(s.frame), parts: s.parts.map(mv) })
    }

    fn language_box(&self, g: &Geo, dpi: i32) -> Option<RECT> {
        let r = self.row(g, RowKind::General(1))?;
        Some(self.value_box(g, r, g.cols[1], g.cols[1] + scale(220, dpi).min(g.value_end - g.cols[1]), field_h(dpi)))
    }

    fn debug_switch(&self, g: &Geo, dpi: i32) -> Option<RECT> {
        let r = self.row(g, RowKind::General(5))?;
        Some(self.value_box(g, r, g.cols[1], g.cols[1] + scale(40, dpi), scale(24, dpi)))
    }

    /// A text field (window coordinates); None: off the page.
    pub fn field_rect(&self, dpi: i32, field: Field) -> Option<RECT> {
        let g = self.geo.as_ref()?;
        let r = self.field_box(g, field, dpi)?;
        (r.top >= g.page.top && r.bottom <= g.page.bottom).then_some(r)
    }

    pub fn hover_at(&self, dc: HDC, f: &PageFonts, dpi: i32, x: i32, y: i32) -> Hover {
        let Some(g) = &self.geo else { return Hover::None };
        if !in_rect(&g.page, x, y) {
            return Hover::None;
        }
        if in_rect(&self.win(g, &g.info_btn), x, y) {
            return Hover::Info;
        }
        if let Some(i) = self.ui_theme_buttons(g, dc, f, dpi).and_then(|s| s.parts.iter().position(|r| in_rect(r, x, y))) {
            return Hover::UiTheme(i);
        }
        if self.language_box(g, dpi).is_some_and(|r| in_rect(&r, x, y)) {
            return Hover::Language;
        }
        if self.debug_switch(g, dpi).is_some_and(|r| in_rect(&r, x, y)) {
            return Hover::DebugLog;
        }
        for field in [Field::NumberFormat, Field::Font, Field::FontSize] {
            if self.field_box(g, field, dpi).is_some_and(|r| in_rect(&r, x, y)) {
                return Hover::Field(field);
            }
        }
        for row in 0..NAMES.len() {
            for theme in 0..2 {
                let Some((sw, code)) = self.cell(g, row, theme, dpi) else { continue };
                if in_rect(&sw, x, y) {
                    return Hover::Swatch(row, theme);
                }
                if in_rect(&code, x, y) {
                    return Hover::Field(Field::Color(row, theme));
                }
            }
        }
        Hover::None
    }

    /// Something to click under the mouse (the hand cursor).
    pub fn is_button(&self) -> bool {
        self.hover != Hover::None
    }

    pub fn click(&self, dc: HDC, f: &PageFonts, dpi: i32, x: i32, y: i32) -> Action {
        let Some(g) = &self.geo else { return Action::None };
        match self.hover_at(dc, f, dpi, x, y) {
            Hover::Info => Action::ToggleInfo,
            Hover::Field(field) => Action::Edit(field),
            Hover::Swatch(r, t) => Action::PickColor(r, t),
            Hover::UiTheme(i) => Action::SetUiTheme(UiTheme::ALL[i]),
            Hover::Language => self.language_box(g, dpi).map_or(Action::None, Action::LanguageMenu),
            Hover::DebugLog => Action::ToggleDebugLog,
            Hover::None => Action::None,
        }
    }

    /// The tooltip under the mouse: (id, text).
    pub fn tip(&self, info_on: bool, theme: &[[u32; 13]; 2]) -> Option<(usize, String)> {
        let id = |n: usize| (9 << 28) + n;
        match self.hover {
            Hover::Info => Some((id(1), tr(if info_on { "SettingsInfoOff" } else { "SettingsInfoOn" }))),
            Hover::Field(Field::Color(r, t)) => {
                let def = if t == 0 { THEME_COLORS[r].1 } else { THEME_COLORS[r].2 };
                let changed = theme[t][r] != def;
                let text = tr("ColorCodeTip").replace("%1", &hex(def));
                Some((id(100 + r * 2 + t), if changed { format!("{text}\n{}", tr("ColorChanged")) } else { text }))
            }
            Hover::Swatch(r, t) => Some((id(200 + r * 2 + t), tr("ColorPickTip"))),
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, theme: &[[u32; 13]; 2], general: &General, editing: Option<Field>) {
        let Some(g) = &self.geo else { return };
        fill(dc, &g.page, pal.back);
        gdi::clip(dc, &g.page);
        widgets::limit(Some(g.page));
        // Section titles, as the headings of the Typetester panel.
        with_font(dc, f.bold, || {
            gdi::text_color(dc, pal.text);
            for (r, key) in &g.titles {
                draw_text(dc, &tr(key), &self.win(g, r), gdi::LINE);
            }
        });
        // ⓘ: explanations on (accent) or off.
        let ib = self.win(g, &g.info_btn);
        if self.hover == Hover::Info {
            fill(dc, &ib, pal.hover);
        }
        gdi::flush();
        let icon_c = if g.info_on { pal.accent } else if self.hover == Hover::Info { pal.text } else { pal.dim };
        widgets::icon(canvas, icons::INFO, &ib, scale(18, dpi), icon_c, &g.page);
        let (left, right) = (g.cols[0], g.cols[4]);
        // Column titles and the line under them.
        for (r, colors) in &g.headers {
            let hd = self.win(g, r);
            let titles: &[(&str, usize)] = if *colors { &[("ColScope", 0), ("ColLight", 1), ("ColDark", 2), ("ColInfo", 3)] } else { &[("ColScope", 0), ("ColValue", 1), ("ColInfo", 3)] };
            with_font(dc, f.bold, || {
                gdi::text_color(dc, pal.dim);
                for &(key, c) in titles {
                    if c == 3 && !g.info_on {
                        continue;
                    }
                    let end = if c == 1 && !*colors { g.value_end } else { g.cols[c + 1] };
                    draw_text(dc, &tr(key), &rect(g.cols[c], hd.top, end, hd.bottom), gdi::LINE);
                }
            });
            fill(dc, &rect(left, hd.bottom, right, hd.bottom + 1), pal.line);
        }
        for row in &g.rows {
            let r = self.win(g, &rect(left, row.y, right, row.y + row.h));
            if r.bottom < g.page.top || r.top > g.page.bottom {
                continue;
            }
            let (name, info) = match row.kind {
                RowKind::General(i) => GENERAL[i],
                RowKind::Color(i) => NAMES[i],
            };
            with_font(dc, f.ui, || {
                gdi::text_color(dc, pal.text);
                draw_text(dc, &tr(name), &rect(g.cols[0], r.top, g.cols[1] - scale(8, dpi), r.bottom), gdi::LINE);
                if g.info_on {
                    gdi::text_color(dc, pal.dim);
                    let th = gdi::text_height(dc, &tr(info), (g.cols[4] - g.cols[3]).max(1));
                    let top = r.top + ((row.h - th) / 2).max(0);
                    draw_text(dc, &tr(info), &rect(g.cols[3], top, g.cols[4], r.bottom), gdi::WRAP);
                }
            });
            match row.kind {
                RowKind::General(i) => self.paint_general(dc, canvas, f, pal, dpi, g, i, general, editing),
                RowKind::Color(i) => self.paint_colors(dc, canvas, f, pal, dpi, g, i, theme, editing),
            }
            fill(dc, &rect(left, r.bottom, right, r.bottom + 1), pal.line);
        }
        gdi::flush();
        widgets::limit(None);
        gdi::unclip(dc);
    }

    /// A text field and its text (`dim`: a default, in the secondary
    /// colour). `framed`: a thin frame, the hover colour inside under the
    /// mouse; else only the hover colour under the mouse.
    #[allow(clippy::too_many_arguments)]
    fn paint_field(&self, dc: HDC, canvas: Canvas, font: HFONT, pal: &Palette, dpi: i32, g: &Geo, r: &RECT, text: &str, dim: bool, hot: bool, editing: bool, framed: bool) {
        gdi::flush();
        let rr = scale(4, dpi) as f32;
        let (l, t, rt, b) = (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
        if framed {
            canvas.round_rect(l, t, rt, b, rr, if editing { pal.accent } else { pal.line }, &g.page);
            canvas.round_rect(l + 1.0, t + 1.0, rt - 1.0, b - 1.0, rr - 1.0, if hot && !editing { pal.hover } else { pal.back }, &g.page);
        } else if hot && !editing {
            canvas.round_rect(l, t, rt, b, rr, pal.hover, &g.page);
        }
        if !editing {
            with_font(dc, font, || {
                gdi::text_color(dc, if dim { pal.dim } else { pal.text });
                draw_text(dc, text, &rect(r.left + scale(6, dpi), r.top, r.right - scale(4, dpi), r.bottom), gdi::LINE);
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_general(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, g: &Geo, i: usize, v: &General, editing: Option<Field>) {
        let field = |field: Field, text: String, dim: bool| {
            if let Some(r) = self.field_box(g, field, dpi) {
                self.paint_field(dc, canvas, f.ui, pal, dpi, g, &r, &text, dim, self.hover == Hover::Field(field), editing == Some(field), true);
            }
        };
        match i {
            0 => {
                if let Some(s) = self.ui_theme_buttons(g, dc, f, dpi) {
                    let labels = UI_THEMES.map(tr);
                    let hover = match self.hover {
                        Hover::UiTheme(i) => Some(i),
                        _ => None,
                    };
                    widgets::segmented(dc, canvas, f.ui, pal, dpi, &s, labels.each_ref().map(|s| s.as_str()), v.ui_theme, hover, true);
                }
            }
            1 => {
                let Some(r) = self.language_box(g, dpi) else { return };
                let hot = self.hover == Hover::Language;
                let bs = r.bottom - r.top;
                self.paint_field(dc, canvas, f.ui, pal, dpi, g, &rect(r.left, r.top, r.right, r.bottom), &v.language, false, hot, false, true);
                gdi::flush();
                let chev = rect(r.right - bs, r.top, r.right, r.bottom);
                widgets::icon(canvas, icons::CHEVRON_DOWN, &chev, scale(14, dpi), if hot { pal.text } else { pal.dim }, &g.page);
            }
            2 => field(Field::NumberFormat, v.number_format.clone(), false),
            3 => {
                let (t, dim) = if v.font.is_empty() { (crate::i18n::trf("GenDefault", &[&v.font_default]), true) } else { (v.font.clone(), false) };
                field(Field::Font, t, dim)
            }
            4 => {
                let (t, dim) = if v.font_size <= 0 { (crate::i18n::trf("GenDefault", &[&v.size_default.to_string()]), true) } else { (v.font_size.to_string(), false) };
                field(Field::FontSize, t, dim)
            }
            _ => {
                if let Some(r) = self.debug_switch(g, dpi) {
                    widgets::switch(dc, canvas, f.ui, pal, dpi, &r, v.debug_log, true, "", self.hover == Hover::DebugLog);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_colors(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, g: &Geo, row: usize, theme: &[[u32; 13]; 2], editing: Option<Field>) {
        for t in 0..2 {
            let Some((sw, code)) = self.cell(g, row, t, dpi) else { continue };
            let field = Field::Color(row, t);
            self.paint_field(dc, canvas, f.code, pal, dpi, g, &code, &hex(theme[t][row]), false, self.hover == Hover::Field(field), editing == Some(field), false);
            // The swatch: the colour in a thin frame (seen on a page of the
            // same colour); the frame in the accent under the mouse.
            gdi::flush();
            let rr = scale(4, dpi) as f32;
            let frame_c = if self.hover == Hover::Swatch(row, t) { pal.accent } else { icons::mix(pal.back, pal.text, 60) };
            canvas.round_rect(sw.left as f32 - 1.0, sw.top as f32 - 1.0, sw.right as f32 + 1.0, sw.bottom as f32 + 1.0, rr + 1.0, frame_c, &g.page);
            canvas.round_rect(sw.left as f32, sw.top as f32, sw.right as f32, sw.bottom as f32, rr, gdi::rgb(theme[t][row]), &g.page);
        }
    }
}
