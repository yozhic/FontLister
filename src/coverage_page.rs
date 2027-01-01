//! The Coverage tab: the font name with the Hyperglot | Unicode buttons; the
//! summary (Hyperglot: with the check boxes of what counts); the list of
//! scripts with the lists of their languages, or of Unicode blocks with
//! their subblocks; the filter row; the tool bar; the panel of one language
//! or block over them, like a window. Numbers come from `coverage.rs`
//! (Hyperglot data, shaping by `shaping.rs`) and `blocks.rs` (Unicode).
//! Draws only through `gdi`, `widgets` and `Canvas`.

use std::collections::{HashMap, HashSet};

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::blocks::{self, BlockRow};
use crate::coverage::{self, CharSet, Column, Dir, LangRow, LangStatus, OrthStatus, Report, ScriptRow, Set, Shaper, Shaping, Sort, Source, State, db};
use crate::gdi::{self, Canvas, Palette, draw_text, fill, in_rect, line_height, make_font, rect, scale, text_height, text_width, with_font};
use crate::i18n::{tr, trf};
use crate::icons;
use crate::render::Glyphs;
use crate::shaping::FontShaper;
use crate::unicode::ucd;
use crate::widgets::{self, Segmented};

/// The private use areas.
const PUA: [(u32, u32); 3] = [(0xE000, 0xF8FF), (0xF0000, 0xFFFFD), (0x100000, 0x10FFFD)];

/// A share in percent: "37%", "2.5%", "<0.1%".
fn share(n: usize, total: usize) -> String {
    let v = n as f64 * 100.0 / total.max(1) as f64;
    match v {
        _ if n == 0 => "0%".to_string(),
        v if v < 0.1 => coverage::decimal_text("<0.1%"),
        v if v < 10.0 => coverage::decimal_text(&format!("{v:.1}%")),
        v if v > 99.0 && n < total => "99%".to_string(),
        v => format!("{}%", v.round()),
    }
}

/// The check boxes of the summary, two columns of three: (flag, label).
const CHECKS: [(usize, &str); 6] = [
    (coverage::HISTORICAL, "IncHistorical"),
    (coverage::CONSTRUCTED, "IncConstructed"),
    (coverage::SECONDARY, "IncSecondary"),
    (coverage::VERIFIED, "IncVerified"),
    (coverage::PRELIMINARY, "IncPreliminary"),
    (coverage::DRAFT, "IncDraft"),
];

/// The switches of the tool bar: (flag, label).
const SWITCHES: [(usize, &str); 1] = [(coverage::UNSUPPORTED_LANGS, "UnsupportedLangs")];
/// Unicode: the switches of the tool bar.
const USWITCHES: [(usize, &str); 1] = [(coverage::UNSUPPORTED_BLOCKS, "UnsupportedBlocks")];

/// Longest list of failed items the panel shows.
const MAX_ITEMS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Script(usize),
    /// Column heads of the languages of a script.
    Head(usize),
    Lang(usize, usize),
    /// Unicode: a block, the column heads of its subblocks, a subblock.
    Block(usize),
    SubHead(usize),
    Sub(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    None,
    /// A column head: of the languages (true) or of the scripts.
    Head(bool, Column),
    Row(usize),
    /// The bar of a row (a tooltip with its numbers).
    Bar(usize),
    /// The button on the left of a language row.
    Open(usize),
    Badge(usize),
    Shaping(usize),
    /// A check box of the summary or a switch of the tool bar: its flag.
    Flag(usize),
    /// Hyperglot | Unicode.
    Source(usize),
    /// Character sets: Base | All.
    Sets(usize),
    /// The close cross of the panel.
    Close,
    PanelBar,
    Cell(usize, usize),
    /// A web address: part of the panel, link.
    Link(usize, usize),
    /// The warning sign of the summary.
    Warn,
    Clear,
}

/// What the viewer does after a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// Lay out again (rows, scroll bar, filter field).
    Relayout,
    /// Empty the filter field.
    ClearFilter,
    /// Open a web address.
    OpenUrl(String),
}

/// Fonts of the interface (owned by the viewer).
#[derive(Clone, Copy)]
pub struct PageFonts {
    pub ui: HFONT,
    pub bold: HFONT,
    /// Underlined: web addresses.
    pub link: HFONT,
    /// Font name ([Coverage] H1), its colour (COLORREF) and margins
    /// (pixels at 100 %: above it, from it to the line).
    pub h1: HFONT,
    pub h1_color: u32,
    pub h1_margin: (i32, i32),
}

/// Fonts of the tab itself.
struct OwnFonts {
    /// Characters the font lacks, in the cells.
    cell: HFONT,
    /// Ⓥ Ⓟ Ⓓ.
    badge: HFONT,
    /// Codes under the cells.
    code: HFONT,
    /// The S of the shaping sign.
    sign: HFONT,
    /// Numbers of the summary.
    num: HFONT,
    /// Name of the language in the panel.
    title: HFONT,
    /// Notes of the subblocks.
    italic: HFONT,
    /// Unicode: the heads of the summary columns.
    semi: HFONT,
}

enum Part {
    /// Columns of (label, value) rows; the label column width.
    Facts(Vec<Vec<(String, String)>>),
    /// (label, value) rows under the first column of the facts.
    Pairs(Vec<(String, String)>),
    /// The bar: percent, the own and the shared parts.
    Bar(u32, (u32, u32)),
    Heading(String, String),
    Text(String),
    /// A note in italics (of a subblock).
    Note(String),
    /// (label, runs): runs of text, numbers (true) in the large font.
    Figures(Vec<(String, Vec<(String, bool)>)>),
    /// Text with web addresses as links, laid out by `rich_layout`; a
    /// bullet before it (Sources).
    Rich(Rich),
    Cells(Vec<u32>),
}

/// Laid-out text: runs (x, line, text, link), the links, the lines.
struct Rich {
    bullet: bool,
    dim: bool,
    /// (x, line, width, text, link).
    runs: Vec<(i32, i32, i32, String, Option<usize>)>,
    links: Vec<String>,
    lines: i32,
    line_h: i32,
}

/// Opening or closing of the panel.
struct Anim {
    opening: bool,
    start: std::time::Instant,
    /// Closing: the panel as it was, its places and scroll offset.
    closing: Option<(Panel, PanelGeo, i32)>,
}

const OPEN_MS: f32 = 180.0;
const CLOSE_MS: f32 = 140.0;

enum PanelKind {
    Lang { script: String, row: LangRow },
    Block(BlockRow),
}

struct Panel {
    kind: PanelKind,
    /// A block opened from a subblock: the part of its heading (lit), and
    /// whether the panel still has to scroll to it.
    mark: Option<usize>,
    mark_scroll: bool,
    /// (y, height, part), body coordinates (0 = top of the content).
    parts: Vec<(i32, i32, Part)>,
}

/// Places of the panel, window coordinates.
#[derive(Clone, Copy)]
struct PanelGeo {
    frame: RECT,
    title: RECT,
    close: RECT,
    /// The scrolling area (under the title line, inside the frame).
    body: RECT,
    /// Left and right edges of the content.
    left: i32,
    right: i32,
    /// x of the values of the first column (labels before it).
    value_x: i32,
}

/// Places computed by `layout`, window coordinates.
#[derive(Clone, Copy)]
struct Geo {
    /// The bottom of the tab bar: the top of the page.
    top: i32,
    title: RECT,
    source: Segmented,
    /// The line under the font name.
    line_y: i32,
    /// Summary: rows, first column (label x, value x), "Include:".
    sum_rows: [i32; 3],
    sum_row_h: i32,
    sum_value_x: i32,
    include: RECT,
    /// The warning sign after "Covered by font" (languages that fail shaping).
    warn: Option<RECT>,
    checks: [RECT; CHECKS.len()],
    /// Column heads of the scripts.
    head: RECT,
    list: RECT,
    /// The filter row and the left edge of its funnel.
    filter: RECT,
    funnel_x: i32,
    toolbar: RECT,
    switches: [RECT; SWITCHES.len()],
    sets_label: RECT,
    sets: Segmented,
    panel: Option<PanelGeo>,
    /// Hyperglot with a Unicode map: its summary, list and tool bar.
    hyperglot: bool,
    /// A Unicode map: everything under the line works (Hyperglot or Unicode).
    listing: bool,
    /// Unicode: the second and third columns of the summary (label x, value
    /// x, first row; the third under the head of the second).
    u_col2: (i32, i32, i32),
    u_col3: (i32, i32, i32),
    ublock: UCols,
    usub: Cols,
    /// The space between a name and its bar.
    gap: i32,
    /// Right edge of the rows.
    right: i32,
    row_h: i32,
    line_h: i32,
    script: Cols,
    lang: Cols,
}

/// Columns of a block row: the chevron, Start, Block, the bar and percent,
/// Chars.
#[derive(Clone, Copy, Default)]
struct UCols {
    start: i32,
    name: i32,
    name_end: i32,
    bar: i32,
    bar_end: i32,
    percent_end: i32,
    chars_end: i32,
}

#[derive(Clone, Copy, Default)]
struct Cols {
    name: i32,
    bar: i32,
    bar_end: i32,
    percent_end: i32,
    count_end: i32,
}

pub struct CoverageView {
    chars: Option<CharSet>,
    shaper: Option<FontShaper>,
    /// The font has no Unicode character map.
    no_map: bool,
    /// Character sets: All (when counted).
    all_sets: bool,
    report: Report,
    shown: Vec<(ScriptRow, bool)>,
    rows: Vec<Row>,
    open: HashSet<String>,
    /// Scripts opened by the filter and closed by hand.
    closed: HashSet<String>,
    filter: String,
    panel: Option<Panel>,
    top: i32,
    panel_top: i32,
    height: i32,
    pub hover: Hover,
    sel: Option<Row>,
    geo: Option<Geo>,
    fonts: Option<OwnFonts>,
    /// Widths of the language names in the list (for the badges).
    name_w: HashMap<usize, i32>,
    /// Animate the panel (the Windows setting of animation in windows).
    pub animate: bool,
    anim: Option<Anim>,
    /// Unicode: the list shows blocks; the blocks for the font (sorted),
    /// those the filter leaves (and whether it opens them), blocks opened
    /// by hand and those the filter opened and closed by hand (by start).
    unicode: bool,
    ureport: Vec<BlockRow>,
    ushown: Vec<(BlockRow, bool)>,
    uopen: HashSet<u32>,
    uclosed: HashSet<u32>,
    /// Widths of block names (by block) and subblock names (block, subblock).
    uname_w: HashMap<(usize, usize), i32>,
    /// Private use characters of the font; all its characters (code points).
    pua: usize,
    font_chars: usize,
}

fn pad(dpi: i32) -> i32 {
    scale(20, dpi)
}

/// Cell of the panel: the character, its code below.
fn cell_size(dpi: i32) -> (i32, i32) {
    (scale(38, dpi), scale(40, dpi) + plaque_h(dpi))
}

fn plaque_h(dpi: i32) -> i32 {
    scale(15, dpi)
}

/// Size of the shaping sign.
fn sign_size(dpi: i32) -> i32 {
    scale(13, dpi)
}

impl Default for CoverageView {
    fn default() -> CoverageView {
        CoverageView {
            chars: None,
            shaper: None,
            no_map: false,
            all_sets: false,
            report: Report::default(),
            shown: Vec::new(),
            rows: Vec::new(),
            open: HashSet::new(),
            closed: HashSet::new(),
            filter: String::new(),
            panel: None,
            top: 0,
            panel_top: 0,
            height: 0,
            hover: Hover::None,
            sel: None,
            geo: None,
            fonts: None,
            name_w: HashMap::new(),
            animate: false,
            anim: None,
            unicode: false,
            ureport: Vec::new(),
            ushown: Vec::new(),
            uopen: HashSet::new(),
            uclosed: HashSet::new(),
            uname_w: HashMap::new(),
            pua: 0,
            font_chars: 0,
        }
    }
}

impl CoverageView {
    // -- data --

    pub fn loaded(&self) -> bool {
        self.chars.is_some()
    }

    /// Another font: forget its numbers; open scripts and the filter stay.
    pub fn reset(&mut self) {
        self.chars = None;
        self.shaper = None;
        self.panel = None;
        self.top = 0;
    }

    pub fn set_font(&mut self, g: &Glyphs, st: &State) {
        self.no_map = !g.unicode;
        self.chars = Some(CharSet::new(g.cmap.iter().map(|c| c.0)));
        self.font_chars = g.cmap.iter().filter(|c| c.0 < 0x110000).count();
        self.shaper = g.sfnt().and_then(|(data, index)| FontShaper::new(data.to_vec(), index));
        self.count(st);
    }

    fn shaper(&self) -> Option<&dyn Shaper> {
        self.shaper.as_ref().map(|s| s as &dyn Shaper)
    }

    /// Count again: another font or other settings.
    fn count(&mut self, st: &State) {
        let Some(chars) = &self.chars else { return };
        self.all_sets = st.options.all_sets;
        self.report = coverage::report(db(), &st.options, chars, self.shaper());
        self.ureport = blocks::report(chars);
        self.pua = PUA.iter().map(|&(a, b)| (a..=b).filter(|&c| chars.has(c)).count()).sum();
        self.arrange(st);
        // The panel keeps its language if it still counts.
        if let Some(Panel { kind: PanelKind::Lang { script, row }, .. }) = &mut self.panel {
            let found = self.report.scripts.iter().find(|s| s.name == *script);
            match found.and_then(|s| s.langs.iter().find(|l| l.lang == row.lang)) {
                Some(r) => *row = r.clone(),
                None => self.panel = None,
            }
        }
    }

