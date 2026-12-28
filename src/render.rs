//! Glyphs of a face for the Glyphs tab: the character map, glyph names,
//! metrics and grey bitmaps. FreeType draws outline fonts, Type 1 and
//! raster FON; Mac NFNT bitmaps are read by nfnt.rs. Vector FON: no
//! drawing yet. Platform independent, covered by tests.

use std::collections::HashMap;
use std::ffi::CStr;
use std::os::raw::c_char;
use std::rc::Rc;

use freetype::freetype_sys as ffi;
use freetype::{Face, Library};

use crate::font::nfnt::{Nfnt, mac_roman_char};
use crate::font::{FontFile, Faces};

/// A drawn glyph: 8-bit coverage (`alpha`) and, for color fonts (COLR/CPAL,
/// CBDT/CBLC, sbix), premultiplied BGRA pixels (`bgra`, 4 bytes per pixel).
/// `left` / `top` from the pen position on the baseline (top is up), advance in pixels.
#[derive(Clone, Debug, Default)]
pub struct Bitmap {
    pub w: usize,
    pub h: usize,
    pub left: i32,
    pub top: i32,
    pub advance: i32,
    pub alpha: Vec<u8>,
    pub bgra: Vec<u8>,
}

/// Font-wide metrics in font units (bitmap fonts: pixels).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Metrics {
    pub upem: i32,
    pub ascender: i32,
    pub descender: i32,
    pub cap_height: Option<i32>,
    pub x_height: Option<i32>,
}

enum Source {
    Ft { face: Face, _lib: Library, scalable: bool, has_color: bool },
    Nfnt(Nfnt),
    None,
}

pub struct Glyphs {
    /// (code point, glyph index), by code point.
    pub cmap: Vec<(u32, u32)>,
    /// Glyphs not reached by any code point.
    pub unencoded: Vec<u32>,
    /// Glyphs that COLR uses as shapes of colour glyphs (sorted); also in
    /// `unencoded` when they have no code point.
    pub colr_components: Vec<u32>,
    pub num_glyphs: u32,
    /// `cmap` holds Unicode code points (false: the font's own codes).
    pub unicode: bool,
    pub metrics: Metrics,
    /// Why there are no images (vector FON).
    pub no_images: Option<String>,
    source: Source,
    /// OpenType-SVG and COLR v1 glyphs (resvg); None for other fonts.
    color: Option<crate::color::ColorFont>,
    cache: HashMap<(u32, u32), Option<Rc<Bitmap>>>,
    fg_color: u32,
    /// OpenType data and face index: for shaping.
    sfnt: Option<(Rc<Vec<u8>>, u32)>,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FtColor {
    blue: u8,
    green: u8,
    red: u8,
    alpha: u8,
}

unsafe extern "C" {
    fn FT_Get_Glyph_Name(face: ffi::FT_Face, index: u32, buffer: *mut c_char, size: u32) -> ffi::FT_Error;
    fn FT_Palette_Set_Foreground_Color(face: ffi::FT_Face, foreground_color: FtColor) -> ffi::FT_Error;
}

fn face_ptr(face: &Face) -> ffi::FT_Face {
    face.raw() as *const ffi::FT_FaceRec as ffi::FT_Face
}

impl Glyphs {
    /// Glyphs of face `index` of a file.
    pub fn of(file: &FontFile, index: usize) -> Glyphs {
        let empty = |why: &str| Glyphs {
            cmap: Vec::new(),
            unencoded: Vec::new(),
            colr_components: Vec::new(),
            num_glyphs: 0,
            unicode: false,
            metrics: Metrics::default(),
            no_images: Some(why.to_string()),
            source: Source::None,
            color: None,
            cache: HashMap::new(),
            fg_color: 0,
            sfnt: None,
        };
        let (data, ft_index): (Rc<Vec<u8>>, isize) = match &file.faces {
            // sfnt: shared with the Info data, or one face read from a collection file.
            Faces::Sfnt { .. } | Faces::Collection { .. } | Faces::Many { .. } => match file.face_data(index) {
                Some(Ok(d)) => d,
                Some(Err(e)) => return empty(&e),
                None => return empty("no face"),
            },
            Faces::Legacy { faces, .. } => {
                let Some(f) = file.slot(index).and_then(|s| faces.get(s.face)) else { return empty("no face") };
                if let Some((n, _)) = &f.nfnt {
                    return Glyphs::from_nfnt(n.clone());
                }
                match &f.src {
                    Some((d, i)) => (d.clone(), *i),
                    None => return empty("Glyph images of this font format are not supported yet."),
                }
            }
        };
        Glyphs::from_freetype(data, ft_index).unwrap_or_else(|e| empty(&e))
    }

