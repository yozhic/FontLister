//! Text shaping: harfrust (MIT, a Rust port of HarfBuzz). The Coverage
//! checks shape with the features Hyperglot shapes with; the Specimen and
//! Typetester tabs as applications do, the Typetester with the features the user
//! turns on and off. Platform independent.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use harfrust::{Buffer, Feature, ShapeOptions, ShaperFont, Tag};
use read_fonts::model::Font;

use crate::coverage::{Glyph, Shaper};

/// What Hyperglot turns on and off (hyperglot/shaper.py); the rest as
/// HarfBuzz does by default.
const FEATURES: [(&[u8; 4], u32); 12] = [
    (b"kern", 1),
    (b"mark", 1),
    (b"mkmk", 1),
    (b"ccmp", 1),
    (b"abvm", 1),
    (b"blwm", 1),
    (b"dist", 1),
    (b"liga", 0),
    (b"rlig", 0),
    (b"rclt", 0),
    (b"calt", 0),
    (b"salt", 0),
];

/// Features HarfBuzz applies without being asked (horizontal text): the
/// required ones, kerning, standard and contextual ligatures and
/// alternates, the forms of Arabic, Indic, Hangul … scripts. A Typetester switch
/// of such a feature starts on; of every other one, off.
const ON_BY_DEFAULT: &[&str] = &[
    "abvf", "abvm", "abvs", "akhn", "blwf", "blwm", "blws", "calt", "ccmp", "cfar", "cjct", "clig", "curs", "dist", "fin2", "fin3", "fina", "half", "haln",
    "init", "isol", "kern", "liga", "ljmo", "locl", "ltra", "ltrm", "mark", "med2", "medi", "mkmk", "mset", "nukt", "pref", "pres", "pstf", "psts", "rclt",
    "rkrf", "rlig", "rphf", "rtla", "rtlm", "rvrn", "stch", "tjmo", "vatu", "vjmo",
];

pub fn on_by_default(tag: &str) -> bool {
    ON_BY_DEFAULT.contains(&tag)
}

/// What to ask of the shaper for switches (tag, on): only the features
/// whose switch differs from what HarfBuzz does by default.
pub fn feature_values(switches: &[(String, bool)]) -> Vec<(String, u32)> {
    switches.iter().filter(|(t, on)| *on != on_by_default(t)).map(|(t, on)| (t.clone(), *on as u32)).collect()
}

pub struct FontShaper {
    font: Font,
    features: Vec<Feature>,
    /// The checks shape the same strings for many languages.
    cache: RefCell<HashMap<String, Rc<Vec<Glyph>>>>,
    /// The font at the axis values of the last `shape_text`.
    varied: RefCell<Option<(Vec<(String, f32)>, Font)>>,
}

/// A glyph of shaped text, font units: its number, the cluster (byte
/// offset in the text), the advance and the offsets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub id: u32,
    pub cluster: u32,
    pub advance: i32,
    pub dx: i32,
    pub dy: i32,
}

impl FontShaper {
    /// An OpenType font (sfnt data, face `index`); None for other data.
    pub fn new(data: Vec<u8>, index: u32) -> Option<FontShaper> {
        let font = Font::new(data, index)?;
        let features = FEATURES.iter().map(|(t, v)| Feature::new(Tag::new(t), *v, ..)).collect();
        Some(FontShaper { font, features, cache: RefCell::new(HashMap::new()), varied: RefCell::new(None) })
    }

    pub fn units_per_em(&self) -> i32 {
        ShaperFont::new(&self.font).units_per_em() as i32
    }

    /// Text shaped as an application shapes it (the default features of
    /// HarfBuzz: kerning, ligatures …) with `features` turned on (1) or off
    /// (0), at these axis values of a variable font. Glyphs in visual order
    /// (right-to-left text reversed).
    pub fn shape_text(&self, text: &str, axes: &[(String, f32)], features: &[(String, u32)]) -> Vec<Placed> {
        let mut varied = self.varied.borrow_mut();
        if axes.is_empty() {
            *varied = None;
        } else if varied.as_ref().is_none_or(|(v, _)| v.as_slice() != axes) {
            let f = self.font.instance_builder().variations(axes.iter().map(|(t, v)| (t.as_str(), *v))).build();
            *varied = Some((axes.to_vec(), f));
        }
        let font = varied.as_ref().map_or(&self.font, |(_, f)| f);
        let sf = ShaperFont::new(font);
        let mut b = Buffer::new();
        b.push_str(text);
        b.guess_segment_properties();
        let tag = |t: &str| {
            let mut b = [b' '; 4];
            for (d, c) in b.iter_mut().zip(t.bytes()) {
                *d = c;
            }
            Tag::new(&b)
        };
        let features: Vec<Feature> = features.iter().map(|(t, v)| Feature::new(tag(t), *v, ..)).collect();
        if harfrust::shape(&sf, &mut b, ShapeOptions::new().features(&features)).is_err() {
            return Vec::new();
        }
        b.glyph_infos()
            .iter()
            .zip(b.glyph_positions())
            .map(|(i, p)| Placed { id: i.glyph_id, cluster: i.cluster, advance: p.x_advance, dx: p.x_offset, dy: p.y_offset })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches() {
        assert!(ON_BY_DEFAULT.windows(2).all(|w| w[0] < w[1]), "sorted");
        let sw = [("liga".to_string(), true), ("kern".into(), false), ("ss01".into(), true), ("smcp".into(), false)];
        assert_eq!(feature_values(&sw), [("kern".to_string(), 0), ("ss01".into(), 1)]);
    }
}

impl Shaper for FontShaper {
    fn shape(&self, text: &str) -> Rc<Vec<Glyph>> {
        if let Some(g) = self.cache.borrow().get(text) {
            return g.clone();
        }
        let sf = ShaperFont::new(&self.font);
        let mut b = Buffer::new();
        b.push_str(text);
        b.guess_segment_properties();
        let out = match harfrust::shape(&sf, &mut b, ShapeOptions::new().features(&self.features)) {
            Ok(()) => b.glyph_infos().iter().zip(b.glyph_positions()).map(|(i, p)| Glyph { id: i.glyph_id, dx: p.x_offset, dy: p.y_offset }).collect(),
            // Nothing shaped counts as the missing glyph.
            Err(_) => vec![Glyph { id: 0, dx: 0, dy: 0 }],
        };
        let out = Rc::new(out);
        self.cache.borrow_mut().insert(text.to_string(), out.clone());
        out
    }

    fn glyph(&self, c: u32) -> Option<u32> {
        ShaperFont::new(&self.font).nominal_glyph(c).map(|g| g.to_u32()).filter(|&g| g != 0)
    }
}