    /// Sort and filter, then the rows of the list.
    fn arrange(&mut self, st: &State) {
        coverage::sort_scripts(&mut self.report.scripts, &st.scripts);
        for s in &mut self.report.scripts {
            coverage::sort_langs(db(), &mut s.langs, &st.langs);
        }
        self.shown = coverage::filter(db(), &self.report.scripts, &self.filter, st.unsupported_langs);
        self.unicode = st.source == Source::Unicode;
        blocks::sort(&mut self.ureport, &st.blocks);
        self.ushown = blocks::filter(&self.ureport, &self.filter, st.unsupported_blocks);
        self.make_rows();
    }

    fn is_open(&self, s: usize) -> bool {
        let (row, auto) = &self.shown[s];
        if *auto { !self.closed.contains(&row.name) } else { self.open.contains(&row.name) }
    }

    fn u_is_open(&self, b: usize) -> bool {
        let (row, auto) = &self.ushown[b];
        let start = blocks::db().blocks[row.block].start;
        if *auto { !self.uclosed.contains(&start) } else { self.uopen.contains(&start) }
    }

    fn make_rows(&mut self) {
        self.rows.clear();
        if self.unicode {
            for b in 0..self.ushown.len() {
                self.rows.push(Row::Block(b));
                if self.u_is_open(b) {
                    self.rows.push(Row::SubHead(b));
                    self.rows.extend((0..self.ushown[b].0.subs.len()).map(|k| Row::Sub(b, k)));
                }
            }
            self.sel = self.sel.filter(|r| self.rows.contains(r));
            return;
        }
        for s in 0..self.shown.len() {
            self.rows.push(Row::Script(s));
            if self.is_open(s) {
                self.rows.push(Row::Head(s));
                self.rows.extend((0..self.shown[s].0.langs.len()).map(|l| Row::Lang(s, l)));
            }
        }
        self.sel = self.sel.filter(|r| self.rows.contains(r));
    }

    pub fn set_filter(&mut self, text: String, st: &State) {
        if text != self.filter {
            self.filter = text;
            self.closed.clear();
            self.panel = None;
            self.top = 0;
            self.sel = None;
            self.arrange(st);
        }
    }

    fn toggle(&mut self, s: usize) {
        let (row, auto) = &self.shown[s];
        let set = if *auto { &mut self.closed } else { &mut self.open };
        if !set.remove(&row.name) {
            set.insert(row.name.clone());
        }
        self.make_rows();
    }

    fn u_toggle(&mut self, b: usize) {
        let (row, auto) = &self.ushown[b];
        let start = blocks::db().blocks[row.block].start;
        let set = if *auto { &mut self.uclosed } else { &mut self.uopen };
        if !set.remove(&start) {
            set.insert(start);
        }
        self.make_rows();
    }

    /// The panel of a block: all its subblocks (the filter does not cut
    /// them); from a subblock row (`sub`: its row) that heading is lit and
    /// scrolled to.
    fn open_block(&mut self, b: usize, sub: Option<usize>) {
        let block = self.ushown[b].0.block;
        let Some(row) = self.ureport.iter().find(|r| r.block == block).cloned() else { return };
        let target = sub.and_then(|k| self.ushown[b].0.subs.get(k)).map(|s| s.sub);
        // Pairs, the bar, then per subblock: its heading, its note, its cells.
        let mark = target.and_then(|t| {
            let d = &blocks::db().blocks[block];
            let mut i = 2;
            for s in &row.subs {
                if s.sub == t {
                    return Some(i);
                }
                i += if d.subs[s.sub].note.is_empty() { 2 } else { 3 };
            }
            None
        });
        self.show_panel(PanelKind::Block(row));
        if let Some(p) = &mut self.panel {
            (p.mark, p.mark_scroll) = (mark, mark.is_some());
        }
    }

    fn open_lang(&mut self, s: usize, l: usize) {
        let (script, _) = &self.shown[s];
        self.show_panel(PanelKind::Lang { script: script.name.clone(), row: script.langs[l].clone() });
    }

    fn show_panel(&mut self, kind: PanelKind) {
        self.panel = Some(Panel { kind, mark: None, mark_scroll: false, parts: Vec::new() });
        self.panel_top = 0;
        self.hover = Hover::None;
        self.anim = self.animate.then(|| Anim { opening: true, start: std::time::Instant::now(), closing: None });
    }

    pub fn panel_open(&self) -> bool {
        self.panel.is_some()
    }

    pub fn close_panel(&mut self) -> bool {
        self.hover = Hover::None;
        let Some(p) = self.panel.take() else { return false };
        let pg = self.geo.and_then(|g| g.panel);
        self.anim = match pg {
            Some(pg) if self.animate => Some(Anim { opening: false, start: std::time::Instant::now(), closing: Some((p, pg, self.panel_top)) }),
            _ => None,
        };
        true
    }

    /// The panel opens or closes: the viewer redraws until `tick` is false.
    pub fn animating(&self) -> bool {
        self.anim.is_some()
    }

    /// Next frame of the animation; false when it is over.
    pub fn tick(&mut self) -> bool {
        if self.anim_progress().is_none_or(|(_, t)| t >= 1.0) {
            self.anim = None;
        }
        self.anim.is_some()
    }

    /// (opening, 0–1) of the animation.
    fn anim_progress(&self) -> Option<(bool, f32)> {
        let a = self.anim.as_ref()?;
        let ms = a.start.elapsed().as_secs_f32() * 1000.0;
        Some((a.opening, (ms / if a.opening { OPEN_MS } else { CLOSE_MS }).clamp(0.0, 1.0)))
    }

    /// A frame of the animation at `t` (0–1): for drawing it to a picture.
    #[allow(dead_code)]
    pub fn freeze_anim(&mut self, t: f32) {
        if let Some(a) = &mut self.anim {
            let ms = t * if a.opening { OPEN_MS } else { CLOSE_MS };
            a.start = std::time::Instant::now() - std::time::Duration::from_secs_f32(ms / 1000.0);
        }
    }

    /// Enter in the filter field: the only language (subblock) found opens.
    pub fn open_single(&mut self) -> bool {
        let found: Vec<Row> = self.rows.iter().filter(|r| matches!(r, Row::Lang(..) | Row::Sub(..))).copied().collect();
        match found[..] {
            [Row::Lang(s, l)] => self.open_lang(s, l),
            [Row::Sub(b, k)] => self.open_block(b, Some(k)),
            _ => return false,
        }
        true
    }

    // -- scrolling --

    pub fn top(&self) -> i32 {
        if self.panel.is_some() { self.panel_top } else { self.top }
    }

