//! Printer Font Metrics (.pfm): the Windows half of a Type 1 font.
//! Layout: Adobe Technical Note #5178 "Building PFM Files for PostScript-
//! Language CJK Fonts" and the Windows 3.1 DDK (PFMHEADER + PFMEXTENSION).

use super::be::Le;
use super::labels;

#[derive(Clone, Debug, Default)]
pub struct Pfm {
    pub version: u16,
    pub size: u32,
    pub copyright: String,
    pub points: u16,
    pub ascent: u16,
    pub italic: bool,
    pub weight: u16,
    pub charset: u8,
    pub pitch_and_family: u8,
    pub avg_width: u16,
    pub max_width: u16,
    pub first_char: u8,
    pub last_char: u8,
    pub device: String,
    pub face: String,
    pub postscript_name: String,
    pub kern_pairs: u16,
}

pub fn looks_like(data: &[u8]) -> bool {
    looks_like_len(data, data.len())
}

/// `data` = start of the file, `file_len` = its size.
pub fn looks_like_len(data: &[u8], file_len: usize) -> bool {
    let l = Le(data);
    file_len >= 147 && l.u16(0) == Some(0x0100) && l.u32(2).is_some_and(|s| s as usize <= file_len + 16 && s >= 117)
}

pub fn parse(data: &[u8]) -> Option<Pfm> {
    if !looks_like(data) {
        return None;
    }
    let l = Le(data);
    let s = |off: Option<u32>| off.filter(|&o| o != 0).and_then(|o| l.cstr(o as usize, 256)).unwrap_or_default();
    let kern_off = l.u32(131).filter(|&o| o != 0);
    Some(Pfm {
        version: l.u16(0)?,
        size: l.u32(2)?,
        copyright: l.cstr(6, 60)?,
        points: l.u16(68)?,
        ascent: l.u16(74)?,
        italic: l.u8(80)? != 0,
        weight: l.u16(83)?,
        charset: l.u8(85)?,
        pitch_and_family: l.u8(90)?,
        avg_width: l.u16(91)?,
        max_width: l.u16(93)?,
        first_char: l.u8(95)?,
        last_char: l.u8(96)?,
        device: s(l.u32(101)),
        face: s(l.u32(105)),
        postscript_name: s(l.u32(139)),
        kern_pairs: kern_off.and_then(|o| l.u16(o as usize)).unwrap_or(0),
    })
}

impl Pfm {
    /// Style from the weight and the italic flag, as Windows names it.
    pub fn style(&self) -> String {
        labels::style_from(self.weight, self.italic)
    }

    /// Rows for Tech Specs.
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        vec![
            ("dfVersion", format!("{:#06X}", self.version)),
            ("dfSize", self.size.to_string()),
            ("dfCopyright", self.copyright.clone()),
            ("dfPoints", self.points.to_string()),
            ("dfAscent", self.ascent.to_string()),
            ("dfItalic", self.italic.to_string()),
            ("dfWeight", format!("{} {}", self.weight, labels::weight_class(self.weight))),
            ("dfCharSet", format!("{} {}", self.charset, labels::charset(self.charset))),
            ("dfPitchAndFamily", format!("{:#04X}", self.pitch_and_family)),
            ("dfAvgWidth", self.avg_width.to_string()),
            ("dfMaxWidth", self.max_width.to_string()),
            ("dfFirstChar, dfLastChar", format!("{}, {}", self.first_char, self.last_char)),
            ("Device", self.device.clone()),
            ("Windows face name", self.face.clone()),
            ("PostScript name", self.postscript_name.clone()),
            ("Kerning pairs", self.kern_pairs.to_string()),
        ]
    }
}

#[cfg(test)]
pub fn build(face: &str, ps: &str) -> Vec<u8> {
    let mut d = vec![0u8; 147];
    d[0..2].copy_from_slice(&0x0100u16.to_le_bytes());
    d[6..6 + 9].copy_from_slice(b"(c) Maker");
    d[83..85].copy_from_slice(&700u16.to_le_bytes());
    d[85] = 204;
    d[80] = 1;
    let mut put = |d: &mut Vec<u8>, at: usize, s: &str| {
        let off = d.len() as u32;
        d[at..at + 4].copy_from_slice(&off.to_le_bytes());
        d.extend_from_slice(s.as_bytes());
        d.push(0);
    };
    put(&mut d, 101, "PostScript");
    put(&mut d, 105, face);
    put(&mut d, 139, ps);
    let len = d.len() as u32;
    d[2..6].copy_from_slice(&len.to_le_bytes());
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_built() {
        let d = build("Test Face", "TestFace-BoldItalic");
        let p = parse(&d).unwrap();
        assert_eq!(p.face, "Test Face");
        assert_eq!(p.postscript_name, "TestFace-BoldItalic");
        assert_eq!(p.device, "PostScript");
        assert_eq!(p.copyright, "(c) Maker");
        assert_eq!(p.style(), "Bold Italic");
        assert!(p.fields().iter().any(|(k, v)| *k == "dfCharSet" && v == "204 Cyrillic"));
        assert!(parse(&d[..100]).is_none());
    }
}
