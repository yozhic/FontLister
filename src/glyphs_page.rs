//! The Glyphs tab: tables of glyphs (all glyphs, or one table per Unicode
//! block), the preview panel on the right (Show Metrics, big glyph with metric
//! lines, names and codes, clickable Unicode Ranges TOC with its own scrollbar)
//! and the tool bar at the bottom (Cell Size on the left, Unicode Ranges and
//! Not covered under the right panel). The TOC has a filter field at the top
//! (an EDIT control owned by the viewer).

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::config::{GLYPH_CELL_MAX, GLYPH_CELL_MIN, Settings, Variant};
use crate::gdi::{self, Canvas, Palette, draw_text, fill, frame, in_rect, make_font, rect, scale, text_width};
use crate::i18n::{tr, trf};
use crate::icons;
use crate::info_page::{ascent, caps_runs, text_out, with_font};
use crate::render::{Glyphs, glyph_matches};
use crate::unicode::{Special, control_picture, is_private_use, ucd};

/// The selected glyph: a code point, or a glyph without one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sel {
    Cp(u32),
    Gid(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub cp: Option<u32>,
    pub gid: Option<u32>,
    /// The font has this character.
    pub covered: bool,
}

impl Cell {
    fn sel(&self) -> Option<Sel> {
        match (self.cp, self.gid) {
            (Some(c), _) => Some(Sel::Cp(c)),
            (None, Some(g)) => Some(Sel::Gid(g)),
            _ => None,
        }
    }
}

pub struct Section {
    pub title: String,
    pub cells: Vec<Cell>,
    /// Page y of the title and of the first row of cells.
    pub y_title: i32,
    pub y_cells: i32,
}

/// What is under the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GHover {
    None,
    Cell(usize, usize),
    Ranges,
    NotCovered,
    Metrics,
    Slider,
    /// A row of the TOC: the section index.
    Toc(usize),
    /// The clear button of the TOC filter.
    TocClear,
    /// The button of the side panel (tool bar, right).
    PanelBtn,
}

pub struct GFonts {
    pub ui: HFONT,
    pub bold: HFONT,
    pub small: HFONT,
    pub small_bold: HFONT,
    pub h: [HFONT; 3],
    pub h_small: [HFONT; 3],
    /// Characters the font lacks, in the cells (Segoe UI).
    pub sys: HFONT,
    /// The same at preview size.
    pub sys_big: HFONT,
}

impl GFonts {
    fn all(&self) -> [HFONT; 12] {
        let (h, s) = (self.h, self.h_small);
        [self.ui, self.bold, self.small, self.small_bold, h[0], h[1], h[2], s[0], s[1], s[2], self.sys, self.sys_big]
    }
}

pub struct GlyphsView {
    pub glyphs: Option<Glyphs>,
    pub sections: Vec<Section>,
    pub sel: Option<Sel>,
    pub top: i32,
    pub height: i32,
    pub cols: i32,
    /// Scroll offset and content height of the Unicode Ranges TOC list.
    pub toc_top: i32,
    pub toc_height: i32,
    /// TOC filter text and the sections it shows (indices, best match first).
    pub toc_filter: String,
    pub toc_items: Vec<usize>,
    toc_row: i32,
    pub hover: GHover,
    pub slider_drag: bool,
    /// Width of the Show Metrics switch with its label (set when drawn):
    /// only that part of its row is a button.
    metrics_w: i32,
    pub fonts: Option<GFonts>,
    /// Built for this face index of the file.
    pub face: usize,
    /// Height of the fixed header (H1 and H3 with the margins of H1), set by
    /// `build`; the line under it is one pixel more.
    pub header_h: i32,
    /// The side panel slides in and out (the Windows setting of animation).
    pub animate: bool,
    slide: Option<Slide>,
}

/// The side panel slides in when it opens and out when it closes; closing,
/// it is drawn where it was.
struct Slide {
    opening: bool,
    start: std::time::Instant,
    closing: Option<Geo>,
}

const SLIDE_OPEN_MS: f32 = 180.0;
const SLIDE_CLOSE_MS: f32 = 140.0;

/// Areas of the tab in window coordinates.
#[derive(Clone, Copy)]
pub struct Geo {
    /// The fixed header over the tables (H1, H3), the line under it below.
    pub header: RECT,
    /// The side panel is open (else its places are empty).
    pub panel_open: bool,
    /// The button of the side panel at the right of the tool bar.
    pub panel_btn: RECT,
    /// Tables (scrolls; the scroll bar is at its right edge).
    pub area: RECT,
    pub panel: RECT,
    pub toolbar: RECT,
    /// `Show Metrics` toggle at the top of the right panel.
    pub metrics_switch: RECT,
    /// Preview box with the big glyph and metric lines.
    pub preview: RECT,
    /// Bottom y of the glyph names and codes block (separator above the TOC).
    pub info_bottom: i32,
    /// Table of Contents (Unicode Ranges) box on the right panel: the filter
    /// row at its top, the scrolling list below.
    pub toc: RECT,
    pub toc_filter: RECT,
    pub toc_list: RECT,
    /// Width of the scroll bar of the table area (when it is shown).
    pub sb_w: i32,
    /// Cell Size slider on the right side of the toolbar, before the panel button.
    pub slider: RECT,
    /// Unicode Ranges and Not covered toggles on the right side (under the panel).
    pub ranges_switch: RECT,
    pub covered_switch: RECT,
}

/// Places of the tab: `header_h` = height of the fixed header (`GlyphsView::header_h`),
/// `panel_open` = the side panel shows.
pub fn geo(client: &RECT, bar_h: i32, dpi: i32, sb_w: i32, header_h: i32, panel_open: bool) -> Geo {
    // 48 px with its line at the top.
    let th = scale(48, dpi);
    let pw = if panel_open { scale(280, dpi).min((client.right / 3).max(scale(180, dpi))) } else { 0 };
    let toolbar = rect(0, client.bottom - th, client.right, client.bottom);
    let panel = rect((client.right - pw).max(0), bar_h, client.right, toolbar.top);
    // The header over the tables (the open panel limits it on the right).
    let header = rect(0, bar_h, panel.left, (bar_h + header_h).min(toolbar.top));
    let area_top = if header_h > 0 { header.bottom + 1 } else { bar_h };
    let area = rect(0, area_top.min(toolbar.top), panel.left, toolbar.top);
    let bs = scale(28, dpi);
    let panel_btn = rect(client.right - scale(14, dpi) - bs, toolbar.top + (th - bs) / 2, client.right - scale(14, dpi), toolbar.top + (th - bs) / 2 + bs);
    let pad = scale(14, dpi);
    let table_pad = scale(20, dpi);
    let box_h = (pw * 4 / 5).max(scale(120, dpi));

    // Preview shifted 40 px below the top panel border; bottom shifted 60 px lower
    // (40 px shift + 20 px extra height).
    let preview = rect(panel.left + 1, panel.top + scale(40, dpi), panel.right, panel.top + box_h + scale(60, dpi));
    // Show Metrics above the preview box, left edge aligned with the "ascender" label (preview.left + pad / 2).
    let metrics_switch = rect(preview.left + pad / 2, panel.top + scale(6, dpi), panel.right - pad, panel.top + scale(34, dpi));
    // Info block (Unicode name + codes): 20 px top margin, generous room for wrapped names + 30 px bottom margin.
    let info_bottom = preview.bottom + scale(140, dpi);
    let toc_pad = scale(8, dpi);
    let toc = rect(
        panel.left + 1 + toc_pad,
        info_bottom + toc_pad,
        (panel.right - toc_pad).max(panel.left + 1 + toc_pad),
        (panel.bottom - toc_pad).max(info_bottom + toc_pad),
    );

    // Bottom toolbar: Unicode Ranges and Not covered on the left (from the
    // glyph tables edge at x = 20 px), Cell Size on the right before the
    // panel button (open or closed).
    let (rw, cw) = (scale(138, dpi), scale(130, dpi));
    let ranges_switch = rect(table_pad, toolbar.top, table_pad + rw, toolbar.bottom);
    let covered_switch = rect(ranges_switch.right + scale(10, dpi), toolbar.top, ranges_switch.right + scale(10, dpi) + cw, toolbar.bottom);
    let slider_r = panel_btn.left - scale(16, dpi);
    let slider_l = (slider_r - scale(320, dpi)).max(covered_switch.right + table_pad).min(slider_r - scale(80, dpi));
    let slider = rect(slider_l, toolbar.top + scale(4, dpi), slider_r, toolbar.bottom - scale(4, dpi));
    let filter_h = scale(30, dpi).min(toc.bottom - toc.top);
    let toc_filter = rect(toc.left, toc.top, toc.right, toc.top + filter_h);
    let toc_list = rect(toc.left, toc_filter.bottom - 1, toc.right, toc.bottom.max(toc_filter.bottom - 1));
    let mut g = Geo { header, panel_open, panel_btn, area, panel, toolbar, metrics_switch, preview, info_bottom, toc, toc_filter, toc_list, sb_w, slider, ranges_switch, covered_switch };
    if !panel_open {
        // No panel: none of its places takes the mouse.
        let none = rect(0, 0, 0, 0);
        (g.metrics_switch, g.preview, g.toc, g.toc_filter, g.toc_list) = (none, none, none, none, none);
        g.info_bottom = 0;
    }
    g
}

