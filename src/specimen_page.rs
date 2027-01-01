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
    /// The button of the tool bar that opens the Variable Axes panel; the
    /// reset button of that panel.
    AxesButton,
    AxesReset,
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
pub const SLIDER_MIN: i32 = 150;
pub const SLIDER_MAX: i32 = 600;
pub const ROW_H: i32 = 44;
/// The tool bar with its line at the top (as in Glyphs).
pub const TOOLBAR_H: i32 = 48;

/// The Variable Axes panel over the tool bar: its place, the title row,
/// the reset button, the sliders (number in `axes`, place).
#[derive(Clone)]
struct AxesGeo {
    panel: RECT,
    title: RECT,
    reset: RECT,
    sliders: Vec<(usize, RECT)>,
}

/// The panel slides up when it opens and down when it closes; closing, it
/// is drawn where it was.
struct Slide {
    opening: bool,
    start: std::time::Instant,
    closing: Option<AxesGeo>,
}

const SLIDE_OPEN_MS: f32 = 180.0;
const SLIDE_CLOSE_MS: f32 = 140.0;

struct Fonts {
    bold: HFONT,
    h1: HFONT,
    sh: HFONT,
    h2: HFONT,
    /// H2 at 80 %: synthesized small capitals.
    h2_small: HFONT,
    small: HFONT,
}

enum Kind {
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
    /// The fixed header (H1, SH; a line under it) and the tops of H1 and SH in it.
    header: RECT,
    title_y: i32,
    sub_y: i32,
    /// The scrolling area.
    page: RECT,
    toolbar: RECT,
    sliders: Vec<(Slider, RECT)>,
    /// The button of the Variable Axes panel (a variable font) and the
    /// panel when open.
    axes_button: Option<RECT>,
    axes: Option<AxesGeo>,
    /// Left edge of the text, right edge of the row text, left edge of the buttons.
    left: i32,
    text_right: i32,
    buttons: i32,
    /// Right edge of the content: 20 px from the scroll bar (or the window).
    right: i32,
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
    /// Room under the page for the Custom Text editor and its Apply button.
    pub extra: i32,
    /// The Custom Text editor is open: no menu button on its row.
    pub editing: bool,
    geo: Option<Geo>,
    pub hover: Hover,
    /// The slider being dragged.
    pub drag: Option<usize>,
    /// The names of the axis sliders that do not fit (set when drawn).
    axis_cut: Vec<bool>,
    /// Animate the Variable Axes panel (the Windows setting).
    pub animate: bool,
    slide: Option<Slide>,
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
            extra: 0,
            editing: false,
            geo: None,
            hover: Hover::None,
            drag: None,
            axis_cut: Vec::new(),
            animate: false,
            slide: None,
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

    /// The face is variable (it has axes).
    pub fn has_axes(&self) -> bool {
        !self.axes.is_empty()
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

    /// The text of Custom Text: the one edited in place, else the chosen one
    /// of custom.cfg (the first when the number is past the end); None when
    /// the section is off or empty.
    pub fn custom_text<'a>(&'a self, st: &'a SpecimenSettings) -> Option<&'a str> {
        if st.custom_size == 0 {
            return None;
        }
        if let Some(own) = &st.custom_own {
            return Some(own.as_str());
        }
        let t = self.custom.get(st.custom).or(self.custom.first())?;
        (!t.text.trim().is_empty()).then_some(t.text.as_str())
    }

    /// The Custom Text sample on the page (window coordinates): double click
    /// edits it in place.
    pub fn custom_area(&self) -> Option<RECT> {
        let g = self.geo.as_ref()?;
        let b = self.blocks.iter().find(|b| matches!(b.kind, Kind::Row { section: Section::Custom, .. }))?;
        let top = g.page.top - self.top + b.y;
        let right = if self.custom_menu() { g.text_right } else { g.page.right - g.left };
        Some(rect(g.left, top, right, top + b.h))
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
            // The text edited in place: no heading chosen.
            Section::Custom if st.custom_own.is_some() => None,
            Section::Custom => Some(st.custom.min(self.custom.len().saturating_sub(1))),
        }
    }

