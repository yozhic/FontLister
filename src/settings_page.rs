//! The Settings window: a title row with the close button, the sections on
//! the left (General, Themes, Specimen) and the page of the chosen section
//! on the right, in one column. General: [General]; Themes: [ThemeLight],
//! [ThemeDark]; Specimen: the headings, the factory text sizes and .notdef
//! of [Specimen]. Drawing and the mouse; the viewer owns the window, edits
//! the fields, opens the menus and the colour dialog.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::config::{HeadingStyle, NotDef, SpecimenSettings, Variant, hex};
use crate::gdi::{self, Canvas, Palette, draw_text, fill, in_rect, rect, scale, text_width, with_font};
use crate::i18n::tr;
use crate::icons;
use crate::widgets;

/// Fonts of the window (owned by the viewer).
#[derive(Clone, Copy)]
pub struct PageFonts {
    pub ui: HFONT,
    pub bold: HFONT,
    pub code: HFONT,
    /// The title of the window (as the titles of the panels).
    pub title: HFONT,
}

/// The sections: translation keys of their names.
pub const SECTIONS: [&str; 3] = ["GeneralTitle", "ThemeTitle", "SpecimenTitle"];
pub const SEC_GENERAL: usize = 0;
pub const SEC_THEMES: usize = 1;
// 2: Specimen, the last section (the `_` arm of `build`).

/// A drop-down box: a click opens its menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    UiTheme,
    Language,
    UiFont,
    /// The font, the weight, the variant of a heading (0 H1, 1 SH, 2 H2).
    Face(usize),
    Weight(usize),
    Variant(usize),
    NotDef,
}

/// A number with − and + buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spin {
    UiSize,
    /// The size, the top and the bottom margin of a heading.
    Size(usize),
    Top(usize),
    Bottom(usize),
    SpecimenSize,
    CustomSize,
}

/// A colour: of the theme (row of THEME_COLORS, theme 0 light 1 dark), of
/// a heading (heading, theme), of the band behind H2 (theme).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Theme(usize, usize),
    Head(usize, usize),
    Back(usize),
}

/// A switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    DebugLog,
    /// A band behind H2 ([Specimen] H2LightBackColor, H2DarkBackColor).
    H2Back,
    /// A line under H2 ([Specimen] H2Border).
    H2Border,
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

const HEADS: [&str; 3] = ["SpecH1", "SpecSH", "SpecH2"];

/// Where the diagnostic log is written (log.rs).
const LOG_PATH: &str = "%TEMP%\\FontLister.log";

/// The weights of the menu.
pub const WEIGHTS: [i32; 9] = [100, 200, 300, 400, 500, 600, 700, 800, 900];
pub const VARIANTS: [Variant; 3] = [Variant::Normal, Variant::SmallCaps, Variant::AllSmallCaps];
pub const NOTDEFS: [NotDef; 2] = [NotDef::Font, NotDef::Box];

/// A heading of [Specimen]: 0 H1, 1 SH, 2 H2.
pub fn head(sp: &SpecimenSettings, h: usize) -> &HeadingStyle {
    match h {
        0 => &sp.h1,
        1 => &sp.sh,
        _ => &sp.h2,
    }
}

pub fn head_mut(sp: &mut SpecimenSettings, h: usize) -> &mut HeadingStyle {
    match h {
        0 => &mut sp.h1,
        1 => &mut sp.sh,
        _ => &mut sp.h2,
    }
}

