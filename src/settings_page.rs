//! The Settings window: a title row with the close button, the sections on
//! the left (General, Themes, Specimen, Coverage, Glyphs, Info,
//! Typetester) and the page of the chosen section on the right, in one
//! column. General: [General]; Themes: [ThemeLight], [ThemeDark]; the other
//! sections: the keys of their INI sections (headings, factory values).
//! Drawing and the mouse; the viewer owns the window, edits the fields,
//! opens the menus and the colour dialog.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::fontstyle::Style;
use crate::config::{HeadingStyle, NotDef, Settings, TablesLayout, Variant, code_points_text, ems_text, hex};
use crate::gdi::{self, Canvas, Palette, draw_text, fill, in_rect, rect, scale, text_width, with_font};
use crate::i18n::{tr, trf};
use crate::icons;
use crate::specimen::Align;
use crate::widgets;

/// Fonts of the window (owned by the viewer).
#[derive(Clone, Copy)]
pub struct PageFonts {
    pub ui: HFONT,
    pub bold: HFONT,
    pub code: HFONT,
    /// The title of the window (as the titles of the panels).
    pub title: HFONT,
    /// The headings of a page (Headword 1 …): Semibold of the interface
    /// font, Bold if it has none.
    pub head: HFONT,
}

/// The sections: translation keys of their names.
pub const SECTIONS: [&str; 7] = ["GeneralTitle", "ThemeTitle", "SpecimenTitle", "CoverageTitle", "GlyphsTitle", "InfoTitle", "TypetesterTitle"];
pub const SEC_GENERAL: usize = 0;
pub const SEC_THEMES: usize = 1;
pub const SEC_SPECIMEN: usize = 2;
pub const SEC_COVERAGE: usize = 3;
pub const SEC_GLYPHS: usize = 4;
pub const SEC_INFO: usize = 5;
// 6: Typetester, the last section (the `_` arm of `build`).
pub const SEC_TYPETESTER: usize = 6;

/// The section of a tab of the plugin window: Settings opens with it.
pub fn section_of_tab(tab: usize) -> usize {
    use crate::config::{TAB_COVERAGE, TAB_GLYPHS, TAB_INFO, TAB_SPECIMEN, TAB_TYPETESTER};
    match tab {
        TAB_SPECIMEN => SEC_SPECIMEN,
        TAB_COVERAGE => SEC_COVERAGE,
        TAB_GLYPHS => SEC_GLYPHS,
        TAB_INFO => SEC_INFO,
        TAB_TYPETESTER => SEC_TYPETESTER,
        _ => SEC_GENERAL,
    }
}

/// A heading style of the settings: of [Specimen] (0 H1, 1 SH, 2 H2), H1
/// of [Coverage], of [Glyphs] (0 H1, 1 H2, 2 the label of all glyphs), of
/// [Info] (H1, H2, H3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadId {
    Spec(usize),
    Cov,
    Glyph(usize),
    Info(usize),
}

/// A drop-down box: a click opens its menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    UiTheme,
    Language,
    UiFont,
    /// The font, the weight, the variant of a heading.
    Face(HeadId),
    Weight(HeadId),
    Variant(HeadId),
    NotDef,
    TablesLayout,
    PictureSize,
    /// The factory alignment of Typetester.
    Align,
}

/// A number with − and + buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spin {
    UiSize,
    /// The size, the top and the bottom margin of a heading.
    Size(HeadId),
    Top(HeadId),
    Bottom(HeadId),
    SpecimenSize,
    CustomSize,
    /// [Coverage] BlockColumnWidth, SubblockColumnWidth (%).
    BlockWidth,
    SubWidth,
    /// [Glyphs] OutlineZoom (%).
    Zoom,
    /// [Info] FoldLines.
    FoldLines,
    /// The factory values of Typetester.
    TtSize,
    TtTracking,
    TtLeading,
    TtIndent,
    TtSpace,
}

/// A colour: of the theme (row of THEME_COLORS, theme 0 light 1 dark), of
/// a heading (heading, theme), of the band behind H2 (theme), of a
/// Coverage bar (BAR_COLOR_KEYS), of the outline of the glyph panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Theme(usize, usize),
    Head(HeadId, usize),
    Back(usize),
    Bar(usize),
    Fill(usize),
}

/// A switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    DebugLog,
    /// A band behind H2 ([Specimen] H2LightBackColor, H2DarkBackColor).
    H2Back,
    /// A line under H2 ([Specimen] H2Border).
    H2Border,
    /// [Glyphs] ShowReserved, ShowControls.
    Reserved,
    Controls,
    /// The label of all glyphs ([Glyphs] LabelText 0: off).
    Label,
}

/// A text field edited in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The code #RRGGBB of a colour.
    Code(Color),
    /// The locale of Number Format.
    Locale,
    /// The number of a spin box.
    Spin(Spin),
    /// [Glyphs] AlwaysShowControls.
    Controls,
    /// [Glyphs] LabelText.
    LabelText,
    /// [Glyphs] HandCursor (0), HandGrabbingCursor (1).
    Cursor(usize),
}

/// What is under the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hover {
    #[default]
    None,
    Close,
    Section(usize),
    Drop(Drop),
    Minus(Spin),
    Plus(Spin),
    Field(Field),
    Swatch(Color),
    /// Number Format: System (true) or the locale (false).
    Radio(bool),
    Toggle(Toggle),
}

/// What a click asks the viewer for.
#[derive(Clone, Copy)]
pub enum Action {
    None,
    Close,
    Section(usize),
    /// The menu of a drop-down box under it (window coordinates).
    Menu(Drop, RECT),
    Edit(Field),
    /// The colour dialog.
    Pick(Color),
    /// − (−1) or + (+1).
    Step(Spin, i32),
    /// Number Format: System (true) or the locale (false).
    System(bool),
    Toggle(Toggle),
}

/// The values of General as the page shows them.
#[derive(Clone, Debug, Default)]
pub struct General {
    pub ui_theme: usize,
    /// The language as the menu names it.
    pub language: String,
    /// The language is the built-in English (its name in the secondary
    /// colour).
    pub language_builtin: bool,
    /// Number Format: System; else `locale`.
    pub system: bool,
    /// The locale typed in the field (kept while System is chosen).
    pub locale: String,
    /// Empty: the Windows font, named in `font_default`.
    pub font: String,
    pub font_default: String,
    /// 0: the Windows size, `size_default`.
    pub font_size: i32,
    pub size_default: i32,
    pub debug_log: bool,
}

pub const UI_THEMES: [&str; 3] = ["GenThemeTc", "GenThemeLight", "GenThemeDark"];

/// Translation keys of the colour names, in the order of THEME_COLORS.
pub const NAMES: [&str; 13] =
    ["ColorBack", "ColorText", "ColorDim", "ColorLine", "ColorBar", "ColorHead", "ColorBoxed", "ColorAccent", "ColorHover", "ColorFound", "ColorWarn", "ColorOk", "ColorCaution"];

/// The row of THEME_COLORS a new band behind H2 starts with: Headers, plaques.
pub const BACK_ROW: usize = 5;

/// Where the diagnostic log is written (log.rs).
const LOG_PATH: &str = "%TEMP%\\FontLister.log";

pub const VARIANTS: [Variant; 3] = [Variant::Normal, Variant::SmallCaps, Variant::AllSmallCaps];
pub const NOTDEFS: [NotDef; 2] = [NotDef::Font, NotDef::Box];

pub fn head(s: &Settings, h: HeadId) -> &HeadingStyle {
    match h {
        HeadId::Spec(0) => &s.specimen.h1,
        HeadId::Spec(1) => &s.specimen.sh,
        HeadId::Spec(_) => &s.specimen.h2,
        HeadId::Cov => &s.coverage_h1,
        HeadId::Glyph(i) => &s.glyph_headings[i.min(2)],
        HeadId::Info(i) => &s.headings[i.min(2)],
    }
}

