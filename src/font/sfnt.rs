//! Info for sfnt fonts (TrueType, OpenType, collections; WOFF, WOFF2 and
//! DFONT after unpacking). The table directory and the name table come from
//! read-fonts; fixed-layout tables are read by offsets from the specification.

use read_fonts::{FontRef, TableProvider};

use super::be::Be;
use super::labels::{self, bits, num};
use super::features;
use super::model::{FieldKind, InfoDoc, SecKind, Section};
use crate::i18n::{tr, trf};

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
    /// Classic Mac suitcase: a resource fork in a file without extension.
    Suitcase,
    MacBinary,
    /// Embedded OpenType; `true`: MicroType Express compressed.
    Eot(bool),
}

/// "in Mac DFONT" and so on; empty for a plain file.
pub fn wrapper_text(w: Wrapper) -> &'static str {
    match w {
        Wrapper::None | Wrapper::Collection => "",
        Wrapper::Woff => "in WOFF",
        Wrapper::Woff2 => "in WOFF2",
        Wrapper::Dfont => "in Mac DFONT",
        Wrapper::Suitcase => "in Mac font suitcase (resource fork)",
        Wrapper::MacBinary => "in MacBinary",
        Wrapper::Eot(false) => "in EOT (Embedded OpenType)",
        Wrapper::Eot(true) => "in EOT (Embedded OpenType), MicroType Express",
    }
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
        w => parts.push(wrapper_text(w).into()),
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

/// Layout features of a face for the Typetester tab: (tag, what it does, the
/// name of a stylistic set or character variant in the font), by tag.
pub fn feature_list(data: &[u8], index: u32) -> Vec<(String, String, Option<String>)> {
    let Ok(font) = FontRef::from_index(data, index) else { return Vec::new() };
    let (names, _) = names(&font);
    let ui = feature_ui_names(&font, &names);
    feature_tags(&font)
        .into_iter()
        .filter(|t| t.len() == 4 && t.is_ascii())
        .map(|t| {
            let name = ui.get(&t).cloned();
            (features::functionality(&t), t, name)
        })
        .map(|(f, t, n)| (t, f, n))
        .collect()
}