    /// `index`: the face, and a named instance in bits 16 and up (FreeType).
    fn from_freetype(data: Rc<Vec<u8>>, index: isize) -> Result<Glyphs, String> {
        // Colour glyphs and shaping: the face at its default location.
        let face_no = (index.max(0) & 0xFFFF) as u32;
        let sfnt = matches!(data.get(..4), Some([0, 1, 0, 0] | b"OTTO" | b"true" | b"ttcf")).then(|| (data.clone(), face_no));
        let color = crate::color::ColorFont::new(data.clone(), face_no);
        let colr_components = crate::color::colr_components(&data, face_no);
        let lib = Library::init().map_err(|e| e.to_string())?;
        let face = lib.new_memory_face(data, index).map_err(|e| e.to_string())?;
        let fp = face_ptr(&face);
        let num_glyphs = face.num_glyphs().max(0) as u32;
        // The Unicode map if there is one. Else a Windows symbol map (3,0),
        // read as Windows reads it: codes F020-F0FF (private use, kept) are
        // also the characters 0020-00FF; else a Mac Roman map (1,0), turned into
        // Unicode; else the first map as it is (its own codes).
        let (mut unicode, mut symbol, mut mac) = (false, false, false);
        unsafe {
            if ffi::FT_Select_Charmap(fp, ffi::FT_ENCODING_UNICODE) == 0 {
                unicode = true;
            } else if ffi::FT_Select_Charmap(fp, ffi::FT_ENCODING_MS_SYMBOL) == 0 {
                symbol = true;
            } else if ffi::FT_Select_Charmap(fp, ffi::FT_ENCODING_APPLE_ROMAN) == 0 {
                mac = true;
            } else if (*fp).num_charmaps > 0 {
                ffi::FT_Set_Charmap(fp, *(*fp).charmaps);
            }
        }
        let mut cmap = Vec::new();
        unsafe {
            let mut gid: ffi::FT_UInt = 0;
            let mut code = ffi::FT_Get_First_Char(fp, &mut gid);
            while gid != 0 && cmap.len() < 0x110000 {
                let c = code as u32;
                if symbol && (0xF000..=0xF0FF).contains(&c) {
                    // Both: the private use code as the font has it, and the
                    // character 00xx Windows reads it as.
                    cmap.push((c, gid));
                    cmap.push((c - 0xF000, gid));
                } else if mac && c < 0x100 {
                    cmap.push((crate::font::nfnt::mac_roman_char(c as u8) as u32, gid));
                } else {
                    cmap.push((c, gid));
                }
                code = ffi::FT_Get_Next_Char(fp, code, &mut gid);
            }
        }
        // A code twice (00xx of a symbol map, also from F0xx): the first glyph.
        cmap.sort_by_key(|&(c, _)| c);
        cmap.dedup_by_key(|e| e.0);
        let unicode = unicode || symbol || mac;
        let mut used = vec![false; num_glyphs as usize];
        for &(_, g) in &cmap {
            if let Some(u) = used.get_mut(g as usize) {
                *u = true;
            }
        }
        let unencoded = (0..num_glyphs).filter(|&g| !used[g as usize]).collect();
        let scalable = face.is_scalable();
        let has_color = face.has_color();
        let upem = (face.em_size() as i32).max(1);
        let hhea = (face.ascender() as i32, face.descender() as i32);
        let bbox = unsafe {
            let b = (*fp).bbox;
            (b.yMax != 0 || b.yMin != 0).then_some((b.yMax as i32, b.yMin as i32))
        };
        let mut typo = None;
        let mut win = None;
        let mut os2_cap = None;
        let mut os2_x = None;
        unsafe {
            let os2 = ffi::FT_Get_Sfnt_Table(fp, ffi::FT_SFNT_OS2) as *const ffi::TT_OS2;
            if !os2.is_null() {
                let use_typo = (*os2).fsSelection & 0x0080 != 0;
                if (*os2).sTypoAscender != 0 || (*os2).sTypoDescender != 0 {
                    typo = Some(((*os2).sTypoAscender as i32, (*os2).sTypoDescender as i32, use_typo));
                }
                if (*os2).usWinAscent != 0 || (*os2).usWinDescent != 0 {
                    win = Some(((*os2).usWinAscent as i32, (*os2).usWinDescent as i32));
                }
                if (*os2).version >= 2 {
                    if (*os2).sCapHeight > 0 {
                        os2_cap = Some((*os2).sCapHeight as i32);
                    }
                    if (*os2).sxHeight > 0 {
                        os2_x = Some((*os2).sxHeight as i32);
                    }
                }
            }
        }
        let mut g = Glyphs {
            cmap,
            unencoded,
            colr_components,
            num_glyphs,
            unicode,
            metrics: Metrics::default(),
            no_images: None,
            source: Source::Ft { face, _lib: lib, scalable, has_color },
            color,
            cache: HashMap::new(),
            fg_color: 0,
            sfnt,
        };
        if scalable {
            // Sanity-check OS/2 cap/x heights before falling back to measuring 'H' and 'x'.
            let mut cap = os2_cap.filter(|&v| v > 0 && v <= upem * 2);
            let mut xh = os2_x.filter(|&v| v > 0 && v <= upem * 2);
            if let (Some(c), Some(x)) = (cap, xh) {
                if x > c {
                    cap = None;
                    xh = None;
                }
            }
            if cap.is_none() {
                cap = g.measure_top('H');
            }
            if xh.is_none() {
                xh = g.measure_top('x');
            }
            if let (Some(c), Some(x)) = (cap, xh) {
                if x > c {
                    xh = None;
                }
            }
            g.metrics = resolve_metrics(upem, hhea, typo, win, bbox, cap, xh);
        } else if let Source::Ft { face, .. } = &g.source {
            // Bitmap font (raster FON/FNT or CBDT/CBLC color emoji): metrics in pixels of the first strike.
            let _ = face.select_size(0);
            if let Some(sm) = face.size_metrics() {
                let strike_upem = (sm.y_ppem as i32).max(1);
                let asc = (sm.ascender >> 6) as i32;
                let desc = (sm.descender >> 6) as i32;
                g.metrics = if asc > 0 || desc < 0 {
                    Metrics {
                        upem: strike_upem,
                        ascender: asc,
                        descender: if desc > 0 { -desc } else { desc },
                        cap_height: None,
                        x_height: None,
                    }
                } else {
                    Metrics { upem: strike_upem, ascender: strike_upem, descender: 0, cap_height: None, x_height: None }
                };
            }
        }
        Ok(g)
    }

    fn from_nfnt(n: Nfnt) -> Glyphs {
        let mut cmap: Vec<(u32, u32)> = (n.first_char..=n.last_char)
            .filter(|&c| n.glyph(c).is_some())
            .map(|c| (mac_roman_char(c as u8) as u32, c as u32))
            .collect();
        cmap.sort_unstable();
        let metrics = Metrics {
            upem: (n.ascent + n.descent).max(1) as i32,
            ascender: n.ascent as i32,
            descender: -(n.descent as i32),
            cap_height: None,
            x_height: None,
        };
        Glyphs {
            num_glyphs: cmap.len() as u32,
            unicode: true,
            cmap,
            unencoded: Vec::new(),
            colr_components: Vec::new(),
            metrics,
            no_images: None,
            source: Source::Nfnt(n),
            color: None,
            cache: HashMap::new(),
            fg_color: 0,
            sfnt: None,
        }
    }

    /// Top of the outline of a character, in font units.
    fn measure_top(&mut self, c: char) -> Option<i32> {
        let gid = self.gid(c as u32)?;
        let Source::Ft { face, .. } = &self.source else { return None };
        face.load_glyph(gid, freetype::face::LoadFlag::NO_SCALE).ok()?;
        let m = face.glyph().metrics();
        Some(m.horiBearingY as i32).filter(|&v| v > 0)
    }

    pub fn gid(&self, cp: u32) -> Option<u32> {
        self.cmap.binary_search_by_key(&cp, |&(c, _)| c).ok().map(|i| self.cmap[i].1)
    }