pub fn head_mut(s: &mut Settings, h: HeadId) -> &mut HeadingStyle {
    match h {
        HeadId::Spec(0) => &mut s.specimen.h1,
        HeadId::Spec(1) => &mut s.specimen.sh,
        HeadId::Spec(_) => &mut s.specimen.h2,
        HeadId::Cov => &mut s.coverage_h1,
        HeadId::Glyph(i) => &mut s.glyph_headings[i.min(2)],
        HeadId::Info(i) => &mut s.headings[i.min(2)],
    }
}

/// The bottom margin of a heading (SH of [Specimen]: SHMarginBottom).
pub fn bottom(s: &Settings, h: HeadId) -> i32 {
    if h == HeadId::Spec(1) { s.specimen.sh_margin_bottom } else { head(s, h).margin.1 }
}

pub fn bottom_mut(s: &mut Settings, h: HeadId) -> &mut i32 {
    if h == HeadId::Spec(1) { &mut s.specimen.sh_margin_bottom } else { &mut head_mut(s, h).margin.1 }
}

/// The name of a style (Font Style), as the font dialogs of Windows.
pub fn style_label(s: Style) -> String {
    tr(s.key())
}

/// The heading as the defaults have it.
pub fn default_head(h: HeadId) -> HeadingStyle {
    head(&Settings::default(), h).clone()
}

/// Font and Font Style of a heading as the boxes show them: the family,
/// the style, whether they are the defaults shown for a font Windows has
/// not (in the secondary colour).
pub fn font_shown(s: &Settings, h: HeadId) -> (String, String, bool) {
    let hs = head(s, h);
    if let Some((family, list, i)) = crate::fontlist::resolve(&hs.face, hs.weight) {
        return (family, style_label(list[i].style), false);
    }
    let d = default_head(h);
    match crate::fontlist::resolve(&d.face, d.weight) {
        Some((family, list, i)) => (family, style_label(list[i].style), true),
        None => (d.face.clone(), style_label(Style::of_weight(d.weight)), true),
    }
}

pub fn variant_label(v: Variant) -> String {
    tr(match v {
        Variant::Normal => "VariantNormal",
        Variant::SmallCaps => "VariantSmallCaps",
        Variant::AllSmallCaps => "VariantAllSmallCaps",
    })
}

pub fn notdef_label(n: NotDef) -> String {
    tr(match n {
        NotDef::Font => "NotDefFont",
        NotDef::Box => "NotDefBox",
    })
}

pub fn tables_label(t: TablesLayout) -> String {
    tr(&format!("Tables{}", t.to_text()))
}

pub fn picture_label(px: u32) -> String {
    format!("{px} {}", tr("UnitPx"))
}

pub fn align_label(a: Align) -> String {
    tr(match a {
        Align::Left => "TtAlignLeft",
        Align::Center => "TtAlignCenter",
        Align::Right => "TtAlignRight",
        Align::Justify => "TtAlignJustify",
    })
}

/// Points: 18 or 10.5.
pub fn size_text(v: f32) -> String {
    if v.fract() == 0.0 { format!("{}", v as i32) } else { format!("{v:.1}") }
}

/// A scale as per cent: 50 or 12.5.
pub fn percent_text(v: f32) -> String {
    format!("{:.1}", v * 100.0).trim_end_matches(".0").to_string()
}

/// The text of a spin box.
pub fn spin_text(sp: Spin, g: &General, s: &Settings) -> String {
    let t = &s.typetester.default;
    match sp {
        Spin::UiSize if g.font_size > 0 => g.font_size.to_string(),
        Spin::UiSize => g.size_default.to_string(),
        Spin::Size(h) => size_text(head(s, h).size),
        Spin::Top(h) => head(s, h).margin.0.to_string(),
        Spin::Bottom(h) => bottom(s, h).to_string(),
        Spin::SpecimenSize => s.specimen.size_default.to_string(),
        Spin::CustomSize if s.specimen.custom_default == 0 => tr("SizeOff"),
        Spin::CustomSize => s.specimen.custom_default.to_string(),
        Spin::BlockWidth => s.coverage.block_width.to_string(),
        Spin::SubWidth => s.coverage.sub_width.to_string(),
        Spin::Zoom => percent_text(s.outline_zoom_default),
        Spin::FoldLines => s.fold_lines.to_string(),
        Spin::TtSize => t.size.to_string(),
        Spin::TtTracking => t.tracking.to_string(),
        Spin::TtLeading => t.leading.to_string(),
        Spin::TtIndent => ems_text(t.indent),
        Spin::TtSpace => ems_text(t.space),
    }
}

/// The text of a drop-down box.
pub fn drop_text(d: Drop, g: &General, s: &Settings) -> String {
    match d {
        Drop::UiTheme => tr(UI_THEMES[g.ui_theme.min(2)]),
        Drop::Language => g.language.clone(),
        Drop::UiFont if g.font.is_empty() => g.font_default.clone(),
        Drop::UiFont => g.font.clone(),
        Drop::Face(h) => font_shown(s, h).0,
        Drop::Weight(h) => font_shown(s, h).1,
        Drop::Variant(h) => variant_label(head(s, h).variant),
        Drop::NotDef => notdef_label(s.specimen.notdef),
        Drop::TablesLayout => tables_label(s.tables_layout),
        Drop::PictureSize => picture_label(s.picture_size),
        Drop::Align => align_label(s.typetester.default.align),
    }
}

/// How the text of a field is shown.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shade {
    Text,
    /// The secondary colour: a value not in use, a default shown.
    Dim,
    /// A hint in an empty field: half of the secondary colour.
    Hint,
}

/// The text of a text field as the page shows it.
fn field_shown(field: Field, g: &General, s: &Settings) -> (String, Shade) {
    match field {
        Field::Locale if g.locale.is_empty() => (tr("GenLocaleHint"), Shade::Hint),
        Field::Locale => (g.locale.clone(), if g.system { Shade::Dim } else { Shade::Text }),
        Field::Controls if s.glyph_controls_always.is_empty() => (tr("GlyAlwaysHint"), Shade::Hint),
        Field::Controls => (code_points_text(&s.glyph_controls_always), Shade::Text),
        Field::LabelText => match &s.glyph_label {
            Some(t) if !t.is_empty() => (t.clone(), Shade::Text),
            _ => (trf("AllGlyphs", &["%N"]), Shade::Dim),
        },
        Field::Cursor(i) => (s.hand_cursors[i.min(1)].clone(), Shade::Text),
        Field::Code(c) => (hex(color_of(c, s)), Shade::Text),
        Field::Spin(sp) => (spin_text(sp, g, s), Shade::Text),
    }
}

/// The band behind H2 is on (in either theme).
pub fn h2_back_on(sp: &crate::config::SpecimenSettings) -> bool {
    sp.h2_back.iter().any(Option::is_some)
}

pub fn color_of(c: Color, s: &Settings) -> u32 {
    match c {
        Color::Theme(row, t) => s.theme[t][row],
        Color::Head(h, 0) => head(s, h).light,
        Color::Head(h, _) => head(s, h).dark,
        Color::Back(t) => s.specimen.h2_back[t].unwrap_or(s.theme[t][BACK_ROW]),
        Color::Bar(i) => s.bar_colors[i.min(3)],
        Color::Fill(t) => s.outline_fill[t.min(1)],
    }
}

pub fn toggle_on(t: Toggle, g: &General, s: &Settings) -> bool {
    match t {
        Toggle::DebugLog => g.debug_log,
        Toggle::H2Back => h2_back_on(&s.specimen),
        Toggle::H2Border => s.specimen.h2_border,
        Toggle::Reserved => s.glyph_show_reserved,
        Toggle::Controls => s.glyph_show_controls,
        Toggle::Label => s.glyph_label.is_some(),
    }
}

