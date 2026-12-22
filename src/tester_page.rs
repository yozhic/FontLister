//! The Tester tab: a long text of several paragraphs set in the font, with
//! every feature of the font at hand. The text: a heading of
//! config\tester.cfg next to the plugin ([Tester] Text). On the right the
//! OpenType Features panel: a switch for every GSUB/GPOS feature. At the
//! bottom the tool bar in two rows: the text button and the alignment on
//! the left; the sliders Size, Leading, Tracking, First Line Indent, Space
//! After and, for a variable font, Optical size and Weight in the middle;
//! the panel and the reset buttons on the right. Text is shaped by harfrust
//! (OpenType fonts) and drawn by FreeType. Draws only through `gdi`,
//! `widgets` and `Canvas`.

use std::collections::HashMap;
use std::rc::Rc;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::config::{TESTER_INDENT, TESTER_LEADING, TESTER_SIZE, TESTER_SPACE, TESTER_TRACKING, TesterSettings};
use crate::gdi::{self, Canvas, Palette, draw_text, fill, in_rect, line_height, make_font, rect, scale, text_width, with_font};
use crate::i18n::tr;
use crate::icons;
use crate::render::Glyphs;
use crate::shaping::{FontShaper, Placed};
use crate::specimen::{self, Align, CfgText};
use crate::widgets;

/// A slider of the tool bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Knob {
    Size,
    Leading,
    Tracking,
    Indent,
    Space,
    /// An axis with a slider (opsz, wght): number in `axes`.
    Axis(usize),
}

/// The axes with a slider, in this order.
const AXES: [&str; 2] = ["opsz", "wght"];

/// A control of the tool bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Text,
    Align(usize),
    /// A slider: number in `Geo::sliders`.
    Slider(usize),
    Panel,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    None,
    Tool(Tool),
    /// A switch of the panel (number in `features`).
    Feature(usize),
}

/// What the viewer does after a click.
pub enum Action {
    None,
    Relayout,
    /// Show the menu of the texts under `at`.
    TextMenu { at: RECT },
}

struct Feature {
    tag: String,
    /// What it does ("Standard Ligatures"); the name in the font.
    what: String,
    name: Option<String>,
    on: bool,
}

/// An axis of a variable font: tag, minimum, default, maximum.
struct Axis {
    tag: String,
    min: f32,
    def: f32,
    max: f32,
}

/// A line set on the page: its baseline (page y) and its glyphs: number,
/// pen x (from the left edge of the text), dy (up), advance.
struct SetLine {
    base: i32,
    glyphs: Vec<(u32, f32, f32, f32)>,
}

#[derive(Clone)]
struct Geo {
    /// The scrolling text area; the panel (None: closed); the tool bar.
    page: RECT,
    panel: Option<RECT>,
    toolbar: RECT,
    text_btn: RECT,
    aligns: [RECT; 4],
    sliders: Vec<(Knob, RECT)>,
    panel_btn: RECT,
    reset_btn: RECT,
    /// Left edge of the text and its width.
    left: i32,
    width: i32,
    /// Panel rows, panel coordinates (y from the top of its content): the
    /// heading, the feature switches.
    head: i32,
    feature_rows: Vec<RECT>,
}

struct Fonts {
    ui: HFONT,
    bold: HFONT,
    small: HFONT,
}

pub struct TesterView {
    glyphs: Option<Glyphs>,
    shaper: Option<FontShaper>,
    /// The face shown (entry of the face menu).
    pub face: Option<usize>,
    axes: Vec<Axis>,
    /// Every axis and its value (user units); the values the face opened
    /// with (Alt+click and the reset button go back to them).
    coords: Vec<(String, f32)>,
    start: Vec<(String, f32)>,
    features: Vec<Feature>,
    texts: Vec<CfgText>,
    notdef_ok: bool,
    /// [Specimen] NotDef=font: a missing character is the .notdef glyph of
    /// the font (when it is not empty).
    pub font_notdef: bool,
    /// Words shaped (font units) with the features and axes of now.
    cache: HashMap<String, Rc<Vec<Placed>>>,
    lines: Vec<SetLine>,
    /// Pixels per em of the text drawn.
    px: i32,
    height: i32,
    pub top: i32,
    panel_top: i32,
    panel_height: i32,
    fonts: Option<Fonts>,
    geo: Option<Geo>,
    pub hover: Hover,
    /// The slider being dragged (number in `Geo::sliders`).
    pub drag: Option<usize>,
}