    /// Monochrome pixel bitmap fonts (raster FON/FNT, Mac NFNT) are drawn at
    /// their native pixel size and scaled by an integer multiple. Color bitmap
    /// fonts (CBDT/CBLC, sbix) are smoothly rescaled inside `render`.
    /// Variation axes of the face: (tag, minimum, default, maximum), user
    /// units. Empty for a font that does not vary.
    pub fn axes(&self) -> Vec<(String, f32, f32, f32)> {
        let Source::Ft { face, _lib: lib, .. } = &self.source else { return Vec::new() };
        let fp = face_ptr(face);
        let mut out = Vec::new();
        unsafe {
            if (*fp).face_flags & ffi::FT_FACE_FLAG_MULTIPLE_MASTERS == 0 {
                return out;
            }
            let mut mm: *mut ffi::FT_MM_Var = std::ptr::null_mut();
            if ffi::FT_Get_MM_Var(fp, &mut mm) != 0 || mm.is_null() {
                return out;
            }
            let fixed = |v: ffi::FT_Fixed| v as f32 / 65536.0;
            for i in 0..(*mm).num_axis as usize {
                let a = &*(*mm).axis.add(i);
                let tag = (a.tag as u32).to_be_bytes();
                out.push((String::from_utf8_lossy(&tag).trim().to_string(), fixed(a.minimum), fixed(a.def), fixed(a.maximum)));
            }
            ffi::FT_Done_MM_Var(lib.raw(), mm);
        }
        out
    }

    /// Draw the glyphs at these axis values (user units; other axes at
    /// their defaults). The images drawn so far are forgotten.
    pub fn set_variations(&mut self, values: &[(String, f32)]) {
        let axes = self.axes();
        let Source::Ft { face, .. } = &self.source else { return };
        if axes.is_empty() {
            return;
        }
        let coords: Vec<ffi::FT_Fixed> = axes
            .iter()
            .map(|(t, min, def, max)| {
                let v = values.iter().find(|(vt, _)| vt == t).map_or(*def, |(_, v)| v.clamp(*min, *max));
                (v * 65536.0).round() as ffi::FT_Fixed
            })
            .collect();
        unsafe { ffi::FT_Set_Var_Design_Coordinates(face_ptr(face), coords.len() as ffi::FT_UInt, coords.as_ptr()) };
        self.cache.clear();
    }

    /// OpenType data and face index (None: not OpenType).
    pub fn sfnt(&self) -> Option<(Rc<Vec<u8>>, u32)> {
        self.sfnt.clone()
    }

    pub fn is_bitmap(&self) -> bool {
        match &self.source {
            Source::Ft { scalable, has_color, .. } => !scalable && !has_color,
            Source::Nfnt(_) => true,
            Source::None => false,
        }
    }

    /// Update the foreground color (COLORREF 0x00BBGGRR) used by COLR/CPAL
    /// layers that reference palette index 0xFFFF. Clears the cache on change.
    pub fn set_foreground(&mut self, colorref: u32) {
        if self.fg_color == colorref {
            return;
        }
        self.fg_color = colorref;
        if let Some(c) = &self.color {
            // currentColor and palette index 0xFFFF in SVG / COLR v1 glyphs.
            c.clear();
            self.cache.clear();
        }
        if let Source::Ft { face, has_color: true, .. } = &self.source {
            let c = FtColor {
                red: (colorref & 0xFF) as u8,
                green: ((colorref >> 8) & 0xFF) as u8,
                blue: ((colorref >> 16) & 0xFF) as u8,
                alpha: 255,
            };
            unsafe { FT_Palette_Set_Foreground_Color(face_ptr(face), c) };
            self.cache.clear();
        }
    }

    /// Glyph name in the font (post table, CFF or Type 1 charset).
    pub fn glyph_name(&self, gid: u32) -> Option<String> {
        let Source::Ft { face, .. } = &self.source else { return None };
        if !face.has_glyph_names() {
            return None;
        }
        let mut buf = [0 as c_char; 128];
        let r = unsafe { FT_Get_Glyph_Name(face_ptr(face), gid, buf.as_mut_ptr(), buf.len() as u32) };
        if r != 0 {
            return None;
        }
        let s = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned();
        (!s.is_empty()).then_some(s)
    }

    /// Glyph index → code point (first one), for search by glyph name.
    pub fn find_glyph_name(&self, name: &str) -> Option<u32> {
        let Source::Ft { face, .. } = &self.source else { return None };
        if !face.has_glyph_names() {
            return None;
        }
        (0..self.num_glyphs).find(|&g| self.glyph_name(g).as_deref() == Some(name))
    }

    /// The outline of a glyph, font units, at the axis values set: its
    /// points as the font has them and its advance. None: a bitmap font or
    /// a glyph that is not an outline.
    pub fn outline(&self, gid: u32) -> Option<crate::outline::Outline> {
        let Source::Ft { face, scalable: true, .. } = &self.source else { return None };
        face.load_glyph(gid, freetype::face::LoadFlag::NO_SCALE | freetype::face::LoadFlag::NO_HINTING | freetype::face::LoadFlag::NO_BITMAP).ok()?;
        let slot = face.glyph();
        let advance = slot.metrics().horiAdvance as f32;
        let mut out = crate::outline::Outline { contours: Vec::new(), advance, image_box: None };
        let Some(o) = slot.outline() else { return Some(out) };
        let (pts, tags) = (o.points(), o.tags());
        let mut start = 0usize;
        for &end in o.contours() {
            let end = (end as usize).min(pts.len().saturating_sub(1));
            if end + 1 < start {
                break;
            }
            out.contours.push(
                (start..=end)
                    .map(|i| {
                        let t = tags[i] as u8;
                        crate::outline::Pt { x: pts[i].x as f32, y: pts[i].y as f32, on: t & 1 != 0, cubic: t & 1 == 0 && t & 2 != 0 }
                    })
                    .collect(),
            );
            start = end + 1;
        }
        Some(out)
    }

    /// Advance width of a glyph in font units.
    pub fn advance(&mut self, gid: u32) -> Option<i32> {
        match &self.source {
            Source::Ft { face, scalable: true, .. } => {
                face.load_glyph(gid, freetype::face::LoadFlag::NO_SCALE).ok()?;
                Some(face.glyph().metrics().horiAdvance as i32)
            }
            _ => self.render(gid, 0).map(|b| b.advance),
        }
    }