#[derive(Clone)]
enum Kind {
    /// A heading of the page (Headword 1 …) and a line after it to the
    /// right edge of the page.
    Title(String),
    /// A column title of the colour table.
    Header(String),
    Label(String),
    /// A note in the secondary colour (where the log is).
    Note(String),
    Line,
    Drop(Drop),
    Spin(Spin),
    /// A radio button of Number Format and its label.
    Radio(bool, String),
    /// A text field (not the codes of colours, not the numbers).
    Text(Field),
    Swatch(Color),
    Code(Color),
    Switch(Toggle),
    /// A curly bracket "}" joining two rows.
    Brace,
}

#[derive(Clone)]
struct Item {
    /// Page coordinates: from the top left of the page before scrolling.
    r: RECT,
    kind: Kind,
    /// Seen only between these page heights (the rows of the label of all
    /// glyphs while they fold and unfold).
    band: Option<(i32, i32)>,
}

/// Sizes at 96 dpi.
const TITLE_H: i32 = 42;
const NAV_ROW: i32 = 32;
/// From the base line of a setting to that of the next one.
const ROW: i32 = 33;
/// From the base line of the last setting of a group to that of the next
/// heading.
const GAP: i32 = 37;
/// The middle of the first row of a page; of a heading at its top.
const FIRST_ROW: i32 = 32;
const FIRST_TITLE: i32 = 25;
/// The rows of the colour table.
const THEME_ROW: i32 = 27;
const CONTROL_H: i32 = 24;

fn pad(dpi: i32) -> i32 {
    scale(20, dpi)
}

/// The − and + buttons and the number of a spin box.
fn spin_parts(r: &RECT, dpi: i32) -> (RECT, RECT, RECT) {
    let b = scale(CONTROL_H, dpi);
    (rect(r.left, r.top, r.left + b, r.bottom), rect(r.left + b, r.top, r.right - b, r.bottom), rect(r.right - b, r.top, r.right, r.bottom))
}

fn nav_width(dc: HDC, dpi: i32, f: &PageFonts) -> i32 {
    let w = SECTIONS.iter().map(|k| with_font(dc, f.bold, || text_width(dc, &tr(k)))).max().unwrap_or(0);
    (w + scale(48, dpi)).max(scale(132, dpi))
}

/// A page being laid out: its items and the line of the row being made.
struct Page<'a> {
    dc: HDC,
    dpi: i32,
    f: &'a PageFonts,
    st: &'a Settings,
    items: Vec<Item>,
    titles: Vec<(i32, String)>,
    /// Right ends of what was measured but not pushed.
    ends: Vec<i32>,
    /// The middle of the current row.
    cy: i32,
    started: bool,
    /// The rows being pushed fold: moved up by `lift`, seen in `band`;
    /// None: not shown at all.
    fold: Option<Option<(i32, i32)>>,
    lift: i32,
    spin_w: i32,
    swatch: i32,
    code_box: i32,
    switch_w: i32,
    face_w: i32,
    /// The x of the Light / Dark pairs of a heading (after Color, Margins).
    sub_x: i32,
    /// The x of the boxes of the Font rows.
    font_x: i32,
}

impl Page<'_> {
    fn s(&self, v: i32) -> i32 {
        scale(v, self.dpi)
    }

    fn ch(&self) -> i32 {
        self.s(CONTROL_H)
    }

    fn ui_w(&self, t: &str) -> i32 {
        with_font(self.dc, self.f.ui, || text_width(self.dc, t))
    }

    /// The widest of the labels of these keys.
    fn keys_w(&self, keys: &[&str]) -> i32 {
        keys.iter().map(|k| self.ui_w(&tr(k))).max().unwrap_or(0)
    }

    fn drop_w(&self, texts: &[String], min: i32) -> i32 {
        (texts.iter().map(|t| self.ui_w(t)).max().unwrap_or(0) + self.s(38)).max(min)
    }

    fn push(&mut self, mut r: RECT, kind: Kind) {
        let band = match self.fold {
            None => None,
            Some(None) => {
                self.ends.push(r.right);
                return;
            }
            Some(Some(b)) => {
                r.top -= self.lift;
                r.bottom -= self.lift;
                Some(b)
            }
        };
        self.items.push(Item { r, kind, band });
    }

    /// A box `w` wide at `x`, in the middle of the row.
    fn at(&self, x: i32, w: i32) -> RECT {
        let ch = self.ch();
        rect(x, self.cy - ch / 2, x + w, self.cy - ch / 2 + ch)
    }

    /// A control: its right end.
    fn put(&mut self, x: i32, w: i32, kind: Kind) -> i32 {
        let r = self.at(x, w);
        self.push(r, kind);
        x + w
    }

    /// A label: the right end of its text.
    fn label(&mut self, x: i32, t: &str) -> i32 {
        let w = self.ui_w(t);
        let r = self.at(x, w + 1);
        self.push(r, Kind::Label(t.to_string()));
        x + w
    }

    fn note(&mut self, x: i32, t: &str) -> i32 {
        let w = self.ui_w(t);
        let r = self.at(x, w + 1);
        self.push(r, Kind::Note(t.to_string()));
        x + w
    }

    /// The next row.
    fn row(&mut self) {
        self.cy = if self.started { self.cy + self.s(ROW) } else { self.s(FIRST_ROW) };
        self.started = true;
    }

    /// A heading of the page; the rows after it follow with `row`.
    fn title(&mut self, t: String) {
        self.cy = if self.started { self.cy + self.s(GAP) } else { self.s(FIRST_TITLE) };
        self.started = true;
        self.titles.push((self.cy, t));
    }

    /// A row with its label at the left.
    fn labelled(&mut self, key: &str) {
        self.row();
        self.label(0, &tr(key));
    }

    /// A spin box and its unit: the right end.
    fn spin(&mut self, x: i32, sp: Spin, unit: &str) -> i32 {
        let w = self.spin_w;
        let e = self.put(x, w, Kind::Spin(sp));
        if unit.is_empty() { e } else { self.label(e + self.s(8), unit) }
    }

    /// The pair Light / Dark: label, swatch, code; the right end.
    fn colors(&mut self, x0: i32, c: impl Fn(usize) -> Color, show: bool) -> i32 {
        let mut x = x0;
        for (t, key) in ["ColLight", "ColDark"].iter().enumerate() {
            let text = tr(key);
            if show {
                x = self.label(x, &text) + self.s(12);
            } else {
                x += self.ui_w(&text) + self.s(12);
            }
            let (sw, code_h) = (self.swatch, self.s(22));
            let swr = rect(x, self.cy - sw / 2, x + sw, self.cy - sw / 2 + sw);
            x += sw + self.s(4);
            let cr = rect(x, self.cy - code_h / 2, x + self.code_box, self.cy - code_h / 2 + code_h);
            if show {
                self.push(swr, Kind::Swatch(c(t)));
                self.push(cr, Kind::Code(c(t)));
            }
            x += self.code_box + self.s(22);
        }
        let e = x - self.s(22);
        self.ends.push(e);
        e
    }

    /// Font: face, weight, variant, size; the label at the left, the boxes
    /// from `x`.
    fn font_row(&mut self, h: HeadId, x: i32) {
        self.row();
        self.label(0, &tr("SpecFont"));
        let weight_w = self.drop_w(&Style::ALL.map(style_label), self.s(108));
        let variant_w = self.drop_w(&VARIANTS.map(variant_label), self.s(108));
        let mut x = x;
        for (w, d) in [(self.face_w, Drop::Face(h)), (weight_w, Drop::Weight(h)), (variant_w, Drop::Variant(h))] {
            x = self.put(x, w, Kind::Drop(d)) + self.s(8);
        }
        let pt = tr("UnitPt");
        self.spin(x, Spin::Size(h), &pt);
    }

    fn color_row(&mut self, h: HeadId) {
        self.row();
        self.label(0, &tr("SpecColor"));
        let x = self.sub_x;
        self.colors(x, |t| Color::Head(h, t), true);
    }

    /// A heading style: its title, Font, Color, Margins (SH: Bottom only);
    /// H2 of Specimen also Background and Border Bottom.
    fn heading(&mut self, h: HeadId, title: &str) {
        self.title(tr(title));
        let fx = self.font_x;
        self.font_row(h, fx);
        self.color_row(h);
        self.row();
        self.label(0, &tr("SpecMargins"));
        let mut x = self.sub_x;
        let px = tr("UnitPx");
        let spins: &[(&str, Spin)] = if h == HeadId::Spec(1) { &[("SpecBottom", Spin::Bottom(h))] } else { &[("SpecTop", Spin::Top(h)), ("SpecBottom", Spin::Bottom(h))] };
        for (key, sp) in spins {
            x = self.label(x, &tr(key)) + self.s(12);
            x = self.spin(x, *sp, &px) + self.s(22);
        }
        if h == HeadId::Spec(2) {
            let sw_x = self.keys_w(&["SpecBackground", "SpecBorder"]) + self.s(12);
            let switch_w = self.switch_w;
            self.row();
            self.label(0, &tr("SpecBackground"));
            self.put(sw_x, switch_w, Kind::Switch(Toggle::H2Back));
            let on = h2_back_on(&self.st.specimen);
            self.colors(sw_x + switch_w + self.s(18), Color::Back, on);
            self.row();
            self.label(0, &tr("SpecBorder"));
            self.put(sw_x, switch_w, Kind::Switch(Toggle::H2Border));
        }
    }
}

