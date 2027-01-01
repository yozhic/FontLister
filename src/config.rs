//! Settings from FontLister.ini. Platform independent, covered by tests.

pub const SEC_PREFS: &str = "General";
/// The name of [General] before 0.8.1: still read when a key is not in [General].
pub const SEC_PREFS_OLD: &str = "Preferences";
pub const SEC_CACHE: &str = "Cache";
pub const SEC_INFO: &str = "Info";
pub const SEC_GLYPHS: &str = "Glyphs";
pub const SEC_COVERAGE: &str = "Coverage";
pub const SEC_SPECIMEN: &str = "Specimen";
pub const SEC_TYPETESTER: &str = "Typetester";
/// The theme colours: [ThemeLight] and [ThemeDark], the same keys in both.
pub const SEC_THEMES: [&str; 2] = ["ThemeLight", "ThemeDark"];

/// The 13 theme colours in the order of the Settings tab: (INI key, light,
/// dark), 0xRRGGBB. The rest is mixed from them; the Coverage bars and the
/// headings have their own keys in their sections.
pub const THEME_COLORS: [(&str, u32, u32); 13] = [
    ("Back", 0xFFFFFF, 0x202020),
    ("Text", 0x1A1A1A, 0xE6E6E6),
    ("Dim", 0x6B6B6B, 0xA0A0A0),
    ("Line", 0xE1E1E1, 0x3A3A3A),
    ("Bar", 0xF3F3F3, 0x2B2B2B),
    ("Head", 0xF0F0F0, 0x2D2D2D),
    ("Boxed", 0xF8F8F8, 0x272727),
    ("Accent", 0x0067C0, 0x4CC2FF),
    ("Hover", 0xE6E6E6, 0x3A3A3A),
    ("Found", 0xFFE58A, 0x6B5A1E),
    ("Warn", 0x9A5B00, 0xFFC46B),
    ("Ok", 0x0F7B0F, 0x6CCB5F),
    ("Caution", 0xC42B1C, 0xFF99A4),
];

/// The theme colours of the defaults: [light, dark], 0xRRGGBB.
pub const fn default_theme() -> [[u32; 13]; 2] {
    let mut t = [[0; 13]; 2];
    let mut i = 0;
    while i < 13 {
        t[0][i] = THEME_COLORS[i].1;
        t[1][i] = THEME_COLORS[i].2;
        i += 1;
    }
    t
}
pub const KEY_TAB: &str = "Tab";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiTheme {
    /// As in Total Commander: the lcp_darkmode flag from Lister (TC 10+).
    Tc,
    Light,
    Dark,
}

impl UiTheme {
    pub const ALL: [UiTheme; 3] = [UiTheme::Tc, UiTheme::Light, UiTheme::Dark];

    /// The value in FontLister.ini.
    pub fn to_text(self) -> &'static str {
        match self {
            UiTheme::Tc => "tc",
            UiTheme::Light => "light",
            UiTheme::Dark => "dark",
        }
    }

    pub fn parse(s: &str) -> Option<UiTheme> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tc" | "auto" => Some(UiTheme::Tc),
            "light" => Some(UiTheme::Light),
            "dark" => Some(UiTheme::Dark),
            _ => None,
        }
    }
}

/// The tabs in order: (ini name, translation key).
pub const TABS: &[(&str, &str)] = &[
    ("specimen", "TabSpecimen"),
    ("coverage", "TabCoverage"),
    ("glyphs", "TabGlyphs"),
    ("info", "TabInfo"),
    ("typetester", "TabTypetester"),
];

pub const TAB_SPECIMEN: usize = 0;
pub const TAB_COVERAGE: usize = 1;
pub const TAB_GLYPHS: usize = 2;
pub const TAB_INFO: usize = 3;
pub const TAB_TYPETESTER: usize = 4;

/// Keys of the yes/no settings of the Coverage tab, in the order of
/// `coverage::State::flag`: the check boxes of the summary, the switches and
/// the Character sets buttons of the tool bar. The data check boxes are the
/// [Coverage] keys of the ini file.
pub const COVERAGE_KEYS: [(&str, &str); crate::coverage::FLAGS] = [
    (SEC_CACHE, "CoverageHistorical"),
    (SEC_CACHE, "CoverageConstructed"),
    (SEC_CACHE, "CoverageSecondary"),
    (SEC_COVERAGE, "ShowVerified"),
    (SEC_COVERAGE, "ShowPreliminary"),
    (SEC_COVERAGE, "ShowDraft"),
    (SEC_CACHE, "CoverageUnsupportedLangs"),
    (SEC_CACHE, "CoverageAllSets"),
    (SEC_CACHE, "CoverageUnsupportedBlocks"),
];

pub fn tab_index(name: &str) -> Option<usize> {
    let n = name.trim().to_ascii_lowercase();
    // "tester": the name of the Typetester tab in 0.5.
    let n = if n == "tester" { "typetester".to_string() } else { n };
    TABS.iter().position(|(k, _)| *k == n)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TablesLayout {
    /// Fixed logical order, narrow tables in horizontal rows.
    Default,
    /// Fixed logical order, consecutive narrow tables packed into free space (skyline).
    Compact,
    /// Full-width tables first, then all narrow tables packed into free space (skyline).
    Dense,
    /// Full-width tables first, then narrow tables sorted by height in horizontal rows.
    Height,
}

impl TablesLayout {
    pub fn parse(s: &str) -> Option<TablesLayout> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" => Some(TablesLayout::Default),
            "compact" => Some(TablesLayout::Compact),
            "dense" => Some(TablesLayout::Dense),
            "height" => Some(TablesLayout::Height),
            _ => None,
        }
    }

    pub const ALL: [TablesLayout; 4] = [TablesLayout::Default, TablesLayout::Compact, TablesLayout::Dense, TablesLayout::Height];

    pub fn to_text(self) -> &'static str {
        match self {
            TablesLayout::Default => "Default",
            TablesLayout::Compact => "Compact",
            TablesLayout::Dense => "Dense",
            TablesLayout::Height => "Height",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Normal,
    /// Lower-case letters as small capitals (CSS font-variant: small-caps).
    SmallCaps,
    /// All letters as small capitals (CSS font-variant-caps: all-small-caps).
    AllSmallCaps,
}

/// Text sizes of the Specimen tab, points.
pub const SPECIMEN_SIZE_MIN: i32 = 8;
pub const SPECIMEN_SIZE_MAX: i32 = 144;
pub const SPECIMEN_SIZE: i32 = 20;
pub const CUSTOM_SIZE: i32 = 16;

/// A character the font has no glyph for (glyph 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotDef {
    /// The .notdef glyph of the font when it is not empty, else a box.
    Font,
    /// Always the box drawn by the plugin.
    Box,
}

