//! The Info tab: layout of an InfoDoc into blocks, drawing, hit testing.
//! The layout is computed for a width and the set of unfolded blocks;
//! drawing takes the scroll offset.

use std::collections::HashSet;
use std::rc::Rc;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::config::{TablesLayout, Variant};
use crate::font::model::{FieldKind, Grid, InfoDoc, Item, SecKind, WARN, field_text, heading_text};
use crate::gdi::{self, Palette, draw_text, fill, frame, rect, scale, text_height, text_width};
use crate::icons;
use crate::pack;

/// Fonts of the page. `h` = H1, H2, H3; `h_small` = the same at small-caps size.
pub struct Fonts {
    pub ui: HFONT,
    pub bold: HFONT,
    pub link: HFONT,
    pub code: HFONT,
    pub h: [HFONT; 3],
    pub h_small: [HFONT; 3],
}

/// What the page needs besides the document.
pub struct Ctx<'a> {
    /// Sections shown: Checks, Tech Specs (the tool bar of the tab).
    pub show: [bool; 2],
    pub fonts: &'a Fonts,
    pub dpi: i32,
    /// Lines of a folded block.
    pub fold_lines: i32,
    /// Unfolded blocks.
    pub open: &'a HashSet<FoldKey>,
    /// Heading margins (top, bottom) in pixels at 100 %, and variants.
    pub margins: [(i32, i32); 3],
    pub variants: [Variant; 3],
    /// Heading colours for the current theme (COLORREF).
    pub colors: [u32; 3],
    /// How narrow Tech Specs tables are laid out.
    pub tables_layout: TablesLayout,
}

/// The sign before the value of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    None,
    Warn,
    Ok,
}

impl Ctx<'_> {
    /// Is a section of this kind shown?
    pub fn shown(&self, k: SecKind) -> bool {
        match k {
            SecKind::Plain => true,
            SecKind::Checks => self.show[0],
            SecKind::TechSpecs => self.show[1],
        }
    }
}

/// Room for the sign before a value.
fn sign_w(dpi: i32) -> i32 {
    scale(24, dpi)
}

/// A foldable place: a field, a grid row (long cell), a group of grid rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FoldKey {
    pub sec: usize,
    pub item: usize,
    pub row: usize,
    pub group: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fold {
    pub key: FoldKey,
    pub open: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Title,
    Section,
    /// `value_x`: left edge of the value column; `boxed`: framed block;
    /// `sign`: a warning sign or a tick before the value (Checks).
    Field { value_x: i32, boxed: bool, url: bool, fold: Option<Fold>, sign: Sign },
    /// Field::Tiles: `per` lines in a block; the blocks' left edges; the
    /// columns inside a block (right edge of the value, left edge of the text).
    Tiles { value_x: i32, per: usize, blocks: Rc<Vec<(i32, (i32, i32))>> },
    Heading,
    GridHead { cols: Rc<Vec<(i32, i32)>>, btn_x: Option<i32> },
    /// `button`: this row shows the fold button (`fold` or `group`).
    /// `group`: the row belongs to an unfolded group.
    /// `last`: the last row of an unfolded group (its line goes to the right edge).
    GridRow { cols: Rc<Vec<(i32, i32)>>, btn_x: Option<i32>, fold: Option<Fold>, group: Option<FoldKey>, button: bool, last: bool },
    /// A folded group of rows: one empty row with "…".
    GroupFolded { cols: Rc<Vec<(i32, i32)>>, btn_x: Option<i32>, key: FoldKey, end: usize },
    Note,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub y: i32,
    pub h: i32,
    /// Horizontal extent for hit testing (parts of a split grid).
    pub x0: i32,
    pub x1: i32,
    pub sec: usize,
    pub item: usize,
    pub row: usize,
    pub kind: Kind,
}

#[derive(Default)]
pub struct Layout {
    pub width: i32,
    /// Height of the scrolling content (under the header).
    pub height: i32,
    /// Height of the fixed header with H1 (0: no title); the line under it
    /// is one pixel more. The title block has negative page y (above the
    /// content, not scrolled).
    pub header_h: i32,
    pub blocks: Vec<Block>,
}

struct Metrics {
    /// Left and right page margins, top margin.
    pad: i32,
    pad_r: i32,
    top: i32,
    row_gap: i32,
    label_gap: i32,
    cell: i32,
    box_pad: i32,
    btn: i32,
    icon: i32,
}

fn metrics(dpi: i32) -> Metrics {
    Metrics {
        pad: scale(20, dpi),
        pad_r: scale(12, dpi),
        top: scale(8, dpi),
        row_gap: scale(4, dpi),
        label_gap: scale(16, dpi),
        cell: scale(6, dpi),
        box_pad: scale(6, dpi),
        btn: scale(24, dpi),
        icon: scale(16, dpi),
    }
}

pub use crate::gdi::with_font;

pub fn ascent(dc: HDC) -> i32 {
    gdi::ascent(dc)
}

/// Text at a baseline, one line.
pub fn text_out(dc: HDC, x: i32, baseline: i32, s: &str) {
    if s.is_empty() {
        return;
    }
    let w: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        let old = SetTextAlign(dc, TA_BASELINE | TA_LEFT);
        ExtTextOutW(dc, x, baseline, 0, std::ptr::null(), w.as_ptr(), w.len() as u32, std::ptr::null());
        SetTextAlign(dc, old);
    }
}

// ---------------------------------------------------------------------------
// Headings: variants and the table tag

/// Runs of a heading text for a variant: (text, small). Small runs are drawn
/// upper-case with the small font (synthesized small capitals: GDI has no
/// access to the smcp feature). Digits are drawn with the small font too.
pub fn caps_runs(s: &str, v: Variant) -> Vec<(String, bool)> {
    if v == Variant::Normal {
        return vec![(s.to_string(), false)];
    }
    let mut out: Vec<(String, bool)> = Vec::new();
    for c in s.chars() {
        let small = c.is_ascii_digit() || (c.is_alphabetic() && (v == Variant::AllSmallCaps || c.is_lowercase()));
        let piece: String = if small { c.to_uppercase().collect() } else { c.to_string() };
        match out.last_mut() {
            Some((t, sm)) if *sm == small => t.push_str(&piece),
            _ => out.push((piece, small)),
        }
    }
    out
}

/// Width of the code chip of a tag.
fn chip_width(dc: HDC, ctx: &Ctx, tag: &str) -> i32 {
    with_font(dc, ctx.fonts.code, || text_width(dc, tag)) + 2 * scale(4, ctx.dpi)
}

/// Ascent and descent of the code font used for table tag chips.
fn code_metrics(dc: HDC, ctx: &Ctx) -> (i32, i32) {
    with_font(dc, ctx.fonts.code, || {
        let a = ascent(dc);
        (a, (gdi::line_height(dc) - a).max(0))
    })
}

/// Vertical padding added around code font ascent/descent inside the tag chip.
/// Consolas has ~3 px above cap height and ~3 px descent at 96 DPI, so 1 px
/// gives 4 px from outer border to cap height / baseline (matching 4 px sides).
fn chip_pad_v(dpi: i32) -> i32 {
    scale(1, dpi)
}

/// Single-line width of a heading (with optional table tag chip).
fn heading_width(dc: HDC, ctx: &Ctx, level: usize, tag: Option<&str>, text: &str) -> i32 {
    let (big, small) = (ctx.fonts.h[level], ctx.fonts.h_small[level]);
    let mut w = 0;
    if let Some(t) = tag {
        w += chip_width(dc, ctx, t) + with_font(dc, big, || text_width(dc, " \u{00B7} "));
    }
    for (t, sm) in caps_runs(text, ctx.variants[level]) {
        let f = if sm { small } else { big };
        w += with_font(dc, f, || text_width(dc, &t));
    }
    w
}