/// The items of a section, its width and height (with the margins).
/// `themes_w`: the width of the page for the colour table (0: its own);
/// `label_t`: how far the rows of the label of all glyphs are unfolded.
#[allow(clippy::too_many_arguments)]
fn build(dc: HDC, dpi: i32, f: &PageFonts, g: &General, st: &Settings, section: usize, themes_w: i32, label_t: f32) -> (Vec<Item>, i32, i32) {
    let s = |v: i32| scale(v, dpi);
    let ch = s(CONTROL_H);
    let ui_w = |t: &str| with_font(dc, f.ui, || text_width(dc, t));
    let spin_w = 2 * ch + (ui_w("888").max(ui_w(&tr("SizeOff"))) + s(10)).max(s(34));
    let code_w = with_font(dc, f.code, || text_width(dc, "#DDDDDD"));
    let mut b = Page {
        dc,
        dpi,
        f,
        st,
        items: Vec::new(),
        titles: Vec::new(),
        ends: Vec::new(),
        cy: 0,
        started: false,
        fold: None,
        lift: 0,
        spin_w,
        swatch: s(20),
        code_box: s(20) + code_w,
        switch_w: s(28),
        face_w: s(108),
        sub_x: 0,
        font_x: 0,
    };
    b.sub_x = b.keys_w(&["SpecColor", "SpecMargins"]) + s(14);
    b.font_x = b.ui_w(&tr("SpecFont")) + s(12);
    let (pt, pc) = (tr("UnitPt"), tr("UnitPercent"));
    // The column of the first settings of Specimen, Coverage and Glyphs.
    let col_a = b.keys_w(&["SpecSize", "SpecCustomSize", "SpecNotDef", "CovBlockWidth", "CovSubWidth", "GlyReserved", "GlyControls", "GlyAlways"]) + s(16);

    match section {
        SEC_GENERAL => {
            let lab_w = b.keys_w(&["GenLanguage", "GenTheme", "GenNumberFormat", "GenFont", "GenDebugLog"]) + s(22);
            b.labelled("GenLanguage");
            let lang_w = b.drop_w(&[g.language.clone(), tr("GenLanguageBuiltIn")], s(142));
            b.put(lab_w, lang_w, Kind::Drop(Drop::Language));
            b.labelled("GenTheme");
            let theme_w = b.drop_w(&UI_THEMES.map(tr), s(142));
            b.put(lab_w, theme_w, Kind::Drop(Drop::UiTheme));
            b.labelled("GenNumberFormat");
            let system = tr("GenSystem");
            let radio_w = |label: &str| s(14) + if label.is_empty() { 0 } else { s(6) + ui_w(label) };
            b.put(lab_w, radio_w(&system), Kind::Radio(true, system.clone()));
            let rx = lab_w + radio_w(&system) + s(16);
            b.put(rx, radio_w(""), Kind::Radio(false, String::new()));
            let locale_w = (ui_w(&tr("GenLocaleHint")) + s(14)).max(s(110));
            let locale_end = b.put(rx + radio_w("") + s(6), locale_w, Kind::Text(Field::Locale));
            // Interface Font: the size under the right end of the locale,
            // the font box up to it.
            b.labelled("GenFont");
            let sx = (locale_end - spin_w).max(lab_w + s(108) + s(14));
            b.put(lab_w, sx - s(14) - lab_w, Kind::Drop(Drop::UiFont));
            b.spin(sx, Spin::UiSize, &pt);
            b.labelled("GenDebugLog");
            let e = b.put(lab_w, b.switch_w, Kind::Switch(Toggle::DebugLog));
            b.note(e + s(16), LOG_PATH);
        }
        SEC_THEMES => {
            // One table: Scope at the left, Light and Dark at the right end
            // of the page as it was when the window opened.
            let bold_w = |t: &str| with_font(dc, f.bold, || text_width(dc, t));
            let name_w = NAMES.iter().map(|k| ui_w(&tr(k))).chain([bold_w(&tr("ColScope"))]).max().unwrap_or(0) + s(24);
            let cell_w = (b.swatch + s(4) + b.code_box + s(24)).max(bold_w(&tr("ColLight")).max(bold_w(&tr("ColDark"))) + s(12));
            let natural = name_w + cell_w + b.swatch + s(4) + b.code_box;
            let table_w = natural.max(themes_w - 2 * pad(dpi));
            let light_x = table_w - natural + name_w;
            let cy = s(FIRST_ROW);
            let head_h = s(24);
            for (dx, w, key) in [(0, light_x, "ColScope"), (light_x, cell_w, "ColLight"), (light_x + cell_w, table_w - light_x - cell_w, "ColDark")] {
                b.push(rect(dx, cy - head_h / 2, dx + w, cy - head_h / 2 + head_h), Kind::Header(tr(key)));
            }
            let line_y = cy + head_h / 2 + s(4);
            b.push(rect(0, line_y, table_w, line_y + 1), Kind::Line);
            let rh = s(THEME_ROW);
            let y = line_y + 1 + s(4);
            for (i, key) in NAMES.iter().enumerate() {
                let ry = y + i as i32 * rh;
                b.push(rect(0, ry, name_w - s(8), ry + rh), Kind::Label(tr(key)));
                let mid = ry + rh / 2;
                for t in 0..2 {
                    let cx = light_x + t as i32 * cell_w;
                    let sw = b.swatch;
                    b.push(rect(cx, mid - sw / 2, cx + sw, mid - sw / 2 + sw), Kind::Swatch(Color::Theme(i, t)));
                    let code_h = s(22);
                    b.push(rect(cx + sw + s(4), mid - code_h / 2, cx + sw + s(4) + b.code_box, mid - code_h / 2 + code_h), Kind::Code(Color::Theme(i, t)));
                }
            }
            // `cy` is the middle of the last row; the page ends half a row
            // under it.
            b.cy = y + NAMES.len() as i32 * rh + s(4) - b.s(ROW) / 2;
            b.started = true;
        }
        SEC_SPECIMEN => {
            for (key, sp) in [("SpecSize", Spin::SpecimenSize), ("SpecCustomSize", Spin::CustomSize)] {
                b.labelled(key);
                b.spin(col_a, sp, &pt);
            }
            b.labelled("SpecNotDef");
            b.put(col_a, spin_w, Kind::Drop(Drop::NotDef));
            for (h, key) in ["SpecH1", "SpecSH", "SpecH2"].iter().enumerate() {
                b.heading(HeadId::Spec(h), key);
            }
        }
        SEC_COVERAGE => {
            b.title(tr("CovUnicode"));
            for (key, sp) in [("CovBlockWidth", Spin::BlockWidth), ("CovSubWidth", Spin::SubWidth)] {
                b.labelled(key);
                b.spin(col_a, sp, &pc);
            }
            b.title(tr("CovBars"));
            let bar_x = b.keys_w(&["CovBaseSet", "CovAllSets"]) + s(14);
            for (set, key) in ["CovBaseSet", "CovAllSets"].iter().enumerate() {
                b.labelled(key);
                b.colors(bar_x, |t| Color::Bar(set * 2 + t), true);
            }
            b.heading(HeadId::Cov, "SpecH1");
        }
        SEC_GLYPHS => {
            // The boxes of the label (Show, Text, Font) and of the headings
            // in one column.
            let lx = b.font_x.max(b.keys_w(&["GlyShow", "GlyText"]) + s(8));
            b.font_x = lx;
            b.title(tr("GlyTable"));
            // Both switches act with "Not covered" on: a brace and a note.
            let (mut brace_top, mut e) = (0, 0);
            for (i, (key, t)) in [("GlyReserved", Toggle::Reserved), ("GlyControls", Toggle::Controls)].into_iter().enumerate() {
                b.labelled(key);
                if i == 0 {
                    brace_top = b.cy - ch / 2;
                }
                e = b.put(col_a, b.switch_w, Kind::Switch(t));
            }
            let bx = e + s(10);
            b.push(rect(bx, brace_top, bx + s(10), b.cy + ch / 2), Kind::Brace);
            let mid = (brace_top + b.cy + ch / 2) / 2;
            let note = tr("GlyNotCoveredNote");
            let w = ui_w(&note);
            b.push(rect(bx + s(18), mid - ch / 2, bx + s(18) + w + 1, mid - ch / 2 + ch), Kind::Note(note));
            b.labelled("GlyAlways");
            b.put(col_a, s(256), Kind::Text(Field::Controls));
            b.heading(HeadId::Glyph(0), "SpecH1");
            b.heading(HeadId::Glyph(1), "SpecH2");
            // The label of all glyphs: Show; Text, Font, Color fold away
            // while Show is off.
            b.title(tr("GlyLabel"));
            b.labelled("GlyShow");
            b.put(lx, b.switch_w, Kind::Switch(Toggle::Label));
            let t = label_t.clamp(0.0, 1.0);
            let full = 3 * s(ROW);
            let shown = (full as f32 * t).round() as i32;
            let band_top = b.cy + s(ROW) / 2;
            b.fold = Some((shown > 0).then_some((band_top, band_top + shown)));
            b.lift = full - shown;
            b.labelled("GlyText");
            let e = b.put(lx, s(168), Kind::Text(Field::LabelText));
            b.note(e + s(16), &tr("GlyTextNote"));
            b.font_row(HeadId::Glyph(2), lx);
            b.color_row(HeadId::Glyph(2));
            b.fold = None;
            b.cy -= b.lift;
            b.lift = 0;
            // The glyph panel and the export.
            b.title(tr("GlyPanel"));
            let fill_x = b.keys_w(&["GlyFill"]) + s(14);
            b.labelled("GlyFill");
            b.colors(fill_x, Color::Fill, true);
            let col_g = b.keys_w(&["GlyZoom", "GlyHand", "GlyGrab", "GlyPicture"]) + s(12);
            b.labelled("GlyZoom");
            b.spin(col_g, Spin::Zoom, &pc);
            let mut brace_top = 0;
            let mut e = 0;
            for (i, key) in ["GlyHand", "GlyGrab"].iter().enumerate() {
                b.labelled(key);
                if i == 0 {
                    brace_top = b.cy - ch / 2;
                }
                e = b.put(col_g, s(202), Kind::Text(Field::Cursor(i)));
            }
            let bx = e + s(10);
            b.push(rect(bx, brace_top, bx + s(10), b.cy + ch / 2), Kind::Brace);
            let mid = (brace_top + b.cy + ch / 2) / 2;
            let note = tr("GlyCursorsNote");
            let w = ui_w(&note);
            b.push(rect(bx + s(18), mid - ch / 2, bx + s(18) + w + 1, mid - ch / 2 + ch), Kind::Note(note));
            b.title(tr("GlyExport"));
            b.labelled("GlyPicture");
            let pw = b.drop_w(&crate::config::PICTURE_SIZES.map(picture_label), s(108));
            b.put(col_g, pw, Kind::Drop(Drop::PictureSize));
        }
        SEC_INFO => {
            let col_i = b.keys_w(&["InfoFold", "InfoTables"]) + s(16);
            b.labelled("InfoFold");
            b.spin(col_i, Spin::FoldLines, "");
            b.labelled("InfoTables");
            let tw = b.drop_w(&TablesLayout::ALL.map(tables_label), spin_w);
            b.put(col_i, tw, Kind::Drop(Drop::TablesLayout));
            for (h, key) in ["SpecH1", "SpecH2", "SpecH3"].iter().enumerate() {
                b.heading(HeadId::Info(h), key);
            }
        }
        _ => {
            // Typetester: the factory values, one column for all.
            let col_t = b.keys_w(&["TtSize", "TtTracking", "TtAlign", "TtLeading", "TtIndent", "TtSpace"]) + s(20);
            let em = tr("UnitEm");
            b.title(tr("TtChars"));
            b.labelled("TtSize");
            b.spin(col_t, Spin::TtSize, &pt);
            b.labelled("TtTracking");
            b.spin(col_t, Spin::TtTracking, &tr("UnitMilliEm"));
            b.title(tr("TtParas"));
            b.labelled("TtAlign");
            let aw = b.drop_w(&Align::ALL.map(align_label), spin_w);
            b.put(col_t, aw, Kind::Drop(Drop::Align));
            b.labelled("TtLeading");
            b.spin(col_t, Spin::TtLeading, &pc);
            b.labelled("TtIndent");
            b.spin(col_t, Spin::TtIndent, &em);
            b.labelled("TtSpace");
            b.spin(col_t, Spin::TtSpace, &em);
        }
    }
    let height = b.cy + s(ROW) / 2 + s(20);
    // The headings with their lines to the right end of the page, on every
    // page at least to the end of a Font row.
    let mut edge = b.items.iter().map(|it| it.r.right).chain(b.ends.iter().copied()).max().unwrap_or(0);
    if !b.titles.is_empty() {
        let weight_w = b.drop_w(&Style::ALL.map(style_label), s(108));
        let variant_w = b.drop_w(&VARIANTS.map(variant_label), s(108));
        let font_row = b.font_x + b.face_w + weight_w + variant_w + 3 * s(8) + spin_w + s(8) + b.ui_w(&pt);
        edge = edge.max(font_row);
    }
    let titles = std::mem::take(&mut b.titles);
    for (y, t) in titles {
        b.items.push(Item { r: rect(0, y - ch / 2, edge, y - ch / 2 + ch), kind: Kind::Title(t), band: None });
    }
    let p = pad(dpi);
    let mut items = b.items;
    for it in &mut items {
        it.r.left += p;
        it.r.right += p;
    }
    (items, edge + 2 * p, height)
}

