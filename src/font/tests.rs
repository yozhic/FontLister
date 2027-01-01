//! Tests on the fonts of this machine (skipped when a file is missing).

use super::*;
use model::{InfoDoc, Item};

/// A field value, or a Property / Value row of Tech Specs.
fn field(doc: &InfoDoc, label: &str) -> Option<String> {
    doc.sections.iter().flat_map(|s| &s.items).find_map(|i| match i {
        Item::Field(f) if f.label == label => Some(f.value.clone()),
        Item::Grid(g) if g.columns == ["Property", "Value"] => {
            g.rows.iter().find(|r| r[0] == label).map(|r| r[1].clone())
        }
        _ => None,
    })
}

fn try_load(p: &str) -> Option<FontFile> {
    let p = Path::new(p);
    if !p.exists() {
        eprintln!("skip: {} not found", p.display());
        return None;
    }
    Some(load(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())))
}

fn det(d: &[u8], ext: &str) -> Option<Kind> {
    detect(d, d.len(), ext)
}

#[test]
fn detect_kinds() {
    assert_eq!(det(b"\0\x01\0\0xxxx", "ttf"), Some(Kind::Sfnt));
    assert_eq!(det(b"OTTOxxxx", "otf"), Some(Kind::Sfnt));
    assert_eq!(det(b"ttcfxxxx", "ttc"), Some(Kind::Collection));
    assert_eq!(det(b"wOF2xxxx", "woff2"), Some(Kind::Woff2));
    assert_eq!(det(b"\x80\x01xxxxxx", "pfb"), Some(Kind::Type1));
    assert_eq!(det(b"MZxxxxxx", "fon"), Some(Kind::WinFont));
    assert_eq!(det(&pfm::build("A", "B"), "pfm"), Some(Kind::Pfm));
    assert_eq!(det(b"hello world", "txt"), None);
}

