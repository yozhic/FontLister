//! The Coverage tab: a summary, the list of scripts with the lists of their
//! languages, the panel of one language, a filter field and the tool bar.
//! Numbers come from `coverage.rs` (Hyperglot data). Draws only through
//! `gdi`, `widgets` and `Canvas`.

use std::collections::HashSet;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::coverage::{self, CharSet, Column, Dir, LangRow, LangStatus, Orth, Report, ScriptRow, Sort, State, db};
use crate::gdi::{self, Canvas, Palette, draw_text, fill, in_rect, line_height, make_font, rect, scale, text_height, text_width, with_font};
use crate::i18n::{tr, trf};
use crate::icons;
use crate::render::Glyphs;
use crate::unicode::ucd;
use crate::widgets;

/// The switches of the tool bar.
pub const SWITCHES: [&str; 5] = ["HistoricalLangs", "ConstructedLangs", "SecondaryOrths", "UncoveredLangs", "LettersOnly"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Script(usize),
    /// Column heads of the languages of a script.
    Head(usize),
    Lang(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    None,
    /// A column head: of the languages (true) or of the scripts.
    Head(bool, Column),
    Row(usize),
    /// The button on the left of a language row.
    Open(usize),
    Badge(usize),
    Back,
    Cell(usize, usize),
    Switch(usize),
    Clear,
}

/// What the viewer does after a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// Lay out again (rows, scroll bar).
    Relayout,
    /// Empty the filter field.
    ClearFilter,
}

/// Fonts of the interface (owned by the viewer).
#[derive(Clone, Copy)]
pub struct PageFonts {
    pub ui: HFONT,
    pub bold: HFONT,
    /// Font name; numbers of the summary.
    pub h: [HFONT; 2],
}

/// Fonts for characters the font lacks and for the badges.
struct OwnFonts {
    cell: HFONT,
    badge: HFONT,
    code: HFONT,
}

enum Part {
    Title(String),
    /// Autonym, code, script …
    Line(String),
    Bar,
    Heading(String, String),
    Text(String),
    /// Characters; `codes` = with their U+ codes below.
    Cells { cps: Vec<u32>, codes: bool },
    Requirement(String, String),
}

struct Panel {
    script: String,
    row: LangRow,
    /// (y, height, part), page coordinates.
    parts: Vec<(i32, i32, Part)>,
}

/// Places computed by `layout`, window coordinates.
#[derive(Clone, Copy)]
struct Geo {
    title: RECT,
    stats_y: i32,
    /// Column heads of the scripts, or the Back row of the panel.
    head: RECT,
    list: RECT,
    filter: RECT,
    toolbar: RECT,
    switches: [RECT; SWITCHES.len()],
    /// Right edge of the rows.
    right: i32,
    row_h: i32,
    line_h: i32,
    /// Scripts: text, bar, percent (right edge), count (right edge).
    script: Cols,
    lang: Cols,
}

#[derive(Clone, Copy)]
struct Cols {
    name: i32,
    bar: i32,
    bar_end: i32,
    percent_end: i32,
    count_end: i32,
}

pub struct CoverageView {
    chars: Option<CharSet>,
    /// The font has no Unicode character map.
    no_map: bool,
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
}

fn pad(dpi: i32) -> i32 {
    scale(20, dpi)
}

/// Cell size of the panel: without and with the code plaque.
fn cell_size(codes: bool, dpi: i32) -> (i32, i32) {
    if codes { (scale(58, dpi), scale(62, dpi)) } else { (scale(38, dpi), scale(40, dpi)) }
}

fn plaque_h(dpi: i32) -> i32 {
    scale(17, dpi)
}