pub struct SettingsView {
    pub section: usize,
    pub top: i32,
    /// Horizontal scroll offset.
    pub left: i32,
    /// The width of the page the colour table spans (taken at the first
    /// layout after the window opens; 0: not yet).
    pub themes_w: i32,
    /// The rows of the label of all glyphs: 0 folded … 1 shown.
    pub label_t: f32,
    height: i32,
    /// The page with its margins, and the width it is seen in.
    width: i32,
    frame: RECT,
    title: RECT,
    close: RECT,
    nav: RECT,
    nav_rows: Vec<RECT>,
    page: Option<RECT>,
    vbar: Option<RECT>,
    hbar: Option<RECT>,
    items: Vec<Item>,
    pub hover: Hover,
}

impl Default for SettingsView {
    fn default() -> SettingsView {
        let z = rect(0, 0, 0, 0);
        SettingsView {
            section: 0,
            top: 0,
            left: 0,
            themes_w: 0,
            label_t: 1.0,
            height: 0,
            width: 0,
            frame: z,
            title: z,
            close: z,
            nav: z,
            nav_rows: Vec::new(),
            page: None,
            vbar: None,
            hbar: None,
            items: Vec::new(),
            hover: Hover::None,
        }
    }
}

/// The size of the Settings window when it opens (with its frame), at 96 dpi.
pub const SETTINGS_SIZE: (i32, i32) = (686, 474);

