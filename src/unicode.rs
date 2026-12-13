//! Unicode data for the Glyphs tab: blocks, character names, HTML character
//! references. Built by tools/gen_unicode.py into data/unicode.z (Unicode
//! 17.0 Character Database, Unicode License V3; WHATWG entities.json,
//! CC BY 4.0). Decompressed on first use. Platform independent.

use std::collections::HashMap;
use std::sync::OnceLock;

const DATA: &[u8] = include_bytes!("../data/unicode.z");

#[derive(Clone, Debug)]
pub struct Block {
    pub start: u32,
    pub end: u32,
    /// Assigned characters in the block (UnicodeData).
    pub assigned: u32,
    pub name: String,
}

pub struct Ucd {
    pub blocks: Vec<Block>,
    names: HashMap<u32, String>,
    ranges: Vec<(u32, u32, String)>,
    hangul: Vec<(u32, u32)>,
    entities: HashMap<u32, String>,
    by_entity: HashMap<String, u32>,
    by_name: OnceLock<HashMap<String, u32>>,
}

pub fn ucd() -> &'static Ucd {
    static UCD: OnceLock<Ucd> = OnceLock::new();
    UCD.get_or_init(|| {
        let text = miniz_oxide::inflate::decompress_to_vec_zlib(DATA).unwrap_or_default();
        parse(&String::from_utf8_lossy(&text))
    })
}

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap_or(0)
}

fn parse(text: &str) -> Ucd {
    let mut u = Ucd {
        blocks: Vec::new(),
        names: HashMap::new(),
        ranges: Vec::new(),
        hangul: Vec::new(),
        entities: HashMap::new(),
        by_entity: HashMap::new(),
        by_name: OnceLock::new(),
    };
    for line in text.lines() {
        let f: Vec<&str> = line.splitn(5, ';').collect();
        match f.as_slice() {
            ["B", a, b, n, name] => {
                u.blocks.push(Block { start: hex(a), end: hex(b), assigned: n.parse().unwrap_or(0), name: name.to_string() })
            }
            ["N", cp, name] => {
                u.names.insert(hex(cp), name.to_string());
            }
            ["R", a, b, prefix] => u.ranges.push((hex(a), hex(b), prefix.to_string())),
            ["H", a, b] => u.hangul.push((hex(a), hex(b))),
            ["E", cp, name] => {
                u.entities.insert(hex(cp), name.to_string());
                u.by_entity.insert(name.to_string(), hex(cp));
            }
            _ => {}
        }
    }
    u
}

const JAMO_L: [&str; 19] = ["G", "GG", "N", "D", "DD", "R", "M", "B", "BB", "S", "SS", "", "J", "JJ", "C", "K", "T", "P", "H"];
const JAMO_V: [&str; 21] = [
    "A", "AE", "YA", "YAE", "EO", "E", "YEO", "YE", "O", "WA", "WAE", "OE", "YO", "U", "WEO", "WE", "WI", "YU", "EU", "YI", "I",
];
const JAMO_T: [&str; 28] = [
    "", "G", "GG", "GS", "N", "NJ", "NH", "D", "L", "LG", "LM", "LB", "LS", "LT", "LP", "LH", "M", "B", "BS", "S", "SS", "NG",
    "J", "C", "K", "T", "P", "H",
];

/// Private use areas: assigned, without names.
pub fn is_private_use(cp: u32) -> bool {
    (0xE000..=0xF8FF).contains(&cp) || (0xF0000..=0xFFFFD).contains(&cp) || (0x100000..=0x10FFFD).contains(&cp)
}

/// Control characters (General Category Cc: U+0000–001F, U+007F–009F).
/// The set is fixed by the Unicode stability policy.
pub fn is_control(cp: u32) -> bool {
    cp < 0x20 || (0x7F..=0x9F).contains(&cp)
}

/// Noncharacters: U+FDD0–FDEF and the last two code points of each plane.
pub fn is_noncharacter(cp: u32) -> bool {
    (0xFDD0..=0xFDEF).contains(&cp) || (cp & 0xFFFE == 0xFFFE && cp <= 0x10FFFF)
}

pub fn is_surrogate(cp: u32) -> bool {
    (0xD800..=0xDFFF).contains(&cp)
}

/// A code point that is not an ordinary character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    Control,
    /// Not assigned yet.
    Reserved,
    Noncharacter,
}

impl Special {
    /// The label of the Unicode charts: "<control>", "<reserved>", "<noncharacter>".
    pub fn label(self) -> &'static str {
        match self {
            Special::Control => "<control>",
            Special::Reserved => "<reserved>",
            Special::Noncharacter => "<noncharacter>",
        }
    }
}

/// Control Pictures symbol for a C0 control or DEL (U+2400–2421), to show a
/// control the font lacks.
pub fn control_picture(cp: u32) -> Option<char> {
    match cp {
        0..=0x1F => char::from_u32(0x2400 + cp),
        0x7F => Some('\u{2421}'),
        _ => None,
    }
}

impl Ucd {
    /// Control, unassigned (reserved) or noncharacter; None for characters,
    /// private use and surrogates.
    pub fn special(&self, cp: u32) -> Option<Special> {
        if is_control(cp) {
            Some(Special::Control)
        } else if is_noncharacter(cp) {
            Some(Special::Noncharacter)
        } else if !is_surrogate(cp) && cp <= 0x10FFFF && !self.is_assigned(cp) {
            Some(Special::Reserved)
        } else {
            None
        }
    }

