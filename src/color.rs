//! Colour glyphs that FreeType does not draw itself:
//! - OpenType-SVG (the `SVG ` table): the SVG document of the glyph;
//! - COLR v1: the paint graph, written as an SVG document.
//!
//! Both are drawn by resvg (tiny-skia). FreeType still draws COLR v0, CBDT,
//! sbix and every outline.
//!
//! The COLR → SVG translation follows usvg 0.51 (`src/text/colr.rs`,
//! Copyright 2024 the Resvg Authors, Apache-2.0 OR MIT); sweep gradients,
//! which usvg leaves out, are drawn as narrow wedges here.
//!
//! Coordinates: both documents are made to share the OpenType-SVG space —
//! font units, y down, the origin on the baseline at the pen position.
//! Platform independent, covered by tests.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;

use read_fonts::model::Font as ModelFont;
use read_fonts::model::glyph::color::{Brush, ColorStop, ColorVersion, CompositeMode, Extend, PaintSink};
use read_fonts::model::glyph::outline::{DrawMemory, DrawOptions, SvgSink};
use read_fonts::types::{BoundingBox, GlyphId, Matrix, Point};
use read_fonts::{FontRef, TableProvider};
use resvg::{tiny_skia, usvg};

/// Only this part of a glyph is drawn, in ems: to the left of the origin and
/// to the right of the advance width, above and below the baseline. Cells and
/// the preview cut off the rest anyway; a glyph of any size stays visible.
const SEEN: (f32, f32, f32) = (1.5, 2.0, 1.5);
/// The largest image side in pixels, in case the size in pixels is absurd.
const MAX_SIDE: f32 = 8192.0;
/// A gzip document may grow to 64 MB or 100 times its size (whichever is
/// larger): enough for one document with all glyphs, not for a zip bomb.
const MAX_UNZIP: usize = 64 << 20;

/// A drawn colour glyph: premultiplied BGRA, `left` / `top` from the pen
/// position on the baseline (top is up), like FreeType bitmaps.
#[derive(Clone, Debug, Default)]
pub struct ColorImage {
    pub w: usize,
    pub h: usize,
    pub left: i32,
    pub top: i32,
    pub bgra: Vec<u8>,
}

pub struct ColorFont {
    data: Rc<Vec<u8>>,
    index: u32,
    upem: f32,
    has_svg: bool,
    /// COLR v1 painter font (owns a copy of the data), only with COLR v1.
    colr: Option<ModelFont>,
    /// Parsed SVG documents by their place in the table.
    docs: RefCell<HashMap<(usize, usize), Option<Rc<usvg::Tree>>>>,
}

fn tables_have(font: &FontRef, tag: &[u8; 4]) -> bool {
    font.table_data(read_fonts::types::Tag::new(tag)).is_some()
}

impl ColorFont {
    /// None unless the face has an `SVG ` table or a version 1 `COLR` table.
    pub fn new(data: Rc<Vec<u8>>, index: u32) -> Option<ColorFont> {
        let font = FontRef::from_index(&data, index).ok()?;
        let has_svg = tables_have(&font, b"SVG ");
        let colr_v1 = font.colr().is_ok_and(|c| c.version() >= 1);
        if !has_svg && !colr_v1 {
            return None;
        }
        let upem = font.head().map(|h| h.units_per_em() as f32).unwrap_or(1000.0).max(1.0);
        let colr = if colr_v1 { ModelFont::new(data.as_ref().clone(), index) } else { None };
        Some(ColorFont { data, index, upem, has_svg, colr, docs: RefCell::new(HashMap::new()) })
    }

    fn font(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(&self.data, self.index).ok()
    }

    /// Does this module draw glyph `gid` (else FreeType does)?
    pub fn handles(&self, gid: u32) -> bool {
        self.svg_doc_range(gid).is_some() || self.colr_v1_glyph(gid)
    }

    fn colr_v1_glyph(&self, gid: u32) -> bool {
        self.colr.as_ref().is_some_and(|f| f.color_glyphs().get_with_version(GlyphId::new(gid), ColorVersion::V1).is_some())
    }

    /// Byte range of the SVG document of `gid` inside the font data, and
    /// whether the document holds only this glyph.
    fn svg_doc_range(&self, gid: u32) -> Option<((usize, usize), bool)> {
        if !self.has_svg {
            return None;
        }
        let font = self.font()?;
        let svg = font.svg().ok()?;
        let list = svg.svg_document_list().ok()?;
        let rec = list
            .document_records()
            .iter()
            .find(|r| (r.start_glyph_id.get().to_u32()..=r.end_glyph_id.get().to_u32()).contains(&gid))?;
        let doc = svg.glyph_data(GlyphId::new(gid))?;
        let start = doc.as_ptr() as usize - self.data.as_ptr() as usize;
        Some(((start, doc.len()), rec.start_glyph_id.get() == rec.end_glyph_id.get()))
    }

    /// The glyph drawn with an em of `px` pixels; `fg` = foreground
    /// (0x00BBGGRR) for currentColor and palette index 0xFFFF.
    pub fn render(&self, gid: u32, px: u32, fg: u32) -> Option<ColorImage> {
        let scale = px as f32 / self.upem;
        let adv = self.advance(gid);
        let (side, up, down) = (SEEN.0 * self.upem, SEEN.1 * self.upem, SEEN.2 * self.upem);
        let seen = tiny_skia::Rect::from_ltrb(-side, -up, adv + side, down)?;
        let draw = |tree: &usvg::Tree, node: Option<&usvg::Node>| draw(tree, node, scale, Some(seen));
        if let Some((range, single)) = self.svg_doc_range(gid) {
            let tree = self.svg_tree(range, fg)?;
            return if single {
                draw(&tree, None)
            } else {
                let node = tree.node_by_id(&format!("glyph{gid}"))?;
                draw(&tree, Some(node))
            };
        }
        if self.colr_v1_glyph(gid) {
            let doc = self.colr_svg(gid, fg)?;
            let tree = parse(doc.as_bytes(), self.upem)?;
            return draw(&tree, None);
        }
        None
    }