/// Height of a heading. Normal headings without a tag wrap; the others are one line.
fn heading_height(dc: HDC, ctx: &Ctx, level: usize, tag: Option<&str>, text: &str, width: i32) -> i32 {
    let f = ctx.fonts.h[level];
    if tag.is_none() && ctx.variants[level] == Variant::Normal {
        return with_font(dc, f, || text_height(dc, text, width));
    }
    let (ba, bd) = with_font(dc, f, || {
        let a = ascent(dc);
        (a, (gdi::line_height(dc) - a).max(0))
    });
    if tag.is_some() {
        let (ca, cd) = code_metrics(dc, ctx);
        let pv = chip_pad_v(ctx.dpi);
        ba.max(ca + pv) + bd.max(cd + pv)
    } else {
        ba + bd
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_heading(dc: HDC, ctx: &Ctx, pal: &Palette, level: usize, tag: Option<&str>, text: &str, r: &RECT) {
    let (big, small) = (ctx.fonts.h[level], ctx.fonts.h_small[level]);
    unsafe { SetTextColor(dc, ctx.colors[level]) };
    if tag.is_none() && ctx.variants[level] == Variant::Normal {
        with_font(dc, big, || draw_text(dc, text, r, gdi::WRAP));
        return;
    }
    let (ba, bd) = with_font(dc, big, || {
        let a = ascent(dc);
        (a, (gdi::line_height(dc) - a).max(0))
    });
    let pv = chip_pad_v(ctx.dpi);
    let (above, below) = if tag.is_some() {
        let (ca, cd) = code_metrics(dc, ctx);
        (ba.max(ca + pv), bd.max(cd + pv))
    } else {
        (ba, bd)
    };
    let h = r.bottom - r.top;
    let base = r.top + ((h - (above + below)) / 2).max(0) + above;
    let save = unsafe { SaveDC(dc) };
    unsafe { IntersectClipRect(dc, r.left, r.top, r.right, r.bottom) };
    let mut x = r.left;
    if let Some(t) = tag {
        let cw = chip_width(dc, ctx, t);
        let (ca, cd) = code_metrics(dc, ctx);
        let chip = rect(x, base - ca - pv, x + cw, base + cd + pv);
        // Frame with corners rounded by 4 px (CSS border-radius: 4px → ellipse 8×8).
        unsafe {
            let pen = CreatePen(PS_SOLID, 1, pal.line);
            let brush = CreateSolidBrush(pal.head);
            let (op, ob) = (SelectObject(dc, pen), SelectObject(dc, brush));
            let r2 = scale(8, ctx.dpi);
            RoundRect(dc, chip.left, chip.top, chip.right, chip.bottom, r2, r2);
            SelectObject(dc, op);
            SelectObject(dc, ob);
            DeleteObject(pen);
            DeleteObject(brush);
        }
        with_font(dc, ctx.fonts.code, || {
            unsafe { SetTextColor(dc, pal.text) };
            text_out(dc, x + scale(4, ctx.dpi), base, t);
        });
        x += cw;
        unsafe { SetTextColor(dc, ctx.colors[level]) };
        let dot = " \u{00B7} ";
        with_font(dc, big, || text_out(dc, x, base, dot));
        x += with_font(dc, big, || text_width(dc, dot));
    }
    for (t, sm) in caps_runs(text, ctx.variants[level]) {
        let f = if sm { small } else { big };
        with_font(dc, f, || text_out(dc, x, base, &t));
        x += with_font(dc, f, || text_width(dc, &t));
    }
    unsafe { RestoreDC(dc, save) };
}

// ---------------------------------------------------------------------------
// Layout

/// Width of the label column of a section: the longest label, at most 40 %
/// of the page. All sections but Tech Specs share one width (they read as one list).
fn label_width(dc: HDC, doc: &InfoDoc, secs: impl Fn(usize) -> bool, max: i32) -> i32 {
    let mut w = 0;
    for (_, s) in doc.sections.iter().enumerate().filter(|(i, _)| secs(*i)) {
        for it in &s.items {
            if let Item::Field(f) = it {
                w = w.max(text_width(dc, &f.label));
            }
        }
    }
    w.min(max)
}

/// Text that may fold: it has line breaks, or it is one very long line.
fn foldable_text(s: &str) -> bool {
    s.contains('\n') || s.chars().count() > LONG_LINE
}

/// A one-line value longer than this (characters with spaces) folds.
const LONG_LINE: usize = 1300;

/// Does a grid need the fold button column?
fn grid_needs_button(g: &Grid) -> bool {
    !g.groups.is_empty() || g.rows.iter().flatten().any(|c| foldable_text(c))
}

fn blk(y: i32, h: i32, sec: usize, item: usize, row: usize, kind: Kind) -> Block {
    Block { y, h, x0: 0, x1: i32::MAX, sec, item, row, kind }
}

/// Does a grid want the full page width (fold button, single column, or a long value)?
fn grid_wants_full_width(g: &Grid) -> bool {
    grid_needs_button(g)
        || g.columns.len() <= 1
        || g.rows.iter().any(|r| r.last().is_some_and(|c| c.chars().count() > 40))
}

/// Natural width of a grid (no stretching to page width; last column has a modest minimum).
fn grid_natural_width(dc: HDC, fonts: &Fonts, g: &Grid, cell: i32, dpi: i32) -> i32 {
    let n = g.columns.len();
    if n == 0 {
        return 0;
    }
    let min_last = scale(72, dpi);
    let mut sum = 0;
    for c in 0..n {
        let head = with_font(dc, fonts.bold, || text_width(dc, &g.columns[c]));
        let body = with_font(dc, fonts.ui, || {
            g.rows
                .iter()
                .filter_map(|r| r.get(c))
                .map(|s| s.lines().map(|l| text_width(dc, l)).max().unwrap_or(0))
                .max()
                .unwrap_or(0)
        });
        let mut w = head.max(body) + 2 * cell;
        if c + 1 == n {
            w = w.max(min_last);
        }
        sum += w;
    }
    sum
}

/// Column (x, width) inside a narrow tile of width `tile_w`: natural widths,
/// with the last column extended to `tile_w` so the grid aligns with its heading.
fn grid_columns_tiled(dc: HDC, fonts: &Fonts, g: &Grid, tile_w: i32, cell: i32, dpi: i32) -> Vec<(i32, i32)> {
    let n = g.columns.len();
    if n == 0 {
        return Vec::new();
    }
    let min_last = scale(72, dpi);
    let mut w: Vec<i32> = (0..n)
        .map(|c| {
            let head = with_font(dc, fonts.bold, || text_width(dc, &g.columns[c]));
            let body = g
                .rows
                .iter()
                .filter_map(|r| r.get(c))
                .map(|s| s.lines().map(|l| text_width(dc, l)).max().unwrap_or(0))
                .max()
                .unwrap_or(0);
            let v = head.max(body) + 2 * cell;
            if c + 1 == n { v.max(min_last) } else { v }
        })
        .collect();
    let sum: i32 = w.iter().sum();
    if sum < tile_w {
        w[n - 1] += tile_w - sum;
    }
    let mut x = 0;
    w.into_iter()
        .map(|v| {
            let r = (x, v);
            x += v;
            r
        })
        .collect()
}

/// Lay out a subsection unit (`items[start..end]`, consisting of Heading / Grid / Note)
/// at `(x0, y0)` within `avail_w`. When `tiled` is true, every block's `x0..x1` is
/// bounded to `[x0, x0 + avail_w]` and grids align to `avail_w`.
#[allow(clippy::too_many_arguments)]
fn layout_unit(
    dc: HDC,
    ctx: &Ctx,
    m: &Metrics,
    items: &[Item],
    si: usize,
    start: usize,
    end: usize,
    x0: i32,
    y0: i32,
    avail_w: i32,
    tiled: bool,
    line_h: i32,
    fold_h: i32,
    blocks: &mut Vec<Block>,
) -> i32 {
    let fonts = ctx.fonts;
    let mg2 = (scale(ctx.margins[2].0, ctx.dpi), scale(ctx.margins[2].1, ctx.dpi));
    let mut y = y0;
    let set_x = |b: &mut Block| {
        if tiled {
            b.x0 = x0;
            b.x1 = x0 + avail_w;
        }
    };
    for (idx, it) in items.iter().enumerate().take(end).skip(start) {
        match it {
            Item::Heading { tag, text } => {
                y += mg2.0;
                let h = heading_height(dc, ctx, 2, tag.as_deref(), text, avail_w);
                let mut b = blk(y, h, si, idx, 0, Kind::Heading);
                set_x(&mut b);
                blocks.push(b);
                y += h + mg2.1;
            }
            Item::Note(t) => {
                let h = with_font(dc, fonts.ui, || text_height(dc, t, avail_w));
                let mut b = blk(y, h, si, idx, 0, Kind::Note);
                set_x(&mut b);
                blocks.push(b);
                y += h + m.row_gap;
            }
            Item::Grid(g) => {
                let need_btn = grid_needs_button(g);
                let grid_w = if need_btn { avail_w - m.btn } else { avail_w };
                let cols = with_font(dc, fonts.ui, || {
                    if tiled {
                        grid_columns_tiled(dc, fonts, g, grid_w, m.cell, ctx.dpi)
                    } else {
                        grid_columns(dc, fonts, g, grid_w, m.cell, ctx.dpi)
                    }
                });
                let cols: Rc<Vec<(i32, i32)>> = Rc::new(cols.into_iter().map(|(x, w)| (x0 + x, w)).collect());
                let btn_x = need_btn.then(|| cols.last().map(|&(x, w)| x + w).unwrap_or(x0 + grid_w));
                let hh = with_font(dc, fonts.bold, || row_height(dc, &g.columns, &cols, m.cell));
                let mut b = blk(y, hh, si, idx, 0, Kind::GridHead { cols: cols.clone(), btn_x });
                set_x(&mut b);
                blocks.push(b);
                y += hh;
                let mut ri = 0;
                while ri < g.rows.len() {
                    if let Some(gr) = g.groups.iter().find(|r| r.start == ri && !r.is_empty()) {
                        let key = FoldKey { sec: si, item: idx, row: gr.start, group: true };
                        if !ctx.open.contains(&key) {
                            let h = line_h + m.cell / 2 + m.cell;
                            let kind = Kind::GroupFolded { cols: cols.clone(), btn_x, key, end: gr.end };
                            let mut b = blk(y, h, si, idx, ri, kind);
                            set_x(&mut b);
                            blocks.push(b);
                            y += h;
                            ri = gr.end;
                            continue;
                        }
                        for r in gr.clone() {
                            let h = with_font(dc, fonts.ui, || row_height(dc, &g.rows[r], &cols, m.cell));
                            let kind = Kind::GridRow {
                                cols: cols.clone(),
                                btn_x,
                                fold: None,
                                group: Some(key),
                                // The button stays on the first row of the group.
                                button: r == gr.start,
                                last: r + 1 == gr.end,
                            };
                            let mut b = blk(y, h, si, idx, r, kind);
                            set_x(&mut b);
                            blocks.push(b);
                            y += h;
                        }
                        ri = gr.end;
                        continue;
                    }
                    let full = with_font(dc, fonts.ui, || cells_height(dc, &g.rows[ri], &cols, m.cell));
                    let may_fold = g.rows[ri].iter().any(|c| foldable_text(c));
                    let (h, fold) = if may_fold && full > fold_h && btn_x.is_some() {
                        let key = FoldKey { sec: si, item: idx, row: ri, group: false };
                        let open = ctx.open.contains(&key);
                        (if open { full } else { fold_h } + m.cell / 2 + m.cell, Some(Fold { key, open }))
                    } else {
                        (full + m.cell / 2 + m.cell, None)
                    };
                    let kind = Kind::GridRow { cols: cols.clone(), btn_x, fold, group: None, button: fold.is_some(), last: false };
                    let mut b = blk(y, h, si, idx, ri, kind);
                    set_x(&mut b);
                    blocks.push(b);
                    y += h;
                    ri += 1;
                }
                y += m.row_gap * 2;
            }
            Item::Field(_) => {}
        }
    }
    y
}

enum SecEntry {
    Unit { start: usize, end: usize, full_width: bool, tile_w: i32 },
    Other(usize),
}

#[allow(clippy::too_many_arguments)]
fn place_narrow_group(
    dc: HDC,
    ctx: &Ctx,
    m: &Metrics,
    items: &[Item],
    si: usize,
    units: &[(usize, usize, i32)],
    y0: i32,
    inner: i32,
    tile_gap: i32,
    use_skyline: bool,
    sort_by_height: bool,
    line_h: i32,
    fold_h: i32,
    blocks: &mut Vec<Block>,
) -> i32 {
    if units.is_empty() {
        return y0;
    }
    let mut measured: Vec<(usize, usize, i32, i32)> = units
        .iter()
        .map(|&(start, end, tile_w)| {
            let mut scratch = Vec::new();
            let h = layout_unit(dc, ctx, m, items, si, start, end, 0, 0, tile_w, true, line_h, fold_h, &mut scratch);
            (start, end, tile_w, h)
        })
        .collect();
    if sort_by_height {
        measured.sort_by_key(|&(_, _, _, h)| h);
    }
    let sizes: Vec<(i32, i32)> = measured.iter().map(|&(_, _, w, h)| (w, h)).collect();
    let (placed, total_h) = if use_skyline {
        pack::pack_skyline(&sizes, inner, tile_gap)
    } else {
        pack::pack_rows(&sizes, inner, tile_gap)
    };
    // compact, dense, height: the tables of a row widen (last column) until
    // the free space on the right is filled.
    let justified = (ctx.tables_layout != TablesLayout::Default).then(|| pack::justify(&sizes, &placed, inner, tile_gap));
    for p in placed {
        let (start, end, tile_w, _) = measured[p.index];
        let (x, w) = justified.as_ref().map(|j| j[p.index]).unwrap_or((p.x, tile_w));
        layout_unit(dc, ctx, m, items, si, start, end, m.pad + x, y0 + p.y, w, true, line_h, fold_h, blocks);
    }
    y0 + total_h
}

#[allow(clippy::too_many_arguments)]
fn layout_other(
    dc: HDC,
    ctx: &Ctx,
    m: &Metrics,
    items: &[Item],
    si: usize,
    ii: usize,
    width: i32,
    inner: i32,
    lw: i32,
    y0: i32,
    line_h: i32,
    fold_h: i32,
    blocks: &mut Vec<Block>,
) -> i32 {
    let fonts = ctx.fonts;
    let mg2 = (scale(ctx.margins[2].0, ctx.dpi), scale(ctx.margins[2].1, ctx.dpi));
    let mut y = y0;
    match &items[ii] {
        Item::Field(f) if f.kind.min_lines().is_some() => {
            let min = f.kind.min_lines().unwrap_or(3);
            let value_x = m.pad + lw + m.label_gap;
            let vw = (width - m.pad_r - value_x).max(scale(60, ctx.dpi));
            let (rows, warns) = tile_lines(&f.value);
            let (kind, h) = with_font(dc, fonts.ui, || {
                let gap = scale(8, ctx.dpi);
                // Columns inside a block: index and value (PANOSE "#2" "5"),
                // a number ("12."), or nothing before the text; a gap only
                // between what is there. Each block by its own rows: a block
                // of "1." … "9." starts at the edge of the values.
                let cols = |part: &[Vec<&str>]| {
                    let wide = |i: usize| part.iter().filter_map(|r| r.get(i)).map(|s| text_width(dc, s)).max().unwrap_or(0);
                    let (w0, w1) = (wide(0), wide(1));
                    let head = w0 + w1 + if w0 > 0 && w1 > 0 { gap } else { 0 };
                    (head, head + if head > 0 { gap } else { 0 })
                };
                let text = |r: &Vec<&str>| r.get(2).map_or(0, |s| text_width(dc, s));
                let place = |p: usize| {
                    let (mut x, mut left) = (value_x, Vec::new());
                    for part in rows.chunks(p.max(1)) {
                        let c = cols(part);
                        left.push((x, c));
                        x += c.1 + part.iter().map(text).max().unwrap_or(0) + tile_gap(ctx.dpi);
                    }
                    (x - tile_gap(ctx.dpi), left)
                };
                // As many blocks as fit, at least `min` lines in each.
                let mut per = rows.len().max(1);
                let mut blocks = place(per).1;
                for n in (2..=rows.len().div_ceil(min)).rev() {
                    let p = rows.len().div_ceil(n).max(min);
                    let (end, left) = place(p);
                    if end <= value_x + vw {
                        (per, blocks) = (p, left);
                        break;
                    }
                }
                let warn_h: i32 = warns.iter().map(|w| text_height(dc, w, vw)).sum();
                let h = per.min(rows.len()) as i32 * line_h + warn_h;
                (Kind::Tiles { value_x, per, blocks: Rc::new(blocks) }, h)
            });
            blocks.push(blk(y, h, si, ii, 0, kind));
            y += h + m.row_gap;
        }
        Item::Field(f) => {
            let value_x = m.pad + lw + m.label_gap;
            let sign = match f.kind {
                FieldKind::Warning => Sign::Warn,
                FieldKind::Passed => Sign::Ok,
                _ => Sign::None,
            };
            let vw = (width - m.pad_r - value_x).max(scale(60, ctx.dpi)) - if sign == Sign::None { 0 } else { sign_w(ctx.dpi) };
            let url = f.kind == FieldKind::Url;
            let (lh, vh, boxed, fold) = with_font(dc, fonts.ui, || {
                let lh = text_height(dc, &f.label, lw.max(1));
                // A framed block: a value with line breaks, or one very
                // long line. A framed block taller than the fold folds.
                let boxed = sign == Sign::None && (f.kind == FieldKind::Multi || f.value.chars().count() > LONG_LINE);
                if !boxed {
                    return (lh, text_height(dc, &f.value, vw), false, None);
                }
                let tw = vw - 2 * m.box_pad;
                let th = text_height(dc, &f.value, tw);
                if th <= fold_h {
                    return (lh, th + 2 * m.box_pad, true, None);
                }
                let th = text_height(dc, &f.value, tw - m.btn);
                let key = FoldKey { sec: si, item: ii, row: 0, group: false };
                let open = ctx.open.contains(&key);
                let shown = if open { th } else { fold_h };
                (lh, shown + 2 * m.box_pad, true, Some(Fold { key, open }))
            });
            let h = lh.max(vh);
            blocks.push(blk(y, h, si, ii, 0, Kind::Field { value_x, boxed, url, fold, sign }));
            y += h + m.row_gap;
        }
        Item::Heading { tag, text } => {
            y += mg2.0;
            let h = heading_height(dc, ctx, 2, tag.as_deref(), text, inner);
            blocks.push(blk(y, h, si, ii, 0, Kind::Heading));
            y += h + mg2.1;
        }
        Item::Note(t) => {
            let h = with_font(dc, fonts.ui, || text_height(dc, t, inner));
            blocks.push(blk(y, h, si, ii, 0, Kind::Note));
            y += h + m.row_gap;
        }
        Item::Grid(g) if g.split => {
            y = split_grid(dc, ctx, g, si, ii, inner, y, blocks);
            y += m.row_gap * 2;
        }
        Item::Grid(_) => {
            y = layout_unit(dc, ctx, m, items, si, ii, ii + 1, m.pad, y, inner, false, line_h, fold_h, blocks);
        }
    }
    y
}

fn tile_gap(dpi: i32) -> i32 {
    scale(24, dpi)
}

/// Lines of a Tiles or Columns field: three cells of every row (index,
/// value, text; missing cells first are empty), and the warnings.
fn tile_lines(value: &str) -> (Vec<Vec<&str>>, Vec<&str>) {
    let (warns, rows): (Vec<&str>, Vec<&str>) = value.lines().partition(|l| l.starts_with(WARN));
    fn row(l: &str) -> Vec<&str> {
        let mut cells: Vec<&str> = l.split('\t').collect();
        while cells.len() < 3 {
            cells.insert(0, "");
        }
        cells
    }
    (rows.into_iter().map(row).collect(), warns)
}

pub fn build(dc: HDC, doc: &InfoDoc, ctx: &Ctx, width: i32) -> Layout {
    let m = metrics(ctx.dpi);
    let fonts = ctx.fonts;
    let inner = (width - m.pad - m.pad_r).max(scale(120, ctx.dpi));
    let mg = |level: usize| (scale(ctx.margins[level].0, ctx.dpi), scale(ctx.margins[level].1, ctx.dpi));
    let line_h = with_font(dc, fonts.ui, || gdi::line_height(dc));
    let fold_h = line_h * ctx.fold_lines.max(1);
    let tile_gap = scale(24, ctx.dpi);
    let mut blocks = Vec::new();
    let mut header_h = 0;
    // H1 in the fixed header: its block above the content (negative y).
    if !doc.title.is_empty() {
        let (top, bottom) = mg(0);
        let h = heading_height(dc, ctx, 0, None, &doc.title, inner);
        // As in Coverage: H1 margins from the tab bar, nothing more.
        header_h = top + h + bottom;
        blocks.push(blk(top - header_h - 1, h, 0, 0, 0, Kind::Title));
    }
    // The sections from the line under the header.
    let mut y = if header_h > 0 { 0 } else { m.top };

    // Every section but Tech Specs: one value column (they read as one list).
    let listed = |i: usize| doc.sections[i].kind != SecKind::TechSpecs;
    let common = with_font(dc, fonts.ui, || label_width(dc, doc, listed, inner * 2 / 5));
    for (si, s) in doc.sections.iter().enumerate() {
        if !ctx.shown(s.kind) {
            continue;
        }
        let (top, bottom) = mg(1);
        y += top;
        // The H2 line is drawn at the bottom of the block.
        let h = heading_height(dc, ctx, 1, None, &s.title, inner) + scale(4, ctx.dpi);
        blocks.push(blk(y, h, si, 0, 0, Kind::Section));
        y += h + bottom;
        let lw = if listed(si) { common } else { with_font(dc, fonts.ui, || label_width(dc, doc, |i| i == si, inner * 2 / 5)) };

        // Parse section items into subsection units (Heading + non-split Grids) and other items.
        let mut entries: Vec<SecEntry> = Vec::new();
        let mut ii = 0;
        while ii < s.items.len() {
            if matches!(s.items[ii], Item::Heading { .. }) {
                let mut end = ii + 1;
                let mut has_grid = false;
                while end < s.items.len() {
                    match &s.items[end] {
                        Item::Grid(g) if !g.split => {
                            has_grid = true;
                            end += 1;
                        }
                        Item::Note(_) => end += 1,
                        _ => break,
                    }
                }
                if has_grid {
                    let mut full_width = false;
                    let mut nat_w = 0;
                    for it in &s.items[ii..end] {
                        match it {
                            Item::Heading { tag, text } => {
                                nat_w = nat_w.max(heading_width(dc, ctx, 2, tag.as_deref(), text));
                            }
                            Item::Grid(g) => {
                                if grid_wants_full_width(g) {
                                    full_width = true;
                                } else {
                                    nat_w = nat_w.max(grid_natural_width(dc, fonts, g, m.cell, ctx.dpi));
                                }
                            }
                            Item::Note(t) => {
                                nat_w = nat_w.max(with_font(dc, fonts.ui, || text_width(dc, t)));
                            }
                            Item::Field(_) => {}
                        }
                    }
                    let full_width = full_width || nat_w > inner;
                    let tile_w = nat_w.max(scale(100, ctx.dpi)).min(inner);
                    entries.push(SecEntry::Unit { start: ii, end, full_width, tile_w });
                    ii = end;
                    continue;
                }
            }
            entries.push(SecEntry::Other(ii));
            ii += 1;
        }

        match ctx.tables_layout {
            TablesLayout::Default | TablesLayout::Compact => {
                let use_skyline = ctx.tables_layout == TablesLayout::Compact;
                let mut narrow: Vec<(usize, usize, i32)> = Vec::new();
                for e in entries {
                    match e {
                        SecEntry::Unit { start, end, full_width: false, tile_w } => {
                            narrow.push((start, end, tile_w));
                        }
                        SecEntry::Unit { start, end, full_width: true, .. } => {
                            if !narrow.is_empty() {
                                y = place_narrow_group(dc, ctx, &m, &s.items, si, &narrow, y, inner, tile_gap, use_skyline, false, line_h, fold_h, &mut blocks);
                                narrow.clear();
                            }
                            y = layout_unit(dc, ctx, &m, &s.items, si, start, end, m.pad, y, inner, false, line_h, fold_h, &mut blocks);
                        }
                        SecEntry::Other(idx) => {
                            if !narrow.is_empty() {
                                y = place_narrow_group(dc, ctx, &m, &s.items, si, &narrow, y, inner, tile_gap, use_skyline, false, line_h, fold_h, &mut blocks);
                                narrow.clear();
                            }
                            y = layout_other(dc, ctx, &m, &s.items, si, idx, width, inner, lw, y, line_h, fold_h, &mut blocks);
                        }
                    }
                }
                if !narrow.is_empty() {
                    y = place_narrow_group(dc, ctx, &m, &s.items, si, &narrow, y, inner, tile_gap, use_skyline, false, line_h, fold_h, &mut blocks);
                }
            }
            TablesLayout::Dense | TablesLayout::Height => {
                // Keep non-unit items (such as Tables) and full-width subsections first,
                // then pack all narrow subsections together without interruption.
                let mut all_narrow: Vec<(usize, usize, i32)> = Vec::new();
                for e in entries {
                    match e {
                        SecEntry::Unit { start, end, full_width: false, tile_w } => {
                            all_narrow.push((start, end, tile_w));
                        }
                        SecEntry::Unit { start, end, full_width: true, .. } => {
                            y = layout_unit(dc, ctx, &m, &s.items, si, start, end, m.pad, y, inner, false, line_h, fold_h, &mut blocks);
                        }
                        SecEntry::Other(idx) => {
                            y = layout_other(dc, ctx, &m, &s.items, si, idx, width, inner, lw, y, line_h, fold_h, &mut blocks);
                        }
                    }
                }
                if !all_narrow.is_empty() {
                    let use_skyline = ctx.tables_layout == TablesLayout::Dense;
                    let sort_by_height = ctx.tables_layout == TablesLayout::Height;
                    y = place_narrow_group(dc, ctx, &m, &s.items, si, &all_narrow, y, inner, tile_gap, use_skyline, sort_by_height, line_h, fold_h, &mut blocks);
                }
            }
        }
    }
    Layout { width, height: y + m.top, header_h, blocks }
}

/// A long grid of short rows in parts side by side, as many as fit (1–4).
/// Rows go down the first part, then the next (column order). Returns the y
/// below the grid.
#[allow(clippy::too_many_arguments)]
fn split_grid(dc: HDC, ctx: &Ctx, g: &Grid, si: usize, ii: usize, inner: i32, y0: i32, blocks: &mut Vec<Block>) -> i32 {
    let m = metrics(ctx.dpi);
    let fonts = ctx.fonts;
    // Natural column widths (no stretching of the last column).
    let mut natural: Vec<i32> = (0..g.columns.len())
        .map(|c| {
            let head = with_font(dc, fonts.bold, || text_width(dc, &g.columns[c]));
            let body = with_font(dc, fonts.ui, || g.rows.iter().filter_map(|r| r.get(c)).map(|s| text_width(dc, s)).max().unwrap_or(0));
            head.max(body) + 2 * m.cell + scale(8, ctx.dpi)
        })
        .collect();
    let mut part_w: i32 = natural.iter().sum();
    if part_w > inner && !natural.is_empty() {
        // Narrow window: shrink the Name column first, then all columns proportionally.
        if natural.len() >= 2 {
            let excess = part_w - inner;
            let min_name = scale(80, ctx.dpi);
            let shrink = excess.min((natural[1] - min_name).max(0));
            natural[1] -= shrink;
            part_w -= shrink;
        }
        if part_w > inner && part_w > 0 {
            for v in &mut natural {
                *v = ((*v as i64 * inner as i64) / part_w as i64).max((m.cell * 2) as i64) as i32;
            }
            part_w = natural.iter().sum();
        }
    }
    let gap = scale(24, ctx.dpi);
    let fit = ((inner + gap) / (part_w + gap).max(1)).clamp(1, 4) as usize;
    let parts = fit.min(g.rows.len().max(1));
    let per = g.rows.len().div_ceil(parts).max(1);
    let head_h = with_font(dc, fonts.bold, || gdi::line_height(dc)) + m.cell / 2 + m.cell;
    let mut max_y = y0 + head_h;
    // compact, dense, height: the parts share the free space on the right
    // (their last column widens).
    let extra = if ctx.tables_layout != TablesLayout::Default {
        (inner - parts as i32 * part_w - (parts as i32 - 1) * gap).max(0) / parts as i32
    } else {
        0
    };
    let part_w = part_w + extra;
    if let Some(last) = natural.last_mut() {
        *last += extra;
    }
    for p in 0..parts {
        let left = m.pad + p as i32 * (part_w + gap);
        let mut x = left;
        let cols: Rc<Vec<(i32, i32)>> = Rc::new(
            natural
                .iter()
                .map(|&w| {
                    let c = (x, w);
                    x += w;
                    c
                })
                .collect(),
        );
        let (x0, x1) = (left, left + part_w);
        let mut b = blk(y0, head_h, si, ii, 0, Kind::GridHead { cols: cols.clone(), btn_x: None });
        (b.x0, b.x1) = (x0, x1);
        blocks.push(b);
        let mut py = y0 + head_h;
        for r in p * per..((p + 1) * per).min(g.rows.len()) {
            let rh = with_font(dc, fonts.ui, || row_height(dc, &g.rows[r], &cols, m.cell));
            let kind = Kind::GridRow { cols: cols.clone(), btn_x: None, fold: None, group: None, button: false, last: false };
            let mut b = blk(py, rh, si, ii, r, kind);
            (b.x0, b.x1) = (x0, x1);
            blocks.push(b);
            py += rh;
        }
        max_y = max_y.max(py);
    }
    max_y
}

/// Column (x, width) inside the grid. Columns fit their longest cell; the
/// last one takes the rest and wraps. Too wide fixed columns are shrunk.
fn grid_columns(dc: HDC, fonts: &Fonts, g: &Grid, inner: i32, cell: i32, dpi: i32) -> Vec<(i32, i32)> {
    let n = g.columns.len();
    if n == 0 {
        return Vec::new();
    }
    let mut w: Vec<i32> = (0..n)
        .map(|c| {
            let head = with_font(dc, fonts.bold, || text_width(dc, &g.columns[c]));
            let body = g
                .rows
                .iter()
                .filter_map(|r| r.get(c))
                .map(|s| s.lines().map(|l| text_width(dc, l)).max().unwrap_or(0))
                .max()
                .unwrap_or(0);
            head.max(body) + 2 * cell
        })
        .collect();
    let min_last = scale(120, dpi);
    let fixed: i32 = w[..n - 1].iter().sum();
    let room = (inner - min_last).max(inner / 2);
    if fixed > room && fixed > 0 {
        for v in &mut w[..n - 1] {
            *v = (*v as i64 * room as i64 / fixed as i64) as i32;
        }
    }
    let fixed: i32 = w[..n - 1].iter().sum();
    // The last column ends at the right edge only when it needs the room.
    w[n - 1] = w[n - 1].min(inner - fixed).max(min_last.min(inner - fixed).max(cell * 4));
    if (n == 1 || g.rows.iter().any(|r| r.last().is_some_and(|c| c.chars().count() > 40))) && fixed + w[n - 1] < inner {
        w[n - 1] = inner - fixed;
    }
    let mut x = 0;
    w.into_iter()
        .map(|v| {
            let r = (x, v);
            x += v;
            r
        })
        .collect()
}

/// Height of the tallest wrapped cell.
fn cells_height(dc: HDC, cells: &[String], cols: &[(i32, i32)], cell: i32) -> i32 {
    cols.iter()
        .zip(cells)
        .map(|(&(_, w), s)| text_height(dc, s, (w - 2 * cell).max(1)))
        .max()
        .unwrap_or_else(|| gdi::line_height(dc))
}

fn row_height(dc: HDC, cells: &[String], cols: &[(i32, i32)], cell: i32) -> i32 {
    // Text starts cell/2 below the row top; one cell of space below it.
    cells_height(dc, cells, cols, cell) + cell / 2 + cell
}

// ---------------------------------------------------------------------------
// Drawing

/// Fade the text in `r` into `color`: transparent at the top, opaque at the
/// bottom (AlphaBlend of a one-pixel-wide gradient).
fn fade(dc: HDC, r: &RECT, color: u32) {
    let h = r.bottom - r.top;
    if h <= 1 || r.right <= r.left {
        return;
    }
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = 1;
        bi.bmiHeader.biHeight = -h; // top-down
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            return;
        }
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, h as usize);
        let (cr, cg, cb) = (color & 0xFF, (color >> 8) & 0xFF, (color >> 16) & 0xFF);
        for (y, p) in px.iter_mut().enumerate() {
            let a = (y as u32 * 255) / (h as u32 - 1);
            // Premultiplied BGRA.
            *p = a << 24 | (cr * a / 255) << 16 | (cg * a / 255) << 8 | (cb * a / 255);
        }
        let mem = CreateCompatibleDC(dc);
        let old = SelectObject(mem, bmp);
        let bf = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        AlphaBlend(dc, r.left, r.top, r.right - r.left, h, mem, 0, 0, 1, h, bf);
        SelectObject(mem, old);
        DeleteDC(mem);
        DeleteObject(bmp);
    }
}