    pub fn set_top(&mut self, top: i32) {
        if self.panel.is_some() { self.panel_top = top } else { self.top = top }
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    /// The scrolling area: the list, or the body of the panel.
    pub fn list_rect(&self) -> Option<RECT> {
        let g = self.geo?;
        match g.panel {
            Some(p) => Some(p.body),
            None => (g.list.bottom > g.list.top).then_some(g.list),
        }
    }

    /// The filter row: only while the list shows.
    pub fn filter_rect(&self) -> Option<RECT> {
        self.geo.filter(|g| g.panel.is_none() && g.filter.bottom > g.filter.top).map(|g| g.filter)
    }

    /// Left edge of the funnel in the filter row.
    pub fn funnel_x(&self) -> i32 {
        self.geo.map_or(0, |g| g.funnel_x)
    }

    // -- layout --

    pub fn make_fonts(&mut self, face: &str, ui_h: i32, dpi: i32) {
        self.delete_fonts();
        let h = ui_h.abs().max(1);
        self.fonts = Some(OwnFonts {
            cell: make_font("Segoe UI", -scale(22, dpi), 400, false),
            badge: make_font("Segoe UI Symbol", -(h * 5 / 4), 400, false),
            code: make_font("Segoe UI", gdi::pt_to_px(7, dpi), 400, false),
            sign: make_font("Segoe UI", -(sign_size(dpi) * 4 / 5), 700, false),
            num: make_font(face, -(h * 4 / 3), 400, false),
            title: make_font(face, -(h * 3 / 2), 400, false),
            italic: gdi::make_font_italic(face, ui_h, 400),
            semi: make_font(face, ui_h, 600, false),
        });
    }

    pub fn delete_fonts(&mut self) {
        if let Some(f) = self.fonts.take() {
            for h in [f.cell, f.badge, f.code, f.sign, f.num, f.title, f.italic, f.semi] {
                gdi::delete_font(h);
            }
        }
    }

    /// Places for a window; `sb` = width of the scroll bar.
    #[allow(clippy::too_many_arguments)]
    pub fn layout(&mut self, dc: HDC, f: &PageFonts, client: &RECT, bar_h: i32, dpi: i32, sb: i32, st: &State) {
        let Some(own) = &self.fonts else { return };
        let p = pad(dpi);
        let line_h = with_font(dc, f.ui, || line_height(dc));
        let row_h = line_h + scale(8, dpi);
        let width = client.right;

        // The font name and the source buttons on its right.
        let h1 = with_font(dc, f.h1, || line_height(dc));
        let title_top = bar_h + scale(f.h1_margin.0, dpi);
        let source = widgets::segmented_at(dc, f.ui, dpi, [&tr("SourceHyperglot"), &tr("SourceUnicode")], width - p, title_top + h1 / 2);
        let title = rect(p, title_top, (source.frame.left - scale(16, dpi)).max(p), title_top + h1);
        let line_y = title.bottom.max(source.frame.bottom) + scale(f.h1_margin.1, dpi);
        let hyperglot = st.source == Source::Hyperglot && !self.no_map;
        let listing = !self.no_map;
        let unicode = st.source == Source::Unicode && listing;

        // From the bottom: the tool bar, the filter row.
        let switch_list = if unicode { &USWITCHES } else { &SWITCHES };
        let sw: Vec<i32> = switch_list.iter().map(|(_, k)| widgets::switch_width(dc, f.ui, dpi, &tr(k))).collect();
        let sets_w = with_font(dc, f.ui, || text_width(dc, &tr("CharacterSets")));
        let line = scale(30, dpi);
        let gap = scale(36, dpi);
        let mut x = p;
        let mut lines = 1;
        let mut at = [(0, 0); SWITCHES.len()];
        for (i, w) in sw.iter().enumerate() {
            if x > p && x + w > width - p {
                (x, lines) = (p, lines + 1);
            }
            at[i] = (x, lines - 1);
            x += w + gap;
        }
        let probe = widgets::segmented_at(dc, f.ui, dpi, [&tr("SetsBase"), &tr("SetsAll")], width - p, 0);
        let group_w = sets_w + scale(12, dpi) + (probe.frame.right - probe.frame.left);
        // After the switches if there is room; else on a line of its own.
        let sets_line = if x > width - p - group_w { lines } else { lines - 1 };
        let total_lines = sets_line + 1;
        // One line: 48 px with its line at the top, as in Glyphs.
        let tb_pad = scale(9, dpi);
        // Unicode: the same height, the bar empty for now (the page keeps its places).
        let tb_h = if listing { 2 * tb_pad + total_lines * line } else { 0 };
        let toolbar = rect(0, client.bottom - tb_h, width, client.bottom);
        let mid = |l: i32| toolbar.top + tb_pad + l * line + line / 2;
        let mut switches = [rect(0, 0, 0, 0); SWITCHES.len()];
        for (i, &(sx, l)) in at.iter().enumerate() {
            switches[i] = rect(sx, mid(l) - line / 2, sx + sw[i], mid(l) + line / 2);
        }
        let sets = widgets::segmented_at(dc, f.ui, dpi, [&tr("SetsBase"), &tr("SetsAll")], width - p, mid(sets_line));
        let sets_label = rect(sets.frame.left - scale(12, dpi) - sets_w, mid(sets_line) - line / 2, sets.frame.left - scale(12, dpi), mid(sets_line) + line / 2);
        let filter_h = if listing { (line_h + scale(12, dpi)).max(scale(28, dpi)) } else { 0 };
        let filter = rect(0, toolbar.top - filter_h, width, toolbar.top);
        // The funnel lines up with the left edge of the chevrons.
        let funnel_x = p + scale(16, dpi) * 9 / 24 - scale(14, dpi) * 2 / 24;

        // The summary: three rows; the check boxes go on the right, or below.
        let sum_row_h = line_h + scale(4, dpi);
        let sum_top = line_y + scale(16, dpi);
        let labels = ["SumLanguageData", "SumCovered", "SumDatabase"].map(|k| tr(k));
        let lw = with_font(dc, f.ui, || labels.iter().map(|l| text_width(dc, l)).max().unwrap_or(0));
        let sum_value_x = p + lw + scale(24, dpi);
        let num_w = with_font(dc, own.num, || text_width(dc, &format!("{}", self.report.total.max(888))));
        let words = with_font(dc, f.ui, || text_width(dc, &format!(" {}", tr("SumLanguages"))).max(text_width(dc, &format!("Hyperglot {}", db().version))));
        let col1_end = sum_value_x + num_w + words;
        let include_w = with_font(dc, f.ui, || text_width(dc, &tr("Include")));
        let cw: Vec<i32> = CHECKS.iter().map(|(_, k)| widgets::checkbox_width(dc, f.ui, dpi, &tr(k))).collect();
        let col2_w = cw[..3].iter().copied().max().unwrap_or(0);
        let col3_w = cw[3..].iter().copied().max().unwrap_or(0);
        let (gap_a, gap_b, gap_c) = (scale(40, dpi), scale(18, dpi), scale(30, dpi));
        let block_w = include_w + gap_b + col2_w + gap_c + col3_w;
        // Same rows as the first column if there is room; else below it.
        let (inc_x, inc_row) = if col1_end + gap_a + block_w <= width - p { (col1_end + gap_a, 0) } else { (p, 3) };
        let col2_x = inc_x + include_w + gap_b;
        let (col3_x, col3_row) = if col2_x + col2_w + gap_c + col3_w <= width - p { (col2_x + col2_w + gap_c, inc_row) } else { (col2_x, inc_row + 3) };
        let row_y = |r: i32| sum_top + r * sum_row_h;
        let include = rect(inc_x, row_y(inc_row), inc_x + include_w, row_y(inc_row) + sum_row_h);
        let mut checks = [rect(0, 0, 0, 0); CHECKS.len()];
        for i in 0..CHECKS.len() {
            let (x, r) = if i < 3 { (col2_x, inc_row + i as i32) } else { (col3_x, col3_row + i as i32 - 3) };
            checks[i] = rect(x, row_y(r), x + cw[i], row_y(r) + sum_row_h);
        }
        // The warning sign right after "N languages" of Covered by font (it
        // fits into the gap before Include).
        let warn = (self.report.failed_shaping > 0).then(|| {
            let n = with_font(dc, own.num, || text_width(dc, &self.report.covered.to_string()));
            let w = with_font(dc, f.ui, || text_width(dc, &tr("SumLanguages")));
            let x = sum_value_x + n + scale(5, dpi) + w + scale(8, dpi);
            let (size, mid) = (scale(18, dpi), row_y(1) + sum_row_h / 2);
            rect(x, mid - size / 2, x + size, mid - size / 2 + size)
        });
        let sum_bottom = row_y((col3_row + 3).max(3));
        // Unicode: columns of facts under their heads: Database; Font (two
        // columns under one head); a column that does not fit goes below.
        let (mut sum_value_x, mut sum_bottom, mut u_col2, mut u_col3) = (sum_value_x, sum_bottom, (0, 0, 0), (0, 0, 0));
        if unicode {
            let (c1, c2, c3) = self.usummary_rows();
            let width_of = |font: HFONT, t: &str| with_font(dc, font, || text_width(dc, t));
            let lw = |col: &[(String, String, String)]| col.iter().map(|(l, _, _)| width_of(f.ui, l)).max().unwrap_or(0);
            let vw = |col: &[(String, String, String)]| col.iter().map(|(_, v, w)| width_of(f.ui, &format!("{v} {w}"))).max().unwrap_or(0);
            let (gap, lgap) = (scale(40, dpi), scale(24, dpi));
            sum_value_x = p + lw(&c1) + lgap;
            let col1_end = (sum_value_x + vw(&c1)).max(p + width_of(own.semi, &tr("SumHeadDatabase")));
            let n1 = c1.len() as i32 + 1;
            let (w2, w3) = (lw(&c2) + lgap + vw(&c2), lw(&c3) + lgap + vw(&c3));
            // Column 2 (and its head) beside column 1, or under it.
            let x2 = if col1_end + gap + w2 <= width - p { col1_end + gap } else { p };
            let row2 = if x2 == p { n1 } else { 0 };
            u_col2 = (x2, x2 + lw(&c2) + lgap, row2);
            // Column 3 beside column 2 (its first row level with that of 2), or under it.
            let x3 = x2 + w2 + gap;
            u_col3 = if x3 + w3 <= width - p { (x3, x3 + lw(&c3) + lgap, row2 + 1) } else { (x2, x2 + lw(&c3).max(lw(&c2)) + lgap, row2 + 1 + c2.len() as i32) };
            let last = (u_col3.2 + c3.len() as i32).max(row2 + 1 + c2.len() as i32).max(n1);
            sum_bottom = row_y(last);
        }
        let head_top = sum_bottom + scale(16, dpi);
        let head = rect(0, head_top, width, head_top + row_h + scale(2, dpi));
        let list = rect(0, head.bottom, width, filter.top.max(head.bottom));

        let columns = |right: i32| {
            let (chev, cell) = (scale(22, dpi), scale(16, dpi));
            let (mut sw, mut lw, mut cw, mut nw) = (0, 0, 0, 0);
            with_font(dc, f.bold, || {
                sw = text_width(dc, &tr("ColScript")) + scale(16, dpi);
                lw = text_width(dc, &tr("ColLanguage")) + scale(16, dpi);
                cw = text_width(dc, &tr("ColLangs")) + scale(16, dpi);
                nw = text_width(dc, &tr("ColSpeakers")) + scale(16, dpi);
            });
            with_font(dc, f.ui, || {
                for s in &self.report.scripts {
                    sw = sw.max(text_width(dc, &s.name));
                    cw = cw.max(text_width(dc, &format!("{}/{}", s.covered, s.langs.len())));
                }
                for (s, _) in &self.shown {
                    for l in &s.langs {
                        lw = lw.max(text_width(dc, &db().langs[l.lang].name));
                    }
                }
                nw = nw.max(text_width(dc, "1,000,000,000"));
            });
            lw += scale(46, dpi); // the badge and the shaping sign
            let pct = with_font(dc, f.ui, || text_width(dc, "100%"));
            let full = right - p;
            let name = p + chev;
            let bar = name + sw.min(full * 2 / 5) + cell;
            let cols = |name: i32, bar: i32, count: i32| Cols {
                name,
                bar,
                count_end: right,
                percent_end: right - count - cell,
                bar_end: (right - count - cell - pct - scale(8, dpi)).max(bar),
            };
            let script = cols(name, bar, cw);
            (script, cols(bar, bar + lw.min((right - bar) / 2) + cell, nw))
        };
        let mut geo = Geo {
            top: bar_h,
            title,
            source,
            line_y,
            sum_rows: [row_y(0), row_y(1), row_y(2)],
            sum_row_h,
            sum_value_x,
            include,
            warn,
            checks,
            head,
            list,
            filter,
            funnel_x,
            toolbar,
            switches,
            sets_label,
            sets,
            panel: None,
            hyperglot,
            listing,
            u_col2,
            u_col3,
            ublock: UCols::default(),
            usub: Cols::default(),
            gap: scale(8, dpi),
            right: 0,
            row_h,
            line_h,
            script: Cols::default(),
            lang: Cols::default(),
        };
        self.name_w = with_font(dc, f.ui, || {
            self.shown.iter().flat_map(|(s, _)| &s.langs).map(|l| (l.lang, text_width(dc, &db().langs[l.lang].name))).collect()
        });
        if unicode {
            let ub = blocks::db();
            self.uname_w = with_font(dc, f.ui, || {
                let mut m = HashMap::new();
                for (r, _) in &self.ushown {
                    let b = &ub.blocks[r.block];
                    m.insert((r.block, usize::MAX), text_width(dc, &b.name));
                    for s in &r.subs {
                        m.insert((r.block, s.sub), text_width(dc, &sub_name(r.block, s.sub)));
                    }
                }
                m
            });
        }
        // Unicode: Start, Block (a share of the table, [Coverage] BlockColumnWidth),
        // the bar and percent; the subblocks from the bar of their block.
        let ucolumns = |right: i32| {
            let (chev, cell) = (scale(22, dpi), scale(16, dpi));
            let start_w = with_font(dc, f.bold, || text_width(dc, &tr("ColStart"))).max(with_font(dc, f.ui, || text_width(dc, "10FFFF"))) + scale(16, dpi);
            let start = p + chev;
            let name = start + start_w;
            let full = (right - p).max(1);
            let pct = with_font(dc, f.ui, || text_width(dc, "100%"));
            // Chars: the widest "have/total" of the blocks shown.
            let mut cw = with_font(dc, f.bold, || text_width(dc, &tr("ColChars"))) + scale(16, dpi);
            with_font(dc, f.ui, || {
                for (r, _) in &self.ushown {
                    cw = cw.max(text_width(dc, &format!("{}/{}", coverage::grouped(r.total as u64), coverage::grouped(r.total as u64))));
                }
            });
            let percent_end = right - cw - cell;
            let name_end = (name + full * st.block_width as i32 / 100).min(percent_end - pct - scale(60, dpi)).max(name + scale(40, dpi));
            let ub = UCols { start, name, name_end, bar: name_end, bar_end: (percent_end - pct - scale(8, dpi)).max(name_end), percent_end, chars_end: right };
            // The subblocks from the bar of their block; Subblock: a share of the
            // table too ([Coverage] SubblockColumnWidth).
            let sname = ub.bar;
            let sbar = (sname + full * st.sub_width as i32 / 100).min(percent_end - pct - scale(60, dpi)).max(sname + scale(40, dpi));
            let sbar_end = (percent_end - pct - scale(8, dpi)).max(sbar);
            (ub, Cols { name: sname, bar: sbar, bar_end: sbar_end, percent_end, count_end: right })
        };
        if !listing {
            geo.list = rect(0, line_y + 1, width, client.bottom);
            self.height = 0;
            self.geo = Some(geo);
            return;
        }
        // The panel: over the summary, the list and the filter row.
        if self.panel.is_some() {
            // From the tab bar to the tool bar, as the glyph panel of Glyphs:
            // its lower line is the line of the tool bar.
            let frame = rect(p, bar_h, width - p, toolbar.top + 1);
            let title_h = scale(42, dpi);
            let inner = scale(17, dpi);
            let tr_ = rect(frame.left + inner, frame.top + 1, frame.right - scale(48, dpi), frame.top + title_h);
            let cs = scale(28, dpi);
            let close = rect(frame.right - scale(10, dpi) - cs, frame.top + (title_h - cs) / 2, frame.right - scale(10, dpi), frame.top + (title_h - cs) / 2 + cs);
            let body = rect(frame.left + 1, frame.top + title_h + 1, frame.right - 1, frame.bottom - 1);
            let keys: &[&str] = if matches!(self.panel, Some(Panel { kind: PanelKind::Block(_), .. })) {
                &["PanelRange", "PanelCoverage"]
            } else {
                &["PanelScript", "PanelAutonym", "PanelSpeakers", "PanelCoverage", "PanelInSets", "PanelShaping"]
            };
            let first: Vec<String> = keys.iter().map(|k| tr(k)).collect();
            let lw = with_font(dc, f.ui, || first.iter().map(|l| text_width(dc, l)).max().unwrap_or(0));
            let left = frame.left + inner;
            for bar in [0, sb] {
                let pg = PanelGeo { frame, title: tr_, close, body, left, right: body.right - inner - bar, value_x: left + lw + scale(16, dpi) };
                let parts = self.panel_parts(dc, f, &pg, dpi);
                self.height = parts.last().map_or(0, |(y, h, _)| y + h) + scale(16, dpi);
                let view = body.bottom - body.top;
                if let Some(pn) = &mut self.panel {
                    pn.parts = parts;
                    // Opened from a subblock: its heading near the top, unless
                    // it shows anyway with a first row of its characters.
                    if pn.mark_scroll && self.height > view {
                        let m = pn.mark.unwrap_or(0);
                        let first_row = pn.parts.get(m + 1).map_or(0, |(y, h, _)| *y + (*h).min(cell_size(dpi).1));
                        if let Some((y, _, _)) = pn.parts.get(m).filter(|_| first_row > view) {
                            self.panel_top = (y - scale(10, dpi)).clamp(0, (self.height - view).max(0));
                        }
                    }
                }
                geo.panel = Some(pg);
                if self.height <= body.bottom - body.top {
                    break;
                }
            }
            if let Some(pn) = &mut self.panel {
                pn.mark_scroll = false;
            }
            geo.right = width - p;
            (geo.script, geo.lang) = columns(geo.right);
            (geo.ublock, geo.usub) = ucolumns(geo.right);
            self.geo = Some(geo);
            return;
        }
        // Without the scroll bar, then with it.
        let view_h = list.bottom - list.top;
        for bar in [0, sb] {
            geo.right = width - bar - scale(12, dpi);
            (geo.script, geo.lang) = columns(geo.right);
            (geo.ublock, geo.usub) = ucolumns(geo.right);
            self.height = self.rows.len() as i32 * row_h;
            if self.height <= view_h {
                break;
            }
        }
        self.geo = Some(geo);
    }

    fn panel_parts(&self, dc: HDC, f: &PageFonts, g: &PanelGeo, dpi: i32) -> Vec<(i32, i32, Part)> {
        let (Some(p), Some(chars)) = (&self.panel, &self.chars) else { return Vec::new() };
        let width = (g.right - g.left).max(1);
        let parts = match &p.kind {
            PanelKind::Lang { script, row } => self.lang_parts(dc, f, g, dpi, script, row, chars),
            PanelKind::Block(r) => block_parts(r),
        };
        self.place_parts(dc, f, g, dpi, width, parts)
    }

    /// The panel of a language: facts, coverage, the bar, the characters of
    /// each set, requirements, the note, sources.
    #[allow(clippy::too_many_arguments)]
    fn lang_parts(&self, dc: HDC, f: &PageFonts, g: &PanelGeo, dpi: i32, script: &str, row: &LangRow, chars: &CharSet) -> Vec<Part> {
        let lang = &db().langs[row.lang];
        let orth = &lang.orths[row.orth];
        let autonym = if orth.autonym.is_empty() { &lang.autonym } else { &orth.autonym };
        let dash = "\u{2014}".to_string();
        let orth_key = match orth.status {
            OrthStatus::Primary => "OrthPrimary",
            OrthStatus::Local => "OrthLocal",
            OrthStatus::Secondary => "OrthSecondary",
            OrthStatus::Historical => "OrthHistorical",
            OrthStatus::Transliteration => "OrthTransliteration",
        };
        let mut col2 = vec![
            (tr("PanelIso"), lang.iso.clone()),
            (tr("PanelOrthography"), tr(orth_key)),
            (tr("PanelValidity"), tr(&format!("Validity{}", lang.validity.key()))),
        ];
        match lang.status {
            LangStatus::Living => {}
            LangStatus::Historical => col2.push((tr("PanelStatus"), tr("StatusHistorical"))),
            LangStatus::Constructed => col2.push((tr("PanelStatus"), tr("StatusConstructed"))),
        }
        let facts = vec![
            vec![
                (tr("PanelScript"), script.to_string()),
                (tr("PanelAutonym"), if autonym.is_empty() { dash.clone() } else { autonym.clone() }),
                (tr("PanelSpeakers"), lang.speakers.map_or(dash.clone(), coverage::grouped)),
            ],
            col2,
            vec![(tr("PanelContributors"), if lang.contributors.is_empty() { dash.clone() } else { lang.contributors.clone() })],
        ];
        let mut parts: Vec<Part> = vec![Part::Facts(facts)];
        if orth.group.len() > 1 {
            parts.push(Part::Text(trf("GroupNote", &[&orth.group.join(", ")])));
        }
        let c = &row.count;
        let sets: Vec<String> = orth.counted_sets(self.all_sets).iter().map(|s| if *s == Set::Base { tr("InSetBase") } else { set_name(*s) }).collect();
        let mut pairs = vec![
            (tr("PanelCoverage"), trf("NofMChars", &[&c.have.to_string(), &c.total.to_string()])),
            (tr("PanelInSets"), sets.join(", ")),
        ];
        if let Some(s) = self.shaping_text(row) {
            pairs.push((tr("PanelShaping"), s));
        }
        parts.push(Part::Pairs(pairs));
        parts.push(Part::Bar(row.percent(), row.count.parts()));
        for set in Set::ALL {
            let cps = orth.set(set);
            if cps.is_empty() {
                continue;
            }
            let have = cps.iter().filter(|&&c| chars.has(c)).count();
            parts.push(Part::Heading(set_name(set), format!("{have}/{}", cps.len())));
            parts.push(Part::Cells(cps));
        }
        let rich = |t: &str, bullet: bool, dim: bool| Part::Rich(rich_layout(dc, f, t, bullet, dim, g, dpi));
        if !orth.requirements.is_empty() {
            parts.push(Part::Heading(tr("Requirements"), String::new()));
            for (c, t) in &orth.requirements {
                if !c.is_empty() {
                    parts.push(Part::Text(c.clone()));
                }
                parts.push(rich(t, false, true));
            }
        }
        if !orth.note.is_empty() {
            parts.push(Part::Heading(tr("Note"), String::new()));
            parts.push(rich(&orth.note, false, false));
        }
        if !lang.sources.is_empty() {
            parts.push(Part::Heading(tr("Sources"), String::new()));
            parts.extend(lang.sources.iter().map(|s| rich(s, true, false)));
        }
        parts
    }

    /// A line of `Part::Figures`: high enough for the large numbers.
    fn figure_line_h(&self, dc: HDC, f: &PageFonts) -> i32 {
        let num = self.fonts.as_ref().map_or(f.ui, |o| o.num);
        with_font(dc, num, || line_height(dc)).max(with_font(dc, f.ui, || line_height(dc)))
    }

    /// Heights and places of the parts of the panel.
    fn place_parts(&self, dc: HDC, f: &PageFonts, g: &PanelGeo, dpi: i32, width: i32, parts: Vec<Part>) -> Vec<(i32, i32, Part)> {
        let italic = self.fonts.as_ref().map_or(f.ui, |o| o.italic);
        let gap = scale(6, dpi);
        let mut y = scale(14, dpi);
        let line_h = with_font(dc, f.ui, || line_height(dc));
        let value_w = (g.right - g.value_x).max(1);
        let mut prev_text = false;
        let mut prev_head = false;
        parts
            .into_iter()
            .map(|part| {
                y += match &part {
                    Part::Heading(..) => scale(14, dpi),
                    Part::Pairs(_) | Part::Figures(_) => scale(10, dpi),
                    _ => 0,
                };
                let h = match &part {
                    Part::Facts(cols) => facts_layout(dc, f, cols, g, dpi).1,
                    Part::Pairs(rows) => with_font(dc, f.ui, || rows.iter().map(|(_, v)| text_height(dc, v, value_w).max(line_h)).sum()),
                    Part::Text(t) => with_font(dc, f.ui, || text_height(dc, t, width)),
                    Part::Note(t) => with_font(dc, italic, || text_height(dc, t, width)),
                    Part::Figures(rows) => rows.len() as i32 * self.figure_line_h(dc, f),
                    Part::Rich(r) => r.lines * line_h,
                    Part::Bar(..) => line_h + scale(10, dpi),
                    Part::Heading(..) => line_h + scale(4, dpi),
                    Part::Cells(cps) => {
                        let (cw, ch) = cell_size(dpi);
                        let per = (width / cw).max(1);
                        (cps.len() as i32 + per - 1) / per * ch + 1
                    }
                };
                // The characters of a requirement sit right above its text; a
                // note right under its heading.
                if (prev_text && matches!(part, Part::Rich(_))) || (prev_head && matches!(part, Part::Note(_))) {
                    y -= gap;
                }
                prev_text = matches!(part, Part::Text(_));
                prev_head = matches!(part, Part::Heading(..));
                let at = y;
                y += h + gap;
                (at, h, part)
            })
            .collect()
    }

    /// The Shaping line of the panel (None: the language has no checks).
    fn shaping_text(&self, row: &LangRow) -> Option<String> {
        let orth = &db().langs[row.lang].orths[row.orth];
        let checks = orth.checks(self.all_sets);
        let names = |v: &[coverage::Check]| v.iter().map(|c| tr(c.key())).collect::<Vec<_>>().join(", ");
        Some(match row.shaping {
            Shaping::None => return None,
            Shaping::Passed => format!("{} ({})", tr("ShapingPassed"), names(&checks)),
            Shaping::Unchecked if self.shaper.is_none() => tr("ShapingNoFont"),
            Shaping::Unchecked => tr("ShapingUnchecked"),
            Shaping::Failed => {
                let Some(sh) = self.shaper() else { return Some(tr("ShapingFailed")) };
                let problems = coverage::shaping_problems(orth, self.all_sets, sh, false);
                let mut lines = vec![tr("ShapingFailed")];
                for pr in problems {
                    let mut items: Vec<String> = pr.items.iter().take(MAX_ITEMS).cloned().collect();
                    if pr.items.len() > MAX_ITEMS {
                        items.push(format!("\u{2026} ({})", pr.items.len()));
                    }
                    lines.push(format!("{}: {}", tr(pr.check.key()), items.join("  ")));
                }
                lines.join("\n")
            }
        })
    }

    // -- mouse and keys --

    pub fn hover_at(&self, dpi: i32, x: i32, y: i32) -> Hover {
        let Some(g) = &self.geo else { return Hover::None };
        // The open panel covers the font name and the source buttons.
        if let Some(i) = g.source.parts.iter().position(|r| in_rect(r, x, y)).filter(|_| g.panel.is_none()) {
            return Hover::Source(i);
        }
        if !g.listing {
            return Hover::None;
        }
        if in_rect(&g.toolbar, x, y) {
            if !g.hyperglot {
                return match g.switches.iter().position(|r| in_rect(r, x, y)) {
                    Some(i) => Hover::Flag(USWITCHES[i].0),
                    None => Hover::None,
                };
            }
            if let Some(i) = g.switches.iter().position(|r| in_rect(r, x, y)) {
                return Hover::Flag(SWITCHES[i].0);
            }
            if let Some(i) = g.sets.parts.iter().position(|r| in_rect(r, x, y)) {
                return Hover::Sets(i);
            }
            return Hover::None;
        }
        if let Some(pg) = &g.panel {
            if in_rect(&pg.close, x, y) {
                return Hover::Close;
            }
            if !in_rect(&pg.body, x, y) {
                return Hover::None;
            }
            let Some(p) = &self.panel else { return Hover::None };
            let py = y - pg.body.top + self.panel_top;
            let Some(i) = p.parts.iter().position(|(t, h, _)| (*t..t + h).contains(&py)) else { return Hover::None };
            match &p.parts[i] {
                (t, _, Part::Cells(cps)) => {
                    let (cw, ch) = cell_size(dpi);
                    let per = ((pg.right - pg.left) / cw).max(1);
                    let col = (x - pg.left).div_euclid(cw);
                    let n = ((py - t) / ch * per + col) as usize;
                    if (0..per).contains(&col) && n < cps.len() {
                        return Hover::Cell(i, n);
                    }
                }
                (_, _, Part::Bar(..)) if x >= pg.left && x < pg.right => return Hover::PanelBar,
                (t, _, Part::Rich(rt)) => {
                    let line = (py - t) / rt.line_h.max(1);
                    let hit = rt.runs.iter().find(|(rx, l, w, _, link)| link.is_some() && *l == line && (*rx..rx + w).contains(&x));
                    if let Some((.., Some(k))) = hit {
                        return Hover::Link(i, *k);
                    }
                }
                _ => {}
            }
            return Hover::None;
        }
        if in_rect(&g.filter, x, y) {
            let clear = !self.filter.is_empty() && in_rect(&widgets::filter_row_clear_rect(&g.filter, dpi), x, y);
            return if clear { Hover::Clear } else { Hover::None };
        }
        if let Some(i) = g.checks.iter().position(|r| in_rect(r, x, y)).filter(|_| g.hyperglot) {
            return Hover::Flag(CHECKS[i].0);
        }
        if g.hyperglot && g.warn.is_some_and(|r| in_rect(&r, x, y)) {
            return Hover::Warn;
        }
        if in_rect(&g.head, x, y) {
            // Unicode: Chars does not sort.
            if self.unicode && x >= g.ublock.percent_end {
                return Hover::None;
            }
            return Hover::Head(false, if self.unicode { ucolumn_at(&g.ublock, x) } else { column_at(&g.script, x) });
        }
        if !in_rect(&g.list, x, y) || x > g.right {
            return Hover::None;
        }
        let i = ((y - g.list.top + self.top) / g.row_h) as usize;
        if self.unicode {
            let on_bar = |l: i32, r: i32| (l..r).contains(&x);
            return match self.rows.get(i) {
                Some(Row::Block(_)) if on_bar(g.ublock.bar, g.ublock.bar_end) => Hover::Bar(i),
                Some(Row::Block(_)) => Hover::Row(i),
                Some(Row::Sub(..)) => {
                    let b = self.open_button_at(g, i, g.usub.name, dpi);
                    if x >= b.left - scale(4, dpi) && x < g.usub.name {
                        Hover::Open(i)
                    } else if on_bar(g.usub.bar, g.usub.bar_end) {
                        Hover::Bar(i)
                    } else if x >= g.usub.name {
                        Hover::Row(i)
                    } else {
                        Hover::None
                    }
                }
                _ => Hover::None,
            };
        }
        let on_bar = |c: &Cols| (c.bar..c.bar_end).contains(&x);
        match self.rows.get(i) {
            Some(Row::Script(_)) if on_bar(&g.script) => Hover::Bar(i),
            Some(Row::Script(_)) => Hover::Row(i),
            Some(Row::Head(_)) if x >= g.lang.name => Hover::Head(true, column_at(&g.lang, x)),
            Some(Row::Lang(s, l)) => {
                let b = self.open_button(g, i, dpi);
                let (badge, sign) = self.marks_at(g, *s, *l, dpi);
                if x >= b.left - scale(4, dpi) && x < g.lang.name {
                    Hover::Open(i)
                } else if badge.contains(&x) {
                    Hover::Badge(i)
                } else if sign.as_ref().is_some_and(|r| r.contains(&x)) {
                    Hover::Shaping(i)
                } else if on_bar(&g.lang) {
                    Hover::Bar(i)
                } else if x >= g.lang.name {
                    Hover::Row(i)
                } else {
                    Hover::None
                }
            }
            _ => Hover::None,
        }
    }

    /// x spans of the validity badge and the shaping sign of a language row.
    fn marks_at(&self, g: &Geo, s: usize, l: usize, dpi: i32) -> (std::ops::Range<i32>, Option<std::ops::Range<i32>>) {
        let r = &self.shown[s].0.langs[l];
        let x = self.badge_x(g, r, dpi);
        let bw = scale(17, dpi);
        let sign = (r.shaping != Shaping::None).then(|| x + bw + scale(2, dpi)..x + bw + scale(2, dpi) + sign_size(dpi));
        (x..x + bw, sign)
    }

    /// Left edge of the validity badge: right after the name.
    fn badge_x(&self, g: &Geo, r: &LangRow, dpi: i32) -> i32 {
        let w = self.name_w.get(&r.lang).copied().unwrap_or(0);
        (g.lang.name + w + scale(6, dpi)).min(g.lang.bar - scale(44, dpi))
    }

    /// The button that opens the panel, window coordinates.
    fn open_button(&self, g: &Geo, row: usize, dpi: i32) -> RECT {
        self.open_button_at(g, row, g.lang.name, dpi)
    }

    /// The button that opens the panel, left of `name`.
    fn open_button_at(&self, g: &Geo, row: usize, name: i32, dpi: i32) -> RECT {
        let t = g.list.top - self.top + row as i32 * g.row_h;
        rect(name - scale(8, dpi) - g.row_h, t, name - scale(8, dpi), t + g.row_h)
    }

    pub fn is_button(&self) -> bool {
        !matches!(self.hover, Hover::None | Hover::Cell(..) | Hover::Badge(_) | Hover::Shaping(_) | Hover::PanelBar | Hover::Warn)
    }

    /// A click; `shift`: on a script or block, all of them open or close.
    #[allow(clippy::too_many_arguments)]
    pub fn click(&mut self, st: &mut State, dpi: i32, x: i32, y: i32, double: bool, shift: bool) -> Action {
        // A click on the block panel puts out its lit heading.
        if let (Some(pg), Some(p)) = (self.geo.and_then(|g| g.panel), &mut self.panel) {
            if p.mark.is_some() && in_rect(&pg.frame, x, y) {
                p.mark = None;
            }
        }
        match self.hover_at(dpi, x, y) {
            Hover::Flag(i) => {
                st.flip(i);
                self.count(st);
                Action::Relayout
            }
            Hover::Sets(i) => {
                if st.options.all_sets != (i == 1) {
                    st.set(coverage::ALL_SETS, i == 1);
                    self.count(st);
                }
                Action::Relayout
            }
            Hover::Source(i) => {
                let source = if i == 0 { Source::Hyperglot } else { Source::Unicode };
                if st.source != source {
                    st.source = source;
                    self.close_panel();
                    self.anim = None;
                    (self.sel, self.top) = (None, 0);
                    self.arrange(st);
                }
                Action::Relayout
            }
            Hover::Clear => Action::ClearFilter,
            Hover::Close => {
                self.close_panel();
                Action::Relayout
            }
            Hover::Head(langs, c) => {
                if self.unicode {
                    st.blocks.click(c);
                } else if langs {
                    st.langs.click(c);
                } else {
                    st.scripts.click(c);
                }
                self.sel = None;
                self.arrange(st);
                Action::Relayout
            }
            Hover::Open(i) => self.activate(i),
            Hover::Row(i) | Hover::Bar(i) | Hover::Badge(i) | Hover::Shaping(i) => {
                self.sel = self.rows.get(i).copied();
                match self.rows.get(i) {
                    // The second click of a double click toggles back on purpose:
                    // a script row answers every click.
                    Some(Row::Script(_) | Row::Block(_)) if shift => self.toggle_all(i),
                    Some(Row::Script(_) | Row::Block(_)) => self.activate(i),
                    Some(Row::Lang(..) | Row::Sub(..)) if double => self.activate(i),
                    _ => Action::None,
                }
            }
            Hover::Link(i, k) => {
                let url = self.panel.as_ref().and_then(|p| match p.parts.get(i) {
                    Some((_, _, Part::Rich(rt))) => rt.links.get(k).cloned(),
                    _ => None,
                });
                url.map_or(Action::None, Action::OpenUrl)
            }
            Hover::Cell(..) | Hover::PanelBar | Hover::Warn | Hover::None => Action::None,
        }
    }

    /// Shift+click on a script or block: all of them as it would become.
    fn toggle_all(&mut self, i: usize) -> Action {
        let clicked = self.rows.get(i).copied();
        let row_h = self.geo.map_or(1, |g| g.row_h).max(1);
        let screen = i as i32 * row_h - self.top;
        let open = match self.rows.get(i) {
            Some(&Row::Script(s)) => !self.is_open(s),
            Some(&Row::Block(b)) => !self.u_is_open(b),
            _ => return Action::None,
        };
        if self.unicode {
            for (row, auto) in &self.ushown {
                let start = blocks::db().blocks[row.block].start;
                match (*auto, open) {
                    (true, true) => self.uclosed.remove(&start),
                    (true, false) => self.uclosed.insert(start),
                    (false, true) => self.uopen.insert(start),
                    (false, false) => self.uopen.remove(&start),
                };
            }
        } else {
            for (row, auto) in &self.shown {
                match (*auto, open) {
                    (true, true) => self.closed.remove(&row.name),
                    (true, false) => self.closed.insert(row.name.clone()),
                    (false, true) => self.open.insert(row.name.clone()),
                    (false, false) => self.open.remove(&row.name),
                };
            }
        }
        self.make_rows();
        // The row clicked stays where it was on the screen (the viewer keeps
        // the scroll offset within the list).
        if let Some(j) = clicked.and_then(|c| self.rows.iter().position(|r| *r == c)) {
            self.top = (j as i32 * row_h - screen).max(0);
            self.sel = clicked;
        }
        Action::Relayout
    }

    /// Open a script or the panel of a language.
    fn activate(&mut self, i: usize) -> Action {
        match self.rows.get(i) {
            Some(&Row::Script(s)) => self.toggle(s),
            Some(&Row::Lang(s, l)) => {
                self.sel = Some(Row::Lang(s, l));
                self.open_lang(s, l);
            }
            Some(&Row::Block(b)) => self.u_toggle(b),
            Some(&Row::Sub(b, k)) => {
                self.sel = Some(Row::Sub(b, k));
                self.open_block(b, Some(k));
            }
            _ => return Action::None,
        }
        Action::Relayout
    }

    /// Arrow keys in the list: the selection moves by `by` rows. Returns the
    /// span of the selected row on the page.
    pub fn step(&mut self, by: i32) -> Option<(i32, i32)> {
        if self.panel.is_some() || self.rows.is_empty() {
            return None;
        }
        let last = self.rows.len() as i32 - 1;
        let row_h = self.geo?.row_h;
        let cur = self.sel.and_then(|s| self.rows.iter().position(|r| *r == s));
        let mut i = match cur {
            Some(c) => (c as i32).saturating_add(by).clamp(0, last),
            None if by.abs() > last => if by < 0 { 0 } else { last },
            None => (self.top / row_h).clamp(0, last),
        };
        if matches!(self.rows[i as usize], Row::Head(_) | Row::SubHead(_)) {
            i = (i + by.signum()).clamp(0, last);
        }
        self.sel = Some(self.rows[i as usize]);
        Some((i * row_h, (i + 1) * row_h))
    }

    /// Right (open) and Left (close, up to the script) keys.
    pub fn side_key(&mut self, right: bool) -> Action {
        if self.panel.is_some() {
            if !right {
                self.close_panel();
                return Action::Relayout;
            }
            return Action::None;
        }
        let Some(i) = self.sel.and_then(|s| self.rows.iter().position(|r| *r == s)) else { return Action::None };
        match self.rows[i] {
            Row::Script(s) if self.is_open(s) != right => self.activate(i),
            Row::Block(b) if self.u_is_open(b) != right => self.activate(i),
            Row::Lang(..) | Row::Sub(..) if right => self.activate(i),
            Row::Lang(s, _) => {
                self.sel = Some(Row::Script(s));
                Action::Relayout
            }
            Row::Sub(b, _) => {
                self.sel = Some(Row::Block(b));
                Action::Relayout
            }
            _ => Action::None,
        }
    }

    /// Tooltip under the mouse: (number to tell tooltips apart, text).
    pub fn tip(&self) -> Option<(usize, String)> {
        match self.hover {
            Hover::Cell(i, n) => {
                let Some((_, _, Part::Cells(cps))) = self.panel.as_ref()?.parts.get(i) else { return None };
                let cp = *cps.get(n)?;
                Some((1 << 24 | cp as usize, format!("U+{cp:04X} {}", ucd().title_name(cp).unwrap_or_default())))
            }
            Hover::Badge(i) => {
                let Row::Lang(s, l) = *self.rows.get(i)? else { return None };
                let v = db().langs[self.shown[s].0.langs[l].lang].validity;
                Some((1 << 25 | i, trf("ValidityTip", &[&tr(&format!("Validity{}", v.key()))])))
            }
            Hover::Shaping(i) => {
                let Row::Lang(s, l) = *self.rows.get(i)? else { return None };
                let text = self.shaping_text(&self.shown[s].0.langs[l])?;
                Some((1 << 26 | i, trf("ShapingTip", &[&text])))
            }
            Hover::Bar(i) => {
                let text = match *self.rows.get(i)? {
                    Row::Script(s) => {
                        let r = &self.shown[s].0;
                        let (a, b) = r.share.parts();
                        trf("ScriptBarTip", &[&total_of(r, &self.report.scripts).to_string(), &a.to_string(), &b.to_string()])
                    }
                    Row::Lang(s, l) => bar_tip(&self.shown[s].0.langs[l].count),
                    Row::Block(b) => {
                        let r = &self.ushown[b].0;
                        trf("NofMChars", &[&coverage::grouped(r.have as u64), &coverage::grouped(r.total as u64)])
                    }
                    Row::Sub(b, k) => {
                        let s = &self.ushown[b].0.subs[k];
                        trf("NofMChars", &[&s.have.to_string(), &s.total.to_string()])
                    }
                    Row::Head(_) | Row::SubHead(_) => return None,
                };
                Some((1 << 27 | i, text))
            }
            Hover::PanelBar => Some((
                1 << 28,
                match &self.panel.as_ref()?.kind {
                    PanelKind::Lang { row, .. } => bar_tip(&row.count),
                    PanelKind::Block(r) => trf("NofMChars", &[&coverage::grouped(r.have as u64), &coverage::grouped(r.total as u64)]),
                },
            )),
            Hover::Close => Some((1 << 29, tr("CloseTip"))),
            Hover::Warn => Some((1 << 28 | 1, trf("SumFailedShaping", &[&self.report.failed_shaping.to_string()]))),
            Hover::Link(i, k) => match self.panel.as_ref()?.parts.get(i)? {
                (_, _, Part::Rich(rt)) => Some((1 << 31 | i << 8 | k, rt.links.get(k)?.clone())),
                _ => None,
            },
            Hover::Open(i) => Some((1 << 30 | i, tr(if self.unicode { "OpenBlockTip" } else { "OpenTip" }))),
            // A block or subblock name cut short: in full.
            Hover::Row(i) if self.unicode => {
                let g = self.geo?;
                let (key, room) = match *self.rows.get(i)? {
                    Row::Block(b) => ((self.ushown[b].0.block, usize::MAX), g.ublock.name_end - g.gap - g.ublock.name),
                    Row::Sub(b, k) => ((self.ushown[b].0.block, self.ushown[b].0.subs[k].sub), g.usub.bar - g.gap - g.usub.name),
                    _ => return None,
                };
                let w = self.uname_w.get(&key).copied()?;
                (w > room).then(|| (1 << 23 | i, if key.1 == usize::MAX { blocks::db().blocks[key.0].name.clone() } else { sub_name(key.0, key.1) }))
            }
            _ => None,
        }
    }

    /// The tab as text: for Copy.
    pub fn to_text(&self, title: &str) -> String {
        if self.unicode {
            let d = blocks::db();
            let (full, part, _) = blocks::summary(&self.ureport);
            let mut out = format!(
                "{title}\n{} {}\n{} {} {}\n{} {} {}\n{} {}\n{} {}\n",
                tr("SumUnicodeVersion"),
                d.short_version(),
                tr("SumBlocksDb"),
                d.blocks.len(),
                tr("SumBlocksExcluded"),
                tr("SumCharsDb"),
                coverage::grouped(d.chars as u64),
                tr("SumCharsExcluded"),
                tr("SumFullBlocks"),
                full,
                tr("SumPartBlocks"),
                part
            );
            let (_, font_col, pua_col) = self.usummary_rows();
            for (l, v, w) in font_col.iter().skip(2).chain(&pua_col) {
                out += &format!("{l} {v} {w}\n");
            }
            out.push('\n');
            for (i, (r, _)) in self.ushown.iter().enumerate() {
                let b = &d.blocks[r.block];
                out += &format!("{:04X}\t{}\t{}%\t{}/{}\n", b.start, b.name, r.percent(), r.have, r.total);
                if self.u_is_open(i) {
                    for s in &r.subs {
                        out += &format!("\t{}\t{}/{}\n", sub_name(r.block, s.sub), s.have, s.total);
                    }
                }
            }
            return out;
        }
        let r = &self.report;
        let mut out = format!(
            "{title}\n{} {} {}\n{} {} {}\n{} Hyperglot {}\n\n",
            tr("SumLanguageData"),
            r.total,
            tr("SumLanguages"),
            tr("SumCovered"),
            r.covered,
            tr("SumLanguages"),
            tr("SumDatabase"),
            db().version
        );
        for (i, (s, _)) in self.shown.iter().enumerate() {
            out += &format!("{}\t{}%\t{}/{}\n", s.name, s.percent(), s.covered, total_of(s, &r.scripts));
            if self.is_open(i) {
                for l in &s.langs {
                    let d = &db().langs[l.lang];
                    out += &format!("\t{}\t{}\t{}%\t{}\n", d.name, d.iso, l.percent(), d.speakers.map(coverage::grouped).unwrap_or_default());
                }
            }
        }
        out
    }

    // -- drawing --

    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, st: &State, title: &str, glyphs: Option<&mut Glyphs>) {
        let (Some(g), Some(own)) = (&self.geo, &self.fonts) else { return };
        let p = pad(dpi);
        // While the panel opens or closes, the page shows under it; the open
        // panel covers it from the tab bar to the tool bar.
        let anim = self.anim_progress();
        let page = g.panel.is_none() || anim.is_some();
        if page {
            with_font(dc, f.h1, || {
                gdi::text_color(dc, f.h1_color);
                draw_text(dc, title, &g.title, gdi::LINE);
            });
            let chosen = if st.source == Source::Hyperglot { 0 } else { 1 };
            let hover_part = |h: Hover| match h {
                Hover::Source(i) => Some(i),
                _ => None,
            };
            widgets::segmented(dc, canvas, f.ui, pal, dpi, &g.source, [&tr("SourceHyperglot"), &tr("SourceUnicode")], chosen, hover_part(self.hover), true);
            fill(dc, &rect(0, g.line_y, g.head.right, g.line_y + 1), pal.line);
        }
        let below = rect(p, g.line_y + scale(16, dpi), g.source.frame.right, g.list.bottom.max(g.line_y + scale(16, dpi)));
        if self.no_map {
            with_font(dc, f.ui, || {
                gdi::text_color(dc, pal.dim);
                draw_text(dc, &tr("NoUnicodeMap"), &below, gdi::WRAP);
            });
            return;
        }
        if page {
            if self.unicode {
                self.paint_usummary(dc, f, own, pal, dpi, g);
                self.paint_ulist(dc, canvas, f, pal, dpi, g, st);
            } else {
                self.paint_summary(dc, canvas, f, own, pal, dpi, g, st);
                self.paint_list(dc, canvas, f, own, pal, dpi, g, st);
            }
            // The filter row.
            fill(dc, &g.filter, pal.back);
            fill(dc, &rect(0, g.filter.top, g.filter.right, g.filter.top + 1), pal.line);
            widgets::filter_row_icons(dc, canvas, pal, dpi, &g.filter, g.funnel_x, !self.filter.is_empty(), self.hover == Hover::Clear);
        }
        // The tool bar (Unicode: empty for now).
        fill(dc, &g.toolbar, pal.bar);
        fill(dc, &rect(0, g.toolbar.top, g.toolbar.right, g.toolbar.top + 1), pal.line);
        if self.unicode {
            for (i, (flag, key)) in USWITCHES.iter().enumerate() {
                widgets::switch(dc, canvas, f.ui, pal, dpi, &g.switches[i], st.flag(*flag), true, &tr(key), self.hover == Hover::Flag(*flag));
            }
            self.paint_panel_frame(dc, canvas, f, own, pal, dpi, g, anim, glyphs);
            return;
        }
        for (i, (flag, key)) in SWITCHES.iter().enumerate() {
            widgets::switch(dc, canvas, f.ui, pal, dpi, &g.switches[i], st.flag(*flag), true, &tr(key), self.hover == Hover::Flag(*flag));
        }
        with_font(dc, f.ui, || {
            gdi::text_color(dc, pal.text);
            draw_text(dc, &tr("CharacterSets"), &g.sets_label, gdi::LINE | DT_RIGHT);
        });
        let sets_hover = match self.hover {
            Hover::Sets(i) => Some(i),
            _ => None,
        };
        widgets::segmented(dc, canvas, f.ui, pal, dpi, &g.sets, [&tr("SetsBase"), &tr("SetsAll")], st.options.all_sets as usize, sets_hover, true);
        self.paint_panel_frame(dc, canvas, f, own, pal, dpi, g, anim, glyphs);
    }