impl SettingsView {
    /// The least size of the window: the title row and the sections.
    pub fn min_size(dc: HDC, dpi: i32, f: &PageFonts) -> (i32, i32) {
        let nav_w = nav_width(dc, dpi, f);
        let title_w = with_font(dc, f.title, || text_width(dc, &crate::i18n::title(&tr("MenuSettings")))) + scale(17 + 48, dpi);
        let min_w = (nav_w + scale(160, dpi)).max(title_w) + 3;
        let min_h = scale(TITLE_H + 8 + (NAV_ROW + 2) * SECTIONS.len() as i32 + 40, dpi) + 3;
        (min_w, min_h)
    }

    /// The title row without the close button: it moves the window.
    pub fn drag_rect(&self) -> RECT {
        rect(self.title.left, self.title.top, self.close.left, self.title.bottom)
    }

    /// The vertical scroll bar: its place, the height of the page, the
    /// height seen, the offset (None: not needed).
    pub fn vbar(&self) -> Option<(RECT, i32, i32, i32)> {
        let page = self.page?;
        self.vbar.map(|r| (r, self.height, page.bottom - page.top, self.top))
    }

    /// The horizontal scroll bar, as `vbar`.
    pub fn hbar(&self) -> Option<(RECT, i32, i32, i32)> {
        let page = self.page?;
        self.hbar.map(|r| (r, self.width, page.right - page.left, self.left))
    }

    /// Scroll to `top` (clamped); true: it moved.
    pub fn set_top(&mut self, top: i32) -> bool {
        let view = self.page.map_or(0, |p| p.bottom - p.top);
        let top = top.clamp(0, (self.height - view).max(0));
        let moved = top != self.top;
        self.top = top;
        moved
    }

    /// Scroll to `left` (clamped); true: it moved.
    pub fn set_left(&mut self, left: i32) -> bool {
        let view = self.page.map_or(0, |p| p.right - p.left);
        let left = left.clamp(0, (self.width - view).max(0));
        let moved = left != self.left;
        self.left = left;
        moved
    }

    #[allow(clippy::too_many_arguments)]
    pub fn layout(&mut self, dc: HDC, client: &RECT, dpi: i32, sb: i32, hb: i32, f: &PageFonts, g: &General, st: &Settings) {
        let s = |v: i32| scale(v, dpi);
        self.section = self.section.min(SECTIONS.len() - 1);
        self.frame = *client;
        let title_h = s(TITLE_H);
        self.title = rect(client.left + 1, client.top + 1, client.right - 1, client.top + 1 + title_h);
        let cs = s(28);
        let cy = self.title.top + (title_h - cs) / 2;
        self.close = rect(client.right - 1 - s(10) - cs, cy, client.right - 1 - s(10), cy + cs);
        let body_top = self.title.bottom + 1;
        let nav_w = nav_width(dc, dpi, f);
        self.nav = rect(client.left + 1, body_top, client.left + 1 + nav_w, client.bottom - 1);
        self.nav_rows = (0..SECTIONS.len() as i32)
            .map(|i| {
                let t = body_top + s(8) + i * (s(NAV_ROW) + s(2));
                rect(self.nav.left + s(6), t, self.nav.right - s(6), t + s(NAV_ROW))
            })
            .collect();
        let area = rect(self.nav.right + 1, body_top, client.right - 1, client.bottom - 1);
        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
        if self.themes_w == 0 {
            // The colour table spans the page as the window opens.
            let (_, w0, h0) = build(dc, dpi, f, g, st, SEC_THEMES, 0, self.label_t);
            self.themes_w = (aw - if h0 > ah { sb } else { 0 }).max(w0);
        }
        let (items, width, height) = build(dc, dpi, f, g, st, self.section, self.themes_w, self.label_t);
        // The right margin gives up to 12 px before a horizontal bar shows.
        let soft = pad(dpi) - s(8);
        let (mut vb, mut hh) = (0, 0);
        for _ in 0..3 {
            vb = if height > ah - hh { sb } else { 0 };
            hh = if width - soft > aw - vb { hb } else { 0 };
        }
        let width = if hh == 0 { width.min(aw - vb) } else { width };
        let page = rect(area.left, area.top, (area.right - vb).max(area.left), (area.bottom - hh).max(area.top));
        self.vbar = (vb > 0).then(|| rect(page.right, area.top, area.right, page.bottom));
        self.hbar = (hh > 0).then(|| rect(area.left, page.bottom, page.right, area.bottom));
        self.page = Some(page);
        self.items = items;
        self.width = width;
        self.height = height;
        self.top = self.top.clamp(0, (height - (page.bottom - page.top)).max(0));
        self.left = self.left.clamp(0, (width - (page.right - page.left)).max(0));
    }

    /// Page coordinates to window.
    fn win(&self, page: &RECT, r: &RECT) -> RECT {
        let (dx, dy) = (page.left - self.left, page.top - self.top);
        rect(r.left + dx, r.top + dy, r.right + dx, r.bottom + dy)
    }

    /// Where an item is seen (window coordinates): the page, cut to its band.
    fn seen(&self, page: &RECT, it: &Item) -> RECT {
        match it.band {
            None => *page,
            Some((a, b)) => {
                let dy = page.top - self.top;
                rect(page.left, (a + dy).max(page.top), page.right, (b + dy).min(page.bottom))
            }
        }
    }

    fn find(&self, pred: impl Fn(&Kind) -> bool) -> Option<RECT> {
        let page = self.page?;
        self.items.iter().find(|it| pred(&it.kind)).map(|it| self.win(&page, &it.r))
    }

    /// A text field (window coordinates); None: not wholly on the page.
    pub fn field_rect(&self, dpi: i32, field: Field) -> Option<RECT> {
        let page = self.page?;
        let r = match field {
            Field::Code(c) => self.find(|k| matches!(k, Kind::Code(x) if *x == c))?,
            Field::Spin(s) => spin_parts(&self.find(|k| matches!(k, Kind::Spin(x) if *x == s))?, dpi).1,
            f => self.find(|k| matches!(k, Kind::Text(x) if *x == f))?,
        };
        (r.top >= page.top && r.bottom <= page.bottom && r.left >= page.left && r.right <= page.right).then_some(r)
    }