    /// The menu chose line `line` for a row (Custom Text: heading `line`).
    pub fn set_row(&mut self, st: &mut SpecimenSettings, section: Section, row: usize, line: usize) {
        if section == Section::Custom {
            st.custom = line;
            st.custom_own = None;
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
        let d = SpecimenSettings::default();
        let font = |h: &HeadingStyle, df: &HeadingStyle, k: f32| crate::fontlist::heading_font(&h.face, h.weight, -((h.size * k * dpi as f32 / 72.0).round() as i32).max(1), (&df.face, df.weight));
        self.fonts = Some(Fonts {
            bold: make_font(ui_face, ui_h, 600, false),
            h1: font(&st.h1, &d.h1, 1.0),
            sh: font(&st.sh, &d.sh, 1.0),
            h2: font(&st.h2, &d.h2, 1.0),
            h2_small: font(&st.h2, &d.h2, 0.8),
            small: make_font(ui_face, -(ui_h.abs() * 9 / 10).max(1), 400, false),
        });
    }

    pub fn delete_fonts(&mut self) {
        if let Some(f) = self.fonts.take() {
            for h in [f.bold, f.h1, f.sh, f.h2, f.h2_small, f.small] {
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
        // The tool bar: the two sizes; for a variable font the button of
        // the Variable Axes panel at the right.
        let gap = scale(28, dpi);
        let (min, max, bs, rh) = (scale(SLIDER_MIN, dpi), scale(SLIDER_MAX, dpi), button_size(dpi), scale(ROW_H, dpi));
        // 48 px with its line at the top, as in Glyphs; the sliders in the
        // middle (rows of 44 px, as those of the axes panel).
        let th = scale(TOOLBAR_H, dpi);
        let toolbar = rect(0, client.bottom - th, client.right, client.bottom);
        let has_axes = !self.axes.is_empty();
        let right = client.right - p - if has_axes { bs + gap } else { 0 };
        let w = ((right - p - gap) / 2).clamp(min, max);
        let top = toolbar.top + (th - rh) / 2;
        let mut sliders: Vec<(Slider, RECT)> =
            [Slider::Size, Slider::Custom].into_iter().enumerate().map(|(i, k)| (k, rect(p + i as i32 * (w + gap), top + scale(4, dpi), p + i as i32 * (w + gap) + w, top + rh - scale(4, dpi)))).collect();
        let mid = top + rh / 2;
        let axes_button = has_axes.then(|| rect(client.right - p - bs, mid - bs / 2, client.right - p, mid - bs / 2 + bs));
        // The panel: under 1260 px at most two columns of sliders 150 px and
        // wider; from 1260 px as many columns as fit at 400 px; at most
        // 600 px each. Row by row: an odd last slider in the left column.
        let axes = (has_axes && st.axes_open).then(|| {
            let n = self.axes.len() as i32;
            let width = client.right - 2 * p;
            let (cols, min) = if client.right < scale(1260, dpi) {
                (if width >= 2 * min + gap { 2 } else { 1 }, min)
            } else {
                let m = scale(400, dpi);
                (((width + gap) / (m + gap)).max(1), m)
            };
            let cols = cols.min(n).max(1);
            // A single slider: as wide as one of two.
            let share = if n == 1 { 2.min(cols.max(2)) } else { cols };
            let w = ((width - (share - 1) * gap) / share).clamp(min.min(width), max);
            let rows = (n + cols - 1) / cols;
            let title_h = scale(28, dpi);
            let h = title_h + rows * rh + scale(8, dpi);
            let panel = rect(0, toolbar.top - h, client.right, toolbar.top);
            // The title 3 px lower than the middle of its row: its baseline
            // 20 px under the line of the panel; the reset button with it.
            let low = scale(3, dpi);
            let title = rect(p, panel.top + low, client.right - p - bs, panel.top + title_h + low);
            let tm = panel.top + title_h / 2 + low;
            let reset = rect(client.right - p - bs, tm - bs / 2, client.right - p, tm - bs / 2 + bs);
            let sliders = (0..n)
                .map(|a| {
                    let (r, c) = (a / cols, a % cols);
                    let (x, y) = (p + c * (w + gap), panel.top + title_h + r * rh);
                    (a as usize, rect(x, y + scale(4, dpi), x + w, y + rh - scale(4, dpi)))
                })
                .collect::<Vec<_>>();
            AxesGeo { panel, title, reset, sliders }
        });
        if let Some(ag) = &axes {
            sliders.extend(ag.sliders.iter().map(|&(a, r)| (Slider::Axis(a), r)));
        }
        let page_bottom = axes.as_ref().map_or(toolbar.top, |a| a.panel.top);
        // The fixed header: H1 (its margins), SH and SHMarginBottom, a line.
        let lh = |font: HFONT| with_font(dc, font, || line_height(dc));
        let title_y = bar_h + scale(st.h1.margin.0, dpi);
        let sub_y = title_y + lh(h1) + scale(st.h1.margin.1, dpi);
        let header_bottom = if self.sub.is_empty() { sub_y } else { sub_y + lh(sh) + scale(st.sh_margin_bottom, dpi) };
        let header = rect(0, bar_h, client.right, header_bottom.min(page_bottom - 1).max(bar_h));
        let page = rect(0, header.bottom + 1, client.right, page_bottom.max(header.bottom + 1));
        let view_h = page.bottom - page.top;
        let _ = small;
        for bar in [0, sb] {
            let right = client.right - bar - p;
            let bs = button_size(dpi);
            let buttons = right - 3 * bs;
            let geo = Geo { header, title_y, sub_y, page, toolbar, sliders: Vec::new(), axes_button, axes: axes.clone(), left: p, text_right: buttons - scale(12, dpi), buttons, right };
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
        // H1 and SH are in the fixed header; the sections from its line.
        let mut y = 0;
        let lh = |font: HFONT| with_font(dc, font, || line_height(dc));
        let _ = (h1, sh);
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
        self.height = y + scale(16, dpi) + self.extra;
        self.blocks = blocks;
    }

    /// Text in lines of `width` pixels: (lines, line height, ascent).
    /// `font_notdef`: a missing character is the .notdef glyph of the font
    /// (else a box at least 0.6 em wide).
    fn lay_text(&mut self, text: &str, px: i32, width: f32, font_notdef: bool) -> (Vec<Line>, i32, i32) {
        let Some(g) = &mut self.glyphs else { return (Vec::new(), 0, 0) };
        let m = g.metrics;
        let bitmap = g.is_bitmap();
        // Bitmap fonts (FON, FNT, Mac NFNT): the strike enlarged whole times
        // to come closest to the size.
        let zoom = if bitmap { g.bitmap_zoom(px) } else { 1 };
        let k = if bitmap { zoom as f32 } else { px as f32 / m.upem.max(1) as f32 };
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
                        let advance = if id == 0 && !font_notdef { missing_w } else { if bitmap { g.render_zoom(id, zoom) } else { g.render(id, px as u32) }.map_or(0, |b| b.advance) as f32 };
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
        if *section == Section::Custom && (self.editing || !self.custom_menu()) {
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
        if g.axes_button.is_some_and(|r| in_rect(&r, x, y)) {
            return Hover::AxesButton;
        }
        if g.axes.as_ref().is_some_and(|a| in_rect(&a.reset, x, y)) {
            return Hover::AxesReset;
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
            // The name of an axis, when it is cut.
            Hover::Slider(i) => match self.slider_kind(i)? {
                Slider::Axis(a) => {
                    let ax = self.axes.get(a)?;
                    self.axis_cut.get(a).copied().unwrap_or(false).then(|| (3 << 28 | 0xFF << 20 | i, specimen::axis_title(&ax.tag, ax.name.as_deref())))
                }
                _ => None,
            },
            Hover::AxesButton => {
                let open = self.geo.as_ref().is_some_and(|g| g.axes.is_some());
                Some((3 << 28 | 0xFE << 20 | open as usize, tr(if open { "HideAxes" } else { "ShowAxes" })))
            }
            Hover::AxesReset => Some((3 << 28 | 0xFD << 20, tr("TypetesterReset"))),
            _ => None,
        }
    }

    /// A click; `ctrl`: Ctrl+click, a slider goes back to its factory value.
    pub fn click(&mut self, st: &mut SpecimenSettings, dpi: i32, x: i32, y: i32, ctrl: bool) -> Action {
        match self.hover_at(dpi, x, y) {
            Hover::AxesButton => {
                st.axes_open = !st.axes_open;
                // Closing: drawn where it was, sliding down.
                let closing = if st.axes_open { None } else { self.geo.as_ref().and_then(|g| g.axes.clone()) };
                self.slide = self.animate.then(|| Slide { opening: st.axes_open, start: std::time::Instant::now(), closing });
                self.hover = Hover::None;
                Action::Relayout
            }
            Hover::AxesReset => {
                self.coords = self.start.clone();
                self.apply_coords();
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

    /// The Variable Axes panel slides: the viewer redraws until `tick` is false.
    pub fn animating(&self) -> bool {
        self.slide.is_some()
    }

    pub fn tick(&mut self) -> bool {
        if self.slide_progress().is_none_or(|(_, t)| t >= 1.0) {
            self.slide = None;
        }
        self.slide.is_some()
    }

    fn slide_progress(&self) -> Option<(bool, f32)> {
        let s = self.slide.as_ref()?;
        let ms = s.start.elapsed().as_secs_f32() * 1000.0;
        Some((s.opening, (ms / if s.opening { SLIDE_OPEN_MS } else { SLIDE_CLOSE_MS }).clamp(0.0, 1.0)))
    }

    /// A frame of the animation at `t` (0–1): for drawing it to a picture.
    #[allow(dead_code)]
    pub fn freeze_slide(&mut self, t: f32) {
        if let Some(s) = &mut self.slide {
            let ms = t * if s.opening { SLIDE_OPEN_MS } else { SLIDE_CLOSE_MS };
            s.start = std::time::Instant::now() - std::time::Duration::from_secs_f32(ms / 1000.0);
        }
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
        // The fixed header: H1, SH, the line under it.
        let hd = g.header;
        fill(dc, &rect(0, hd.bottom, client.right, hd.bottom + 1), pal.line);
        gdi::clip(dc, &hd);
        with_font(dc, h1, || {
            gdi::text_color(dc, color(&st.h1));
            draw_text(dc, &self.title, &rect(p, g.title_y, client.right - p, g.title_y + line_height(dc)), gdi::LINE);
        });
        if !self.sub.is_empty() {
            with_font(dc, sh, || {
                gdi::text_color(dc, color(&st.sh));
                draw_text(dc, &self.sub, &rect(p, g.sub_y, client.right - p, g.sub_y + line_height(dc)), gdi::LINE);
            });
        }
        gdi::unclip(dc);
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
                        fill(dc, &rect(p, t + b.h - 1, g.right, t + b.h), pal.line);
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
                let zoom = if bitmap { gl.bitmap_zoom(px) } else { 1 };
                let k = if bitmap { zoom as f32 } else { px as f32 / m.upem.max(1) as f32 };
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
                    let Some(bm) = (if bitmap { gl.render_zoom(glyph.id, zoom) } else { gl.render(glyph.id, px as u32) }) else { continue };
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
        // The Variable Axes panel: open, opening (slides up from under the
        // tool bar) or closing (slides down).
        let ease = |t: f32| 1.0 - (1.0 - t).powi(3);
        let shown = match (&g.axes, self.slide_progress()) {
            (Some(a), Some((true, t))) => Some((a.clone(), ((1.0 - ease(t)) * (a.panel.bottom - a.panel.top) as f32) as i32, true)),
            (Some(a), _) => Some((a.clone(), 0, false)),
            (None, Some((false, t))) => self.slide.as_ref().and_then(|s| s.closing.clone()).map(|a| {
                let h = (a.panel.bottom - a.panel.top) as f32;
                (a, (ease(t) * h) as i32, false)
            }),
            _ => None,
        };
        if let Some((a, dy, opening)) = shown {
            self.paint_axes(dc, canvas, pal, dpi, &a, dy, opening, g.toolbar.top);
        }
        // The tool bar.
        fill(dc, &g.toolbar, pal.bar);
        fill(dc, &rect(0, g.toolbar.top, g.toolbar.right, g.toolbar.top + 1), pal.line);
        for (i, (kind, r)) in g.sliders.iter().enumerate() {
            let Some((v, lo, hi, _)) = self.slider_range(st, i) else { continue };
            let (label, value) = match kind {
                Slider::Size => (tr("SpecimenSize"), format!("{} pt", v as i32)),
                Slider::Custom if st.custom_size == 0 => (tr("CustomTextSize"), tr("SizeOff")),
                Slider::Custom => (tr("CustomTextSize"), format!("{} pt", v as i32)),
                Slider::Axis(_) => continue,
            };
            let hot = self.hover == Hover::Slider(i) || self.drag == Some(i);
            widgets::slider(dc, canvas, small, pal, dpi, r, &label, &value, (v - lo) / (hi - lo).max(f32::EPSILON), hot);
        }
        if let Some(r) = g.axes_button {
            let hot = self.hover == Hover::AxesButton;
            if hot {
                fill(dc, &r, pal.hover);
            }
            gdi::flush();
            let open = g.axes.is_some();
            // Blue: the font is variable.
            widgets::icon(canvas, if open { icons::PANEL_TOP_OPEN } else { icons::PANEL_TOP_CLOSE }, &r, scale(18, dpi), pal.accent, &g.toolbar);
        }
    }

    /// The Variable Axes panel moved down by `dy` (sliding); `opening`: the
    /// room it has not reached yet is the page background.
    #[allow(clippy::too_many_arguments)]
    fn paint_axes(&mut self, dc: HDC, canvas: Canvas, pal: &Palette, dpi: i32, a: &AxesGeo, dy: i32, opening: bool, toolbar_top: i32) {
        let Some(f) = &self.fonts else { return };
        let (bold, small) = (f.bold, f.small);
        let mv = |r: &RECT| rect(r.left, r.top + dy, r.right, r.bottom + dy);
        if opening && dy > 0 {
            fill(dc, &rect(0, a.panel.top, a.panel.right, a.panel.top + dy), pal.back);
        }
        let clip = rect(0, a.panel.top + dy, a.panel.right, toolbar_top);
        gdi::clip(dc, &clip);
        let panel = mv(&a.panel);
        fill(dc, &panel, pal.bar);
        fill(dc, &rect(0, panel.top, panel.right, panel.top + 1), pal.line);
        with_font(dc, bold, || {
            gdi::text_color(dc, pal.text);
            draw_text(dc, &tr("AxesTitle"), &mv(&a.title), gdi::LINE);
        });
        let reset = mv(&a.reset);
        let hot = self.hover == Hover::AxesReset;
        if hot {
            fill(dc, &reset, pal.hover);
        }
        gdi::flush();
        widgets::icon(canvas, icons::RESTART, &reset, scale(18, dpi), if hot { pal.caution } else { pal.dim }, &clip);
        self.axis_cut = vec![false; self.axes.len()];
        let first = self.geo.as_ref().map_or(0, |g| g.sliders.iter().position(|(k, _)| matches!(k, Slider::Axis(_))).unwrap_or(usize::MAX));
        for (n, &(ax, r)) in a.sliders.iter().enumerate() {
            let Some(axis) = self.axes.get(ax) else { continue };
            let v = self.coords.iter().find(|(t, _)| *t == axis.tag).map_or(axis.min, |(_, v)| *v);
            let (label, value) = (specimen::axis_title(&axis.tag, axis.name.as_deref()), crate::font::labels::num(v as f64));
            let r = mv(&r);
            self.axis_cut[ax] = widgets::slider_label_cut(dc, small, dpi, &r, &label, &value);
            let i = first.saturating_add(n);
            let hot = self.hover == Hover::Slider(i) || self.drag == Some(i);
            widgets::slider(dc, canvas, small, pal, dpi, &r, &label, &value, (v - axis.min) / (axis.max - axis.min).max(f32::EPSILON), hot);
        }
        gdi::unclip(dc);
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