    /// A colour bitmap glyph (CBDT, sbix) at the largest strike of the
    /// font, not rescaled, and the pixels per em of that strike. None: the
    /// glyph is not a colour bitmap.
    pub fn strike(&mut self, gid: u32) -> Option<(Rc<Bitmap>, u32)> {
        self.strike_near(gid, None)
    }

    /// As `strike`, the strike nearest to `ppem` pixels per em (None: the largest).
    pub fn strike_near(&mut self, gid: u32, ppem: Option<u32>) -> Option<(Rc<Bitmap>, u32)> {
        let Source::Ft { face, scalable: false, has_color: true, .. } = &self.source else { return None };
        if self.color.as_ref().is_some_and(|c| c.handles(gid)) {
            return None;
        }
        let sizes = strike_sizes(face);
        let ppem = match ppem {
            Some(want) => sizes.iter().copied().min_by_key(|&p| (p as i64 - want as i64).abs())?,
            None => sizes.iter().copied().max()?,
        };
        let b = self.render(gid, ppem)?;
        (!b.bgra.is_empty()).then_some((b, ppem))
    }

    /// The glyph as an SVG file: font units, the box from the left side
    /// bearing (or 0) to the advance and from the ascender to the descender
    /// (wider when the drawing is larger); colour glyphs in their colours
    /// (currentColor black). None: a bitmap glyph (no vector drawing).
    pub fn glyph_svg(&mut self, gid: u32) -> Option<String> {
        let upem = self.metrics.upem.max(1) as f32;
        let fmt = |v: f32| {
            let v = (v * 100.0).round() / 100.0;
            if v == v.trunc() { format!("{}", v as i64) } else { format!("{v}") }
        };
        let color = self.color.as_ref().filter(|c| c.handles(gid)).and_then(|c| c.export_svg(gid, 0));
        let color = color.or_else(|| self.sfnt.as_ref().and_then(|(d, i)| crate::color::colr_v0_export_svg(d, *i, gid, 0)));
        let (body, bounds, advance) = match color {
            Some(elem) => {
                let probe = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">{elem}</svg>"#);
                let bounds = crate::color::svg_bounds(&probe, upem);
                let adv = self.outline(gid).map(|o| o.advance).or_else(|| self.advance(gid).map(|a| a as f32)).unwrap_or(upem);
                (elem, bounds, adv)
            }
            None => {
                if self.is_bitmap() || matches!(&self.source, Source::Ft { scalable: false, .. }) {
                    return None;
                }
                let o = self.outline(gid)?;
                let mut path = o.path();
                path.apply_affine(kurbo::Affine::FLIP_Y);
                let bounds = (!o.contours.is_empty()).then(|| {
                    let b = kurbo::Shape::bounding_box(&path);
                    (b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32)
                });
                let d = path.to_svg();
                (if d.is_empty() { String::new() } else { format!(r#"<path d="{d}"/>"#) }, bounds, o.advance)
            }
        };
        let m = self.metrics;
        let (mut x0, mut y0, mut x1, mut y1) = (0f32, -(m.ascender as f32), advance.max(0.0), -(m.descender as f32));
        if let Some((l, t, r, b)) = bounds {
            (x0, y0, x1, y1) = (x0.min(l).floor(), y0.min(t).floor(), x1.max(r).ceil(), y1.max(b).ceil());
        }
        let (w, h) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
        Some(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\">\n{body}\n</svg>\n",
            fmt(x0),
            fmt(y0),
            fmt(w),
            fmt(h),
            fmt(w),
            fmt(h)
        ))
    }

    /// The glyph as a PNG picture on a transparent background, about
    /// `size` pixels from the ascender to the descender (more when the
    /// glyph goes beyond them; colour bitmaps: their strike nearest to it;
    /// bitmap fonts: their own size), the box as in `glyph_svg`; black,
    /// colour glyphs in their colours.
    pub fn glyph_png(&mut self, gid: u32, size: u32) -> Option<Vec<u8>> {
        let old = self.fg_color;
        self.set_foreground(0);
        let upem = self.metrics.upem.max(1) as f32;
        let span = (self.metrics.ascender - self.metrics.descender).max(1) as f32;
        let em_px = ((size.max(1) as f32 * upem / span).round() as u32).max(1);
        let drawn = if let Some((b, ppem)) = self.strike_near(gid, Some(em_px)) {
            Some((b, ppem as f32 / upem))
        } else if self.is_bitmap() {
            self.render(gid, 0).map(|b| (b, 1.0))
        } else {
            self.render(gid, em_px.max(1)).map(|b| (b, em_px.max(1) as f32 / upem))
        };
        self.set_foreground(old);
        let (b, k) = drawn?;
        let m = self.metrics;
        let (asc, desc) = ((m.ascender as f32 * k).round() as i32, (m.descender as f32 * k).round() as i32);
        let left = 0.min(b.left);
        let right = b.advance.max(b.left + b.w as i32).max(left + 1);
        let top = asc.max(b.top);
        let bottom = desc.min(b.top - b.h as i32).min(top - 1);
        let (w, h) = ((right - left) as usize, (top - bottom) as usize);
        if w == 0 || h == 0 || w > 16384 || h > 16384 {
            return None;
        }
        let mut rgba = vec![0u8; w * h * 4];
        let (ox, oy) = ((b.left - left) as usize, (top - b.top) as usize);
        for y in 0..b.h {
            for x in 0..b.w {
                let o = ((oy + y) * w + ox + x) * 4;
                if !b.bgra.is_empty() {
                    let s = (y * b.w + x) * 4;
                    rgba[o..o + 4].copy_from_slice(&[b.bgra[s + 2], b.bgra[s + 1], b.bgra[s], b.bgra[s + 3]]);
                } else {
                    rgba[o + 3] = b.alpha[y * b.w + x];
                }
            }
        }
        let size = tiny_skia::IntSize::from_wh(w as u32, h as u32)?;
        tiny_skia::Pixmap::from_vec(rgba, size)?.encode_png().ok()
    }

    /// Bitmap fonts: how many whole times the strike is enlarged to come
    /// closest to `px` pixels per line (at least 1: never smaller).
    pub fn bitmap_zoom(&self, px: i32) -> i32 {
        let h = (self.metrics.ascender - self.metrics.descender).max(1);
        ((px as f32 / h as f32).round() as i32).max(1)
    }

    /// A glyph of a bitmap font enlarged `z` whole times (each pixel a
    /// z×z square: the pixels stay sharp).
    pub fn render_zoom(&mut self, gid: u32, z: i32) -> Option<Rc<Bitmap>> {
        let b = self.render(gid, 0)?;
        if z <= 1 {
            return Some(b);
        }
        let key = (gid, 0x8000_0000 | z as u32);
        if let Some(c) = self.cache.get(&key) {
            return c.clone();
        }
        let zu = z as usize;
        let (w, h) = (b.w * zu, b.h * zu);
        let mut alpha = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                alpha[y * w + x] = b.alpha[(y / zu) * b.w + x / zu];
            }
        }
        let mut bgra = Vec::new();
        if !b.bgra.is_empty() {
            bgra = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let s = ((y / zu) * b.w + x / zu) * 4;
                    bgra[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&b.bgra[s..s + 4]);
                }
            }
        }
        let out = Some(Rc::new(Bitmap { w, h, left: b.left * z, top: b.top * z, advance: b.advance * z, alpha, bgra }));
        self.cache.insert(key, out.clone());
        out
    }

    /// The glyph drawn with an em of `px` pixels (pixel bitmap fonts: own size, `px` ignored).
    pub fn render(&mut self, gid: u32, px: u32) -> Option<Rc<Bitmap>> {
        let key = (gid, if self.is_bitmap() { 0 } else { px.max(1) });
        if let Some(b) = self.cache.get(&key) {
            return b.clone();
        }
        let b = match &self.source {
            Source::Ft { face, scalable, .. } if self.color.as_ref().is_some_and(|c| c.handles(gid)) => {
                let color = self.color.as_ref().and_then(|c| c.render(gid, key.1, self.fg_color));
                match color {
                    Some(img) => {
                        let alpha = img.bgra.chunks_exact(4).map(|p| p[3]).collect();
                        Some(Bitmap { w: img.w, h: img.h, left: img.left, top: img.top, advance: ft_advance(face, gid, key.1), alpha, bgra: img.bgra })
                    }
                    // Not drawn in colour: the plain outline, so the cell is not empty.
                    None => render_ft(face, *scalable, false, gid, key.1),
                }
            }
            Source::Ft { face, scalable, has_color, .. } => render_ft(face, *scalable, *has_color, gid, key.1),
            Source::Nfnt(n) => n.glyph(gid as u16).map(|(w, h, px, adv)| Bitmap {
                w,
                h,
                left: 0,
                top: n.ascent as i32,
                advance: adv,
                alpha: px.into_iter().map(|v| v * 255).collect(),
                bgra: Vec::new(),
            }),
            Source::None => None,
        }
        .map(Rc::new);
        if self.cache.len() > 4000 {
            self.cache.clear();
        }
        self.cache.insert(key, b.clone());
        b
    }
}

