//! Mac OS X data-fork suitcase (.dfont): a resource fork stored in the data
//! fork. The fonts are `sfnt` resources; each one is a whole TrueType or
//! OpenType font. Format: Apple, "Inside Macintosh: More Macintosh Toolbox",
//! chapter 1 (Resource Manager), "Format of a Resource File".

use super::be::Be;

/// Is this a resource fork? Checks the header and the map bounds.
pub fn looks_like(data: &[u8]) -> bool {
    header(Be(data)).is_some()
}

fn header(b: Be) -> Option<(usize, usize)> {
    let data_off = b.u32(0)? as usize;
    let map_off = b.u32(4)? as usize;
    let data_len = b.u32(8)? as usize;
    let map_len = b.u32(12)? as usize;
    let ok = data_off >= 16
        && map_len >= 30
        && data_off.checked_add(data_len)? <= b.len()
        && map_off.checked_add(map_len)? <= b.len()
        // The type list must lie inside the map. (The copy of the header at
        // the start of the map is often zeros, so it is not checked.)
        && (b.u16(map_off + 24)? as usize) < map_len;
    ok.then_some((data_off, map_off))
}

/// The `sfnt` resources, in map order.
pub fn sfnt_resources(data: &[u8]) -> Vec<Vec<u8>> {
    let b = Be(data);
    let Some((data_off, map_off)) = header(b) else { return Vec::new() };
    let Some(type_list) = b.u16(map_off + 24).map(|o| map_off + o as usize) else { return Vec::new() };
    let types = b.u16(type_list).map(|n| n as usize + 1).unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..types.min(1024) {
        let at = type_list + 2 + i * 8;
        if b.bytes(at, 4) != Some(b"sfnt") {
            continue;
        }
        let count = b.u16(at + 4).map(|n| n as usize + 1).unwrap_or(0);
        let refs = type_list + b.u16(at + 6).unwrap_or(0) as usize;
        for j in 0..count.min(4096) {
            let r = refs + j * 12;
            let Some(off) = b.u24(r + 5) else { continue };
            let start = data_off + off as usize;
            let Some(len) = b.u32(start) else { continue };
            if let Some(font) = b.bytes(start + 4, len as usize) {
                out.push(font.to_vec());
            }
        }
    }
    out
}

#[cfg(test)]
pub fn build(fonts: &[&[u8]]) -> Vec<u8> {
    // A minimal resource fork with one type ('sfnt') for the tests.
    let mut data = Vec::new();
    let mut offsets = Vec::new();
    for f in fonts {
        offsets.push(data.len() as u32);
        data.extend_from_slice(&(f.len() as u32).to_be_bytes());
        data.extend_from_slice(f);
    }
    let data_off = 256u32;
    let map_off = data_off + data.len() as u32;
    let mut map = Vec::new();
    map.extend_from_slice(&data_off.to_be_bytes());
    map.extend_from_slice(&map_off.to_be_bytes());
    map.extend_from_slice(&(data.len() as u32).to_be_bytes());
    map.extend_from_slice(&0u32.to_be_bytes()); // map length, set below
    map.extend_from_slice(&[0; 8]); // next map handle, file ref, attributes
    map.extend_from_slice(&28u16.to_be_bytes()); // type list offset
    map.extend_from_slice(&0u16.to_be_bytes()); // name list offset
    // Type list at map + 28.
    map.extend_from_slice(&0u16.to_be_bytes()); // one type
    map.extend_from_slice(b"sfnt");
    map.extend_from_slice(&((fonts.len() - 1) as u16).to_be_bytes());
    map.extend_from_slice(&10u16.to_be_bytes()); // refs at type list + 10
    for (i, off) in offsets.iter().enumerate() {
        map.extend_from_slice(&(128 + i as u16).to_be_bytes());
        map.extend_from_slice(&0xFFFFu16.to_be_bytes());
        map.push(0);
        map.extend_from_slice(&off.to_be_bytes()[1..]);
        map.extend_from_slice(&0u32.to_be_bytes());
    }
    let map_len = map.len() as u32;
    map[12..16].copy_from_slice(&map_len.to_be_bytes());
    let mut file = Vec::new();
    file.extend_from_slice(&data_off.to_be_bytes());
    file.extend_from_slice(&map_off.to_be_bytes());
    file.extend_from_slice(&(data.len() as u32).to_be_bytes());
    file.extend_from_slice(&map_len.to_be_bytes());
    file.resize(256, 0);
    file.extend_from_slice(&data);
    file.extend_from_slice(&map);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_fonts() {
        let f = build(&[b"first font", b"second"]);
        assert!(looks_like(&f));
        let r = sfnt_resources(&f);
        assert_eq!(r, vec![b"first font".to_vec(), b"second".to_vec()]);
        assert!(!looks_like(b"\0\x01\0\0 not a resource fork at all......"));
        assert!(!looks_like(&[0, 1, 0, 0, 0, 4]));
    }
}
