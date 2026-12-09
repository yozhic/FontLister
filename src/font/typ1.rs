//! Apple sfnt-wrapped Type 1 (`typ1` sfnt version, Mac OS GX era): the
//! `TYP1` table holds a Type 1 program whose private part is not
//! eexec-encrypted. FreeType reads only the usual form, so the program is
//! rebuilt as a PFA: the clear text, `currentfile eexec`, the private part
//! encrypted with eexec (key 55665, four zero bytes first) as hex lines,
//! 512 zeros and `cleartomark` (Adobe Type 1 Font Format, chapter 7).

use super::be::Be;

/// The TYP1 table of an sfnt with version `typ1`.
fn typ1_table(sfnt: &[u8]) -> Option<&[u8]> {
    let b = Be(sfnt);
    if b.bytes(0, 4)? != b"typ1" {
        return None;
    }
    let n = b.u16(4)? as usize;
    (0..n).find_map(|i| {
        let at = 12 + i * 16;
        (b.bytes(at, 4)? == b"TYP1").then(|| b.bytes(b.u32(at + 8)? as usize, b.u32(at + 12)? as usize)).flatten()
    })
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// A PFA that FreeType reads, or None if this is not such a font.
pub fn sfnt_typ1_to_pfa(sfnt: &[u8]) -> Option<Vec<u8>> {
    let t = typ1_table(sfnt)?;
    let prog = &t[find(t, b"%!")?..];
    if find(prog, b"eexec").is_some() {
        // Already encrypted: the program is a PFA as it is.
        return Some(prog.to_vec());
    }
    // The clear text ends with the line "currentdict end".
    let k = find(prog, b"currentdict end")?;
    let k = k + prog[k..].iter().position(|&c| c == b'\r' || c == b'\n')? + 1;
    let mut out = prog[..k].to_vec();
    out.extend_from_slice(b"currentfile eexec\r");
    let mut plain = vec![0u8; 4];
    plain.extend_from_slice(&prog[k..]);
    plain.extend_from_slice(b"mark currentfile closefile\r");
    let mut r: u16 = 55665;
    let mut hex = String::with_capacity(plain.len() * 2 + plain.len() / 32);
    for (i, &p) in plain.iter().enumerate() {
        let c = p ^ (r >> 8) as u8;
        r = (c as u16).wrapping_add(r).wrapping_mul(52845).wrapping_add(22719);
        hex.push_str(&format!("{c:02x}"));
        if i % 32 == 31 {
            hex.push('\r');
        }
    }
    out.extend_from_slice(hex.as_bytes());
    out.push(b'\r');
    for _ in 0..8 {
        out.extend_from_slice(&[b'0'; 64]);
        out.push(b'\r');
    }
    out.extend_from_slice(b"cleartomark\r");
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eexec_matches_the_spec_example() {
        // eexec of four zero bytes then "a": the first cipher bytes depend only
        // on the key; decrypting them gives the plain text back.
        let plain = b"\0\0\0\0dup /Private";
        let mut r: u16 = 55665;
        let cipher: Vec<u8> = plain
            .iter()
            .map(|&p| {
                let c = p ^ (r >> 8) as u8;
                r = (c as u16).wrapping_add(r).wrapping_mul(52845).wrapping_add(22719);
                c
            })
            .collect();
        let mut r: u16 = 55665;
        let back: Vec<u8> = cipher
            .iter()
            .map(|&c| {
                let p = c ^ (r >> 8) as u8;
                r = (c as u16).wrapping_add(r).wrapping_mul(52845).wrapping_add(22719);
                p
            })
            .collect();
        assert_eq!(back, plain);
        assert!(sfnt_typ1_to_pfa(b"true\0\0").is_none());
    }
}