/// [Specimen] of the ini file and the text sizes ([Cache]).
#[derive(Clone, Debug, PartialEq)]
pub struct SpecimenSettings {
    /// H1 font name, SH line under it (version, glyphs; no margins), H2
    /// section headings.
    pub h1: HeadingStyle,
    pub sh: HeadingStyle,
    pub h2: HeadingStyle,
    /// H2LightBackColor, H2DarkBackColor: a band the width of the window.
    pub h2_back: [Option<u32>; 2],
    /// H2Border: a line under H2.
    pub h2_border: bool,
    /// Space from the bottom of SH to the line of the fixed header, pixels
    /// at 100 % ([Specimen] SHMarginBottom).
    pub sh_margin_bottom: i32,
    /// Rows: lines of charmap.cfg and pangrams.cfg, from 0.
    pub charmap: Vec<usize>,
    pub pangrams: Vec<usize>,
    /// The text of custom.cfg shown: number of its heading, from 0.
    pub custom: usize,
    /// Custom Text edited in place ([Cache] CustomText, base64 of UTF-8;
    /// [Specimen] Custom=0): shown instead of custom.cfg.
    pub custom_own: Option<String>,
    /// Specimen size (Character Map, Pangrams) and Custom Text size, points;
    /// Custom Text size 0: the section is off.
    pub size: i32,
    pub custom_size: i32,
    /// Their factory values ([Specimen] SpecimenSize, CustomTextSize): when
    /// [Cache] has none, Ctrl+0, Ctrl+click on the slider.
    pub size_default: i32,
    pub custom_default: i32,
    /// The Variable Axes panel is open ([Cache] SpecimenAxes).
    pub axes_open: bool,
    /// NotDef: how a missing glyph looks (Specimen and Typetester).
    pub notdef: NotDef,
}

impl Default for SpecimenSettings {
    fn default() -> SpecimenSettings {
        SpecimenSettings {
            h1: HeadingStyle::new(18.0, (12, 6), 0x1A1A1A, 0xE6E6E6),
            sh: HeadingStyle { weight: 400, ..HeadingStyle::new(10.0, (0, 0), 0x5C5C5C, 0xA6A6A6) },
            h2: HeadingStyle { variant: Variant::SmallCaps, weight: 700, ..HeadingStyle::new(10.0, (18, 8), 0x1A1A1A, 0xE6E6E6) },
            h2_back: [None, None],
            h2_border: true,
            sh_margin_bottom: 10,
            charmap: vec![0, 1, 2],
            pangrams: vec![0],
            custom: 0,
            custom_own: None,
            size: SPECIMEN_SIZE,
            custom_size: CUSTOM_SIZE,
            size_default: SPECIMEN_SIZE,
            custom_default: CUSTOM_SIZE,
            axes_open: false,
            notdef: NotDef::Font,
        }
    }
}

/// Limits and defaults of the Typetester tab: text size (points), leading
/// (percent of the size), tracking (thousandths of an em), first line
/// indent and space after a paragraph (ems).
pub const TYPETESTER_SIZE: (i32, i32, i32) = (8, 144, 18);
pub const TYPETESTER_LEADING: (i32, i32, i32) = (80, 300, 140);
pub const TYPETESTER_TRACKING: (i32, i32, i32) = (-200, 800, 0);
pub const TYPETESTER_INDENT: (f32, f32, f32) = (0.0, 5.0, 0.0);
pub const TYPETESTER_SPACE: (f32, f32, f32) = (0.0, 3.0, 0.5);

/// How the Typetester sets its text: alignment, size, leading, tracking, first
/// line indent, space after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypetesterLook {
    pub align: crate::specimen::Align,
    pub size: i32,
    pub leading: i32,
    pub tracking: i32,
    pub indent: f32,
    pub space: f32,
}

impl Default for TypetesterLook {
    fn default() -> TypetesterLook {
        TypetesterLook {
            align: crate::specimen::Align::Left,
            size: TYPETESTER_SIZE.2,
            leading: TYPETESTER_LEADING.2,
            tracking: TYPETESTER_TRACKING.2,
            indent: TYPETESTER_INDENT.2,
            space: TYPETESTER_SPACE.2,
        }
    }
}

/// [Typetester] of the ini file and the state of the tab ([Cache]).
#[derive(Clone, Debug, PartialEq)]
pub struct TypetesterSettings {
    /// The text of typetester.cfg shown: number of its heading, from 0.
    pub text: usize,
    /// Now ([Cache] Typetester…) and the factory values ([Typetester] Align, Size …).
    pub look: TypetesterLook,
    pub default: TypetesterLook,
    /// The OpenType Features panel is open.
    pub features: bool,
}

impl Default for TypetesterSettings {
    fn default() -> TypetesterSettings {
        TypetesterSettings { text: 0, look: TypetesterLook::default(), default: TypetesterLook::default(), features: true }
    }
}

/// A number of ems with one decimal: "1.5".
pub fn ems_text(v: f32) -> String {
    format!("{:.1}", v)
}

/// Style of a heading of the Info tab (H1 title, H2 section, H3 subsection).
#[derive(Clone, Debug, PartialEq)]
pub struct HeadingStyle {
    pub face: String,
    /// Points.
    pub size: f32,
    /// 100–900 (400 normal, 600 semibold, 700 bold).
    pub weight: i32,
    pub variant: Variant,
    /// Space above and below, pixels at 100 % scale.
    pub margin: (i32, i32),
    /// 0xRRGGBB for the light and the dark theme.
    pub light: u32,
    pub dark: u32,
}

impl HeadingStyle {
    fn new(size: f32, margin: (i32, i32), light: u32, dark: u32) -> HeadingStyle {
        HeadingStyle { face: "Segoe UI".into(), size, weight: 600, variant: Variant::Normal, margin, light, dark }
    }

    /// `Segoe UI, 18, bold, small-caps`: any part may be left out or empty.
    pub fn apply(&mut self, value: &str) {
        let parts: Vec<&str> = value.split(',').map(str::trim).collect();
        if let Some(f) = parts.first().filter(|f| !f.is_empty() && f.chars().count() < 32) {
            self.face = f.to_string();
        }
        if let Some(v) = parts.get(1).and_then(|v| v.replace(',', ".").parse::<f32>().ok()).filter(|v| (5.0..=96.0).contains(v)) {
            self.size = v;
        }
        if let Some(w) = parts.get(2).and_then(|w| parse_weight(w)) {
            self.weight = w;
        }
        if let Some(v) = parts.get(3).and_then(|v| parse_variant(v)) {
            self.variant = v;
        }
    }

    /// The value of the Hn key: `Segoe UI, 18, semibold, normal`.
    pub fn to_text(&self) -> String {
        let size = if self.size.fract() == 0.0 { format!("{}", self.size as i32) } else { format!("{:.1}", self.size) };
        let variant = match self.variant {
            Variant::Normal => "normal",
            Variant::SmallCaps => "small-caps",
            Variant::AllSmallCaps => "all-small-caps",
        };
        format!("{}, {size}, {}, {variant}", self.face, weight_text(self.weight))
    }

    /// The value of the HnMargin key: `18, 8`.
    pub fn margin_text(&self) -> String {
        format!("{}, {}", self.margin.0, self.margin.1)
    }

