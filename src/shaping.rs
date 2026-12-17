//! Text shaping for the Coverage checks: harfrust (MIT, a Rust port of
//! HarfBuzz) with the features Hyperglot shapes with. Platform independent.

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

pub struct FontShaper {
    font: Font,
    features: Vec<Feature>,
    /// The checks shape the same strings for many languages.
    cache: RefCell<HashMap<String, Rc<Vec<Glyph>>>>,
}

impl FontShaper {
    /// An OpenType font (sfnt data, face `index`); None for other data.
    pub fn new(data: Vec<u8>, index: u32) -> Option<FontShaper> {
        let font = Font::new(data, index)?;
        let features = FEATURES.iter().map(|(t, v)| Feature::new(Tag::new(t), *v, ..)).collect();
        Some(FontShaper { font, features, cache: RefCell::new(HashMap::new()) })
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