/// The places of the side panel moved right by `dx` (sliding).
fn slid(g: &Geo, dx: i32) -> Geo {
    let m = |r: RECT| rect(r.left + dx, r.top, r.right + dx, r.bottom);
    Geo { panel: m(g.panel), metrics_switch: m(g.metrics_switch), preview: m(g.preview), toc: m(g.toc), toc_filter: m(g.toc_filter), toc_list: m(g.toc_list), ..*g }
}

/// Cell size in pixels: (width, glyph area height, plaque height).
fn cell_dims(st: &Settings, dpi: i32, plaque: i32) -> (i32, i32, i32) {
    let px = scale(st.glyph_cell, dpi);
    let w = px * 3 / 2;
    (w, w * 21 / 20, plaque)
}

/// Width of a heading as `heading_text` draws it.
fn heading_width(dc: HDC, big: HFONT, small: HFONT, v: Variant, s: &str) -> i32 {
    if v == Variant::Normal {
        return with_font(dc, big, || gdi::draw_width(dc, s));
    }
    caps_runs(s, v).iter().map(|(t, sm)| with_font(dc, if *sm { small } else { big }, || text_width(dc, t))).sum()
}

fn heading_text(dc: HDC, big: HFONT, small: HFONT, v: Variant, x: i32, base: i32, s: &str) {
    // Normal headings: DrawText, as in Coverage, Specimen and Info (the same
    // spacing between letters).
    if v == Variant::Normal {
        with_font(dc, big, || {
            let top = base - ascent(dc);
            draw_text(dc, s, &rect(x, top, x + 100_000, top + gdi::line_height(dc)), DT_LEFT | DT_SINGLELINE | DT_NOPREFIX);
        });
        return;
    }
    let mut x = x;
    for (t, sm) in caps_runs(s, v) {
        let f = if sm { small } else { big };
        with_font(dc, f, || text_out(dc, x, base, &t));
        x += with_font(dc, f, || text_width(dc, &t));
    }
}

fn hex(cp: u32) -> String {
    format!("{cp:04X}")
}

impl GlyphsView {
    pub fn new(face: usize) -> GlyphsView {
        GlyphsView {
            glyphs: None,
            sections: Vec::new(),
            sel: None,
            top: 0,
            height: 0,
            cols: 1,
            toc_top: 0,
            toc_height: 0,
            toc_filter: String::new(),
            toc_items: Vec::new(),
            toc_row: 0,
            hover: GHover::None,
            slider_drag: false,
            metrics_w: 0,
            fonts: None,
            face,
            header_h: 0,
            animate: false,
            slide: None,
        }
    }

    /// The side panel opens or closes ([Cache] GlyphPanel): it slides.
    pub fn slide_panel(&mut self, opening: bool, was: &Geo) {
        self.slide = self.animate.then(|| Slide { opening, start: std::time::Instant::now(), closing: (!opening).then_some(*was) });
    }

    pub fn animating(&self) -> bool {
        self.slide.is_some()
    }

    /// Next frame of the slide; false when it is over.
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

    pub fn delete_fonts(&mut self) {
        if let Some(f) = self.fonts.take() {
            for h in f.all() {
                if !h.is_null() {
                    unsafe { DeleteObject(h) };
                }
            }
        }
    }

    pub fn make_fonts(&mut self, st: &Settings, ui_face: &str, ui_h: i32, dpi: i32) {
        self.delete_fonts();
        let d = Settings::default();
        let hd = |i: usize, small: bool| {
            let (s, df) = (&st.glyph_headings[i], &d.glyph_headings[i]);
            let pt = if small { s.size * 0.80 } else { s.size };
            crate::fontlist::heading_font(&s.face, s.weight, -((pt * dpi as f32 / 72.0).round() as i32).max(1), (&df.face, df.weight))
        };
        let small_h = gdi::pt_to_px(7, dpi);
        let cell_px = scale(st.glyph_cell, dpi);
        self.fonts = Some(GFonts {
            ui: make_font(ui_face, ui_h, FW_NORMAL as i32, false),
            bold: make_font(ui_face, ui_h, FW_SEMIBOLD as i32, false),
            small: make_font(ui_face, small_h, FW_NORMAL as i32, false),
            small_bold: make_font(ui_face, small_h, FW_BOLD as i32, false),
            h: [hd(0, false), hd(1, false), hd(2, false)],
            h_small: [hd(0, true), hd(1, true), hd(2, true)],
            sys: make_font("Segoe UI", -(cell_px * 3 / 4), FW_NORMAL as i32, false),
            sys_big: make_font("Segoe UI", -scale(110, dpi), FW_NORMAL as i32, false),
        });
    }

    pub fn toc_row_h(&self, dc: HDC, dpi: i32) -> i32 {
        let lh = self.fonts.as_ref().map(|f| with_font(dc, f.ui, || gdi::line_height(dc))).unwrap_or(14);
        lh + scale(6, dpi)
    }

