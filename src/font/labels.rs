//! Names for numbers in font tables (OpenType specification, Microsoft:
//! https://learn.microsoft.com/typography/opentype/spec/). Technical names
//! stay in English: they are the terms of the specification.

pub fn name_id(id: u16) -> &'static str {
    match id {
        0 => "Copyright",
        1 => "Family",
        2 => "Subfamily",
        3 => "Unique ID",
        4 => "Full name",
        5 => "Version",
        6 => "PostScript name",
        7 => "Trademark",
        8 => "Manufacturer",
        9 => "Designer",
        10 => "Description",
        11 => "Vendor URL",
        12 => "Designer URL",
        13 => "License",
        14 => "License URL",
        16 => "Typographic family",
        17 => "Typographic subfamily",
        18 => "Compatible full (Mac)",
        19 => "Sample text",
        20 => "PostScript CID findfont name",
        21 => "WWS family",
        22 => "WWS subfamily",
        23 => "Light background palette",
        24 => "Dark background palette",
        25 => "Variations PostScript prefix",
        256.. => "Font-specific",
        _ => "Reserved",
    }
}

pub fn platform(id: u16) -> &'static str {
    match id {
        0 => "Unicode",
        1 => "Macintosh",
        2 => "ISO",
        3 => "Windows",
        4 => "Custom",
        _ => "?",
    }
}

pub fn encoding(platform: u16, id: u16) -> String {
    let s = match (platform, id) {
        (0, 0) => "Unicode 1.0",
        (0, 1) => "Unicode 1.1",
        (0, 2) => "ISO/IEC 10646",
        (0, 3) => "Unicode BMP",
        (0, 4) => "Unicode full",
        (0, 5) => "Variation sequences",
        (0, 6) => "Unicode full (last resort)",
        (1, 0) => "Roman",
        (1, 1) => "Japanese",
        (1, 2) => "Chinese (Traditional)",
        (1, 3) => "Korean",
        (1, 4) => "Arabic",
        (1, 5) => "Hebrew",
        (1, 6) => "Greek",
        (1, 7) => "Russian",
        (1, 25) => "Chinese (Simplified)",
        (3, 0) => "Symbol",
        (3, 1) => "Unicode BMP",
        (3, 2) => "ShiftJIS",
        (3, 3) => "PRC",
        (3, 4) => "Big5",
        (3, 5) => "Wansung",
        (3, 6) => "Johab",
        (3, 10) => "Unicode full",
        _ => return id.to_string(),
    };
    s.to_string()
}

/// Language of a name record: BCP 47 tag with the numeric id.
pub fn language(platform: u16, id: u16, lang_tags: &[String]) -> String {
    if id >= 0x8000 {
        let i = (id - 0x8000) as usize;
        return match lang_tags.get(i) {
            Some(t) => format!("{t} (tag {i})"),
            None => format!("{id:#06X}"),
        };
    }
    match read_fonts::tables::name::language_id_to_bcp47(platform, id) {
        Some(t) if platform == 3 => format!("{t} ({id:#06X})"),
        Some(t) => format!("{t} ({id})"),
        None if platform == 3 => format!("{id:#06X}"),
        None => id.to_string(),
    }
}

pub fn weight_class(w: u16) -> &'static str {
    match w {
        0..=149 => "Thin",
        150..=249 => "Extra-light",
        250..=349 => "Light",
        350..=449 => "Normal",
        450..=549 => "Medium",
        550..=649 => "Semi-bold",
        650..=749 => "Bold",
        750..=849 => "Extra-bold",
        _ => "Black",
    }
}

/// Style name as Windows builds it from a weight and an italic flag.
pub fn style_from(weight: u16, italic: bool) -> String {
    match (weight >= 600, italic) {
        (false, false) => "Regular".into(),
        (true, false) => "Bold".into(),
        (false, true) => "Italic".into(),
        (true, true) => "Bold Italic".into(),
    }
}

pub fn width_class(w: u16) -> &'static str {
    match w {
        1 => "Ultra-condensed",
        2 => "Extra-condensed",
        3 => "Condensed",
        4 => "Semi-condensed",
        5 => "Normal",
        6 => "Semi-expanded",
        7 => "Expanded",
        8 => "Extra-expanded",
        9 => "Ultra-expanded",
        _ => "?",
    }
}