pub fn weight_label(w: i32) -> String {
    if WEIGHTS.contains(&w) { tr(&format!("Weight{w}")) } else { w.to_string() }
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

/// Points: 18 or 10.5.
pub fn size_text(v: f32) -> String {
    if v.fract() == 0.0 { format!("{}", v as i32) } else { format!("{v:.1}") }
}

/// The text of a spin box.
pub fn spin_text(s: Spin, g: &General, sp: &SpecimenSettings) -> String {
    match s {
        Spin::UiSize if g.font_size > 0 => g.font_size.to_string(),
        Spin::UiSize => g.size_default.to_string(),
        Spin::Size(h) => size_text(head(sp, h).size),
        Spin::Top(h) => head(sp, h).margin.0.to_string(),
        Spin::Bottom(1) => sp.sh_margin_bottom.to_string(),
        Spin::Bottom(h) => head(sp, h).margin.1.to_string(),
        Spin::SpecimenSize => sp.size_default.to_string(),
        Spin::CustomSize if sp.custom_default == 0 => tr("SizeOff"),
        Spin::CustomSize => sp.custom_default.to_string(),
    }
}

/// The text of a drop-down box.
pub fn drop_text(d: Drop, g: &General, sp: &SpecimenSettings) -> String {
    match d {
        Drop::UiTheme => tr(UI_THEMES[g.ui_theme.min(2)]),
        Drop::Language => g.language.clone(),
        Drop::UiFont if g.font.is_empty() => g.font_default.clone(),
        Drop::UiFont => g.font.clone(),
        Drop::Face(h) => head(sp, h).face.clone(),
        Drop::Weight(h) => weight_label(head(sp, h).weight),
        Drop::Variant(h) => variant_label(head(sp, h).variant),
        Drop::NotDef => notdef_label(sp.notdef),
    }
}

/// The band behind H2 is on (in either theme).
pub fn h2_back_on(sp: &SpecimenSettings) -> bool {
    sp.h2_back.iter().any(Option::is_some)
}

pub fn color_of(c: Color, theme: &[[u32; 13]; 2], sp: &SpecimenSettings) -> u32 {
    match c {
        Color::Theme(row, t) => theme[t][row],
        Color::Head(h, 0) => head(sp, h).light,
        Color::Head(h, _) => head(sp, h).dark,
        Color::Back(t) => sp.h2_back[t].unwrap_or(theme[t][BACK_ROW]),
    }
}

pub fn toggle_on(t: Toggle, g: &General, sp: &SpecimenSettings) -> bool {
    match t {
        Toggle::DebugLog => g.debug_log,
        Toggle::H2Back => h2_back_on(sp),
        Toggle::H2Border => sp.h2_border,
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
    Locale,
    Swatch(Color),
    Code(Color),
    Switch(Toggle),
}

#[derive(Clone)]
struct Item {
    /// Page coordinates: from the top left of the page before scrolling.
    r: RECT,
    kind: Kind,
}

/// Sizes at 96 dpi.
const TITLE_H: i32 = 42;
const NAV_ROW: i32 = 32;
const ROW: i32 = 30;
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
    let w = SECTIONS.iter().map(|k| with_font(dc, f.ui, || text_width(dc, &tr(k)))).max().unwrap_or(0);
    (w + scale(48, dpi)).max(scale(132, dpi))
}

/// The items of a section, its width and height (with the margins).
fn build(dc: HDC, dpi: i32, f: &PageFonts, g: &General, sp: &SpecimenSettings, section: usize) -> (Vec<Item>, i32, i32) {
    let s = |v: i32| scale(v, dpi);
    let ui_w = |t: &str| with_font(dc, f.ui, || text_width(dc, t));
    let bold_w = |t: &str| with_font(dc, f.bold, || text_width(dc, t));
    let p = pad(dpi);
    let ch = s(CONTROL_H);
    let row = s(ROW);
    let drop_w = |texts: &[String], min: i32| (texts.iter().map(|t| ui_w(t)).max().unwrap_or(0) + s(10) + s(28)).max(min);
    let spin_w = 2 * ch + (ui_w("888").max(ui_w(&tr("SizeOff"))) + s(10)).max(s(34));
    let (pt, px) = (tr("UnitPt"), tr("UnitPx"));
    let face_w = s(108);
    let code_w = with_font(dc, f.code, || text_width(dc, "#DDDDDD"));
    let swatch = s(20);
    let code_box = s(12) + code_w;
    let switch_w = s(28);

    let mut items: Vec<Item> = Vec::new();
    let mut push = |r: RECT, kind: Kind| items.push(Item { r, kind });
    // A control `w` wide at `x`, centred on the line `cy`.
    let at = |x: i32, cy: i32, w: i32| rect(x, cy - ch / 2, x + w, cy - ch / 2 + ch);
    let label = |x: i32, cy: i32, t: &str| (rect(x, cy - ch / 2, x + ui_w(t) + 1, cy - ch / 2 + ch), Kind::Label(t.to_string()));
    // The middle of the first row.
    let mut cy = s(16) + row / 2;

    match section {
        SEC_GENERAL => {
            let keys = ["GenLanguage", "GenTheme", "GenNumberFormat", "GenFont", "GenDebugLog"];
            let lab_w = keys.iter().map(|k| ui_w(&tr(k))).max().unwrap_or(0) + s(22);
            for (i, key) in keys.iter().enumerate() {
                let (r, k) = label(0, cy + i as i32 * row, &tr(key));
                push(r, k);
            }
            let lang_dw = drop_w(&[g.language.clone(), tr("GenLanguageBuiltIn")], s(142));
            push(at(lab_w, cy, lang_dw), Kind::Drop(Drop::Language));
            cy += row;
            push(at(lab_w, cy, drop_w(&UI_THEMES.map(tr), s(142))), Kind::Drop(Drop::UiTheme));
            cy += row;
            let system = tr("GenSystem");
            let radio_w = |label: &str| s(14) + if label.is_empty() { 0 } else { s(6) + ui_w(label) };
            push(at(lab_w, cy, radio_w(&system)), Kind::Radio(true, system.clone()));
            let rx = lab_w + radio_w(&system) + s(16);
            push(at(rx, cy, radio_w("")), Kind::Radio(false, String::new()));
            let locale_w = (ui_w(&tr("GenLocaleHint")) + s(14)).max(s(110));
            push(at(rx + radio_w("") + s(6), cy, locale_w), Kind::Locale);
            cy += row;
            push(at(lab_w, cy, face_w), Kind::Drop(Drop::UiFont));
            let sx = lab_w + face_w + s(14);
            push(at(sx, cy, spin_w), Kind::Spin(Spin::UiSize));
            let (r, k) = label(sx + spin_w + s(8), cy, &pt);
            push(r, k);
            cy += row;
            push(at(lab_w, cy, switch_w), Kind::Switch(Toggle::DebugLog));
            let nx = lab_w + switch_w + s(16);
            push(rect(nx, cy - ch / 2, nx + ui_w(LOG_PATH) + 1, cy - ch / 2 + ch), Kind::Note(LOG_PATH.to_string()));
            cy += row / 2;
        }
        SEC_THEMES => {
            // One table: Scope, Light, Dark.
            let name_w = NAMES.iter().map(|k| ui_w(&tr(k))).chain([bold_w(&tr("ColScope"))]).max().unwrap_or(0) + s(24);
            let cell_w = (swatch + s(4) + code_box + s(24)).max(bold_w(&tr("ColLight")).max(bold_w(&tr("ColDark"))) + s(12));
            let table_w = name_w + cell_w + swatch + s(4) + code_box;
            let mut y = s(14);
            let head_h = s(24);
            for (dx, key) in [(0, "ColScope"), (name_w, "ColLight"), (name_w + cell_w, "ColDark")] {
                push(rect(dx, y, dx + cell_w, y + head_h), Kind::Header(tr(key)));
            }
            push(rect(0, y + head_h, table_w, y + head_h + 1), Kind::Line);
            y += head_h + 1 + s(5);
            let rh = s(25);
            for (i, key) in NAMES.iter().enumerate() {
                let ry = y + i as i32 * rh;
                push(rect(0, ry, name_w - s(8), ry + rh), Kind::Label(tr(key)));
                for t in 0..2 {
                    let cx = name_w + t as i32 * cell_w;
                    let mid = ry + rh / 2;
                    push(rect(cx, mid - swatch / 2, cx + swatch, mid - swatch / 2 + swatch), Kind::Swatch(Color::Theme(i, t)));
                    let code_h = s(22);
                    push(rect(cx + swatch + s(4), mid - code_h / 2, cx + swatch + s(4) + code_box, mid - code_h / 2 + code_h), Kind::Code(Color::Theme(i, t)));
                }
            }
            y += NAMES.len() as i32 * rh + s(5);
            push(rect(0, y, table_w, y + 1), Kind::Line);
            cy = y + 1;
        }
        _ => {
            // The factory sizes and .notdef.
            let keys = ["SpecSize", "SpecCustomSize", "SpecNotDef"];
            let lab_w = keys.iter().map(|k| ui_w(&tr(k))).max().unwrap_or(0) + s(16);
            for (i, key) in keys.iter().enumerate() {
                let (r, k) = label(0, cy + i as i32 * row, &tr(key));
                push(r, k);
            }
            for sp_ in [Spin::SpecimenSize, Spin::CustomSize] {
                push(at(lab_w, cy, spin_w), Kind::Spin(sp_));
                let (r, k) = label(lab_w + spin_w + s(8), cy, &pt);
                push(r, k);
                cy += row;
            }
            push(at(lab_w, cy, drop_w(&NOTDEFS.map(notdef_label), s(92))), Kind::Drop(Drop::NotDef));
            // The headings: Font, Color, Margins; H2 also Background and
            // Border Bottom.
            let weight_dw = drop_w(&WEIGHTS.map(weight_label), s(108));
            let variant_dw = drop_w(&VARIANTS.map(variant_label), s(108));
            let sub_x = ui_w(&tr("SpecColor")).max(ui_w(&tr("SpecMargins"))) + s(14);
            let sw_x = ui_w(&tr("SpecBackground")).max(ui_w(&tr("SpecBorder"))) + s(12);
            let mut titles: Vec<(i32, String)> = Vec::new();
            // A pair Light / Dark: label, swatch, code; the end.
            let colors = |push: &mut dyn FnMut(RECT, Kind), x0: i32, cy: i32, c: &dyn Fn(usize) -> Color, show: bool| {
                let mut x = x0;
                for (t, key) in ["ColLight", "ColDark"].iter().enumerate() {
                    let (r, k) = label(x, cy, &tr(key));
                    x = r.right - 1 + s(12);
                    if show {
                        push(r, k);
                    }
                    let sw = rect(x, cy - swatch / 2, x + swatch, cy - swatch / 2 + swatch);
                    x += swatch + s(4);
                    let code_h = s(22);
                    let cr = rect(x, cy - code_h / 2, x + code_box, cy - code_h / 2 + code_h);
                    if show {
                        push(sw, Kind::Swatch(c(t)));
                        push(cr, Kind::Code(c(t)));
                    }
                    x += code_box + s(22);
                }
                x - s(22)
            };
            let mut ends: Vec<i32> = Vec::new();
            for (h, key) in HEADS.iter().enumerate() {
                cy += s(37);
                titles.push((cy, tr(key)));
                cy += s(29);
                // Font: face, weight, variant, size.
                let (r, k) = label(0, cy, &tr("SpecFont"));
                let mut x = r.right - 1 + s(12);
                push(r, k);
                for (w, d) in [(face_w, Drop::Face(h)), (weight_dw, Drop::Weight(h)), (variant_dw, Drop::Variant(h))] {
                    push(at(x, cy, w), Kind::Drop(d));
                    x += w + s(8);
                }
                push(at(x, cy, spin_w), Kind::Spin(Spin::Size(h)));
                let (r, k) = label(x + spin_w + s(8), cy, &pt);
                ends.push(r.right);
                push(r, k);
                // Color: light, dark.
                cy += row;
                let (r, k) = label(0, cy, &tr("SpecColor"));
                push(r, k);
                let e = colors(&mut push, sub_x, cy, &|t| Color::Head(h, t), true);
                ends.push(e);
                // Margins: top (not SH), bottom.
                cy += row;
                let (r, k) = label(0, cy, &tr("SpecMargins"));
                push(r, k);
                let mut x = sub_x;
                let spins: &[(&str, Spin)] = if h == 1 { &[("SpecBottom", Spin::Bottom(h))] } else { &[("SpecTop", Spin::Top(h)), ("SpecBottom", Spin::Bottom(h))] };
                for (key, spn) in spins {
                    let (r, k) = label(x, cy, &tr(key));
                    x = r.right - 1 + s(12);
                    push(r, k);
                    push(at(x, cy, spin_w), Kind::Spin(*spn));
                    x += spin_w + s(8);
                    let (r, k) = label(x, cy, &px);
                    x = r.right - 1 + s(22);
                    push(r, k);
                }
                if h == 2 {
                    // Background: on shows its colours.
                    cy += row;
                    let (r, k) = label(0, cy, &tr("SpecBackground"));
                    push(r, k);
                    push(at(sw_x, cy, switch_w), Kind::Switch(Toggle::H2Back));
                    let e = colors(&mut push, sw_x + switch_w + s(18), cy, &|t| Color::Back(t), h2_back_on(sp));
                    ends.push(e);
                    cy += row;
                    let (r, k) = label(0, cy, &tr("SpecBorder"));
                    push(r, k);
                    push(at(sw_x, cy, switch_w), Kind::Switch(Toggle::H2Border));
                }
            }
            cy += row / 2;
            // The headings with their lines to the right edge of the page.
            let edge = items.iter().map(|it| it.r.right).chain(ends).max().unwrap_or(0);
            for (y, t) in titles {
                items.push(Item { r: rect(0, y - ch / 2, edge, y - ch / 2 + ch), kind: Kind::Title(t) });
            }
        }
    }
    let height = cy + s(20);
    let right = items.iter().map(|it| it.r.right).max().unwrap_or(0);
    for it in &mut items {
        it.r.left += p;
        it.r.right += p;
    }
    (items, right + 2 * p, height)
}

pub struct SettingsView {
    pub section: usize,
    pub top: i32,
    /// Horizontal scroll offset.
    pub left: i32,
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

impl SettingsView {
    /// The size of the window for its sections (the largest of them), and
    /// the least size (the title row and the sections).
    pub fn natural(dc: HDC, dpi: i32, f: &PageFonts, g: &General, sp: &SpecimenSettings) -> ((i32, i32), (i32, i32)) {
        let nav_w = nav_width(dc, dpi, f);
        let (mut w, mut h) = (0, 0);
        for sec in 0..SECTIONS.len() {
            let (_, cw, chh) = build(dc, dpi, f, g, sp, sec);
            w = w.max(cw);
            h = h.max(chh);
        }
        let title_w = with_font(dc, f.title, || text_width(dc, &tr("MenuSettings"))) + scale(17 + 48, dpi);
        let min_w = (nav_w + scale(160, dpi)).max(title_w) + 3;
        let min_h = scale(TITLE_H + 8 + NAV_ROW * SECTIONS.len() as i32 + 40, dpi) + 3;
        let size = ((nav_w + 1 + w + 2).max(min_w), (scale(TITLE_H, dpi) + 3 + h).max(min_h));
        (size, (min_w, min_h))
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
    pub fn layout(&mut self, dc: HDC, client: &RECT, dpi: i32, sb: i32, hb: i32, f: &PageFonts, g: &General, sp: &SpecimenSettings) {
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
        self.nav_rows = (0..SECTIONS.len() as i32).map(|i| {
            let t = body_top + s(8) + i * (s(NAV_ROW) + s(2));
            rect(self.nav.left + s(6), t, self.nav.right - s(6), t + s(NAV_ROW))
        }).collect();
        let area = rect(self.nav.right + 1, body_top, client.right - 1, client.bottom - 1);
        let (items, width, height) = build(dc, dpi, f, g, sp, self.section);
        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
        let (mut vb, mut hh) = (0, 0);
        for _ in 0..3 {
            vb = if height > ah - hh { sb } else { 0 };
            hh = if width > aw - vb { hb } else { 0 };
        }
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

    fn find(&self, pred: impl Fn(&Kind) -> bool) -> Option<RECT> {
        let page = self.page?;
        self.items.iter().find(|it| pred(&it.kind)).map(|it| self.win(&page, &it.r))
    }

    /// A text field (window coordinates); None: not wholly on the page.
    pub fn field_rect(&self, dpi: i32, field: Field) -> Option<RECT> {
        let page = self.page?;
        let r = match field {
            Field::Code(c) => self.find(|k| matches!(k, Kind::Code(x) if *x == c))?,
            Field::Locale => self.find(|k| matches!(k, Kind::Locale))?,
            Field::Spin(s) => spin_parts(&self.find(|k| matches!(k, Kind::Spin(x) if *x == s))?, dpi).1,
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
            if !in_rect(&r, x, y) {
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
                Kind::Locale => Hover::Field(Field::Locale),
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
    pub fn paint(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, theme: &[[u32; 13]; 2], g: &General, sp: &SpecimenSettings, editing: Option<Field>) {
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
        text(f.title, &tr("MenuSettings"), &rect(self.title.left + s(16), self.title.top, self.close.left - s(8), self.title.bottom), pal.text, gdi::LINE);
        fill(dc, &rect(fr.left + 1, self.title.bottom, fr.right - 1, self.title.bottom + 1), pal.line);
        let hot = self.hover == Hover::Close;
        if hot {
            fill(dc, &self.close, pal.hover);
        }
        gdi::flush();
        widgets::icon(canvas, icons::X, &self.close, s(16), if hot { pal.text } else { pal.dim }, &fr);
        // The sections: the chosen one on a plate with a mark of the accent.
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
            text(f.ui, &tr(SECTIONS[i]), &rect(r.left + s(14), r.top, r.right - s(4), r.bottom), pal.text, gdi::LINE);
        }
        self.paint_page(dc, canvas, f, pal, dpi, theme, g, sp, editing);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_page(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, theme: &[[u32; 13]; 2], g: &General, sp: &SpecimenSettings, editing: Option<Field>) {
        let Some(page) = self.page else { return };
        gdi::clip(dc, &page);
        widgets::limit(Some(page));
        let s = |v: i32| scale(v, dpi);
        let rr = s(4) as f32;
        // A box: a thin frame (the accent while edited), the hover colour
        // inside under the mouse.
        let boxed = |r: &RECT, hot: bool, edit: bool| {
            gdi::flush();
            let (l, t, rt, b) = (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
            canvas.round_rect(l, t, rt, b, rr, if edit { pal.accent } else { icons::mix(pal.back, pal.text, 22) }, &page);
            canvas.round_rect(l + 1.0, t + 1.0, rt - 1.0, b - 1.0, rr - 1.0, if hot && !edit { pal.hover } else { pal.back }, &page);
        };
        let text = |font: HFONT, t: &str, r: &RECT, color: u32, flags: u32| {
            with_font(dc, font, || {
                gdi::text_color(dc, color);
                draw_text(dc, t, r, flags);
            })
        };
        let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        for it in &self.items {
            let r = self.win(&page, &it.r);
            if r.bottom < page.top || r.top > page.bottom || r.right < page.left || r.left > page.right {
                continue;
            }
            match &it.kind {
                Kind::Title(t) => {
                    text(f.bold, t, &r, pal.text, gdi::LINE);
                    let x = r.left + with_font(dc, f.bold, || text_width(dc, t)) + s(10);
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
                    text(f.ui, &drop_text(*d, g, sp), &rect(r.left + s(10), r.top, r.right - s(26), r.bottom), pal.text, gdi::LINE);
                    gdi::flush();
                    let chev = rect(r.right - s(28), r.top, r.right - s(4), r.bottom);
                    widgets::icon(canvas, icons::CHEVRON_DOWN, &chev, s(14), if hot { pal.text } else { pal.dim }, &page);
                }
                Kind::Spin(sv) => {
                    let edit = editing == Some(Field::Spin(*sv));
                    boxed(&r, false, edit);
                    let (minus, value, plus) = spin_parts(&r, dpi);
                    gdi::flush();
                    for (part, hot) in [(minus, self.hover == Hover::Minus(*sv)), (value, self.hover == Hover::Field(Field::Spin(*sv)) && !edit), (plus, self.hover == Hover::Plus(*sv))] {
                        if hot {
                            let clip = rect(part.left.max(page.left), part.top.max(page.top), part.right.min(page.right), part.bottom.min(page.bottom));
                            canvas.round_rect(r.left as f32 + 1.0, r.top as f32 + 1.0, r.right as f32 - 1.0, r.bottom as f32 - 1.0, rr - 1.0, pal.hover, &clip);
                        }
                    }
                    let line = icons::mix(pal.back, pal.text, 22);
                    fill(dc, &rect(minus.right - 1, r.top + 1, minus.right, r.bottom - 1), line);
                    fill(dc, &rect(plus.left, r.top + 1, plus.left + 1, r.bottom - 1), line);
                    gdi::flush();
                    let ic = |h: bool| if h { pal.text } else { pal.dim };
                    widgets::icon(canvas, icons::MINUS, &minus, s(12), ic(self.hover == Hover::Minus(*sv)), &page);
                    widgets::icon(canvas, icons::PLUS, &plus, s(12), ic(self.hover == Hover::Plus(*sv)), &page);
                    if !edit {
                        text(f.ui, &spin_text(*sv, g, sp), &value, pal.text, center);
                    }
                }
                Kind::Radio(sys, label) => {
                    let on = g.system == *sys;
                    let hot = self.hover == Hover::Radio(*sys);
                    gdi::flush();
                    let (cx, cy) = (r.left as f32 + s(7) as f32, (r.top + r.bottom) as f32 / 2.0);
                    let rad = s(7) as f32;
                    if on {
                        canvas.circle(cx, cy, rad, pal.accent, &page);
                        canvas.circle(cx, cy, s(3) as f32, pal.back, &page);
                    } else {
                        canvas.circle(cx, cy, rad, if hot { pal.text } else { pal.dim }, &page);
                        canvas.circle(cx, cy, rad - 1.0, if hot { pal.hover } else { pal.back }, &page);
                    }
                    if !label.is_empty() {
                        text(f.ui, label, &rect(r.left + s(20), r.top, r.right + s(2), r.bottom), pal.text, gdi::LINE);
                    }
                }
                Kind::Locale => {
                    let edit = editing == Some(Field::Locale);
                    boxed(&r, self.hover == Hover::Field(Field::Locale), edit);
                    if !edit {
                        let (t, dim) = if g.locale.is_empty() { (tr("GenLocaleHint"), true) } else { (g.locale.clone(), g.system) };
                        text(f.ui, &t, &rect(r.left + s(7), r.top, r.right - s(4), r.bottom), if dim { pal.dim } else { pal.text }, gdi::LINE);
                    }
                }
                Kind::Swatch(c) => {
                    // The colour in a thin frame (seen on a page of the same
                    // colour); the frame in the accent under the mouse.
                    gdi::flush();
                    let frame_c = if self.hover == Hover::Swatch(*c) { pal.accent } else { icons::mix(pal.back, pal.text, 60) };
                    canvas.round_rect(r.left as f32 - 1.0, r.top as f32 - 1.0, r.right as f32 + 1.0, r.bottom as f32 + 1.0, rr + 1.0, frame_c, &page);
                    canvas.round_rect(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32, rr, gdi::rgb(color_of(*c, theme, sp)), &page);
                }
                Kind::Code(c) => {
                    let field = Field::Code(*c);
                    let edit = editing == Some(field);
                    let hot = self.hover == Hover::Field(field);
                    gdi::flush();
                    if edit {
                        boxed(&r, false, true);
                    } else if hot {
                        canvas.round_rect(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32, rr, pal.hover, &page);
                    }
                    if !edit {
                        text(f.code, &hex(color_of(*c, theme, sp)), &rect(r.left + s(6), r.top, r.right, r.bottom), pal.text, gdi::LINE);
                    }
                }
                Kind::Switch(t) => {
                    gdi::flush();
                    widgets::switch(dc, canvas, f.ui, pal, dpi, &r, toggle_on(*t, g, sp), true, "", self.hover == Hover::Toggle(*t));
                }
            }
        }
        gdi::flush();
        widgets::limit(None);
        gdi::unclip(dc);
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
            draw_text(dc, &tr("MenuAbout"), &rect(self.title.left + scale(16, dpi), self.title.top, self.close.left - scale(8, dpi), self.title.bottom), gdi::LINE);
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
