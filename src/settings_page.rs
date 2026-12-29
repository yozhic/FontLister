//! The Settings tab: General ([General]), Theme ([ThemeLight], [ThemeDark])
//! and Specimen (the headings, the factory text sizes and .notdef of
//! [Specimen]). Two columns; the gap between them is at the middle of the
//! window: a wide window has wider margins, a narrow one a horizontal scroll
//! bar. Drawing and the mouse; the viewer edits the fields, opens the menus
//! and the colour dialog.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::config::{HeadingStyle, NotDef, SpecimenSettings, Variant, hex};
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

/// A colour: of the theme (row of THEME_COLORS, theme 0 light 1 dark) or of
/// a heading (heading, theme).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Theme(usize, usize),
    Head(usize, usize),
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
    Drop(Drop),
    Minus(Spin),
    Plus(Spin),
    Field(Field),
    Swatch(Color),
    /// Number Format: System (true) or the locale (false).
    Radio(bool),
    DebugLog,
}

/// What a click asks the viewer for.
#[derive(Clone, Copy)]
pub enum Action {
    None,
    /// The menu of a drop-down box under it (window coordinates).
    Menu(Drop, RECT),
    Edit(Field),
    /// The colour dialog.
    Pick(Color),
    /// − (−1) or + (+1).
    Step(Spin, i32),
    /// Number Format: System (true) or the locale (false).
    System(bool),
    ToggleDebugLog,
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

/// Translation keys of the colour names, in the order of THEME_COLORS; the
/// first seven are the left table, the others the right one.
pub const NAMES: [&str; 13] =
    ["ColorBack", "ColorText", "ColorDim", "ColorLine", "ColorBar", "ColorHead", "ColorBoxed", "ColorAccent", "ColorHover", "ColorFound", "ColorWarn", "ColorOk", "ColorCaution"];
const LEFT_ROWS: usize = 7;

const HEADS: [&str; 3] = ["SpecH1", "SpecSH", "SpecH2"];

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

/// The text of a spin box (`true`: a default, in the secondary colour).
pub fn spin_text(s: Spin, g: &General, sp: &SpecimenSettings) -> (String, bool) {
    match s {
        Spin::UiSize if g.font_size > 0 => (g.font_size.to_string(), false),
        Spin::UiSize => (g.size_default.to_string(), false),
        Spin::Size(h) => (size_text(head(sp, h).size), false),
        Spin::Top(h) => (head(sp, h).margin.0.to_string(), false),
        Spin::Bottom(1) => (sp.sh_margin_bottom.to_string(), false),
        Spin::Bottom(h) => (head(sp, h).margin.1.to_string(), false),
        Spin::SpecimenSize => (sp.size_default.to_string(), false),
        Spin::CustomSize if sp.custom_default == 0 => (tr("SizeOff"), false),
        Spin::CustomSize => (sp.custom_default.to_string(), false),
    }
}

/// The text of a drop-down box (`true`: a default, in the secondary colour).
pub fn drop_text(d: Drop, g: &General, sp: &SpecimenSettings) -> (String, bool) {
    match d {
        Drop::UiTheme => (tr(UI_THEMES[g.ui_theme.min(2)]), false),
        Drop::Language => (g.language.clone(), false),
        Drop::UiFont if g.font.is_empty() => (g.font_default.clone(), false),
        Drop::UiFont => (g.font.clone(), false),
        Drop::Face(h) => (head(sp, h).face.clone(), false),
        Drop::Weight(h) => (weight_label(head(sp, h).weight), false),
        Drop::Variant(h) => (variant_label(head(sp, h).variant), false),
        Drop::NotDef => (notdef_label(sp.notdef), false),
    }
}

pub fn color_of(c: Color, theme: &[[u32; 13]; 2], sp: &SpecimenSettings) -> u32 {
    match c {
        Color::Theme(row, t) => theme[t][row],
        Color::Head(h, 0) => head(sp, h).light,
        Color::Head(h, _) => head(sp, h).dark,
    }
}

#[derive(Clone)]
enum Kind {
    /// A section title (General, Theme, Specimen).
    Title(String),
    /// A column title of a colour table.
    Header(String),
    Label(String),
    Line,
    Drop(Drop),
    Spin(Spin),
    /// A radio button of Number Format and its label.
    Radio(bool, String),
    Locale,
    Swatch(Color),
    Code(Color),
    Switch,
}

#[derive(Clone)]
struct Item {
    /// Page coordinates: x from the left of the content (before scrolling),
    /// y from the top of the page.
    r: RECT,
    kind: Kind,
}

#[derive(Default)]
pub struct SettingsView {
    pub top: i32,
    /// Horizontal scroll offset.
    pub left: i32,
    height: i32,
    /// The content with its margins, and the width it is seen in.
    width: i32,
    view_w: i32,
    page: Option<RECT>,
    /// The place of the horizontal scroll bar (None: everything fits).
    hbar: Option<RECT>,
    items: Vec<Item>,
    pub hover: Hover,
}

fn pad(dpi: i32) -> i32 {
    scale(20, dpi)
}

/// The − and + buttons and the number of a spin box.
fn spin_parts(r: &RECT, dpi: i32) -> (RECT, RECT, RECT) {
    let b = scale(26, dpi);
    (rect(r.left, r.top, r.left + b, r.bottom), rect(r.left + b, r.top, r.right - b, r.bottom), rect(r.right - b, r.top, r.right, r.bottom))
}

impl SettingsView {
    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn page_rect(&self) -> Option<RECT> {
        self.page
    }

