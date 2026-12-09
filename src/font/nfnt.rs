//! Classic Mac OS fonts: MacBinary files and the bitmap fonts of a resource
//! fork (`NFNT` / `FONT` resources, family records `FOND`).
//! Layouts: Apple "Inside Macintosh: Text", chapter 4 "Font Manager"
//! (Font record, Font family record); MacBinary II/III headers.

use super::be::Be;

// ---------------------------------------------------------------------------
// MacBinary

/// MacBinary header: byte 0 = 0, a file name of 1–63 bytes, zero bytes at
/// 74 and 82, fork lengths that fit, and either the MacBinary III signature
/// "mBIN", a valid MacBinary II CRC, or a font file type.
pub fn is_macbinary(d: &[u8], file_len: usize) -> bool {
    if d.len() < 128 || d[0] != 0 || d[74] != 0 || d[82] != 0 || !(1..=63).contains(&d[1]) {
        return false;
    }
    let b = Be(d);
    let (dl, rl) = (b.u32(83).unwrap_or(u32::MAX) as usize, b.u32(87).unwrap_or(u32::MAX) as usize);
    if dl > 0x0800_0000 || rl > 0x0800_0000 || 128 + dl.div_ceil(128) * 128 + rl > file_len + 128 {
        return false;
    }
    let font_type = matches!(&d[65..69], b"LWFN" | b"FFIL" | b"tfil" | b"FONT" | b"sfnt" | b"NFNT");
    &d[102..106] == b"mBIN" || crc_ccitt(&d[..124]) == b.u16(124).unwrap_or(0) || font_type
}

/// CRC-16/XMODEM (CCITT, polynomial 0x1021, start 0): the MacBinary II CRC.
fn crc_ccitt(d: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &byte in d {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { crc << 1 ^ 0x1021 } else { crc << 1 };
        }
    }
    crc
}

/// The resource fork of a MacBinary file.
pub fn macbinary_resource_fork(d: &[u8]) -> Option<&[u8]> {
    let b = Be(d);
    let dl = b.u32(83)? as usize;
    let rl = b.u32(87)? as usize;
    let start = 128 + dl.div_ceil(128) * 128;
    d.get(start..start + rl)
}

/// File type and creator of a MacBinary file ("LWFN", "ASPF").
pub fn macbinary_type(d: &[u8]) -> (String, String) {
    (super::be::tag_text(&d[65..69]), super::be::tag_text(&d[69..73]))
}

// ---------------------------------------------------------------------------
// Mac Roman

const MAC_ROMAN_HIGH: &str = "ÄÅÇÉÑÖÜáàâäãåçéèêëíìîïñóòôöõúùûü†°¢£§•¶ß®©™´¨≠ÆØ∞±≤≥¥µ∂∑∏π∫ªºΩæø¿¡¬√ƒ≈∆«»…\u{A0}ÀÃÕŒœ–—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔ\u{F8FF}ÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ";

/// Mac Roman character for a byte.
pub fn mac_roman_char(b: u8) -> char {
    if b < 0x80 { b as char } else { MAC_ROMAN_HIGH.chars().nth((b - 0x80) as usize).unwrap_or('\u{FFFD}') }
}

pub fn mac_roman(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| mac_roman_char(b)).collect()
}

// ---------------------------------------------------------------------------
// FOND and NFNT

/// One bitmap font of a family: size, style and the NFNT resource id.
#[derive(Clone, Debug)]
pub struct Assoc {
    pub size: u16,
    pub style: u16,
    pub id: u16,
}

#[derive(Clone, Debug, Default)]
pub struct Fond {
    pub family: String,
    pub family_id: u16,
    pub first_char: u16,
    pub last_char: u16,
    pub assoc: Vec<Assoc>,
}

pub fn parse_fond(name: Option<String>, d: &[u8]) -> Option<Fond> {
    let b = Be(d);
    let n = b.u16(52)? as usize + 1;
    let assoc = (0..n.min(512))
        .filter_map(|i| {
            let at = 54 + i * 6;
            Some(Assoc { size: b.u16(at)?, style: b.u16(at + 2)?, id: b.u16(at + 4)? })
        })
        .collect();
    Some(Fond { family: name.unwrap_or_default(), family_id: b.u16(2)?, first_char: b.u16(6)?, last_char: b.u16(8)?, assoc })
}