/// Vertical dashed line (3 px on, 3 px off), phase tied to document y.
fn dashed_v(dc: HDC, x: i32, y0: i32, y1: i32, dy: i32, color: u32) {
    for y in y0..y1 {
        if (y - dy).rem_euclid(6) < 3 {
            unsafe { SetPixelV(dc, x, y, color) };
        }
    }
}

/// A Lucide icon centred in `r`, mixed over `back`.
pub fn icon(dc: HDC, shape: icons::Icon, r: &RECT, size: i32, color: u32, back: u32) {
    let x0 = r.left + (r.right - r.left - size) / 2;
    let y0 = r.top + (r.bottom - r.top - size) / 2;
    for (x, y, c) in icons::raster(shape, x0, y0, size) {
        unsafe { SetPixelV(dc, x, y, icons::mix(back, color, c as u32)) };
    }
}

/// Fold button of a block, in page coordinates (y includes the scroll).
pub fn button_rect(b: &Block, lay: &Layout, dpi: i32, line_h: i32) -> Option<RECT> {
    let m = metrics(dpi);
    match &b.kind {
        Kind::Field { fold: Some(_), .. } => {
            let right = lay.width - m.pad_r;
            let top = b.y + m.box_pad;
            let bottom = (top + line_h + m.box_pad / 2).min(b.y + b.h - 1);
            Some(rect(right - m.btn - 1, b.y + 1, right - 1, bottom))
        }
        Kind::GridRow { btn_x: Some(x), button: true, .. } => {
            let top = b.y + m.cell / 2;
            Some(rect(*x, top - m.cell / 2, *x + m.btn, top + line_h + m.cell / 2))
        }
        // A folded group: the chevron in the middle between the two lines.
        Kind::GroupFolded { btn_x: Some(x), .. } => Some(rect(*x, b.y, *x + m.btn, b.y + b.h - 1)),
        _ => None,
    }
}