/// Names of the variation axes in the font (fvar axisNameID): (tag, name).
pub fn axis_names(data: &[u8], index: u32) -> Vec<(String, String)> {
    let Ok(font) = FontRef::from_index(data, index) else { return Vec::new() };
    let Ok(fvar) = font.fvar() else { return Vec::new() };
    let Ok(axes) = fvar.axes() else { return Vec::new() };
    let (names, _) = names(&font);
    axes.iter()
        .filter_map(|a| {
            let name = best_name(&names, a.axis_name_id().to_u16())?;
            Some((a.axis_tag().to_string().trim().to_string(), name.trim().to_string()))
        })
        .collect()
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

/// TrueType: instructions tables (fpgm, prep, cvt). CFF / CFF2: hint
/// operators in a Private DICT.
fn hinted(font: &FontRef) -> bool {
    if has(font, b"fpgm") || has(font, b"prep") || has(font, b"cvt ") {
        return true;
    }
    if let Some(t) = table(font, b"CFF ") {
        return super::cff::cff_hinted(t.0);
    }
    if let Some(t) = table(font, b"CFF2") {
        return super::cff::cff2_hinted(t.0);
    }
    false
}

fn kerning(font: &FontRef) -> bool {
    has(font, b"kern") || feature_tags(font).iter().any(|t| t == "kern")
}

/// Languages claimed by the font: the `meta` table (dlng) if present, else
/// the Windows code pages of OS/2.
/// Design Languages: the `meta` dlng list as names; empty without it.
fn design_languages(font: &FontRef) -> String {
    meta_entries(font).into_iter().find(|(t, _)| t == "dlng").map(|(_, v)| crate::langs::list_names(&v)).unwrap_or_default()
}

/// Supported Languages: the `meta` slng list as names, else the OS/2 code pages.
fn languages(font: &FontRef) -> String {
    if let Some(slng) = meta_entries(font).into_iter().find(|(t, _)| t == "slng").map(|(_, v)| v) {
        return crate::langs::list_names(&slng);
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

/// Family and style. An empty name 1 happens (Bahnschrift): the typographic
/// family is used, then the full name.
fn family_style(names: &[NameEntry]) -> (String, String) {
    let n = |id| best_name(names, id).unwrap_or_default();
    let family = [1, 16, 4].into_iter().map(n).find(|v| !v.is_empty()).unwrap_or_default();
    let style = [2, 17].into_iter().map(n).find(|v| !v.is_empty()).unwrap_or_default();
    (family, style)
}

/// "Family · Style": the title of a face (H1, the Faces list).
pub(super) fn join_title(family: &str, style: &str) -> String {
    [family, style].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" \u{00B7} ")
}

/// The named instances of a variable font (fvar), with their names.
pub fn instances(font: &FontRef) -> Vec<super::Instance> {
    let Ok(fvar) = font.fvar() else { return Vec::new() };
    let (Ok(axes), Ok(list)) = (fvar.axes(), fvar.instances()) else { return Vec::new() };
    let names = names(font).0;
    let family = family_style(&names).0;
    let mut out = Vec::new();
    for (i, rec) in list.iter().enumerate() {
        let Ok(rec) = rec else { continue };
        let coords: Vec<(String, f32)> =
            axes.iter().zip(rec.coordinates).map(|(a, c)| (a.axis_tag().to_string().trim().to_string(), c.get().to_f32())).collect();
        let default = axes.iter().zip(rec.coordinates).all(|(a, c)| a.default_value() == c.get());
        let name = best_name(&names, rec.subfamily_name_id.to_u16()).unwrap_or_else(|| format!("#{}", i + 1));
        let ps_name = rec.post_script_name_id.and_then(|id| best_name(&names, id.to_u16()));
        out.push(super::Instance { index: i as u16, family: family.clone(), name: name.trim().to_string(), ps_name, coords, default });
    }
    out
}

/// "Inter Variable · Thin".
pub fn instance_title(i: &super::Instance) -> String {
    join_title(&i.family, &i.name)
}

/// Axis values of an instance: "opsz 14, wght 100".
fn axis_values(i: &super::Instance) -> String {
    i.coords.iter().map(|(t, v)| format!("{t} {}", num(*v as f64))).collect::<Vec<_>>().join(", ")
}

/// "Family · Style" of a face: needs only the `name` table.
pub fn title(font: &FontRef) -> String {
    let (family, style) = family_style(&names(font).0);
    join_title(&family, &style)
}

/// PANOSE in words: "#2\t6\tWeight: Medium". Its warnings are in Checks.
fn panose_lines(font: &FontRef) -> Vec<String> {
    let Some(p) = table(font, b"OS/2").and_then(|t| <[u8; 10]>::try_from(t.bytes(32, 10)?).ok()) else { return Vec::new() };
    super::panose::decode(&p, None).rows.iter().map(|(i, v, t)| format!("#{i}\t{v}\t{t}")).collect()
}

/// The Checks section: a warning per problem, then the checks that passed.
fn checks_section(font: &FontRef, data: &[u8], index: u32) -> Section {
    let mut s = Section::of_kind(tr("SecChecks"), SecKind::Checks);
    let r = super::checks::run(font, data, index);
    for (name, text) in &r.problems {
        s.push(name.clone(), text.clone(), FieldKind::Warning);
    }
    if r.failed == 0 {
        s.push("", trf("ChecksPassed", &[&r.ran.to_string()]), FieldKind::Passed);
    } else if r.ran > r.failed {
        s.push("", trf("ChecksOthers", &[&(r.ran - r.failed).to_string()]), FieldKind::Passed);
    }
    s
}

/// The Info document for one face. `data`, `index`: the bytes `font` was read
/// from and its face number in them. `file_offsets`: offsets of the tables in
/// the file when `font` is a copy of one face of a collection.
/// `inst`: a named instance of a variable font shown as a face of its own.
#[allow(clippy::too_many_arguments)]
pub fn info(font: &FontRef, data: &[u8], index: u32, inst: Option<&super::Instance>, wrapper: Wrapper, is_otc: bool, faces: usize, file_offsets: Option<&[u32]>) -> InfoDoc {
    let (names, lang_tags) = names(font);
    let n = |id| best_name(&names, id).unwrap_or_default();
    let os2 = table(font, b"OS/2");

    let (family, mut style) = family_style(&names);
    // A named instance: its own style and PostScript name.
    if let Some(i) = inst {
        style = i.name.clone();
    }
    let title = join_title(&family, &style);

    let mut general = Section::new(tr("SecGeneral"));
    general.field(tr("Family"), family.clone());
    general.field(tr("Style"), style.clone());
    if let Some(i) = inst {
        general.field(tr("AxisValues"), axis_values(i));
    }
    general.field(tr("Version"), n(5));
    general.field(tr("Glyphs"), table(font, b"maxp").and_then(|m| m.u16(4)).map(|g| g.to_string()).unwrap_or_default());
    general.field(tr("Faces"), faces.to_string());
    // An instance has no name 4 of its own: "Family Style" (no dot: a name, not a title).
    general.field(tr("FullName"), match inst {
        Some(i) => [i.family.as_str(), i.name.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" "),
        None => n(4),
    });
    general.field(tr("PostscriptName"), inst.and_then(|i| i.ps_name.clone()).unwrap_or_else(|| n(6)));
    general.field(tr("UniqueId"), n(3));

    let mut creator = Section::new(tr("SecCreator"));
    creator.field(tr("CreationDate"), table(font, b"head").and_then(|h| h.i64(20)).map(labels::long_date_time).unwrap_or_default());
    creator.field(tr("ModificationDate"), table(font, b"head").and_then(|h| h.i64(28)).map(labels::long_date_time).unwrap_or_default());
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
    let tags = feature_tags(font);
    // Other features: their names, by name.
    let mut feats: Vec<String> = tags
        .iter()
        .filter(|t| !features::is_stylistic_set(t) && !features::is_character_variant(t))
        .map(|t| Some(features::functionality(t)).filter(|f| !f.is_empty()).unwrap_or_else(|| t.clone()))
        .collect();
    feats.sort_by_key(|f| f.to_lowercase());
    feats.dedup();
    let ui = feature_ui_names(font, &names);
    details.field(tr("Format"), format_text(font, wrapper, is_otc));
    details.field(tr("Technologies"), technologies(font));
    details.field(tr("DesignLanguages"), design_languages(font));
    details.field(tr("Languages"), languages(font));
    details.columns(tr("Features"), &feats, 2);
    // Character variants and stylistic sets: with names in columns, else
    // numbers in a line ("1, 2, 5–8").
    for (key, prefix, max) in [("CharacterVariants", "cv", 99), ("StylisticSets", "ss", 20)] {
        let items: Vec<(u32, Option<String>)> =
            tags.iter().filter_map(|t| features::numbered(t, prefix, max).map(|n| (n, ui.get(t).cloned()))).collect();
        if items.iter().any(|(_, n)| n.is_some()) {
            details.columns(tr(key), &features::number_lines(&items), 3);
        } else {
            details.field(tr(key), features::number_list(&items));
        }
    }
    details.field(tr("OpticalSize"), optical_size(font, &names));
    details.field(tr("Kerning"), tr(if kerning(font) { "Yes" } else { "No" }));
    details.field(tr("Hinting"), tr(if hinted(font) { "Yes" } else { "No" }));
    details.tiles(tr("Panose"), &panose_lines(font));
    details.field(tr("UnitsPerEm"), table(font, b"head").and_then(|h| h.u16(18)).map(|v| v.to_string()).unwrap_or_default());

    let checks = checks_section(font, data, index);

    let mut tech = Section::of_kind(tr("SecTechSpecs"), SecKind::TechSpecs);
    tech_specs(&mut tech, font, &names, &lang_tags, file_offsets);
    tech.fields_to_grids();

    InfoDoc { title, sections: vec![general, creator, legal, details, checks, tech] }
}

fn tech_specs(s: &mut Section, font: &FontRef, names: &[NameEntry], lang_tags: &[String], file_offsets: Option<&[u32]>) {
    // Table directory first, then the names.
    s.heading("Tables");
    let rows = font
        .table_directory()
        .table_records()
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let tag = r.tag().to_string();
            vec![
                tag.clone(),
                labels::table_name(&tag).to_string(),
                format!("{:#010X}", r.checksum()),
                file_offsets.and_then(|o| o.get(i)).copied().unwrap_or(r.offset()).to_string(),
                r.length().to_string(),
            ]
        })
        .collect();
    s.grid(&["Tag", "Name", "Checksum", "Offset", "Length"], rows);
    if let Some(super::model::Item::Grid(g)) = s.items.last_mut() {
        g.split = true;
    }

    s.table_heading("name", "Naming table");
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
    // Runs of font-specific names (256 and up) fold into one row.
    if let Some(super::model::Item::Grid(g)) = s.items.last_mut() {
        g.groups = runs(names.iter().map(|e| e.name_id >= 256));
    }

    if let Some(t) = table(font, b"head") {
        head(s, t);
    }
    if let Some(t) = table(font, b"hhea") {
        hhea(s, t, "hhea");
    }
    if let Some(t) = table(font, b"vhea") {
        hhea(s, t, "vhea");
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
            layout(s, t, tag, names);
        }
    }
    if let Some(t) = table(font, b"gasp") {
        gasp(s, t);
    }
    let meta = meta_entries(font);
    if !meta.is_empty() {
        s.table_heading("meta", "Metadata");
        for (k, v) in meta {
            s.field(k, v);
        }
    }
    if let Some(t) = table(font, b"DSIG") {
        s.table_heading("DSIG", "Digital signature");
        s.field("version", t.u32(0).map(|v| v.to_string()).unwrap_or_default());
        s.field("numSignatures", t.u16(4).map(|v| v.to_string()).unwrap_or_default());
    }
    if let Some(t) = table(font, b"COLR") {
        s.table_heading("COLR", "Color table");
        s.field("version", t.u16(0).map(|v| v.to_string()).unwrap_or_default());
        s.field("numBaseGlyphRecords", t.u16(2).map(|v| v.to_string()).unwrap_or_default());
        s.field("numLayerRecords", t.u16(12).map(|v| v.to_string()).unwrap_or_default());
    }
    if let Some(t) = table(font, b"CPAL") {
        s.table_heading("CPAL", "Color palette");
        s.field("version", t.u16(0).map(|v| v.to_string()).unwrap_or_default());
        s.field("numPaletteEntries", t.u16(2).map(|v| v.to_string()).unwrap_or_default());
        s.field("numPalettes", t.u16(4).map(|v| v.to_string()).unwrap_or_default());
    }
}