    /// Tables for the current settings. `width` = width of the table area.
    pub fn build(&mut self, dc: HDC, st: &Settings, title: &str, width: i32, dpi: i32) {
        let Some(fonts) = &self.fonts else { return };
        let Some(g) = &self.glyphs else { return };
        let u = ucd();
        let mut sections: Vec<Section> = Vec::new();
        let mk = |title: String, cells: Vec<Cell>| Section { title, cells, y_title: 0, y_cells: 0 };
        if !st.glyph_ranges {
            // One table without a title: the number of glyphs is in H3.
            let mut cells: Vec<Cell> = g.cmap.iter().map(|&(cp, gid)| Cell { cp: Some(cp), gid: Some(gid), covered: true }).collect();
            cells.extend(g.unencoded.iter().map(|&gid| Cell { cp: None, gid: Some(gid), covered: true }));
            sections.push(mk(String::new(), cells));
        } else {
            // Group the character map by block.
            let mut i = 0;
            let mut other: Vec<Cell> = Vec::new();
            while i < g.cmap.len() {
                let cp = g.cmap[i].0;
                let Some(bi) = u.block_of(cp) else {
                    other.push(Cell { cp: Some(cp), gid: Some(g.cmap[i].1), covered: true });
                    i += 1;
                    continue;
                };
                let b = &u.blocks[bi];
                let mut have = Vec::new();
                while i < g.cmap.len() && g.cmap[i].0 <= b.end {
                    have.push(g.cmap[i]);
                    i += 1;
                }
                let n_have = have.len();
                // Do not expand uncovered slots for Private Use areas (thousands of empty slots).
                let cells: Vec<Cell> = if st.glyph_not_covered && !is_private_use(b.start) {
                    // `have` is sorted by code point: binary search.
                    let found = |c: u32| have.binary_search_by_key(&c, |h| h.0).ok().map(|i| have[i].1);
                    (b.start..=b.end)
                        .filter_map(|c| {
                            let missing = Some(Cell { cp: Some(c), gid: None, covered: false });
                            match (found(c), u.special(c)) {
                                (Some(gid), _) => Some(Cell { cp: Some(c), gid: Some(gid), covered: true }),
                                // Controls: by ShowControls, or listed in AlwaysShowControls.
                                (None, Some(Special::Control)) => {
                                    if st.glyph_show_controls || st.glyph_controls_always.binary_search(&c).is_ok() { missing } else { None }
                                }
                                // Unassigned and noncharacters: empty cells, by ShowReserved.
                                (None, Some(_)) => if st.glyph_show_reserved { missing } else { None },
                                (None, None) if u.is_assigned(c) => missing,
                                (None, None) => None,
                            }
                        })
                        .collect()
                } else {
                    have.into_iter().map(|(cp, gid)| Cell { cp: Some(cp), gid: Some(gid), covered: true }).collect()
                };
                sections.push(mk(format!("{}: {}/{}", b.name, n_have, b.assigned), cells));
            }
            if !other.is_empty() {
                let n = other.len();
                sections.push(mk(trf("OtherCodes", &[&n.to_string()]), other));
            }
            // Unencoded glyphs; the shapes of COLR colour glyphs apart.
            let (comps, plain): (Vec<u32>, Vec<u32>) = g.unencoded.iter().partition(|gid| g.colr_components.binary_search(gid).is_ok());
            let cells = |v: &[u32]| v.iter().map(|&gid| Cell { cp: None, gid: Some(gid), covered: true }).collect::<Vec<_>>();
            if !plain.is_empty() {
                sections.push(mk(trf("Unencoded", &[&plain.len().to_string()]), cells(&plain)));
            }
            if !comps.is_empty() {
                sections.push(mk(trf("ColrComponents", &[&comps.len().to_string()]), cells(&comps)));
            }
        }
        // Positions.
        let pad = scale(20, dpi);
        let plaque = with_font(dc, fonts.small, || gdi::line_height(dc)) + scale(3, dpi);
        let (cw, gh, ph) = cell_dims(st, dpi, plaque);
        self.cols = ((width - 2 * pad) / cw).max(1);
        let h_line = |i: usize| with_font(dc, fonts.h[i], || gdi::line_height(dc));
        let hs = &st.glyph_headings;
        // The fixed header: H1 with its margins (H3 on its line); the tables
        // scroll under the line below it, H2 margins counted from that line.
        let _ = title;
        self.header_h = scale(hs[0].margin.0, dpi) + h_line(0) + scale(hs[0].margin.1, dpi);
        let mut y = 0;
        for s in &mut sections {
            if s.title.is_empty() {
                // Unicode Ranges off: one table right under the line.
                y += scale(12, dpi);
                s.y_title = y;
                s.y_cells = y;
            } else {
                y += scale(hs[1].margin.0, dpi);
                s.y_title = y;
                y += h_line(1) + scale(hs[1].margin.1, dpi);
                s.y_cells = y;
            }
            let rows = (s.cells.len() as i32 + self.cols - 1) / self.cols;
            y += rows * (gh + ph) + scale(8, dpi);
        }
        self.height = y + scale(8, dpi);
        self.toc_row = with_font(dc, fonts.ui, || gdi::line_height(dc)) + scale(6, dpi);
        self.sections = sections;
        self.apply_toc_filter(st);
        // Keep the selection; else the first cell.
        if self.sel.is_none() || self.find_cell(self.sel.unwrap()).is_none() {
            self.sel = self.sections.iter().flat_map(|s| s.cells.iter()).find_map(|c| c.sel());
        }
    }

    /// TOC rows for the filter text (all sections when it is empty).
    pub fn apply_toc_filter(&mut self, st: &Settings) {
        self.toc_items = if !st.glyph_ranges {
            Vec::new()
        } else if self.toc_filter.trim().is_empty() {
            (0..self.sections.len()).collect()
        } else {
            let names: Vec<&str> = self.sections.iter().map(|s| toc_name(&s.title).0).collect();
            crate::fuzzy::filter(names.into_iter(), &self.toc_filter)
        };
        self.toc_height = self.toc_items.len() as i32 * self.toc_row;
        self.toc_top = 0;
    }

    /// Full text of TOC row `si` when it does not fit its row (for a tooltip).
    pub fn toc_truncated(&self, dc: HDC, dpi: i32, geo: &Geo, toc_sb_w: i32, si: usize) -> Option<String> {
        let fonts = self.fonts.as_ref()?;
        let title = &self.sections.get(si)?.title;
        let (name, count) = toc_name(title);
        let inner_w = geo.toc_list.right - 1 - toc_sb_w - (geo.toc_list.left + 1);
        let pad_x = scale(8, dpi);
        let count_w = count.map(|c| with_font(dc, fonts.small, || text_width(dc, c)) + pad_x).unwrap_or(0);
        let avail = inner_w - 2 * pad_x - count_w;
        let w = with_font(dc, fonts.bold, || text_width(dc, name));
        (w > avail).then(|| title.clone())
    }

    pub fn find_cell(&self, sel: Sel) -> Option<(usize, usize)> {
        for (si, s) in self.sections.iter().enumerate() {
            for (ci, c) in s.cells.iter().enumerate() {
                if c.sel() == Some(sel) {
                    return Some((si, ci));
                }
            }
        }
        None
    }

    /// Cell rectangle in page coordinates (y includes the scroll).
    pub fn cell_rect(&self, st: &Settings, dpi: i32, plaque: i32, si: usize, ci: usize) -> RECT {
        let (cw, gh, ph) = cell_dims(st, dpi, plaque);
        let pad = scale(20, dpi);
        let s = &self.sections[si];
        let (r, c) = (ci as i32 / self.cols, ci as i32 % self.cols);
        let x = pad + c * cw;
        let y = s.y_cells + r * (gh + ph);
        rect(x, y, x + cw, y + gh + ph)
    }

    /// The label: "All Glyphs: 6253"; None when LabelText is 0 or there are no glyphs.
    pub fn count_text(&self, st: &Settings) -> Option<String> {
        let g = self.glyphs.as_ref()?;
        if g.num_glyphs == 0 {
            return None;
        }
        // Thousands as [General] NumberFormat says.
        let n = crate::coverage::grouped(g.num_glyphs as u64);
        match &st.glyph_label {
            None => None,
            Some(t) if t.is_empty() => Some(trf("AllGlyphs", &[&n])),
            Some(t) => Some(t.replace("%N", &n)),
        }
    }