/// Choose coherent vertical metrics across `hhea`, `OS/2` (Typo and Win) and `head`.
/// Handles common real-world font inconsistencies:
/// 1. `OS/2.fsSelection` bit 7 (`USE_TYPO_METRICS`) → prefer `sTypoAscender`/`sTypoDescender`.
/// 2. `hhea.ascender < cap_height` (e.g. Rockwell.ttc: hhea=1391 < sCapHeight=1507,
///    while sTypoAscender=1548) → switch to `OS/2` Typo, or `usWinAscent`, or at least `cap_height`.
/// 3. Positive descender sign bugs (`sTypoDescender > 0` or `hhea.descender > 0`) → negate.
/// 4. Zero/degenerate `hhea` metrics → fall back to `OS/2` Typo → `OS/2` Win → `head` bbox → 80%/−20%.
pub fn resolve_metrics(
    upem: i32,
    hhea: (i32, i32),
    typo: Option<(i32, i32, bool)>,
    win: Option<(i32, i32)>,
    bbox: Option<(i32, i32)>,
    cap_height: Option<i32>,
    x_height: Option<i32>,
) -> Metrics {
    let upem = upem.max(1);
    let norm_desc = |d: i32| if d > 0 { -d } else { d };
    let hhea = (hhea.0, norm_desc(hhea.1));
    let typo_norm = typo.map(|(a, d, flag)| (a, norm_desc(d), flag));
    let cap = cap_height.unwrap_or(0);

    let valid_pair = |(a, d): (i32, i32)| a > 0 && a - d > 0;

    let (mut asc, mut desc) = match typo_norm {
        // Respect USE_TYPO_METRICS when typo metrics are sensible.
        Some((ta, td, true)) if valid_pair((ta, td)) && ta >= cap => (ta, td),
        // Prefer typo metrics if hhea.ascender is smaller than cap height (e.g. Rockwell)
        // or hhea is missing/degenerate, and typo ascender is better.
        Some((ta, td, _)) if valid_pair((ta, td)) && (!valid_pair(hhea) || (cap > 0 && hhea.0 < cap && ta > hhea.0)) => {
            (ta, td)
        }
        _ if valid_pair(hhea) => hhea,
        Some((ta, td, _)) if valid_pair((ta, td)) => (ta, td),
        _ => (0, 0),
    };

    // Still missing or ascender still below cap height: try OS/2 Win metrics if reasonable.
    if (!valid_pair((asc, desc)) || (cap > 0 && asc < cap)) && let Some((wa, wd)) = win {
        let wd = -wd.abs();
        if wa > asc && wa <= upem * 2 {
            asc = wa;
            if desc == 0 && wd < 0 {
                desc = wd;
            }
        }
    }
    // Fall back to head bbox if still degenerate.
    if !valid_pair((asc, desc)) && let Some((ymax, ymin)) = bbox {
        if ymax > 0 && ymax - ymin > 0 {
            asc = ymax;
            desc = norm_desc(ymin);
        }
    }
    // Guarantee non-zero span and ascender >= cap_height.
    if !valid_pair((asc, desc)) {
        asc = upem * 4 / 5;
        desc = -(upem / 5);
    }
    if cap > 0 && asc < cap {
        asc = cap;
    }
    // If descender is 0 while hhea/win/bbox clearly have a negative descender, adopt it.
    if desc == 0 {
        if hhea.1 < 0 {
            desc = hhea.1;
        } else if let Some((_, wd)) = win && wd > 0 {
            desc = -(wd.min(upem));
        } else if let Some((_, ymin)) = bbox && ymin < 0 {
            desc = ymin.max(-upem);
        }
    }

    Metrics { upem, ascender: asc, descender: desc, cap_height, x_height }
}