fn paint_button(dc: HDC, r: &RECT, open: bool, hover: bool, pal: &Palette, back: u32, dpi: i32) {
    let back = if hover { pal.hover } else { back };
    if hover {
        fill(dc, r, back);
    }
    let m = metrics(dpi);
    icon(dc, if open { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN }, r, m.icon, pal.dim, back);
}

/// What is under the mouse, for drawing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HoverAt {
    None,
    /// A link field or a grid row.
    Block(usize),
    /// The fold button of a block.
    Button(usize),
}

/// Draw the blocks that intersect the view. `top` = scroll offset; `found` =
/// block of the last search hit; `flash` = fading anchor highlight `(block, alpha 0..=255)`.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    dc: HDC,
    doc: &InfoDoc,
    lay: &Layout,
    ctx: &Ctx,
    pal: &Palette,
    view: &RECT,
    top: i32,
    hover: HoverAt,
    found: Option<usize>,
    flash: Option<(usize, u8)>,
) {
    let m = metrics(ctx.dpi);
    let fonts = ctx.fonts;
    let dy = view.top - top;
    let width = lay.width;
    let line_h = with_font(dc, fonts.ui, || gdi::line_height(dc));
    unsafe { SetBkMode(dc, TRANSPARENT as _) };
    for (bi, b) in lay.blocks.iter().enumerate() {
        let y = b.y + dy;
        // The title: in the fixed header, below.
        if y + b.h < view.top || y > view.bottom || (matches!(b.kind, Kind::Title) && lay.header_h > 0) {
            continue;
        }
        if found == Some(bi) {
            let (fx0, fx1) = if b.x1 < i32::MAX { (b.x0 - scale(4, ctx.dpi), b.x1 + scale(4, ctx.dpi)) } else { (m.pad / 2, width - m.pad / 2) };
            fill(dc, &rect(fx0, y - 1, fx1, y + b.h + 1), pal.found);
        }
        if let Some((fi, alpha)) = flash {
            if fi == bi && alpha > 0 {
                let left = if b.x1 < i32::MAX { b.x0 } else { m.pad };
                let right = if b.x1 < i32::MAX { b.x1 } else { width - m.pad_r };
                let pad_x = scale(4, ctx.dpi);
                let pad_y = scale(2, ctx.dpi);
                let col = icons::mix(pal.back, pal.found, alpha as u32);
                fill(dc, &rect((left - pad_x).max(0), y - pad_y, (right + pad_x).min(width), y + b.h + pad_y), col);
            }
        }
        let btn = button_rect(b, lay, ctx.dpi, line_h).map(|r| rect(r.left, r.top + dy, r.right, r.bottom + dy));
        let btn_hover = hover == HoverAt::Button(bi);
        match &b.kind {
            Kind::Title => paint_heading(dc, ctx, pal, 0, None, &doc.title, &rect(m.pad, y, width - m.pad_r, y + b.h)),
            Kind::Section => {
                let s = &doc.sections[b.sec];
                paint_heading(dc, ctx, pal, 1, None, &s.title, &rect(m.pad, y, width - m.pad_r, y + b.h - scale(4, ctx.dpi)));
                fill(dc, &rect(m.pad, y + b.h - 1, width - m.pad_r, y + b.h), pal.line);
            }
            Kind::Field { value_x, boxed, url, fold, sign } => {
                let Item::Field(f) = &doc.sections[b.sec].items[b.item] else { continue };
                with_font(dc, fonts.ui, || {
                    unsafe { SetTextColor(dc, pal.dim) };
                    draw_text(dc, &f.label, &rect(m.pad, y, value_x - m.label_gap, y + b.h), gdi::WRAP);
                });
                let vr = rect(*value_x, y, width - m.pad_r, y + b.h);
                if *boxed {
                    fill(dc, &vr, pal.boxed);
                    frame(dc, &vr, pal.line);
                    let right = if fold.is_some() { vr.right - m.box_pad - m.btn } else { vr.right - m.box_pad };
                    let tr = rect(vr.left + m.box_pad, vr.top + m.box_pad, right, vr.bottom - m.box_pad);
                    with_font(dc, fonts.ui, || {
                        unsafe { SetTextColor(dc, pal.text) };
                        draw_text(dc, &f.value, &tr, gdi::WRAP);
                    });
                    if let Some(fd) = fold {
                        if !fd.open {
                            fade(dc, &rect(tr.left, tr.top, tr.right, vr.bottom - 1), pal.boxed);
                        }
                        if let Some(r) = &btn {
                            paint_button(dc, r, fd.open, btn_hover, pal, pal.boxed, ctx.dpi);
                        }
                    }
                } else if *sign != Sign::None {
                    // Checks: a warning sign or a tick, then the text.
                    let line_h = with_font(dc, fonts.ui, || gdi::line_height(dc));
                    let (shape, color) = if *sign == Sign::Warn { (icons::TRIANGLE_ALERT, pal.warn) } else { (icons::CIRCLE_CHECK, pal.ok) };
                    let size = scale(16, ctx.dpi);
                    icon(dc, shape, &rect(vr.left, vr.top, vr.left + size, vr.top + line_h), size, color, pal.back);
                    with_font(dc, fonts.ui, || {
                        unsafe { SetTextColor(dc, pal.text) };
                        draw_text(dc, &f.value, &rect(vr.left + sign_w(ctx.dpi), vr.top, vr.right, vr.bottom), gdi::WRAP);
                    });
                } else {
                    let font = if *url && hover == HoverAt::Block(bi) { fonts.link } else { fonts.ui };
                    with_font(dc, font, || {
                        unsafe { SetTextColor(dc, if *url { pal.accent } else { pal.text }) };
                        draw_text(dc, &f.value, &vr, gdi::WRAP);
                    });
                }
            }
            Kind::Tiles { value_x, per, blocks } => {
                let Item::Field(f) = &doc.sections[b.sec].items[b.item] else { continue };
                let (rows, warns) = tile_lines(&f.value);
                let right = width - m.pad_r;
                with_font(dc, fonts.ui, || {
                    unsafe { SetTextColor(dc, pal.dim) };
                    draw_text(dc, &f.label, &rect(m.pad, y, value_x - m.label_gap, y + b.h), gdi::WRAP);
                    for (i, r) in rows.iter().enumerate() {
                        let (x, cols) = blocks.get(i / per).copied().unwrap_or((*value_x, (0, 0)));
                        let ry = y + (i % per) as i32 * line_h;
                        let at = |l: i32, r: i32| rect(l, ry, r, ry + line_h);
                        unsafe { SetTextColor(dc, pal.dim) };
                        draw_text(dc, r.first().unwrap_or(&""), &at(x, x + cols.0), gdi::LINE);
                        unsafe { SetTextColor(dc, pal.text) };
                        let digits = DT_RIGHT | DT_SINGLELINE | DT_NOPREFIX | DT_VCENTER;
                        draw_text(dc, r.get(1).unwrap_or(&""), &at(x, x + cols.0), digits);
                        draw_text(dc, r.get(2).unwrap_or(&""), &at(x + cols.1, right), gdi::LINE);
                    }
                    unsafe { SetTextColor(dc, pal.warn) };
                    let mut wy = y + (*per).min(rows.len()) as i32 * line_h;
                    for w in warns {
                        let h = text_height(dc, w, right - value_x);
                        draw_text(dc, w, &rect(*value_x, wy, right, wy + h), gdi::WRAP);
                        wy += h;
                    }
                });
            }
            Kind::Heading => {
                let Item::Heading { tag, text } = &doc.sections[b.sec].items[b.item] else { continue };
                let left = if b.x1 < i32::MAX { b.x0 } else { m.pad };
                let right = if b.x1 < i32::MAX { b.x1 } else { width - m.pad_r };
                paint_heading(dc, ctx, pal, 2, tag.as_deref(), text, &rect(left, y, right, y + b.h));
            }
            Kind::Note => {
                let Item::Note(t) = &doc.sections[b.sec].items[b.item] else { continue };
                let left = if b.x1 < i32::MAX { b.x0 } else { m.pad };
                let right = if b.x1 < i32::MAX { b.x1 } else { width - m.pad_r };
                with_font(dc, fonts.ui, || {
                    unsafe { SetTextColor(dc, pal.dim) };
                    draw_text(dc, t, &rect(left, y, right, y + b.h), gdi::WRAP);
                });
            }
            Kind::GridHead { cols, btn_x } => {
                let Item::Grid(g) = &doc.sections[b.sec].items[b.item] else { continue };
                let right = btn_x.map(|x| x + m.btn).unwrap_or_else(|| cols.last().map(|&(x, w)| x + w).unwrap_or(width - m.pad_r));
                let left = cols.first().map(|c| c.0).unwrap_or(m.pad);
                fill(dc, &rect(left, y, right, y + b.h), pal.head);
                fill(dc, &rect(left, y + b.h - 1, right, y + b.h), pal.line);
                with_font(dc, fonts.bold, || {
                    unsafe { SetTextColor(dc, pal.dim) };
                    for (&(x, w), s) in cols.iter().zip(&g.columns) {
                        draw_text(dc, s, &rect(x + m.cell, y + m.cell / 2, x + w - m.cell, y + b.h), gdi::WRAP);
                    }
                });
            }
            Kind::GridRow { cols, btn_x, fold, group, last, .. } => {
                let Item::Grid(g) = &doc.sections[b.sec].items[b.item] else { continue };
                let left = cols.first().map(|c| c.0).unwrap_or(m.pad);
                let text_right = cols.last().map(|&(x, w)| x + w).unwrap_or(width - m.pad_r);
                let right = btn_x.map(|x| x + m.btn).unwrap_or(text_right);
                let row_back = if hover == HoverAt::Block(bi) { pal.hover } else { pal.back };
                if row_back != pal.back {
                    fill(dc, &rect(left, y, text_right, y + b.h), row_back);
                }
                // Rows of an unfolded group: the line stops before the button
                // column, except under the last row; a grey dashed line runs
                // along the left edge of the button column.
                let line_right = if group.is_some() && !*last { btn_x.unwrap_or(right) } else { right };
                fill(dc, &rect(left, y + b.h - 1, line_right, y + b.h), pal.line);
                if group.is_some() {
                    if let Some(bx) = btn_x {
                        let y1 = if *last { y + b.h - 1 } else { y + b.h };
                        dashed_v(dc, *bx, y, y1, dy, pal.line);
                    }
                }
                with_font(dc, fonts.ui, || {
                    unsafe { SetTextColor(dc, pal.text) };
                    for (&(x, w), s) in cols.iter().zip(&g.rows[b.row]) {
                        draw_text(dc, s, &rect(x + m.cell, y + m.cell / 2, x + w - m.cell, y + b.h - m.cell), gdi::WRAP);
                    }
                });
                let open = match (fold, group) {
                    (Some(fd), _) => {
                        if !fd.open {
                            fade(dc, &rect(left, y + m.cell / 2, text_right, y + b.h - 1), row_back);
                        }
                        fd.open
                    }
                    (None, Some(_)) => true,
                    _ => false,
                };
                if let Some(r) = &btn {
                    paint_button(dc, r, open, btn_hover, pal, pal.back, ctx.dpi);
                }
            }
            Kind::GroupFolded { cols, btn_x, .. } => {
                let left = cols.first().map(|c| c.0).unwrap_or(m.pad);
                let text_right = cols.last().map(|&(x, w)| x + w).unwrap_or(width - m.pad_r);
                let line_right = btn_x.map(|x| x + m.btn).unwrap_or(text_right);
                // Folded rows in the colour of the blocks: they do not get lost
                // among the others (unfolded, they are as the others).
                fill(dc, &rect(left, y, line_right, y + b.h - 1), pal.boxed);
                fill(dc, &rect(left, y + b.h - 1, line_right, y + b.h), pal.line);
                with_font(dc, fonts.ui, || {
                    unsafe { SetTextColor(dc, pal.dim) };
                    draw_text(dc, "\u{2026}", &rect(left + m.cell, y + m.cell / 2, line_right, y + b.h), gdi::WRAP);
                });
                if let Some(r) = &btn {
                    paint_button(dc, r, false, btn_hover, pal, pal.boxed, ctx.dpi);
                }
            }
        }
    }
    // The fixed header over the content: H1 and a line under it.
    if lay.header_h > 0 {
        let hd = rect(0, view.top - 1 - lay.header_h, view.right, view.top - 1);
        fill(dc, &hd, pal.back);
        fill(dc, &rect(0, view.top - 1, view.right, view.top), pal.line);
        if let Some((bi, b)) = lay.blocks.iter().enumerate().find(|(_, b)| matches!(b.kind, Kind::Title)) {
            let y = view.top + b.y;
            if found == Some(bi) {
                fill(dc, &rect(m.pad / 2, y - 1, width - m.pad / 2, y + b.h + 1), pal.found);
            }
            paint_heading(dc, ctx, pal, 0, None, &doc.title, &rect(m.pad, y, width - m.pad_r, y + b.h));
        }
    }
}