/// Mac style bits as words: "Bold Italic"; 0 = "Plain".
pub fn style_name(style: u16) -> String {
    const NAMES: [&str; 7] = ["Bold", "Italic", "Underline", "Outline", "Shadow", "Condensed", "Extended"];
    let words: Vec<&str> = (0..7).filter(|i| style & (1 << i) != 0).map(|i| NAMES[i]).collect();
    if words.is_empty() { "Plain".into() } else { words.join(" ") }
}

/// The header of a bitmap font record and its glyphs.
#[derive(Clone, Debug, Default)]
pub struct Nfnt {
    pub font_type: u16,
    pub first_char: u16,
    pub last_char: u16,
    pub wid_max: i16,
    pub kern_max: i16,
    pub n_descent: i16,
    pub rect_width: i16,
    pub rect_height: i16,
    pub ascent: i16,
    pub descent: i16,
    pub leading: i16,
    pub row_words: u16,
    /// Strike: `row_words * 2` bytes per row, `rect_height` rows, 1 bit per pixel.
    pub bits: Vec<u8>,
    /// Pixel offsets of each glyph in the strike (last_char - first_char + 3 entries).
    pub loc: Vec<u16>,
    /// (offset, width) per glyph; 0xFFFF = missing.
    pub ow: Vec<u16>,
}

pub fn parse_nfnt(d: &[u8]) -> Option<Nfnt> {
    let b = Be(d);
    let mut f = Nfnt {
        font_type: b.u16(0)?,
        first_char: b.u16(2)?,
        last_char: b.u16(4)?,
        wid_max: b.i16(6)?,
        kern_max: b.i16(8)?,
        n_descent: b.i16(10)?,
        rect_width: b.i16(12)?,
        rect_height: b.i16(14)?,
        ascent: b.i16(18)?,
        descent: b.i16(20)?,
        leading: b.i16(22)?,
        row_words: b.u16(24)?,
        ..Default::default()
    };
    if f.last_char < f.first_char || f.last_char > 255 || f.rect_height <= 0 || f.rect_height > 512 {
        return None;
    }
    let strike = f.row_words as usize * 2 * f.rect_height as usize;
    f.bits = b.bytes(26, strike)?.to_vec();
    let n = (f.last_char - f.first_char) as usize + 3;
    let loc_at = 26 + strike;
    f.loc = (0..n).filter_map(|i| b.u16(loc_at + i * 2)).collect();
    // owTLoc (offset 16, in words from itself) points to the width/offset table.
    // Large fonts keep the high word of owTLoc in nDescent (when positive).
    let hi = if f.n_descent > 0 { (f.n_descent as usize) << 16 } else { 0 };
    let ow_at = 16 + (hi | b.u16(16)? as usize) * 2;
    f.ow = (0..n).filter_map(|i| b.u16(ow_at + i * 2)).collect();
    Some(f)
}

impl Nfnt {
    /// Number of glyphs present (width/offset entry not 0xFFFF), without the
    /// missing-character glyph at the end.
    pub fn glyph_count(&self) -> usize {
        let n = (self.last_char - self.first_char + 1) as usize;
        self.ow.iter().take(n).filter(|&&v| v != 0xFFFF).count()
    }

    /// Bitmap of character `code`: (width, height, pixels 0/1 row by row),
    /// and the advance width.
    pub fn glyph(&self, code: u16) -> Option<(usize, usize, Vec<u8>, i32)> {
        if code < self.first_char || code > self.last_char {
            return None;
        }
        let i = (code - self.first_char) as usize;
        let ow = *self.ow.get(i)?;
        if ow == 0xFFFF {
            return None;
        }
        let (x0, x1) = (*self.loc.get(i)? as usize, *self.loc.get(i + 1)? as usize);
        let w = x1.saturating_sub(x0);
        let h = self.rect_height as usize;
        let row = self.row_words as usize * 2;
        let mut px = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let bit = x0 + x;
                let byte = self.bits.get(y * row + bit / 8).copied().unwrap_or(0);
                px[y * w + x] = (byte >> (7 - bit % 8)) & 1;
            }
        }
        Some((w, h, px, (ow & 0xFF) as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_roman_table() {
        assert_eq!(MAC_ROMAN_HIGH.chars().count(), 128);
        assert_eq!(mac_roman(&[0x41, 0x80, 0xA9, 0xDB]), "AÄ©€");
        assert_eq!(style_name(3), "Bold Italic");
        assert_eq!(style_name(0), "Plain");
        assert_eq!(crc_ccitt(b"123456789"), 0x31C3);
    }
}