    pub fn hover_at(&self, dpi: i32, x: i32, y: i32) -> Hover {
        if in_rect(&self.close, x, y) {
            return Hover::Close;
        }
        if let Some(i) = self.nav_rows.iter().position(|r| in_rect(r, x, y)) {
            return Hover::Section(i);
        }
        let Some(page) = self.page else { return Hover::None };
        if !in_rect(&page, x, y) {
            return Hover::None;
        }
        for it in &self.items {
            let r = self.win(&page, &it.r);
            if !in_rect(&r, x, y) || !in_rect(&self.seen(&page, it), x, y) {
                continue;
            }
            return match &it.kind {
                Kind::Drop(d) => Hover::Drop(*d),
                Kind::Spin(s) => {
                    let (minus, _, plus) = spin_parts(&r, dpi);
                    if in_rect(&minus, x, y) {
                        Hover::Minus(*s)
                    } else if in_rect(&plus, x, y) {
                        Hover::Plus(*s)
                    } else {
                        Hover::Field(Field::Spin(*s))
                    }
                }
                Kind::Radio(sys, _) => Hover::Radio(*sys),
                Kind::Text(f) => Hover::Field(*f),
                Kind::Swatch(c) => Hover::Swatch(*c),
                Kind::Code(c) => Hover::Field(Field::Code(*c)),
                Kind::Switch(t) => Hover::Toggle(*t),
                _ => continue,
            };
        }
        Hover::None
    }

    /// Something to click under the mouse (the hand cursor).
    pub fn is_button(&self) -> bool {
        !matches!(self.hover, Hover::None | Hover::Close | Hover::Section(_))
    }

    pub fn click(&self, dpi: i32, x: i32, y: i32) -> Action {
        match self.hover_at(dpi, x, y) {
            Hover::Close => Action::Close,
            Hover::Section(i) => Action::Section(i),
            Hover::Drop(d) => self.find(|k| matches!(k, Kind::Drop(x) if *x == d)).map_or(Action::None, |r| Action::Menu(d, r)),
            Hover::Minus(s) => Action::Step(s, -1),
            Hover::Plus(s) => Action::Step(s, 1),
            Hover::Field(f) => Action::Edit(f),
            Hover::Swatch(c) => Action::Pick(c),
            Hover::Radio(sys) => Action::System(sys),
            Hover::Toggle(t) => Action::Toggle(t),
            Hover::None => Action::None,
        }
    }