    /// The horizontal scroll bar: its place, the width of the content, the
    /// width seen, the offset (None: not needed).
    pub fn hbar(&self) -> Option<(RECT, i32, i32, i32)> {
        self.hbar.map(|r| (r, self.width, self.view_w, self.left))
    }

    /// Scroll to `left` (clamped); true: it moved.
    pub fn set_left(&mut self, left: i32) -> bool {
        let left = left.clamp(0, (self.width - self.view_w).max(0));
        let moved = left != self.left;
        self.left = left;
        moved
    }

    #[allow(clippy::too_many_arguments)]
    pub fn layout(&mut self, dc: HDC, client: &RECT, bar_h: i32, dpi: i32, sb: i32, hb: i32, f: &PageFonts, g: &General) {
        let s = |v: i32| scale(v, dpi);
        let ui_w = |t: &str| with_font(dc, f.ui, || text_width(dc, t));
        let p = pad(dpi);
        let ch = s(26);
        let gap = s(38);
        // Widths of the controls.
        let drop_w = |texts: &[String], min: i32| (texts.iter().map(|t| ui_w(t)).max().unwrap_or(0) + s(10) + s(28)).max(min);
        let spin_w = 2 * s(26) + (ui_w("888").max(ui_w(&tr("SizeOff"))) + s(10)).max(s(30));
        let (pt, px) = (tr("UnitPt"), tr("UnitPx"));
        let face_w = s(110);
        let code_w = with_font(dc, f.code, || text_width(dc, "#DDDDDD"));
        let swatch = s(20);
        let radio_w = |label: &str| s(14) + if label.is_empty() { 0 } else { s(6) + ui_w(label) };
        let theme_dw = drop_w(&UI_THEMES.map(tr), s(142));
        let lang_dw = drop_w(&[g.language.clone(), tr("GenLanguageBuiltIn")], s(142));
        let locale_w = (ui_w(&tr("GenLocaleHint")) + s(14)).max(s(113));
        let system = tr("GenSystem");
        let gen_keys = ["GenTheme", "GenNumberFormat", "GenFont", "GenLanguage", "GenDebugLog"];
        let lab_w = (gen_keys.iter().map(|k| ui_w(&tr(k))).max().unwrap_or(0) + s(20)).max(s(100));
        let nf_w = radio_w(&system) + s(16) + radio_w("") + s(8) + locale_w;
        let font_row_w = face_w + s(15) + spin_w + s(8) + ui_w(&pt);
        let left_w = lab_w + theme_dw.max(nf_w).max(font_row_w);
        let right_w = lab_w + lang_dw.max(s(28));
        let name_w = NAMES.iter().map(|k| ui_w(&tr(k))).chain([with_font(dc, f.bold, || text_width(dc, &tr("ColScope")))]).max().unwrap_or(0) + s(20);
        let cell_w = (swatch + s(10) + code_w + s(26)).max(with_font(dc, f.bold, || text_width(dc, &tr("ColLight")).max(text_width(dc, &tr("ColDark")))) + s(12));
        let table_w = name_w + cell_w + swatch + s(10) + code_w + s(4);
        let hl_w = HEADS.iter().map(|k| ui_w(&tr(k))).max().unwrap_or(0) + s(28);
        let weight_dw = drop_w(&WEIGHTS.map(weight_label), s(108));
        let variant_dw = drop_w(&VARIANTS.map(variant_label), s(108));
        let row1 = ui_w(&tr("SpecFont")) + s(10) + face_w + s(8) + weight_dw + s(8) + variant_dw + s(8) + spin_w + s(8) + ui_w(&pt);
        let color_w = |k: &str| ui_w(&tr(k)) + s(10) + swatch + s(10) + code_w;
        let row2 = ui_w(&tr("SpecColor")) + s(10) + color_w("ColLight") + s(24) + color_w("ColDark");
        let margin_w = |k: &str| ui_w(&tr(k)) + s(10) + spin_w + s(8) + ui_w(&px);
        let row3 = ui_w(&tr("SpecMargins")) + s(10) + margin_w("SpecTop") + s(24) + margin_w("SpecBottom");
        let spec_w = hl_w + row1.max(row2).max(row3);
        let size_w = |k: &str| ui_w(&tr(k)) + s(15) + spin_w + s(8) + ui_w(&pt);
        let notdef_dw = drop_w(&NOTDEFS.map(notdef_label), s(92));
        let notdef_w = ui_w(&tr("SpecNotDef")) + s(15) + notdef_dw;
        let colw = left_w.max(right_w).max(table_w).max(size_w("SpecSize")).max(size_w("SpecCustomSize")).max(notdef_w).max((spec_w - gap + 1) / 2);
        let content = 2 * colw + gap;
        let xr = colw + gap;

        let mut items: Vec<Item> = Vec::new();
        let mut push = |r: RECT, kind: Kind| items.push(Item { r, kind });
        // A control `w` wide at `x`, centred on the line `cy`.
        let at = |x: i32, cy: i32, w: i32| rect(x, cy - ch / 2, x + w, cy - ch / 2 + ch);
        let label = |x: i32, cy: i32, t: &str| (rect(x, cy - ch / 2, x + ui_w(t) + 1, cy - ch / 2 + ch), Kind::Label(t.to_string()));
        let title_h = s(24);
        let mut y = s(24);

        // General: three rows on the left, two on the right.
        push(rect(0, y, content, y + title_h), Kind::Title(tr("GeneralTitle")));
        y += title_h + s(8);
        let row_h = s(34);
        let cy = |i: i32| y + i * row_h + row_h / 2;
        for (x, i, key) in [(0, 0, "GenTheme"), (0, 1, "GenNumberFormat"), (0, 2, "GenFont"), (xr, 0, "GenLanguage"), (xr, 1, "GenDebugLog")] {
            let (r, k) = label(x, cy(i), &tr(key));
            push(r, k);
        }
        push(at(lab_w, cy(0), theme_dw), Kind::Drop(Drop::UiTheme));
        let rx = lab_w + radio_w(&system);
        push(at(lab_w, cy(1), radio_w(&system)), Kind::Radio(true, system.clone()));
        push(at(rx + s(16), cy(1), radio_w("")), Kind::Radio(false, String::new()));
        let lx = rx + s(16) + radio_w("") + s(8);
        push(at(lx, cy(1), locale_w), Kind::Locale);
        push(at(lab_w, cy(2), face_w), Kind::Drop(Drop::UiFont));
        let sx = lab_w + face_w + s(15);
        push(at(sx, cy(2), spin_w), Kind::Spin(Spin::UiSize));
        let (r, k) = label(sx + spin_w + s(8), cy(2), &pt);
        push(r, k);
        push(at(xr + lab_w, cy(0), lang_dw), Kind::Drop(Drop::Language));
        push(at(xr + lab_w, cy(1), s(28)), Kind::Switch);
        y += 3 * row_h;

        // Theme: two tables, the colours 1–7 and 8–13.
        y += s(28);
        push(rect(0, y, content, y + title_h), Kind::Title(tr("ThemeTitle")));
        y += title_h + s(8);
        let head_h = s(24);
        for x in [0, xr] {
            for (dx, key) in [(0, "ColScope"), (name_w, "ColLight"), (name_w + cell_w, "ColDark")] {
                push(rect(x + dx, y, x + dx + cell_w, y + head_h), Kind::Header(tr(key)));
            }
            push(rect(x, y + head_h, x + colw, y + head_h + 1), Kind::Line);
        }
        y += head_h + 1 + s(5);
        let rh = s(25);
        for i in 0..LEFT_ROWS {
            let ry = y + i as i32 * rh;
            for (x, row) in [(0, i), (xr, LEFT_ROWS + i)] {
                if row >= NAMES.len() {
                    continue;
                }
                push(rect(x, ry, x + name_w - s(8), ry + rh), Kind::Label(tr(NAMES[row])));
                for t in 0..2 {
                    let cx = x + name_w + t as i32 * cell_w;
                    let mid = ry + rh / 2;
                    push(rect(cx, mid - swatch / 2, cx + swatch, mid - swatch / 2 + swatch), Kind::Swatch(Color::Theme(row, t)));
                    let code_h = s(22);
                    push(rect(cx + swatch + s(4), mid - code_h / 2, cx + swatch + s(16) + code_w, mid - code_h / 2 + code_h), Kind::Code(Color::Theme(row, t)));
                }
            }
        }
        y += LEFT_ROWS as i32 * rh + s(5);
        for x in [0, xr] {
            push(rect(x, y, x + colw, y + 1), Kind::Line);
        }
        y += 1;

        // Specimen: H1, SH, H2 in three lines each; the sizes; .notdef.
        y += s(32);
        push(rect(0, y, content, y + title_h), Kind::Title(tr("SpecimenTitle")));
        y += title_h + s(8);
        let sr = s(31);
        for (h, key) in HEADS.iter().enumerate() {
            let cy = |i: i32| y + i * sr + sr / 2;
            let (r, k) = label(0, cy(0), &tr(key));
            push(r, k);
            // Font: face, weight, variant, size.
            let (r, k) = label(hl_w, cy(0), &tr("SpecFont"));
            let mut x = r.right - 1 + s(10);
            push(r, k);
            for (w, d) in [(face_w, Drop::Face(h)), (weight_dw, Drop::Weight(h)), (variant_dw, Drop::Variant(h))] {
                push(at(x, cy(0), w), Kind::Drop(d));
                x += w + s(8);
            }
            push(at(x, cy(0), spin_w), Kind::Spin(Spin::Size(h)));
            let (r, k) = label(x + spin_w + s(8), cy(0), &pt);
            push(r, k);
            // Color: light, dark.
            let (r, k) = label(hl_w, cy(1), &tr("SpecColor"));
            let mut x = r.right - 1 + s(10);
            push(r, k);
            for (t, key) in ["ColLight", "ColDark"].iter().enumerate() {
                let (r, k) = label(x, cy(1), &tr(key));
                x = r.right - 1 + s(10);
                push(r, k);
                push(rect(x, cy(1) - swatch / 2, x + swatch, cy(1) - swatch / 2 + swatch), Kind::Swatch(Color::Head(h, t)));
                x += swatch + s(4);
                let code_h = s(22);
                push(rect(x, cy(1) - code_h / 2, x + s(12) + code_w, cy(1) - code_h / 2 + code_h), Kind::Code(Color::Head(h, t)));
                x += s(12) + code_w + s(18);
            }
            // Margins: top (not SH), bottom.
            let (r, k) = label(hl_w, cy(2), &tr("SpecMargins"));
            let mut x = r.right - 1 + s(10);
            push(r, k);
            let spins: &[(&str, Spin)] = if h == 1 { &[("SpecBottom", Spin::Bottom(h))] } else { &[("SpecTop", Spin::Top(h)), ("SpecBottom", Spin::Bottom(h))] };
            for (key, sp) in spins {
                let (r, k) = label(x, cy(2), &tr(key));
                x = r.right - 1 + s(10);
                push(r, k);
                push(at(x, cy(2), spin_w), Kind::Spin(*sp));
                x += spin_w + s(8);
                let (r, k) = label(x, cy(2), &px);
                x = r.right - 1 + s(24);
                push(r, k);
            }
            y += 3 * sr + s(8);
        }
        let mid = y + sr / 2;
        for (x, key, sp) in [(0, "SpecSize", Spin::SpecimenSize), (xr, "SpecCustomSize", Spin::CustomSize)] {
            let (r, k) = label(x, mid, &tr(key));
            let sx = r.right - 1 + s(15);
            push(r, k);
            push(at(sx, mid, spin_w), Kind::Spin(sp));
            let (r, k) = label(sx + spin_w + s(8), mid, &pt);
            push(r, k);
        }
        y += s(39);
        let mid = y + sr / 2;
        let (r, k) = label(0, mid, &tr("SpecNotDef"));
        let nx = r.right - 1 + s(15);
        push(r, k);
        push(at(nx, mid, notdef_dw), Kind::Drop(Drop::NotDef));
        y += sr;
        let height = y + s(28);

        // The page, the scroll bars; the columns around the middle.
        let total = content + 2 * p;
        let mut vbar = 0;
        let (mut page_bottom, mut need_h);
        loop {
            need_h = client.right - vbar < total;
            page_bottom = (client.bottom - if need_h { hb } else { 0 }).max(bar_h);
            if vbar == sb || height <= page_bottom - bar_h {
                break;
            }
            vbar = sb;
        }
        let view_w = (client.right - vbar).max(0);
        let x0 = if need_h { p } else { (view_w - content) / 2 };
        for it in &mut items {
            it.r.left += x0;
            it.r.right += x0;
        }
        self.items = items;
        self.height = height;
        self.width = total;
        self.view_w = view_w;
        self.page = Some(rect(0, bar_h, client.right, page_bottom));
        self.hbar = need_h.then(|| rect(0, page_bottom, view_w, page_bottom + hb));
        self.left = self.left.clamp(0, (total - view_w).max(0));
        self.top = self.top.clamp(0, (height - (page_bottom - bar_h)).max(0));
    }

