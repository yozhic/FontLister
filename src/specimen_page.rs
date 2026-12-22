//! The Specimen tab: the font name (H1) and a line under it (SH: version,
//! number of glyphs); the sections Character Map, Pangrams and Custom Text
//! (H2) with sample text set in the font; a tool bar with the text sizes
//! and, for a variable font, opsz and wght. Texts: config\*.cfg next to the
//! plugin (`specimen.rs`); rows: [Specimen] CharMap, Pangrams; the text of
//! Custom Text: [Specimen] Custom (a heading of custom.cfg). Text is shaped
//! by harfrust (OpenType fonts) and drawn by FreeType. Draws only through
//! `gdi`, `widgets` and `Canvas`.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::config::{HeadingStyle, NotDef, SPECIMEN_SIZE_MAX, SPECIMEN_SIZE_MIN, SpecimenSettings};
use crate::gdi::{self, Canvas, Palette, draw_text, fill, in_rect, line_height, make_font, rect, scale, text_width, with_font};
use crate::i18n::{tr, trf};
use crate::icons;
use crate::render::Glyphs;
use crate::shaping::FontShaper;
use crate::specimen::{self, CfgText, Line};
use crate::widgets;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    CharMap,
    Pangrams,
    Custom,
}

impl Section {
    fn key(self) -> &'static str {
        match self {
            Section::CharMap => "SecCharMap",
            Section::Pangrams => "SecPangrams",
            Section::Custom => "SecCustom",
        }
    }

    /// Rows that cannot be deleted.
    fn min(self) -> usize {
        match self {
            Section::CharMap => specimen::CHARMAP_MIN,
            _ => specimen::PANGRAMS_MIN,
        }
    }
}

/// The buttons at the end of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Menu,
    Delete,
    Add,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    None,
    Button(Section, usize, Button),
    Slider(usize),
    /// The button that folds the tool bar to two rows and unfolds it.
    Fold,
}

/// What the viewer does after a click.
#[derive(Clone)]
pub enum Action {
    None,
    /// Lay out again (rows, sizes changed).
    Relayout,
    /// Show the menu of a row under `at`: the lines of its .cfg file (the
    /// headings of custom.cfg for Custom Text).
    Menu { section: Section, row: usize, at: RECT },
}

/// A slider of the tool bar.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Slider {
    Size,
    Custom,
    /// A variable axis: number in `axes`.
    Axis(usize),
}

/// An axis with a slider: its tag, range and name in the font (fvar).
#[derive(Clone, Debug)]
pub struct Axis {
    pub tag: String,
    pub min: f32,
    pub max: f32,
    pub name: Option<String>,
}

/// Smallest and largest width of a slider (100 % scale); height of a row
/// of the tool bar.
pub const SLIDER_MIN: i32 = 100;
pub const SLIDER_MAX: i32 = 600;
pub const ROW_H: i32 = 44;

struct Fonts {
    h1: HFONT,
    sh: HFONT,
    h2: HFONT,
    /// H2 at 80 %: synthesized small capitals.
    h2_small: HFONT,
    small: HFONT,
}

enum Kind {
    Title,
    Sub,
    Heading(Section),
    /// Sample text: lines, size in pixels, line height and ascent.
    Row { section: Section, row: usize, lines: Vec<Line>, px: i32, line_h: i32, ascent: i32, note: Option<String> },
}

struct Block {
    y: i32,
    h: i32,
    kind: Kind,
}

#[derive(Clone)]
struct Geo {
    /// The scrolling area.
    page: RECT,
    toolbar: RECT,
    sliders: Vec<(Slider, RECT)>,
    /// The fold button: when the sliders take more than two rows.
    fold: Option<RECT>,
    /// Left edge of the text, right edge of the row text, left edge of the buttons.
    left: i32,
    text_right: i32,
    buttons: i32,
}

pub struct SpecimenView {
    glyphs: Option<Glyphs>,
    shaper: Option<FontShaper>,
    /// The face shown (entry of the face menu).
    pub face: Option<usize>,
    /// Every axis of a variable face and its value (user units); the values
    /// the face opened with (Ctrl+click on an axis slider goes back to them).
    coords: Vec<(String, f32)>,
    start: Vec<(String, f32)>,
    /// Axes with a slider: opsz, wght.
    axes: Vec<Axis>,
    charmap: Vec<String>,
    pangrams: Vec<String>,
    custom: Vec<CfgText>,
    /// The .notdef glyph of the font is not empty.
    notdef_ok: bool,
    title: String,
    sub: String,
    fonts: Option<Fonts>,
    blocks: Vec<Block>,
    pub top: i32,
    height: i32,
    geo: Option<Geo>,
    pub hover: Hover,
    /// The slider being dragged.
    pub drag: Option<usize>,
    /// The tool bar shows two rows of sliders (more rows than two: the fold
    /// button). A font opens unfolded.
    folded: bool,
}

