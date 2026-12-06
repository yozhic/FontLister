//! Info for sfnt fonts (TrueType, OpenType, collections; WOFF, WOFF2 and
//! DFONT after unpacking). The table directory and the name table come from
//! read-fonts; fixed-layout tables are read by offsets from the specification.

use read_fonts::{FontRef, TableProvider};

use super::be::Be;
use super::labels::{self, bits, num};
use super::model::{InfoDoc, Section};
use crate::i18n::tr;

/// One name record, decoded.
#[derive(Clone, Debug)]
pub struct NameEntry {
    pub platform: u16,
    pub encoding: u16,
    pub language: u16,
    pub name_id: u16,
    pub value: String,
}

/// All name records in table order, and the language tags (name format 1).
pub fn names(font: &FontRef) -> (Vec<NameEntry>, Vec<String>) {
    let Ok(name) = font.name() else { return (Vec::new(), Vec::new()) };
    let data = name.string_data();
    let mut out = Vec::new();
    for r in name.name_record() {
        let value = match r.string(data) {
            Ok(s) => s.chars().collect::<String>(),
            Err(_) => continue,
        };
        out.push(NameEntry {
            platform: r.platform_id(),
            encoding: r.encoding_id(),
            language: r.language_id(),
            name_id: r.name_id().to_u16(),
            value,
        });
    }
    let tags = name
        .lang_tag_record()
        .map(|recs| recs.iter().filter_map(|t| t.lang_tag(data).ok()).map(|s| s.chars().collect()).collect())
        .unwrap_or_default();
    (out, tags)
}

/// Best record for a name id: Windows English (US), then any Windows English,
/// then Unicode, then Mac English, then any.
pub fn best_name(names: &[NameEntry], id: u16) -> Option<String> {
    let of_id: Vec<&NameEntry> = names.iter().filter(|n| n.name_id == id && !n.value.trim().is_empty()).collect();
    let rank = |n: &NameEntry| match (n.platform, n.language) {
        (3, 0x0409) => 0,
        (3, l) if l & 0xFF == 0x09 => 1,
        (0, _) => 2,
        (1, 0) => 3,
        (3, _) => 4,
        _ => 5,
    };
    of_id.into_iter().min_by_key(|n| rank(n)).map(|n| n.value.clone())
}

fn table<'a>(font: &FontRef<'a>, tag: &[u8; 4]) -> Option<Be<'a>> {
    font.table_data(read_fonts::types::Tag::new(tag)).map(|d| Be(d.as_bytes()))
}

fn has(font: &FontRef, tag: &[u8; 4]) -> bool {
    font.table_data(read_fonts::types::Tag::new(tag)).is_some()
}

/// What wraps the font in the file, for the Format line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrapper {
    None,
    Collection,
    Woff,
    Woff2,
    Dfont,
}

/// Outline format and extras: "OpenType (CFF), variable".
pub fn format_text(font: &FontRef, wrapper: Wrapper, is_otc: bool) -> String {
    let outlines = if has(font, b"CFF2") {
        "OpenType (CFF2)"
    } else if has(font, b"CFF ") {
        "OpenType (CFF)"
    } else if has(font, b"glyf") {
        if has(font, b"GSUB") || has(font, b"GPOS") || has(font, b"DSIG") { "OpenType (TrueType)" } else { "TrueType" }
    } else if has(font, b"CBDT") || has(font, b"sbix") || has(font, b"EBDT") {
        "OpenType (bitmap)"
    } else {
        "sfnt"
    };
    let mut parts = vec![outlines.to_string()];
    if has(font, b"fvar") {
        parts.push("variable".into());
    }
    let mut color = Vec::new();
    if let Some(colr) = table(font, b"COLR") {
        color.push(format!("COLR v{}", colr.u16(0).unwrap_or(0)));
    }
    for (tag, label) in [(b"SVG ", "SVG"), (b"sbix", "sbix"), (b"CBDT", "CBDT")] {
        if has(font, tag) {
            color.push(label.to_string());
        }
    }
    if !color.is_empty() {
        parts.push(format!("color: {}", color.join(", ")));
    }
    match wrapper {
        Wrapper::None => {}
        Wrapper::Collection => parts.push(if is_otc { "in OpenType Collection" } else { "in TrueType Collection" }.into()),
        Wrapper::Woff => parts.push("in WOFF".into()),
        Wrapper::Woff2 => parts.push("in WOFF2".into()),
        Wrapper::Dfont => parts.push("in Mac DFONT".into()),
    }
    parts.join(", ")
}