/// OS/2 fsType: embedding permissions.
pub fn embedding(fs_type: u16) -> String {
    let base = match fs_type & 0x000F {
        0 => "Installable",
        v if v & 0x0008 != 0 => "Editable",
        v if v & 0x0004 != 0 => "Preview & Print",
        v if v & 0x0002 != 0 => "Restricted License",
        _ => "Installable",
    };
    let mut parts = vec![base.to_string()];
    if fs_type & 0x0100 != 0 {
        parts.push("no subsetting".into());
    }
    if fs_type & 0x0200 != 0 {
        parts.push("bitmap embedding only".into());
    }
    parts.join(", ")
}

/// Names of the set bits; `names[i]` = name of bit i ("" = reserved).
pub fn bits(value: u32, names: &[&str]) -> String {
    let mut out: Vec<String> = Vec::new();
    for i in 0..32 {
        if value & (1 << i) != 0 {
            match names.get(i).copied() {
                Some(n) if !n.is_empty() => out.push(n.to_string()),
                _ => out.push(format!("bit {i}")),
            }
        }
    }
    if out.is_empty() { format!("{value:#06X}") } else { format!("{value:#06X}: {}", out.join(", ")) }
}

pub const FS_SELECTION: &[&str] =
    &["Italic", "Underscore", "Negative", "Outlined", "Strikeout", "Bold", "Regular", "Use typo metrics", "WWS", "Oblique"];

pub const MAC_STYLE: &[&str] = &["Bold", "Italic", "Underline", "Outline", "Shadow", "Condensed", "Extended"];

pub const HEAD_FLAGS: &[&str] = &[
    "Baseline at y=0",
    "Left sidebearing at x=0",
    "Instructions depend on point size",
    "Integer ppem",
    "Instructions may alter advance width",
    "",
    "",
    "",
    "",
    "",
    "",
    "Lossless font data",
    "Converted",
    "Optimized for ClearType",
    "Last resort font",
];

/// OS/2 ulCodePageRange1 and 2: (bit, short name, code page).
pub const CODE_PAGES: &[(u32, &str, &str)] = &[
    (0, "Latin 1", "1252"),
    (1, "Latin 2", "1250"),
    (2, "Cyrillic", "1251"),
    (3, "Greek", "1253"),
    (4, "Turkish", "1254"),
    (5, "Hebrew", "1255"),
    (6, "Arabic", "1256"),
    (7, "Baltic", "1257"),
    (8, "Vietnamese", "1258"),
    (16, "Thai", "874"),
    (17, "Japanese", "932"),
    (18, "Chinese Simplified", "936"),
    (19, "Korean Wansung", "949"),
    (20, "Chinese Traditional", "950"),
    (21, "Korean Johab", "1361"),
    (29, "Macintosh Roman", "Mac"),
    (30, "OEM", "OEM"),
    (31, "Symbol", "Symbol"),
    (48, "IBM Greek", "869"),
    (49, "MS-DOS Russian", "866"),
    (50, "MS-DOS Nordic", "865"),
    (51, "Arabic DOS", "864"),
    (52, "MS-DOS Canadian French", "863"),
    (53, "Hebrew DOS", "862"),
    (54, "MS-DOS Icelandic", "861"),
    (55, "MS-DOS Portuguese", "860"),
    (56, "IBM Turkish", "857"),
    (57, "IBM Cyrillic", "855"),
    (58, "Latin 2 DOS", "852"),
    (59, "MS-DOS Baltic", "775"),
    (60, "Greek DOS", "737"),
    (61, "Arabic ASMO 708", "708"),
    (62, "Latin 1 DOS", "850"),
    (63, "US", "437"),
];

/// Code pages claimed by the font (bits 0–21: the Windows ANSI ones).
pub fn code_pages(range1: u32, range2: u32, windows_only: bool) -> Vec<&'static str> {
    let bits = (range2 as u64) << 32 | range1 as u64;
    CODE_PAGES
        .iter()
        .filter(|(b, _, _)| !windows_only || *b <= 21)
        .filter(|(b, _, _)| bits & (1u64 << b) != 0)
        .map(|(_, n, _)| *n)
        .collect()
}