    /// Page coordinates to window.
    fn win(&self, page: &RECT, r: &RECT) -> RECT {
        let (dx, dy) = (-self.left, page.top - self.top);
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
        let right = self.hbar.map_or(page.right, |b| b.right);
        (r.top >= page.top && r.bottom <= page.bottom && r.left >= page.left && r.right <= right).then_some(r)
    }

    pub fn hover_at(&self, dpi: i32, x: i32, y: i32) -> Hover {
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
                Kind::Switch => Hover::DebugLog,
                _ => continue,
            };
        }
        Hover::None
    }

    /// Something to click under the mouse (the hand cursor).
    pub fn is_button(&self) -> bool {
        self.hover != Hover::None
    }

    pub fn click(&self, dpi: i32, x: i32, y: i32) -> Action {
        match self.hover_at(dpi, x, y) {
            Hover::Drop(d) => self.find(|k| matches!(k, Kind::Drop(x) if *x == d)).map_or(Action::None, |r| Action::Menu(d, r)),
            Hover::Minus(s) => Action::Step(s, -1),
            Hover::Plus(s) => Action::Step(s, 1),
            Hover::Field(f) => Action::Edit(f),
            Hover::Swatch(c) => Action::Pick(c),
            Hover::Radio(sys) => Action::System(sys),
            Hover::DebugLog => Action::ToggleDebugLog,
            Hover::None => Action::None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, theme: &[[u32; 13]; 2], g: &General, sp: &SpecimenSettings, editing: Option<Field>) {
        let Some(page) = self.page else { return };
        fill(dc, &page, pal.back);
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
                Kind::Title(t) => text(f.bold, t, &r, pal.text, gdi::LINE),
                Kind::Header(t) => text(f.bold, t, &r, pal.dim, gdi::LINE),
                Kind::Label(t) => text(f.ui, t, &r, pal.text, gdi::LINE),
                Kind::Line => fill(dc, &r, pal.line),
                Kind::Drop(d) => {
                    let hot = self.hover == Hover::Drop(*d);
                    boxed(&r, hot, false);
                    let (t, dim) = drop_text(*d, g, sp);
                    text(f.ui, &t, &rect(r.left + s(10), r.top, r.right - s(26), r.bottom), if dim { pal.dim } else { pal.text }, gdi::LINE);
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
                        let (t, dim) = spin_text(*sv, g, sp);
                        text(f.ui, &t, &value, if dim { pal.dim } else { pal.text }, center);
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
                        let (t, dim) = if g.locale.is_empty() { (tr("GenLocaleHint"), true) } else { (g.locale.clone(), false) };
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
                Kind::Switch => {
                    gdi::flush();
                    widgets::switch(dc, canvas, f.ui, pal, dpi, &r, g.debug_log, true, "", self.hover == Hover::DebugLog);
                }
            }
        }
        gdi::flush();
        widgets::limit(None);
        gdi::unclip(dc);
    }
}
