//! Big-endian reads from table bytes. Every read checks the bounds and
//! returns None past the end: a damaged font gives empty fields, not a crash.

#[derive(Clone, Copy)]
pub struct Be<'a>(pub &'a [u8]);

impl<'a> Be<'a> {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn bytes(&self, at: usize, n: usize) -> Option<&'a [u8]> {
        self.0.get(at..at.checked_add(n)?)
    }

    pub fn u8(&self, at: usize) -> Option<u8> {
        self.0.get(at).copied()
    }

    pub fn u16(&self, at: usize) -> Option<u16> {
        self.bytes(at, 2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn i16(&self, at: usize) -> Option<i16> {
        self.u16(at).map(|v| v as i16)
    }

    pub fn u24(&self, at: usize) -> Option<u32> {
        self.bytes(at, 3).map(|b| u32::from_be_bytes([0, b[0], b[1], b[2]]))
    }

    pub fn u32(&self, at: usize) -> Option<u32> {
        self.bytes(at, 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i32(&self, at: usize) -> Option<i32> {
        self.u32(at).map(|v| v as i32)
    }

    pub fn i64(&self, at: usize) -> Option<i64> {
        self.bytes(at, 8).map(|b| i64::from_be_bytes(b.try_into().unwrap()))
    }

    /// 16.16 fixed-point number.
    pub fn fixed(&self, at: usize) -> Option<f64> {
        self.i32(at).map(|v| v as f64 / 65536.0)
    }

    /// Four-byte tag as text (non-printable bytes as `?`).
    pub fn tag(&self, at: usize) -> Option<String> {
        self.bytes(at, 4).map(tag_text)
    }

    /// The bytes from `at` to the end.
    pub fn from(&self, at: usize) -> Option<Be<'a>> {
        self.0.get(at..).map(Be)
    }
}

pub fn tag_text(b: &[u8]) -> String {
    b.iter().map(|&c| if (0x20..0x7F).contains(&c) { c as char } else { '?' }).collect()
}

/// Little-endian reads (Windows FNT and PFM headers).
#[derive(Clone, Copy)]
pub struct Le<'a>(pub &'a [u8]);

impl<'a> Le<'a> {
    pub fn u8(&self, at: usize) -> Option<u8> {
        self.0.get(at).copied()
    }

    pub fn u16(&self, at: usize) -> Option<u16> {
        self.0.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn u32(&self, at: usize) -> Option<u32> {
        self.0.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// NUL-terminated text at `at`, at most `max` bytes, decoded as Windows-1252.
    pub fn cstr(&self, at: usize, max: usize) -> Option<String> {
        let rest = self.0.get(at..)?;
        let rest = &rest[..rest.len().min(max)];
        let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
        Some(latin1(&rest[..end]))
    }
}

/// Bytes as Windows-1252 text (the code page of FNT/PFM strings in practice).
pub fn latin1(b: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}', '\u{90}', '‘',
        '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
    ];
    b.iter()
        .map(|&c| match c {
            0x80..=0x9F => HIGH[(c - 0x80) as usize],
            _ => c as char,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_bounds() {
        let b = Be(&[0x00, 0x01, 0x80, 0x00, 0x4F, 0x54, 0x54, 0x4F]);
        assert_eq!(b.u16(0), Some(1));
        assert_eq!(b.fixed(0), Some(1.5));
        assert_eq!(b.tag(4).as_deref(), Some("OTTO"));
        assert_eq!(b.u32(6), None);
        assert_eq!(b.u24(1), Some(0x018000));
        assert_eq!(latin1(&[0x41, 0x99, 0xA9]), "A™©");
        assert_eq!(Le(b"Ab\0cd").cstr(0, 10).as_deref(), Some("Ab"));
    }
}