/// Windows character set of FNT/PFM headers (dfCharSet).
pub fn charset(cs: u8) -> &'static str {
    match cs {
        0 => "ANSI (Western)",
        1 => "Default",
        2 => "Symbol",
        77 => "Mac",
        128 => "Shift JIS",
        129 => "Hangul",
        130 => "Johab",
        134 => "GB 2312",
        136 => "Big5",
        161 => "Greek",
        162 => "Turkish",
        163 => "Vietnamese",
        177 => "Hebrew",
        178 => "Arabic",
        186 => "Baltic",
        204 => "Cyrillic",
        222 => "Thai",
        238 => "Eastern Europe",
        255 => "OEM",
        _ => "?",
    }
}

/// head.created / modified: seconds since 1904-01-01 00:00 UTC.
pub fn long_date_time(secs: i64) -> String {
    // Days between 1904-01-01 and 1970-01-01.
    const EPOCH_DIFF_DAYS: i64 = 24107;
    if secs <= 0 {
        return String::new();
    }
    let days = secs.div_euclid(86400) - EPOCH_DIFF_DAYS;
    let rem = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    if !(1904..=9999).contains(&y) {
        return String::new();
    }
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Days since 1970-01-01 to (year, month, day). Howard Hinnant's algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Human-readable name of an sfnt table tag (OpenType specification, Apple AAT,
/// Graphite, and common font-tool tables). Unknown tags return "".
pub fn table_name(tag: &str) -> &'static str {
    match tag {
        // Required OpenType tables
        "cmap" => "Character to glyph mapping",
        "head" => "Font header",
        "hhea" => "Horizontal header",
        "hmtx" => "Horizontal metrics",
        "maxp" => "Maximum profile",
        "name" => "Naming table",
        "OS/2" => "OS/2 and Windows metrics",
        "post" => "PostScript",
        // TrueType outlines
        "cvt " | "cvt" => "Control value",
        "fpgm" => "Font program",
        "glyf" => "Glyph data",
        "loca" => "Index to location",
        "prep" => "CVT program",
        "gasp" => "Grid-fitting and scan-conversion",
        // CFF / PostScript outlines
        "CFF " | "CFF" => "Compact Font Format",
        "CFF2" => "Compact Font Format 2",
        "VORG" => "Vertical origin",
        // SVG outlines
        "SVG " | "SVG" => "Scalable Vector Graphics",
        // Bitmap glyphs
        "EBDT" => "Embedded bitmap data",
        "EBLC" => "Embedded bitmap location",
        "EBSC" => "Embedded bitmap scaling",
        "CBDT" => "Color bitmap data",
        "CBLC" => "Color bitmap location",
        "sbix" => "Standard bitmap graphics",
        // Advanced typographic (OpenType Layout)
        "BASE" => "Baseline data",
        "GDEF" => "Glyph definition",
        "GPOS" => "Glyph positioning",
        "GSUB" => "Glyph substitution",
        "JSTF" => "Justification data",
        "MATH" => "Mathematical typesetting",
        // OpenType font variations
        "avar" => "Axis variations",
        "cvar" => "CVT variations",
        "fvar" => "Font variations",
        "gvar" => "Glyph variations",
        "HVAR" => "Horizontal metrics variations",
        "MVAR" => "Metrics variations",
        "STAT" => "Style attributes",
        "VVAR" => "Vertical metrics variations",
        // Color fonts
        "COLR" => "Color table",
        "CPAL" => "Color palette",
        // Other OpenType tables
        "DSIG" => "Digital signature",
        "hdmx" => "Horizontal device metrics",
        "kern" => "Kerning",
        "LTSH" => "Linear threshold",
        "MERG" => "Merge",
        "meta" => "Metadata",
        "PCLT" => "PCL 5 data",
        "VDMX" => "Vertical device metrics",
        "vhea" => "Vertical header",
        "vmtx" => "Vertical metrics",
        // Apple AAT / TrueType GX
        "acnt" => "Accent attachment",
        "ankr" => "Anchor point",
        "bdat" => "Bitmap data (Apple)",
        "bhed" => "Bitmap font header",
        "bloc" => "Bitmap location (Apple)",
        "bsln" => "Baseline (Apple)",
        "cidg" => "CID to glyph mapping",
        "CID " | "CID" => "Apple sfnt-wrapped CID",
        "fdsc" => "Font descriptor",
        "feat" => "Feature name (AAT)",
        "fmtx" => "Font metrics",
        "fond" => "Font family compatibility",
        "gcid" => "Glyph to CID mapping",
        "hsty" => "Horizontal style",
        "just" => "Justification (AAT)",
        "kerx" => "Extended kerning",
        "lcar" => "Ligature caret",
        "ltag" => "Language tag",
        "mort" => "Glyph metamorphosis",
        "morx" => "Extended glyph metamorphosis",
        "opbd" => "Optical bounds",
        "prop" => "Glyph properties",
        "trak" => "Tracking",
        "TYP1" => "Apple sfnt-wrapped Type 1",
        "Zapf" => "Glyph reference (AAT)",
        // Graphite (SIL)
        "Feat" => "Graphite features",
        "Glat" => "Graphite glyph attributes",
        "Gloc" => "Graphite glyph locations",
        "Silf" => "Graphite rendering rules",
        "Sill" => "Graphite languages",
        // Common tool / legacy tables
        "FFTM" => "FontForge Time Stamp",
        "PfEd" => "FontForge private data",
        "TeX " | "TeX" => "FontForge TeX metrics",
        "BDF " | "BDF" => "X11 BDF properties",
        "Debg" => "Debug info",
        "SING" => "Smart Independent Glyphlet",
        "META" => "Metadata (legacy)",
        "TSI0" => "VTT hinting index",
        "TSI1" => "VTT hinting source",
        "TSI2" => "VTT hinting index (extra)",
        "TSI3" => "VTT hinting source (extra)",
        "TSI5" => "VTT character groups",
        "TSIB" => "VTT BASE source",
        "TSID" => "VTT GDEF source",
        "TSIP" => "VTT GPOS source",
        "TSIS" => "VTT GSUB source",
        "TSIV" => "VTT variation source",
        "TTFA" => "ttfautohint parameters",
        "VTT " | "VTT" => "Visual TrueType data",
        "webf" => "Webfont metadata",
        _ => "",
    }
}