fn pad(dpi: i32) -> i32 {
    scale(20, dpi)
}

fn button_size(dpi: i32) -> i32 {
    scale(26, dpi)
}

impl Default for SpecimenView {
    fn default() -> SpecimenView {
        SpecimenView {
            glyphs: None,
            shaper: None,
            face: None,
            coords: Vec::new(),
            start: Vec::new(),
            axes: Vec::new(),
            charmap: Vec::new(),
            pangrams: Vec::new(),
            custom: Vec::new(),
            notdef_ok: false,
            title: String::new(),
            sub: String::new(),
            fonts: None,
            blocks: Vec::new(),
            top: 0,
            height: 0,
            geo: None,
            hover: Hover::None,
            drag: None,
            folded: false,
        }
    }
}

impl SpecimenView {
    // -- data --

    /// Another font or face: draw it again from the start.
    pub fn reset(&mut self) {
        self.glyphs = None;
        self.shaper = None;
        self.face = None;
        self.top = 0;
    }

    /// The glyphs of face `face`; `inst`: the axis values of a named
    /// instance (else the defaults).
    pub fn set_font(&mut self, glyphs: Glyphs, face: usize, inst: Option<&[(String, f32)]>) {
        let axes = glyphs.axes();
        self.coords = axes.iter().map(|(t, _, def, _)| (t.clone(), inst.and_then(|i| i.iter().find(|(it, _)| it == t)).map_or(*def, |(_, v)| *v))).collect();
        self.start = self.coords.clone();
        let names = glyphs.sfnt().map(|(d, i)| crate::font::sfnt::axis_names(&d, i)).unwrap_or_default();
        self.axes = axes
            .iter()
            .map(|(t, min, _, max)| Axis { tag: t.clone(), min: *min, max: *max, name: names.iter().find(|(nt, _)| nt == t).map(|(_, n)| n.clone()) })
            .collect();
        self.folded = false;
        self.shaper = glyphs.sfnt().and_then(|(d, i)| FontShaper::new(d.to_vec(), i));
        let mut glyphs = glyphs;
        self.notdef_ok = notdef_drawn(&mut glyphs);
        self.glyphs = Some(glyphs);
        self.face = Some(face);
        self.apply_coords();
    }

    fn apply_coords(&mut self) {
        if let Some(g) = &mut self.glyphs {
            if !self.coords.is_empty() {
                g.set_variations(&self.coords);
            }
        }
    }

    /// The texts of the .cfg files, the font name and the line under it.
    pub fn set_texts(&mut self, charmap: Vec<String>, pangrams: Vec<String>, custom: Vec<CfgText>, title: String, sub: String) {
        (self.charmap, self.pangrams, self.custom, self.title, self.sub) = (charmap, pangrams, custom, title, sub);
    }

    /// Lines of the .cfg file of a section, for the menu of a row; the
    /// headings of custom.cfg for Custom Text.
    pub fn menu_items(&self, section: Section) -> Vec<String> {
        match section {
            Section::CharMap => self.charmap.clone(),
            Section::Pangrams => self.pangrams.clone(),
            Section::Custom => self.custom.iter().map(|t| t.title.clone()).collect(),
        }
    }

    /// The text of Custom Text: the chosen one of custom.cfg (the first when
    /// the number is past the end); None when the section is off or empty.
    fn custom_text(&self, st: &SpecimenSettings) -> Option<&str> {
        let t = self.custom.get(st.custom).or(self.custom.first())?;
        (st.custom_size > 0 && !t.text.trim().is_empty()).then_some(t.text.as_str())
    }

    /// custom.cfg has headings: Custom Text has a menu.
    fn custom_menu(&self) -> bool {
        self.custom.iter().any(|t| !t.title.is_empty())
    }

