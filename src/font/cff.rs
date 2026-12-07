//! Just enough of CFF and CFF2 to tell whether the font has PostScript hints:
//! the Private DICTs and their hint operators. Layout: Adobe Technical Note
//! #5176 (CFF), OpenType CFF2 table specification.

use super::be::Be;

/// DICT entries: (operator, operands). Two-byte operators are 1200 + b1.
fn dict(d: &[u8]) -> Vec<(u16, Vec<f64>)> {
    let mut out = Vec::new();
    let mut ops: Vec<f64> = Vec::new();
    let mut i = 0;
    while i < d.len() {
        let b0 = d[i];
        match b0 {
            0..=21 => {
                let op = if b0 == 12 {
                    i += 1;
                    1200 + *d.get(i).unwrap_or(&0) as u16
                } else {
                    b0 as u16
                };
                out.push((op, std::mem::take(&mut ops)));
                i += 1;
            }
            28 => {
                let v = d.get(i + 1..i + 3).map(|b| i16::from_be_bytes([b[0], b[1]]) as f64).unwrap_or(0.0);
                ops.push(v);
                i += 3;
            }
            29 => {
                let v = d.get(i + 1..i + 5).map(|b| i32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64).unwrap_or(0.0);
                ops.push(v);
                i += 5;
            }
            30 => {
                // Real number: nibbles until 0xF. The value is not needed.
                i += 1;
                while i < d.len() {
                    let b = d[i];
                    i += 1;
                    if b & 0x0F == 0x0F || b >> 4 == 0x0F {
                        break;
                    }
                }
                ops.push(0.0);
            }
            32..=246 => {
                ops.push(b0 as f64 - 139.0);
                i += 1;
            }
            247..=250 => {
                let b1 = *d.get(i + 1).unwrap_or(&0) as f64;
                ops.push((b0 as f64 - 247.0) * 256.0 + b1 + 108.0);
                i += 2;
            }
            251..=254 => {
                let b1 = *d.get(i + 1).unwrap_or(&0) as f64;
                ops.push(-(b0 as f64 - 251.0) * 256.0 - b1 - 108.0);
                i += 2;
            }
            _ => i += 1,
        }
    }
    out
}

/// INDEX at `at`: the data of each element and the end of the INDEX.
/// `count32` = CFF2 (count is 32 bits).
fn index<'a>(b: Be<'a>, at: usize, count32: bool) -> Option<(Vec<&'a [u8]>, usize)> {
    let (count, hdr) = if count32 { (b.u32(at)? as usize, 4) } else { (b.u16(at)? as usize, 2) };
    if count == 0 {
        return Some((Vec::new(), at + hdr));
    }
    let off_size = b.u8(at + hdr)? as usize;
    if !(1..=4).contains(&off_size) || count > 65536 {
        return None;
    }
    let offs_at = at + hdr + 1;
    let off = |i: usize| -> Option<usize> {
        let p = offs_at + i * off_size;
        let mut v = 0usize;
        for k in 0..off_size {
            v = v << 8 | b.u8(p + k)? as usize;
        }
        Some(v)
    };
    let data_at = offs_at + (count + 1) * off_size - 1;
    let mut items = Vec::with_capacity(count);
    for i in 0..count {
        let (s, e) = (off(i)?, off(i + 1)?);
        items.push(b.bytes(data_at + s, e.checked_sub(s)?)?);
    }
    Some((items, data_at + off(count)?))
}

/// Private DICT of a font DICT (operator 18: size, offset from the table start).
fn private<'a>(b: Be<'a>, font_dict: &[(u16, Vec<f64>)]) -> Option<&'a [u8]> {
    let (_, o) = font_dict.iter().find(|(op, o)| *op == 18 && o.len() >= 2)?;
    b.bytes(o[1] as usize, o[0] as usize)
}

/// Hint operators of a Private DICT: BlueValues, OtherBlues, StdHW, StdVW,
/// StemSnapH, StemSnapV.
fn has_hints(p: &[u8]) -> bool {
    dict(p).iter().any(|(op, o)| matches!(op, 6 | 7 | 10 | 11 | 1212 | 1213) && !o.is_empty())
}

/// Does a `CFF ` table have hints in any Private DICT (also CID fonts)?
pub fn cff_hinted(t: &[u8]) -> bool {
    (|| -> Option<bool> {
        let b = Be(t);
        let hdr = b.u8(2)? as usize;
        let (_, after_names) = index(b, hdr, false)?;
        let (tops, _) = index(b, after_names, false)?;
        let top = dict(tops.first()?);
        if private(b, &top).is_some_and(has_hints) {
            return Some(true);
        }
        // CID-keyed: FDArray (12 36) of font DICTs.
        let (_, o) = top.iter().find(|(op, o)| *op == 1236 && !o.is_empty())?;
        let (fds, _) = index(b, o[0] as usize, false)?;
        Some(fds.iter().any(|fd| private(b, &dict(fd)).is_some_and(has_hints)))
    })()
    .unwrap_or(false)
}

/// The same for a `CFF2` table (font DICTs in FDArray).
pub fn cff2_hinted(t: &[u8]) -> bool {
    (|| -> Option<bool> {
        let b = Be(t);
        let hdr = b.u8(2)? as usize;
        let top_len = b.u16(3)? as usize;
        let top = dict(b.bytes(hdr, top_len)?);
        let (_, o) = top.iter().find(|(op, o)| *op == 1236 && !o.is_empty())?;
        let (fds, _) = index(b, o[0] as usize, true)?;
        Some(fds.iter().any(|fd| private(b, &dict(fd)).is_some_and(has_hints)))
    })()
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dict_numbers() {
        // 100 (32..246), 1000 (247), -1000 (251), 28 short, operator 12 36.
        let d = [239u8, 250, 124, 254, 124, 28, 0x12, 0x34, 12, 36];
        let e = dict(&d);
        assert_eq!(e, vec![(1236, vec![100.0, 1000.0, -1000.0, 4660.0])]);
    }
}