    /// The panel: open, opening (fades in) or closing
    /// (fades out).
    #[allow(clippy::too_many_arguments)]
    fn paint_panel_frame(&self, dc: HDC, canvas: Canvas, f: &PageFonts, own: &OwnFonts, pal: &Palette, dpi: i32, g: &Geo, anim: Option<(bool, f32)>, glyphs: Option<&mut Glyphs>) {
        let ease_out = |t: f32| 1.0 - (1.0 - t).powi(3);
        // Opening: fades in and rises 16 px to its place; closing: fades
        // out and sinks 8 px (as the glyph panel of Glyphs).
        let (up, down) = (scale(16, dpi) as f32, scale(8, dpi) as f32);
        let frame = match (&g.panel, &self.panel, anim) {
            (Some(pg), Some(p), Some((true, t))) => Some((p, *pg, self.panel_top, ease_out(t), ((1.0 - ease_out(t)) * up) as i32)),
            (Some(pg), Some(p), _) => Some((p, *pg, self.panel_top, 1.0, 0)),
            (None, _, Some((false, t))) => self.anim.as_ref().and_then(|a| a.closing.as_ref()).map(|(p, pg, top)| (p, *pg, *top, 1.0 - t * t, (t * t * down) as i32)),
            _ => None,
        };
        if let Some((panel, pg, top, alpha, dy)) = frame {
            let mv = |r: RECT| rect(r.left, r.top + dy, r.right, r.bottom + dy);
            let pg = PanelGeo { frame: mv(pg.frame), title: mv(pg.title), close: mv(pg.close), body: mv(pg.body), ..pg };
            self.paint_panel(dc, canvas, f, own, pal, dpi, g, panel, &pg, top, alpha, glyphs);
        }
    }