    /// The window: frame, title row, sections, page.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, g: &General, st: &Settings, editing: Option<Field>) {
        let s = |v: i32| scale(v, dpi);
        let fr = self.frame;
        fill(dc, &fr, pal.line);
        fill(dc, &rect(fr.left + 1, fr.top + 1, fr.right - 1, fr.bottom - 1), pal.back);
        let text = |font: HFONT, t: &str, r: &RECT, color: u32, flags: u32| {
            with_font(dc, font, || {
                gdi::text_color(dc, color);
                draw_text(dc, t, r, flags);
            })
        };
        // The title row, as that of the panels.
        text(f.title, &crate::i18n::title(&tr("MenuSettings")), &rect(self.title.left + s(16), self.title.top, self.close.left - s(8), self.title.bottom), pal.text, gdi::LINE);
        fill(dc, &rect(fr.left + 1, self.title.bottom, fr.right - 1, self.title.bottom + 1), pal.line);
        let hot = self.hover == Hover::Close;
        if hot {
            fill(dc, &self.close, pal.hover);
        }
        gdi::flush();
        widgets::icon(canvas, icons::X, &self.close, s(16), if hot { pal.text } else { pal.dim }, &fr);
        // The sections: the chosen one in bold on a plate with a mark of
        // the accent.
        fill(dc, &rect(self.nav.right, self.nav.top, self.nav.right + 1, self.nav.bottom), pal.line);
        let rr = s(4) as f32;
        for (i, r) in self.nav_rows.iter().enumerate() {
            let on = i == self.section;
            let hot = self.hover == Hover::Section(i);
            gdi::flush();
            if on || hot {
                let c = if on { pal.hover } else { icons::mix(pal.back, pal.hover, 140) };
                canvas.round_rect(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32, rr, c, &self.nav);
            }
            if on {
                let mid = (r.top + r.bottom) as f32 / 2.0;
                let h = s(8) as f32;
                canvas.round_rect(r.left as f32, mid - h, r.left as f32 + s(3) as f32, mid + h, s(2) as f32, pal.accent, &self.nav);
            }
            text(if on { f.bold } else { f.ui }, &tr(SECTIONS[i]), &rect(r.left + s(14), r.top, r.right - s(4), r.bottom), pal.text, gdi::LINE);
        }
        self.paint_page(dc, canvas, f, pal, dpi, g, st, editing);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_page(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, g: &General, st: &Settings, editing: Option<Field>) {
        let Some(page) = self.page else { return };
        gdi::clip(dc, &page);
        widgets::limit(Some(page));
        for it in &self.items {
            let r = self.win(&page, &it.r);
            let seen = self.seen(&page, it);
            if r.bottom < seen.top || r.top > seen.bottom || r.right < seen.left || r.left > seen.right || seen.bottom <= seen.top {
                continue;
            }
            let banded = it.band.is_some();
            if banded {
                gdi::clip(dc, &seen);
                widgets::limit(Some(seen));
            }
            self.paint_item(dc, canvas, f, pal, dpi, g, st, editing, &it.kind, &r, &seen);
            if banded {
                gdi::flush();
                gdi::unclip(dc);
                widgets::limit(Some(page));
            }
        }
        gdi::flush();
        widgets::limit(None);
        gdi::unclip(dc);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_item(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, g: &General, st: &Settings, editing: Option<Field>, kind: &Kind, r: &RECT, clip: &RECT) {
        let s = |v: i32| scale(v, dpi);
        let rr = s(4) as f32;
        let r = *r;
        // A box: a thin frame (the accent while edited), the hover colour
        // inside under the mouse.
        let boxed = |r: &RECT, hot: bool, edit: bool| {
            gdi::flush();
            let (l, t, rt, b) = (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
            canvas.round_rect(l, t, rt, b, rr, if edit { pal.accent } else { icons::mix(pal.back, pal.text, 22) }, clip);
            canvas.round_rect(l + 1.0, t + 1.0, rt - 1.0, b - 1.0, rr - 1.0, if hot && !edit { pal.hover } else { pal.back }, clip);
        };
        let text = |font: HFONT, t: &str, r: &RECT, color: u32, flags: u32| {
            with_font(dc, font, || {
                gdi::text_color(dc, color);
                draw_text(dc, t, r, flags);
            })
        };
        let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        match kind {
            Kind::Title(t) => {
                text(f.head, t, &r, pal.text, gdi::LINE);
                let x = r.left + with_font(dc, f.head, || text_width(dc, t)) + s(10);
                let mid = (r.top + r.bottom) / 2;
                if x < r.right {
                    fill(dc, &rect(x, mid, r.right, mid + 1), pal.line);
                }
            }
            Kind::Header(t) => text(f.bold, t, &r, pal.dim, gdi::LINE),
            Kind::Label(t) => text(f.ui, t, &r, pal.text, gdi::LINE),
            Kind::Note(t) => text(f.ui, t, &r, pal.dim, gdi::LINE),
            Kind::Line => fill(dc, &r, pal.line),
            Kind::Drop(d) => {
                let hot = self.hover == Hover::Drop(*d);
                boxed(&r, hot, false);
                // The built-in English in the secondary colour.
                // A font Windows has not: the defaults shown.
                let dim = match *d {
                    Drop::Language => g.language_builtin,
                    Drop::Face(h) | Drop::Weight(h) => font_shown(st, h).2,
                    _ => false,
                };
                let color = if dim { pal.dim } else { pal.text };
                text(f.ui, &drop_text(*d, g, st), &rect(r.left + s(10), r.top, r.right - s(26), r.bottom), color, gdi::LINE);
                gdi::flush();
                let chev = rect(r.right - s(28), r.top, r.right - s(4), r.bottom);
                widgets::icon(canvas, icons::CHEVRON_DOWN, &chev, s(14), if hot { pal.text } else { pal.dim }, clip);
            }
            Kind::Spin(sv) => {
                let edit = editing == Some(Field::Spin(*sv));
                boxed(&r, false, edit);
                let (minus, value, plus) = spin_parts(&r, dpi);
                gdi::flush();
                for (part, hot) in [(minus, self.hover == Hover::Minus(*sv)), (value, self.hover == Hover::Field(Field::Spin(*sv)) && !edit), (plus, self.hover == Hover::Plus(*sv))] {
                    if hot {
                        let c = rect(part.left.max(clip.left), part.top.max(clip.top), part.right.min(clip.right), part.bottom.min(clip.bottom));
                        canvas.round_rect(r.left as f32 + 1.0, r.top as f32 + 1.0, r.right as f32 - 1.0, r.bottom as f32 - 1.0, rr - 1.0, pal.hover, &c);
                    }
                }
                let line = icons::mix(pal.back, pal.text, 22);
                fill(dc, &rect(minus.right - 1, r.top + 1, minus.right, r.bottom - 1), line);
                fill(dc, &rect(plus.left, r.top + 1, plus.left + 1, r.bottom - 1), line);
                gdi::flush();
                let ic = |h: bool| if h { pal.text } else { pal.dim };
                widgets::icon(canvas, icons::MINUS, &minus, s(12), ic(self.hover == Hover::Minus(*sv)), clip);
                widgets::icon(canvas, icons::PLUS, &plus, s(12), ic(self.hover == Hover::Plus(*sv)), clip);
                if !edit {
                    text(f.ui, &spin_text(*sv, g, st), &value, pal.text, center);
                }
            }
            Kind::Radio(sys, label) => {
                let on = g.system == *sys;
                let hot = self.hover == Hover::Radio(*sys);
                gdi::flush();
                let (cx, cy) = (r.left as f32 + s(7) as f32, (r.top + r.bottom) as f32 / 2.0);
                let rad = s(7) as f32;
                if on {
                    canvas.circle(cx, cy, rad, pal.accent, clip);
                    canvas.circle(cx, cy, s(3) as f32, pal.back, clip);
                } else {
                    canvas.circle(cx, cy, rad, if hot { pal.text } else { pal.dim }, clip);
                    canvas.circle(cx, cy, rad - 1.0, if hot { pal.hover } else { pal.back }, clip);
                }
                if !label.is_empty() {
                    text(f.ui, label, &rect(r.left + s(20), r.top, r.right + s(2), r.bottom), pal.text, gdi::LINE);
                }
            }
            Kind::Text(field) => {
                let edit = editing == Some(*field);
                boxed(&r, self.hover == Hover::Field(*field), edit);
                if !edit {
                    let (t, shade) = field_shown(*field, g, st);
                    let color = match shade {
                        Shade::Text => pal.text,
                        Shade::Dim => pal.dim,
                        Shade::Hint => icons::mix(pal.back, pal.dim, 128),
                    };
                    text(f.ui, &t, &rect(r.left + s(7), r.top, r.right - s(4), r.bottom), color, gdi::LINE);
                }
            }
            Kind::Swatch(c) => {
                // The colour in a thin frame (seen on a page of the same
                // colour); the frame in the accent under the mouse.
                gdi::flush();
                let frame_c = if self.hover == Hover::Swatch(*c) { pal.accent } else { icons::mix(pal.back, pal.text, 60) };
                canvas.round_rect(r.left as f32 - 1.0, r.top as f32 - 1.0, r.right as f32 + 1.0, r.bottom as f32 + 1.0, rr + 1.0, frame_c, clip);
                canvas.round_rect(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32, rr, gdi::rgb(color_of(*c, st)), clip);
            }
            Kind::Code(c) => {
                let field = Field::Code(*c);
                let edit = editing == Some(field);
                let hot = self.hover == Hover::Field(field);
                gdi::flush();
                if edit {
                    boxed(&r, false, true);
                } else if hot {
                    canvas.round_rect(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32, rr, pal.hover, clip);
                }
                if !edit {
                    text(f.code, &hex(color_of(*c, st)), &rect(r.left + s(6), r.top, r.right, r.bottom), pal.text, gdi::LINE);
                }
            }
            Kind::Switch(t) => {
                gdi::flush();
                widgets::switch(dc, canvas, f.ui, pal, dpi, &r, toggle_on(*t, g, st), true, "", self.hover == Hover::Toggle(*t));
            }
            Kind::Brace => {
                // }: a curly brace, the union sign (smooth lines look lighter
                // than the 1 px steps of 0.8.3: a darker mix).
                let c = icons::mix(pal.back, pal.text, 110);
                gdi::flush();
                for (x, y, a) in icons::brace(r.left, r.top, r.bottom, s(4) as f32, (dpi as f32 / 96.0).max(1.0)) {
                    canvas.blend(x, y, c, a as u32, clip);
                }
            }
        }
    }
}

/// The About window: the title row and the text.
pub struct AboutView {
    frame: RECT,
    title: RECT,
    close: RECT,
    body: RECT,
    pub hover: bool,
}

impl Default for AboutView {
    fn default() -> AboutView {
        let z = rect(0, 0, 0, 0);
        AboutView { frame: z, title: z, close: z, body: z, hover: false }
    }
}

/// The width of the text of About at 96 dpi.
const ABOUT_TEXT_W: i32 = 420;

impl AboutView {
    /// The size of the window for `text`.
    pub fn natural(dc: HDC, dpi: i32, f: &PageFonts, text: &str) -> (i32, i32) {
        let w = scale(ABOUT_TEXT_W, dpi);
        let h = with_font(dc, f.ui, || gdi::text_height(dc, text, w));
        (w + 2 * pad(dpi) + 2, scale(TITLE_H, dpi) + 3 + scale(16, dpi) + h + scale(22, dpi))
    }

    pub fn layout(&mut self, client: &RECT, dpi: i32) {
        let s = |v: i32| scale(v, dpi);
        self.frame = *client;
        self.title = rect(client.left + 1, client.top + 1, client.right - 1, client.top + 1 + s(TITLE_H));
        let cs = s(28);
        let cy = self.title.top + (s(TITLE_H) - cs) / 2;
        self.close = rect(client.right - 1 - s(10) - cs, cy, client.right - 1 - s(10), cy + cs);
        self.body = rect(client.left + 1 + pad(dpi), self.title.bottom + 1 + s(16), client.right - 1 - pad(dpi), client.bottom - 1);
    }

    pub fn drag_rect(&self) -> RECT {
        rect(self.title.left, self.title.top, self.close.left, self.title.bottom)
    }

    pub fn over_close(&self, x: i32, y: i32) -> bool {
        in_rect(&self.close, x, y)
    }

    pub fn paint(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, text: &str) {
        let fr = self.frame;
        fill(dc, &fr, pal.line);
        fill(dc, &rect(fr.left + 1, fr.top + 1, fr.right - 1, fr.bottom - 1), pal.back);
        with_font(dc, f.title, || {
            gdi::text_color(dc, pal.text);
            draw_text(dc, &crate::i18n::title(&tr("MenuAbout")), &rect(self.title.left + scale(16, dpi), self.title.top, self.close.left - scale(8, dpi), self.title.bottom), gdi::LINE);
        });
        fill(dc, &rect(fr.left + 1, self.title.bottom, fr.right - 1, self.title.bottom + 1), pal.line);
        if self.hover {
            fill(dc, &self.close, pal.hover);
        }
        gdi::flush();
        widgets::icon(canvas, icons::X, &self.close, scale(16, dpi), if self.hover { pal.text } else { pal.dim }, &fr);
        with_font(dc, f.ui, || {
            gdi::text_color(dc, pal.text);
            draw_text(dc, text, &self.body, gdi::WRAP);
        });
        gdi::flush();
    }
}
