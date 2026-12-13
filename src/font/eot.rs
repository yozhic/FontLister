//! EOT (Embedded OpenType, W3C Member Submission 2008): a little-endian
//! header, then TrueType data, maybe XOR-obfuscated and maybe compressed
//! with MicroType Express. Unpacked by eot-parse (MPL-2.0, a port of
//! libeot) into a plain TrueType font. Also found as .fntdata in PowerPoint
//! files. Platform independent, covered by tests.

use super::labels;

const VERSIONS: [u32; 3] = [0x0001_0000, 0x0002_0001, 0x0002_0002];
const FLAG_COMPRESSED: u32 = 0x4;
const FLAG_XOR: u32 = 0x1000_0000;

/// The EOT header as shown on the Info tab.
#[derive(Clone, Debug, Default)]
pub struct EotHeader {
    pub version: u32,
    pub flags: u32,
    pub charset: u8,
    pub italic: bool,
    pub weight: u32,
    pub fs_type: u16,
    pub family: String,
    pub style: String,
    pub version_name: String,
    pub full_name: String,
    pub eot_size: u32,
    pub font_data_size: u32,
}

impl EotHeader {
    pub fn compressed(&self) -> bool {
        self.flags & FLAG_COMPRESSED != 0
    }

    pub fn obfuscated(&self) -> bool {
        self.flags & FLAG_XOR != 0
    }

    /// Rows for the Tech Specs table.
    pub fn rows(&self) -> Vec<Vec<String>> {
        const NAMES: [(u32, &str); 7] = [
            (0x1, "Subset"),
            (FLAG_COMPRESSED, "MicroType Express"),
            (0x10, "Fail if variation simulated"),
            (0x20, "EUDC embedded"),
            (0x40, "Validation tests"),
            (0x80, "Web object"),
            (FLAG_XOR, "XOR 0x50"),
        ];
        let names: Vec<&str> = NAMES.iter().filter(|(b, _)| self.flags & b != 0).map(|(_, n)| *n).collect();
        let flags = if names.is_empty() { format!("{:#X}", self.flags) } else { format!("{:#X}: {}", self.flags, names.join(", ")) };
        let row = |k: &str, v: String| vec![k.to_string(), v];
        let mut rows = vec![
            row("Version", format!("{:#010X}", self.version)),
            row("Flags", flags),
            row("Charset", labels::charset(self.charset).to_string()),
            row("Italic", if self.italic { "Yes" } else { "No" }.into()),
            row("Weight", self.weight.to_string()),
            row("fsType", labels::embedding(self.fs_type)),
            row("FamilyName", self.family.clone()),
            row("StyleName", self.style.clone()),
            row("VersionName", self.version_name.clone()),
            row("FullName", self.full_name.clone()),
            row("EOTSize", self.eot_size.to_string()),
            row("FontDataSize", self.font_data_size.to_string()),
        ];
        rows.retain(|r| !r[1].is_empty());
        rows
    }
}

/// An EOT file by its header: MagicNumber 0x504C at 34, a known version,
/// EOTSize not beyond the file.
pub fn looks_like(d: &[u8], file_len: usize) -> bool {
    let u32le = |at: usize| d.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    d.get(34..36) == Some(&[0x4C, 0x50])
        && u32le(8).is_some_and(|v| VERSIONS.contains(&v))
        && u32le(0).is_some_and(|size| size as usize >= 36 && size as usize <= file_len)
}

fn utf16(v: &[u16]) -> String {
    String::from_utf16_lossy(v).trim_end_matches('\0').trim().to_string()
}

/// The header and the TrueType font inside. A damaged file is an error,
/// never a crash (the decoder is a C port: its panics are caught).
pub fn unpack(data: &[u8]) -> Result<(EotHeader, Vec<u8>), String> {
    let meta = std::panic::catch_unwind(|| eot_parse::metadata::read_metadata(data))
        .map_err(|_| "damaged EOT header".to_string())?
        .map_err(|e| format!("EOT: {e:?}"))?;
    let start = meta.font_data_offset as usize;
    let end = start.checked_add(meta.font_data_size as usize).filter(|&e| e <= data.len()).ok_or("EOT: font data outside the file")?;
    let head = EotHeader {
        // The version as written in the file (eot-parse keeps its own numbering).
        version: data.get(8..12).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0),
        flags: meta.flags,
        charset: meta.charset as u8,
        italic: meta.italic,
        weight: meta.weight,
        fs_type: meta.permissions,
        family: utf16(&meta.family_name),
        style: utf16(&meta.style_name),
        version_name: utf16(&meta.version_name),
        full_name: utf16(&meta.full_name),
        eot_size: meta.total_size,
        font_data_size: meta.font_data_size,
    };
    let (compressed, xor) = (head.compressed(), head.obfuscated());
    let font = std::panic::catch_unwind(|| eot_parse::decode(&data[start..end], compressed, xor))
        .map_err(|_| "damaged EOT font data".to_string())?
        .map_err(|e| format!("EOT: {e:?}"))?;
    Ok((head, font))
}

/// An uncompressed EOT around `ttf` (for tests): version 0x00010000 header,
/// optional XOR obfuscation.
#[cfg(test)]
pub fn build(ttf: &[u8], xor: bool) -> Vec<u8> {
    let mut h = Vec::new();
    let name = |s: &str| {
        let mut v = Vec::new();
        let u: Vec<u8> = s.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        v.extend((u.len() as u16).to_le_bytes());
        v.extend(u);
        v
    };
    h.extend(0u32.to_le_bytes()); // EOTSize, set below
    h.extend((ttf.len() as u32).to_le_bytes()); // FontDataSize
    h.extend(0x0001_0000u32.to_le_bytes()); // Version
    h.extend((if xor { FLAG_XOR } else { 0 }).to_le_bytes()); // Flags
    h.extend([2, 11, 6, 3, 5, 4, 2, 2, 2, 4]); // PANOSE
    h.push(1); // Charset: DEFAULT
    h.push(0); // Italic
    h.extend(400u32.to_le_bytes()); // Weight
    h.extend(0u16.to_le_bytes()); // fsType
    h.extend(0x504Cu16.to_le_bytes()); // MagicNumber
    h.extend([0u8; 16]); // UnicodeRange
    h.extend([0u8; 8]); // CodePageRange
    h.extend(0u32.to_le_bytes()); // CheckSumAdjustment
    h.extend([0u8; 16]); // Reserved1-4
    h.extend(0u16.to_le_bytes()); // Padding1
    h.extend(name("Test Family"));
    h.extend(0u16.to_le_bytes()); // Padding2
    h.extend(name("Regular"));
    h.extend(0u16.to_le_bytes()); // Padding3
    h.extend(name("Version 1.0"));
    h.extend(0u16.to_le_bytes()); // Padding4
    h.extend(name("Test Family Regular"));
    let data: Vec<u8> = if xor { ttf.iter().map(|b| b ^ 0x50).collect() } else { ttf.to_vec() };
    h.extend(data);
    let total = h.len() as u32;
    h[..4].copy_from_slice(&total.to_le_bytes());
    h
}