/// Feature tags of GSUB and GPOS, sorted, without repeats.
pub fn feature_tags(font: &FontRef) -> Vec<String> {
    let mut tags = Vec::new();
    for t in [b"GSUB", b"GPOS"] {
        if let Some(l) = table(font, t) {
            tags.extend(layout_features(l).into_iter().map(|f| f.0.trim().to_string()));
        }
    }
    tags.sort();
    tags.dedup();
    tags
}

/// FeatureList of a GSUB/GPOS table: (tag, number of lookups).
fn layout_features(t: Be) -> Vec<(String, u16)> {
    let Some(off) = t.u16(6).filter(|&o| o != 0) else { return Vec::new() };
    let Some(fl) = t.from(off as usize) else { return Vec::new() };
    let n = fl.u16(0).unwrap_or(0) as usize;
    (0..n)
        .filter_map(|i| {
            let tag = fl.tag(2 + i * 6)?;
            let f_off = fl.u16(2 + i * 6 + 4)? as usize;
            Some((tag, fl.u16(f_off + 2).unwrap_or(0)))
        })
        .collect()
}

/// ScriptList of a GSUB/GPOS table: (script tag, language tags).
fn layout_scripts(t: Be) -> Vec<(String, Vec<String>)> {
    let Some(off) = t.u16(4).filter(|&o| o != 0) else { return Vec::new() };
    let Some(sl) = t.from(off as usize) else { return Vec::new() };
    let n = sl.u16(0).unwrap_or(0) as usize;
    (0..n)
        .filter_map(|i| {
            let tag = sl.tag(2 + i * 6)?;
            let s = sl.from(sl.u16(2 + i * 6 + 4)? as usize)?;
            let mut langs = Vec::new();
            if s.u16(0).is_some_and(|d| d != 0) {
                langs.push("dflt".to_string());
            }
            let ln = s.u16(2).unwrap_or(0) as usize;
            langs.extend((0..ln).filter_map(|j| s.tag(4 + j * 6)).map(|l| l.trim_end().to_string()));
            Some((tag.trim_end().to_string(), langs))
        })
        .collect()
}

fn kerning(font: &FontRef) -> bool {
    has(font, b"kern") || feature_tags(font).iter().any(|t| t == "kern")
}

/// Languages claimed by the font: the `meta` table (dlng) if present, else
/// the Windows code pages of OS/2.
fn languages(font: &FontRef) -> String {
    if let Some(dlng) = meta_entries(font).into_iter().find(|(t, _)| t == "dlng").map(|(_, v)| v) {
        return dlng;
    }
    match table(font, b"OS/2") {
        Some(os2) if os2.u16(0).unwrap_or(0) >= 1 => {
            labels::code_pages(os2.u32(78).unwrap_or(0), os2.u32(82).unwrap_or(0), true).join(", ")
        }
        _ => String::new(),
    }
}