    /// `18, 8`: top and bottom.
    pub fn apply_margin(&mut self, value: &str) {
        let v: Vec<Option<i32>> = value.split(',').map(|p| p.trim().parse::<i32>().ok().filter(|n| (0..=200).contains(n))).collect();
        if let Some(Some(t)) = v.first() {
            self.margin.0 = *t;
        }
        if let Some(Some(b)) = v.get(1) {
            self.margin.1 = *b;
        }
    }
}

/// A weight as the INI writes it: a name where there is one, else the number.
pub fn weight_text(w: i32) -> String {
    match w {
        100 => "thin".into(),
        300 => "light".into(),
        400 => "normal".into(),
        500 => "medium".into(),
        600 => "semibold".into(),
        700 => "bold".into(),
        900 => "black".into(),
        n => n.to_string(),
    }
}

/// The weight of `have` to use for `want`, by the rules of CSS (CSS Fonts 4,
/// font matching): 400–500 look up to 500 first, then lighter, then
/// heavier; lighter weights look lighter first; heavier ones heavier first.
pub fn nearest_weight(want: i32, have: &[i32]) -> Option<i32> {
    if have.contains(&want) {
        return Some(want);
    }
    let up = |from: i32| have.iter().copied().filter(|&w| w > from).min();
    let down = |from: i32| have.iter().copied().filter(|&w| w < from).max();
    if (400..=500).contains(&want) {
        have.iter().copied().filter(|&w| w > want && w <= 500).min().or_else(|| down(want)).or_else(|| up(500))
    } else if want < 400 {
        down(want).or_else(|| up(want))
    } else {
        up(want).or_else(|| down(want))
    }
}

/// Whether Windows keeps a weight of `face` as the family `family`: the
/// face and a weight word ("Segoe UI Light", "Segoe UI Semibold", "Arial
/// Black"); not other families that start with it ("Segoe UI Emoji").
pub fn is_weight_family(face: &str, family: &str) -> bool {
    const WORDS: [&str; 22] = [
        "thin", "hairline", "extralight", "ultralight", "light", "semilight", "demilight", "book", "regular", "normal", "medium", "semibold",
        "demibold", "demi", "bold", "extrabold", "ultrabold", "heavy", "black", "extrablack", "ultrablack", "ultra",
    ];
    let (face, family) = (face.to_lowercase(), family.to_lowercase());
    let Some(rest) = family.strip_prefix(face.as_str()).and_then(|r| r.strip_prefix(' ')) else { return false };
    let word: String = rest.chars().filter(|c| c.is_alphanumeric()).collect();
    WORDS.contains(&word.as_str())
}

pub fn parse_weight(s: &str) -> Option<i32> {
    match s.trim().to_ascii_lowercase().as_str() {
        "thin" => Some(100),
        "light" => Some(300),
        "normal" | "regular" => Some(400),
        "medium" => Some(500),
        "semibold" => Some(600),
        "bold" => Some(700),
        "black" => Some(900),
        n => n.parse::<i32>().ok().filter(|v| (100..=900).contains(v)),
    }
}

pub fn parse_variant(s: &str) -> Option<Variant> {
    match s.trim().to_ascii_lowercase().as_str() {
        "normal" => Some(Variant::Normal),
        "small-caps" => Some(Variant::SmallCaps),
        "all-small-caps" => Some(Variant::AllSmallCaps),
        _ => None,
    }
}