/// A number without trailing zeros: 1.5, 2, 0.001.
pub fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        // 1904-01-01 + 1 day.
        assert_eq!(long_date_time(86400), "1904-01-02 00:00:00");
        // 2000-01-01 00:00:00 UTC = 3029529600 since 1904.
        assert_eq!(long_date_time(3_029_529_600), "2000-01-01 00:00:00");
        assert_eq!(long_date_time(0), "");
    }

    #[test]
    fn embedding_and_bits() {
        assert_eq!(embedding(0), "Installable");
        assert_eq!(embedding(0x0004), "Preview & Print");
        assert_eq!(embedding(0x0308), "Editable, no subsetting, bitmap embedding only");
        assert_eq!(bits(0x0041, FS_SELECTION), "0x0041: Italic, Regular");
        assert_eq!(code_pages(0b101, 1 << 31, true), ["Latin 1", "Cyrillic"]);
        assert_eq!(code_pages(0, 1 << 31, false), ["US"]);
        assert_eq!(num(1.5), "1.5");
        assert_eq!(num(-12.0), "-12");
    }

    #[test]
    fn languages() {
        assert_eq!(language(3, 0x0409, &[]), "en-US (0x0409)");
        assert_eq!(language(1, 0, &[]), "en (0)");
        assert_eq!(language(3, 0x8001, &["de".into(), "fr".into()]), "fr (tag 1)");
    }

    #[test]
    fn table_names() {
        assert_eq!(table_name("head"), "Font header");
        assert_eq!(table_name("DSIG"), "Digital signature");
        assert_eq!(table_name("FFTM"), "FontForge Time Stamp");
        assert_eq!(table_name("GDEF"), "Glyph definition");
        assert_eq!(table_name("GPOS"), "Glyph positioning");
        assert_eq!(table_name("GSUB"), "Glyph substitution");
        assert_eq!(table_name("cvt "), "Control value");
        assert_eq!(table_name("CFF "), "Compact Font Format");
        assert_eq!(table_name("ZZZZ"), "");
    }
}