    /// Advance width in font units.
    fn advance(&self, gid: u32) -> f32 {
        let hmtx = self.font().and_then(|f| f.hmtx().ok());
        hmtx.and_then(|h| h.advance(GlyphId::new(gid))).map_or(self.upem, |a| a as f32)
    }

    /// Forget parsed documents: currentColor was put into them as text.
    pub fn clear(&self) {
        self.docs.borrow_mut().clear();
    }

    /// Parsed SVG document, cached; `clear` after a foreground change.
    fn svg_tree(&self, range: (usize, usize), fg: u32) -> Option<Rc<usvg::Tree>> {
        if let Some(t) = self.docs.borrow().get(&range) {
            return t.clone();
        }
        let raw = self.data.get(range.0..range.0 + range.1)?;
        let tree = gunzip(raw).and_then(|doc| {
            let text = String::from_utf8_lossy(&doc);
            let text = resolve_palette(&text, &self.palette(), fg);
            let text = em_viewport(&text, self.upem);
            parse(text.as_bytes(), self.upem).map(Rc::new)
        });
        self.docs.borrow_mut().insert(range, tree.clone());
        tree
    }

    /// CPAL palette 0 as (r, g, b, a).
    fn palette(&self) -> Vec<(u8, u8, u8, u8)> {
        let Some(font) = self.font() else { return Vec::new() };
        let Ok(cpal) = font.cpal() else { return Vec::new() };
        let Some(Ok(records)) = cpal.color_records_array() else { return Vec::new() };
        let first = cpal.color_record_indices().first().map(|i| i.get() as usize).unwrap_or(0);
        let n = cpal.num_palette_entries() as usize;
        records.iter().skip(first).take(n).map(|c| (c.red, c.green, c.blue, c.alpha)).collect()
    }

    /// The COLR v1 paint graph of `gid` as an SVG document.
    fn colr_svg(&self, gid: u32, fg: u32) -> Option<String> {
        paint_svg(self.colr.as_ref()?, gid, ColorVersion::V1, fg)
    }