/// `#RRGGBB` to 0xRRGGBB.
/// "0009, 000A, U+000D, 0001-0003" → code points (hex; ranges with "-" or "..").
pub fn parse_code_points(s: &str) -> Vec<u32> {
    let hex = |t: &str| {
        let t = t.trim();
        let t = t.strip_prefix("U+").or_else(|| t.strip_prefix("u+")).or_else(|| t.strip_prefix("0x")).unwrap_or(t);
        u32::from_str_radix(t, 16).ok().filter(|&v| v <= 0x10FFFF)
    };
    let mut out = Vec::new();
    for part in s.split([',', ';', ' ']).filter(|p| !p.trim().is_empty()) {
        match part.split_once("..").or_else(|| part.split_once('-')) {
            Some((a, b)) => {
                if let (Some(a), Some(b)) = (hex(a), hex(b)) {
                    if a <= b && b - a < 0x10000 {
                        out.extend(a..=b);
                    }
                }
            }
            None => out.extend(hex(part)),
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Code points back to text: "0009, 000A, 001C-001F" (runs of three and
/// more as ranges).
pub fn code_points_text(cps: &[u32]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < cps.len() {
        let mut j = i;
        while j + 1 < cps.len() && cps[j + 1] == cps[j] + 1 {
            j += 1;
        }
        if j >= i + 2 {
            parts.push(format!("{:04X}-{:04X}", cps[i], cps[j]));
        } else {
            parts.extend(cps[i..=j].iter().map(|c| format!("{c:04X}")));
        }
        i = j + 1;
    }
    parts.join(", ")
}

/// Default colours of the Coverage bars: blue (the accent of each theme),
/// Cadet Grey.
pub const BAR_COLORS: [u32; 4] = [0x0067C0, 0x4CC2FF, 0x91A3B0, 0x91A3B0];
pub const BAR_COLOR_KEYS: [&str; 4] = ["BaseSetLightColor", "BaseSetDarkColor", "AllSetsLightColor", "AllSetsDarkColor"];

/// Default colours of the glyph of the outline panel: the accent of each
/// theme at 22 % and 35 % over its background, made opaque.
pub const OUTLINE_FILL: [u32; 2] = [0xC7DEF1, 0x30596F];

/// Default zoom of the outline panel: half the drawing fitted to it.
pub const OUTLINE_ZOOM: f32 = 0.5;
/// The sizes of a glyph saved as a picture ([Glyphs] PictureSize), the default.
pub const PICTURE_SIZES: [u32; 6] = [512, 256, 128, 64, 32, 16];
pub const PICTURE_SIZE: u32 = 512;
/// The hand cursors in the cursors folder ([Glyphs] HandCursor, HandGrabbingCursor).
pub const HAND_CURSORS: [&str; 2] = ["capitaine-handopen.svg", "capitaine-handgrabbing.svg"];

/// "#RRGGBB" of 0xRRGGBB.
pub fn hex(c: u32) -> String {
    format!("#{:06X}", c & 0xFFFFFF)
}

/// A colour typed in: #RRGGBB, RRGGBB, #RGB or RGB (spaces allowed). None:
/// not a colour.
pub fn parse_hex(s: &str) -> Option<u32> {
    let h: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let h = h.strip_prefix('#').unwrap_or(&h);
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        6 => u32::from_str_radix(h, 16).ok(),
        3 => {
            let v = u32::from_str_radix(h, 16).ok()?;
            let (r, g, b) = ((v >> 8) & 0xF, (v >> 4) & 0xF, v & 0xF);
            Some((r * 17) << 16 | (g * 17) << 8 | b * 17)
        }
        _ => None,
    }
}

/// [General] NumberFormat: "system" (any case; empty too) or a locale name of
/// letters, digits, _ and - (2 to 20). None: not one of these.
pub fn valid_number_format(v: &str) -> Option<String> {
    let v = v.trim();
    if v.is_empty() || v.eq_ignore_ascii_case("system") {
        Some("system".into())
    } else if (2..=20).contains(&v.len()) && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        Some(v.to_string())
    } else {
        None
    }
}

/// [General] Font: a font name Windows takes (shorter than 32 characters).
pub fn valid_font_name(v: &str) -> bool {
    v.chars().count() < 32
}

/// [General] FontSize: points 6–36.
pub const FONT_SIZE_RANGE: std::ops::RangeInclusive<i32> = 6..=36;

/// [Glyphs] LabelText: 0 = no label (None); empty or 1 = the built-in text
/// (empty); else the text.
pub fn label_text(v: &str) -> Option<String> {
    match v.trim() {
        "0" => None,
        "" | "1" => Some(String::new()),
        t => Some(t.to_string()),
    }
}

/// The value of LabelText for `label`.
pub fn label_value(label: &Option<String>) -> String {
    match label {
        None => "0".into(),
        Some(t) => t.clone(),
    }
}

pub fn parse_color(s: &str) -> Option<u32> {
    let h = s.trim().strip_prefix('#')?;
    (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten()
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub language: String,
    /// How numbers are written ([General] NumberFormat): "system" (the
    /// Windows user locale) or a locale name such as en_US, ru_RU.
    pub number_format: String,
    pub ui_theme: UiTheme,
    pub debug_log: bool,
    /// Tab shown when a file is opened (the last one used).
    pub tab: usize,
    /// Interface font of the tabs and the Info page; empty = Windows message font.
    pub ui_font: String,
    /// Points; 0 = size of the Windows message font.
    pub ui_font_size: i32,
    /// Info headings: [0] H1 title, [1] H2 sections, [2] H3 subsections.
    pub headings: [HeadingStyle; 3],
    /// Lines shown by a folded text block.
    pub fold_lines: i32,
    /// How narrow Tech Specs tables are laid out.
    pub tables_layout: TablesLayout,
    /// Glyphs tab headings: [0] H1 font name, [1] H2 table titles,
    /// [2] Label, the number of glyphs (right of H1, on its baseline;
    /// margins unused; [Glyphs] Label, LabelLightColor, LabelDarkColor).
    pub glyph_headings: [HeadingStyle; 3],
    /// Coverage tab: H1, the font name ([Coverage] H1, H1Margin, H1…Color).
    pub coverage_h1: HeadingStyle,
    /// [Glyphs] LabelText: None = no label (0); empty = the built-in
    /// "All Glyphs: %N" (empty or 1); else the text, %N = number of glyphs.
    pub glyph_label: Option<String>,
    /// With Not covered: unassigned code points (empty cells), control
    /// characters, and the controls shown even without the second key.
    pub glyph_show_reserved: bool,
    pub glyph_show_controls: bool,
    pub glyph_controls_always: Vec<u32>,
    /// Glyphs tab state ([Cache]): tables by Unicode ranges, characters of
    /// a range the font does not cover, cell size, metric lines.
    pub glyph_ranges: bool,
    pub glyph_not_covered: bool,
    pub glyph_cell: i32,
    pub glyph_metrics: bool,
    /// The side panel of the Glyphs tab is open ([Cache] GlyphPanel).
    pub glyph_panel: bool,
    /// The outline panel: nodes and handles shown ([Cache] GlyphNodes); the
    /// glyph colour, 0xRRGGBB, light and dark theme ([Glyphs]
    /// OutlineFillLightColor, OutlineFillDarkColor).
    pub glyph_nodes: bool,
    pub outline_fill: [u32; 2],
    /// Zoom of the outline panel, a share of the drawing fitted to it: the
    /// default ([Glyphs] OutlineZoom, percent) and now ([Cache] OutlineZoom).
    pub outline_zoom_default: f32,
    pub outline_zoom: f32,
    /// The outline panel: the glyph filled with the colour of the text
    /// ([Cache] GlyphFill).
    pub glyph_fill: bool,
    /// A glyph saved as a picture: about this many pixels from the
    /// ascender to the descender ([Glyphs] PictureSize: 512, 256, 128, 64,
    /// 32, 16).
    pub picture_size: u32,
    /// The hand cursors of the outline panel, SVG files: a name in the
    /// cursors folder of the plugin or a full path ([Glyphs] HandCursor,
    /// HandGrabbingCursor).
    pub hand_cursors: [String; 2],
    /// Specimen tab: headings, rows of the sample texts, text sizes.
    pub specimen: SpecimenSettings,
    pub typetester: TypetesterSettings,
    /// Coverage bars, 0xRRGGBB: [Coverage] BaseSetLightColor, BaseSetDarkColor
    /// (characters of the script itself), AllSetsLightColor, AllSetsDarkColor
    /// (characters shared with other scripts).
    pub bar_colors: [u32; 4],
    /// The 13 theme colours ([ThemeLight], [ThemeDark]; THEME_COLORS order),
    /// 0xRRGGBB.
    pub theme: [[u32; 13]; 2],
    /// Info tab: show the Checks and the Tech Specs sections ([Cache]).
    pub info_checks: bool,
    pub info_tech: bool,
    /// Coverage tab: switches and sorting ([Cache]), language data ([Coverage]).
    pub coverage: crate::coverage::State,
}

pub const GLYPH_CELL_MIN: i32 = 16;
pub const GLYPH_CELL_MAX: i32 = 128;

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: "eng".into(),
            number_format: "system".into(),
            ui_theme: UiTheme::Tc,
            debug_log: false,
            tab: TAB_INFO,
            ui_font: String::new(),
            ui_font_size: 0,
            headings: [
                HeadingStyle::new(18.0, (8, 6), 0x1A1A1A, 0xE6E6E6),
                HeadingStyle::new(11.0, (18, 8), 0x0067C0, 0x4CC2FF),
                HeadingStyle::new(9.0, (10, 4), 0x1A1A1A, 0xE6E6E6),
            ],
            fold_lines: 2,
            tables_layout: TablesLayout::Default,
            coverage_h1: HeadingStyle::new(18.0, (12, 10), 0x1A1A1A, 0xE6E6E6),
            glyph_headings: [
                HeadingStyle::new(18.0, (8, 6), 0x1A1A1A, 0xE6E6E6),
                HeadingStyle { variant: Variant::SmallCaps, weight: 700, ..HeadingStyle::new(10.0, (6, 8), 0x1A1A1A, 0xE6E6E6) },
                HeadingStyle { weight: 400, ..HeadingStyle::new(11.0, (0, 0), 0x5C5C5C, 0xA6A6A6) },
            ],
            glyph_label: Some(String::new()),
            glyph_show_reserved: false,
            glyph_show_controls: false,
            glyph_controls_always: Vec::new(),
            glyph_ranges: false,
            glyph_not_covered: false,
            glyph_cell: 36,
            glyph_metrics: true,
            glyph_nodes: true,
            glyph_panel: true,
            outline_fill: OUTLINE_FILL,
            outline_zoom_default: OUTLINE_ZOOM,
            outline_zoom: OUTLINE_ZOOM,
            glyph_fill: false,
            picture_size: PICTURE_SIZE,
            hand_cursors: [HAND_CURSORS[0].to_string(), HAND_CURSORS[1].to_string()],
            specimen: SpecimenSettings::default(),
            typetester: TypetesterSettings::default(),
            bar_colors: BAR_COLORS,
            theme: default_theme(),
            info_checks: true,
            info_tech: true,
            coverage: crate::coverage::State::default(),
        }
    }
}