/// Pixels per em of the fixed-size strikes.
fn strike_sizes(face: &Face) -> Vec<u32> {
    let raw = face.raw();
    let n = raw.num_fixed_sizes;
    if n <= 0 || raw.available_sizes.is_null() {
        return Vec::new();
    }
    let sizes = unsafe { std::slice::from_raw_parts(raw.available_sizes, n as usize) };
    sizes.iter().map(|s| if (s.y_ppem >> 6) > 0 { (s.y_ppem >> 6) as u32 } else { s.height.max(0) as u32 }).filter(|&p| p > 0).collect()
}

/// Pick the fixed-size strike index closest to `px` (smallest strike >= `px`,
/// or the largest available strike if all are smaller).
fn best_strike(face: &Face, px: u32) -> Option<i32> {
    let raw = face.raw();
    let n = raw.num_fixed_sizes;
    if n <= 0 || raw.available_sizes.is_null() {
        return None;
    }
    let sizes = unsafe { std::slice::from_raw_parts(raw.available_sizes, n as usize) };
    let strike_px = |s: &ffi::FT_Bitmap_Size| {
        let y = (s.y_ppem >> 6) as i32;
        if y > 0 { y } else { s.height as i32 }
    };
    let target = px as i32;
    let mut best_ge: Option<(i32, i32)> = None; // (size, idx)
    let mut best_lt: Option<(i32, i32)> = None;
    for (i, s) in sizes.iter().enumerate() {
        let sp = strike_px(s);
        if sp >= target {
            if best_ge.is_none_or(|(b, _)| sp < b) {
                best_ge = Some((sp, i as i32));
            }
        } else if best_lt.is_none_or(|(b, _)| sp > b) {
            best_lt = Some((sp, i as i32));
        }
    }
    best_ge.or(best_lt).map(|(_, i)| i)
}

