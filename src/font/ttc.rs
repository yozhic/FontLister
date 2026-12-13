//! TTC / OTC files read face by face. Only the table directories are kept in
//! memory; `extract` copies the tables of one face from the file into a
//! standalone sfnt (the order of the table records is kept, so lookups work
//! as in the collection).
//!
//! Why: a collection may be hundreds of MB. Total Commander 32-bit has 2–4 GB
//! of address space, and after some work a single block of that size is not
//! always free; Rust stops the process when an allocation fails (exception
//! 0xC0000409 in TOTALCMD.EXE). One face is usually a small part of the file.
//! Platform independent, covered by tests.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// One table record of a face, as in the file.
#[derive(Clone, Debug)]
pub struct Record {
    pub tag: [u8; 4],
    pub checksum: u32,
    pub offset: u32,
    pub length: u32,
}

/// The table directory of one face.
#[derive(Clone, Debug)]
pub struct FaceDir {
    pub sfnt_version: u32,
    pub records: Vec<Record>,
}

impl FaceDir {
    pub fn has(&self, tag: &[u8; 4]) -> bool {
        self.records.iter().any(|r| &r.tag == tag)
    }

    /// Offsets of the tables in the collection file, in record order.
    pub fn file_offsets(&self) -> Vec<u32> {
        self.records.iter().map(|r| r.offset).collect()
    }
}

pub fn no_memory(len: usize) -> String {
    format!("not enough memory to read {} MB", len.div_ceil(1 << 20))
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn read_at<R: Read + Seek>(r: &mut R, at: u64, len: usize) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    buf.try_reserve_exact(len).map_err(|_| no_memory(len))?;
    buf.resize(len, 0);
    r.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
    r.read_exact(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

/// Table directories of all faces of a TTC / OTC. `file_len` bounds every
/// offset; tables outside the file are left out.
pub fn directories<R: Read + Seek>(r: &mut R, file_len: u64) -> Result<Vec<FaceDir>, String> {
    let head = read_at(r, 0, 12).map_err(|_| "damaged collection header".to_string())?;
    if &head[..4] != b"ttcf" {
        return Err("not a font collection".into());
    }
    let n = be32(&head, 8) as u64;
    if n == 0 || 12 + n * 4 > file_len || n > 0xFFFF {
        return Err("damaged collection header".into());
    }
    let offs = read_at(r, 12, n as usize * 4)?;
    let mut faces = Vec::with_capacity(n as usize);
    for i in 0..n as usize {
        let at = be32(&offs, i * 4) as u64;
        if at + 12 > file_len {
            return Err(format!("face {} is outside the file", i + 1));
        }
        let h = read_at(r, at, 12)?;
        let num = u16::from_be_bytes([h[4], h[5]]) as u64;
        if at + 12 + num * 16 > file_len {
            return Err(format!("damaged table directory of face {}", i + 1));
        }
        let recs = read_at(r, at + 12, num as usize * 16)?;
        let records = recs
            .chunks_exact(16)
            .map(|c| Record { tag: [c[0], c[1], c[2], c[3]], checksum: be32(c, 4), offset: be32(c, 8), length: be32(c, 12) })
            .filter(|rec| rec.offset as u64 + rec.length as u64 <= file_len)
            .collect();
        faces.push(FaceDir { sfnt_version: be32(&h, 0), records });
    }
    Ok(faces)
}

/// A standalone sfnt with the tables of one face (all, or only `only`).
pub fn extract<R: Read + Seek>(r: &mut R, dir: &FaceDir, only: Option<&[[u8; 4]]>) -> Result<Vec<u8>, String> {
    let recs: Vec<&Record> = dir.records.iter().filter(|rec| only.is_none_or(|o| o.contains(&rec.tag))).collect();
    let n = recs.len();
    let head_len = 12 + 16 * n;
    let total = head_len + recs.iter().map(|rec| (rec.length as usize).next_multiple_of(4)).sum::<usize>();
    let mut out = Vec::new();
    out.try_reserve_exact(total).map_err(|_| no_memory(total))?;
    out.extend_from_slice(&dir.sfnt_version.to_be_bytes());
    let pow = if n == 0 { 0 } else { 1usize << (usize::BITS - 1 - n.leading_zeros()) };
    let search = pow * 16;
    out.extend_from_slice(&(n as u16).to_be_bytes());
    out.extend_from_slice(&(search as u16).to_be_bytes());
    out.extend_from_slice(&(pow.max(1).trailing_zeros() as u16).to_be_bytes());
    out.extend_from_slice(&((n * 16).saturating_sub(search) as u16).to_be_bytes());
    let mut at = head_len;
    for rec in &recs {
        out.extend_from_slice(&rec.tag);
        out.extend_from_slice(&rec.checksum.to_be_bytes());
        out.extend_from_slice(&(at as u32).to_be_bytes());
        out.extend_from_slice(&rec.length.to_be_bytes());
        at += (rec.length as usize).next_multiple_of(4);
    }
    for rec in &recs {
        let start = out.len();
        out.resize(start + rec.length as usize, 0);
        r.seek(SeekFrom::Start(rec.offset as u64)).map_err(|e| e.to_string())?;
        r.read_exact(&mut out[start..]).map_err(|e| e.to_string())?;
        out.resize(out.len().next_multiple_of(4), 0);
    }
    Ok(out)
}

pub fn extract_file(path: &Path, dir: &FaceDir, only: Option<&[[u8; 4]]>) -> Result<Vec<u8>, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    extract(&mut f, dir, only)
}

#[cfg(test)]
mod tests {
    use super::*;
    use read_fonts::{FileRef, FontRef, TableProvider};
    use std::io::Cursor;

    #[test]
    fn faces_match_the_collection() {
        let Ok(data) = std::fs::read("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc") else { return };
        let mut c = Cursor::new(&data);
        let dirs = directories(&mut c, data.len() as u64).unwrap();
        let FileRef::Collection(coll) = FileRef::new(&data).unwrap() else { panic!() };
        assert_eq!(dirs.len(), coll.len() as usize);
        for (i, d) in dirs.iter().enumerate() {
            let one = extract(&mut c, d, None).unwrap();
            let a = FontRef::new(&one).unwrap();
            let b = coll.get(i as u32).unwrap();
            assert_eq!(a.maxp().unwrap().num_glyphs(), b.maxp().unwrap().num_glyphs());
            assert_eq!(a.table_directory().num_tables(), b.table_directory().num_tables());
            for rec in &d.records {
                let tag = read_fonts::types::Tag::new(&rec.tag);
                assert_eq!(a.table_data(tag).unwrap().as_bytes(), b.table_data(tag).unwrap().as_bytes());
            }
            // Name table only: enough for the face menu.
            let names = extract(&mut c, d, Some(&[*b"name"])).unwrap();
            assert!(FontRef::new(&names).unwrap().name().is_ok());
        }
    }

    #[test]
    fn damaged_headers() {
        let mut bad = b"ttcf\x00\x01\x00\x00\xff\xff\xff\xff".to_vec();
        bad.extend([0; 8]);
        assert!(directories(&mut Cursor::new(&bad), bad.len() as u64).is_err());
        assert!(directories(&mut Cursor::new(b"OTTO"), 4).is_err());
    }
}
