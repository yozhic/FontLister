//! Windows FON and FNT read by our own code: the NE executable with FONT
//! resources, and the FNT header of each font. FreeType reads only raster
//! FNT; vector fonts (Modern, Roman, Script in C:\Windows\Fonts) come here.
//! Layouts: Microsoft "Windows 3.x font file format" (FNT, versions 2.0 and
//! 3.0) and the NE executable header (resource table, non-resident names).

use super::be::Le;
use super::legacy::FntInfo;

/// One font of a FON (or the only font of an FNT).
#[derive(Clone, Debug, Default)]
pub struct WinFont {
    pub face_name: String,
    pub header: FntInfo,
    pub vector: bool,
}

/// FNT header at `at` of `d`; `end` = end of the resource (face name bound).
fn fnt_at(d: &[u8], at: usize, end: usize) -> Option<WinFont> {
    let l = Le(d.get(at..end.min(d.len()))?);
    let version = l.u16(0)?;
    if !matches!(version, 0x0100 | 0x0200 | 0x0300) {
        return None;
    }
    let copyright = l.cstr(6, 60)?;
    let file_type = l.u16(66)?;
    let face_off = l.u32(105).unwrap_or(0) as usize;
    let face_name = if face_off > 0 { l.cstr(face_off, 64).unwrap_or_default() } else { String::new() };
    let header = FntInfo {
        version,
        copyright,
        file_type,
        point_size: l.u16(68)?,
        resolution: (l.u16(72)?, l.u16(70)?),
        ascent: l.u16(74)?,
        leading: (l.u16(76)?, l.u16(78)?),
        italic: l.u8(80)? != 0,
        underline: l.u8(81)? != 0,
        strike_out: l.u8(82)? != 0,
        weight: l.u16(83)?,
        charset: l.u8(85)?,
        pixel_size: (l.u16(86)?, l.u16(88)?),
        pitch_and_family: l.u8(90)?,
        avg_width: l.u16(91)?,
        max_width: l.u16(93)?,
        chars: (l.u8(95)?, l.u8(96)?, l.u8(97)?, l.u8(98)?),
    };
    Some(WinFont { face_name, vector: file_type & 1 != 0, header })
}

/// Fonts of a FON (NE) or FNT file, and the module description of a FON
/// (first entry of the non-resident name table, e.g. "FONTRES 100,96,96 : Modern").
pub fn parse(d: &[u8]) -> (Vec<WinFont>, String) {
    if !d.starts_with(b"MZ") {
        return (fnt_at(d, 0, d.len()).into_iter().collect(), String::new());
    }
    let l = Le(d);
    let Some(ne) = l.u32(0x3C).map(|v| v as usize) else { return (Vec::new(), String::new()) };
    if d.get(ne..ne + 2) != Some(b"NE") {
        return (Vec::new(), String::new());
    }
    let description = (|| {
        let off = l.u32(ne + 0x2C)? as usize;
        let len = *d.get(off)? as usize;
        Some(super::be::latin1(d.get(off + 1..off + 1 + len)?))
    })()
    .unwrap_or_default();
    let mut fonts = Vec::new();
    let Some(rt) = l.u16(ne + 0x24).map(|v| ne + v as usize) else { return (fonts, description) };
    let shift = l.u16(rt).unwrap_or(0).min(16) as u32;
    let mut p = rt + 2;
    for _ in 0..64 {
        let Some(type_id) = l.u16(p) else { break };
        if type_id == 0 {
            break;
        }
        let count = l.u16(p + 2).unwrap_or(0) as usize;
        for i in 0..count.min(1024) {
            let e = p + 8 + i * 12;
            // RT_FONT = 8, with the "integer id" bit 0x8000.
            if type_id == 0x8008 {
                let (Some(off), Some(len)) = (l.u16(e), l.u16(e + 2)) else { continue };
                let off = (off as usize) << shift;
                let len = (len as usize) << shift;
                if let Some(f) = fnt_at(d, off, off + len) {
                    fonts.push(f);
                }
            }
        }
        p += 8 + count * 12;
    }
    (fonts, description)
}

/// The FNT resources of a FON as separate files (for tests and tools).
pub fn extract(d: &[u8]) -> Vec<Vec<u8>> {
    let l = Le(d);
    let mut out = Vec::new();
    let Some(ne) = l.u32(0x3C).map(|v| v as usize) else { return out };
    let Some(rt) = l.u16(ne + 0x24).map(|v| ne + v as usize) else { return out };
    let shift = l.u16(rt).unwrap_or(0).min(16) as u32;
    let mut p = rt + 2;
    while let Some(type_id) = l.u16(p).filter(|&t| t != 0) {
        let count = l.u16(p + 2).unwrap_or(0) as usize;
        for i in 0..count {
            let e = p + 8 + i * 12;
            if type_id == 0x8008 {
                if let (Some(off), Some(len)) = (l.u16(e), l.u16(e + 2)) {
                    let off = (off as usize) << shift;
                    // dfSize gives the exact size; the resource length is rounded up.
                    let size = l.u32(off + 2).map(|s| s as usize).unwrap_or((len as usize) << shift);
                    if let Some(b) = d.get(off..off + size) {
                        out.push(b.to_vec());
                    }
                }
            }
        }
        p += 8 + count * 12;
    }
    out
}