    pub fn plaque_h(&self, dc: HDC, dpi: i32) -> i32 {
        self.fonts.as_ref().map(|f| with_font(dc, f.small, || gdi::line_height(dc))).unwrap_or(10) + scale(3, dpi)
    }

    /// Cell under a page point.
    pub fn cell_at(&self, st: &Settings, dpi: i32, plaque: i32, x: i32, y: i32) -> Option<(usize, usize)> {
        let (cw, gh, ph) = cell_dims(st, dpi, plaque);
        let pad = scale(20, dpi);
        if x < pad || x >= pad + self.cols * cw {
            return None;
        }
        for (si, s) in self.sections.iter().enumerate() {
            let rows = (s.cells.len() as i32 + self.cols - 1) / self.cols;
            if y >= s.y_cells && y < s.y_cells + rows * (gh + ph) {
                let ci = ((y - s.y_cells) / (gh + ph) * self.cols + (x - pad) / cw) as usize;
                return (ci < s.cells.len()).then_some((si, ci));
            }
        }
        None
    }

    /// Move the selection by `dx` cells and `dy` rows (keys).
    pub fn step(&mut self, dx: i32, dy: i32) -> bool {
        let Some((si, ci)) = self.sel.and_then(|s| self.find_cell(s)) else { return false };
        // A flat index over all sections, by rows of each section.
        let mut flat: Vec<(usize, usize)> = Vec::new();
        for (s, sec) in self.sections.iter().enumerate() {
            for c in 0..sec.cells.len() {
                flat.push((s, c));
            }
        }
        let Some(pos) = flat.iter().position(|&p| p == (si, ci)) else { return false };
        let target = if dy != 0 {
            // Same column in the next / previous row of this section, else the next section.
            let n = self.sections[si].cells.len() as i32;
            let nc = ci as i32 + dy * self.cols;
            if (0..n).contains(&nc) {
                flat.iter().position(|&p| p == (si, nc as usize))
            } else {
                pos.checked_add_signed(dy as isize * self.cols as isize)
                    .filter(|&p| p < flat.len())
                    .or(Some(if dy > 0 { flat.len() - 1 } else { 0 }))
            }
        } else {
            // Left / right, pages, Home / End: clamped to the first and last cell.
            Some((pos as i64 + dx as i64).clamp(0, flat.len() as i64 - 1) as usize)
        };
        match target.and_then(|t| flat.get(t)) {
            Some(&(s, c)) => {
                self.sel = self.sections[s].cells[c].sel();
                true
            }
            None => false,
        }
    }

    /// Search glyphs via the Lister search dialog (F7 / Ctrl+F / F3 / Shift+F3).
    pub fn search_lister(&self, needle: &str, match_case: bool, whole_words: bool, find_first: bool, backwards: bool) -> Option<Sel> {
        let g = self.glyphs.as_ref()?;
        if needle.is_empty() {
            return None;
        }
        let mut flat: Vec<&Cell> = Vec::new();
        for s in &self.sections {
            for c in &s.cells {
                flat.push(c);
            }
        }
        let n = flat.len();
        if n == 0 {
            return None;
        }
        let cur = if find_first { None } else { self.sel.and_then(|s| flat.iter().position(|c| c.sel() == Some(s))) };
        let order: Vec<usize> = if backwards {
            let from = cur.unwrap_or(n);
            (0..from).rev().collect()
        } else {
            let from = cur.map(|i| i + 1).unwrap_or(0);
            (from..n).collect()
        };
        for i in order {
            let c = flat[i];
            if !c.covered {
                continue;
            }
            let gname = c.gid.and_then(|gid| g.glyph_name(gid));
            if glyph_matches(c.cp, c.gid, gname.as_deref(), needle, match_case, whole_words) {
                return c.sel();
            }
        }
        None
    }

    // -- drawing --