// ---------------------------------------------------------------------------
// Hit testing, copying, search

/// Block under a point of the page (page coordinates: y includes the scroll).
pub fn hit(lay: &Layout, x: i32, y: i32) -> Option<usize> {
    lay.blocks.iter().position(|b| y >= b.y && y < b.y + b.h && x >= b.x0 && x < b.x1)
}

/// The fold key of a block's button.
pub fn fold_key(b: &Block) -> Option<FoldKey> {
    match &b.kind {
        Kind::Field { fold: Some(f), .. } => Some(f.key),
        Kind::GridRow { button: true, fold: Some(f), .. } => Some(f.key),
        Kind::GridRow { button: true, group: Some(k), .. } => Some(*k),
        Kind::GroupFolded { key, .. } => Some(*key),
        _ => None,
    }
}

/// Is the point over the value of a link field?
pub fn over_link(lay: &Layout, doc: &InfoDoc, bi: usize, x: i32, dc: HDC, fonts: &Fonts) -> bool {
    let b = &lay.blocks[bi];
    let Kind::Field { value_x, url: true, .. } = b.kind else { return false };
    let Item::Field(f) = &doc.sections[b.sec].items[b.item] else { return false };
    let w = with_font(dc, fonts.ui, || text_width(dc, &f.value));
    x >= value_x && x < value_x + w
}

