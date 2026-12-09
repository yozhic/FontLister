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

/// A drawn glyph: 8-bit coverage, `left` / `top` from the pen position on
/// the baseline (top is up), advance in pixels.
#[derive(Clone, Debug, Default)]
pub struct Bitmap {
    pub w: usize,
    pub h: usize,
    pub left: i32,
    pub top: i32,
    pub advance: i32,
    pub alpha: Vec<u8>,
}

/// Font-wide metrics in font units (bitmap fonts: pixels).
#[derive(Clone, Copy, Debug, Default)]
pub struct Metrics {
    pub upem: i32,
    pub ascender: i32,
    pub descender: i32,
    pub cap_height: Option<i32>,
    pub x_height: Option<i32>,
}

enum Source {
    Ft { face: Face, _lib: Library, scalable: bool },
    Nfnt(Nfnt),
    None,
}

pub struct Glyphs {
    /// (code point, glyph index), by code point.
    pub cmap: Vec<(u32, u32)>,
    /// Glyphs not reached by any code point.
    pub unencoded: Vec<u32>,
    pub num_glyphs: u32,
    pub metrics: Metrics,
    /// Why there are no images (vector FON).
    pub no_images: Option<String>,
    source: Source,
    cache: HashMap<(u32, u32), Option<Rc<Bitmap>>>,
}

unsafe extern "C" {
    fn FT_Get_Glyph_Name(face: ffi::FT_Face, index: u32, buffer: *mut c_char, size: u32) -> ffi::FT_Error;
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
            num_glyphs: 0,
            metrics: Metrics::default(),
            no_images: Some(why.to_string()),
            source: Source::None,
            cache: HashMap::new(),
        };
        let (data, ft_index): (Rc<Vec<u8>>, isize) = match &file.faces {
            Faces::Sfnt { data, .. } => (Rc::new(data.clone()), index as isize),
            Faces::Many { fonts, .. } => match fonts.get(index) {
                Some(f) => (Rc::new(f.clone()), 0),
                None => return empty("no face"),
            },
            Faces::Legacy { faces, .. } => {
                let Some(f) = faces.get(index) else { return empty("no face") };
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

    fn from_freetype(data: Rc<Vec<u8>>, index: isize) -> Result<Glyphs, String> {
        let lib = Library::init().map_err(|e| e.to_string())?;
        let face = lib.new_memory_face(data, index).map_err(|e| e.to_string())?;
        let fp = face_ptr(&face);
        let num_glyphs = face.num_glyphs().max(0) as u32;
        // Unicode map if there is one; else the first map as it is (symbol fonts).
        unsafe {
            if ffi::FT_Select_Charmap(fp, ffi::FT_ENCODING_UNICODE) != 0 && (*fp).num_charmaps > 0 {
                ffi::FT_Set_Charmap(fp, *(*fp).charmaps);
            }
        }
        let mut cmap = Vec::new();
        unsafe {
            let mut gid: ffi::FT_UInt = 0;
            let mut code = ffi::FT_Get_First_Char(fp, &mut gid);
            while gid != 0 && cmap.len() < 0x110000 {
                cmap.push((code as u32, gid));
                code = ffi::FT_Get_Next_Char(fp, code, &mut gid);
            }
        }
        cmap.sort_unstable();
        let mut used = vec![false; num_glyphs as usize];
        for &(_, g) in &cmap {
            if let Some(u) = used.get_mut(g as usize) {
                *u = true;
            }
        }
        let unencoded = (0..num_glyphs).filter(|&g| !used[g as usize]).collect();
        let scalable = face.is_scalable();
        let mut metrics = Metrics {
            upem: face.em_size() as i32,
            ascender: face.ascender() as i32,
            descender: face.descender() as i32,
            ..Default::default()
        };
        // OS/2 cap and x heights (version 2 and later); else measured on H and x.
        unsafe {
            let os2 = ffi::FT_Get_Sfnt_Table(fp, ffi::FT_SFNT_OS2) as *const ffi::TT_OS2;
            if !os2.is_null() && (*os2).version >= 2 {
                if (*os2).sCapHeight > 0 {
                    metrics.cap_height = Some((*os2).sCapHeight as i32);
                }
                if (*os2).sxHeight > 0 {
                    metrics.x_height = Some((*os2).sxHeight as i32);
                }
            }
        }
        let mut g = Glyphs {
            cmap,
            unencoded,
            num_glyphs,
            metrics,
            no_images: None,
            source: Source::Ft { face, _lib: lib, scalable },
            cache: HashMap::new(),
        };
        if scalable {
            if g.metrics.cap_height.is_none() {
                g.metrics.cap_height = g.measure_top('H');
            }
            if g.metrics.x_height.is_none() {
                g.metrics.x_height = g.measure_top('x');
            }
        } else if let Source::Ft { face, .. } = &g.source {
            // Bitmap font: metrics in pixels of the first strike.
            let _ = face.select_size(0);
            if let Some(sm) = face.size_metrics() {
                g.metrics = Metrics {
                    upem: (sm.y_ppem as i32).max(1),
                    ascender: (sm.ascender >> 6) as i32,
                    descender: (sm.descender >> 6) as i32,
                    cap_height: None,
                    x_height: None,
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
            cmap,
            unencoded: Vec::new(),
            metrics,
            no_images: None,
            source: Source::Nfnt(n),
            cache: HashMap::new(),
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

    /// Bitmap fonts are drawn at their own size and scaled by the caller.
    pub fn is_bitmap(&self) -> bool {
        match &self.source {
            Source::Ft { scalable, .. } => !scalable,
            Source::Nfnt(_) => true,
            Source::None => false,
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

    /// The glyph drawn with an em of `px` pixels (bitmap fonts: own size, `px` ignored).
    pub fn render(&mut self, gid: u32, px: u32) -> Option<Rc<Bitmap>> {
        let key = (gid, if self.is_bitmap() { 0 } else { px.max(1) });
        if let Some(b) = self.cache.get(&key) {
            return b.clone();
        }
        let b = match &self.source {
            Source::Ft { face, scalable, .. } => render_ft(face, *scalable, gid, key.1),
            Source::Nfnt(n) => n.glyph(gid as u16).map(|(w, h, px, adv)| Bitmap {
                w,
                h,
                left: 0,
                top: n.ascent as i32,
                advance: adv,
                alpha: px.into_iter().map(|v| v * 255).collect(),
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

fn render_ft(face: &Face, scalable: bool, gid: u32, px: u32) -> Option<Bitmap> {
    use freetype::bitmap::PixelMode;
    use freetype::face::LoadFlag;
    if scalable {
        face.set_pixel_sizes(0, px).ok()?;
    } else {
        face.select_size(0).ok()?;
    }
    face.load_glyph(gid, LoadFlag::RENDER | LoadFlag::TARGET_NORMAL).ok()?;
    let slot = face.glyph();
    let bm = slot.bitmap();
    let (w, h, pitch) = (bm.width().max(0) as usize, bm.rows().max(0) as usize, bm.pitch());
    let buf = bm.buffer();
    let mode = bm.pixel_mode().ok()?;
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
    Some(Bitmap { w, h, left: slot.bitmap_left(), top: slot.bitmap_top(), advance: (slot.advance().x >> 6) as i32, alpha })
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
}