/// The `meta` table: (tag, text) for dlng and slng; other tags: size.
fn meta_entries(font: &FontRef) -> Vec<(String, String)> {
    let Some(m) = table(font, b"meta") else { return Vec::new() };
    let n = m.u32(12).unwrap_or(0) as usize;
    (0..n.min(64))
        .filter_map(|i| {
            let at = 16 + i * 12;
            let tag = m.tag(at)?;
            let off = m.u32(at + 4)? as usize;
            let len = m.u32(at + 8)? as usize;
            let data = m.bytes(off, len)?;
            let text = if tag == "dlng" || tag == "slng" {
                String::from_utf8_lossy(data).into_owned()
            } else {
                format!("{len} bytes")
            };
            Some((tag, text))
        })
        .collect()
}

/// The Info document for one face.
pub fn info(font: &FontRef, wrapper: Wrapper, is_otc: bool, faces: usize) -> InfoDoc {
    let (names, lang_tags) = names(font);
    let n = |id| best_name(&names, id).unwrap_or_default();
    let os2 = table(font, b"OS/2");

    let family = n(1);
    let style = n(2);
    let title = [family.as_str(), style.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");

    let mut general = Section::new(tr("SecGeneral"));
    general.field(tr("Family"), family.clone());
    general.field(tr("Style"), style.clone());
    general.field(tr("Version"), n(5));
    general.field(tr("Glyphs"), table(font, b"maxp").and_then(|m| m.u16(4)).map(|g| g.to_string()).unwrap_or_default());
    general.field(tr("Faces"), faces.to_string());
    general.field(tr("FullName"), n(4));
    general.field(tr("PostscriptName"), n(6));

    let mut creator = Section::new(tr("SecCreator"));
    creator.field(tr("CreationDate"), table(font, b"head").and_then(|h| h.i64(20)).map(labels::long_date_time).unwrap_or_default());
    creator.field(tr("Description"), n(10));
    creator.field(tr("Designer"), n(9));
    creator.field(tr("Manufacturer"), n(8));
    creator.field(tr("Vendor"), os2.and_then(|o| o.tag(58)).map(|t| t.trim().to_string()).unwrap_or_default());
    creator.field(tr("DesignerUrl"), n(12));
    creator.field(tr("VendorUrl"), n(11));

    let mut legal = Section::new(tr("SecLegal"));
    legal.field(tr("Copyright"), n(0));
    legal.field(tr("Trademark"), n(7));
    legal.field(tr("LicenseUrl"), n(14));
    legal.field(tr("License"), n(13));
    legal.field(tr("Embedding"), os2.and_then(|o| o.u16(8)).map(labels::embedding).unwrap_or_default());

    let mut details = Section::new(tr("SecDetails"));
    details.field(tr("Format"), format_text(font, wrapper, is_otc));
    details.field(tr("Kerning"), tr(if kerning(font) { "Yes" } else { "No" }));
    details.field(tr("Features"), feature_tags(font).join(" "));
    details.field(tr("Languages"), languages(font));

    let mut tech = Section::new(tr("SecTechSpecs"));
    tech_specs(&mut tech, font, &names, &lang_tags);

    InfoDoc { title, sections: vec![general, creator, legal, details, tech] }
}

fn tech_specs(s: &mut Section, font: &FontRef, names: &[NameEntry], lang_tags: &[String]) {
    // Names: the whole table in order.
    s.heading("name — Naming table");
    let rows = names
        .iter()
        .enumerate()
        .map(|(i, e)| {
            vec![
                i.to_string(),
                format!("{} {}", e.name_id, labels::name_id(e.name_id)),
                format!("{} {}", e.platform, labels::platform(e.platform)),
                labels::encoding(e.platform, e.encoding),
                labels::language(e.platform, e.language, lang_tags),
                e.value.clone(),
            ]
        })
        .collect();
    s.grid(&["#", "Name ID", "Platform", "Encoding", "Language", "Value"], rows);

    // Table directory.
    s.heading("Tables");
    let rows = font
        .table_directory()
        .table_records()
        .iter()
        .map(|r| {
            vec![
                r.tag().to_string(),
                format!("{:#010X}", r.checksum()),
                r.offset().to_string(),
                r.length().to_string(),
            ]
        })
        .collect();
    s.grid(&["Tag", "Checksum", "Offset", "Length"], rows);

    if let Some(t) = table(font, b"head") {
        head(s, t);
    }
    if let Some(t) = table(font, b"hhea") {
        hhea(s, t, "hhea — Horizontal header");
    }
    if let Some(t) = table(font, b"vhea") {
        hhea(s, t, "vhea — Vertical header");
    }
    if let Some(t) = table(font, b"maxp") {
        maxp(s, t);
    }
    if let Some(t) = table(font, b"OS/2") {
        os2(s, t);
    }
    if let Some(t) = table(font, b"post") {
        post(s, t);
    }
    if let Some(t) = table(font, b"cmap") {
        cmap(s, t);
    }
    if let Some(t) = table(font, b"fvar") {
        fvar(s, t, names);
    }
    for tag in [b"GSUB", b"GPOS"] {
        if let Some(t) = table(font, tag) {
            layout(s, t, tag);
        }
    }
    if let Some(t) = table(font, b"gasp") {
        gasp(s, t);
    }
    let meta = meta_entries(font);
    if !meta.is_empty() {
        s.heading("meta — Metadata");
        for (k, v) in meta {
            s.field(k, v);
        }
    }
    if let Some(t) = table(font, b"DSIG") {
        s.heading("DSIG — Digital signature");
        s.field("version", t.u32(0).map(|v| v.to_string()).unwrap_or_default());
        s.field("numSignatures", t.u16(4).map(|v| v.to_string()).unwrap_or_default());
    }
    if let Some(t) = table(font, b"COLR") {
        s.heading("COLR — Color table");
        s.field("version", t.u16(0).map(|v| v.to_string()).unwrap_or_default());
        s.field("numBaseGlyphRecords", t.u16(2).map(|v| v.to_string()).unwrap_or_default());
        s.field("numLayerRecords", t.u16(12).map(|v| v.to_string()).unwrap_or_default());
    }
    if let Some(t) = table(font, b"CPAL") {
        s.heading("CPAL — Color palette");
        s.field("version", t.u16(0).map(|v| v.to_string()).unwrap_or_default());
        s.field("numPaletteEntries", t.u16(2).map(|v| v.to_string()).unwrap_or_default());
        s.field("numPalettes", t.u16(4).map(|v| v.to_string()).unwrap_or_default());
    }
}

fn opt<T: ToString>(v: Option<T>) -> String {
    v.map(|v| v.to_string()).unwrap_or_default()
}

fn head(s: &mut Section, t: Be) {
    s.heading("head — Font header");
    s.field("version", opt(t.u16(0).zip(t.u16(2)).map(|(a, b)| format!("{a}.{b}"))));
    s.field("fontRevision", opt(t.fixed(4).map(|v| format!("{v:.3}"))));
    s.field("checksumAdjustment", opt(t.u32(8).map(|v| format!("{v:#010X}"))));
    s.field("magicNumber", opt(t.u32(12).map(|v| format!("{v:#010X}"))));
    s.field("flags", opt(t.u16(16).map(|v| bits(v as u32, labels::HEAD_FLAGS))));
    s.field("unitsPerEm", opt(t.u16(18)));
    s.field("created", opt(t.i64(20).map(labels::long_date_time)));
    s.field("modified", opt(t.i64(28).map(labels::long_date_time)));
    s.field("xMin, yMin, xMax, yMax", opt(t.i16(36).zip(t.i16(38)).zip(t.i16(40).zip(t.i16(42))).map(|((a, b), (c, d))| format!("{a}, {b}, {c}, {d}"))));
    s.field("macStyle", opt(t.u16(44).map(|v| bits(v as u32, labels::MAC_STYLE))));
    s.field("lowestRecPPEM", opt(t.u16(46)));
    s.field("fontDirectionHint", opt(t.i16(48)));
    s.field("indexToLocFormat", opt(t.i16(50)));
    s.field("glyphDataFormat", opt(t.i16(52)));
}

fn hhea(s: &mut Section, t: Be, title: &str) {
    s.heading(title);
    let vertical = title.starts_with("vhea");
    let (asc, desc, gap, max, min1, min2, ext) = if vertical {
        ("vertTypoAscender", "vertTypoDescender", "vertTypoLineGap", "advanceHeightMax", "minTopSideBearing", "minBottomSideBearing", "yMaxExtent")
    } else {
        ("ascender", "descender", "lineGap", "advanceWidthMax", "minLeftSideBearing", "minRightSideBearing", "xMaxExtent")
    };
    s.field("version", opt(t.u16(0).zip(t.u16(2)).map(|(a, b)| format!("{a}.{b}"))));
    s.field(asc, opt(t.i16(4)));
    s.field(desc, opt(t.i16(6)));
    s.field(gap, opt(t.i16(8)));
    s.field(max, opt(t.u16(10)));
    s.field(min1, opt(t.i16(12)));
    s.field(min2, opt(t.i16(14)));
    s.field(ext, opt(t.i16(16)));
    s.field("caretSlopeRise", opt(t.i16(18)));
    s.field("caretSlopeRun", opt(t.i16(20)));
    s.field("caretOffset", opt(t.i16(22)));
    s.field(if vertical { "numOfLongVerMetrics" } else { "numberOfHMetrics" }, opt(t.u16(34)));
}

fn maxp(s: &mut Section, t: Be) {
    s.heading("maxp — Maximum profile");
    let v = t.u32(0).unwrap_or(0);
    s.field("version", if v == 0x00005000 { "0.5".into() } else { opt(t.fixed(0).map(num)) });
    s.field("numGlyphs", opt(t.u16(4)));
    if v == 0x00010000 {
        let keys = [
            "maxPoints",
            "maxContours",
            "maxCompositePoints",
            "maxCompositeContours",
            "maxZones",
            "maxTwilightPoints",
            "maxStorage",
            "maxFunctionDefs",
            "maxInstructionDefs",
            "maxStackElements",
            "maxSizeOfInstructions",
            "maxComponentElements",
            "maxComponentDepth",
        ];
        for (i, k) in keys.iter().enumerate() {
            s.field(*k, opt(t.u16(6 + i * 2)));
        }
    }
}

fn os2(s: &mut Section, t: Be) {
    s.heading("OS/2 — OS/2 and Windows metrics");
    let ver = t.u16(0).unwrap_or(0);
    s.field("version", ver.to_string());
    s.field("xAvgCharWidth", opt(t.i16(2)));
    s.field("usWeightClass", opt(t.u16(4).map(|w| format!("{w} {}", labels::weight_class(w)))));
    s.field("usWidthClass", opt(t.u16(6).map(|w| format!("{w} {}", labels::width_class(w)))));
    s.field("fsType", opt(t.u16(8).map(|v| format!("{v:#06X}: {}", labels::embedding(v)))));
    let pair = |a: usize| opt(t.i16(a).zip(t.i16(a + 2)).map(|(x, y)| format!("{x}, {y}")));
    s.field("ySubscriptXSize, YSize", pair(10));
    s.field("ySubscriptXOffset, YOffset", pair(14));
    s.field("ySuperscriptXSize, YSize", pair(18));
    s.field("ySuperscriptXOffset, YOffset", pair(22));
    s.field("yStrikeoutSize, Position", pair(26));
    s.field("sFamilyClass", opt(t.i16(30).map(|v| format!("{} / {}", v >> 8, v & 0xFF))));
    s.field("panose", opt(t.bytes(32, 10).map(|b| b.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "))));
    let ur: Vec<u32> = (0..4).filter_map(|i| t.u32(42 + i * 4)).collect();
    s.field("ulUnicodeRange1–4", ur.iter().map(|v| format!("{v:08X}")).collect::<Vec<_>>().join(" "));
    s.field("achVendID", opt(t.tag(58)));
    s.field("fsSelection", opt(t.u16(62).map(|v| bits(v as u32, labels::FS_SELECTION))));
    s.field("usFirstCharIndex, usLastCharIndex", opt(t.u16(64).zip(t.u16(66)).map(|(a, b)| format!("U+{a:04X}, U+{b:04X}"))));
    s.field("sTypoAscender, Descender, LineGap", opt(t.i16(68).zip(t.i16(70)).zip(t.i16(72)).map(|((a, b), c)| format!("{a}, {b}, {c}"))));
    s.field("usWinAscent, usWinDescent", opt(t.u16(74).zip(t.u16(76)).map(|(a, b)| format!("{a}, {b}"))));
    if ver >= 1 {
        let (r1, r2) = (t.u32(78).unwrap_or(0), t.u32(82).unwrap_or(0));
        let pages: Vec<String> = labels::CODE_PAGES
            .iter()
            .filter(|(b, _, _)| ((r2 as u64) << 32 | r1 as u64) & (1u64 << b) != 0)
            .map(|(_, n, cp)| if n == cp { n.to_string() } else { format!("{n} ({cp})") })
            .collect();
        s.field("ulCodePageRange1–2", format!("{r1:08X} {r2:08X}: {}", pages.join(", ")));
    }
    if ver >= 2 {
        s.field("sxHeight", opt(t.i16(86)));
        s.field("sCapHeight", opt(t.i16(88)));
        s.field("usDefaultChar", opt(t.u16(90).map(|v| format!("U+{v:04X}"))));
        s.field("usBreakChar", opt(t.u16(92).map(|v| format!("U+{v:04X}"))));
        s.field("usMaxContext", opt(t.u16(94)));
    }
    if ver >= 5 {
        s.field("usLowerOpticalPointSize", opt(t.u16(96).map(|v| num(v as f64 / 20.0))));
        s.field("usUpperOpticalPointSize", opt(t.u16(98).map(|v| num(v as f64 / 20.0))));
    }
}

fn post(s: &mut Section, t: Be) {
    s.heading("post — PostScript");
    let v = t.u32(0).unwrap_or(0);
    let ver = match v {
        0x00010000 => "1.0",
        0x00020000 => "2.0",
        0x00025000 => "2.5",
        0x00030000 => "3.0",
        _ => "?",
    };
    s.field("version", ver);
    s.field("italicAngle", opt(t.fixed(4).map(num)));
    s.field("underlinePosition", opt(t.i16(8)));
    s.field("underlineThickness", opt(t.i16(10)));
    s.field("isFixedPitch", opt(t.u32(12)));
    if v == 0x00020000 {
        s.field("numGlyphs", opt(t.u16(32)));
    }
}

fn cmap(s: &mut Section, t: Be) {
    s.heading("cmap — Character to glyph mapping");
    let n = t.u16(2).unwrap_or(0) as usize;
    let rows = (0..n)
        .filter_map(|i| {
            let at = 4 + i * 8;
            let p = t.u16(at)?;
            let e = t.u16(at + 2)?;
            let off = t.u32(at + 4)? as usize;
            let format = t.u16(off)?;
            Some(vec![
                format!("{p} {}", labels::platform(p)),
                labels::encoding(p, e),
                format.to_string(),
                off.to_string(),
            ])
        })
        .collect();
    s.grid(&["Platform", "Encoding", "Format", "Offset"], rows);
}

fn fvar(s: &mut Section, t: Be, names: &[NameEntry]) {
    s.heading("fvar — Font variations");
    let axes_off = t.u16(4).unwrap_or(0) as usize;
    let axis_count = t.u16(8).unwrap_or(0) as usize;
    let axis_size = t.u16(10).unwrap_or(20) as usize;
    let inst_count = t.u16(12).unwrap_or(0) as usize;
    let inst_size = t.u16(14).unwrap_or(0) as usize;
    let name = |id: u16| best_name(names, id).unwrap_or_else(|| id.to_string());
    let rows = (0..axis_count)
        .filter_map(|i| {
            let a = axes_off + i * axis_size;
            Some(vec![
                t.tag(a)?,
                name(t.u16(a + 18)?),
                num(t.fixed(a + 4)?),
                num(t.fixed(a + 8)?),
                num(t.fixed(a + 12)?),
                if t.u16(a + 16)? & 1 != 0 { "hidden".into() } else { String::new() },
            ])
        })
        .collect();
    s.grid(&["Axis", "Name", "Min", "Default", "Max", "Flags"], rows);
    let inst_off = axes_off + axis_count * axis_size;
    let rows = (0..inst_count)
        .filter_map(|i| {
            let a = inst_off + i * inst_size;
            let coords: Vec<String> = (0..axis_count).filter_map(|j| t.fixed(a + 4 + j * 4).map(num)).collect();
            let ps = if inst_size >= 4 + axis_count * 4 + 2 {
                t.u16(a + 4 + axis_count * 4).filter(|&id| id != 0xFFFF).map(name).unwrap_or_default()
            } else {
                String::new()
            };
            Some(vec![name(t.u16(a)?), coords.join(", "), ps])
        })
        .collect();
    s.grid(&["Instance", "Coordinates", "PostScript name"], rows);
}

fn layout(s: &mut Section, t: Be, tag: &[u8; 4]) {
    let title = if tag == b"GSUB" { "GSUB — Glyph substitution" } else { "GPOS — Glyph positioning" };
    s.heading(title);
    let rows = layout_scripts(t).into_iter().map(|(sc, langs)| vec![sc, langs.join(" ")]).collect();
    s.grid(&["Script", "Languages"], rows);
    let mut feats = layout_features(t);
    // One row per tag: the same tag often repeats for each script.
    feats.sort();
    let mut rows: Vec<Vec<String>> = Vec::new();
    for (f, lookups) in feats {
        match rows.last_mut() {
            Some(r) if r[0] == f => {
                let n: u32 = r[2].parse().unwrap_or(0);
                r[1] = (r[1].parse::<u32>().unwrap_or(0) + lookups as u32).to_string();
                r[2] = (n + 1).to_string();
            }
            _ => rows.push(vec![f, lookups.to_string(), "1".into()]),
        }
    }
    s.grid(&["Feature", "Lookups", "Records"], rows);
}

fn gasp(s: &mut Section, t: Be) {
    s.heading("gasp — Grid-fitting and scan-conversion");
    let n = t.u16(2).unwrap_or(0) as usize;
    let rows = (0..n)
        .filter_map(|i| {
            let ppem = t.u16(4 + i * 4)?;
            let b = t.u16(6 + i * 4)?;
            let flags = bits(b as u32, &["Gridfit", "Do gray", "Symmetric gridfit", "Symmetric smoothing"]);
            Some(vec![if ppem == 0xFFFF { "max".into() } else { ppem.to_string() }, flags])
        })
        .collect();
    s.grid(&["Up to ppem", "Behavior"], rows);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(platform: u16, language: u16, id: u16, v: &str) -> NameEntry {
        NameEntry { platform, encoding: 1, language, name_id: id, value: v.into() }
    }

    #[test]
    fn best_name_order() {
        let names = vec![n(1, 0, 1, "Mac"), n(3, 0x0407, 1, "Deutsch"), n(3, 0x0809, 1, "UK"), n(3, 0x0409, 1, "US")];
        assert_eq!(best_name(&names, 1).as_deref(), Some("US"));
        assert_eq!(best_name(&names[..3], 1).as_deref(), Some("UK"));
        assert_eq!(best_name(&names[..2], 1).as_deref(), Some("Mac"));
        assert_eq!(best_name(&names, 2), None);
    }
}