/// For a row in the `Tables` directory grid, the block index of the matching
/// H3 subsection heading (if that table has a subsection in Tech Specs).
pub fn table_target(lay: &Layout, doc: &InfoDoc, bi: usize) -> Option<usize> {
    let b = lay.blocks.get(bi)?;
    if !matches!(b.kind, Kind::GridRow { .. }) {
        return None;
    }
    let Item::Grid(g) = doc.sections.get(b.sec)?.items.get(b.item)? else {
        return None;
    };
    if !g.split {
        return None;
    }
    let tag = g.rows.get(b.row)?.first()?.trim_end();
    if tag.is_empty() {
        return None;
    }
    lay.blocks.iter().position(|h| {
        h.sec == b.sec
            && matches!(h.kind, Kind::Heading)
            && matches!(
                doc.sections[h.sec].items.get(h.item),
                Some(Item::Heading { tag: Some(t), .. }) if t == tag
            )
    })
}

/// What the context menu copies for a block.
pub struct Copies {
    pub value: Option<String>,
    pub row: Option<String>,
    pub subsection: Option<String>,
    pub section: String,
    pub url: Option<String>,
}

pub fn copies(lay: &Layout, doc: &InfoDoc, bi: usize, x: i32) -> Copies {
    let b = &lay.blocks[bi];
    let s = &doc.sections[b.sec];
    let mut section = format!("{}\n", s.title);
    for it in &s.items {
        section.push_str(&crate::font::model::item_text(it));
    }
    let in_sub = !matches!(b.kind, Kind::Title | Kind::Section)
        && s.items[..=b.item.min(s.items.len().saturating_sub(1))].iter().any(|i| matches!(i, Item::Heading { .. }));
    let subsection = in_sub.then(|| s.subsection_text(b.item));
    let mut c = Copies { value: None, row: None, subsection, section, url: None };
    match &b.kind {
        Kind::Title => c.value = Some(doc.title.clone()),
        Kind::Field { url, .. } => {
            if let Item::Field(f) = &s.items[b.item] {
                c.value = Some(f.value.clone());
                c.row = Some(field_text(f).trim_end().to_string());
                if *url {
                    c.url = Some(f.value.clone());
                }
            }
        }
        Kind::Tiles { .. } => {
            if let Item::Field(f) = &s.items[b.item] {
                c.value = Some(f.value.clone());
                c.row = Some(field_text(f).trim_end().to_string());
            }
        }
        Kind::GridRow { cols, .. } => {
            if let Item::Grid(g) = &s.items[b.item] {
                let r = &g.rows[b.row];
                let col = cols.iter().position(|&(cx, w)| x >= cx && x < cx + w).unwrap_or(cols.len().saturating_sub(1));
                c.value = r.get(col).cloned();
                c.row = Some(r.join("\t"));
            }
        }
        Kind::GroupFolded { end, .. } => {
            if let Item::Grid(g) = &s.items[b.item] {
                let rows: Vec<String> = g.rows[b.row..*end].iter().map(|r| r.join("\t")).collect();
                c.row = Some(rows.join("\n"));
            }
        }
        Kind::Heading => {
            if let Item::Heading { tag, text } = &s.items[b.item] {
                c.value = Some(heading_text(tag, text));
            }
        }
        Kind::Note => {
            if let Item::Note(n) = &s.items[b.item] {
                c.value = Some(n.clone());
            }
        }
        Kind::Section | Kind::GridHead { .. } => {}
    }
    c
}

