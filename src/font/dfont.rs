//! Mac OS X data-fork suitcase (.dfont): a resource fork stored in the data
//! fork. The fonts are `sfnt` resources; each one is a whole TrueType or
//! OpenType font. Format: Apple, "Inside Macintosh: More Macintosh Toolbox",
//! chapter 1 (Resource Manager), "Format of a Resource File".

use super::be::Be;

/// Is this a resource fork? Checks the header and the map bounds.
pub fn looks_like(data: &[u8]) -> bool {
    header(Be(data)).is_some()
}

/// The same with only the start of the file (the map may lie beyond it):
/// checks the four header numbers against the file size.
pub fn looks_like_len(data: &[u8], file_len: usize) -> bool {
    if data.len() >= file_len {
        return looks_like(data);
    }
    let b = Be(data);
    let (Some(d_off), Some(m_off), Some(d_len), Some(m_len)) = (b.u32(0), b.u32(4), b.u32(8), b.u32(12)) else { return false };
    let (d_off, m_off, d_len, m_len) = (d_off as usize, m_off as usize, d_len as usize, m_len as usize);
    d_off >= 16 && m_len >= 30 && d_off + d_len <= file_len && m_off + m_len <= file_len && m_off >= d_off + d_len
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

/// One resource: id, name (from the name list) and data.
#[derive(Clone, Debug)]
pub struct Resource {
    pub id: u16,
    pub name: Option<String>,
    pub data: Vec<u8>,
}

/// Resources of one type (e.g. `b"sfnt"`), in map order.
pub fn resources(data: &[u8], typ: &[u8; 4]) -> Vec<Resource> {
    let b = Be(data);
    let Some((data_off, map_off)) = header(b) else { return Vec::new() };
    let Some(type_list) = b.u16(map_off + 24).map(|o| map_off + o as usize) else { return Vec::new() };
    let name_list = b.u16(map_off + 26).map(|o| map_off + o as usize);
    let types = b.u16(type_list).map(|n| (n as usize + 1) & 0xFFFF).unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..types.min(1024) {
        let at = type_list + 2 + i * 8;
        if b.bytes(at, 4) != Some(typ) {
            continue;
        }
        let count = b.u16(at + 4).map(|n| n as usize + 1).unwrap_or(0);
        let refs = type_list + b.u16(at + 6).unwrap_or(0) as usize;
        for j in 0..count.min(4096) {
            let r = refs + j * 12;
            let Some(off) = b.u24(r + 5) else { continue };
            let start = data_off + off as usize;
            let Some(len) = b.u32(start) else { continue };
            let Some(bytes) = b.bytes(start + 4, len as usize) else { continue };
            let name = match (name_list, b.i16(r + 2)) {
                (Some(nl), Some(no)) if no >= 0 => {
                    let p = nl + no as usize;
                    b.u8(p).and_then(|n| b.bytes(p + 1, n as usize)).map(super::nfnt::mac_roman)
                }
                _ => None,
            };
            out.push(Resource { id: b.u16(r).unwrap_or(0), name, data: bytes.to_vec() });
        }
    }
    out
}

/// The `sfnt` resources, in map order.
pub fn sfnt_resources(data: &[u8]) -> Vec<Vec<u8>> {
    resources(data, b"sfnt").into_iter().map(|r| r.data).collect()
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