    /// Unicode: the facts of the summary, (label, value, words after it):
    /// the database; the font in two columns.
    #[allow(clippy::type_complexity)]
    fn usummary_rows(&self) -> (Vec<(String, String, String)>, Vec<(String, String, String)>, Vec<(String, String, String)>) {
        let d = blocks::db();
        let (full, part, have) = blocks::summary(&self.ureport);
        let of_font = |n: usize| trf("SumOfFontChars", &[&share(n, self.font_chars)]);
        let db_col = vec![
            (tr("SumUnicodeVersion"), d.short_version(), String::new()),
            (tr("SumBlocksDb"), d.blocks.len().to_string(), tr("SumBlocksExcluded")),
            (tr("SumCharsDb"), coverage::grouped(d.chars as u64), tr("SumCharsExcluded")),
        ];
        let font_col = vec![
            (tr("SumFullBlocks"), full.to_string(), String::new()),
            (tr("SumPartBlocks"), part.to_string(), String::new()),
            (tr("SumDbChars"), coverage::grouped(have as u64), of_font(have)),
        ];
        let pua_col = vec![(tr("SumPuaChars"), coverage::grouped(self.pua as u64), of_font(self.pua))];
        (db_col, font_col, pua_col)
    }

    /// Unicode: the heads of the columns (Database, Font) and their facts.
    fn paint_usummary(&self, dc: HDC, f: &PageFonts, own: &OwnFonts, pal: &Palette, dpi: i32, g: &Geo) {
        let p = pad(dpi);
        let (db_col, font_col, pua_col) = self.usummary_rows();
        let (lx, vx, row0) = g.u_col2;
        let (lx3, vx3, row3) = g.u_col3;
        let flags = DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX;
        let asc = with_font(dc, f.ui, || gdi::ascent(dc));
        let semi_asc = with_font(dc, own.semi, || gdi::ascent(dc));
        let top = g.sum_rows[0];
        let base = |row: i32| top + row * g.sum_row_h + (g.sum_row_h - g.line_h) / 2 + asc;
        let at = |x: i32, row: i32, a: i32| rect(x, base(row) - a, g.source.frame.right, base(row) - a + g.sum_row_h * 2);
        for (x, row, key) in [(p, 0, "SumHeadDatabase"), (lx, row0, "SumHeadFont")] {
            with_font(dc, own.semi, || {
                gdi::text_color(dc, pal.dim);
                draw_text(dc, &tr(key), &at(x, row, semi_asc), flags);
            });
        }
        let cols = db_col
            .iter()
            .enumerate()
            .map(|(i, r)| (p, g.sum_value_x, 1 + i as i32, r))
            .chain(font_col.iter().enumerate().map(|(i, r)| (lx, vx, row0 + 1 + i as i32, r)))
            .chain(pua_col.iter().enumerate().map(|(i, r)| (lx3, vx3, row3 + i as i32, r)));
        for (label_x, value_x, row, (label, value, words)) in cols {
            with_font(dc, f.ui, || {
                gdi::text_color(dc, pal.dim);
                draw_text(dc, label, &at(label_x, row, asc), flags);
                gdi::text_color(dc, pal.text);
                draw_text(dc, value, &at(value_x, row, asc), flags);
                if !words.is_empty() {
                    let w = text_width(dc, &format!("{value} "));
                    gdi::text_color(dc, pal.dim);
                    draw_text(dc, words, &at(value_x + w, row, asc), flags);
                }
            });
        }
    }