impl Settings {
    pub fn from_lookup(get: impl Fn(&str, &str) -> Option<String>) -> Settings {
        // [General] was [Preferences] before 0.8.1: a key not in [General] is
        // read from the old section.
        let raw = |sec: &str, key: &str| get(sec, key).or_else(|| if sec == SEC_PREFS { get(SEC_PREFS_OLD, key) } else { None }).map(|v| v.trim().to_string());
        let get = |sec: &str, key: &str| raw(sec, key).filter(|v| !v.is_empty());
        let int = |sec: &str, key: &str, min: i32, max: i32| -> Option<i32> {
            get(sec, key).and_then(|v| v.parse::<i32>().ok()).filter(|v| (min..=max).contains(v))
        };
        let mut s = Settings::default();
        if let Some(v) = get(SEC_PREFS, "NumberFormat").and_then(|v| valid_number_format(&v)) {
            s.number_format = v;
        }
        if let Some(code) = get(SEC_PREFS, "Language").and_then(|v| crate::i18n::valid_code(&v)) {
            s.language = code;
        }
        if let Some(t) = get(SEC_PREFS, "UITheme").and_then(|v| UiTheme::parse(&v)) {
            s.ui_theme = t;
        }
        s.debug_log = int(SEC_PREFS, "DebugLog", 0, 1) == Some(1);
        if let Some(f) = get(SEC_PREFS, "Font").filter(|v| valid_font_name(v)) {
            s.ui_font = f;
        }
        if let Some(v) = int(SEC_PREFS, "FontSize", *FONT_SIZE_RANGE.start(), *FONT_SIZE_RANGE.end()) {
            s.ui_font_size = v;
        }
        let headings = |sec: &str, hs: &mut [HeadingStyle]| {
            for (i, h) in hs.iter_mut().enumerate() {
                let k = format!("H{}", i + 1);
                if let Some(v) = get(sec, &k) {
                    h.apply(&v);
                }
                if let Some(v) = get(sec, &format!("{k}Margin")) {
                    h.apply_margin(&v);
                }
                if let Some(c) = get(sec, &format!("{k}LightColor")).and_then(|v| parse_color(&v)) {
                    h.light = c;
                }
                if let Some(c) = get(sec, &format!("{k}DarkColor")).and_then(|v| parse_color(&v)) {
                    h.dark = c;
                }
            }
        };
        headings(SEC_INFO, &mut s.headings);
        headings(SEC_GLYPHS, &mut s.glyph_headings[..2]);
        // The label: Label… keys (H3… before 0.8.3).
        {
            let l = &mut s.glyph_headings[2];
            if let Some(v) = get(SEC_GLYPHS, "Label").or_else(|| get(SEC_GLYPHS, "H3")) {
                l.apply(&v);
            }
            for (k, old, c) in [("LabelLightColor", "H3LightColor", &mut l.light), ("LabelDarkColor", "H3DarkColor", &mut l.dark)] {
                if let Some(v) = get(SEC_GLYPHS, k).or_else(|| get(SEC_GLYPHS, old)).and_then(|v| parse_color(&v)) {
                    *c = v;
                }
            }
        }
        headings(SEC_COVERAGE, std::slice::from_mut(&mut s.coverage_h1));
        {
            let sp = &mut s.specimen;
            let mut hs = [sp.h1.clone(), sp.h2.clone()];
            headings(SEC_SPECIMEN, &mut hs);
            [sp.h1, sp.h2] = hs;
            if let Some(v) = get(SEC_SPECIMEN, "SH") {
                sp.sh.apply(&v);
            }
            for (k, c) in [("SHLightColor", &mut sp.sh.light), ("SHDarkColor", &mut sp.sh.dark)] {
                if let Some(v) = get(SEC_SPECIMEN, k).and_then(|v| parse_color(&v)) {
                    *c = v;
                }
            }
            for (i, k) in ["H2LightBackColor", "H2DarkBackColor"].iter().enumerate() {
                sp.h2_back[i] = get(SEC_SPECIMEN, k).and_then(|v| parse_color(&v));
            }
            if let Some(v) = int(SEC_SPECIMEN, "H2Border", 0, 1) {
                sp.h2_border = v == 1;
            }
            if let Some(v) = int(SEC_SPECIMEN, "SHMarginBottom", 0, 200) {
                sp.sh_margin_bottom = v;
            }
            if let Some(v) = get(SEC_SPECIMEN, "CharMap") {
                sp.charmap = crate::specimen::with_min(crate::specimen::parse_rows(&v), crate::specimen::CHARMAP_MIN);
            }
            if let Some(v) = get(SEC_SPECIMEN, "Pangrams") {
                sp.pangrams = crate::specimen::with_min(crate::specimen::parse_rows(&v), crate::specimen::PANGRAMS_MIN);
            }
            if let Some(v) = int(SEC_CACHE, "SpecimenSize", SPECIMEN_SIZE_MIN, SPECIMEN_SIZE_MAX) {
                sp.size = v;
            }
            let custom_ok = |v: &i32| *v == 0 || *v >= SPECIMEN_SIZE_MIN;
            if let Some(v) = int(SEC_SPECIMEN, "SpecimenSize", SPECIMEN_SIZE_MIN, SPECIMEN_SIZE_MAX) {
                (sp.size, sp.size_default) = (v, v);
            }
            if let Some(v) = int(SEC_SPECIMEN, "CustomTextSize", 0, SPECIMEN_SIZE_MAX).filter(custom_ok) {
                (sp.custom_size, sp.custom_default) = (v, v);
            }
            if let Some(v) = int(SEC_CACHE, "SpecimenSize", SPECIMEN_SIZE_MIN, SPECIMEN_SIZE_MAX) {
                sp.size = v;
            }
            if let Some(v) = int(SEC_CACHE, "CustomTextSize", 0, SPECIMEN_SIZE_MAX).filter(custom_ok) {
                sp.custom_size = v;
            }
            if let Some(v) = int(SEC_CACHE, "SpecimenAxes", 0, 1) {
                sp.axes_open = v == 1;
            }
            match int(SEC_SPECIMEN, "Custom", 0, 9999) {
                // 0: the text edited in place, if [Cache] has it.
                Some(0) => {
                    sp.custom_own = get(SEC_CACHE, "CustomText")
                        .and_then(|v| crate::specimen::base64_decode(&v))
                        .map(|b| String::from_utf8_lossy(&b).into_owned())
                        .filter(|t| !t.trim().is_empty());
                }
                Some(v) => sp.custom = v as usize - 1,
                None => {}
            }
            match get(SEC_SPECIMEN, "NotDef").map(|v| v.to_ascii_lowercase()).as_deref() {
                Some("font") => sp.notdef = NotDef::Font,
                Some("box") => sp.notdef = NotDef::Box,
                _ => {}
            }
        }
        {
            let t = &mut s.typetester;
            if let Some(v) = int(SEC_TYPETESTER, "Text", 1, 9999) {
                t.text = v as usize - 1;
            }
            // Factory values ([Typetester]), then the values of now ([Cache]).
            let read_look = |look: &mut TypetesterLook, sec: &str, prefix: &str| {
                if let Some(v) = get(sec, &format!("{prefix}Align")).and_then(|v| crate::specimen::Align::parse(&v)) {
                    look.align = v;
                }
                for (key, v, (lo, hi, _)) in [("Size", &mut look.size, TYPETESTER_SIZE), ("Leading", &mut look.leading, TYPETESTER_LEADING), ("Tracking", &mut look.tracking, TYPETESTER_TRACKING)] {
                    if let Some(n) = int(sec, &format!("{prefix}{key}"), lo, hi) {
                        *v = n;
                    }
                }
                for (key, v, (lo, hi, _)) in [("Indent", &mut look.indent, TYPETESTER_INDENT), ("SpaceAfter", &mut look.space, TYPETESTER_SPACE)] {
                    if let Some(n) = get(sec, &format!("{prefix}{key}")).and_then(|v| v.replace(',', ".").parse::<f32>().ok()).filter(|n| (lo..=hi).contains(n)) {
                        *v = (n * 10.0).round() / 10.0;
                    }
                }
            };
            read_look(&mut t.default, SEC_TYPETESTER, "");
            t.look = t.default;
            read_look(&mut t.look, SEC_CACHE, "Typetester");
            if let Some(v) = int(SEC_CACHE, "TypetesterFeatures", 0, 1) {
                t.features = v == 1;
            }
        }
        let flag = |k: &str| int(SEC_CACHE, k, 0, 1).map(|v| v == 1);
        if let Some(v) = flag("GlyphRanges") {
            s.glyph_ranges = v;
        }
        if let Some(v) = flag("GlyphNotCovered") {
            s.glyph_not_covered = v;
        }
        if let Some(v) = flag("GlyphMetrics") {
            s.glyph_metrics = v;
        }
        if let Some(v) = flag("GlyphNodes") {
            s.glyph_nodes = v;
        }
        if let Some(v) = flag("GlyphPanel") {
            s.glyph_panel = v;
        }
        if let Some(v) = flag("GlyphFill") {
            s.glyph_fill = v;
        }
        if let Some(v) = get(SEC_GLYPHS, "PictureSize").and_then(|v| v.trim().trim_end_matches("px").trim().parse::<u32>().ok()) {
            if PICTURE_SIZES.contains(&v) {
                s.picture_size = v;
            }
        }
        for (i, key) in ["HandCursor", "HandGrabbingCursor"].iter().enumerate() {
            if let Some(v) = get(SEC_GLYPHS, key) {
                s.hand_cursors[i] = v.trim().trim_matches('"').to_string();
            }
        }
        let zoom = |sec: &str| get(sec, "OutlineZoom").and_then(|v| v.trim_end_matches('%').trim().replace(',', ".").parse::<f32>().ok()).filter(|v| (5.0..=6400.0).contains(v)).map(|v| v / 100.0);
        if let Some(z) = zoom(SEC_GLYPHS) {
            (s.outline_zoom_default, s.outline_zoom) = (z, z);
        }
        if let Some(z) = zoom(SEC_CACHE) {
            s.outline_zoom = z;
        }
        for (i, key) in ["OutlineFillLightColor", "OutlineFillDarkColor"].iter().enumerate() {
            if let Some(c) = get(SEC_GLYPHS, key).and_then(|v| parse_color(&v)) {
                s.outline_fill[i] = c;
            }
        }
        if let Some(v) = flag("InfoChecks") {
            s.info_checks = v;
        }
        if let Some(v) = flag("InfoTechSpecs") {
            s.info_tech = v;
        }
        if let Some(v) = int(SEC_CACHE, "GlyphCellSize", GLYPH_CELL_MIN, GLYPH_CELL_MAX) {
            s.glyph_cell = v;
        }
        for (i, (sec, key)) in COVERAGE_KEYS.iter().enumerate() {
            if let Some(v) = int(sec, key, 0, 1) {
                s.coverage.set(i, v == 1);
            }
        }
        for (t, sec) in SEC_THEMES.iter().enumerate() {
            for (i, (key, ..)) in THEME_COLORS.iter().enumerate() {
                if let Some(c) = get(sec, key).and_then(|v| parse_color(&v)) {
                    s.theme[t][i] = c;
                }
            }
        }
        for (i, key) in BAR_COLOR_KEYS.iter().enumerate() {
            if let Some(c) = get(SEC_COVERAGE, key).and_then(|v| parse_color(&v)) {
                s.bar_colors[i] = c;
            }
        }
        if let Some(v) = get(SEC_CACHE, "CoverageSource") {
            s.coverage.source = if v.eq_ignore_ascii_case("unicode") { crate::coverage::Source::Unicode } else { crate::coverage::Source::Hyperglot };
        }
        if let Some(v) = get(SEC_CACHE, "CoverageScriptSort").and_then(|v| crate::coverage::Sort::parse(&v)) {
            s.coverage.scripts = v;
        }
        if let Some(v) = get(SEC_CACHE, "CoverageLangSort").and_then(|v| crate::coverage::Sort::parse(&v)) {
            s.coverage.langs = v;
        }
        if let Some(v) = get(SEC_CACHE, "CoverageBlockSort").and_then(|v| crate::coverage::Sort::parse(&v)) {
            s.coverage.blocks = v;
        }
        if let Some(v) = int(SEC_COVERAGE, "BlockColumnWidth", crate::coverage::BLOCK_WIDTH_MIN as i32, crate::coverage::BLOCK_WIDTH_MAX as i32) {
            s.coverage.block_width = v as u32;
        }
        if let Some(v) = int(SEC_COVERAGE, "SubblockColumnWidth", crate::coverage::BLOCK_WIDTH_MIN as i32, crate::coverage::BLOCK_WIDTH_MAX as i32) {
            s.coverage.sub_width = v as u32;
        }
        s.glyph_label = match raw(SEC_GLYPHS, "LabelText") {
            Some(v) => label_text(&v),
            // H3Text before 0.8.3: empty = no label.
            None => match raw(SEC_GLYPHS, "H3Text") {
                Some(v) if v.is_empty() => None,
                Some(v) => label_text(&v),
                None => Some(String::new()),
            },
        };
        s.glyph_show_reserved = int(SEC_GLYPHS, "ShowReserved", 0, 1) == Some(1);
        s.glyph_show_controls = int(SEC_GLYPHS, "ShowControls", 0, 1) == Some(1);
        if let Some(v) = get(SEC_GLYPHS, "AlwaysShowControls") {
            s.glyph_controls_always = parse_code_points(&v);
        }
        if let Some(v) = int(SEC_INFO, "FoldLines", 1, 20) {
            s.fold_lines = v;
        }
        if let Some(v) = get(SEC_INFO, "TablesLayout").and_then(|v| TablesLayout::parse(&v)) {
            s.tables_layout = v;
        }
        if let Some(t) = get(SEC_CACHE, KEY_TAB).and_then(|v| tab_index(&v)) {
            s.tab = t;
        }
        s
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn code_points_round_trip() {
        let v = parse_code_points("0009, 000A, 000D, 001C-001F");
        assert_eq!(code_points_text(&v), "0009, 000A, 000D, 001C-001F");
        assert_eq!(code_points_text(&[0x41, 0x42, 0x10FFFF]), "0041, 0042, 10FFFF");
        assert_eq!(code_points_text(&[]), "");
        for t in TablesLayout::ALL {
            assert_eq!(TablesLayout::parse(t.to_text()), Some(t));
        }
    }

    #[test]
    fn colour_codes() {
        assert_eq!(parse_hex("#1a2B3c"), Some(0x1A2B3C));
        assert_eq!(parse_hex(" 1A2B3C "), Some(0x1A2B3C));
        assert_eq!(parse_hex("#fa0"), Some(0xFFAA00));
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#GG0000"), None);
        assert_eq!(hex(0x0067C0), "#0067C0");
    }

    #[test]
    fn general_and_old_preferences() {
        let ini = IniFile::parse("[Preferences]\nUITheme=dark\nLanguage=rus\n[General]\nLanguage=deu\n");
        let s = Settings::from_lookup(|a, b| ini.get_raw(a, b));
        assert_eq!((s.ui_theme, s.language.as_str()), (UiTheme::Dark, "deu"), "[General] first, then [Preferences]");
    }

    #[test]
    fn heading_text_round_trip() {
        for v in ["Segoe UI, 18, semibold, normal", "Arial, 10.5, 200, small-caps", "Georgia, 12, black, all-small-caps"] {
            let mut h = SpecimenSettings::default().h1;
            h.apply(v);
            assert_eq!(h.to_text(), v);
        }
        let mut h = SpecimenSettings::default().h2;
        h.apply_margin(&h.margin_text());
        assert_eq!(h.margin, (18, 8));
    }

    #[test]
    fn theme_colours() {
        let ini = IniFile::parse("[ThemeLight]\nAccent=#112233\nBack=nonsense\n[ThemeDark]\nCaution=#445566\n");
        let s = Settings::from_lookup(|a, b| ini.get_raw(a, b));
        let mut want = default_theme();
        want[0][7] = 0x112233;
        want[1][12] = 0x445566;
        assert_eq!(s.theme, want);
    }

    use super::*;
    use crate::inifile::IniFile;

    #[test]
    fn defaults_and_values() {
        let s = Settings::from_lookup(|_, _| None);
        assert_eq!(s.tab, TAB_INFO);
        assert_eq!(s.headings[0].size, 18.0);
        let ini = IniFile::parse("[Preferences]\nUITheme=dark\nLanguage=RUS\nFontSize=500\n[Info]\nH1=Georgia, 24.5\nH2=, , bold, small-caps\nH2Margin=30\nH3DarkColor=#ff8800\nTablesLayout=dense\n[Cache]\nTab=Typetester\n");
        let s = Settings::from_lookup(|a, b| ini.get_raw(a, b));
        assert_eq!(s.ui_theme, UiTheme::Dark);
        assert_eq!(s.language, "rus");
        assert_eq!(s.ui_font_size, 0, "out of range: default");
        assert_eq!((s.headings[0].face.as_str(), s.headings[0].size, s.headings[0].weight), ("Georgia", 24.5, 600));
        assert_eq!((s.headings[1].face.as_str(), s.headings[1].weight, s.headings[1].variant), ("Segoe UI", 700, Variant::SmallCaps));
        assert_eq!(s.headings[1].margin, (30, 8));
        assert_eq!(s.headings[2].dark, 0xFF8800);
        assert_eq!(s.tables_layout, TablesLayout::Dense);
        assert_eq!(s.tab, TAB_TYPETESTER);
        assert_eq!(s.glyph_label.as_deref(), Some(""));
        let ini = IniFile::parse("[Glyphs]\nH3Text=\nH3DarkColor=#102030\nShowControls=1\nAlwaysShowControls=0009, U+000A, 001C-001E, zz\n");
        let s = Settings::from_lookup(|a, b| ini.get_raw(a, b));
        assert_eq!(s.glyph_label, None, "old H3Text empty: no label");
        assert_eq!(s.glyph_headings[2].dark, 0x102030, "old H3 keys still read");
        for (v, want) in [("0", None), ("", Some("")), ("1", Some("")), ("Glyphs: %N", Some("Glyphs: %N"))] {
            let ini = IniFile::parse(&format!("[Glyphs]\nLabelText={v}\nH3Text=\nLabel=, 12\n"));
            let s = Settings::from_lookup(|a, b| ini.get_raw(a, b));
            assert_eq!(s.glyph_label.as_deref(), want, "LabelText={v}");
            assert_eq!(label_value(&s.glyph_label), if v == "1" { "" } else { v });
            assert_eq!(s.glyph_headings[2].size, 12.0);
        }
        assert!(s.glyph_show_controls && !s.glyph_show_reserved);
        assert_eq!(s.glyph_controls_always, [0x09, 0x0A, 0x1C, 0x1D, 0x1E]);
        assert_eq!(s.coverage, crate::coverage::State::default());
        let ini = IniFile::parse(
            "[Cache]\nCoverageHistorical=1\nCoverageAllSets=1\nCoverageUnsupportedLangs=0\nCoverageScriptSort=name-up\nCoverageSource=Unicode\n[Coverage]\nShowDraft=0\n",
        );
        let c = Settings::from_lookup(|a, b| ini.get_raw(a, b)).coverage;
        assert!(c.options.historical && c.options.all_sets && !c.options.secondary && !c.unsupported_langs);
        assert!(!c.options.draft && c.options.preliminary && c.options.verified);
        assert_eq!(c.source, crate::coverage::Source::Unicode);
        let ini = IniFile::parse("[Specimen]\nCharMap=4,5\nPangrams=\nH2=Georgia, 14\nH2DarkBackColor=#202830\nH2Border=0\nCustom=3\nNotDef=Box\n[Cache]\nSpecimenSize=48\nCustomTextSize=0\n");
        let sp = Settings::from_lookup(|a, b| ini.get_raw(a, b)).specimen;
        assert_eq!((sp.charmap, sp.pangrams, sp.size, sp.custom_size, sp.custom, sp.notdef), (vec![3, 4, 2], vec![0], 48, 0, 2, NotDef::Box));
        let own = crate::specimen::base64_encode("Two\nlines\twith a tab".as_bytes());
        let ini = IniFile::parse(&format!("[Specimen]\nCustom=0\n[Cache]\nCustomText={own}\n"));
        assert_eq!(Settings::from_lookup(|a, b| ini.get_raw(a, b)).specimen.custom_own.as_deref(), Some("Two\nlines\twith a tab"));
        let ini = IniFile::parse(&format!("[Specimen]\nCustom=2\n[Cache]\nCustomText={own}\n"));
        let sp2 = Settings::from_lookup(|a, b| ini.get_raw(a, b)).specimen;
        assert_eq!((sp2.custom, sp2.custom_own), (1, None), "a heading chosen: the cache text is not used");
        let ini = IniFile::parse(
            "[Cache]\nCustomTextSize=5\nTypetesterAlign=justify\nTypetesterSize=30\nTypetesterLeading=999\nTypetesterIndent=1,46\nTypetesterSpaceAfter=x\nTypetesterFeatures=0\n[Typetester]\nText=2\nLeading=120\nAlign=right\nSpaceAfter=1\n[Specimen]\nSpecimenSize=24\nCustomTextSize=0\n",
        );
        let s = Settings::from_lookup(|a, b| ini.get_raw(a, b));
        assert_eq!((s.specimen.size, s.specimen.size_default, s.specimen.custom_size, s.specimen.custom_default), (24, 24, 0, 0), "5: out of range");
        let (t, l) = (&s.typetester, &s.typetester.look);
        assert_eq!((t.text, l.align, l.size, l.leading, l.indent, l.space, t.features), (1, crate::specimen::Align::Justify, 30, 120, 1.5, 1.0, false));
        assert_eq!((t.default.align, t.default.leading, t.default.size), (crate::specimen::Align::Right, 120, TYPETESTER_SIZE.2));
        assert_eq!((sp.h2.face.as_str(), sp.h2.size, sp.h2_back, sp.h2_border), ("Georgia", 14.0, [None, Some(0x202830)], false));
        let ini = IniFile::parse("[Coverage]\nAllSetsDarkColor=#123456\nBaseSetLightColor=bad\n");
        let s = Settings::from_lookup(|a, b| ini.get_raw(a, b));
        assert_eq!(s.bar_colors, [0x0067C0, 0x4CC2FF, 0x91A3B0, 0x123456]);
        assert_eq!((c.scripts.to_text().as_str(), c.langs.to_text().as_str()), ("name-up", "coverage-down,name-down"));
    }

    /// The shipped sample has every key the plugin reads, with valid values.
    #[test]
    fn sample_ini_parses() {
        let text = include_str!("../FontLister.sample.ini");
        let ini = IniFile::parse(text);
        let s = Settings::from_lookup(|a, b| ini.get_raw(a, b));
        assert_eq!(s.ui_theme, UiTheme::Tc);
        assert_eq!(s.language, "eng");
        assert_eq!(s.headings, Settings::default().headings, "sample = defaults");
        assert_eq!(s.tables_layout, TablesLayout::Default);
        assert_eq!(s.glyph_headings, Settings::default().glyph_headings, "sample = defaults");
        assert_eq!((s.glyph_ranges, s.glyph_not_covered, s.glyph_cell, s.glyph_metrics, s.glyph_nodes), (false, false, 36, true, true));
        assert_eq!(s.outline_fill, OUTLINE_FILL, "sample = defaults");
        assert_eq!((s.outline_zoom_default, s.outline_zoom), (OUTLINE_ZOOM, OUTLINE_ZOOM), "sample = defaults");
        assert_eq!((s.glyph_fill, s.picture_size), (false, PICTURE_SIZE), "sample = defaults");
        assert_eq!(s.hand_cursors, Settings::default().hand_cursors, "sample = defaults");
        let ini = IniFile::parse("[Glyphs]\nPictureSize=128\nHandCursor=volantes-white-handopen.svg\n[Cache]\nGlyphFill=1\n");
        let p = Settings::from_lookup(|a, b| ini.get_raw(a, b));
        assert_eq!((p.picture_size, p.glyph_fill, p.hand_cursors[0].as_str(), p.hand_cursors[1].as_str()), (128, true, "volantes-white-handopen.svg", HAND_CURSORS[1]));
        let ini = IniFile::parse("[Glyphs]\nPictureSize=100\n");
        assert_eq!(Settings::from_lookup(|a, b| ini.get_raw(a, b)).picture_size, PICTURE_SIZE, "not one of the sizes");
        let ini = IniFile::parse("[Glyphs]\nOutlineZoom=80\n[Cache]\nOutlineZoom=125.5\n");
        let z = Settings::from_lookup(|a, b| ini.get_raw(a, b));
        assert_eq!((z.outline_zoom_default, z.outline_zoom), (0.8, 1.255));
        assert_eq!(s.glyph_label.as_deref(), Some(""));
        assert!(!s.glyph_show_reserved && !s.glyph_show_controls && s.glyph_controls_always.is_empty());
        assert_eq!(s.coverage, crate::coverage::State::default(), "sample = defaults");
        assert_eq!(s.bar_colors, BAR_COLORS, "sample = defaults");
        assert_eq!(s.theme, default_theme(), "sample = defaults");
        for sec in SEC_THEMES {
            assert!(text.contains(&format!("\n[{sec}]")), "{sec}");
        }
        for (key, ..) in THEME_COLORS {
            assert_eq!(text.matches(&format!("\n{key}=#")).count(), 2, "{key} in both themes");
        }
        assert_eq!(s.specimen, SpecimenSettings::default(), "sample = defaults");
        assert_eq!(s.typetester, TypetesterSettings::default(), "sample = defaults");
        assert_eq!(s.tab, TAB_INFO);
        for key in ["UITheme", "Language", "NumberFormat", "Font", "FontSize", "DebugLog"] {
            assert!(text.contains(&format!("\n{key}=")), "{key}");
        }
    }

    #[test]
    fn weights_of_windows() {
        // Segoe UI: Light, Semilight, Regular, Semibold, Bold, Black.
        let have = [300, 350, 400, 600, 700, 900];
        let pick = |w| nearest_weight(w, &have).unwrap();
        assert_eq!([pick(100), pick(200), pick(300), pick(400), pick(500), pick(600), pick(700), pick(800), pick(900)], [300, 300, 300, 400, 400, 600, 700, 900, 900]);
        assert_eq!(nearest_weight(450, &[300, 500, 700]), Some(500));
        assert_eq!(nearest_weight(500, &[600, 700]), Some(600));
        assert_eq!(nearest_weight(700, &[400]), Some(400));
        assert_eq!(nearest_weight(400, &[]), None);
        assert!(is_weight_family("Segoe UI", "Segoe UI Light"));
        assert!(is_weight_family("segoe ui", "Segoe UI Semibold"));
        assert!(is_weight_family("Arial", "Arial Black"));
        assert!(is_weight_family("Source Sans", "Source Sans Extra Light"));
        assert!(!is_weight_family("Segoe UI", "Segoe UI Emoji"));
        assert!(!is_weight_family("Segoe UI", "Segoe UI"));
        assert!(!is_weight_family("Arial", "Arial Narrow"));
        assert!(!is_weight_family("Arial", "ArialBlack"));
    }
}