    #[allow(clippy::too_many_arguments)]
    pub fn paint(&mut self, dc: HDC, canvas: Canvas, st: &Settings, pal: &Palette, dark: bool, dpi: i32, geo: &Geo, title: &str, toc_sb_w: i32) {
        let Some(fonts) = &self.fonts else { return };
        unsafe { SetBkMode(dc, TRANSPARENT as _) };
        let colors: [u32; 3] = [0, 1, 2].map(|i| gdi::rgb(if dark { st.glyph_headings[i].dark } else { st.glyph_headings[i].light }));
        let area = geo.area;
        let dy = area.top - self.top;
        let pad = scale(20, dpi);
        let plaque = self.plaque_h(dc, dpi);
        let (_, gh, ph) = cell_dims(st, dpi, plaque);
        let hs = &st.glyph_headings;

        // The fixed header: H1, and H3 (number of glyphs) on its baseline at
        // the right edge, 22 px left of the scroll bar; a line under it.
        let head = geo.header;
        fill(dc, &rect(head.left, head.bottom, head.right, head.bottom + 1), pal.line);
        let save = unsafe { SaveDC(dc) };
        unsafe { IntersectClipRect(dc, head.left, head.top, head.right, head.bottom) };
        let y1 = head.top + scale(hs[0].margin.0, dpi);
        let base1 = y1 + with_font(dc, fonts.h[0], || ascent(dc));
        let mut h1_right = area.right;
        if let Some(text) = self.count_text(st) {
            let sb = if self.height > area.bottom - area.top { geo.sb_w } else { 0 };
            let right = area.right - sb - scale(22, dpi);
            let w = heading_width(dc, fonts.h[2], fonts.h_small[2], hs[2].variant, &text);
            unsafe { SetTextColor(dc, colors[2]) };
            heading_text(dc, fonts.h[2], fonts.h_small[2], hs[2].variant, (right - w).max(pad), base1, &text);
            h1_right = (right - w - scale(16, dpi)).max(pad);
        }
        unsafe {
            SaveDC(dc);
            IntersectClipRect(dc, head.left, head.top, h1_right, head.bottom);
            SetTextColor(dc, colors[0]);
        }
        heading_text(dc, fonts.h[0], fonts.h_small[0], hs[0].variant, pad, base1, title);
        unsafe { RestoreDC(dc, -1) };
        unsafe { RestoreDC(dc, save) };
        let save = unsafe { SaveDC(dc) };
        unsafe { IntersectClipRect(dc, area.left, area.top, area.right, area.bottom) };

        if let Some(msg) = self.glyphs.as_ref().and_then(|g| g.no_images.clone()) {
            with_font(dc, fonts.ui, || {
                unsafe { SetTextColor(dc, pal.dim) };
                draw_text(dc, &msg, &rect(pad, area.top + scale(16, dpi), area.right - pad, area.bottom), gdi::WRAP);
            });
        }
        let sel_cell = self.sel.and_then(|s| self.find_cell(s));
        let mut glyph_jobs: Vec<(usize, usize, RECT)> = Vec::new();
        for (si, s) in self.sections.iter().enumerate() {
            let rows = (s.cells.len() as i32 + self.cols - 1) / self.cols;
            let ty = s.y_title + dy;
            if ty > area.bottom {
                break;
            }
            if s.y_cells + rows * (gh + ph) + dy < area.top {
                continue;
            }
            if !s.title.is_empty() {
                unsafe { SetTextColor(dc, colors[1]) };
                let base = ty + with_font(dc, fonts.h[1], || ascent(dc));
                heading_text(dc, fonts.h[1], fonts.h_small[1], hs[1].variant, pad, base, &s.title);
            }
            for (ci, c) in s.cells.iter().enumerate() {
                let r = self.cell_rect(st, dpi, plaque, si, ci);
                let r = rect(r.left, r.top + dy, r.right, r.bottom + dy);
                if r.bottom < area.top || r.top > area.bottom {
                    continue;
                }
                let back = if c.covered { pal.back } else { pal.head };
                fill(dc, &r, back);
                if self.hover == GHover::Cell(si, ci) && c.covered {
                    fill(dc, &rect(r.left, r.top, r.right, r.bottom - ph), pal.hover);
                }
                // Plaque with the code.
                let pr = rect(r.left, r.bottom - ph, r.right, r.bottom);
                fill(dc, &pr, if dark { pal.boxed } else { pal.head });
                let code = match (c.cp, c.gid) {
                    (Some(cp), _) => hex(cp),
                    // Glyph 0 is .notdef by definition.
                    (None, Some(0)) => ".notdef".to_string(),
                    (None, Some(g)) => format!("#{g}"),
                    _ => String::new(),
                };
                with_font(dc, fonts.small, || {
                    unsafe { SetTextColor(dc, pal.dim) };
                    draw_text(dc, &code, &pr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                });
                // Grid lines: right and bottom of each cell, left and top of the first ones.
                fill(dc, &rect(r.right - 1, r.top, r.right, r.bottom), pal.line);
                fill(dc, &rect(r.left, r.bottom - 1, r.right, r.bottom), pal.line);
                if ci as i32 % self.cols == 0 {
                    fill(dc, &rect(r.left, r.top, r.left + 1, r.bottom), pal.line);
                }
                if (ci as i32) < self.cols {
                    fill(dc, &rect(r.left, r.top, r.right, r.top + 1), pal.line);
                }
                if !c.covered {
                    // The system font, dim. Reserved: empty. A control: its
                    // Control Pictures symbol (C0 and DEL), else empty.
                    if let Some(ch) = c.cp.and_then(stand_in) {
                        with_font(dc, fonts.sys, || {
                            unsafe { SetTextColor(dc, pal.dim) };
                            draw_text(dc, &ch.to_string(), &rect(r.left, r.top, r.right, r.bottom - ph), DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                        });
                    }
                } else {
                    glyph_jobs.push((si, ci, r));
                }
                if sel_cell == Some((si, ci)) {
                    let t = scale(2, dpi).max(2);
                    for k in 0..t {
                        frame(dc, &rect(r.left + k, r.top + k, r.right - k, r.bottom - k), pal.accent);
                    }
                }
            }
        }
        // Glyph images: coverage / BGRA color written into the DIB.
        unsafe { GdiFlush() };
        if let Some(g) = self.glyphs.as_mut() {
            g.set_foreground(pal.text);
            let cell_px = scale(st.glyph_cell, dpi) as u32;
            let m = g.metrics;
            let bitmap = g.is_bitmap();
            let span = (m.ascender - m.descender).max(1);
            // Ensure tall fonts / emoji fit cleanly inside the cell glyph area.
            let max_h = (gh * 92 / 100).max(1);
            let px = if !bitmap && span as i64 * cell_px as i64 > max_h as i64 * m.upem.max(1) as i64 {
                ((max_h as i64 * m.upem.max(1) as i64 / span as i64) as u32).max(1)
            } else {
                cell_px
            };
            let bitmap_scale = if bitmap { (px as i32 / m.upem.max(1)).max(1) } else { 1 };
            let (k_num, k_den) = if bitmap { (bitmap_scale, 1) } else { (px as i32, m.upem.max(1)) };
            for (si, ci, r) in glyph_jobs {
                let Some(gid) = self.sections[si].cells[ci].gid else { continue };
                let Some(bm) = g.render(gid, px) else { continue };
                let total = span * k_num / k_den;
                let area_h = r.bottom - r.top - ph;
                let base = r.top + (area_h - total) / 2 + m.ascender * k_num / k_den;
                let adv = bm.advance * bitmap_scale;
                let pen = (r.left + r.right) / 2 - adv / 2;
                let clip = rect(r.left.max(area.left), r.top.max(area.top), r.right.min(area.right), (r.bottom - ph).min(area.bottom));
                canvas.glyph(&bm, pen, base, pal.text, bitmap_scale, &clip);
            }
        }
        unsafe { RestoreDC(dc, save) };
        // The side panel: open, sliding in from the right, or sliding out.
        let ease = |t: f32| 1.0 - (1.0 - t).powi(3);
        match self.slide_progress() {
            Some((true, t)) if geo.panel_open => {
                let pr = geo.panel;
                let dx = ((1.0 - ease(t)) * (pr.right - pr.left) as f32) as i32;
                fill(dc, &rect(pr.left, pr.top, pr.left + dx, pr.bottom), pal.back);
                self.paint_panel(dc, canvas, st, pal, dpi, &slid(geo, dx), toc_sb_w);
            }
            Some((false, t)) => {
                if let Some(old) = self.slide.as_ref().and_then(|s| s.closing) {
                    let w = old.panel.right - old.panel.left;
                    self.paint_panel(dc, canvas, st, pal, dpi, &slid(&old, (ease(t) * w as f32) as i32), toc_sb_w);
                }
            }
            _ if geo.panel_open => self.paint_panel(dc, canvas, st, pal, dpi, geo, toc_sb_w),
            _ => {}
        }
        self.paint_toolbar(dc, canvas, st, pal, dpi, geo);
    }

    /// The page under the open glyph panel: not drawn (it would show at
    /// the sides of the panel); the tool bar only.
    pub fn paint_covered(&self, dc: HDC, canvas: Canvas, st: &Settings, pal: &Palette, dpi: i32, geo: &Geo) {
        fill(dc, &rect(geo.header.left, geo.header.top, geo.header.right.max(geo.toolbar.right), geo.toolbar.top), pal.back);
        self.paint_toolbar(dc, canvas, st, pal, dpi, geo);
    }

    fn switch(&self, dc: HDC, canvas: Canvas, pal: &Palette, dpi: i32, r: &RECT, on: bool, enabled: bool, label: &str, hover: bool) {
        let Some(fonts) = &self.fonts else { return };
        crate::widgets::switch(dc, canvas, fonts.ui, pal, dpi, r, on, enabled, label, hover);
    }

    fn paint_toolbar(&self, dc: HDC, canvas: Canvas, st: &Settings, pal: &Palette, dpi: i32, geo: &Geo) {
        let Some(fonts) = &self.fonts else { return };
        let tb = geo.toolbar;
        fill(dc, &tb, pal.bar);
        fill(dc, &rect(tb.left, tb.top, tb.right, tb.top + 1), pal.line);
        // Cell Size on the right, before the panel button.
        let s = geo.slider;
        let mid = (s.top + s.bottom) / 2;
        with_font(dc, fonts.small, || {
            unsafe { SetTextColor(dc, pal.dim) };
            draw_text(dc, &tr("CellSize"), &rect(s.left, s.top, s.right, mid), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            draw_text(dc, &st.glyph_cell.to_string(), &rect(s.left, s.top, s.right, mid), DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        });
        let ty = mid + (s.bottom - mid) / 2;
        // The rail is shorter than the labels by the knob radius at each end:
        // the knob stays inside the label width (no cut-off halves).
        let (l, r) = rail(&s, dpi);
        let knob = slider_x(&s, dpi, st.glyph_cell);
        unsafe { GdiFlush() };
        let clip = tb;
        canvas.round_rect(l as f32, ty as f32 - 1.5, r as f32, ty as f32 + 1.5, 1.5, pal.line, &clip);
        canvas.round_rect(l as f32, ty as f32 - 1.5, knob as f32, ty as f32 + 1.5, 1.5, pal.accent, &clip);
        let kr = knob_r(dpi) as f32;
        let c = if self.hover == GHover::Slider || self.slider_drag { pal.accent } else { pal.dim };
        canvas.circle(knob as f32, ty as f32, kr, c, &clip);
        canvas.circle(knob as f32, ty as f32, kr - 1.5, pal.back, &clip);
        // Unicode Ranges and Not covered on the left.
        self.switch(dc, canvas, pal, dpi, &geo.ranges_switch, st.glyph_ranges, true, &tr("UnicodeRanges"), self.hover == GHover::Ranges);
        self.switch(dc, canvas, pal, dpi, &geo.covered_switch, st.glyph_not_covered, st.glyph_ranges, &tr("NotCoveredSwitch"), self.hover == GHover::NotCovered);
        // The side panel button, as in Typetester.
        let hot = self.hover == GHover::PanelBtn;
        if hot {
            fill(dc, &geo.panel_btn, pal.hover);
        }
        unsafe { GdiFlush() };
        let icon = if geo.panel_open { icons::PANEL_RIGHT_CLOSE } else { icons::PANEL_RIGHT_OPEN };
        crate::widgets::icon(canvas, icon, &geo.panel_btn, scale(16, dpi), if hot || geo.panel_open { pal.text } else { pal.dim }, &tb);
    }

    fn paint_panel(&mut self, dc: HDC, canvas: Canvas, st: &Settings, pal: &Palette, dpi: i32, geo: &Geo, toc_sb_w: i32) {
        let p = geo.panel;
        fill(dc, &p, pal.bar);
        fill(dc, &rect(p.left, p.top, p.left + 1, p.bottom), pal.line);
        let pv = geo.preview;
        fill(dc, &rect(pv.left, pv.bottom - 1, pv.right, pv.bottom), pal.line);
        fill(dc, &rect(p.left + 1, geo.info_bottom - 1, p.right, geo.info_bottom), pal.line);
        let pad = scale(14, dpi);

        // Show Metrics at the top of the panel, above the preview box.
        self.switch(dc, canvas, pal, dpi, &geo.metrics_switch, st.glyph_metrics, true, &tr("ShowMetrics"), self.hover == GHover::Metrics);
        if let Some(f) = &self.fonts {
            self.metrics_w = crate::widgets::switch_width(dc, f.ui, dpi, &tr("ShowMetrics"));
        }
        // "2048 UPM": on the baseline of the switch label, its right edge on
        // that of the metric numbers.
        if let (true, Some(f), Some(g)) = (st.glyph_metrics, &self.fonts, &self.glyphs) {
            if !g.is_bitmap() && g.metrics.upem > 0 {
                let ms = geo.metrics_switch;
                let base = with_font(dc, f.ui, || ms.top + (ms.bottom - ms.top - gdi::line_height(dc)) / 2 + ascent(dc));
                with_font(dc, f.small, || {
                    unsafe { SetTextColor(dc, pal.dim) };
                    let top = base - ascent(dc);
                    let r = rect(pv.left + pad / 2, top, pv.right - pad / 2, top + gdi::line_height(dc));
                    draw_text(dc, &format!("{} UPM", g.metrics.upem), &r, DT_RIGHT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX);
                });
            }
        }

        // Big glyph and metric lines.
        if let Some(sel) = self.sel {
            let u = ucd();
            let (cp, gid) = match sel {
                Sel::Cp(c) => (Some(c), self.glyphs.as_ref().and_then(|g| g.gid(c))),
                Sel::Gid(g) => (None, Some(g)),
            };
            if let (Some(gid), Some(g)) = (gid, self.glyphs.as_mut()) {
                g.set_foreground(pal.text);
                let m = g.metrics;
                let box_h = pv.bottom - pv.top;
                let span = (m.ascender - m.descender).max(1);
                let bitmap = g.is_bitmap();
                // Ascender to descender fills 60 % of the preview box.
                let (px, bscale): (u32, i32) = if bitmap {
                    (0, ((box_h * 3 / 5) / span).max(1))
                } else {
                    (((box_h * 3 / 5) as i64 * m.upem as i64 / span as i64) as u32, 1)
                };
                let k = |v: i32| if bitmap { v * bscale } else { (v as i64 * px as i64 / m.upem.max(1) as i64) as i32 };
                let base = pv.top + (box_h - k(span)) / 2 + k(m.ascender);
                if let Some(bm) = g.render(gid, px.max(1)) {
                    let adv = if bitmap { bm.advance * bscale } else { bm.advance };
                    let pen = (pv.left + pv.right) / 2 - adv / 2;
                    unsafe { GdiFlush() };
                    let clip = rect(pv.left, pv.top, pv.right, pv.bottom - 1);
                    if st.glyph_metrics {
                        // Side bearings: solid lines at the pen and advance, fading at the ends.
                        for x in [pen, pen + adv] {
                            for y in pv.top..pv.bottom - 1 {
                                let t = (y - pv.top) as f32 / box_h.max(1) as f32;
                                let fade = (t.min(1.0 - t) / 0.2).min(1.0);
                                canvas.blend(x, y, pal.accent, (fade * 200.0) as u32, &clip);
                            }
                        }
                    }
                    canvas.glyph(&bm, pen, base, pal.text, if bitmap { bscale } else { 1 }, &clip);
                    if st.glyph_metrics {
                        self.metric_lines(dc, canvas, pal, dpi, &pv, base, &m, &k, pad);
                    }
                }
            } else if let Some(c) = cp.and_then(stand_in) {
                // Not in the font: the system font, dim (reserved: nothing).
                if let Some(f) = &self.fonts {
                    with_font(dc, f.sys_big, || {
                        unsafe { SetTextColor(dc, pal.dim) };
                        draw_text(dc, &c.to_string(), &pv, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                    });
                }
            }
            // Names and codes (shifted 20 px below preview separator, baselines aligned).
            if let Some(fonts) = &self.fonts {
                let save = unsafe { SaveDC(dc) };
                unsafe { IntersectClipRect(dc, p.left + 1, pv.bottom, p.right, geo.info_bottom - 1) };
                let mut y = pv.bottom + scale(20, dpi);
                // "<control> Null", "<reserved>", "<noncharacter>".
                let special = cp.and_then(|c| u.special(c));
                let empty_codes = matches!(special, Some(Special::Reserved | Special::Noncharacter)) && gid.is_none();
                let uname = cp.and_then(|c| u.title_name(c)).unwrap_or_default();
                let name = match special {
                    Some(Special::Control) if !uname.is_empty() => format!("{} {uname}", Special::Control.label()),
                    Some(sp) => sp.label().to_string(),
                    None => uname,
                };
                if !name.is_empty() {
                    with_font(dc, fonts.bold, || {
                        unsafe { SetTextColor(dc, pal.text) };
                        let h = gdi::text_height(dc, &name, p.right - p.left - 2 * pad);
                        draw_text(dc, &name, &rect(p.left + pad, y, p.right - pad, y + h), gdi::WRAP);
                        y += h + scale(6, dpi);
                    });
                }
                let gname = gid.and_then(|g| self.glyphs.as_ref().and_then(|gl| gl.glyph_name(g))).unwrap_or_default();
                // Reserved: the labels without codes.
                let cp_codes = cp.filter(|_| !empty_codes);
                let rows: Vec<(&str, String)> = vec![
                    ("UTF-8:", cp_codes.map(|c| format!("U+{c:04X}")).unwrap_or_default()),
                    ("HTML:", cp_codes.map(|c| u.html(c)).unwrap_or_default()),
                    ("NAME:", gname),
                    ("DEC:", cp_codes.map(|c| c.to_string()).unwrap_or_default()),
                ];
                let lw = with_font(dc, fonts.small_bold, || rows.iter().map(|(l, _)| text_width(dc, l)).max().unwrap_or(0)) + scale(10, dpi);
                let (lh, ui_asc) = with_font(dc, fonts.ui, || (gdi::line_height(dc), ascent(dc)));
                let sm_asc = with_font(dc, fonts.small_bold, || ascent(dc));
                let dy_label = ui_asc - sm_asc;
                for (l, v) in rows {
                    with_font(dc, fonts.small_bold, || {
                        unsafe { SetTextColor(dc, pal.text) };
                        draw_text(dc, l, &rect(p.left + pad, y + dy_label, p.left + pad + lw, y + lh + dy_label), DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX);
                    });
                    with_font(dc, fonts.ui, || {
                        unsafe { SetTextColor(dc, pal.text) };
                        draw_text(dc, &v, &rect(p.left + pad + lw, y, p.right - pad, y + lh), DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
                    });
                    y += lh;
                }
                unsafe { RestoreDC(dc, save) };
            }
        }

        // Table of Contents (Unicode Ranges list).
        self.paint_toc(dc, canvas, st, pal, dpi, geo, toc_sb_w);
    }

    fn paint_toc(&self, dc: HDC, canvas: Canvas, st: &Settings, pal: &Palette, dpi: i32, geo: &Geo, toc_sb_w: i32) {
        let Some(fonts) = &self.fonts else { return };
        let toc = geo.toc;
        if toc.bottom - toc.top < scale(16, dpi) || toc.right - toc.left < scale(24, dpi) {
            return;
        }
        if !st.glyph_ranges {
            // Dimmed, inactive frame with a pale hint in the middle.
            let dim_back = icons::mix(pal.bar, pal.back, 60);
            fill(dc, &toc, dim_back);
            frame(dc, &toc, pal.line);
            with_font(dc, fonts.ui, || {
                unsafe { SetTextColor(dc, icons::mix(dim_back, pal.dim, 170)) };
                let r = rect(toc.left + 4, toc.top, toc.right - 4, toc.bottom);
                draw_text(dc, &tr("RangesOff"), &r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            });
            return;
        }
        fill(dc, &toc, pal.back);
        frame(dc, &toc, pal.line);

        // Filter row: funnel on the left, the EDIT control (a child window)
        // in the middle, the clear cross on the right when there is text.
        let f = geo.toc_filter;
        fill(dc, &rect(f.left + 1, f.bottom - 1, f.right - 1, f.bottom), pal.line);
        let icon = toc_icon_size(dpi);
        let iy = (f.top + f.bottom - icon) / 2;
        unsafe { GdiFlush() };
        for (x, y, a) in icons::raster(icons::FUNNEL, f.left + scale(8, dpi), iy, icon) {
            canvas.blend(x, y, pal.dim, a as u32, &f);
        }
        if !self.toc_filter.is_empty() {
            let c = toc_clear_rect(geo, dpi);
            let hot = self.hover == GHover::TocClear;
            if hot {
                canvas.round_rect(c.left as f32, c.top as f32, c.right as f32, c.bottom as f32, 3.0, pal.hover, &f);
            }
            let off = (c.right - c.left - icon) / 2;
            for (x, y, a) in icons::raster(icons::X, c.left + off, c.top + off, icon) {
                canvas.blend(x, y, if hot { pal.text } else { pal.dim }, a as u32, &f);
            }
        }

        let list = geo.toc_list;
        let inner_r = list.right - 1 - toc_sb_w;
        let inner = rect(list.left + 1, list.top + 1, inner_r.max(list.left + 1), list.bottom - 1);
        let save = unsafe { SaveDC(dc) };
        unsafe { IntersectClipRect(dc, inner.left, inner.top, inner.right, inner.bottom) };

        let row_h = self.toc_row_h(dc, dpi);
        let pad_x = scale(8, dpi);
        let active_sec = self.sel.and_then(|s| self.find_cell(s)).map(|(si, _)| si);
        if self.toc_items.is_empty() && !self.toc_filter.is_empty() {
            with_font(dc, fonts.ui, || {
                unsafe { SetTextColor(dc, pal.dim) };
                draw_text(dc, "\u{2014}", &rect(inner.left, inner.top, inner.right, inner.top + row_h), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            });
        }
        for (vi, &si) in self.toc_items.iter().enumerate() {
            let Some(s) = self.sections.get(si) else { continue };
            let ry = inner.top + vi as i32 * row_h - self.toc_top;
            if ry + row_h < inner.top {
                continue;
            }
            if ry > inner.bottom {
                break;
            }
            let row = rect(inner.left, ry, inner.right, ry + row_h);
            let hovered = self.hover == GHover::Toc(si);
            let active = active_sec == Some(si);
            if hovered {
                fill(dc, &row, pal.hover);
            }
            if active {
                fill(dc, &rect(row.left, row.top + scale(2, dpi), row.left + scale(2, dpi).max(2), row.bottom - scale(2, dpi)), pal.accent);
            }
            let (name, count) = toc_name(&s.title);
            let count_w = match count {
                Some(c) => with_font(dc, fonts.small, || text_width(dc, c)) + pad_x,
                None => 0,
            };
            let name_r = rect(row.left + pad_x, row.top, (row.right - pad_x - count_w).max(row.left + pad_x), row.bottom);
            with_font(dc, if active { fonts.bold } else { fonts.ui }, || {
                unsafe { SetTextColor(dc, if hovered || active { pal.accent } else { pal.text }) };
                draw_text(dc, name, &name_r, gdi::LINE);
            });
            if let Some(c) = count {
                let cnt_r = rect(name_r.right, row.top, row.right - pad_x, row.bottom);
                with_font(dc, fonts.small, || {
                    unsafe { SetTextColor(dc, pal.dim) };
                    draw_text(dc, c, &cnt_r, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                });
            }
        }
        unsafe { RestoreDC(dc, save) };
    }

    #[allow(clippy::too_many_arguments)]
    fn metric_lines(&self, dc: HDC, canvas: Canvas, pal: &Palette, dpi: i32, pv: &RECT, base: i32, m: &crate::render::Metrics, k: &dyn Fn(i32) -> i32, pad: i32) {
        let Some(fonts) = &self.fonts else { return };
        let mut lines: Vec<(&str, i32, i32)> = vec![("ascender", m.ascender, base - k(m.ascender))];
        if let Some(c) = m.cap_height {
            lines.push(("cap height", c, base - k(c)));
        }
        if let Some(x) = m.x_height {
            lines.push(("x-height", x, base - k(x)));
        }
        lines.push(("baseline", 0, base));
        lines.push(("descender", m.descender, base - k(m.descender)));
        lines.sort_by_key(|l| l.2);
        let lh = with_font(dc, fonts.small, || gdi::line_height(dc));
        let clip = rect(pv.left, pv.top, pv.right, pv.bottom - 1);
        unsafe { GdiFlush() };
        for &(name, _, y) in &lines {
            let color = if name == "baseline" { pal.dim } else { pal.accent };
            // Dashed: 4 on, 3 off.
            for x in pv.left + scale(6, dpi)..pv.right - scale(6, dpi) {
                if (x - pv.left) % 7 < 4 {
                    canvas.blend(x, y, color, 230, &clip);
                }
            }
        }
        // Labels: above their line; stacked so that no two labels overlap
        // (lines close together push the next label down, then everything
        // is pulled up again above the bottom of the box). A label that
        // crosses a dashed line gets a panel-coloured plate under its text;
        // plates are drawn before all texts, so a plate never hides a label.
        let gap = scale(1, dpi);
        let n = lines.len();
        let mut tops: Vec<i32> = lines.iter().map(|l| l.2 - lh - 1).collect();
        for i in 0..n {
            let min_top = if i == 0 { pv.top + 1 } else { tops[i - 1] + lh + gap };
            tops[i] = tops[i].max(min_top);
        }
        for i in (0..n).rev() {
            let max_top = if i + 1 == n { pv.bottom - 2 - lh } else { tops[i + 1] - lh - gap };
            tops[i] = tops[i].min(max_top);
        }
        let x0 = pv.left + pad / 2;
        let x1 = pv.right - pad / 2;
        let texts: Vec<(String, String)> = lines.iter().map(|&(name, value, _)| (tr_metric(name), value.to_string())).collect();
        with_font(dc, fonts.small, || {
            for (i, (label, value)) in texts.iter().enumerate() {
                let (top, bottom) = (tops[i], tops[i] + lh);
                if lines.iter().any(|l| l.2 >= top && l.2 < bottom) {
                    let lw = text_width(dc, label);
                    let vw = text_width(dc, value);
                    fill(dc, &rect(x0 - 1, top, x0 + lw + 2, bottom), pal.bar);
                    fill(dc, &rect(x1 - vw - 2, top, x1 + 1, bottom), pal.bar);
                }
            }
            unsafe { SetTextColor(dc, pal.dim) };
            for (i, (label, value)) in texts.iter().enumerate() {
                let r = rect(x0, tops[i], x1, tops[i] + lh);
                draw_text(dc, label, &r, DT_LEFT | DT_SINGLELINE | DT_NOPREFIX);
                draw_text(dc, value, &r, DT_RIGHT | DT_SINGLELINE | DT_NOPREFIX);
            }
        });
    }
}

/// What to draw for a character the font lacks: the character itself (in
/// the system font); a control: its Control Pictures symbol; reserved and
/// noncharacters: nothing.
fn stand_in(cp: u32) -> Option<char> {
    match ucd().special(cp) {
        Some(Special::Control) => control_picture(cp),
        Some(_) => None,
        None => char::from_u32(cp),
    }
}

/// TOC row text: the range name and the "have/total" count.
fn toc_name(title: &str) -> (&str, Option<&str>) {
    match title.rsplit_once(": ") {
        Some((n, c)) => (n, Some(c)),
        None => (title, None),
    }
}

pub(crate) fn tr_metric(name: &str) -> String {
    let key = match name {
        "ascender" => "MetricAscender",
        "cap height" => "MetricCapHeight",
        "x-height" => "MetricXHeight",
        "baseline" => "MetricBaseline",
        _ => "MetricDescender",
    };
    tr(key)
}

fn knob_r(dpi: i32) -> i32 {
    scale(7, dpi)
}

/// Rail ends of the Cell Size slider inside its rectangle `s`.
fn rail(s: &RECT, dpi: i32) -> (i32, i32) {
    let k = knob_r(dpi) + 1;
    (s.left + k, (s.right - k).max(s.left + k + 1))
}

fn toc_icon_size(dpi: i32) -> i32 {
    scale(14, dpi)
}

/// The clear button at the right end of the TOC filter row.
pub fn toc_clear_rect(geo: &Geo, dpi: i32) -> RECT {
    let f = geo.toc_filter;
    let b = scale(22, dpi).min(f.bottom - f.top - 4).max(8);
    let top = (f.top + f.bottom - b) / 2;
    rect(f.right - scale(4, dpi) - b, top, f.right - scale(4, dpi), top + b)
}

/// Where the viewer puts the EDIT control of the TOC filter.
pub fn toc_edit_rect(geo: &Geo, dpi: i32, font_h: i32) -> RECT {
    let f = geo.toc_filter;
    let left = f.left + scale(8, dpi) + toc_icon_size(dpi) + scale(6, dpi);
    let right = toc_clear_rect(geo, dpi).left - scale(4, dpi);
    let h = (font_h + scale(4, dpi)).min(f.bottom - f.top - 2);
    let top = (f.top + f.bottom - h) / 2;
    rect(left, top, right.max(left + 1), top + h)
}

pub fn slider_x(s: &RECT, dpi: i32, v: i32) -> i32 {
    let (l, r) = rail(s, dpi);
    let t = (v - GLYPH_CELL_MIN) as f32 / (GLYPH_CELL_MAX - GLYPH_CELL_MIN) as f32;
    l + (t * (r - l) as f32).round() as i32
}

pub fn slider_value(s: &RECT, dpi: i32, x: i32) -> i32 {
    let (l, r) = rail(s, dpi);
    let t = (x - l) as f32 / (r - l).max(1) as f32;
    (GLYPH_CELL_MIN as f32 + t.clamp(0.0, 1.0) * (GLYPH_CELL_MAX - GLYPH_CELL_MIN) as f32).round() as i32
}

#[allow(clippy::too_many_arguments)]
pub fn hover_at(v: &GlyphsView, st: &Settings, dpi: i32, plaque: i32, toc_row_h: i32, toc_sb_w: i32, geo: &Geo, x: i32, y: i32) -> GHover {
    if in_rect(&geo.panel_btn, x, y) {
        return GHover::PanelBtn;
    }
    if in_rect(&geo.ranges_switch, x, y) {
        return GHover::Ranges;
    }
    if in_rect(&geo.covered_switch, x, y) && st.glyph_ranges {
        return GHover::NotCovered;
    }
    if in_rect(&geo.slider, x, y) {
        return GHover::Slider;
    }
    let ms = geo.metrics_switch;
    let ms = if v.metrics_w > 0 { rect(ms.left, ms.top, (ms.left + v.metrics_w).min(ms.right), ms.bottom) } else { ms };
    if in_rect(&ms, x, y) {
        return GHover::Metrics;
    }
    if st.glyph_ranges {
        if !v.toc_filter.is_empty() && in_rect(&toc_clear_rect(geo, dpi), x, y) {
            return GHover::TocClear;
        }
        let l = geo.toc_list;
        let toc_inner = rect(l.left + 1, l.top + 1, l.right - 1 - toc_sb_w, l.bottom - 1);
        if in_rect(&toc_inner, x, y) && toc_row_h > 0 {
            let idx = ((y - toc_inner.top + v.toc_top) / toc_row_h) as usize;
            if let Some(&si) = v.toc_items.get(idx) {
                return GHover::Toc(si);
            }
        }
    }
    if in_rect(&geo.area, x, y) {
        let py = y - geo.area.top + v.top;
        if let Some((s, c)) = v.cell_at(st, dpi, plaque, x - geo.area.left, py) {
            return GHover::Cell(s, c);
        }
    }
    GHover::None
}