    /// The glyph for an SVG file: an `<svg>` element in font units, y down,
    /// origin on the baseline, content beyond its box visible (to nest in
    /// the root of the file). An OpenType-SVG document with several glyphs
    /// keeps them in `<defs>` and shows only this one.
    pub fn export_svg(&self, gid: u32, fg: u32) -> Option<String> {
        if let Some(((start, len), single)) = self.svg_doc_range(gid) {
            let doc = gunzip(self.data.get(start..start + len)?)?;
            let text = String::from_utf8_lossy(&doc);
            let text = resolve_palette(&text, &self.palette(), fg);
            let text = em_viewport(&text, self.upem);
            let root = find_root(&text)?;
            let elem = visible_overflow(&text[root..])?;
            if single {
                return Some(elem);
            }
            // <svg …> <defs> the glyphs </defs> <use href="#glyphN"/> </svg>
            let open = elem.find('>')? + 1;
            let close = elem.rfind("</svg>")?;
            if close < open {
                return None;
            }
            let id = format!("#glyph{gid}");
            return Some(format!(r#"{}<defs>{}</defs><use href="{id}" xlink:href="{id}"/></svg>"#, &elem[..open], &elem[open..close]));
        }
        if self.colr_v1_glyph(gid) {
            return visible_overflow(&self.colr_svg(gid, fg)?);
        }
        None
    }
}

/// A COLR v0 glyph (layers of outlines in palette colours) as an `<svg>`
/// element like `ColorFont::export_svg`. None: not a COLR v0 glyph.
pub fn colr_v0_export_svg(data: &[u8], index: u32, gid: u32, fg: u32) -> Option<String> {
    let font = FontRef::from_index(data, index).ok()?;
    if font.colr().is_err() {
        return None;
    }
    let model = ModelFont::new(data.to_vec(), index)?;
    visible_overflow(&paint_svg(&model, gid, ColorVersion::V0, fg)?)
}

/// The box of the drawing of an SVG document in its user units (left,
/// top, right, bottom); None: nothing drawn.
pub fn svg_bounds(doc: &str, upem: f32) -> Option<(f32, f32, f32, f32)> {
    let tree = parse(doc.as_bytes(), upem)?;
    let b = tree.root().abs_bounding_box()?;
    (b.width() > 0.0 || b.height() > 0.0).then(|| (b.left(), b.top(), b.right(), b.bottom()))
}

/// The root tag of an SVG element gets overflow="visible" (a nested
/// `<svg>` cuts its content to its box otherwise).
fn visible_overflow(elem: &str) -> Option<String> {
    let len = elem.find('>')?;
    let mut tag = &elem[..len];
    let self_closing = tag.ends_with('/');
    if self_closing {
        tag = &tag[..tag.len() - 1];
    }
    let mut out = String::with_capacity(elem.len() + 24);
    let mut rest = tag;
    while let Some((before, _, after)) = next_attr(rest, &["overflow"]) {
        out.push_str(before);
        rest = after;
    }
    out.push_str(rest);
    out.push_str(r#" overflow="visible""#);
    if self_closing {
        out.push('/');
    }
    out.push_str(&elem[len..]);
    Some(out)
}

/// The paint graph of a COLR glyph (`version`) as an SVG document.
fn paint_svg(font: &ModelFont, gid: u32, version: ColorVersion, fg: u32) -> Option<String> {
    {
        let glyph = font.color_glyphs().get_with_version(GlyphId::new(gid), version)?;
        let mut p = Painter {
            font,
            svg: String::with_capacity(4096),
            path: String::new(),
            next_id: 1,
            fg: rgba_of(fg),
            transform: Matrix::default(),
            outline_transform: Matrix::default(),
            transforms: Vec::new(),
            clips: Vec::new(),
            layers: Vec::new(),
        };
        // Font units are y up; flip into the OpenType-SVG space.
        p.svg.push_str(r#"<svg xmlns="http://www.w3.org/2000/svg"><g transform="matrix(1 0 0 -1 0 0)">"#);
        glyph.paint(&mut p).ok()?;
        p.svg.push_str("</g></svg>");
        Some(p.svg)
    }
}

/// Glyphs that COLR uses as shapes (v0 layers, v1 PaintGlyph), without the
/// colour glyphs themselves; sorted. Empty without a `COLR` table.
pub fn colr_components(data: &[u8], index: u32) -> Vec<u32> {
    let Ok(font) = FontRef::from_index(data, index) else { return Vec::new() };
    if font.colr().is_err() {
        return Vec::new();
    }
    let n = font.maxp().map(|m| m.num_glyphs() as u32).unwrap_or(0);
    let Some(model) = ModelFont::new(data.to_vec(), index) else { return Vec::new() };
    let colors = model.color_glyphs();
    let mut sink = Shapes(std::collections::BTreeSet::new());
    let mut colored = std::collections::BTreeSet::new();
    for g in 0..n {
        if let Some(cg) = colors.get(GlyphId::new(g)) {
            colored.insert(g);
            let _ = cg.paint(&mut sink);
        }
    }
    sink.0.difference(&colored).copied().collect()
}

/// A paint sink that only records the glyphs used as shapes.
struct Shapes(std::collections::BTreeSet<u32>);

impl PaintSink for Shapes {
    fn push_transform(&mut self, _: Matrix<f32>) {}
    fn pop_transform(&mut self) {}
    fn push_clip_glyph(&mut self, glyph: GlyphId) {
        self.0.insert(glyph.to_u32());
    }
    fn push_clip_box(&mut self, _: BoundingBox<f32>) {}
    fn pop_clip(&mut self) {}
    fn fill(&mut self, _: Brush<'_>) {}
    fn push_layer(&mut self, _: CompositeMode) {}
}

fn rgba_of(colorref: u32) -> (u8, u8, u8, u8) {
    ((colorref & 0xFF) as u8, ((colorref >> 8) & 0xFF) as u8, ((colorref >> 16) & 0xFF) as u8, 255)
}

/// gzip-compressed documents (first bytes 1F 8B) are inflated.
fn gunzip(raw: &[u8]) -> Option<Vec<u8>> {
    if !raw.starts_with(&[0x1F, 0x8B]) {
        return Some(raw.to_vec());
    }
    // RFC 1952 header: 10 bytes, then optional extra, name, comment, CRC.
    let flags = *raw.get(3)?;
    let mut at = 10usize;
    if flags & 4 != 0 {
        let xlen = u16::from_le_bytes([*raw.get(at)?, *raw.get(at + 1)?]) as usize;
        at += 2 + xlen;
    }
    for bit in [8u8, 16] {
        if flags & bit != 0 {
            at += raw.get(at..)?.iter().position(|&b| b == 0)? + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    miniz_oxide::inflate::decompress_to_vec_with_limit(raw.get(at..)?, MAX_UNZIP.max(raw.len().saturating_mul(100))).ok()
}

/// CSS variables of the palette (`var(--color3, #000)`) and currentColor
/// are replaced with colours before parsing: usvg does not read `var()`.
fn resolve_palette(text: &str, palette: &[(u8, u8, u8, u8)], fg: u32) -> String {
    let (fr, fgg, fb, _) = rgba_of(fg);
    let current = format!("#{fr:02X}{fgg:02X}{fb:02X}");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find("var(") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 4..];
        let Some(end) = matching_paren(after) else {
            out.push_str(&rest[pos..]);
            rest = "";
            break;
        };
        let inner = &after[..end];
        let (name, fallback) = match inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (inner.trim(), None),
        };
        let from_palette = name
            .strip_prefix("--color")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|i| palette.get(i))
            .map(|&(r, g, b, a)| if a == 255 { format!("#{r:02X}{g:02X}{b:02X}") } else { format!("rgba({r},{g},{b},{})", a as f32 / 255.0) });
        let value = from_palette.or(fallback.map(str::to_string)).unwrap_or_else(|| current.clone());
        out.push_str(&value);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out.replace("currentColor", &current)
}

/// The viewport of a glyph document is the em square (OpenType SVG table):
/// the root `<svg>` gets width and height = unitsPerEm, so a viewBox such
/// as `0 54.4 64 64` scales to the em and not to 64 units.
fn em_viewport(text: &str, upem: f32) -> String {
    let Some(start) = find_root(text) else { return text.to_string() };
    let Some(len) = text[start..].find('>') else { return text.to_string() };
    let tag = &text[start..start + len];
    let mut out_tag = String::with_capacity(tag.len() + 40);
    let mut rest = tag;
    // Drop width= and height= of the root element.
    while let Some((before, attr, after)) = next_attr(rest, &["width", "height"]) {
        out_tag.push_str(before);
        let _ = attr;
        rest = after;
    }
    out_tag.push_str(rest);
    let sized = format!(r#"{out_tag} width="{upem}" height="{upem}""#);
    format!("{}{sized}{}", &text[..start], &text[start + len..])
}

/// Start of the root `<svg` tag (after the XML declaration and comments).
fn find_root(text: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = text[from..].find("<svg") {
        let at = from + i;
        let next = text[at + 4..].chars().next();
        if next.is_some_and(|c| c.is_whitespace() || c == '>' || c == '/') {
            return Some(at);
        }
        from = at + 4;
    }
    None
}

/// The first attribute named one of `names` in a tag: (text before it, the
/// attribute, text after it).
fn next_attr<'a>(tag: &'a str, names: &[&str]) -> Option<(&'a str, &'a str, &'a str)> {
    let bytes = tag.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            let name_start = i + 1;
            let mut j = name_start;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'-' || bytes[j] == b':') {
                j += 1;
            }
            let name = &tag[name_start..j];
            let mut k = j;
            while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                k += 1;
            }
            if k < bytes.len() && bytes[k] == b'=' {
                k += 1;
                while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < bytes.len() && (bytes[k] == b'"' || bytes[k] == b'\'') {
                    let q = bytes[k];
                    let end = tag[k + 1..].find(q as char).map(|e| k + 1 + e + 1).unwrap_or(bytes.len());
                    if names.contains(&name) {
                        return Some((&tag[..i], &tag[i..end], &tag[end..]));
                    }
                    i = end;
                    continue;
                }
            }
            i = j.max(i + 1);
            continue;
        }
        i += 1;
    }
    None
}

