//! The Info tab: layout of an InfoDoc into blocks, drawing, hit testing.
//! The layout is computed for a width; drawing takes the scroll offset.

use std::rc::Rc;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::font::model::{FieldKind, InfoDoc, Item, field_text, grid_text};
use crate::gdi::{self, Palette, draw_text, fill, frame, rect, scale, text_height, text_width};

pub struct Fonts {
    pub ui: HFONT,
    pub bold: HFONT,
    pub link: HFONT,
    pub section: HFONT,
    pub title: HFONT,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Title,
    Section,
    /// `value_x`: left edge of the value column; `boxed`: multi-line box.
    Field { value_x: i32, boxed: bool, url: bool },
    Heading,
    GridHead { cols: Rc<Vec<(i32, i32)>> },
    GridRow { cols: Rc<Vec<(i32, i32)>> },
    Note,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub y: i32,
    pub h: i32,
    pub sec: usize,
    pub item: usize,
    pub row: usize,
    pub kind: Kind,
}

#[derive(Default)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    pub blocks: Vec<Block>,
}

struct Metrics {
    pad: i32,
    sec_gap: i32,
    row_gap: i32,
    label_gap: i32,
    cell: i32,
    box_pad: i32,
}

fn metrics(dpi: i32) -> Metrics {
    Metrics {
        pad: scale(16, dpi),
        sec_gap: scale(18, dpi),
        row_gap: scale(4, dpi),
        label_gap: scale(16, dpi),
        cell: scale(6, dpi),
        box_pad: scale(6, dpi),
    }
}

fn with_font<T>(dc: HDC, f: HFONT, op: impl FnOnce() -> T) -> T {
    let old = unsafe { SelectObject(dc, f) };
    let r = op();
    unsafe { SelectObject(dc, old) };
    r
}

/// Width of the label column of a section: the longest label, at most 40 %
/// of the page. The first four sections share one width (they read as one list).
fn label_width(dc: HDC, doc: &InfoDoc, secs: std::ops::Range<usize>, max: i32) -> i32 {
    let mut w = 0;
    for s in &doc.sections[secs] {
        for it in &s.items {
            if let Item::Field(f) = it {
                w = w.max(text_width(dc, &f.label));
            }
        }
    }
    w.min(max)
}

pub fn build(dc: HDC, doc: &InfoDoc, fonts: &Fonts, width: i32, dpi: i32) -> Layout {
    let m = metrics(dpi);
    let inner = (width - 2 * m.pad).max(scale(120, dpi));
    let mut blocks = Vec::new();
    let mut y = m.pad;

    if !doc.title.is_empty() {
        let h = with_font(dc, fonts.title, || text_height(dc, &doc.title, inner));
        blocks.push(Block { y, h, sec: 0, item: 0, row: 0, kind: Kind::Title });
        y += h + m.row_gap;
    }

    let common = with_font(dc, fonts.ui, || label_width(dc, doc, 0..doc.sections.len().min(4), inner * 2 / 5));
    for (si, s) in doc.sections.iter().enumerate() {
        y += m.sec_gap;
        let h = with_font(dc, fonts.section, || gdi::line_height(dc)) + scale(6, dpi);
        blocks.push(Block { y, h, sec: si, item: 0, row: 0, kind: Kind::Section });
        y += h + m.row_gap * 2;
        let lw = if si < 4 { common } else { with_font(dc, fonts.ui, || label_width(dc, doc, si..si + 1, inner * 2 / 5)) };
        for (ii, it) in s.items.iter().enumerate() {
            match it {
                Item::Field(f) => {
                    let value_x = m.pad + lw + m.label_gap;
                    let vw = (width - m.pad - value_x).max(scale(60, dpi));
                    let boxed = f.kind == FieldKind::Multi;
                    let url = f.kind == FieldKind::Url;
                    let (lh, vh) = with_font(dc, fonts.ui, || {
                        let lh = text_height(dc, &f.label, lw.max(1));
                        let vh = if boxed {
                            text_height(dc, &f.value, vw - 2 * m.box_pad) + 2 * m.box_pad
                        } else {
                            text_height(dc, &f.value, vw)
                        };
                        (lh, vh)
                    });
                    let h = lh.max(vh);
                    blocks.push(Block { y, h, sec: si, item: ii, row: 0, kind: Kind::Field { value_x, boxed, url } });
                    y += h + m.row_gap;
                }
                Item::Heading(t) => {
                    y += m.sec_gap / 2;
                    let h = with_font(dc, fonts.bold, || text_height(dc, t, inner));
                    blocks.push(Block { y, h, sec: si, item: ii, row: 0, kind: Kind::Heading });
                    y += h + m.row_gap;
                }
                Item::Note(t) => {
                    let h = with_font(dc, fonts.ui, || text_height(dc, t, inner));
                    blocks.push(Block { y, h, sec: si, item: ii, row: 0, kind: Kind::Note });
                    y += h + m.row_gap;
                }
                Item::Grid(g) => {
                    let cols = with_font(dc, fonts.ui, || grid_columns(dc, fonts, g, inner, m.cell, dpi));
                    let x0 = m.pad;
                    let cols: Rc<Vec<(i32, i32)>> = Rc::new(cols.into_iter().map(|(x, w)| (x0 + x, w)).collect());
                    let hh = with_font(dc, fonts.bold, || row_height(dc, &g.columns, &cols, m.cell));
                    blocks.push(Block { y, h: hh, sec: si, item: ii, row: 0, kind: Kind::GridHead { cols: cols.clone() } });
                    y += hh;
                    for (ri, r) in g.rows.iter().enumerate() {
                        let h = with_font(dc, fonts.ui, || row_height(dc, r, &cols, m.cell));
                        blocks.push(Block { y, h, sec: si, item: ii, row: ri, kind: Kind::GridRow { cols: cols.clone() } });
                        y += h;
                    }
                    y += m.row_gap * 2;
                }
            }
        }
    }
    Layout { width, height: y + m.pad, blocks }
}