/// Rescale a premultiplied BGRA bitmap to `(dw, dh)` using area averaging for
/// downscaling and bilinear filtering for upscaling.
fn scale_bgra(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return Vec::new();
    }
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let mut dst = vec![0u8; dw * dh * 4];
    let sx_ratio = sw as f32 / dw as f32;
    let sy_ratio = sh as f32 / dh as f32;
    let down = sx_ratio > 1.0 || sy_ratio > 1.0;

    if down {
        // Area box filter: crisp, alias-free downscaling of PNG color emoji.
        for dy in 0..dh {
            let y0 = dy as f32 * sy_ratio;
            let y1 = (dy + 1) as f32 * sy_ratio;
            let iy0 = (y0.floor() as usize).min(sh - 1);
            let iy1 = (y1.ceil() as usize).clamp(iy0 + 1, sh);
            for dx in 0..dw {
                let x0 = dx as f32 * sx_ratio;
                let x1 = (dx + 1) as f32 * sx_ratio;
                let ix0 = (x0.floor() as usize).min(sw - 1);
                let ix1 = (x1.ceil() as usize).clamp(ix0 + 1, sw);
                let mut acc = [0.0f32; 4];
                let mut wsum = 0.0f32;
                for sy in iy0..iy1 {
                    let wy = (y1.min((sy + 1) as f32) - y0.max(sy as f32)).max(0.0);
                    for sx in ix0..ix1 {
                        let wx = (x1.min((sx + 1) as f32) - x0.max(sx as f32)).max(0.0);
                        let w = wx * wy;
                        let o = (sy * sw + sx) * 4;
                        for c in 0..4 {
                            acc[c] += src[o + c] as f32 * w;
                        }
                        wsum += w;
                    }
                }
                let o = (dy * dw + dx) * 4;
                if wsum > 0.0 {
                    for c in 0..4 {
                        dst[o + c] = (acc[c] / wsum).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    } else {
        // Bilinear interpolation for upscaling.
        for dy in 0..dh {
            let fy = ((dy as f32 + 0.5) * sy_ratio - 0.5).clamp(0.0, (sh - 1) as f32);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(sh - 1);
            let wy = fy - y0 as f32;
            for dx in 0..dw {
                let fx = ((dx as f32 + 0.5) * sx_ratio - 0.5).clamp(0.0, (sw - 1) as f32);
                let x0 = fx.floor() as usize;
                let x1 = (x0 + 1).min(sw - 1);
                let wx = fx - x0 as f32;
                let p00 = (y0 * sw + x0) * 4;
                let p10 = (y0 * sw + x1) * 4;
                let p01 = (y1 * sw + x0) * 4;
                let p11 = (y1 * sw + x1) * 4;
                let o = (dy * dw + dx) * 4;
                for c in 0..4 {
                    let top = src[p00 + c] as f32 * (1.0 - wx) + src[p10 + c] as f32 * wx;
                    let bot = src[p01 + c] as f32 * (1.0 - wx) + src[p11 + c] as f32 * wx;
                    dst[o + c] = (top * (1.0 - wy) + bot * wy).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    dst
}

const FT_LOAD_NO_SVG: i32 = 1 << 24;

/// Advance in pixels at `px` pixels per em (no image).
fn ft_advance(face: &Face, gid: u32, px: u32) -> i32 {
    use freetype::face::LoadFlag;
    if face.set_pixel_sizes(0, px.max(1)).is_err() {
        return 0;
    }
    if face.load_glyph(gid, LoadFlag::NO_BITMAP | LoadFlag::NO_HINTING | LoadFlag::from_bits_retain(FT_LOAD_NO_SVG)).is_err() {
        return 0;
    }
    (face.glyph().advance().x >> 6) as i32
}

fn render_ft(face: &Face, scalable: bool, has_color: bool, gid: u32, px: u32) -> Option<Bitmap> {
    use freetype::bitmap::PixelMode;
    use freetype::face::LoadFlag;
    if scalable {
        face.set_pixel_sizes(0, px).ok()?;
    } else {
        let strike = best_strike(face, px).unwrap_or(0);
        face.select_size(strike).ok()?;
    }
    let mut flags = LoadFlag::RENDER | LoadFlag::TARGET_NORMAL;
    if has_color {
        // FT_LOAD_NO_SVG (FreeType 2.13.1+, not in freetype-rs): without SVG
        // renderer hooks an OpenType-SVG glyph fails to render; take the
        // glyf / CFF outline instead.
        flags |= LoadFlag::COLOR | LoadFlag::from_bits_retain(FT_LOAD_NO_SVG);
    }
    face.load_glyph(gid, flags).ok()?;
    let slot = face.glyph();
    let bm = slot.bitmap();
    let (w, h, pitch) = (bm.width().max(0) as usize, bm.rows().max(0) as usize, bm.pitch());
    let buf = bm.buffer();
    let mode = bm.pixel_mode().ok()?;
    let mut left = slot.bitmap_left();
    let mut top = slot.bitmap_top();
    let mut advance = (slot.advance().x >> 6) as i32;

    if mode == PixelMode::Bgra {
        let mut bgra = vec![0u8; w * h * 4];
        for y in 0..h {
            let row = if pitch >= 0 { y * pitch as usize } else { (h - 1 - y) * (-pitch) as usize };
            if let Some(src) = buf.get(row..row + w * 4) {
                bgra[y * w * 4..(y + 1) * w * 4].copy_from_slice(src);
            }
        }
        // Color bitmap strikes (CBDT/CBLC, sbix) are returned at their native strike ppem;
        // rescale smoothly to the requested `px` so glyphs fit both cells and preview.
        let actual_ppem = face.size_metrics().map(|sm| sm.y_ppem as i32).unwrap_or(0);
        let (w, h, bgra) = if px > 0 && actual_ppem > 0 && actual_ppem != px as i32 && w > 0 && h > 0 {
            let scale = px as f32 / actual_ppem as f32;
            let dw = ((w as f32 * scale).round() as usize).max(1);
            let dh = ((h as f32 * scale).round() as usize).max(1);
            left = (left as f32 * scale).round() as i32;
            top = (top as f32 * scale).round() as i32;
            advance = (advance as f32 * scale).round() as i32;
            (dw, dh, scale_bgra(&bgra, w, h, dw, dh))
        } else {
            (w, h, bgra)
        };
        let alpha = bgra.chunks_exact(4).map(|p| p[3]).collect();
        return Some(Bitmap { w, h, left, top, advance, alpha, bgra });
    }

    let mut alpha = vec![0u8; w * h];
    for y in 0..h {
        let row = if pitch >= 0 { y * pitch as usize } else { (h - 1 - y) * (-pitch) as usize };
        for x in 0..w {
            alpha[y * w + x] = match mode {
                PixelMode::Gray => *buf.get(row + x).unwrap_or(&0),
                PixelMode::Mono => {
                    if buf.get(row + x / 8).is_some_and(|b| b & (0x80 >> (x % 8)) != 0) { 255 } else { 0 }
                }
                _ => 0,
            };
        }
    }
    Some(Bitmap { w, h, left, top, advance, alpha, bgra: Vec::new() })
}

/// Does a glyph match a Lister search query?
/// Supports character, U+XXXX, &#N;, &#xH;, &entity;, decimal code, #gid,
/// font glyph name and Unicode title name, honoring `match_case` and `whole_words`.
/// With `whole_words = true`, matches only the whole field value (so "L" matches
/// "L" but not "Latin", and "Capital" does not match "Latin Capital Letter L").
pub fn glyph_matches(
    cp: Option<u32>,
    gid: Option<u32>,
    glyph_name: Option<&str>,
    needle: &str,
    match_case: bool,
    whole_words: bool,
) -> bool {
    if needle.is_empty() {
        return false;
    }
    let trimmed = if needle.trim().is_empty() { needle } else { needle.trim() };
    let needle_low = trimmed.to_lowercase();
    let eq_or_has = |hay: &str| -> bool {
        if hay.is_empty() {
            return false;
        }
        if whole_words {
            if match_case { hay == trimmed } else { hay.to_lowercase() == needle_low }
        } else if match_case {
            hay.contains(trimmed)
        } else {
            hay.to_lowercase().contains(&needle_low)
        }
    };

    // 1. Direct code notations: U+XXXX, &#xH;, &#N;, #gid.
    let mut chars = needle.chars();
    let single_char = match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    };
    if let Some(c) = single_char {
        if let Some(code) = cp.and_then(char::from_u32) {
            let hit = if match_case { code == c } else { code.to_lowercase().eq(c.to_lowercase()) };
            if hit {
                return true;
            }
        }
    } else if let Some(h) = trimmed.strip_prefix("U+").or_else(|| trimmed.strip_prefix("u+")) {
        if let Ok(target) = u32::from_str_radix(h, 16) {
            if cp == Some(target) {
                return true;
            }
        }
    } else if let Some(h) = trimmed.strip_prefix("&#x").or_else(|| trimmed.strip_prefix("&#X")) {
        if let Ok(target) = u32::from_str_radix(h.trim_end_matches(';'), 16) {
            if cp == Some(target) {
                return true;
            }
        }
    } else if let Some(n) = trimmed.strip_prefix("&#") {
        if let Ok(target) = n.trim_end_matches(';').parse::<u32>() {
            if cp == Some(target) {
                return true;
            }
        }
    } else if let Some(n) = trimmed.strip_prefix('#') {
        if let Ok(target) = n.parse::<u32>() {
            if gid == Some(target) {
                return true;
            }
        }
    }

    // 2. Glyph name in the font (NAME).
    if let Some(gn) = glyph_name && eq_or_has(gn) {
        return true;
    }

    // 3. Unicode name, UTF-8 code, HTML reference, decimal code.
    if let Some(c) = cp {
        let u = crate::unicode::ucd();
        if let Some(uname) = u.title_name(c) {
            // When searching for a single character with Case sensitive ON, avoid
            // matching a lowercase character solely because its Unicode title name
            // capitalizes the letter at the end (e.g. "R" must not match 'r' via
            // "Latin Small Letter R").
            let skip_single_case = match_case
                && single_char.is_some_and(|ch| ch.is_alphabetic())
                && char::from_u32(c).is_some_and(|ch| ch.is_lowercase() != single_char.unwrap().is_lowercase());
            if !skip_single_case && eq_or_has(&uname) {
                return true;
            }
        }
        let ucode = format!("U+{c:04X}");
        if eq_or_has(&ucode) {
            return true;
        }
        let html = u.html(c);
        if eq_or_has(&html) {
            return true;
        }
        let dec = c.to_string();
        if eq_or_has(&dec) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dejavu_glyphs() {
        let p = std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf");
        if !p.exists() {
            return;
        }
        let f = crate::font::load(p).unwrap();
        let mut g = Glyphs::of(&f, 0);
        assert_eq!(g.num_glyphs, 6253);
        assert_eq!(g.metrics.upem, 2048);
        let a = g.gid('A' as u32).unwrap();
        assert_eq!(g.glyph_name(a).as_deref(), Some("A"));
        let b = g.render(a, 48).unwrap();
        assert!(b.w > 20 && b.h > 30 && b.alpha.iter().any(|&v| v == 255));
        assert!(g.metrics.cap_height.is_some() && g.metrics.x_height.is_some());
        assert_eq!(g.find_glyph_name("A"), Some(a));
        assert!(g.cmap.len() + g.unencoded.len() >= g.num_glyphs as usize - 1);
    }

    #[test]
    fn dejavu_svg_and_png() {
        let p = std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf");
        if !p.exists() {
            return;
        }
        let f = crate::font::load(p).unwrap();
        let mut g = Glyphs::of(&f, 0);
        let a = g.gid('A' as u32).unwrap();
        let svg = g.glyph_svg(a).unwrap();
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""), "{svg}");
        assert!(svg.contains("<path d=\"M"), "{svg}");
        // The box: the advance (1401) and ascender to descender.
        let m = g.metrics;
        assert!(svg.contains(&format!("viewBox=\"0 {} 1401 {}\"", -m.ascender, m.ascender - m.descender)), "{svg}");
        // A space: no path, the box still there.
        let sp = g.gid(' ' as u32).unwrap();
        assert!(!g.glyph_svg(sp).unwrap().contains("<path"));
        let png = g.glyph_png(a, 256).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        // About 256 px from the ascender to the descender; A stays inside them.
        let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
        assert!((255..=257).contains(&h), "{h}");
        let small = g.glyph_png(a, 16).unwrap();
        assert!((15..=17).contains(&u32::from_be_bytes([small[20], small[21], small[22], small[23]])));
    }

    #[test]
    fn color_emoji_renders_in_color_and_scales() {
        let p = std::path::Path::new("/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf");
        if !p.exists() {
            return;
        }
        let f = crate::font::load(p).unwrap();
        let mut g = Glyphs::of(&f, 0);
        assert!(!g.is_bitmap(), "color bitmap fonts are smoothly rescaled in render()");
        let gid = g.gid(0x1F600).expect("U+1F600 grinning face");
        let small = g.render(gid, 36).expect("render at 36px");
        assert!(!small.bgra.is_empty(), "must produce BGRA color pixels");
        assert!(small.w <= 54 && small.h <= 56, "fits inside 36px cell: {}x{}", small.w, small.h);
        // Must have genuinely coloured pixels (not grayscale R==G==B).
        let colored = small.bgra.chunks_exact(4).any(|p| p[3] > 200 && (p[0] != p[1] || p[1] != p[2]));
        assert!(colored, "emoji must be rendered in color, not grayscale");
        let big = g.render(gid, 128).expect("render at 128px");
        assert!(big.w > small.w * 2 && big.h > small.h * 2);
        // The strike as it is (Noto Color Emoji: 109 px per em); no SVG.
        let (native, ppem) = g.strike(gid).expect("a colour bitmap");
        assert_eq!(ppem, 109);
        assert!(native.w >= 100 && native.w <= 140, "{}", native.w);
        assert!(g.glyph_svg(gid).is_none());
        assert!(g.glyph_png(gid, 512).is_some_and(|p| p.starts_with(b"\x89PNG")));
    }

    #[test]
    fn metrics_resolution_rockwell_and_anomalies() {
        // Rockwell.ttc: hhea.ascender (1391) < sCapHeight (1507), while sTypoAscender (1548) >= 1507.
        let m = resolve_metrics(2048, (1391, -657), Some((1548, -498, false)), Some((2099, 600)), Some((2009, -600)), Some(1507), Some(1051));
        assert_eq!((m.ascender, m.descender), (1548, -498));
        // USE_TYPO_METRICS flag set: prefers OS/2 Typo even when hhea is larger.
        let m = resolve_metrics(1000, (900, -250), Some((800, -200, true)), None, None, Some(700), Some(500));
        assert_eq!((m.ascender, m.descender), (800, -200));
        // Positive descender sign bug normalized to negative.
        let m = resolve_metrics(1000, (800, 200), None, None, None, Some(700), None);
        assert_eq!((m.ascender, m.descender), (800, -200));
        // Degenerate hhea (0, 0) falls back to OS/2 Win.
        let m = resolve_metrics(1000, (0, 0), None, Some((850, 220)), None, Some(700), None);
        assert_eq!((m.ascender, m.descender), (850, -220));
    }

    #[test]
    fn glyph_search_flags() {
        // Case sensitive: R does not match 'r'.
        assert!(glyph_matches(Some('R' as u32), Some(1), Some("R"), "R", true, false));
        assert!(!glyph_matches(Some('r' as u32), Some(2), Some("r"), "R", true, false));
        assert!(!glyph_matches(Some('r' as u32), Some(2), Some("r"), "R", true, true));
        // Whole words ON: "L" matches 'L', not "Latin"; "Capital" does not match "Latin Capital Letter L".
        assert!(glyph_matches(Some('L' as u32), Some(3), Some("L"), "L", false, true));
        assert!(!glyph_matches(Some('A' as u32), Some(4), Some("A"), "L", false, true));
        assert!(!glyph_matches(Some('L' as u32), Some(3), Some("L"), "Capital", false, true));
        // Whole words OFF: "L" matches glyphs with L in name; "Capital" matches "Latin Capital Letter L".
        assert!(glyph_matches(Some('A' as u32), Some(4), Some("A"), "L", false, false));
        assert!(glyph_matches(Some('L' as u32), Some(3), Some("L"), "Capital", false, false));
        // Case sensitive + Whole words OFF: "capital" (lowercase) does not match "Latin Capital Letter L".
        assert!(!glyph_matches(Some('L' as u32), Some(3), Some("L"), "capital", true, false));
        assert!(glyph_matches(Some('L' as u32), Some(3), Some("L"), "Capital", true, false));
        // Codes: U+XXXX, HTML entity, decimal, #gid.
        assert!(glyph_matches(Some(0x004D), Some(5), Some("M"), "U+004D", false, true));
        assert!(glyph_matches(Some(0x00A9), Some(6), Some("copyright"), "&copy;", false, true));
        assert!(glyph_matches(Some(77), Some(5), Some("M"), "77", false, true));
        assert!(glyph_matches(None, Some(42), Some("foo"), "#42", false, true));
    }
}