/// A tiny Windows FNT 2.0 raster font: two 8×8 glyphs (A, B), charset 204.
fn build_fnt() -> Vec<u8> {
    let mut d = vec![0u8; 118];
    let put16 = |d: &mut Vec<u8>, at: usize, v: u16| d[at..at + 2].copy_from_slice(&v.to_le_bytes());
    let put32 = |d: &mut Vec<u8>, at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
    put16(&mut d, 0, 0x0200);
    d[6..6 + 12].copy_from_slice(b"(c) Test FNT");
    put16(&mut d, 68, 10); // points
    put16(&mut d, 70, 96);
    put16(&mut d, 72, 96);
    put16(&mut d, 74, 7); // ascent
    put16(&mut d, 83, 700); // weight
    d[85] = 204; // Cyrillic
    put16(&mut d, 86, 8);
    put16(&mut d, 88, 8);
    put16(&mut d, 91, 8);
    put16(&mut d, 93, 8);
    d[95] = b'A';
    d[96] = b'B';
    put16(&mut d, 99, 2);
    // Char table: 3 entries (A, B, sentinel) of width + offset.
    let table = 118;
    let face = table + 3 * 4;
    let bits = face + 8;
    for i in 0..3u16 {
        d.extend_from_slice(&8u16.to_le_bytes());
        d.extend_from_slice(&((bits + i as usize * 8) as u16).to_le_bytes());
    }
    d.extend_from_slice(b"TestFnt\0");
    d.extend_from_slice(&[0x18, 0x24, 0x42, 0x7E, 0x42, 0x42, 0x42, 0x00]);
    d.extend_from_slice(&[0x7C, 0x42, 0x7C, 0x42, 0x42, 0x42, 0x7C, 0x00]);
    put32(&mut d, 105, face as u32);
    put32(&mut d, 113, bits as u32);
    let n = d.len() as u32;
    put32(&mut d, 2, n);
    d
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("fontlister-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn fnt_through_freetype() {
    let d = build_fnt();
    assert_eq!(det(&d, "fnt"), Some(Kind::WinFont));
    let f = load_bytes(Path::new("x.fnt"), d, Kind::WinFont).expect("FreeType opens the FNT");
    let doc = f.info(0);
    assert_eq!(doc.title, "TestFnt \u{00B7} Bold");
    assert_eq!(field(&doc, "Copyright").as_deref(), Some("(c) Test FNT"));
    assert_eq!(field(&doc, "Format").as_deref(), Some("Windows FNT (raster)"));
    assert_eq!(field(&doc, "Supported Languages").as_deref(), Some("Cyrillic"));
    assert_eq!(field(&doc, "dfWeight").as_deref(), Some("700 Bold"));
    assert_eq!(field(&doc, "dfPixWidth, dfPixHeight").as_deref(), Some("8, 8"));
}

const DEJAVU: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";

#[test]
fn truetype_fields() {
    let Some(f) = try_load(DEJAVU) else { return };
    let doc = f.info(0);
    // Values checked with fontTools 4 (TTFont) on the same file.
    assert_eq!(doc.title, "DejaVu Sans \u{00B7} Book");
    assert_eq!(field(&doc, "Family").as_deref(), Some("DejaVu Sans"));
    assert_eq!(field(&doc, "Glyphs").as_deref(), Some("6253"));
    assert_eq!(field(&doc, "Kerning").as_deref(), Some("Yes"));
    // Features: one per line (columns on the page).
    assert!(field(&doc, "OpenType Features").unwrap().starts_with("Access All Alternates\nCase-sensitive Forms\n"));
    assert_eq!(field(&doc, "Format").as_deref(), Some("OpenType (TrueType)"));
    // As Windows Font Viewer lists it (DejaVu Sans has no DSIG).
    assert_eq!(field(&doc, "Technologies").as_deref(), Some("OpenType Layout, TrueType Outlines"));
    assert_eq!(field(&doc, "Embedding").as_deref(), Some("Installable"));
}

#[test]
fn dfont_with_two_fonts() {
    let Ok(ttf) = std::fs::read(DEJAVU) else { return };
    let file = dfont::build(&[&ttf, &ttf]);
    assert_eq!(det(&file, "dfont"), Some(Kind::Dfont));
    let f = load_bytes(Path::new("x.dfont"), file, Kind::Dfont).unwrap();
    assert_eq!(f.face_count(), 2);
    let doc = f.info(1);
    assert_eq!(doc.title, "DejaVu Sans \u{00B7} Book");
    assert_eq!(field(&doc, "Faces").as_deref(), Some("2"));
    assert!(field(&doc, "Format").unwrap().ends_with("in Mac DFONT"));
}

#[test]
fn pfm_finds_its_pfb() {
    let pfb = "/usr/share/fonts/X11/Type1/C059-Roman.pfb";
    let Ok(font) = std::fs::read(pfb) else { return };
    let dir = temp_dir("pfm");
    std::fs::write(dir.join("C059.PFB"), font).unwrap();
    std::fs::write(dir.join("c059.pfm"), pfm::build("C059 Win", "C059-Roman")).unwrap();
    let f = load(&dir.join("c059.pfm")).unwrap();
    let doc = f.info(0);
    assert_eq!(field(&doc, "Format").as_deref(), Some("PostScript Type 1"));
    assert_eq!(field(&doc, "Family").as_deref(), Some("C059"));
    assert_eq!(field(&doc, "Windows face name").as_deref(), Some("C059 Win"));
    // Without the PFB: metrics only.
    std::fs::remove_file(dir.join("C059.PFB")).unwrap();
    let doc = load(&dir.join("c059.pfm")).unwrap().info(0);
    assert_eq!(field(&doc, "Family").as_deref(), Some("C059 Win"));
    assert!(field(&doc, "Format").unwrap().contains("metrics only"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn collection_faces() {
    let Some(f) = try_load("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc") else { return };
    assert_eq!(f.face_count(), 10);
    let names = f.face_names();
    assert_eq!(names.len(), 10);
    assert!(field(&f.info(0), "Format").unwrap().ends_with("in OpenType Collection"));
}

#[test]
fn fnt_header_by_own_reader() {
    // The same FNT read by winfnt.rs (used when FreeType refuses a file).
    let (fonts, desc) = winfnt::parse(&build_fnt());
    assert_eq!(fonts.len(), 1);
    assert!(desc.is_empty());
    let f = legacy::LegacyFace::from_winfont(fonts[0].clone());
    assert_eq!(f.family, "TestFnt");
    assert_eq!(f.glyphs, 2);
    assert!(f.own_reader);
    let doc = legacy::info(&[f], 0, "", None);
    assert_eq!(doc.title, "TestFnt \u{00B7} Bold");
    assert_eq!(field(&doc, "Read by").as_deref(), Some("FontLister (FreeType does not read this font)"));
}

#[test]
fn details_order_and_new_fields() {
    let Some(f) = try_load(DEJAVU) else { return };
    let doc = f.info(0);
    let details: Vec<String> = doc.sections[3]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Field(f) => Some(f.label.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(details, ["Format", "Technologies", "Supported Languages", "OpenType Features", "Kerning", "Hinting", "PANOSE", "Units per eM"]);
    assert_eq!(field(&doc, "Units per eM").as_deref(), Some("2048"));
    assert_eq!(field(&doc, "Unique ID").as_deref(), Some("DejaVu Sans"));
    // Checks, then Tech Specs: Tables first, then name.
    assert_eq!(doc.sections[4].kind, model::SecKind::Checks);
    assert!(doc.sections[4].items.iter().any(|i| matches!(i, Item::Field(f) if f.kind == model::FieldKind::Warning)));
    assert!(!field(&doc, "PANOSE").unwrap_or_default().contains(model::WARN));
    let heads: Vec<String> = doc.sections[5]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Heading { tag, text } => Some(model::heading_text(tag, text)),
            _ => None,
        })
        .take(3)
        .collect();
    assert_eq!(heads, ["Tables", "name · Naming table", "head · Font header"]);
    // Tables grid includes the Name column with decoded tag names.
    if let Item::Grid(g) = &doc.sections[5].items[1] {
        assert_eq!(g.columns, ["Tag", "Name", "Checksum", "Offset", "Length"]);
        let row = |tag: &str| g.rows.iter().find(|r| r[0] == tag).map(|r| r[1].as_str());
        assert_eq!(row("head"), Some("Font header"));
        assert_eq!(row("FFTM"), Some("FontForge Time Stamp"));
        assert_eq!(row("GSUB"), Some("Glyph substitution"));
        assert_eq!(row("cvt "), Some("Control value"));
    } else {
        panic!("expected Tables grid");
    }
    // Subsection copy: from the heading to the next heading.
    let sub = doc.sections[5].subsection_text(3);
    assert!(sub.starts_with("name · Naming table\n#\tName ID"), "{sub}");
    assert!(!sub.contains("head · Font header"));
}

/// A font with a `meta` table: the DejaVu tables plus meta (dlng, slng).
fn with_meta(ttf: &[u8], dlng: &str, slng: &str) -> Vec<u8> {
    let mut meta = Vec::new();
    let maps = [(b"dlng", dlng), (b"slng", slng)];
    meta.extend(1u32.to_be_bytes()); // version
    meta.extend(0u32.to_be_bytes()); // flags
    meta.extend(0u32.to_be_bytes()); // reserved
    meta.extend((maps.len() as u32).to_be_bytes());
    let mut at = 16 + 12 * maps.len();
    for (tag, text) in maps {
        meta.extend(tag);
        meta.extend((at as u32).to_be_bytes());
        meta.extend((text.len() as u32).to_be_bytes());
        at += text.len();
    }
    for (_, text) in maps {
        meta.extend(text.as_bytes());
    }
    // Rebuild the sfnt with one more table, records sorted by tag.
    let font = read_fonts::FontRef::new(ttf).unwrap();
    let mut tables: Vec<([u8; 4], Vec<u8>)> = font
        .table_directory()
        .table_records()
        .iter()
        .map(|r| (r.tag().to_be_bytes(), font.table_data(r.tag()).unwrap().as_bytes().to_vec()))
        .collect();
    tables.push((*b"meta", meta));
    tables.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = vec![0, 1, 0, 0];
    out.extend((tables.len() as u16).to_be_bytes());
    out.extend([0; 6]);
    let mut off = 12 + 16 * tables.len();
    for (tag, data) in &tables {
        out.extend(tag);
        out.extend(0u32.to_be_bytes());
        out.extend((off as u32).to_be_bytes());
        out.extend((data.len() as u32).to_be_bytes());
        off += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

#[test]
fn meta_languages_by_name() {
    let Ok(ttf) = std::fs::read(DEJAVU) else { return };
    let data = with_meta(&ttf, "Latn, Cyrl", "en, ru, sr-Cyrl");
    let f = load_bytes(Path::new("m.ttf"), data, Kind::Sfnt).unwrap();
    let doc = f.info(0);
    assert_eq!(field(&doc, "Design Languages").as_deref(), Some("Latin, Cyrillic"));
    assert_eq!(field(&doc, "Supported Languages").as_deref(), Some("English, Russian, Serbian (Cyrillic)"));
    let details: Vec<String> = doc.sections[3]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Field(f) => Some(f.label.clone()),
            _ => None,
        })
        .take(3)
        .collect();
    assert_eq!(details, ["Format", "Technologies", "Design Languages"]);
}

#[test]
fn eot_plain_and_xor() {
    let Ok(ttf) = std::fs::read(DEJAVU) else { return };
    for xor in [false, true] {
        let data = eot::build(&ttf, xor);
        assert_eq!(det(&data, "eot"), Some(Kind::Eot));
        let f = load_bytes(Path::new("t.eot"), data, Kind::Eot).expect("EOT unpacks");
        let doc = f.info(0);
        assert_eq!(doc.title, "DejaVu Sans \u{00B7} Book");
        assert_eq!(field(&doc, "Format").as_deref(), Some("OpenType (TrueType), in EOT (Embedded OpenType)"));
        assert_eq!(field(&doc, "FamilyName").as_deref(), Some("Test Family"));
        let flags = field(&doc, "Flags").unwrap();
        assert_eq!(flags.contains("XOR"), xor, "{flags}");
        // Glyph images come from the unpacked TrueType.
        let mut g = crate::render::Glyphs::of(&f, 0);
        assert_eq!(g.num_glyphs, 6253);
        let a = g.gid('A' as u32).unwrap();
        assert!(g.render(a, 32).is_some_and(|b| b.w > 10));
    }
    // Damaged: font data beyond the end is an error, not a panic.
    let mut bad = eot::build(&ttf, false);
    bad.truncate(bad.len() / 2);
    let n = bad.len() as u32;
    bad[..4].copy_from_slice(&n.to_le_bytes());
    assert!(load_bytes(Path::new("t.eot"), bad, Kind::Eot).is_err());
}

#[test]
fn variable_font_instances_are_faces() {
    // Ubuntu Mono [wght]: Regular, Medium, Bold (fvar named instances).
    let Some(f) = try_load("/usr/share/fonts/truetype/ubuntu/UbuntuMono[wght].ttf") else { return };
    let names = f.face_names();
    assert_eq!(f.face_count(), names.len());
    assert!(f.face_count() >= 2, "{names:?}");
    let first = f.slot(0).and_then(|s| s.inst.clone()).unwrap();
    let last = f.slot(f.face_count() - 1).and_then(|s| s.inst.clone()).unwrap();
    assert!(names[0].ends_with(&first.name) && first.coords.iter().any(|(t, _)| t == "wght"));
    // The first view is the default instance.
    assert!(f.slot(f.default_face()).unwrap().inst.as_ref().unwrap().default);
    let doc = f.info(f.face_count() - 1);
    assert_eq!(field(&doc, "Style").as_deref(), Some(last.name.as_str()));
    assert!(field(&doc, "Axis Values").unwrap().starts_with("wght "));
    // FreeType draws each instance: H is darker in the last one.
    let ink = |i: usize| {
        let mut g = crate::render::Glyphs::of(&f, i);
        let gid = g.gid('H' as u32).unwrap();
        g.render(gid, 64).map(|b| b.alpha.iter().map(|&a| a as u32).sum::<u32>()).unwrap()
    };
    assert!(ink(f.face_count() - 1) > ink(0), "{} {}", ink(0), ink(f.face_count() - 1));
}

#[test]
fn fon_faces_of_one_name_get_sizes() {
    let face = |family: &str, w: u16, h: u16| legacy::LegacyFace {
        family: family.into(),
        style: "Regular".into(),
        fnt: Some(legacy::FntInfo { pixel_size: (w, h), ..Default::default() }),
        ..Default::default()
    };
    let mut faces = vec![face("Terminal", 5, 12), face("Terminal", 7, 12), face("Terminal", 0, 16)];
    name_sizes(&mut faces);
    let names: Vec<&str> = faces.iter().map(|f| f.size_name.as_str()).collect();
    assert_eq!(names, ["5\u{00D7}12", "7\u{00D7}12", "16 px"]);
    // Different names: nothing added.
    let mut faces = vec![face("Terminal", 5, 12), face("Terminal Greek 869", 6, 8)];
    name_sizes(&mut faces);
    assert!(faces.iter().all(|f| f.size_name.is_empty()));
}