    /// Unicode: the column heads (sorting) and the rows of blocks and subblocks.
    #[allow(clippy::too_many_arguments)]
    fn paint_ulist(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, g: &Geo, st: &State) {
        let p = pad(dpi);
        let d = blocks::db();
        let c = &g.ublock;
        let sc = &g.usub;
        let flags = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        let head = |top: i32, places: &[(Option<Column>, i32, i32, &str, bool)]| {
            with_font(dc, f.bold, || {
                for &(col, l, r, key, right) in places {
                    let arrow = match col.and_then(|c| st.blocks.arrow(c)) {
                        Some(Dir::Down) => " \u{2193}",
                        Some(Dir::Up) => " \u{2191}",
                        None => "",
                    };
                    let hot = col.is_some_and(|c| self.hover == Hover::Head(false, c));
                    gdi::text_color(dc, if hot { pal.accent } else { pal.dim });
                    draw_text(dc, &format!("{}{arrow}", tr(key)), &rect(l, top, r, top + g.row_h), flags | if right { DT_RIGHT } else { DT_LEFT });
                }
            });
        };
        head(
            g.head.top,
            &[
                (Some(Column::Count), c.start, c.name, "ColStart", false),
                (Some(Column::Name), c.name, c.bar, "ColBlock", false),
                (Some(Column::Coverage), c.bar, c.percent_end, "ColCoverage", false),
                (None, c.percent_end, c.chars_end, "ColChars", true),
            ],
        );
        fill(dc, &rect(p, g.head.bottom - 1, g.right, g.head.bottom), pal.line);
        gdi::clip(dc, &g.list);
        if self.rows.is_empty() {
            with_font(dc, f.ui, || {
                gdi::text_color(dc, pal.dim);
                draw_text(dc, &tr("NothingFound"), &rect(p, g.list.top + g.row_h / 2, g.right, g.list.bottom), gdi::WRAP);
            });
        }
        let mut bars: Vec<(RECT, u32)> = Vec::new();
        let mut marks: Vec<(RECT, icons::Icon, u32)> = Vec::new();
        let first = (self.top / g.row_h).max(0) as usize;
        for (i, row) in self.rows.iter().enumerate().skip(first) {
            let t = g.list.top - self.top + i as i32 * g.row_h;
            if t >= g.list.bottom {
                break;
            }
            let b = t + g.row_h;
            let hot = matches!(self.hover, Hover::Row(h) | Hover::Bar(h) | Hover::Open(h) if h == i);
            let selected = self.sel == Some(*row);
            let back = |left: i32| {
                if hot || selected {
                    fill(dc, &rect(left, t, g.right + scale(6, dpi), b), pal.hover);
                }
                if selected {
                    fill(dc, &rect(left, t, left + scale(2, dpi).max(2), b), pal.accent);
                }
            };
            let bh = scale(8, dpi);
            let bar_at = |l: i32, r: i32| rect(l, t + (g.row_h - bh) / 2, r, t + (g.row_h - bh) / 2 + bh);
            match *row {
                Row::Block(k) => {
                    back(p - scale(6, dpi));
                    let r = &self.ushown[k].0;
                    let blk = &d.blocks[r.block];
                    let shape = if self.u_is_open(k) { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
                    marks.push((rect(p, t, p + scale(16, dpi), b), shape, pal.dim));
                    with_font(dc, f.ui, || {
                        gdi::text_color(dc, if r.have > 0 { pal.text } else { pal.dim });
                        draw_text(dc, &format!("{:04X}", blk.start), &rect(c.start, t, c.name - g.gap, b), gdi::LINE);
                        draw_text(dc, &blk.name, &rect(c.name, t, c.name_end - g.gap, b), gdi::LINE);
                        draw_text(dc, &format!("{}%", r.percent()), &rect(c.bar_end, t, c.percent_end, b), flags | DT_RIGHT);
                        draw_text(dc, &format!("{}/{}", coverage::grouped(r.have as u64), coverage::grouped(r.total as u64)), &rect(c.percent_end, t, c.chars_end, b), flags | DT_RIGHT);
                    });
                    bars.push((bar_at(c.bar, c.bar_end), r.percent()));
                }
                Row::SubHead(_) => {
                    head(t, &[(None, sc.name, sc.bar, "ColSubblock", false), (None, sc.bar, sc.percent_end, "ColCoverage", false), (None, sc.percent_end, sc.count_end, "ColChars", true)]);
                    fill(dc, &rect(sc.name, b - 1, g.right, b), pal.line);
                }
                Row::Sub(k, j) => {
                    back(sc.name - scale(6, dpi));
                    let r = &self.ushown[k].0;
                    let s = &r.subs[j];
                    if hot {
                        let on = matches!(self.hover, Hover::Open(_));
                        let br = self.open_button_at(g, i, sc.name, dpi);
                        if on {
                            fill(dc, &br, pal.hover);
                        }
                        marks.push((br, icons::PANEL_TOP, if on { pal.accent } else { pal.dim }));
                    }
                    with_font(dc, f.ui, || {
                        gdi::text_color(dc, if s.have > 0 { pal.text } else { pal.dim });
                        draw_text(dc, &sub_name(r.block, s.sub), &rect(sc.name, t, sc.bar - g.gap, b), gdi::LINE);
                        draw_text(dc, &format!("{}%", blocks::percent(s.have, s.total)), &rect(sc.bar_end, t, sc.percent_end, b), flags | DT_RIGHT);
                        draw_text(dc, &format!("{}/{}", s.have, s.total), &rect(sc.percent_end, t, sc.count_end, b), flags | DT_RIGHT);
                    });
                    bars.push((bar_at(sc.bar, sc.bar_end), blocks::percent(s.have, s.total)));
                }
                _ => {}
            }
        }
        gdi::flush();
        for (r, pct) in bars {
            widgets::progress(canvas, pal, &r, pct, 0, &g.list);
        }
        for (r, shape, color) in marks {
            widgets::icon(canvas, shape, &r, scale(16, dpi), color, &g.list);
        }
        gdi::unclip(dc);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_summary(&self, dc: HDC, canvas: Canvas, f: &PageFonts, own: &OwnFonts, pal: &Palette, dpi: i32, g: &Geo, st: &State) {
        let p = pad(dpi);
        let r = &self.report;
        let rows = [
            (tr("SumLanguageData"), Some(r.total.to_string()), tr("SumLanguages")),
            (tr("SumCovered"), Some(r.covered.to_string()), tr("SumLanguages")),
            (tr("SumDatabase"), None, format!("Hyperglot {}", db().version)),
        ];
        // One baseline per row: where text centred in the row stands; each
        // font is placed by its own ascent (the numbers are larger).
        let flags = DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX;
        let (asc_ui, asc_num) = (with_font(dc, f.ui, || gdi::ascent(dc)), with_font(dc, own.num, || gdi::ascent(dc)));
        for (i, (label, num, word)) in rows.iter().enumerate() {
            let base = g.sum_rows[i] + (g.sum_row_h - g.line_h) / 2 + asc_ui;
            let at = |x: i32, asc: i32| rect(x, base - asc, g.source.frame.right, base - asc + g.sum_row_h * 2);
            with_font(dc, f.ui, || {
                gdi::text_color(dc, pal.dim);
                draw_text(dc, label, &at(p, asc_ui), flags);
            });
            let mut x = g.sum_value_x;
            if let Some(n) = num {
                let w = with_font(dc, own.num, || {
                    gdi::text_color(dc, pal.text);
                    draw_text(dc, n, &at(x, asc_num), flags);
                    text_width(dc, n)
                });
                x += w + scale(5, dpi);
            }
            with_font(dc, f.ui, || {
                gdi::text_color(dc, pal.text);
                draw_text(dc, word, &at(x, asc_ui), flags);
            });
        }
        // Languages with every character that fail shaping: a warning sign,
        // its tooltip tells.
        if let Some(r) = g.warn {
            gdi::flush();
            widgets::icon(canvas, icons::TRIANGLE_ALERT, &r, scale(14, dpi), pal.warn, &r);
        }
        with_font(dc, f.ui, || {
            gdi::text_color(dc, pal.dim);
            draw_text(dc, &tr("Include"), &g.include, gdi::LINE);
        });
        for (i, (flag, key)) in CHECKS.iter().enumerate() {
            widgets::checkbox(dc, canvas, f.ui, pal, dpi, &g.checks[i], st.flag(*flag), &tr(key), self.hover == Hover::Flag(*flag));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn heads(&self, dc: HDC, f: &PageFonts, pal: &Palette, c: &Cols, top: i32, h: i32, langs: bool, sort: &Sort) {
        let names = if langs { ["ColLanguage", "ColCoverage", "ColSpeakers"] } else { ["ColScript", "ColCoverage", "ColLangs"] };
        let places = [(Column::Name, c.name, c.bar), (Column::Coverage, c.bar, c.percent_end), (Column::Count, c.percent_end, c.count_end)];
        with_font(dc, f.bold, || {
            for ((col, l, r), key) in places.into_iter().zip(names) {
                let arrow = match sort.arrow(col) {
                    Some(Dir::Down) => " \u{2193}",
                    Some(Dir::Up) => " \u{2191}",
                    None => "",
                };
                gdi::text_color(dc, if self.hover == Hover::Head(langs, col) { pal.accent } else { pal.dim });
                let right = if col == Column::Count { DT_RIGHT } else { DT_LEFT };
                draw_text(dc, &format!("{}{arrow}", tr(key)), &rect(l, top, r, top + h), right | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_list(&self, dc: HDC, canvas: Canvas, f: &PageFonts, own: &OwnFonts, pal: &Palette, dpi: i32, g: &Geo, st: &State) {
        let p = pad(dpi);
        self.heads(dc, f, pal, &g.script, g.head.top, g.row_h, false, &st.scripts);
        fill(dc, &rect(p, g.head.bottom - 1, g.right, g.head.bottom), pal.line);
        gdi::clip(dc, &g.list);
        if self.rows.is_empty() {
            with_font(dc, f.ui, || {
                gdi::text_color(dc, pal.dim);
                draw_text(dc, &tr("NothingFound"), &rect(p, g.list.top + g.row_h / 2, g.right, g.list.bottom), gdi::WRAP);
            });
        }
        let mut bars: Vec<(RECT, (u32, u32))> = Vec::new();
        let mut marks: Vec<(RECT, icons::Icon, u32)> = Vec::new();
        let mut signs: Vec<(RECT, Shaping)> = Vec::new();
        let first = (self.top / g.row_h).max(0) as usize;
        for (i, row) in self.rows.iter().enumerate().skip(first) {
            let t = g.list.top - self.top + i as i32 * g.row_h;
            if t >= g.list.bottom {
                break;
            }
            let b = t + g.row_h;
            let hot = matches!(self.hover, Hover::Row(h) | Hover::Bar(h) | Hover::Open(h) | Hover::Badge(h) | Hover::Shaping(h) if h == i);
            let selected = self.sel == Some(*row);
            let line = |left: i32| rect(left, t, g.right + scale(6, dpi), b);
            let back = |left: i32| {
                if hot || selected {
                    fill(dc, &line(left), pal.hover);
                }
                if selected {
                    fill(dc, &rect(left, t, left + scale(2, dpi).max(2), b), pal.accent);
                }
            };
            let (c, name, (percent, parts, supported), text) = match *row {
                Row::Block(_) | Row::SubHead(_) | Row::Sub(..) => continue,
                Row::Head(_) => {
                    self.heads(dc, f, pal, &g.lang, t, g.row_h, true, &st.langs);
                    fill(dc, &rect(g.lang.name, b - 1, g.right, b), pal.line);
                    continue;
                }
                Row::Script(s) => {
                    back(p - scale(6, dpi));
                    let r = &self.shown[s].0;
                    let shape = if self.is_open(s) { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
                    marks.push((rect(p, t, p + scale(16, dpi), b), shape, pal.dim));
                    let bar = (r.percent(), r.share.parts(), r.share.supported);
                    (&g.script, r.name.as_str(), bar, format!("{}/{}", r.covered, total_of(r, &self.report.scripts)))
                }
                Row::Lang(s, l) => {
                    back(g.lang.name - scale(6, dpi));
                    let r = &self.shown[s].0.langs[l];
                    let d = &db().langs[r.lang];
                    if hot {
                        let on = matches!(self.hover, Hover::Open(_));
                        let br = self.open_button(g, i, dpi);
                        if on {
                            fill(dc, &br, pal.hover);
                        }
                        marks.push((br, icons::PANEL_TOP, if on { pal.accent } else { pal.dim }));
                    }
                    // Ⓥ Ⓟ Ⓓ: how reliable the data is, right after the name;
                    // then the shaping sign.
                    let letter = char::from_u32(0x24B6 + (d.validity.letter() as u32 - 'A' as u32)).unwrap_or(' ');
                    let (badge, sign) = self.marks_at(g, s, l, dpi);
                    with_font(dc, own.badge, || {
                        gdi::text_color(dc, pal.dim);
                        draw_text(dc, &letter.to_string(), &rect(badge.start, t, badge.end + scale(4, dpi), b), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                    });
                    if let Some(sx) = sign {
                        let sz = sign_size(dpi);
                        let top = t + (g.row_h - sz) / 2;
                        signs.push((rect(sx.start, top, sx.start + sz, top + sz), r.shaping));
                    }
                    let bar = (r.percent(), r.count.parts(), r.count.supported());
                    (&g.lang, d.name.as_str(), bar, d.speakers.map_or("\u{2014}".to_string(), coverage::grouped))
                }
            };
            let name_end = if matches!(row, Row::Lang(..)) { c.bar - scale(48, dpi) } else { c.bar - scale(8, dpi) };
            with_font(dc, f.ui, || {
                gdi::text_color(dc, if supported { pal.text } else { pal.dim });
                draw_text(dc, name, &rect(c.name, t, name_end, b), gdi::LINE);
                let right = DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
                draw_text(dc, &format!("{percent}%"), &rect(c.bar_end, t, c.percent_end, b), right);
                draw_text(dc, &text, &rect(c.percent_end, t, c.count_end, b), right);
            });
            let bh = scale(8, dpi);
            bars.push((rect(c.bar, t + (g.row_h - bh) / 2, c.bar_end, t + (g.row_h - bh) / 2 + bh), parts));
        }
        gdi::flush();
        for (r, (own_p, shared_p)) in bars {
            widgets::progress(canvas, pal, &r, own_p, shared_p, &g.list);
        }
        for (r, shape, color) in marks {
            widgets::icon(canvas, shape, &r, scale(16, dpi), color, &g.list);
        }
        for (r, state) in signs {
            draw_sign(dc, canvas, own, pal, dpi, &r, state, &g.list);
        }
        gdi::unclip(dc);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_panel(
        &self,
        dc: HDC,
        canvas: Canvas,
        f: &PageFonts,
        own: &OwnFonts,
        pal: &Palette,
        dpi: i32,
        g: &Geo,
        panel: &Panel,
        pg: &PanelGeo,
        panel_top: i32,
        alpha: f32,
        mut glyphs: Option<&mut Glyphs>,
    ) {
        let Some(chars) = &self.chars else { return };
        let fr = &pg.frame;
        // Fading: what is drawn now (the list, the tool bar) is kept; the
        // page under the panel is cleared, the panel drawn, then mixed with
        // what was kept.
        gdi::flush();
        let area = rect(0, g.top, canvas.w, canvas.h);
        let kept = (alpha < 1.0).then(|| widgets::snapshot(canvas, &area));
        if kept.is_some() {
            fill(dc, &rect(0, g.top, canvas.w, g.toolbar.top.max(g.top)), pal.back);
            gdi::flush();
        }
        // The panel ends on the line of the tool bar: moving (opening,
        // closing) it goes under the tool bar, which is kept and put back.
        let bottom = g.toolbar.top.max(g.top) + 1;
        let tool_bar = rect(0, bottom, canvas.w, canvas.h);
        let under = widgets::snapshot(canvas, &tool_bar);
        fill(dc, fr, pal.line);
        fill(dc, &rect(fr.left + 1, fr.top + 1, fr.right - 1, fr.bottom - 1), pal.back);
        let title = match &panel.kind {
            PanelKind::Lang { row, .. } => db().langs[row.lang].name.clone(),
            PanelKind::Block(r) => blocks::db().blocks[r.block].name.clone(),
        };
        with_font(dc, own.title, || {
            gdi::text_color(dc, pal.text);
            draw_text(dc, &title, &pg.title, gdi::LINE);
        });
        fill(dc, &rect(fr.left + 1, pg.body.top - 1, fr.right - 1, pg.body.top), pal.line);
        let hot = self.hover == Hover::Close;
        if hot {
            fill(dc, &pg.close, pal.hover);
        }
        gdi::flush();
        widgets::icon(canvas, icons::X, &pg.close, scale(16, dpi), if hot { pal.text } else { pal.dim }, fr);

        gdi::clip(dc, &pg.body);
        let body = &pg.body;
        // Marks sit on a dotted circle: those of the orthography; in a block,
        // the combining characters.
        let orth = match &panel.kind {
            PanelKind::Lang { row, .. } => Some(&db().langs[row.lang].orths[row.orth]),
            PanelKind::Block(_) => None,
        };
        let marks = |c: u32| match orth {
            Some(o) => o.base_marks.contains(&c) || o.auxiliary_marks.contains(&c) || o.required_marks.contains(&c),
            None => ucd().name(c).is_some_and(|n| n.starts_with("COMBINING")),
        };
        let mut jobs: Vec<(u32, RECT)> = Vec::new();
        let mut bar = None;
        let line_h = with_font(dc, f.ui, || line_height(dc));
        let text = |font: HFONT, color: u32, s: &str, r: &RECT, flags: u32| {
            with_font(dc, font, || {
                gdi::text_color(dc, color);
                draw_text(dc, s, r, flags);
            })
        };
        for (i, (y, h, part)) in panel.parts.iter().enumerate() {
            let t = body.top - panel_top + y;
            if t + h < body.top || t > body.bottom {
                continue;
            }
            let r = rect(pg.left, t, pg.right, t + h);
            match part {
                Part::Facts(cols) => {
                    let (places, _) = facts_layout(dc, f, cols, pg, dpi);
                    for (label, value, lr, vr) in places {
                        let (lr, vr) = (lr.moved(t), vr.moved(t));
                        text(f.ui, pal.dim, &label, &lr, gdi::WRAP);
                        text(f.ui, pal.text, &value, &vr, gdi::WRAP);
                    }
                }
                Part::Pairs(rows) => {
                    let mut y = t;
                    for (label, value) in rows {
                        let vh = with_font(dc, f.ui, || text_height(dc, value, pg.right - pg.value_x)).max(line_h);
                        text(f.ui, pal.dim, label, &rect(pg.left, y, pg.value_x, y + line_h), gdi::LINE);
                        text(f.ui, pal.text, value, &rect(pg.value_x, y, pg.right, y + vh), gdi::WRAP);
                        y += vh;
                    }
                }
                Part::Text(s) => text(f.ui, pal.text, s, &r, gdi::WRAP),
                Part::Note(s) => text(own.italic, pal.dim, s, &r, gdi::WRAP),
                Part::Figures(rows) => {
                    // One baseline per line: each font by its own ascent.
                    let lh = self.figure_line_h(dc, f);
                    let (asc_ui, asc_num) = (with_font(dc, f.ui, || gdi::ascent(dc)), with_font(dc, own.num, || gdi::ascent(dc)));
                    let flags = DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX;
                    for (k, (label, runs)) in rows.iter().enumerate() {
                        let base = t + k as i32 * lh + asc_num.max(asc_ui);
                        text(f.ui, pal.dim, label, &rect(pg.left, base - asc_ui, pg.value_x, base - asc_ui + lh), flags);
                        let mut x = pg.value_x;
                        for (run, big) in runs {
                            let (font, asc) = if *big { (own.num, asc_num) } else { (f.ui, asc_ui) };
                            let w = with_font(dc, font, || text_width(dc, run));
                            text(font, pal.text, run, &rect(x, base - asc, pg.right, base - asc + lh), flags);
                            x += w;
                        }
                    }
                }
                Part::Bar(pct, bar_parts) => {
                    let s = format!("{pct}%");
                    let w = with_font(dc, f.ui, || text_width(dc, "100%"));
                    text(f.ui, pal.text, &s, &rect(r.right - w - 1, r.top, r.right, r.bottom), gdi::LINE | DT_RIGHT);
                    let bh = scale(8, dpi);
                    let bt = t + (h - bh) / 2;
                    bar = Some((rect(pg.left, bt, r.right - w - scale(16, dpi), bt + bh), *bar_parts));
                }
                Part::Heading(s, n) => {
                    let w = with_font(dc, f.bold, || text_width(dc, s));
                    // The subblock the panel was opened from: lit as a search hit.
                    if panel.mark == Some(i) {
                        let nw = with_font(dc, f.ui, || text_width(dc, n));
                        let px = scale(4, dpi);
                        fill(dc, &rect(pg.left - px, t - 1, pg.left + w + scale(10, dpi) + nw + px, t + line_h + 1), pal.found);
                    }
                    text(f.bold, pal.text, s, &r, gdi::LINE);
                    text(f.ui, pal.dim, n, &rect(pg.left + w + scale(10, dpi), t, r.right, r.bottom), gdi::LINE);
                }
                Part::Rich(rt) => {
                    let flags = DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX;
                    if rt.bullet {
                        text(f.ui, pal.dim, "\u{2022}", &rect(pg.left + scale(4, dpi), t, pg.right, t + line_h), flags);
                    }
                    for (x, line, w, s, link) in &rt.runs {
                        let y = t + line * line_h;
                        let r = rect(*x, y, x + w + scale(2, dpi), y + line_h);
                        match link {
                            Some(k) => {
                                let hot = self.hover == Hover::Link(i, *k);
                                // One colour for links and accents: under the mouse a shade darker
                                // (lighter in the dark theme).
                                text(f.link, if hot { icons::mix(pal.accent, pal.text, 40) } else { pal.accent }, s, &r, flags);
                            }
                            None => text(f.ui, if rt.dim { pal.dim } else { pal.text }, s, &r, flags),
                        }
                    }
                }
                Part::Cells(cps) => {
                    let (cw, ch) = cell_size(dpi);
                    let per = ((pg.right - pg.left) / cw).max(1);
                    let from = ((body.top - t) / ch).max(0) * per;
                    for (n, &cp) in cps.iter().enumerate().skip(from as usize) {
                        let (cx, cy) = (pg.left + n as i32 % per * cw, t + n as i32 / per * ch);
                        if cy > body.bottom {
                            break;
                        }
                        let cell = rect(cx, cy, cx + cw + 1, cy + ch + 1);
                        let has = chars.has(cp);
                        let hover = self.hover == Hover::Cell(i, n);
                        let mut back = if has { pal.back } else { icons::mix(pal.back, pal.caution, 40) };
                        if hover {
                            back = icons::mix(back, pal.dim, 40);
                        }
                        fill(dc, &cell, back);
                        gdi::frame(dc, &cell, pal.line);
                        let mut gr = rect(cx + 1, cy + 1, cx + cw, cy + ch);
                        gr.bottom -= plaque_h(dpi);
                        let plaque = rect(gr.left, gr.bottom, gr.right, cy + ch);
                        fill(dc, &plaque, if has { pal.head } else { icons::mix(pal.head, pal.caution, 40) });
                        text(own.code, pal.dim, &format!("{cp:04X}"), &plaque, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                        if has {
                            jobs.push((cp, gr));
                        } else if let Some(c) = char::from_u32(cp) {
                            // The system font; a mark sits on a dotted circle.
                            let s = if marks(cp) { format!("\u{25cc}{c}") } else { c.to_string() };
                            text(own.cell, pal.text, &s, &gr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                        }
                    }
                }
            }
        }
        gdi::flush();
        if let Some((r, (a, b))) = bar {
            widgets::progress(canvas, pal, &r, a, b, body);
        }
        if let Some(gl) = glyphs.as_mut() {
            gl.set_foreground(pal.text);
            for (cp, r) in jobs {
                draw_glyph(canvas, gl, cp, &r, scale(22, dpi), pal.text, body);
            }
        }
        gdi::unclip(dc);
        // The tool bar back; the shadow of the panel, as that of the menus,
        // over the page and the tool bar (not over the tab bar).
        gdi::flush();
        widgets::fade_over(canvas, &tool_bar, &under, 0.0);
        let dark = pal.back & 0xFF < 0x80;
        let shown = rect(fr.left, fr.top, fr.right, fr.bottom.min(bottom));
        widgets::panel_shadow(canvas, &shown, dpi, dark, &area);
        if let Some(kept) = kept {
            widgets::fade_over(canvas, &area, &kept, alpha);
        }
    }
}

/// Lay out text for the panel: words on lines between the content edges
/// (after a bullet: with a hanging indent); web addresses become links. A
/// word longer than the line (a long address) breaks anywhere.
fn rich_layout(dc: HDC, f: &PageFonts, text: &str, bullet: bool, dim: bool, g: &PanelGeo, dpi: i32) -> Rich {
    let left = g.left + if bullet { scale(18, dpi) } else { 0 };
    let right = g.right.max(left + 1);
    let mut r = Rich { bullet, dim, runs: Vec::new(), links: Vec::new(), lines: 1, line_h: with_font(dc, f.ui, || line_height(dc)) };
    let width_in = |font: HFONT, s: &str| with_font(dc, font, || text_width(dc, s));
    let space = width_in(f.ui, " ");
    let (mut x, mut line) = (left, 0);
    for word in text.split_whitespace() {
        let segs = split_link(word, &mut r.links);
        let font = |l: &Option<usize>| if l.is_some() { f.link } else { f.ui };
        let w: i32 = segs.iter().map(|(s, l)| width_in(font(l), s)).sum();
        if x > left && x + space + w > right {
            (x, line) = (left, line + 1);
        } else if x > left {
            x += space;
        }
        for (seg, link) in segs {
            let mut rest: Vec<char> = seg.chars().collect();
            while !rest.is_empty() {
                let s: String = rest.iter().collect();
                let sw = width_in(font(&link), &s);
                if x + sw <= right || rest.len() == 1 {
                    r.runs.push((x, line, sw, s, link));
                    x += sw;
                    break;
                }
                // The longest beginning that fits; at least one character.
                let mut n = rest.len() - 1;
                while n > 1 && x + width_in(font(&link), &rest[..n].iter().collect::<String>()) > right {
                    n -= 1;
                }
                if n <= 1 && x > left {
                    (x, line) = (left, line + 1);
                    continue;
                }
                let head: String = rest[..n].iter().collect();
                let hw = width_in(font(&link), &head);
                r.runs.push((x, line, hw, head, link));
                rest.drain(..n);
                (x, line) = (left, line + 1);
            }
        }
    }
    r.lines = line + 1;
    r
}

/// A word split into its parts: a web address becomes a link (the
/// punctuation after it does not belong to it).
fn split_link(word: &str, links: &mut Vec<String>) -> Vec<(String, Option<usize>)> {
    let Some(at) = word.find("https://").or_else(|| word.find("http://")) else { return vec![(word.to_string(), None)] };
    let (head, url) = word.split_at(at);
    let opens = url.matches('(').count();
    let mut end = url.len();
    while let Some(c) = url[..end].chars().last() {
        let closes = url[..end].matches(')').count();
        if matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '"' | ']' | '>') || (c == ')' && closes > opens) {
            end -= c.len_utf8();
        } else {
            break;
        }
    }
    let mut out = Vec::new();
    if !head.is_empty() {
        out.push((head.to_string(), None));
    }
    links.push(url[..end].to_string());
    out.push((url[..end].to_string(), Some(links.len() - 1)));
    if end < url.len() {
        out.push((url[end..].to_string(), None));
    }
    out
}

trait Moved {
    fn moved(self, dy: i32) -> RECT;
}

impl Moved for RECT {
    fn moved(self, dy: i32) -> RECT {
        rect(self.left, self.top + dy, self.right, self.bottom + dy)
    }
}

/// Places of the facts of the panel: (label, value, label rect, value rect)
/// relative to the top of the part, and the height. Three columns side by
/// side when there is room, else one under another.
fn facts_layout(dc: HDC, f: &PageFonts, cols: &[Vec<(String, String)>], g: &PanelGeo, dpi: i32) -> (Vec<(String, String, RECT, RECT)>, i32) {
    let width = g.right - g.left;
    let side = width >= scale(600, dpi);
    let line_h = with_font(dc, f.ui, || line_height(dc));
    let mut out = Vec::new();
    let (mut y0, mut bottom) = (0, 0);
    for (ci, col) in cols.iter().enumerate() {
        let (left, right) = if side {
            let w = width / cols.len().max(1) as i32;
            (g.left + ci as i32 * w, g.left + (ci as i32 + 1) * w - scale(12, dpi))
        } else {
            (g.left, g.right)
        };
        let lw = if ci == 0 || !side {
            g.value_x - g.left - scale(16, dpi)
        } else {
            with_font(dc, f.ui, || col.iter().map(|(l, _)| text_width(dc, l)).max().unwrap_or(0))
        };
        let vx = left + lw + scale(16, dpi);
        let mut y = if side { 0 } else { y0 };
        for (label, value) in col {
            let vh = with_font(dc, f.ui, || text_height(dc, value, (right - vx).max(1))).max(line_h);
            out.push((label.clone(), value.clone(), rect(left, y, vx, y + line_h), rect(vx, y, right.max(vx + 1), y + vh)));
            y += vh;
        }
        bottom = bottom.max(y);
        y0 = y;
    }
    (out, bottom)
}

/// The shaping sign: a square with an S. Passed: grey; failed: the warning
/// colour; not checked: an outline.
#[allow(clippy::too_many_arguments)]
fn draw_sign(dc: HDC, canvas: Canvas, own: &OwnFonts, pal: &Palette, dpi: i32, r: &RECT, state: Shaping, clip: &RECT) {
    let (l, t, rr, b) = (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
    let rad = scale(3, dpi) as f32;
    let (fill_c, letter) = match state {
        Shaping::Failed => (Some(pal.warn), pal.back),
        Shaping::Passed => (Some(pal.dim), pal.back),
        _ => (None, pal.dim),
    };
    match fill_c {
        Some(c) => canvas.round_rect(l, t, rr, b, rad, c, clip),
        None => {
            canvas.round_rect(l, t, rr, b, rad, pal.dim, clip);
            canvas.round_rect(l + 1.0, t + 1.0, rr - 1.0, b - 1.0, rad - 1.0, pal.back, clip);
        }
    }
    with_font(dc, own.sign, || {
        gdi::text_color(dc, letter);
        draw_text(dc, "S", r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    });
}

fn set_name(s: Set) -> String {
    tr(s.key())
}

fn bar_tip(c: &coverage::Count) -> String {
    trf("BarTip", &[&c.have.to_string(), &c.total.to_string(), &c.own_have.to_string(), &(c.have - c.own_have).to_string()])
}

/// Which column of the head of the blocks is at `x`: Start (as
/// `Column::Count`), Block (`Column::Name`), Coverage.
fn ucolumn_at(c: &UCols, x: i32) -> Column {
    if x < c.name {
        Column::Count
    } else if x < c.bar {
        Column::Name
    } else {
        Column::Coverage
    }
}

/// Which column of a head is at `x`.
fn column_at(c: &Cols, x: i32) -> Column {
    if x < c.bar {
        Column::Name
    } else if x < c.percent_end + (c.count_end - c.percent_end) / 4 {
        Column::Coverage
    } else {
        Column::Count
    }
}

/// Languages of a script in the whole report: hidden ones (filter, switches) count.
fn total_of(s: &ScriptRow, all: &[ScriptRow]) -> usize {
    all.iter().find(|r| r.name == s.name).map_or(s.langs.len(), |r| r.langs.len())
}

/// A glyph of the font in the middle of `r`, its em `px` pixels or less.
fn draw_glyph(canvas: Canvas, g: &mut Glyphs, cp: u32, r: &RECT, px: i32, color: u32, clip: &RECT) {
    let Some(gid) = g.gid(cp) else { return };
    let m = g.metrics;
    let (upem, span) = (m.upem.max(1), (m.ascender - m.descender).max(1));
    let room = (r.bottom - r.top) * 92 / 100;
    let bitmap = g.is_bitmap();
    let px = if bitmap { 0 } else { (room as i64 * upem as i64 / span as i64).min(px as i64).max(1) as i32 };
    let k = |v: i32| if bitmap { v } else { (v as i64 * px as i64 / upem as i64) as i32 };
    let Some(bm) = g.render(gid, px as u32) else { return };
    let base = r.top + (r.bottom - r.top - k(span)) / 2 + k(m.ascender);
    let mid = (r.left + r.right) / 2;
    // Marks have no width of their own: centre the image.
    let pen = if bm.advance > 0 { mid - bm.advance / 2 } else { mid - bm.w as i32 / 2 - bm.left };
    let clip = rect(r.left.max(clip.left), r.top.max(clip.top), r.right.min(clip.right), r.bottom.min(clip.bottom));
    canvas.glyph(&bm, pen, base, color, 1, &clip);
}

/// The name of a subblock as shown: without a subheading, the block name.
fn sub_name(block: usize, sub: usize) -> String {
    let b = &blocks::db().blocks[block];
    let s = &b.subs[sub];
    if s.name.is_empty() { b.name.clone() } else { s.name.clone() }
}

/// The panel of a block: the range, coverage, the bar; each subblock: its
/// heading with its numbers, its note (italics), its characters.
fn block_parts(r: &BlockRow) -> Vec<Part> {
    let b = &blocks::db().blocks[r.block];
    // The numbers large; hair spaces around the two dots: 0080 .. 00FF.
    let mut parts = vec![Part::Figures(vec![
        (tr("PanelRange"), vec![(format!("{:04X}", b.start), true), ("\u{200A}..\u{200A}".to_string(), false), (format!("{:04X}", b.end), true)]),
        (tr("PanelCoverage"), number_runs(&tr("NofMChars"), &[&coverage::grouped(r.have as u64), &coverage::grouped(r.total as u64)])),
    ])];
    parts.push(Part::Bar(r.percent(), (r.percent(), 0)));
    for s in &r.subs {
        let sub = &b.subs[s.sub];
        parts.push(Part::Heading(sub_name(r.block, s.sub), format!("{}/{}", s.have, s.total)));
        if !sub.note.is_empty() {
            parts.push(Part::Note(sub.note.clone()));
        }
        parts.push(Part::Cells(sub.chars().collect()));
    }
    parts
}

/// A text with %1, %2 … as runs: the values large (true), the words not.
fn number_runs(template: &str, values: &[&str]) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(i) = rest.find('%') {
        let n = rest[i + 1..].chars().next().and_then(|c| c.to_digit(10)).filter(|&n| n >= 1 && n as usize <= values.len());
        let Some(n) = n else {
            out.push((rest[..i + 1].to_string(), false));
            rest = &rest[i + 1..];
            continue;
        };
        if i > 0 {
            out.push((rest[..i].to_string(), false));
        }
        out.push((values[n as usize - 1].to_string(), true));
        rest = &rest[i + 2..];
    }
    if !rest.is_empty() {
        out.push((rest.to_string(), false));
    }
    out
}