fn matching_paren(s: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(i),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// A cursor from an SVG file: drawn at the size of the file times `scale`
/// (the screen scale), in a square of the larger side; straight-alpha
/// 0xAARRGGBB pixels, the side of the square and the middle of the drawing
/// (the hot spot). Images and fonts the file refers to are not loaded.
pub fn svg_cursor_image(doc: &[u8], scale: f32) -> Option<(Vec<u32>, i32, (i32, i32))> {
    let opt = usvg::Options { resources_dir: None, ..usvg::Options::default() };
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver { resolve_data: Box::new(|_, _, _, _| None), resolve_string: Box::new(|_, _, _| None) },
    };
    let tree = usvg::Tree::from_data(doc, &opt, &resolvers).ok()?;
    let (w, h) = (tree.size().width() * scale, tree.size().height() * scale);
    let side = w.max(h).ceil() as i32;
    if !(1..=256).contains(&side) {
        return None;
    }
    let mut pixmap = tiny_skia::Pixmap::new(side as u32, side as u32)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let image = pixmap
        .data()
        .chunks_exact(4)
        .map(|p| {
            let a = p[3] as u32;
            // Premultiplied to straight.
            let un = |c: u8| if a == 0 { 0 } else { (c as u32 * 255 + a / 2) / a }.min(255);
            a << 24 | un(p[0]) << 16 | un(p[1]) << 8 | un(p[2])
        })
        .collect();
    Some((image, side, ((w / 2.0) as i32, (h / 2.0) as i32)))
}

/// No external files, no fonts, no images: a glyph document stands alone.
fn parse(doc: &[u8], upem: f32) -> Option<usvg::Tree> {
    let opt = usvg::Options {
        resources_dir: None,
        default_size: usvg::Size::from_wh(upem, upem)?,
        max_depth: 64,
        ..usvg::Options::default()
    };
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver { resolve_data: Box::new(|_, _, _, _| None), resolve_string: Box::new(|_, _, _| None) },
    };
    usvg::Tree::from_data(doc, &opt, &resolvers).ok()
}

/// Draw the tree (or one node of it) at `scale` pixels per font unit.
fn draw(tree: &usvg::Tree, node: Option<&usvg::Node>, scale: f32, seen: Option<tiny_skia::Rect>) -> Option<ColorImage> {
    let full = match node {
        Some(n) => n.abs_layer_bounding_box()?,
        None => tree.root().abs_layer_bounding_box()?,
    };
    // The part to draw: the glyph inside `seen`.
    let (mut l, mut t, mut r, mut b) = (full.left(), full.top(), full.right(), full.bottom());
    if let Some(s) = seen {
        (l, t, r, b) = (l.max(s.left()), t.max(s.top()), r.min(s.right()), b.min(s.bottom()));
        if r <= l || b <= t {
            return Some(ColorImage::default());
        }
    }
    let pad = 1.0;
    let w = ((r - l) * scale).ceil() + 2.0 * pad;
    let h = ((b - t) * scale).ceil() + 2.0 * pad;
    if !(1.0..=MAX_SIDE).contains(&w) || !(1.0..=MAX_SIDE).contains(&h) {
        return None;
    }
    let mut pixmap = tiny_skia::Pixmap::new(w as u32, h as u32)?;
    // Pixel = (point − (l, t)) · scale + pad. render_node itself moves the
    // node to the corner of its full bounding box.
    let at = |x: f32, y: f32| tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, pad + x * scale, pad + y * scale);
    match node {
        Some(n) => {
            // render_node applies the node's own transform, not those of its
            // parents (a viewBox of the document root, outer groups): they
            // go in here, around the corner of the box.
            let own = match n {
                usvg::Node::Group(g) => g.transform(),
                _ => tiny_skia::Transform::identity(),
            };
            let parents = own.invert().map_or(n.abs_transform(), |i| n.abs_transform().pre_concat(i));
            let (bx, by) = (full.left(), full.top());
            let t = at(bx - l, by - t).pre_translate(-bx, -by).pre_concat(parents).pre_translate(bx, by);
            resvg::render_node(n, t, &mut pixmap.as_mut())?
        }
        None => resvg::render(tree, at(-l, -t), &mut pixmap.as_mut()),
    }
    // tiny-skia: premultiplied RGBA → premultiplied BGRA.
    let mut bgra = pixmap.take();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Some(ColorImage {
        w: w as usize,
        h: h as usize,
        left: (l * scale - pad).round() as i32,
        top: (-t * scale + pad).round() as i32,
        bgra,
    })
}

// ---------------------------------------------------------------------------
// COLR v1 → SVG

struct Painter<'a> {
    font: &'a ModelFont,
    svg: String,
    /// Path data of the last outline (or clip box, or fill region).
    path: String,
    next_id: usize,
    fg: (u8, u8, u8, u8),
    transform: Matrix<f32>,
    /// The transform of the element that holds `path`.
    outline_transform: Matrix<f32>,
    transforms: Vec<Matrix<f32>>,
    /// Bounds of the active clips in the root space; None = empty clip.
    clips: Vec<Option<tiny_skia::Rect>>,
    /// Open layers: the composite mode, where the layer's content starts
    /// in `svg`, and whether a `<g>` was written for it.
    layers: Vec<(CompositeMode, usize, bool)>,
}