/// Column (x, width) inside the grid. Columns fit their longest cell; the
/// last one takes the rest and wraps. Too wide fixed columns are shrunk.
fn grid_columns(dc: HDC, fonts: &Fonts, g: &crate::font::model::Grid, inner: i32, cell: i32, dpi: i32) -> Vec<(i32, i32)> {
    let n = g.columns.len();
    let mut w: Vec<i32> = (0..n)
        .map(|c| {
            let head = with_font(dc, fonts.bold, || text_width(dc, &g.columns[c]));
            let body = g.rows.iter().filter_map(|r| r.get(c)).map(|s| text_width(dc, s)).max().unwrap_or(0);
            head.max(body) + 2 * cell
        })
        .collect();
    if n == 0 {
        return Vec::new();
    }
    let min_last = scale(120, dpi);
    let fixed: i32 = w[..n - 1].iter().sum();
    let room = (inner - min_last).max(inner / 2);
    if fixed > room && fixed > 0 {
        for v in &mut w[..n - 1] {
            *v = (*v as i64 * room as i64 / fixed as i64) as i32;
        }
    }
    let fixed: i32 = w[..n - 1].iter().sum();
    w[n - 1] = (inner - fixed).max(min_last.min(inner));
    let mut x = 0;
    w.into_iter()
        .map(|v| {
            let r = (x, v);
            x += v;
            r
        })
        .collect()
}

fn row_height(dc: HDC, cells: &[String], cols: &[(i32, i32)], cell: i32) -> i32 {
    cols.iter()
        .zip(cells)
        .map(|(&(_, w), s)| text_height(dc, s, (w - 2 * cell).max(1)))
        .max()
        .unwrap_or_else(|| gdi::line_height(dc))
        // Text starts cell/2 below the row top; one cell of space below it.
        + cell / 2
        + cell
}