impl Default for TesterView {
    fn default() -> TesterView {
        TesterView {
            glyphs: None,
            shaper: None,
            face: None,
            axes: Vec::new(),
            coords: Vec::new(),
            start: Vec::new(),
            features: Vec::new(),
            texts: Vec::new(),
            notdef_ok: false,
            font_notdef: true,
            cache: HashMap::new(),
            lines: Vec::new(),
            px: 0,
            height: 0,
            top: 0,
            panel_top: 0,
            panel_height: 0,
            fonts: None,
            geo: None,
            hover: Hover::None,
            drag: None,
        }
    }
}

fn pad(dpi: i32) -> i32 {
    scale(28, dpi)
}

fn button(dpi: i32) -> i32 {
    scale(30, dpi)
}

/// Height of a row of the tool bar.
fn row_h(dpi: i32) -> i32 {
    scale(44, dpi)
}

/// Row heights of the panel: the heading, a switch.
fn head_h(dpi: i32) -> i32 {
    scale(36, dpi)
}

fn switch_h(dpi: i32) -> i32 {
    scale(28, dpi)
}

impl TesterView {
    // -- data --

    /// Another font or face: set it again from the start.
    pub fn reset(&mut self) {
        self.glyphs = None;
        self.shaper = None;
        self.face = None;
        self.cache.clear();
        self.top = 0;
        self.panel_top = 0;
    }

    /// The glyphs of face `face`; `inst`: the axis values of a named
    /// instance (else the defaults).
    pub fn set_font(&mut self, mut glyphs: Glyphs, face: usize, inst: Option<&[(String, f32)]>) {
        self.axes = glyphs.axes().into_iter().map(|(tag, min, def, max)| Axis { tag, min, def, max }).collect();
        self.coords = self.axes.iter().map(|a| (a.tag.clone(), inst.and_then(|i| i.iter().find(|(t, _)| *t == a.tag)).map_or(a.def, |(_, v)| *v))).collect();
        self.start = self.coords.clone();
        let sfnt = glyphs.sfnt();
        self.shaper = sfnt.as_ref().and_then(|(d, i)| FontShaper::new(d.to_vec(), *i));
        self.features = sfnt
            .map(|(d, i)| crate::font::sfnt::feature_list(&d, i))
            .unwrap_or_default()
            .into_iter()
            .map(|(tag, what, name)| Feature { on: crate::shaping::on_by_default(&tag), tag, what, name })
            .collect();
        self.notdef_ok = crate::specimen_page::notdef_drawn(&mut glyphs);
        if !self.coords.is_empty() {
            glyphs.set_variations(&self.coords);
        }
        self.glyphs = Some(glyphs);
        self.face = Some(face);
        self.cache.clear();
    }

    pub fn set_texts(&mut self, texts: Vec<CfgText>) {
        if texts != self.texts {
            self.texts = texts;
            self.top = 0;
        }
    }

    /// Headings of tester.cfg, for the menu of the text button.
    pub fn titles(&self) -> Vec<String> {
        self.texts.iter().map(|t| t.title.clone()).collect()
    }