/// Ranges of consecutive `true` values.
fn runs(flags: impl Iterator<Item = bool>) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    let mut n = 0;
    for (i, f) in flags.enumerate() {
        match (f, start) {
            (true, None) => start = Some(i),
            (false, Some(st)) => {
                out.push(st..i);
                start = None;
            }
            _ => {}
        }
        n = i + 1;
    }
    if let Some(st) = start {
        out.push(st..n);
    }
    out
}

fn opt<T: ToString>(v: Option<T>) -> String {
    v.map(|v| v.to_string()).unwrap_or_default()
}

fn head(s: &mut Section, t: Be) {
    s.table_heading("head", "Font header");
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

fn hhea(s: &mut Section, t: Be, tag: &str) {
    let vertical = tag == "vhea";
    s.table_heading(tag, if vertical { "Vertical header" } else { "Horizontal header" });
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
    s.table_heading("maxp", "Maximum profile");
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
    s.table_heading("OS/2", "OS/2 and Windows metrics");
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
    s.table_heading("post", "PostScript");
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
    s.table_heading("cmap", "Character to glyph mapping");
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
    s.table_heading("fvar", "Font variations");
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

/// What Windows Font Viewer lists under the font name, from the tables of
/// the font (the rule is not documented; it matches the files tried):
/// "OpenType Layout, Digitally Signed, TrueType Outlines".
fn technologies(font: &FontRef) -> String {
    let mut out = Vec::new();
    if [b"GSUB", b"GPOS", b"GDEF", b"BASE", b"JSTF"].iter().any(|t| has(font, t)) {
        out.push("OpenType Layout");
    }
    if has(font, b"DSIG") {
        out.push("Digitally Signed");
    }
    if has(font, b"glyf") {
        out.push("TrueType Outlines");
    } else if has(font, b"CFF ") || has(font, b"CFF2") {
        out.push("PostScript Outlines");
    }
    if has(font, b"fvar") {
        out.push("OpenType Font Variations");
    }
    out.join(", ")
}

/// The 'size' feature of GPOS (the only feature besides ssXX and cvXX with
/// parameters): design size and range in points, the name of the range.
/// "10 pt (range 8–12 pt) · Caption".
fn optical_size(font: &FontRef, names: &[NameEntry]) -> String {
    let Some(t) = table(font, b"GPOS") else { return String::new() };
    let fl_off = t.u16(6).unwrap_or(0) as usize;
    let Some(fl) = t.from(fl_off).filter(|_| fl_off != 0) else { return String::new() };
    for i in 0..fl.u16(0).unwrap_or(0) as usize {
        if fl.tag(2 + i * 6).as_deref() != Some("size") {
            continue;
        }
        let Some(f_off) = fl.u16(2 + i * 6 + 4).map(usize::from) else { continue };
        let params = fl.u16(f_off).unwrap_or(0) as usize;
        if params == 0 {
            continue;
        }
        // The specification: from the Feature table. Old fonts: from the
        // FeatureList; take the one that makes sense.
        let read = |at: usize| -> Option<(u16, u16, u16, u16, u16)> {
            Some((fl.u16(at)?, fl.u16(at + 2)?, fl.u16(at + 4)?, fl.u16(at + 6)?, fl.u16(at + 8)?))
        };
        let ok = |p: &(u16, u16, u16, u16, u16)| p.0 > 0 && p.0 < 10000 && (p.1 == 0 || (p.3 <= p.0 && p.0 <= p.4));
        let Some(p) = read(f_off + params).filter(ok).or_else(|| read(params).filter(ok)) else { continue };
        let pt = |v: u16| num(v as f64 / 10.0);
        let mut s = format!("{} pt", pt(p.0));
        if p.1 != 0 && p.4 > 0 {
            s += &format!(" ({}\u{2013}{} pt)", pt(p.3), pt(p.4));
            if let Some(n) = best_name(names, p.2).filter(|_| p.2 >= 256) {
                s += &format!(" \u{b7} {}", n.trim());
            }
        }
        return s;
    }
    String::new()
}

/// Name ID of a stylistic set (UINameID) or a character variant
/// (FeatUILabelNameID) in its FeatureParams: the second u16.
fn feature_ui_id(t: Be, feature_tag: &str, feature_offset: usize) -> Option<u16> {
    if !features::is_stylistic_set(feature_tag) && !features::is_character_variant(feature_tag) {
        return None;
    }
    let params = t.u16(feature_offset)? as usize;
    if params == 0 {
        return None;
    }
    t.u16(feature_offset + params + 2).filter(|&id| id >= 256)
}

/// The name of a stylistic set or character variant in every language.
fn feature_ui_name(t: Be, feature_tag: &str, feature_offset: usize, names: &[NameEntry]) -> Option<String> {
    all_languages(names, feature_ui_id(t, feature_tag, feature_offset)?)
}

/// Stylistic set and character variant names (one language: the best one),
/// by feature tag, from GSUB.
fn feature_ui_names(font: &FontRef, names: &[NameEntry]) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let Some(t) = table(font, b"GSUB") else { return out };
    let fl_off = t.u16(6).unwrap_or(0) as usize;
    if fl_off == 0 {
        return out;
    }
    let fl = t.from(fl_off).unwrap_or(Be(&[]));
    for i in 0..fl.u16(0).unwrap_or(0) as usize {
        let (Some(tag), Some(f_off)) = (fl.tag(2 + i * 6), fl.u16(2 + i * 6 + 4)) else { continue };
        let tag = tag.trim().to_string();
        if out.contains_key(&tag) {
            continue;
        }
        if let Some(name) = feature_ui_id(fl, &tag, f_off as usize).and_then(|id| best_name(names, id)) {
            let name = name.trim().to_string();
            if !name.is_empty() {
                out.insert(tag, name);
            }
        }
    }
    out
}

/// A name in every language it has: "en-US: …\nru-RU: …" (one language:
/// the text alone). Windows records first; Mac records only for languages
/// that Windows does not have.
pub fn all_languages(names: &[NameEntry], id: u16) -> Option<String> {
    let mut seen: Vec<(String, String)> = Vec::new();
    for plat in [3u16, 0, 1] {
        for n in names.iter().filter(|n| n.name_id == id && n.platform == plat && !n.value.trim().is_empty()) {
            let lang = read_fonts::tables::name::language_id_to_bcp47(n.platform, n.language)
                .map(str::to_string)
                .unwrap_or_else(|| if n.platform == 0 { "und".into() } else { format!("{:#06X}", n.language) });
            // "en" (Mac) repeats "en-US" (Windows): compare the language part.
            let primary = |l: &str| l.split('-').next().unwrap_or("").to_string();
            if !seen.iter().any(|(l, _)| *l == lang || (plat != 3 && primary(l) == primary(&lang))) {
                seen.push((lang, n.value.trim().to_string()));
            }
        }
    }
    match seen.len() {
        0 => None,
        1 => Some(seen.remove(0).1),
        _ => Some(seen.into_iter().map(|(l, v)| format!("{l}: {v}")).collect::<Vec<_>>().join("\n")),
    }
}

fn layout(s: &mut Section, t: Be, tag: &[u8; 4], names: &[NameEntry]) {
    if tag == b"GSUB" {
        s.table_heading("GSUB", "Glyph substitution");
    } else {
        s.table_heading("GPOS", "Glyph positioning");
    }
    let rows = layout_scripts(t).into_iter().map(|(sc, langs)| vec![sc, langs.join(" ")]).collect();
    s.grid(&["Script", "Languages"], rows);

    // One row per tag: the same tag often repeats for each script.
    let fl_off = t.u16(6).unwrap_or(0) as usize;
    let fl = t.from(fl_off).unwrap_or(Be(&[]));
    let n = if fl_off == 0 { 0 } else { fl.u16(0).unwrap_or(0) as usize };
    let mut rows: Vec<(String, String, u32, u32)> = Vec::new(); // tag, name, lookups, records
    for i in 0..n {
        let Some(ftag) = fl.tag(2 + i * 6) else { continue };
        let Some(f_off) = fl.u16(2 + i * 6 + 4).map(|v| v as usize) else { continue };
        let lookups = fl.u16(f_off + 2).unwrap_or(0) as u32;
        let ftag = ftag.trim().to_string();
        let ui = feature_ui_name(fl, &ftag, f_off, names).unwrap_or_default();
        match rows.iter_mut().find(|r| r.0 == ftag) {
            Some(r) => {
                r.2 += lookups;
                r.3 += 1;
                if r.1.is_empty() {
                    r.1 = ui;
                }
            }
            None => rows.push((ftag, ui, lookups, 1)),
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let with_names = rows.iter().any(|r| !r.1.is_empty());
    let grid: Vec<Vec<String>> = rows
        .into_iter()
        .map(|(f, name, l, r)| {
            let mut row = vec![f.clone(), features::functionality(&f)];
            if with_names {
                row.push(name);
            }
            row.push(l.to_string());
            row.push(r.to_string());
            row
        })
        .collect();
    if with_names {
        s.grid(&["Feature", "Functionality", "Name", "Lookups", "Records"], grid);
    } else {
        s.grid(&["Feature", "Functionality", "Lookups", "Records"], grid);
    }
}

fn gasp(s: &mut Section, t: Be) {
    s.table_heading("gasp", "Grid-fitting and scan-conversion");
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