/// Draw the blocks that intersect the view. `top` = scroll offset; `origin` =
/// y of the page in the window; `hover` = index of a hovered link block;
/// `found` = block of the last search hit.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    dc: HDC,
    doc: &InfoDoc,
    lay: &Layout,
    fonts: &Fonts,
    pal: &Palette,
    dpi: i32,
    view: &RECT,
    top: i32,
    hover: Option<usize>,
    found: Option<usize>,
) {
    let m = metrics(dpi);
    let dy = view.top - top;
    let width = lay.width;
    unsafe { SetBkMode(dc, TRANSPARENT as _) };
    for (bi, b) in lay.blocks.iter().enumerate() {
        let y = b.y + dy;
        if y + b.h < view.top || y > view.bottom {
            continue;
        }
        if found == Some(bi) {
            fill(dc, &rect(m.pad / 2, y - 1, width - m.pad / 2, y + b.h + 1), pal.found);
        }
        match &b.kind {
            Kind::Title => {
                with_font(dc, fonts.title, || {
                    unsafe { SetTextColor(dc, pal.text) };
                    draw_text(dc, &doc.title, &rect(m.pad, y, width - m.pad, y + b.h), gdi::WRAP);
                });
            }
            Kind::Section => {
                let s = &doc.sections[b.sec];
                with_font(dc, fonts.section, || {
                    unsafe { SetTextColor(dc, pal.accent) };
                    draw_text(dc, &s.title, &rect(m.pad, y, width - m.pad, y + b.h), gdi::LINE | DT_TOP);
                });
                fill(dc, &rect(m.pad, y + b.h - 1, width - m.pad, y + b.h), pal.line);
            }
            Kind::Field { value_x, boxed, url } => {
                let Item::Field(f) = &doc.sections[b.sec].items[b.item] else { continue };
                with_font(dc, fonts.ui, || {
                    unsafe { SetTextColor(dc, pal.dim) };
                    draw_text(dc, &f.label, &rect(m.pad, y, value_x - m.label_gap, y + b.h), gdi::WRAP);
                });
                let vr = rect(*value_x, y, width - m.pad, y + b.h);
                if *boxed {
                    fill(dc, &vr, pal.boxed);
                    frame(dc, &vr, pal.line);
                    with_font(dc, fonts.ui, || {
                        unsafe { SetTextColor(dc, pal.text) };
                        let r = rect(vr.left + m.box_pad, vr.top + m.box_pad, vr.right - m.box_pad, vr.bottom - m.box_pad);
                        draw_text(dc, &f.value, &r, gdi::WRAP);
                    });
                } else {
                    let font = if *url && hover == Some(bi) { fonts.link } else { fonts.ui };
                    with_font(dc, font, || {
                        unsafe { SetTextColor(dc, if *url { pal.link } else { pal.text }) };
                        draw_text(dc, &f.value, &vr, gdi::WRAP);
                    });
                }
            }
            Kind::Heading => {
                let Item::Heading(t) = &doc.sections[b.sec].items[b.item] else { continue };
                with_font(dc, fonts.bold, || {
                    unsafe { SetTextColor(dc, pal.text) };
                    draw_text(dc, t, &rect(m.pad, y, width - m.pad, y + b.h), gdi::WRAP);
                });
            }
            Kind::Note => {
                let Item::Note(t) = &doc.sections[b.sec].items[b.item] else { continue };
                with_font(dc, fonts.ui, || {
                    unsafe { SetTextColor(dc, pal.dim) };
                    draw_text(dc, t, &rect(m.pad, y, width - m.pad, y + b.h), gdi::WRAP);
                });
            }
            Kind::GridHead { cols } | Kind::GridRow { cols } => {
                let Item::Grid(g) = &doc.sections[b.sec].items[b.item] else { continue };
                let head = matches!(b.kind, Kind::GridHead { .. });
                let cells = if head { &g.columns } else { &g.rows[b.row] };
                let right = cols.last().map(|&(x, w)| x + w).unwrap_or(width - m.pad);
                if head {
                    fill(dc, &rect(m.pad, y, right, y + b.h), pal.head);
                } else if hover == Some(bi) {
                    fill(dc, &rect(m.pad, y, right, y + b.h), pal.hover);
                }
                fill(dc, &rect(m.pad, y + b.h - 1, right, y + b.h), pal.line);
                with_font(dc, if head { fonts.bold } else { fonts.ui }, || {
                    unsafe { SetTextColor(dc, if head { pal.dim } else { pal.text }) };
                    for (&(x, w), s) in cols.iter().zip(cells) {
                        let r = rect(x + m.cell, y + m.cell / 2, x + w - m.cell, y + b.h);
                        draw_text(dc, s, &r, gdi::WRAP);
                    }
                });
            }
        }
    }
}

/// Block under a point of the page (page coordinates: y includes the scroll).
pub fn hit(lay: &Layout, y: i32) -> Option<usize> {
    lay.blocks.iter().position(|b| y >= b.y && y < b.y + b.h)
}

/// Is the point over the value of a link field?
pub fn over_link(lay: &Layout, doc: &InfoDoc, bi: usize, x: i32, dc: HDC, fonts: &Fonts) -> bool {
    let b = &lay.blocks[bi];
    let Kind::Field { value_x, url: true, .. } = b.kind else { return false };
    let Item::Field(f) = &doc.sections[b.sec].items[b.item] else { return false };
    let w = with_font(dc, fonts.ui, || text_width(dc, &f.value));
    x >= value_x && x < value_x + w
}

/// What the context menu copies for a block.
pub struct Copies {
    pub value: Option<String>,
    pub row: Option<String>,
    pub section: String,
    pub url: Option<String>,
}

pub fn copies(lay: &Layout, doc: &InfoDoc, bi: usize, x: i32) -> Copies {
    let b = &lay.blocks[bi];
    let s = &doc.sections[b.sec];
    let mut section = format!("{}\n", s.title);
    for it in &s.items {
        match it {
            Item::Field(f) => section.push_str(&field_text(f)),
            Item::Heading(h) => section.push_str(&format!("\n{h}\n")),
            Item::Note(n) => section.push_str(&format!("{n}\n")),
            Item::Grid(g) => section.push_str(&grid_text(g)),
        }
    }
    let mut c = Copies { value: None, row: None, section, url: None };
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
        Kind::GridRow { cols } => {
            if let Item::Grid(g) = &s.items[b.item] {
                let r = &g.rows[b.row];
                let col = cols.iter().position(|&(cx, w)| x >= cx && x < cx + w).unwrap_or(cols.len().saturating_sub(1));
                c.value = r.get(col).cloned();
                c.row = Some(r.join("\t"));
            }
        }
        Kind::Heading => {
            if let Item::Heading(h) = &s.items[b.item] {
                c.value = Some(h.clone());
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

/// Text of a block for the search (lower case when `fold`).
pub fn block_text(doc: &InfoDoc, b: &Block) -> String {
    let s = &doc.sections[b.sec];
    match &b.kind {
        Kind::Title => doc.title.clone(),
        Kind::Section => s.title.clone(),
        Kind::Field { .. } => match &s.items[b.item] {
            Item::Field(f) => format!("{} {}", f.label, f.value),
            _ => String::new(),
        },
        Kind::Heading | Kind::Note => match &s.items[b.item] {
            Item::Heading(t) | Item::Note(t) => t.clone(),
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
    }
}