    fn text<'a>(&'a self, st: &TesterSettings) -> Option<&'a CfgText> {
        self.texts.get(st.text).or(self.texts.first())
    }

    /// The text chosen: its number (the first when the number is past the end).
    pub fn current(&self, st: &TesterSettings) -> usize {
        if st.text < self.texts.len() { st.text } else { 0 }
    }

    /// Axes with a slider: numbers in `axes`.
    fn slider_axes(&self) -> Vec<usize> {
        AXES.iter().filter_map(|t| self.axes.iter().position(|a| a.tag == *t)).collect()
    }

    // -- scrolling --

    pub fn page_rect(&self) -> Option<RECT> {
        self.geo.as_ref().map(|g| g.page)
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    // -- layout --

    pub fn make_fonts(&mut self, ui_face: &str, ui_h: i32) {
        self.delete_fonts();
        self.fonts = Some(Fonts {
            ui: make_font(ui_face, ui_h, 400, false),
            bold: make_font(ui_face, ui_h, 600, false),
            small: make_font(ui_face, -(ui_h.abs() * 9 / 10).max(1), 400, false),
        });
    }

    pub fn delete_fonts(&mut self) {
        if let Some(f) = self.fonts.take() {
            for h in [f.ui, f.bold, f.small] {
                gdi::delete_font(h);
            }
        }
    }

    /// Places for the window; `sb` = width of the scroll bar.
    #[allow(clippy::too_many_arguments)]
    pub fn layout(&mut self, dc: HDC, client: &RECT, bar_h: i32, dpi: i32, sb: i32, st: &TesterSettings) {
        let Some(f) = &self.fonts else { return };
        let (ui, small) = (f.ui, f.small);
        let p = scale(20, dpi);
        let bs = button(dpi);
        let rh = row_h(dpi);
        // The tool bar: two rows.
        let toolbar = rect(0, client.bottom - 2 * rh - scale(8, dpi), client.right, client.bottom);
        let rows = [toolbar.top + scale(4, dpi), toolbar.top + scale(4, dpi) + rh];
        let button_at = |row: usize, l: i32, r: i32| {
            let mid = rows[row] + rh / 2;
            rect(l, mid - bs / 2, r, mid - bs / 2 + bs)
        };
        // Left: the text button above the alignment.
        let title = self.text(st).map(|t| t.title.clone()).unwrap_or_default();
        let tw = with_font(dc, ui, || text_width(dc, &title)) + scale(12 + 28, dpi);
        let text_btn = button_at(0, p, p + tw.clamp(4 * bs, scale(200, dpi)));
        let aligns = std::array::from_fn(|i| button_at(1, p + i as i32 * bs, p + (i as i32 + 1) * bs));
        // Right: the panel button above the reset button.
        let panel_btn = button_at(0, client.right - p - bs, client.right - p);
        let reset_btn = button_at(1, client.right - p - bs, client.right - p);
        // The sliders share the room between: 2 above, 3 below; with axes
        // Tracking goes up and the axes join the row below.
        let axes = self.slider_axes();
        let mut top_row = vec![Knob::Size, Knob::Leading];
        let mut bottom_row = vec![Knob::Indent, Knob::Space];
        if axes.is_empty() {
            bottom_row.insert(0, Knob::Tracking);
        } else {
            top_row.push(Knob::Tracking);
            bottom_row.extend(axes.iter().map(|&a| Knob::Axis(a)));
        }
        let gap = scale(24, dpi);
        let (from, to) = (text_btn.right.max(aligns[3].right) + gap, panel_btn.left - gap);
        let mut sliders = Vec::new();
        for (row, knobs) in [top_row, bottom_row].into_iter().enumerate() {
            let n = knobs.len() as i32;
            let w = ((to - from - (n - 1) * gap) / n).max(scale(60, dpi));
            for (i, k) in knobs.into_iter().enumerate() {
                let x = from + i as i32 * (w + gap);
                sliders.push((k, rect(x, rows[row] + scale(4, dpi), x + w, rows[row] + rh - scale(4, dpi))));
            }
        }
        // The panel on the right.
        let panel_w = scale(300, dpi).min(client.right * 45 / 100);
        let panel = st.features.then(|| rect(client.right - panel_w, bar_h, client.right, toolbar.top.max(bar_h)));
        let page = rect(0, bar_h, panel.map_or(client.right, |r| r.left), toolbar.top.max(bar_h));
        let view_h = page.bottom - page.top;
        let mut geo = Geo { page, panel, toolbar, text_btn, aligns, sliders, panel_btn, reset_btn, left: 0, width: 0, head: 0, feature_rows: Vec::new() };
        let pp = pad(dpi);
        for bar in [0, sb] {
            geo.left = pp;
            geo.width = (page.right - bar - 2 * pp).max(scale(40, dpi));
            self.build(dpi, &geo, st);
            if self.height <= view_h {
                break;
            }
        }
        // Panel rows.
        if let Some(pr) = panel {
            let (l, r) = (pr.left + scale(16, dpi), pr.right - scale(16, dpi));
            let mut y = head_h(dpi);
            for _ in &self.features {
                geo.feature_rows.push(rect(l, y, r, y + switch_h(dpi)));
                y += switch_h(dpi);
            }
            if self.features.is_empty() {
                y += with_font(dc, small, || line_height(dc));
            }
            self.panel_height = y + scale(12, dpi);
            let view = pr.bottom - pr.top;
            self.panel_top = self.panel_top.clamp(0, (self.panel_height - view).max(0));
        }
        self.geo = Some(geo);
    }

    /// Lines of the text for the width of `g`.
    fn build(&mut self, dpi: i32, g: &Geo, st: &TesterSettings) {
        let text = self.text(st).map(|t| t.text.clone()).unwrap_or_default();
        let font_notdef = self.font_notdef && self.notdef_ok;
        let Some(gl) = &mut self.glyphs else {
            self.lines.clear();
            self.height = 0;
            return;
        };
        let m = gl.metrics;
        let bitmap = gl.is_bitmap();
        let px = ((st.look.size as f32 * dpi as f32 / 72.0).round() as i32).max(1);
        // Bitmap fonts: their own size.
        let (px, k) = if bitmap { (m.ascender - m.descender, 1.0) } else { (px, px as f32 / m.upem.max(1) as f32) };
        self.px = px;
        let track = st.look.tracking as f32 / 1000.0 * px as f32;
        let indent = st.look.indent * px as f32;
        let space = (st.look.space * px as f32).round() as i32;
        let line_h = ((px as f32 * st.look.leading as f32 / 100.0).round() as i32).max(1);
        let (asc, desc) = ((m.ascender as f32 * k).round() as i32, (m.descender as f32 * k).round() as i32);
        // Half the extra leading above the ascender, as CSS does.
        let ascent = asc + (line_h - (asc - desc)) / 2;
        let missing_w = px as f32 * 0.6;
        let width = g.width as f32;
        let coords = self.coords.clone();
        let feats = crate::shaping::feature_values(&self.features.iter().map(|f| (f.tag.clone(), f.on)).collect::<Vec<_>>());
        let cache = &mut self.cache;
        let lines = match &self.shaper {
            Some(sh) => {
                let ku = px as f32 / sh.units_per_em().max(1) as f32;
                specimen::layout(&text, width, indent, &mut |word| {
                    let placed = cache.entry(word.to_string()).or_insert_with(|| Rc::new(sh.shape_text(word, &coords, &feats))).clone();
                    placed
                        .iter()
                        .map(|p| {
                            let adv = p.advance as f32 * ku;
                            let adv = if p.id == 0 && !font_notdef { adv.max(missing_w) } else { adv };
                            let adv = if adv != 0.0 { adv + track } else { adv };
                            specimen::Glyph::new(p.id, p.cluster as usize, adv, p.dx as f32 * ku, p.dy as f32 * ku)
                        })
                        .collect()
                })
            }
            // Type 1, FON …: a glyph per character, FreeType widths.
            None => specimen::layout(&text, width, indent, &mut |word| {
                word.char_indices()
                    .map(|(i, c)| {
                        let id = gl.gid(c as u32).unwrap_or(0);
                        let adv = if id == 0 && !font_notdef { missing_w } else { gl.render(id, if bitmap { 0 } else { px as u32 }).map_or(0, |b| b.advance) as f32 };
                        specimen::Glyph::new(id, i, adv + track, 0.0, 0.0)
                    })
                    .collect()
            }),
        };
        let mut y = scale(20, dpi);
        self.lines = lines
            .iter()
            .map(|l| {
                let xs = specimen::place(l, width, indent, st.look.align);
                let set = SetLine { base: y + ascent, glyphs: l.glyphs.iter().zip(xs).map(|((gl, _), x)| (gl.id, x + gl.dx, gl.dy, gl.advance)).collect() };
                y += line_h;
                if l.last {
                    y += space;
                }
                set
            })
            .collect();
        self.height = y + scale(24, dpi);
    }

    // -- mouse --

    /// Panel rows in window coordinates.
    fn panel_rect(&self, g: &Geo, r: &RECT) -> Option<RECT> {
        let pr = g.panel?;
        let dy = pr.top - self.panel_top;
        Some(rect(r.left, r.top + dy, r.right, r.bottom + dy))
    }

    pub fn hover_at(&self, x: i32, y: i32) -> Hover {
        let Some(g) = &self.geo else { return Hover::None };
        if in_rect(&g.toolbar, x, y) {
            if in_rect(&g.text_btn, x, y) {
                return Hover::Tool(Tool::Text);
            }
            if let Some(i) = g.aligns.iter().position(|r| in_rect(r, x, y)) {
                return Hover::Tool(Tool::Align(i));
            }
            if let Some(i) = g.sliders.iter().position(|(_, r)| in_rect(r, x, y)) {
                return Hover::Tool(Tool::Slider(i));
            }
            if in_rect(&g.panel_btn, x, y) {
                return Hover::Tool(Tool::Panel);
            }
            if in_rect(&g.reset_btn, x, y) {
                return Hover::Tool(Tool::Reset);
            }
            return Hover::None;
        }
        if !g.panel.is_some_and(|r| in_rect(&r, x, y)) {
            return Hover::None;
        }
        for (i, r) in g.feature_rows.iter().enumerate() {
            if self.panel_rect(g, r).is_some_and(|r| in_rect(&r, x, y)) {
                return Hover::Feature(i);
            }
        }
        Hover::None
    }

    pub fn is_button(&self) -> bool {
        !matches!(self.hover, Hover::None)
    }

    fn knob(&self, i: usize) -> Option<Knob> {
        self.geo.as_ref()?.sliders.get(i).map(|s| s.0)
    }

    pub fn tip(&self, st: &TesterSettings) -> Option<(usize, String)> {
        let id = |n: usize| 5 << 28 | n;
        match self.hover {
            Hover::Tool(Tool::Text) => {
                let title = self.text(st).map(|t| t.title.clone()).unwrap_or_default();
                Some((id(1), if title.is_empty() { tr("TesterTextTip") } else { format!("{}\n{title}", tr("TesterTextTip")) }))
            }
            Hover::Tool(Tool::Align(i)) => Some((id(2 + i), tr(["AlignLeft", "AlignCenter", "AlignRight", "AlignJustify"][i.min(3)]))),
            Hover::Tool(Tool::Slider(i)) => {
                let key = match self.knob(i)? {
                    Knob::Size => "TesterSize",
                    Knob::Leading => "TesterLeading",
                    Knob::Tracking => "TesterTracking",
                    Knob::Indent => "TesterIndent",
                    Knob::Space => "TesterSpaceAfter",
                    Knob::Axis(a) if self.axes.get(a)?.tag == "opsz" => "AxisOpszTip",
                    Knob::Axis(_) => "AxisWghtTip",
                };
                Some((id(8 + i), tr(key)))
            }
            Hover::Tool(Tool::Panel) => Some((id(20 + st.features as usize), tr(if st.features { "HideFeatures" } else { "ShowFeatures" }))),
            Hover::Tool(Tool::Reset) => Some((id(22), tr("TesterReset"))),
            Hover::Feature(i) => self.features.get(i).map(|f| {
                let mut t = f.tag.clone();
                for part in [Some(&f.what).filter(|w| !w.is_empty()), f.name.as_ref()].into_iter().flatten() {
                    t = format!("{t} \u{b7} {part}");
                }
                (id(1000 + i), t)
            }),
            Hover::None => None,
        }
    }

    /// A click; `alt`: Alt+click, a slider goes back to its factory value.
    pub fn click(&mut self, st: &mut TesterSettings, dpi: i32, x: i32, y: i32, alt: bool) -> Action {
        match self.hover_at(x, y) {
            Hover::Tool(Tool::Text) => match &self.geo {
                Some(g) => Action::TextMenu { at: g.text_btn },
                None => Action::None,
            },
            Hover::Tool(Tool::Align(i)) => {
                st.look.align = Align::ALL[i.min(3)];
                Action::Relayout
            }
            Hover::Tool(Tool::Slider(i)) if alt => {
                if let Some(k) = self.knob(i) {
                    self.reset_knob(st, k);
                }
                Action::Relayout
            }
            Hover::Tool(Tool::Slider(i)) => {
                self.drag = Some(i);
                self.drag_to(st, dpi, x);
                Action::Relayout
            }
            Hover::Tool(Tool::Panel) => {
                st.features = !st.features;
                Action::Relayout
            }
            Hover::Tool(Tool::Reset) => {
                self.reset_all(st);
                Action::Relayout
            }
            Hover::Feature(i) => {
                if let Some(f) = self.features.get_mut(i) {
                    f.on = !f.on;
                    self.cache.clear();
                }
                Action::Relayout
            }
            Hover::None => Action::None,
        }
    }

    /// A slider at its factory value: [Tester] of the ini file; an axis at
    /// the value the face opened with.
    fn reset_knob(&mut self, st: &mut TesterSettings, k: Knob) {
        let (l, d) = (&mut st.look, st.default);
        match k {
            Knob::Size => l.size = d.size,
            Knob::Leading => l.leading = d.leading,
            Knob::Tracking => l.tracking = d.tracking,
            Knob::Indent => l.indent = d.indent,
            Knob::Space => l.space = d.space,
            Knob::Axis(a) => {
                let v = self.start.iter().find(|(t, _)| *t == self.axes[a].tag).map(|(_, v)| *v);
                if let Some(v) = v {
                    self.set_axis(a, v);
                }
            }
        }
    }

    /// The reset button: the alignment and every slider at their factory
    /// values, the features as HarfBuzz sets them by default.
    fn reset_all(&mut self, st: &mut TesterSettings) {
        st.look = st.default;
        for f in &mut self.features {
            f.on = crate::shaping::on_by_default(&f.tag);
        }
        self.coords = self.start.clone();
        if let Some(g) = &mut self.glyphs {
            if !self.coords.is_empty() {
                g.set_variations(&self.coords);
            }
        }
        self.cache.clear();
    }

    /// Value of a slider: (now, minimum, maximum, step).
    fn knob_range(&self, st: &TesterSettings, k: Knob) -> Option<(f32, f32, f32, f32)> {
        let l = &st.look;
        let int = |v: i32, (lo, hi, _): (i32, i32, i32), step: f32| (v as f32, lo as f32, hi as f32, step);
        let em = |v: f32, (lo, hi, _): (f32, f32, f32)| (v, lo, hi, 0.1);
        Some(match k {
            Knob::Size => int(l.size, TESTER_SIZE, 1.0),
            Knob::Leading => int(l.leading, TESTER_LEADING, 1.0),
            Knob::Tracking => int(l.tracking, TESTER_TRACKING, 1.0),
            Knob::Indent => em(l.indent, TESTER_INDENT),
            Knob::Space => em(l.space, TESTER_SPACE),
            Knob::Axis(a) => {
                let ax = self.axes.get(a)?;
                (self.axis_value(a), ax.min, ax.max, Self::axis_step(ax))
            }
        })
    }

    fn set_knob(&mut self, st: &mut TesterSettings, k: Knob, v: f32) -> bool {
        if let Knob::Axis(a) = k {
            return self.set_axis(a, v);
        }
        let Some((cur, lo, hi, step)) = self.knob_range(st, k) else { return false };
        let v = ((v.clamp(lo, hi) / step).round() * step).clamp(lo, hi);
        let l = &mut st.look;
        match k {
            Knob::Size => l.size = v.round() as i32,
            Knob::Leading => l.leading = v.round() as i32,
            Knob::Tracking => l.tracking = v.round() as i32,
            Knob::Indent => l.indent = (v * 10.0).round() / 10.0,
            Knob::Space => l.space = (v * 10.0).round() / 10.0,
            Knob::Axis(_) => {}
        }
        self.knob_range(st, k).is_some_and(|(now, ..)| now != cur)
    }

    fn axis_step(a: &Axis) -> f32 {
        if a.max - a.min >= 50.0 { 1.0 } else { 0.1 }
    }

    fn axis_value(&self, i: usize) -> f32 {
        let a = &self.axes[i];
        self.coords.iter().find(|(t, _)| *t == a.tag).map_or(a.def, |(_, v)| *v)
    }

    fn set_axis(&mut self, i: usize, v: f32) -> bool {
        let Some(a) = self.axes.get(i) else { return false };
        let step = Self::axis_step(a);
        let v = ((v.clamp(a.min, a.max) / step).round() * step).clamp(a.min, a.max);
        let tag = a.tag.clone();
        let Some(c) = self.coords.iter_mut().find(|(t, _)| *t == tag) else { return false };
        if c.1 == v {
            return false;
        }
        c.1 = v;
        if let Some(g) = &mut self.glyphs {
            g.set_variations(&self.coords);
        }
        self.cache.clear();
        true
    }

    /// Dragging to mouse x. True: a value changed.
    pub fn drag_to(&mut self, st: &mut TesterSettings, dpi: i32, x: i32) -> bool {
        let Some(i) = self.drag else { return false };
        let Some((k, r)) = self.geo.as_ref().and_then(|g| g.sliders.get(i)).copied() else { return false };
        let Some((_, lo, hi, _)) = self.knob_range(st, k) else { return false };
        self.set_knob(st, k, lo + widgets::icon_slider_t(&r, dpi, x) * (hi - lo))
    }

    /// The wheel at (x, y): Some(true) a value changed (lay out again),
    /// Some(false) the panel scrolled (draw again), None: scroll the page.
    pub fn wheel(&mut self, st: &mut TesterSettings, x: i32, y: i32, notches: i32, dpi: i32) -> Option<bool> {
        let g = self.geo.clone()?;
        if let Some((k, _)) = g.sliders.iter().find(|(_, r)| in_rect(r, x, y)) {
            let (v, _, _, step) = self.knob_range(st, *k)?;
            return Some(self.set_knob(st, *k, v + notches as f32 * step));
        }
        let pr = g.panel.filter(|r| in_rect(r, x, y))?;
        let view = pr.bottom - pr.top;
        self.panel_top = (self.panel_top - notches * scale(60, dpi)).clamp(0, (self.panel_height - view).max(0));
        Some(false)
    }

    // -- drawing --

    pub fn paint(&mut self, dc: HDC, canvas: Canvas, pal: &Palette, dpi: i32, st: &TesterSettings) {
        let (Some(g), Some(f)) = (self.geo.clone(), &self.fonts) else { return };
        let (ui, bold, small) = (f.ui, f.bold, f.small);
        // The text.
        let off = g.page.top - self.top;
        let font_notdef = self.font_notdef && self.notdef_ok;
        if self.texts.is_empty() {
            with_font(dc, ui, || {
                gdi::text_color(dc, pal.dim);
                let p = pad(dpi);
                draw_text(dc, &tr("NoTexts"), &rect(g.page.left + p, g.page.top + p, g.page.right - p, g.page.bottom), gdi::WRAP);
            });
        }
        gdi::flush();
        let mut boxes: Vec<RECT> = Vec::new();
        if let Some(gl) = &mut self.glyphs {
            gl.set_foreground(pal.text);
            let bitmap = gl.is_bitmap();
            let m = gl.metrics;
            let k = if bitmap { 1.0 } else { self.px as f32 / m.upem.max(1) as f32 };
            let left = g.page.left + g.left;
            for line in &self.lines {
                let base = off + line.base;
                if base + self.px < g.page.top || base - self.px * 2 > g.page.bottom {
                    continue;
                }
                for &(id, x, dy, adv) in &line.glyphs {
                    let pen = left as f32 + x;
                    if id == 0 && !font_notdef {
                        let cap = m.cap_height.map_or(self.px as f32 * 0.7, |c| c as f32 * k);
                        let l = (pen + adv * 0.15).round() as i32;
                        boxes.push(rect(l, base - cap.round() as i32, l + (adv * 0.7).round() as i32, base));
                        continue;
                    }
                    let Some(bm) = gl.render(id, if bitmap { 0 } else { self.px as u32 }) else { continue };
                    canvas.glyph(&bm, pen.round() as i32, base - dy.round() as i32, pal.text, 1, &g.page);
                }
            }
        }
        gdi::clip(dc, &g.page);
        for r in boxes {
            gdi::frame(dc, &r, pal.dim);
        }
        gdi::unclip(dc);
        // The panel.
        if let Some(pr) = g.panel {
            fill(dc, &pr, pal.bar);
            fill(dc, &rect(pr.left, pr.top, pr.left + 1, pr.bottom), pal.line);
            gdi::clip(dc, &pr);
            let dy = pr.top - self.panel_top;
            let l = pr.left + scale(16, dpi);
            with_font(dc, bold, || {
                gdi::text_color(dc, pal.text);
                draw_text(dc, &tr("FeaturesTitle"), &rect(l, g.head + dy, pr.right - scale(16, dpi), g.head + dy + head_h(dpi)), gdi::LINE);
            });
            if self.features.is_empty() {
                let y = g.head + head_h(dpi) + dy;
                with_font(dc, small, || {
                    gdi::text_color(dc, pal.dim);
                    draw_text(dc, &tr("NoFeatures"), &rect(l, y, pr.right - scale(16, dpi), y + scale(40, dpi)), gdi::WRAP);
                });
            }
            let tag_w = with_font(dc, ui, || text_width(dc, "wwww")) + scale(10, dpi);
            for (i, r) in g.feature_rows.iter().enumerate() {
                let r = rect(r.left, r.top + dy, r.right, r.bottom + dy);
                if r.bottom < pr.top || r.top > pr.bottom {
                    continue;
                }
                let ft = &self.features[i];
                let hot = self.hover == Hover::Feature(i);
                widgets::switch(dc, canvas, ui, pal, dpi, &r, ft.on, true, "", hot);
                let x = r.left + scale(38, dpi);
                with_font(dc, ui, || {
                    gdi::text_color(dc, pal.text);
                    draw_text(dc, &ft.tag, &rect(x, r.top, x + tag_w, r.bottom), gdi::LINE);
                });
                with_font(dc, small, || {
                    gdi::text_color(dc, pal.dim);
                    // The name in the font (a stylistic set …), else what it does.
                    draw_text(dc, ft.name.as_ref().unwrap_or(&ft.what), &rect(x + tag_w, r.top, r.right, r.bottom), gdi::LINE);
                });
            }
            gdi::unclip(dc);
            // A thin scroll mark when the panel is taller than the window.
            let view = pr.bottom - pr.top;
            if self.panel_height > view && view > 0 {
                let h = (view * view / self.panel_height).max(scale(24, dpi));
                let t = pr.top + (view - h) * self.panel_top / (self.panel_height - view).max(1);
                gdi::flush();
                let x = pr.right - scale(5, dpi);
                canvas.round_rect(x as f32, t as f32 + 2.0, (x + scale(3, dpi)) as f32, (t + h) as f32 - 2.0, scale(3, dpi) as f32 / 2.0, pal.line, &pr);
            }
        }
        // The tool bar.
        let tb = g.toolbar;
        fill(dc, &tb, pal.bar);
        fill(dc, &rect(0, tb.top, tb.right, tb.top + 1), pal.line);
        let mut icons_to_draw: Vec<(icons::Icon, RECT, u32)> = Vec::new();
        // The text button: the heading and a chevron, as the face box.
        let r = g.text_btn;
        let hot = self.hover == Hover::Tool(Tool::Text);
        fill(dc, &r, if hot { pal.hover } else { pal.back });
        gdi::frame(dc, &r, pal.line);
        let chev = scale(24, dpi);
        with_font(dc, ui, || {
            gdi::text_color(dc, pal.text);
            let title = self.text(st).map(|t| t.title.clone()).unwrap_or_default();
            draw_text(dc, &title, &rect(r.left + scale(8, dpi), r.top, r.right - chev, r.bottom), gdi::LINE);
        });
        icons_to_draw.push((icons::CHEVRON_DOWN, rect(r.right - chev, r.top, r.right, r.bottom), pal.dim));
        // Alignment.
        let shapes = [icons::ALIGN_LEFT, icons::ALIGN_CENTER, icons::ALIGN_RIGHT, icons::ALIGN_JUSTIFY];
        for (i, r) in g.aligns.iter().enumerate() {
            let on = st.look.align == Align::ALL[i];
            let hot = self.hover == Hover::Tool(Tool::Align(i));
            if on || hot {
                fill(dc, r, pal.hover);
            }
            if on {
                gdi::frame(dc, r, pal.line);
            }
            icons_to_draw.push((shapes[i], *r, if on { pal.accent } else if hot { pal.text } else { pal.dim }));
        }
        // The panel and the reset buttons.
        let hot = self.hover == Hover::Tool(Tool::Panel);
        if hot {
            fill(dc, &g.panel_btn, pal.hover);
        }
        icons_to_draw.push((if st.features { icons::PANEL_RIGHT_CLOSE } else { icons::PANEL_RIGHT_OPEN }, g.panel_btn, if hot || st.features { pal.text } else { pal.dim }));
        let hot = self.hover == Hover::Tool(Tool::Reset);
        if hot {
            fill(dc, &g.reset_btn, pal.hover);
        }
        icons_to_draw.push((icons::RESTART, g.reset_btn, if hot { pal.text } else { pal.dim }));
        gdi::flush();
        for (shape, r, c) in icons_to_draw {
            widgets::icon(canvas, shape, &r, scale(18, dpi), c, &tb);
        }
        for (i, (k, r)) in g.sliders.iter().enumerate() {
            let Some((v, lo, hi, _)) = self.knob_range(st, *k) else { continue };
            let (shape, value) = match k {
                Knob::Size => (icons::SIZE, format!("{} pt", v as i32)),
                Knob::Leading => (icons::LINE_HEIGHT, format!("{} %", v as i32)),
                Knob::Tracking if v > 0.0 => (icons::LETTER_SPACING, format!("+{}", v as i32)),
                Knob::Tracking => (icons::LETTER_SPACING, format!("{}", v as i32).replace('-', "\u{2212}")),
                Knob::Indent => (icons::INDENT, format!("{} em", crate::config::ems_text(v))),
                Knob::Space => (icons::SPACE_AFTER, format!("{} em", crate::config::ems_text(v))),
                Knob::Axis(a) => (if self.axes[*a].tag == "opsz" { icons::OPTICAL_SIZE } else { icons::WEIGHT }, crate::font::labels::num(v as f64)),
            };
            let hot = self.hover == Hover::Tool(Tool::Slider(i)) || self.drag == Some(i);
            widgets::icon_slider(dc, canvas, small, pal, dpi, r, shape, &value, (v - lo) / (hi - lo).max(f32::EPSILON), hot);
        }
    }

    /// The tab as text: for Copy.
    pub fn to_text(&self, st: &TesterSettings) -> String {
        self.text(st).map(|t| format!("{}\n\n{}\n", t.title, t.text)).unwrap_or_default()
    }
}

/// A text size changed by `by` points, within the limits.
pub fn sized(v: i32, by: i32) -> i32 {
    (v + by).clamp(TESTER_SIZE.0, TESTER_SIZE.1)
}