    /// The Unicode name in capitals ("LATIN CAPITAL LETTER A").
    pub fn name(&self, cp: u32) -> Option<String> {
        if let Some(n) = self.names.get(&cp) {
            return Some(n.clone());
        }
        if self.hangul.iter().any(|&(a, b)| (a..=b).contains(&cp)) {
            let s = cp - 0xAC00;
            let (l, v, t) = (s / (21 * 28), s % (21 * 28) / 28, s % 28);
            return Some(format!("HANGUL SYLLABLE {}{}{}", JAMO_L[l as usize], JAMO_V[v as usize], JAMO_T[t as usize]));
        }
        self.ranges.iter().find(|(a, b, _)| (*a..=*b).contains(&cp)).map(|(_, _, p)| format!("{p}-{cp:04X}"))
    }

    /// The name in title case: "Latin Capital Letter A".
    pub fn title_name(&self, cp: u32) -> Option<String> {
        self.name(cp).map(|n| title_case(&n))
    }

    pub fn is_assigned(&self, cp: u32) -> bool {
        self.names.contains_key(&cp)
            || is_private_use(cp)
            || self.hangul.iter().any(|&(a, b)| (a..=b).contains(&cp))
            || self.ranges.iter().any(|(a, b, _)| (*a..=*b).contains(&cp))
    }

    pub fn block_of(&self, cp: u32) -> Option<usize> {
        let i = self.blocks.partition_point(|b| b.end < cp);
        self.blocks.get(i).filter(|b| b.start <= cp).map(|_| i)
    }

    /// `&amp;` or `&#65;`.
    pub fn html(&self, cp: u32) -> String {
        match self.entities.get(&cp) {
            Some(e) => format!("&{e};"),
            None => format!("&#{cp};"),
        }
    }

    /// Code point by a Unicode name (any case) or an entity name.
    pub fn find_name(&self, s: &str) -> Option<u32> {
        let key = s.trim().to_ascii_uppercase();
        let by_name = self.by_name.get_or_init(|| self.names.iter().map(|(cp, n)| (n.clone(), *cp)).collect());
        if let Some(cp) = by_name.get(&key) {
            return Some(*cp);
        }
        if let Some(rest) = key.strip_prefix("CJK UNIFIED IDEOGRAPH-") {
            return u32::from_str_radix(rest, 16).ok().filter(|&cp| self.name(cp).is_some());
        }
        let ent = s.trim().trim_start_matches('&').trim_end_matches(';');
        self.by_entity.get(ent).copied()
    }
}

/// "LATIN CAPITAL LETTER A" → "Latin Capital Letter A"; hex parts stay.
pub fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            if w.chars().any(|c| c.is_ascii_digit()) && w.contains('-') {
                // "IDEOGRAPH-4E00": keep the code.
                let (a, b) = w.split_once('-').unwrap_or((w, ""));
                format!("{}-{b}", title_word(a))
            } else {
                title_word(w)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn title_word(w: &str) -> String {
    // A word without vowels is an acronym and stays in capitals (CJK, TV).
    if w.len() > 1 && !w.chars().any(|c| "AEIOUY".contains(c)) {
        return w.to_string();
    }
    w.split('-')
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                Some(f) => f.to_uppercase().chain(c.flat_map(|x| x.to_lowercase())).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_loads() {
        let u = ucd();
        assert!(u.blocks.len() > 330, "{}", u.blocks.len());
        assert_eq!(u.blocks[0].name, "Basic Latin");
        assert_eq!(u.blocks[0].assigned, 128);
        assert_eq!(u.title_name(0x41).as_deref(), Some("Latin Capital Letter A"));
        assert_eq!(u.name(0x0D).as_deref(), Some("CARRIAGE RETURN"));
        assert_eq!(u.name(0xAC00).as_deref(), Some("HANGUL SYLLABLE GA"));
        assert_eq!(u.name(0xD7A3).as_deref(), Some("HANGUL SYLLABLE HIH"));
        assert_eq!(u.name(0x4E00).as_deref(), Some("CJK UNIFIED IDEOGRAPH-4E00"));
        assert_eq!(u.html(0x26), "&amp;");
        assert_eq!(u.html(0x41), "&#65;");
        assert_eq!(u.html(0xA9), "&copy;");
        assert_eq!(u.find_name("latin small letter a"), Some(0x61));
        assert_eq!(u.find_name("&copy;"), Some(0xA9));
        assert_eq!(u.block_of(0x3A9).map(|i| u.blocks[i].name.as_str()), Some("Greek and Coptic"));
        assert!(u.is_assigned(0x41) && !u.is_assigned(0x378) && u.is_assigned(0xE000));
        assert_eq!(title_case("CJK UNIFIED IDEOGRAPH-4E00"), "CJK Unified Ideograph-4E00");
    }

    #[test]
    fn special_code_points() {
        let u = ucd();
        assert_eq!(u.special(0x00), Some(Special::Control));
        assert_eq!(u.special(0x7F), Some(Special::Control));
        assert_eq!(u.special(0x9F), Some(Special::Control));
        assert_eq!(u.special(0x20), None);
        // Greek and Coptic: 0378, 0379, 0380–0383, 038B, 038D, 03A2 are reserved.
        let reserved: Vec<u32> = (0x370..=0x3FF).filter(|&c| u.special(c) == Some(Special::Reserved)).collect();
        assert_eq!(reserved, [0x378, 0x379, 0x380, 0x381, 0x382, 0x383, 0x38B, 0x38D, 0x3A2]);
        assert_eq!(u.special(0xFDD0), Some(Special::Noncharacter));
        assert_eq!(u.special(0x1FFFE), Some(Special::Noncharacter));
        assert_eq!(u.special(0xD800), None);
        assert_eq!(u.special(0xE000), None);
        assert_eq!(control_picture(0x0A), Some('\u{240A}'));
        assert_eq!(control_picture(0x7F), Some('\u{2421}'));
        assert_eq!(control_picture(0x85), None);
    }
}