impl Default for CoverageView {
    fn default() -> CoverageView {
        CoverageView {
            chars: None,
            no_map: false,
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
        self.panel = None;
        self.top = 0;
    }

    pub fn set_font(&mut self, g: &Glyphs, st: &State) {
        self.no_map = !g.unicode;
        self.chars = Some(CharSet::new(g.cmap.iter().map(|c| c.0)));
        self.count(st);
    }

    /// Count again: another font or other switches.
    fn count(&mut self, st: &State) {
        let Some(chars) = &self.chars else { return };
        self.report = coverage::report(db(), &st.options, chars);
        self.arrange(st);
        // The panel keeps its language if it still counts.
        if let Some(p) = &mut self.panel {
            let script = self.report.scripts.iter().find(|s| s.name == p.script);
            match script.and_then(|s| s.langs.iter().find(|l| l.lang == p.row.lang)) {
                Some(r) => p.row = r.clone(),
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
        self.shown = coverage::filter(db(), &self.report.scripts, &self.filter, st.uncovered);
        self.make_rows();
    }

    fn is_open(&self, s: usize) -> bool {
        let (row, auto) = &self.shown[s];
        if *auto { !self.closed.contains(&row.name) } else { self.open.contains(&row.name) }
    }

    fn make_rows(&mut self) {
        self.rows.clear();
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

    fn open_lang(&mut self, s: usize, l: usize) {
        let (script, _) = &self.shown[s];
        self.panel = Some(Panel { script: script.name.clone(), row: script.langs[l].clone(), parts: Vec::new() });
        self.panel_top = 0;
        self.hover = Hover::None;
    }

    pub fn panel_open(&self) -> bool {
        self.panel.is_some()
    }

    pub fn close_panel(&mut self) -> bool {
        self.hover = Hover::None;
        self.panel.take().is_some()
    }

    /// Enter in the filter field: the only language found opens.
    pub fn open_single(&mut self) -> bool {
        let langs: Vec<(usize, usize)> =
            self.rows.iter().filter_map(|r| if let Row::Lang(s, l) = r { Some((*s, *l)) } else { None }).collect();
        if let [(s, l)] = langs[..] {
            self.open_lang(s, l);
            return true;
        }
        false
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

    pub fn list_rect(&self) -> Option<RECT> {
        self.geo.map(|g| g.list)
    }

    pub fn filter_rect(&self) -> Option<RECT> {
        self.geo.map(|g| g.filter)
    }

    // -- layout --

    pub fn make_fonts(&mut self, ui_h: i32, dpi: i32) {
        self.delete_fonts();
        self.fonts = Some(OwnFonts {
            cell: make_font("Segoe UI", -scale(22, dpi), 400, false),
            badge: make_font("Segoe UI Symbol", ui_h, 400, false),
            code: make_font("Segoe UI", gdi::pt_to_px(7, dpi), 400, false),
        });
    }

    pub fn delete_fonts(&mut self) {
        if let Some(f) = self.fonts.take() {
            for h in [f.cell, f.badge, f.code] {
                gdi::delete_font(h);
            }
        }
    }

    /// Places for a window; `sb` = width of the scroll bar.
    pub fn layout(&mut self, dc: HDC, f: &PageFonts, client: &RECT, bar_h: i32, dpi: i32, sb: i32) {
        let p = pad(dpi);
        let line_h = with_font(dc, f.ui, || line_height(dc));
        let row_h = line_h + scale(8, dpi);
        // From the bottom: the tool bar (as many lines as the switches take), the filter.
        let widths = SWITCHES.map(|k| widgets::switch_width(dc, f.ui, dpi, &tr(k)));
        let gap = scale(20, dpi);
        let (mut x, mut line, mut at) = (p, 0, [(0, 0); SWITCHES.len()]);
        for (i, w) in widths.iter().enumerate() {
            if x > p && x + w > client.right - p {
                (x, line) = (p, line + 1);
            }
            at[i] = (x, line);
            x += w + gap;
        }
        let sw_h = scale(26, dpi);
        let tb_h = scale(18, dpi) + (line + 1) * sw_h;
        let toolbar = rect(0, client.bottom - tb_h, client.right, client.bottom);
        let mut switches = [rect(0, 0, 0, 0); SWITCHES.len()];
        for (i, (sx, l)) in at.into_iter().enumerate() {
            let t = toolbar.top + scale(9, dpi) + l * sw_h;
            switches[i] = rect(sx, t, sx + widths[i], t + sw_h);
        }
        let filter = rect(p, toolbar.top - scale(38, dpi), client.right - p, toolbar.top - scale(8, dpi));
        // From the top: the font name, the summary, the column heads.
        let h1 = with_font(dc, f.h[0], || line_height(dc));
        let title = rect(p, bar_h + scale(8, dpi), client.right - p, bar_h + scale(8, dpi) + h1);
        let stats_y = title.bottom + scale(8, dpi);
        let stats_h = with_font(dc, f.h[1], || line_height(dc)) + line_h;
        let head_top = stats_y + stats_h + scale(12, dpi);
        let head = rect(0, head_top, client.right, head_top + row_h + scale(2, dpi));
        let list = rect(0, head.bottom, client.right, (filter.top - scale(8, dpi)).max(head.bottom));
        let view_h = list.bottom - list.top;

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
            lw += scale(24, dpi); // the badge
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
            title,
            stats_y,
            head,
            list,
            filter,
            toolbar,
            switches,
            right: 0,
            row_h,
            line_h,
            script: Cols { name: 0, bar: 0, bar_end: 0, percent_end: 0, count_end: 0 },
            lang: Cols { name: 0, bar: 0, bar_end: 0, percent_end: 0, count_end: 0 },
        };
        // Without the scroll bar, then with it.
        for bar in [0, sb] {
            geo.right = client.right - bar - scale(12, dpi);
            (geo.script, geo.lang) = columns(geo.right);
            self.height = match &self.panel {
                Some(p) => {
                    let parts = self.panel_parts(dc, f, p, &geo, dpi);
                    let h = parts.last().map_or(0, |(y, h, _)| y + h) + scale(12, dpi);
                    if let Some(p) = &mut self.panel {
                        p.parts = parts;
                    }
                    h
                }
                None => self.rows.len() as i32 * row_h,
            };
            if self.height <= view_h {
                break;
            }
        }
        self.geo = Some(geo);
    }

    fn panel_parts(&self, dc: HDC, f: &PageFonts, p: &Panel, geo: &Geo, dpi: i32) -> Vec<(i32, i32, Part)> {
        let Some(chars) = &self.chars else { return Vec::new() };
        let lang = &db().langs[p.row.lang];
        let orth = &lang.orths[p.row.orth];
        let width = geo.right - pad(dpi);
        let mut parts: Vec<Part> = vec![Part::Title(lang.name.clone())];
        let autonym = if orth.autonym.is_empty() { &lang.autonym } else { &orth.autonym };
        let mut about: Vec<String> = Vec::new();
        if !autonym.is_empty() {
            about.push(autonym.clone());
        }
        about.push(format!("ISO 639-3: {}", lang.iso));
        about.push(p.script.clone());
        match lang.status {
            LangStatus::Living => {}
            LangStatus::Historical => about.push(tr("StatusHistorical")),
            LangStatus::Constructed => about.push(tr("StatusConstructed")),
        }
        about.push(trf("OrthStatus", &[orth.status.name()]));
        if let Some(n) = lang.speakers {
            about.push(trf("NSpeakers", &[&coverage::grouped(n)]));
        }
        about.push(tr(&format!("Validity{}", lang.validity.key())));
        parts.push(Part::Line(about.join("  \u{b7}  ")));
        parts.push(Part::Bar);
        if orth.group.len() > 1 {
            parts.push(Part::Text(trf("GroupNote", &[&orth.group.join(", ")])));
        }
        let need = coverage::required(orth, self.letters_only(&p.row, orth));
        let missing: Vec<u32> = need.iter().copied().filter(|&c| !chars.has(c)).collect();
        parts.push(Part::Heading(tr("MissingChars"), missing.len().to_string()));
        if missing.is_empty() {
            parts.push(Part::Text(tr("NothingMissing")));
        } else {
            parts.push(Part::Cells { cps: missing, codes: true });
        }
        let aux: Vec<u32> = orth.auxiliary.iter().chain(orth.auxiliary_marks.iter().filter(|m| !orth.base_marks.contains(m))).copied().collect();
        let sets: [(&str, &[u32]); 6] = [
            ("SetBase", &orth.base),
            ("SetMarks", &orth.base_marks),
            ("SetAuxiliary", &aux),
            ("SetPunctuation", &orth.punctuation),
            ("SetNumerals", &orth.numerals),
            ("SetCurrency", &orth.currency),
        ];
        for (key, set) in sets {
            if !set.is_empty() {
                let have = set.iter().filter(|&&c| chars.has(c)).count();
                let counted = set.iter().any(|c| need.contains(c));
                let mut n = format!("{have}/{}", set.len());
                if !counted {
                    n = format!("{n}  \u{b7}  {}", tr("NotCounted"));
                }
                parts.push(Part::Heading(tr(key), n));
                parts.push(Part::Cells { cps: set.to_vec(), codes: false });
            }
        }
        if !orth.requirements.is_empty() {
            parts.push(Part::Heading(tr("Requirements"), String::new()));
            parts.extend(orth.requirements.iter().map(|(c, t)| Part::Requirement(c.clone(), t.clone())));
        }
        if !orth.note.is_empty() {
            parts.push(Part::Heading(tr("Note"), String::new()));
            parts.push(Part::Text(orth.note.clone()));
        }

        let gap = scale(6, dpi);
        let mut y = scale(4, dpi);
        parts
            .into_iter()
            .map(|part| {
                if matches!(part, Part::Heading(..)) {
                    y += scale(12, dpi);
                }
                let h = match &part {
                    Part::Title(_) => with_font(dc, f.h[0], || line_height(dc)),
                    Part::Line(t) | Part::Text(t) => with_font(dc, f.ui, || text_height(dc, t, width)),
                    Part::Bar => geo.row_h,
                    Part::Heading(..) => geo.line_h + scale(4, dpi),
                    Part::Cells { cps, codes } => {
                        let (cw, ch) = cell_size(*codes, dpi);
                        (cps.len() as i32).div_euclid((width / cw).max(1)) * ch + if cps.len() as i32 % (width / cw).max(1) > 0 { ch } else { 0 } + 1
                    }
                    Part::Requirement(c, t) => with_font(dc, f.ui, || {
                        let head = if c.is_empty() { 0 } else { text_height(dc, c, width) };
                        head + text_height(dc, t, width) + scale(4, dpi)
                    }),
                };
                let at = y;
                y += h + gap;
                (at, h, part)
            })
            .collect()
    }

    /// Were only letters counted for this row? (The switch when it was counted.)
    fn letters_only(&self, row: &LangRow, orth: &Orth) -> bool {
        row.total == coverage::required(orth, true).len()
    }

    // -- mouse and keys --

    pub fn hover_at(&self, dpi: i32, x: i32, y: i32) -> Hover {
        let Some(g) = &self.geo else { return Hover::None };
        if let Some(i) = g.switches.iter().position(|r| in_rect(r, x, y)) {
            return Hover::Switch(i);
        }
        if in_rect(&g.filter, x, y) {
            let clear = !self.filter.is_empty() && in_rect(&widgets::filter_clear_rect(&g.filter, dpi), x, y);
            return if clear { Hover::Clear } else { Hover::None };
        }
        if self.no_map {
            return Hover::None;
        }
        if let Some(p) = &self.panel {
            if in_rect(&g.head, x, y) {
                return Hover::Back;
            }
            if !in_rect(&g.list, x, y) || x < pad(dpi) {
                return Hover::None;
            }
            let py = y - g.list.top + self.panel_top;
            let Some(i) = p.parts.iter().position(|(t, h, _)| (*t..t + h).contains(&py)) else { return Hover::None };
            if let (t, _, Part::Cells { cps, codes }) = &p.parts[i] {
                let (cw, ch) = cell_size(*codes, dpi);
                let per = ((g.right - pad(dpi)) / cw).max(1);
                let col = (x - pad(dpi)) / cw;
                let n = ((py - t) / ch * per + col) as usize;
                if col < per && n < cps.len() {
                    return Hover::Cell(i, n);
                }
            }
            return Hover::None;
        }
        if in_rect(&g.head, x, y) {
            return Hover::Head(false, column_at(&g.script, x));
        }
        if !in_rect(&g.list, x, y) || x > g.right {
            return Hover::None;
        }
        let i = ((y - g.list.top + self.top) / g.row_h) as usize;
        match self.rows.get(i) {
            Some(Row::Script(_)) => Hover::Row(i),
            Some(Row::Head(_)) if x >= g.lang.name => Hover::Head(true, column_at(&g.lang, x)),
            Some(Row::Lang(..)) => {
                let b = self.open_button(g, i, dpi);
                let badge = g.lang.bar - scale(36, dpi)..g.lang.bar - scale(16, dpi);
                if x >= b.left - scale(4, dpi) && x < g.lang.name {
                    Hover::Open(i)
                } else if badge.contains(&x) {
                    Hover::Badge(i)
                } else if x >= g.lang.name {
                    Hover::Row(i)
                } else {
                    Hover::None
                }
            }
            _ => Hover::None,
        }
    }

    /// The button that opens the panel, window coordinates.
    fn open_button(&self, g: &Geo, row: usize, dpi: i32) -> RECT {
        let t = g.list.top - self.top + row as i32 * g.row_h;
        rect(g.lang.name - scale(8, dpi) - g.row_h, t, g.lang.name - scale(8, dpi), t + g.row_h)
    }

    pub fn is_button(&self) -> bool {
        !matches!(self.hover, Hover::None | Hover::Cell(..) | Hover::Badge(_))
    }

    pub fn click(&mut self, st: &mut State, dpi: i32, x: i32, y: i32, double: bool) -> Action {
        match self.hover_at(dpi, x, y) {
            Hover::Switch(i) => {
                st.flip(i);
                self.count(st);
                Action::Relayout
            }
            Hover::Clear => Action::ClearFilter,
            Hover::Back => {
                self.close_panel();
                Action::Relayout
            }
            Hover::Head(langs, c) => {
                if langs { st.langs.click(c) } else { st.scripts.click(c) };
                self.sel = None;
                self.arrange(st);
                Action::Relayout
            }
            Hover::Open(i) => self.activate(i),
            Hover::Row(i) | Hover::Badge(i) => {
                self.sel = self.rows.get(i).copied();
                match self.rows.get(i) {
                    // The second click of a double click toggles back on purpose:
                    // a script row answers every click.
                    Some(Row::Script(_)) => self.activate(i),
                    Some(Row::Lang(..)) if double => self.activate(i),
                    _ => Action::None,
                }
            }
            Hover::Cell(..) | Hover::None => Action::None,
        }
    }

    /// Open a script or the panel of a language.
    fn activate(&mut self, i: usize) -> Action {
        match self.rows.get(i) {
            Some(&Row::Script(s)) => self.toggle(s),
            Some(&Row::Lang(s, l)) => {
                self.sel = Some(Row::Lang(s, l));
                self.open_lang(s, l);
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
        if matches!(self.rows[i as usize], Row::Head(_)) {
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
            Row::Lang(..) if right => self.activate(i),
            Row::Lang(s, _) => {
                self.sel = Some(Row::Script(s));
                Action::Relayout
            }
            _ => Action::None,
        }
    }

    /// Tooltip under the mouse: (number to tell tooltips apart, text).
    pub fn tip(&self) -> Option<(usize, String)> {
        match self.hover {
            Hover::Cell(i, n) => {
                let Some((_, _, Part::Cells { cps, .. })) = self.panel.as_ref()?.parts.get(i) else { return None };
                let cp = *cps.get(n)?;
                Some((1 << 24 | cp as usize, format!("U+{cp:04X} {}", ucd().title_name(cp).unwrap_or_default())))
            }
            Hover::Badge(i) => {
                let Row::Lang(s, l) = *self.rows.get(i)? else { return None };
                let v = db().langs[self.shown[s].0.langs[l].lang].validity;
                Some((1 << 25 | i, tr(&format!("Validity{}", v.key()))))
            }
            _ => None,
        }
    }

    /// The tab as text: for Copy.
    pub fn to_text(&self, title: &str) -> String {
        let r = &self.report;
        let mut out = format!(
            "{title}\n{}: {}/{}\n{}: {}\n{}: {}/{}\nHyperglot {}\n\n",
            tr("StatLanguages"),
            r.covered,
            r.total,
            tr("StatSpeakers"),
            coverage::grouped(r.speakers),
            tr("StatScripts"),
            r.scripts_covered,
            r.scripts.len(),
            db().version
        );
        for (i, (s, _)) in self.shown.iter().enumerate() {
            out += &format!("{}\t{}%\t{}/{}\n", s.name, percent_of(s, &r.scripts), s.covered, total_of(s, &r.scripts));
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
        let Some(g) = &self.geo else { return };
        let p = pad(dpi);
        with_font(dc, f.h[0], || {
            gdi::text_color(dc, pal.text);
            draw_text(dc, title, &g.title, gdi::LINE);
        });
        // Summary: numbers with their names below.
        let r = &self.report;
        let of = |a: usize, b: usize| trf("NofM", &[&a.to_string(), &b.to_string()]);
        let stats = [
            (of(r.covered, r.total), tr("StatLanguages")),
            (coverage::round_number(r.speakers), tr("StatSpeakers")),
            (of(r.scripts_covered, r.scripts.len()), tr("StatScripts")),
            (format!("Hyperglot {}", db().version), tr("StatMethod")),
        ];
        let mut x = p;
        let num_h = with_font(dc, f.h[1], || line_height(dc));
        if !self.no_map {
            for (value, label) in &stats {
                let w = with_font(dc, f.h[1], || text_width(dc, value)).max(with_font(dc, f.ui, || text_width(dc, label)));
                let line = |y: i32, h: i32| rect(x, y, g.title.right.max(x), y + h);
                with_font(dc, f.h[1], || {
                    gdi::text_color(dc, pal.text);
                    draw_text(dc, value, &line(g.stats_y, num_h), gdi::LINE);
                });
                with_font(dc, f.ui, || {
                    gdi::text_color(dc, pal.dim);
                    draw_text(dc, label, &line(g.stats_y + num_h, g.line_h), gdi::LINE);
                });
                x += w + scale(32, dpi);
            }
        }
        if self.no_map {
            with_font(dc, f.ui, || {
                gdi::text_color(dc, pal.dim);
                draw_text(dc, &tr("NoUnicodeMap"), &rect(p, g.stats_y, g.title.right, g.list.bottom), gdi::WRAP);
            });
        } else if self.panel.is_some() {
            self.paint_panel(dc, canvas, f, pal, dpi, g, glyphs);
        } else {
            self.paint_list(dc, canvas, f, pal, dpi, g, st);
        }
        // Filter field and tool bar.
        fill(dc, &g.filter, pal.back);
        gdi::frame(dc, &g.filter, pal.line);
        widgets::filter_icons(dc, canvas, pal, dpi, &g.filter, !self.filter.is_empty(), self.hover == Hover::Clear);
        fill(dc, &g.toolbar, pal.bar);
        fill(dc, &rect(g.toolbar.left, g.toolbar.top, g.toolbar.right, g.toolbar.top + 1), pal.line);
        for (i, key) in SWITCHES.iter().enumerate() {
            widgets::switch(dc, canvas, f.ui, pal, dpi, &g.switches[i], st.switch(i), true, &tr(key), self.hover == Hover::Switch(i));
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
    fn paint_list(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, g: &Geo, st: &State) {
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
        let mut bars: Vec<(RECT, u32)> = Vec::new();
        let mut marks: Vec<(RECT, icons::Icon, u32)> = Vec::new();
        let first = (self.top / g.row_h).max(0) as usize;
        for (i, row) in self.rows.iter().enumerate().skip(first) {
            let t = g.list.top - self.top + i as i32 * g.row_h;
            if t >= g.list.bottom {
                break;
            }
            let b = t + g.row_h;
            let hot = matches!(self.hover, Hover::Row(h) | Hover::Open(h) | Hover::Badge(h) if h == i);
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
            let (c, name, percent, count) = match *row {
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
                    let all = &self.report.scripts;
                    (&g.script, r.name.as_str(), percent_of(r, all), format!("{}/{}", r.covered, total_of(r, all)))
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
                        marks.push((br, icons::SQUARE_ARROW_LEFT_ENTER, if on { pal.accent } else { pal.dim }));
                    }
                    // Ⓥ Ⓟ Ⓓ: how reliable the data is, right after the name.
                    if let Some(own) = &self.fonts {
                        let letter = char::from_u32(0x24B6 + (d.validity.letter() as u32 - 'A' as u32)).unwrap_or(' ');
                        let w = with_font(dc, f.ui, || text_width(dc, &d.name));
                        let x = (g.lang.name + w + scale(6, dpi)).min(g.lang.bar - scale(36, dpi));
                        with_font(dc, own.badge, || {
                            gdi::text_color(dc, pal.dim);
                            draw_text(dc, &letter.to_string(), &rect(x, t, g.lang.bar, b), gdi::LINE);
                        });
                    }
                    (&g.lang, d.name.as_str(), r.percent(), d.speakers.map_or("\u{2014}".to_string(), coverage::grouped))
                }
            };
            let name_end = if matches!(row, Row::Lang(..)) { c.bar - scale(40, dpi) } else { c.bar - scale(8, dpi) };
            with_font(dc, f.ui, || {
                gdi::text_color(dc, if percent == 0 { pal.dim } else { pal.text });
                draw_text(dc, name, &rect(c.name, t, name_end, b), gdi::LINE);
                let right = DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
                draw_text(dc, &format!("{percent}%"), &rect(c.bar_end, t, c.percent_end, b), right);
                draw_text(dc, &count, &rect(c.percent_end, t, c.count_end, b), right);
            });
            let bh = scale(8, dpi);
            bars.push((rect(c.bar, t + (g.row_h - bh) / 2, c.bar_end, t + (g.row_h - bh) / 2 + bh), percent));
        }
        gdi::flush();
        for (r, percent) in bars {
            widgets::progress(canvas, pal, &r, percent, &g.list);
        }
        for (r, shape, color) in marks {
            widgets::icon(canvas, shape, &r, scale(16, dpi), color, &g.list);
        }
        gdi::unclip(dc);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_panel(&self, dc: HDC, canvas: Canvas, f: &PageFonts, pal: &Palette, dpi: i32, g: &Geo, mut glyphs: Option<&mut Glyphs>) {
        let (Some(panel), Some(own), Some(chars)) = (&self.panel, &self.fonts, &self.chars) else { return };
        let p = pad(dpi);
        // Back row.
        let hot = self.hover == Hover::Back;
        if hot {
            fill(dc, &rect(0, g.head.top, g.head.right, g.head.bottom - 1), pal.hover);
        }
        with_font(dc, f.ui, || {
            gdi::text_color(dc, if hot { pal.accent } else { pal.text });
            draw_text(dc, &tr("Back"), &rect(p + scale(26, dpi), g.head.top, g.right, g.head.bottom), gdi::LINE);
        });
        fill(dc, &rect(p, g.head.bottom - 1, g.right, g.head.bottom), pal.line);
        gdi::flush();
        let back = rect(p, g.head.top, p + scale(18, dpi), g.head.bottom);
        widgets::icon(canvas, icons::SQUARE_ARROW_RIGHT_EXIT, &back, scale(18, dpi), if hot { pal.accent } else { pal.dim }, &g.head);

        gdi::clip(dc, &g.list);
        let orth = &db().langs[panel.row.lang].orths[panel.row.orth];
        let marks = |c: u32| orth.base_marks.contains(&c) || orth.auxiliary_marks.contains(&c) || orth.required_marks.contains(&c);
        let mut jobs: Vec<(u32, RECT)> = Vec::new();
        let mut bar = None;
        for (i, (y, h, part)) in panel.parts.iter().enumerate() {
            let t = g.list.top - self.panel_top + y;
            if t + h < g.list.top || t > g.list.bottom {
                continue;
            }
            let r = rect(p, t, g.right, t + h);
            let text = |font: HFONT, color: u32, s: &str, r: &RECT, flags: u32| {
                with_font(dc, font, || {
                    gdi::text_color(dc, color);
                    draw_text(dc, s, r, flags);
                })
            };
            match part {
                Part::Title(s) => text(f.h[0], pal.text, s, &r, gdi::LINE),
                Part::Line(s) => text(f.ui, pal.dim, s, &r, gdi::WRAP),
                Part::Text(s) => text(f.ui, pal.text, s, &r, gdi::WRAP),
                Part::Bar => {
                    let s = format!("{}%  \u{b7}  {}", panel.row.percent(), trf("NofMChars", &[&panel.row.have.to_string(), &panel.row.total.to_string()]));
                    let w = with_font(dc, f.ui, || text_width(dc, &s));
                    text(f.ui, pal.text, &s, &rect(r.right - w - 1, r.top, r.right, r.bottom), gdi::LINE);
                    let bh = scale(8, dpi);
                    let bt = t + (h - bh) / 2;
                    bar = Some(rect(p, bt, r.right - w - scale(16, dpi), bt + bh));
                }
                Part::Heading(s, n) => {
                    let w = with_font(dc, f.bold, || text_width(dc, s));
                    text(f.bold, pal.text, s, &r, gdi::LINE);
                    text(f.ui, pal.dim, n, &rect(p + w + scale(10, dpi), t, r.right, r.bottom), gdi::LINE);
                }
                Part::Requirement(c, s) => {
                    let ch = if c.is_empty() { 0 } else { with_font(dc, f.ui, || text_height(dc, c, r.right - p)) };
                    text(f.ui, pal.text, c, &rect(p, t, r.right, t + ch), gdi::WRAP);
                    text(f.ui, pal.dim, s, &rect(p, t + ch, r.right, r.bottom), gdi::WRAP);
                }
                Part::Cells { cps, codes } => {
                    let (cw, ch) = cell_size(*codes, dpi);
                    let per = ((g.right - p) / cw).max(1);
                    let from = ((g.list.top - t) / ch).max(0) * per;
                    for (n, &cp) in cps.iter().enumerate().skip(from as usize) {
                        let (cx, cy) = (p + n as i32 % per * cw, t + n as i32 / per * ch);
                        if cy > g.list.bottom {
                            break;
                        }
                        let cell = rect(cx, cy, cx + cw + 1, cy + ch + 1);
                        let has = chars.has(cp);
                        let hover = self.hover == Hover::Cell(i, n);
                        let mut back = if has { pal.back } else { icons::mix(pal.back, 0x2311E8, 40) };
                        if hover {
                            back = icons::mix(back, pal.dim, 40);
                        }
                        fill(dc, &cell, back);
                        gdi::frame(dc, &cell, pal.line);
                        let mut gr = rect(cx + 1, cy + 1, cx + cw, cy + ch);
                        if *codes {
                            gr.bottom -= plaque_h(dpi);
                            let pr = rect(gr.left, gr.bottom, gr.right, cy + ch);
                            fill(dc, &pr, pal.head);
                            text(own.code, pal.dim, &format!("U+{cp:04X}"), &pr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                        }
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
        if let Some(r) = bar {
            widgets::progress(canvas, pal, &r, panel.row.percent(), &g.list);
        }
        if let Some(gl) = glyphs.as_mut() {
            gl.set_foreground(pal.text);
            for (cp, r) in jobs {
                draw_glyph(canvas, gl, cp, &r, scale(22, dpi), pal.text, &g.list);
            }
        }
        gdi::unclip(dc);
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

/// Languages of a script in the whole report: hidden ones (0 %, filter) count.
fn total_of(s: &ScriptRow, all: &[ScriptRow]) -> usize {
    all.iter().find(|r| r.name == s.name).map_or(s.langs.len(), |r| r.langs.len())
}

fn percent_of(s: &ScriptRow, all: &[ScriptRow]) -> u32 {
    coverage::percent(s.covered, total_of(s, all))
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