    fn rows<'a>(st: &'a mut SpecimenSettings, section: Section) -> &'a mut Vec<usize> {
        match section {
            Section::CharMap => &mut st.charmap,
            _ => &mut st.pangrams,
        }
    }

    /// The item chosen in the menu now.
    pub fn menu_current(&self, st: &SpecimenSettings, section: Section, row: usize) -> Option<usize> {
        match section {
            Section::CharMap => st.charmap.get(row).copied(),
            Section::Pangrams => st.pangrams.get(row).copied(),
            Section::Custom => Some(st.custom.min(self.custom.len().saturating_sub(1))),
        }
    }

    /// The menu chose line `line` for a row (Custom Text: heading `line`).
    pub fn set_row(&mut self, st: &mut SpecimenSettings, section: Section, row: usize, line: usize) {
        if section == Section::Custom {
            st.custom = line;
            return;
        }
        if let Some(r) = Self::rows(st, section).get_mut(row) {
            *r = line;
        }
    }

    // -- scrolling --

    pub fn page_rect(&self) -> Option<RECT> {
        self.geo.as_ref().map(|g| g.page)
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    /// Is `y` (window) over the Custom Text section?
    pub fn over_custom(&self, y: i32) -> bool {
        let Some(g) = &self.geo else { return false };
        let py = y - g.page.top + self.top;
        let start = self.blocks.iter().find(|b| matches!(b.kind, Kind::Heading(Section::Custom)));
        start.is_some_and(|b| py >= b.y)
    }

    // -- layout --

    pub fn make_fonts(&mut self, st: &SpecimenSettings, ui_face: &str, ui_h: i32, dpi: i32) {
        self.delete_fonts();
        let font = |h: &HeadingStyle, k: f32| make_font(&h.face, -((h.size * k * dpi as f32 / 72.0).round() as i32).max(1), h.weight, false);
        self.fonts = Some(Fonts {
            h1: font(&st.h1, 1.0),
            sh: font(&st.sh, 1.0),
            h2: font(&st.h2, 1.0),
            h2_small: font(&st.h2, 0.8),
            small: make_font(ui_face, -(ui_h.abs() * 9 / 10).max(1), 400, false),
        });
    }

    pub fn delete_fonts(&mut self) {
        if let Some(f) = self.fonts.take() {
            for h in [f.h1, f.sh, f.h2, f.h2_small, f.small] {
                gdi::delete_font(h);
            }
        }
    }

    /// Places for the window; `sb` = width of the scroll bar.
    #[allow(clippy::too_many_arguments)]
    pub fn layout(&mut self, dc: HDC, client: &RECT, bar_h: i32, dpi: i32, sb: i32, st: &SpecimenSettings) {
        let Some(f) = &self.fonts else { return };
        let (h1, sh, h2, small) = (f.h1, f.sh, f.h2, f.small);
        let p = pad(dpi);
        // The tool bar: the sliders in a row, as many rows as they need at
        // their smallest width; more than two rows: the fold button.
        let mut kinds = vec![Slider::Size, Slider::Custom];
        kinds.extend((0..self.axes.len()).map(Slider::Axis));
        let gap = scale(28, dpi);
        let (min, max, bs) = (scale(SLIDER_MIN, dpi), scale(SLIDER_MAX, dpi), button_size(dpi));
        let n = kinds.len();
        let mut width = client.right - 2 * p;
        let mut rows = specimen::slider_rows(n, &[n], 1, width, gap, min);
        if rows.len() > 2 {
            width -= bs + gap;
            rows = specimen::slider_rows(n, &[n], 1, width, gap, min);
        }
        let shown = if self.folded && rows.len() > 2 { 2 } else { rows.len() };
        let rh = scale(ROW_H, dpi);
        let toolbar = rect(0, client.bottom - shown as i32 * rh - scale(8, dpi), client.right, client.bottom);
        let mut sliders = Vec::new();
        let mut kinds = kinds.into_iter();
        for (r, &count) in rows.iter().enumerate().take(shown) {
            let w = ((width - (count as i32 - 1) * gap) / count as i32).clamp(min, max);
            let top = toolbar.top + scale(4, dpi) + r as i32 * rh;
            for i in 0..count as i32 {
                let x = p + i * (w + gap);
                sliders.extend(kinds.next().map(|k| (k, rect(x, top + scale(4, dpi), x + w, top + rh - scale(4, dpi)))));
            }
        }
        // At the bottom right, so that it stays under the mouse.
        let fold = (rows.len() > 2).then(|| {
            let (r, b) = (client.right - p, toolbar.bottom - scale(4, dpi) - (rh - bs) / 2);
            rect(r - bs, b - bs, r, b)
        });
        let page = rect(0, bar_h, client.right, toolbar.top.max(bar_h));
        let view_h = page.bottom - page.top;
        let _ = small;
        for bar in [0, sb] {
            let right = client.right - bar - p;
            let bs = button_size(dpi);
            let buttons = right - 3 * bs;
            let geo = Geo { page, toolbar, sliders: Vec::new(), fold, left: p, text_right: buttons - scale(12, dpi), buttons };
            self.build(dc, &geo, h1, sh, h2, dpi, st, client.right - bar - p);
            self.geo = Some(geo);
            if self.height <= view_h {
                break;
            }
        }
        if let Some(g) = &mut self.geo {
            g.sliders = sliders;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build(&mut self, dc: HDC, g: &Geo, h1: HFONT, sh: HFONT, h2: HFONT, dpi: i32, st: &SpecimenSettings, full_right: i32) {
        let mut blocks = Vec::new();
        let mut y = scale(12, dpi) + scale(st.h1.margin.0, dpi);
        let lh = |font: HFONT| with_font(dc, font, || line_height(dc));
        let h = lh(h1);
        blocks.push(Block { y, h, kind: Kind::Title });
        y += h + scale(st.h1.margin.1, dpi);
        if !self.sub.is_empty() {
            let h = lh(sh);
            blocks.push(Block { y, h, kind: Kind::Sub });
            y += h;
        }
        let mut sections = vec![Section::CharMap, Section::Pangrams];
        if self.custom_text(st).is_some() {
            sections.push(Section::Custom);
        }
        let custom_right = if self.custom_menu() { g.text_right } else { full_right };
        let font_notdef = st.notdef == NotDef::Font && self.notdef_ok;
        let size_px = |pt: i32| (pt as f32 * dpi as f32 / 72.0).round() as i32;
        for sec in sections {
            y += scale(st.h2.margin.0, dpi);
            let h = lh(h2) + scale(6, dpi);
            blocks.push(Block { y, h, kind: Kind::Heading(sec) });
            y += h + scale(st.h2.margin.1, dpi);
            let (texts, px, right): (Vec<(usize, Option<String>)>, i32, i32) = match sec {
                Section::Custom => (vec![(0, self.custom_text(st).map(str::to_string))], size_px(st.custom_size), custom_right),
                Section::CharMap => (st.charmap.iter().map(|&r| (r, self.charmap.get(r).cloned())).collect(), size_px(st.size), g.text_right),
                Section::Pangrams => (st.pangrams.iter().map(|&r| (r, self.pangrams.get(r).cloned())).collect(), size_px(st.size), g.text_right),
            };
            for (row, (line_no, text)) in texts.into_iter().enumerate() {
                let file = if sec == Section::CharMap { "charmap.cfg" } else { "pangrams.cfg" };
                let (lines, line_h, ascent) = match &text {
                    Some(t) => self.lay_text(t, px, (right - g.left) as f32, font_notdef),
                    None => (Vec::new(), 0, 0),
                };
                let note = text.is_none().then(|| trf("RowMissing", &[&(line_no + 1).to_string(), file]));
                let h = if note.is_some() { button_size(dpi) } else { (lines.len() as i32 * line_h).max(button_size(dpi)) };
                blocks.push(Block { y, h, kind: Kind::Row { section: sec, row, lines, px, line_h, ascent, note } });
                y += h + scale(10, dpi);
            }
        }
        self.height = y + scale(16, dpi);
        self.blocks = blocks;
    }

    /// Text in lines of `width` pixels: (lines, line height, ascent).
    /// `font_notdef`: a missing character is the .notdef glyph of the font
    /// (else a box at least 0.6 em wide).
    fn lay_text(&mut self, text: &str, px: i32, width: f32, font_notdef: bool) -> (Vec<Line>, i32, i32) {
        let Some(g) = &mut self.glyphs else { return (Vec::new(), 0, 0) };
        let m = g.metrics;
        let bitmap = g.is_bitmap();
        let k = if bitmap { 1.0 } else { px as f32 / m.upem.max(1) as f32 };
        let (asc, desc) = ((m.ascender as f32 * k).round() as i32, (m.descender as f32 * k).round() as i32);
        let line_h = (((asc - desc) as f32) * 1.15).ceil() as i32;
        let line_h = line_h.max(px).max(1);
        let ascent = asc + (line_h - (asc - desc)) / 2;
        let missing_w = px as f32 * 0.6;
        let coords = self.coords.clone();
        let lines = match &self.shaper {
            Some(sh) => {
                let ku = px as f32 / sh.units_per_em().max(1) as f32;
                specimen::layout(text, width, 0.0, &mut |word| {
                    sh.shape_text(word, &coords, &[])
                        .into_iter()
                        .map(|p| {
                            let adv = p.advance as f32 * ku;
                            let adv = if p.id == 0 && !font_notdef { adv.max(missing_w) } else { adv };
                            specimen::Glyph::new(p.id, p.cluster as usize, adv, p.dx as f32 * ku, p.dy as f32 * ku)
                        })
                        .collect()
                })
            }
            // Type 1, FON …: a glyph per character, FreeType widths.
            None => specimen::layout(text, width, 0.0, &mut |word| {
                word.char_indices()
                    .map(|(i, c)| {
                        let id = g.gid(c as u32).unwrap_or(0);
                        let advance = if id == 0 && !font_notdef { missing_w } else { g.render(id, if bitmap { 0 } else { px as u32 }).map_or(0, |b| b.advance) as f32 };
                        specimen::Glyph::new(id, i, advance, 0.0, 0.0)
                    })
                    .collect()
            }),
        };
        (lines, line_h, ascent)
    }

    // -- mouse --

    /// Buttons of a row, window coordinates.
    fn buttons(&self, g: &Geo, b: &Block, dpi: i32) -> Vec<(Button, RECT)> {
        let Kind::Row { section, row, line_h, .. } = &b.kind else { return Vec::new() };
        if *section == Section::Custom && !self.custom_menu() {
            return Vec::new();
        }
        let bs = button_size(dpi);
        let first = if *line_h > 0 { (*line_h).min(b.h) } else { b.h };
        let top = g.page.top - self.top + b.y + (first - bs) / 2;
        let count = match section {
            Section::CharMap => self.blocks.iter().filter(|x| matches!(x.kind, Kind::Row { section: Section::CharMap, .. })).count(),
            _ => self.blocks.iter().filter(|x| matches!(x.kind, Kind::Row { section: Section::Pangrams, .. })).count(),
        };
        let at = |slot: i32| rect(g.buttons + slot * bs, top, g.buttons + (slot + 1) * bs, top + bs);
        let mut v = vec![(Button::Menu, at(0))];
        if *section == Section::Custom {
            return v;
        }
        if *row >= section.min() {
            v.push((Button::Delete, at(1)));
        }
        if *row + 1 == count {
            v.push((Button::Add, at(2)));
        }
        v
    }

    pub fn hover_at(&self, dpi: i32, x: i32, y: i32) -> Hover {
        let Some(g) = &self.geo else { return Hover::None };
        if let Some(i) = g.sliders.iter().position(|(_, r)| in_rect(r, x, y)) {
            return Hover::Slider(i);
        }
        if g.fold.is_some_and(|r| in_rect(&r, x, y)) {
            return Hover::Fold;
        }
        if !in_rect(&g.page, x, y) {
            return Hover::None;
        }
        for b in &self.blocks {
            if let Kind::Row { section, row, .. } = &b.kind {
                if let Some((k, _)) = self.buttons(g, b, dpi).into_iter().find(|(_, r)| in_rect(r, x, y)) {
                    return Hover::Button(*section, *row, k);
                }
            }
        }
        Hover::None
    }

    pub fn is_button(&self) -> bool {
        !matches!(self.hover, Hover::None)
    }

    pub fn tip(&self) -> Option<(usize, String)> {
        match self.hover {
            Hover::Button(s, r, k) => {
                let key = match k {
                    Button::Menu if s == Section::Custom => "CustomMenuTip",
                    Button::Menu => "RowMenuTip",
                    Button::Delete => "RowDeleteTip",
                    Button::Add => "RowAddTip",
                };
                Some((3 << 28 | (s as usize) << 20 | r << 4 | k as usize, tr(key)))
            }
            Hover::Slider(i) => match self.slider_kind(i)? {
                Slider::Axis(a) => {
                    let ax = self.axes.get(a)?;
                    Some((3 << 28 | 0xFF << 20 | i, specimen::axis_tip(&ax.tag, ax.name.as_deref())))
                }
                _ => None,
            },
            Hover::Fold => Some((3 << 28 | 0xFE << 20 | self.folded as usize, tr(if self.folded { "ExpandBar" } else { "CollapseBar" }))),
            _ => None,
        }
    }

    /// A click; `ctrl`: Ctrl+click, a slider goes back to its factory value.
    pub fn click(&mut self, st: &mut SpecimenSettings, dpi: i32, x: i32, y: i32, ctrl: bool) -> Action {
        match self.hover_at(dpi, x, y) {
            Hover::Fold => {
                self.folded = !self.folded;
                Action::Relayout
            }
            Hover::Slider(i) if ctrl => {
                self.reset_slider(st, i);
                Action::Relayout
            }
            Hover::Slider(i) => {
                self.drag = Some(i);
                self.drag_to(st, dpi, x);
                Action::Relayout
            }
            Hover::Button(section, row, Button::Menu) => {
                let Some(g) = &self.geo else { return Action::None };
                let at = self
                    .blocks
                    .iter()
                    .filter_map(|b| match &b.kind {
                        Kind::Row { section: s, row: r, .. } if *s == section && *r == row => self.buttons(g, b, dpi).first().map(|(_, r)| *r),
                        _ => None,
                    })
                    .next()
                    .unwrap_or(rect(x, y, x, y));
                Action::Menu { section, row, at }
            }
            Hover::Button(section, row, Button::Delete) => {
                let rows = Self::rows(st, section);
                if row >= section.min() && row < rows.len() {
                    rows.remove(row);
                }
                self.hover = Hover::None;
                Action::Relayout
            }
            Hover::Button(section, _, Button::Add) => {
                let lines = self.menu_items(section).len();
                let rows = Self::rows(st, section);
                rows.push(specimen::next_row(rows, lines));
                self.hover = Hover::None;
                Action::Relayout
            }
            Hover::None => Action::None,
        }
    }

    fn slider_kind(&self, i: usize) -> Option<Slider> {
        self.geo.as_ref()?.sliders.get(i).map(|s| s.0)
    }

    /// Value of slider `i`: (now, minimum, maximum, step of the wheel).
    /// Custom Text size: one step below the smallest size is Off.
    fn slider_range(&self, st: &SpecimenSettings, i: usize) -> Option<(f32, f32, f32, f32)> {
        let (lo, hi) = (SPECIMEN_SIZE_MIN as f32, SPECIMEN_SIZE_MAX as f32);
        Some(match self.slider_kind(i)? {
            Slider::Size => (st.size as f32, lo, hi, 1.0),
            Slider::Custom => (if st.custom_size == 0 { lo - 1.0 } else { st.custom_size as f32 }, lo - 1.0, hi, 1.0),
            Slider::Axis(a) => {
                let ax = self.axes.get(a)?;
                let v = self.coords.iter().find(|(t, _)| *t == ax.tag).map_or(ax.min, |(_, v)| *v);
                (v, ax.min, ax.max, axis_step(ax))
            }
        })
    }

    fn set_slider(&mut self, st: &mut SpecimenSettings, i: usize, v: f32) -> bool {
        let Some((cur, lo, hi, _)) = self.slider_range(st, i) else { return false };
        let v = v.clamp(lo, hi);
        match self.slider_kind(i) {
            Some(Slider::Size) => st.size = v.round() as i32,
            Some(Slider::Custom) => st.custom_size = if v.round() < lo + 1.0 { 0 } else { v.round() as i32 },
            Some(Slider::Axis(a)) => {
                let ax = &self.axes[a];
                let step = axis_step(ax);
                let v = ((v / step).round() * step).clamp(lo, hi);
                if let Some(c) = self.coords.iter_mut().find(|(t, _)| *t == ax.tag) {
                    c.1 = v;
                }
                self.apply_coords();
            }
            None => return false,
        }
        self.slider_range(st, i).is_some_and(|(now, ..)| now != cur)
    }

    /// Slider `i` at its factory value: the size of [Specimen], the axis
    /// value the face opened with.
    fn reset_slider(&mut self, st: &mut SpecimenSettings, i: usize) {
        match self.slider_kind(i) {
            Some(Slider::Size) => st.size = st.size_default,
            Some(Slider::Custom) => st.custom_size = st.custom_default,
            Some(Slider::Axis(a)) => {
                let tag = self.axes[a].tag.clone();
                let v = self.start.iter().find(|(t, _)| *t == tag).map(|(_, v)| *v);
                if let (Some(v), Some(c)) = (v, self.coords.iter_mut().find(|(t, _)| *t == tag)) {
                    c.1 = v;
                }
                self.apply_coords();
            }
            None => {}
        }
    }

    /// Dragging slider `drag` to mouse x. True: the value changed.
    pub fn drag_to(&mut self, st: &mut SpecimenSettings, dpi: i32, x: i32) -> bool {
        let Some(i) = self.drag else { return false };
        let Some(r) = self.geo.as_ref().and_then(|g| g.sliders.get(i)).map(|s| s.1) else { return false };
        let Some((_, lo, hi, _)) = self.slider_range(st, i) else { return false };
        self.set_slider(st, i, lo + widgets::slider_t(&r, dpi, x) * (hi - lo))
    }

    /// The wheel over slider `i`.
    pub fn wheel_slider(&mut self, st: &mut SpecimenSettings, i: usize, notches: i32) -> bool {
        let Some((v, _, _, step)) = self.slider_range(st, i) else { return false };
        self.set_slider(st, i, v + notches as f32 * step)
    }

    /// The slider under the mouse.
    pub fn slider_at(&self, x: i32, y: i32) -> Option<usize> {
        self.geo.as_ref()?.sliders.iter().position(|(_, r)| in_rect(r, x, y))
    }

    // -- drawing --

    #[allow(clippy::too_many_arguments)]
    pub fn paint(&mut self, dc: HDC, canvas: Canvas, pal: &Palette, dark: bool, dpi: i32, st: &SpecimenSettings, client: &RECT) {
        let (Some(g), Some(f)) = (self.geo.clone(), &self.fonts) else { return };
        let (h1, sh, h2, h2_small, small) = (f.h1, f.sh, f.h2, f.h2_small, f.small);
        let color = |h: &HeadingStyle| gdi::rgb(if dark { h.dark } else { h.light });
        let p = pad(dpi);
        gdi::clip(dc, &g.page);
        let off = g.page.top - self.top;
        let mut jobs: Vec<(i32, i32, i32, &Line)> = Vec::new();
        let mut boxes: Vec<RECT> = Vec::new();
        for b in &self.blocks {
            let t = off + b.y;
            if t + b.h < g.page.top || t > g.page.bottom {
                continue;
            }
            let r = rect(p, t, client.right - p, t + b.h);
            match &b.kind {
                Kind::Title => with_font(dc, h1, || {
                    gdi::text_color(dc, color(&st.h1));
                    draw_text(dc, &self.title, &r, gdi::LINE);
                }),
                Kind::Sub => with_font(dc, sh, || {
                    gdi::text_color(dc, color(&st.sh));
                    draw_text(dc, &self.sub, &r, gdi::LINE);
                }),
                Kind::Heading(s) => {
                    if let Some(back) = st.h2_back[dark as usize] {
                        fill(dc, &rect(0, t, client.right, t + b.h), gdi::rgb(back));
                    }
                    let runs = match st.h2.variant {
                        crate::config::Variant::Normal => vec![(tr(s.key()), false)],
                        crate::config::Variant::SmallCaps => caps_runs(&tr(s.key()), false),
                        crate::config::Variant::AllSmallCaps => caps_runs(&tr(s.key()), true),
                    };
                    // Runs on one baseline: that of H2 at the bottom of the row.
                    let (asc, lh) = with_font(dc, h2, || (gdi::ascent(dc), line_height(dc)));
                    let base = t + b.h - scale(4, dpi) - (lh - asc);
                    let mut x = p;
                    for (run, is_small) in runs {
                        let font = if is_small { h2_small } else { h2 };
                        with_font(dc, font, || {
                            gdi::text_color(dc, color(&st.h2));
                            let top = base - gdi::ascent(dc);
                            draw_text(dc, &run, &rect(x, top, client.right - p, top + lh * 2), DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX);
                            x += text_width(dc, &run);
                        });
                    }
                    if st.h2_border {
                        fill(dc, &rect(p, t + b.h - 1, client.right - p, t + b.h), pal.line);
                    }
                }
                Kind::Row { lines, px, line_h, ascent, note, .. } => {
                    if let Some(n) = note {
                        with_font(dc, small, || {
                            gdi::text_color(dc, pal.dim);
                            draw_text(dc, n, &r, gdi::LINE);
                        });
                    }
                    let right = if matches!(b.kind, Kind::Row { section: Section::Custom, .. }) && !self.custom_menu() { client.right - p } else { g.text_right };
                    for (li, line) in lines.iter().enumerate() {
                        let base = t + li as i32 * line_h + ascent;
                        let x0 = if line.rtl { right - line.width.round() as i32 } else { g.left };
                        jobs.push((x0, base, *px, line));
                    }
                }
            }
        }
        // Buttons of the rows.
        let mut icons_to_draw: Vec<(icons::Icon, RECT, u32)> = Vec::new();
        for b in &self.blocks {
            if let Kind::Row { section, row, .. } = &b.kind {
                for (k, r) in self.buttons(&g, b, dpi) {
                    let hot = self.hover == Hover::Button(*section, *row, k);
                    if hot {
                        fill(dc, &r, pal.hover);
                    }
                    let shape = match k {
                        Button::Menu => icons::CHEVRON_DOWN,
                        Button::Delete => icons::TRASH_2,
                        Button::Add => icons::PLUS,
                    };
                    icons_to_draw.push((shape, r, if hot { pal.text } else { pal.dim }));
                }
            }
        }
        gdi::flush();
        let font_notdef = st.notdef == NotDef::Font && self.notdef_ok;
        if let Some(gl) = &mut self.glyphs {
            gl.set_foreground(pal.text);
            let bitmap = gl.is_bitmap();
            let m = gl.metrics;
            for (x0, base, px, line) in jobs {
                let k = if bitmap { 1.0 } else { px as f32 / m.upem.max(1) as f32 };
                for (glyph, x) in &line.glyphs {
                    let pen = x0 as f32 + x + glyph.dx;
                    if glyph.id == 0 && !font_notdef {
                        // Not in the font: an empty box, as wide as most letters.
                        let cap = m.cap_height.map_or(px as f32 * 0.7, |c| c as f32 * k);
                        let w = glyph.advance * 0.7;
                        let l = (pen + glyph.advance * 0.15).round() as i32;
                        boxes.push(rect(l, base - cap.round() as i32, l + w.round() as i32, base));
                        continue;
                    }
                    let Some(bm) = gl.render(glyph.id, if bitmap { 0 } else { px as u32 }) else { continue };
                    canvas.glyph(&bm, pen.round() as i32, base - glyph.dy.round() as i32, pal.text, 1, &g.page);
                }
            }
        }
        for r in boxes {
            gdi::frame(dc, &r, pal.dim);
        }
        gdi::flush();
        for (shape, r, c) in icons_to_draw {
            widgets::icon(canvas, shape, &r, scale(16, dpi), c, &g.page);
        }
        gdi::unclip(dc);
        // The tool bar.
        fill(dc, &g.toolbar, pal.bar);
        fill(dc, &rect(0, g.toolbar.top, g.toolbar.right, g.toolbar.top + 1), pal.line);
        for (i, (kind, r)) in g.sliders.iter().enumerate() {
            let Some((v, lo, hi, _)) = self.slider_range(st, i) else { continue };
            let (label, value) = match kind {
                Slider::Size => (tr("SpecimenSize"), format!("{} pt", v as i32)),
                Slider::Custom if st.custom_size == 0 => (tr("CustomTextSize"), tr("SizeOff")),
                Slider::Custom => (tr("CustomTextSize"), format!("{} pt", v as i32)),
                Slider::Axis(a) => (specimen::axis_label(&self.axes[*a].tag), crate::font::labels::num(v as f64)),
            };
            let hot = self.hover == Hover::Slider(i) || self.drag == Some(i);
            widgets::slider(dc, canvas, small, pal, dpi, r, &label, &value, (v - lo) / (hi - lo).max(f32::EPSILON), hot);
        }
        if let Some(r) = g.fold {
            let hot = self.hover == Hover::Fold;
            if hot {
                fill(dc, &r, pal.hover);
            }
            gdi::flush();
            widgets::icon(canvas, if self.folded { icons::SQUARE_CHEVRON_UP } else { icons::SQUARE_CHEVRON_DOWN }, &r, scale(18, dpi), if hot { pal.text } else { pal.dim }, &g.toolbar);
        }
    }

    /// The tab as text: for Copy.
    pub fn to_text(&self, st: &SpecimenSettings) -> String {
        let mut out = format!("{}\n{}\n", self.title, self.sub);
        let rows = |name: &str, rows: &[usize], lines: &[String]| {
            let mut s = format!("\n{name}\n");
            for &r in rows {
                s += lines.get(r).map_or("", |l| l.as_str());
                s.push('\n');
            }
            s
        };
        out += &rows(&tr("SecCharMap"), &st.charmap, &self.charmap);
        out += &rows(&tr("SecPangrams"), &st.pangrams, &self.pangrams);
        if let Some(t) = self.custom_text(st) {
            out += &format!("\n{}\n{}\n", tr("SecCustom"), t);
        }
        out
    }
}

/// The .notdef glyph (glyph 0) of the font has ink.
pub fn notdef_drawn(g: &mut Glyphs) -> bool {
    let px = if g.is_bitmap() { 0 } else { 64 };
    g.render(0, px).is_some_and(|b| b.alpha.iter().any(|&a| a > 0))
}

/// Step of an axis slider: 1 for wide ranges (wght 100–900), else 0.1.
fn axis_step(a: &Axis) -> f32 {
    if a.max - a.min >= 50.0 { 1.0 } else { 0.1 }
}

/// A text size changed by `by` points, within the limits.
pub fn sized(v: i32, by: i32) -> i32 {
    (v + by).clamp(SPECIMEN_SIZE_MIN, SPECIMEN_SIZE_MAX)
}

/// Text of a menu item: the line, cut to a readable length.
pub fn menu_text(n: usize, line: &str) -> String {
    let mut t: String = line.chars().take(60).collect();
    if line.chars().count() > 60 {
        t.push('\u{2026}');
    }
    format!("{}\t{}", n + 1, t.replace('&', "&&"))
}

/// Small capitals drawn with a smaller font: (text, small) runs. SmallCaps:
/// lower-case letters small; AllSmallCaps: every letter.
fn caps_runs(s: &str, all: bool) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for c in s.chars() {
        let small = c.is_lowercase() || (all && c.is_uppercase());
        let t: String = if small { c.to_uppercase().collect() } else { c.to_string() };
        match out.last_mut() {
            Some((run, sm)) if *sm == small => run.push_str(&t),
            _ => out.push((t, small)),
        }
    }
    out
}