/// Text of a block for the search.
pub fn block_text(doc: &InfoDoc, b: &Block) -> String {
    let s = &doc.sections[b.sec];
    match &b.kind {
        Kind::Title => doc.title.clone(),
        Kind::Section => s.title.clone(),
        Kind::Field { .. } | Kind::Tiles { .. } => match &s.items[b.item] {
            Item::Field(f) => format!("{} {}", f.label, f.value),
            _ => String::new(),
        },
        Kind::Heading => match &s.items[b.item] {
            Item::Heading { tag, text } => heading_text(tag, text),
            _ => String::new(),
        },
        Kind::Note => match &s.items[b.item] {
            Item::Note(t) => t.clone(),
            _ => String::new(),
        },
        Kind::GridHead { .. } => match &s.items[b.item] {
            Item::Grid(g) => g.columns.join(" "),
            _ => String::new(),
        },
        Kind::GridRow { .. } => match &s.items[b.item] {
            Item::Grid(g) => g.rows[b.row].join(" "),
            _ => String::new(),
        },
        Kind::GroupFolded { end, .. } => match &s.items[b.item] {
            Item::Grid(g) => g.rows[b.row..*end].iter().map(|r| r.join(" ")).collect::<Vec<_>>().join(" "),
            _ => String::new(),
        },
    }
}