/// A Porter-Duff composite mode: SVG has no such blending, the layer is
/// rebuilt with masks when it closes.
fn porter_duff(m: CompositeMode) -> bool {
    matches!(
        m,
        CompositeMode::Clear
            | CompositeMode::Src
            | CompositeMode::Dest
            | CompositeMode::DestOver
            | CompositeMode::SrcIn
            | CompositeMode::DestIn
            | CompositeMode::SrcOut
            | CompositeMode::DestOut
            | CompositeMode::SrcAtop
            | CompositeMode::DestAtop
            | CompositeMode::Xor
    )
}

/// `a` where `b` is (`inside`), or where `b` is not: a mask by the alpha
/// of `b` (inverted: white everywhere, `b` drawn black over it).
fn masked(a: &str, b: &str, inside: bool, id: &str) -> String {
    if inside {
        format!(r#"<mask id="{id}" style="mask-type:alpha">{b}</mask><g mask="url(#{id})">{a}</g>"#)
    } else {
        format!(r##"<mask id="{id}"><rect x="-100000" y="-100000" width="200000" height="200000" fill="#fff"/><g style="filter:brightness(0)">{b}</g></mask><g mask="url(#{id})">{a}</g>"##)
    }
}

fn ts(m: Matrix<f32>) -> tiny_skia::Transform {
    tiny_skia::Transform::from_row(m.xx, m.yx, m.xy, m.yy, m.dx, m.dy)
}

fn matrix_attr(name: &str, m: Matrix<f32>) -> String {
    if m == Matrix::default() {
        String::new()
    } else {
        format!(r#" {name}="matrix({} {} {} {} {} {})""#, m.xx, m.yx, m.xy, m.yy, m.dx, m.dy)
    }
}

fn spread(extend: Extend) -> &'static str {
    match extend {
        Extend::Repeat => r#" spreadMethod="repeat""#,
        Extend::Reflect => r#" spreadMethod="reflect""#,
        _ => "",
    }
}

fn map_rect(r: tiny_skia::Rect, t: tiny_skia::Transform) -> Option<tiny_skia::Rect> {
    let mut p = [
        tiny_skia::Point::from_xy(r.left(), r.top()),
        tiny_skia::Point::from_xy(r.right(), r.top()),
        tiny_skia::Point::from_xy(r.left(), r.bottom()),
        tiny_skia::Point::from_xy(r.right(), r.bottom()),
    ];
    t.map_points(&mut p);
    let xs = p.iter().map(|q| q.x);
    let ys = p.iter().map(|q| q.y);
    tiny_skia::Rect::from_ltrb(
        xs.clone().fold(f32::MAX, f32::min),
        ys.clone().fold(f32::MAX, f32::min),
        xs.fold(f32::MIN, f32::max),
        ys.fold(f32::MIN, f32::max),
    )
}

impl Painter<'_> {
    fn id(&mut self, prefix: &str) -> String {
        self.next_id += 1;
        format!("{prefix}{}", self.next_id)
    }

    fn color(&self, index: u16, alpha: f32) -> (u8, u8, u8, u8) {
        let c = if index == u16::MAX {
            self.fg
        } else {
            self.font
                .palettes()
                .get(0)
                .and_then(|p| p.colors().get(index as usize).map(|c| (c.red, c.green, c.blue, c.alpha)))
                .unwrap_or(self.fg)
        };
        (c.0, c.1, c.2, (c.3 as f32 * alpha.clamp(0.0, 1.0)) as u8)
    }

    fn stops(&mut self, stops: &[ColorStop]) {
        for s in stops {
            let (r, g, b, a) = self.color(s.palette_index, s.alpha);
            let _ = write!(self.svg, r#"<stop offset="{}" stop-color="rgb({r},{g},{b})" stop-opacity="{}"/>"#, s.offset, a as f32 / 255.0);
        }
    }

    /// The transform of a gradient inside the element of the outline.
    fn gradient_transform(&self) -> Matrix<f32> {
        let t = ts(self.outline_transform).invert().unwrap_or_default().pre_concat(ts(self.transform));
        Matrix { xx: t.sx, yx: t.ky, xy: t.kx, yy: t.sy, dx: t.tx, dy: t.ty }
    }

    fn path_element(&mut self, fill: &str) {
        let _ = write!(self.svg, r#"<path{} {fill} d="{}"/>"#, matrix_attr("transform", self.outline_transform), self.path);
    }

    fn brush(&mut self, brush: Brush<'_>) {
        match brush {
            Brush::Solid { palette_index, alpha } => {
                let (r, g, b, a) = self.color(palette_index, alpha);
                self.path_element(&format!(r#"fill="rgb({r},{g},{b})" fill-opacity="{}""#, a as f32 / 255.0));
            }
            Brush::LinearGradient { p0, p1, color_stops, extend } => {
                let id = self.id("lg");
                let gt = self.gradient_transform();
                let _ = write!(
                    self.svg,
                    r#"<linearGradient id="{id}" x1="{}" y1="{}" x2="{}" y2="{}" gradientUnits="userSpaceOnUse"{}{}>"#,
                    p0.x,
                    p0.y,
                    p1.x,
                    p1.y,
                    spread(extend),
                    matrix_attr("gradientTransform", gt)
                );
                self.stops(color_stops);
                self.svg.push_str("</linearGradient>");
                self.path_element(&format!(r#"fill="url(#{id})""#));
            }
            Brush::RadialGradient { c0, r0, c1, r1, color_stops, extend } => {
                let id = self.id("rg");
                let gt = self.gradient_transform();
                let _ = write!(
                    self.svg,
                    r#"<radialGradient id="{id}" cx="{}" cy="{}" r="{}" fr="{}" fx="{}" fy="{}" gradientUnits="userSpaceOnUse"{}{}>"#,
                    c1.x,
                    c1.y,
                    r1.max(0.0),
                    r0.max(0.0),
                    c0.x,
                    c0.y,
                    spread(extend),
                    matrix_attr("gradientTransform", gt)
                );
                self.stops(color_stops);
                self.svg.push_str("</radialGradient>");
                self.path_element(&format!(r#"fill="url(#{id})""#));
            }
            Brush::SweepGradient { c0, start_angle, end_angle, color_stops, extend } => {
                self.sweep(c0, start_angle, end_angle, color_stops, extend);
            }
        }
    }

    /// A sweep gradient as 180 wedges of 2° clipped to the current path.
    /// Angles are clockwise in the y-up brush space (read-fonts).
    fn sweep(&mut self, c: Point<f32>, start: f32, end: f32, stops: &[ColorStop], extend: Extend) {
        if stops.is_empty() {
            return;
        }
        let clip = self.id("sw");
        let _ = write!(self.svg, r#"<clipPath id="{clip}"><path{} d="{}"/></clipPath>"#, matrix_attr("transform", self.outline_transform), self.path);
        let _ = write!(self.svg, r#"<g clip-path="url(#{clip})"><g{}>"#, matrix_attr("transform", self.transform));
        let span = end - start;
        let r = 1.0e5f32;
        let steps = 180;
        for i in 0..steps {
            let a0 = i as f32 * 2.0;
            let a1 = a0 + 2.0;
            let mid = a0 + 1.0;
            let mut t = if span.abs() < f32::EPSILON { if mid < start { 0.0 } else { 1.0 } } else { (mid - start) / span };
            t = match extend {
                Extend::Repeat => t - t.floor(),
                Extend::Reflect => {
                    let m = t.rem_euclid(2.0);
                    if m > 1.0 { 2.0 - m } else { m }
                }
                _ => t.clamp(0.0, 1.0),
            };
            let (cr, cg, cb, ca) = self.stop_color(stops, t);
            // Slightly wider wedges hide seams between neighbours.
            let p = |a: f32| {
                let rad = a.to_radians();
                (c.x + r * rad.cos(), c.y - r * rad.sin())
            };
            let (x0, y0) = p(a0 - 0.3);
            let (x1, y1) = p(a1 + 0.3);
            let _ = write!(
                self.svg,
                r#"<path fill="rgb({cr},{cg},{cb})" fill-opacity="{}" d="M{} {} L{x0} {y0} L{x1} {y1} Z"/>"#,
                ca as f32 / 255.0,
                c.x,
                c.y
            );
        }
        self.svg.push_str("</g></g>");
    }

    fn stop_color(&self, stops: &[ColorStop], t: f32) -> (u8, u8, u8, u8) {
        let first = &stops[0];
        let last = &stops[stops.len() - 1];
        if t <= first.offset {
            return self.color(first.palette_index, first.alpha);
        }
        if t >= last.offset {
            return self.color(last.palette_index, last.alpha);
        }
        for w in stops.windows(2) {
            if t >= w[0].offset && t <= w[1].offset {
                let k = if w[1].offset > w[0].offset { (t - w[0].offset) / (w[1].offset - w[0].offset) } else { 0.0 };
                let a = self.color(w[0].palette_index, w[0].alpha);
                let b = self.color(w[1].palette_index, w[1].alpha);
                let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
                return (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2), mix(a.3, b.3));
            }
        }
        self.color(last.palette_index, last.alpha)
    }

    /// Outline of `glyph` into `path`, in font units; its bounds in the root space.
    fn outline(&mut self, glyph: GlyphId) -> Option<tiny_skia::Rect> {
        self.path.clear();
        self.outline_transform = self.transform;
        let outline = self.font.outline_glyphs().get(glyph)?;
        let mut sink = SvgSink::new();
        outline.draw(&DrawOptions::default(), DrawMemory::Scratch, &mut sink).ok()?;
        self.path.push_str(&sink);
        bounds_of(&self.path).and_then(|b| map_rect(b, ts(self.outline_transform)))
    }

    fn open_clip(&mut self) {
        let id = self.id("cp");
        let _ = write!(
            self.svg,
            r#"<clipPath id="{id}"><path{} d="{}"/></clipPath><g clip-path="url(#{id})">"#,
            matrix_attr("transform", self.outline_transform),
            self.path
        );
    }
}

/// Bounds of SVG path data made of numbers (control points included).
fn bounds_of(path: &str) -> Option<tiny_skia::Rect> {
    let nums: Vec<f32> = path
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' || c == 'E'))
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect();
    if nums.len() < 2 {
        return None;
    }
    let xs = nums.iter().step_by(2).copied();
    let ys = nums.iter().skip(1).step_by(2).copied();
    tiny_skia::Rect::from_ltrb(
        xs.clone().fold(f32::MAX, f32::min),
        ys.clone().fold(f32::MAX, f32::min),
        xs.fold(f32::MIN, f32::max),
        ys.fold(f32::MIN, f32::max),
    )
}

impl PaintSink for Painter<'_> {
    fn push_transform(&mut self, transform: Matrix<f32>) {
        self.transforms.push(self.transform);
        self.transform = self.transform * transform;
    }

    fn pop_transform(&mut self) {
        if let Some(t) = self.transforms.pop() {
            self.transform = t;
        }
    }

    fn push_clip_glyph(&mut self, glyph: GlyphId) {
        // Always open a group: pop_clip closes one.
        let b = self.outline(glyph);
        self.open_clip();
        self.clips.push(b);
    }

    fn push_clip_box(&mut self, b: BoundingBox<f32>) {
        self.path = format!("M{} {} L{} {} L{} {} L{} {} Z", b.x_min, b.y_min, b.x_max, b.y_min, b.x_max, b.y_max, b.x_min, b.y_max);
        self.outline_transform = self.transform;
        self.open_clip();
        let r = tiny_skia::Rect::from_ltrb(b.x_min, b.y_min, b.x_max, b.y_max).and_then(|r| map_rect(r, ts(self.transform)));
        self.clips.push(r);
    }

    fn pop_clip(&mut self) {
        self.svg.push_str("</g>");
        self.clips.pop();
    }

    fn fill(&mut self, brush: Brush<'_>) {
        // Paint the intersection of the active clips; the clip groups shape it.
        let mut region: Option<tiny_skia::Rect> = None;
        if self.clips.is_empty() {
            return;
        }
        for c in &self.clips {
            let Some(c) = c else { return };
            region = match region {
                None => Some(*c),
                Some(r) => {
                    let i = tiny_skia::Rect::from_ltrb(r.left().max(c.left()), r.top().max(c.top()), r.right().min(c.right()), r.bottom().min(c.bottom()));
                    match i {
                        Some(i) => Some(i),
                        None => return,
                    }
                }
            };
        }
        let Some(r) = region else { return };
        self.path = format!("M{} {} L{} {} L{} {} L{} {} Z", r.left(), r.top(), r.right(), r.top(), r.right(), r.bottom(), r.left(), r.bottom());
        self.outline_transform = Matrix::default();
        self.brush(brush);
    }

    fn fill_glyph(&mut self, glyph: GlyphId, brush_transform: Option<Matrix<f32>>, brush: Brush<'_>) {
        // The outline filled directly (no clip group per fill).
        self.outline(glyph);
        match brush_transform {
            Some(t) => {
                self.push_transform(t);
                self.brush(brush);
                self.pop_transform();
            }
            None => self.brush(brush),
        }
    }

    fn push_layer(&mut self, mode: CompositeMode) {
        let blend = match mode {
            CompositeMode::Screen => "screen",
            CompositeMode::Overlay => "overlay",
            CompositeMode::Darken => "darken",
            CompositeMode::Lighten => "lighten",
            CompositeMode::ColorDodge => "color-dodge",
            CompositeMode::ColorBurn => "color-burn",
            CompositeMode::HardLight => "hard-light",
            CompositeMode::SoftLight => "soft-light",
            CompositeMode::Difference => "difference",
            CompositeMode::Exclusion => "exclusion",
            CompositeMode::Multiply => "multiply",
            CompositeMode::HslHue => "hue",
            CompositeMode::HslSaturation => "saturation",
            CompositeMode::HslColor => "color",
            CompositeMode::HslLuminosity => "luminosity",
            _ => "normal",
        };
        // Porter-Duff modes (PaintComposite: source and backdrop): no group;
        // the two are put together with masks when the layer closes.
        if porter_duff(mode) && !self.layers.is_empty() {
            self.layers.push((mode, self.svg.len(), false));
            return;
        }
        let _ = write!(self.svg, r#"<g style="mix-blend-mode:{blend};isolation:isolate">"#);
        self.layers.push((mode, self.svg.len(), true));
    }

    fn pop_layer(&mut self) {
        let Some((mode, start, group)) = self.layers.pop() else { return };
        if group {
            self.svg.push_str("</g>");
            return;
        }
        // The backdrop: from the start of the enclosing layer to this one.
        let from = self.layers.last().map_or(0, |l| l.1).min(start);
        let (d, s) = (self.svg[from..start].to_string(), self.svg[start..].to_string());
        self.svg.truncate(from);
        let (m1, m2) = (self.id("m"), self.id("m"));
        let out = match mode {
            CompositeMode::Clear => String::new(),
            CompositeMode::Src => s,
            CompositeMode::Dest => d,
            CompositeMode::DestOver => format!("{s}{d}"),
            CompositeMode::SrcIn => masked(&s, &d, true, &m1),
            CompositeMode::DestIn => masked(&d, &s, true, &m1),
            CompositeMode::SrcOut => masked(&s, &d, false, &m1),
            CompositeMode::DestOut => masked(&d, &s, false, &m1),
            CompositeMode::SrcAtop => format!("{d}{}", masked(&s, &d, true, &m1)),
            CompositeMode::DestAtop => format!("{s}{}", masked(&d, &s, true, &m1)),
            CompositeMode::Xor => format!("{}{}", masked(&s, &d, false, &m1), masked(&d, &s, false, &m2)),
            _ => format!("{d}{s}"),
        };
        self.svg.push_str(&out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One glyph of a document with several, under a root viewBox (64
    /// units to the em of 1000): drawn at the scale of the document.
    #[test]
    fn glyph_of_shared_document_keeps_root_scale() {
        let doc = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="1000" height="1000"><g id="glyph1"><rect x="0" y="0" width="32" height="32"/></g><g id="glyph2" transform="translate(32 32)"><rect width="32" height="32"/></g></svg>"#;
        let tree = parse(doc.as_bytes(), 1000.0).unwrap();
        for id in ["glyph1", "glyph2"] {
            let img = draw(&tree, tree.node_by_id(id), 0.1, None).unwrap();
            // 500 units at 0.1 px per unit, and the padding of 1 px.
            assert!((50..=53).contains(&img.w) && (50..=53).contains(&img.h), "{id}: {}x{}", img.w, img.h);
        }
    }

    #[test]
    fn overflow_visible_on_nested_root() {
        assert_eq!(visible_overflow(r#"<svg overflow="hidden" id="a"><g/></svg>"#).unwrap(), r#"<svg id="a" overflow="visible"><g/></svg>"#);
        assert_eq!(visible_overflow("<svg/>").unwrap(), r#"<svg overflow="visible"/>"#);
    }

    #[test]
    fn palette_variables() {
        let pal = [(255, 0, 0, 255), (0, 0, 255, 128)];
        let t = resolve_palette(r##"fill="var(--color0, #000)" stroke="var(--color1)" x="var(--color9, green)" c="currentColor""##, &pal, 0x00FF00);
        assert_eq!(t, r##"fill="#FF0000" stroke="rgba(0,0,255,0.5019608)" x="green" c="#00FF00""##);
    }

    #[test]
    fn viewport_is_the_em() {
        let t = em_viewport(r#"<?xml version="1.0"?><svg id="glyph2" width="64px" viewBox="0 54.4 64 64" height='64'><g/></svg>"#, 1000.0);
        assert_eq!(t, r#"<?xml version="1.0"?><svg id="glyph2" viewBox="0 54.4 64 64" width="1000" height="1000"><g/></svg>"#);
        // A 64-unit circle in a 64-unit viewBox fills the em.
        let doc = em_viewport(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 54.4 64 64"><circle cx="32" cy="32" r="30" fill="red"/></svg>"#, 1000.0);
        let img = draw(&parse(doc.as_bytes(), 1000.0).unwrap(), None, 0.064, None).unwrap();
        assert!((60..=64).contains(&img.w), "{}", img.w);
        // The circle spans y 2..62 of the viewBox: 52.4..-7.6 units above the baseline (×1000/64).
        assert!((52..=54).contains(&img.top), "{}", img.top);
    }

    #[test]
    fn one_glyph_of_a_shared_document() {
        // glyph5 is a 200-unit square from x 300, 400 units above the baseline.
        let doc = br#"<svg xmlns="http://www.w3.org/2000/svg"><g id="glyph4"><rect x="0" y="-900" width="50" height="50"/></g><g id="glyph5"><rect x="300" y="-400" width="200" height="200" fill="blue"/></g></svg>"#;
        let tree = parse(doc, 1000.0).unwrap();
        let node = tree.node_by_id("glyph5").unwrap();
        let img = draw(&tree, Some(node), 0.1, None).unwrap();
        assert_eq!((img.w, img.h, img.left, img.top), (22, 22, 29, 41));
        let mid = (11 * img.w + 11) * 4;
        assert_eq!(&img.bgra[mid..mid + 4], &[255, 0, 0, 255]);
    }

    #[test]
    fn gzip_documents() {
        let doc = b"<svg xmlns='http://www.w3.org/2000/svg'><rect width='10' height='10'/></svg>";
        assert_eq!(gunzip(doc).as_deref(), Some(&doc[..]));
        // gzip header (no flags) + raw deflate.
        let mut gz = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 3];
        gz.extend(miniz_oxide::deflate::compress_to_vec(doc, 6));
        assert_eq!(gunzip(&gz).as_deref(), Some(&doc[..]));
    }

    #[test]
    fn svg_square_drawn() {
        // A 500×500 square from the baseline up, 1000 units per em, at 100 px.
        let doc = br#"<svg xmlns="http://www.w3.org/2000/svg"><rect x="100" y="-500" width="500" height="500" fill="red"/></svg>"#;
        let tree = parse(doc, 1000.0).unwrap();
        let img = draw(&tree, None, 0.1, None).unwrap();
        assert_eq!((img.w, img.h), (52, 52));
        assert_eq!((img.left, img.top), (9, 51));
        // Opaque red in BGRA.
        let mid = (26 * img.w + 26) * 4;
        assert_eq!(&img.bgra[mid..mid + 4], &[0, 0, 255, 255]);
    }

    #[test]
    fn colr_v1_emoji() {
        // Optional: Noto-COLRv1-noflags.ttf from the author (path in FONTLISTER_COLRV1).
        let Ok(path) = std::env::var("FONTLISTER_COLRV1") else { return };
        let Ok(data) = std::fs::read(&path) else { return };
        let cf = ColorFont::new(Rc::new(data), 0).expect("COLR v1 font");
        let font = cf.font().unwrap();
        let gid = font.cmap().unwrap().map_codepoint(0x1F600u32).unwrap().to_u32();
        assert!(cf.handles(gid));
        let img = cf.render(gid, 64, 0).expect("drawn");
        assert!(img.w > 40 && img.h > 40, "{}x{}", img.w, img.h);
        let opaque = img.bgra.chunks_exact(4).filter(|p| p[3] == 255).count();
        assert!(opaque > img.w * img.h / 3, "mostly painted: {opaque}");
        // Yellow face: more red and green than blue in the middle.
        let mid = ((img.h / 2) * img.w + img.w / 2) * 4;
        let p = &img.bgra[mid..mid + 4];
        assert!(p[2] > 150 && p[1] > 100 && p[0] < 120, "{p:?}");
        // Shapes of the colour glyphs: in this font every glyph after the
        // last colour glyph (#3447).
        let comps = colr_components(&std::fs::read(&path).unwrap(), 0);
        assert_eq!(comps.first(), Some(&3448));
        assert_eq!(comps.len(), 18679);
        // The last 27 glyphs are not used by COLR: they stay unencoded.
        let rest: Vec<u32> = (3448..22154).filter(|g| comps.binary_search(g).is_err()).collect();
        assert_eq!(rest, (22127..22154).collect::<Vec<u32>>());
    }

    #[test]
    fn huge_glyph_is_cut_not_lost() {
        // A square of 2 000 000 units around the origin, em 1000 at 100 px.
        let doc = br#"<svg xmlns="http://www.w3.org/2000/svg"><g id="glyph1"><rect x="-1000000" y="-1000000" width="2000000" height="2000000" fill="red"/></g></svg>"#;
        let tree = parse(doc, 1000.0).unwrap();
        let seen = tiny_skia::Rect::from_ltrb(-1500.0, -2000.0, 2500.0, 1500.0);
        for node in [None, tree.node_by_id("glyph1")] {
            let img = draw(&tree, node, 0.1, seen).unwrap();
            assert_eq!((img.w, img.h, img.left, img.top), (402, 352, -151, 201));
            let mid = (img.h / 2 * img.w + img.w / 2) * 4;
            assert_eq!(&img.bgra[mid..mid + 4], &[0, 0, 255, 255]);
        }
        // Nothing of it in sight: an empty image, not a failure.
        let far = parse(br#"<svg xmlns="http://www.w3.org/2000/svg"><rect x="90000" y="0" width="5" height="5"/></svg>"#, 1000.0).unwrap();
        assert_eq!(draw(&far, None, 0.1, seen).unwrap().w, 0);
    }

    #[test]
    fn large_documents() {
        // Plain: any size; gzip: up to 64 MB.
        let big = vec![b' '; 20 << 20];
        assert_eq!(gunzip(&big).unwrap().len(), big.len());
        let gz = |n: usize| {
            let mut v = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 3];
            v.extend(miniz_oxide::deflate::compress_to_vec(&vec![b' '; n], 1));
            v
        };
        assert_eq!(gunzip(&gz(20 << 20)).unwrap().len(), 20 << 20);
        assert!(gunzip(&gz(80 << 20)).is_none());
    }
}
