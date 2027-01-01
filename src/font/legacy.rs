//! Fonts read with FreeType: PostScript Type 1 (PFB, PFA), Windows bitmap and
//! vector fonts (FON, FNT). FreeType is built from source into the plugin
//! (crate freetype-rs, feature "bundled").

use std::ffi::CStr;
use std::os::raw::{c_char, c_long, c_ulong};

use freetype::Library;
use freetype::freetype_sys as ffi;

use super::be::latin1;
use super::labels;
use super::model::{InfoDoc, Section};
use super::pfm::Pfm;
use crate::i18n::tr;

// FreeType functions and records that freetype-sys does not declare.
// Layouts: freetype/t1tables.h (PS_FontInfoRec), freetype/ftwinfnt.h
// (FT_WinFNT_HeaderRec), freetype/ftfntfmt.h.
#[repr(C)]
struct PsFontInfoRec {
    version: *mut c_char,
    notice: *mut c_char,
    full_name: *mut c_char,
    family_name: *mut c_char,
    weight: *mut c_char,
    italic_angle: c_long,
    is_fixed_pitch: u8,
    underline_position: i16,
    underline_thickness: u16,
}

#[repr(C)]
#[allow(non_snake_case)]
struct WinFntHeaderRec {
    version: u16,
    file_size: c_ulong,
    copyright: [u8; 60],
    file_type: u16,
    nominal_point_size: u16,
    vertical_resolution: u16,
    horizontal_resolution: u16,
    ascent: u16,
    internal_leading: u16,
    external_leading: u16,
    italic: u8,
    underline: u8,
    strike_out: u8,
    weight: u16,
    charset: u8,
    pixel_width: u16,
    pixel_height: u16,
    pitch_and_family: u8,
    avg_width: u16,
    max_width: u16,
    first_char: u8,
    last_char: u8,
    default_char: u8,
    break_char: u8,
    bytes_per_row: u16,
    device_offset: c_ulong,
    face_name_offset: c_ulong,
    bits_pointer: c_ulong,
    bits_offset: c_ulong,
    reserved: u8,
    flags: c_ulong,
    A_space: u16,
    B_space: u16,
    C_space: u16,
    color_table_offset: u16,
    reserved1: [c_ulong; 4],
}

unsafe extern "C" {
    fn FT_Get_PS_Font_Info(face: ffi::FT_Face, info: *mut PsFontInfoRec) -> ffi::FT_Error;
    fn FT_Get_WinFNT_Header(face: ffi::FT_Face, header: *mut WinFntHeaderRec) -> ffi::FT_Error;
    fn FT_Get_Font_Format(face: ffi::FT_Face) -> *const c_char;
}

#[derive(Clone, Debug, Default)]
pub struct PsInfo {
    pub version: String,
    pub notice: String,
    pub full_name: String,
    pub family_name: String,
    pub weight: String,
    pub italic_angle: i64,
    pub is_fixed_pitch: bool,
    pub underline_position: i16,
    pub underline_thickness: u16,
}

#[derive(Clone, Debug, Default)]
pub struct FntInfo {
    pub version: u16,
    pub copyright: String,
    pub file_type: u16,
    pub point_size: u16,
    pub resolution: (u16, u16),
    pub ascent: u16,
    pub leading: (u16, u16),
    pub italic: bool,
    pub underline: bool,
    pub strike_out: bool,
    pub weight: u16,
    pub charset: u8,
    pub pixel_size: (u16, u16),
    pub pitch_and_family: u8,
    pub avg_width: u16,
    pub max_width: u16,
    pub chars: (u8, u8, u8, u8),
}

#[derive(Clone, Debug, Default)]
pub struct LegacyFace {
    pub family: String,
    pub style: String,
    pub postscript: String,
    pub format: String,
    pub glyphs: i64,
    pub kerning: bool,
    pub scalable: bool,
    pub fs_type: u16,
    pub sizes: Vec<(i16, i16)>,
    pub ps: Option<PsInfo>,
    pub fnt: Option<FntInfo>,
    /// FON: module description ("FONTRES 100,96,96 : Modern").
    pub description: String,
    /// Read by our own code (winfnt.rs, nfnt.rs), not by FreeType.
    pub own_reader: bool,
    /// Mac bitmap font (NFNT / FONT resource) and its point size.
    pub nfnt: Option<(super::nfnt::Nfnt, u16)>,
    /// FON with several faces of one name: the size in pixels, "7×12",
    /// added to the face name.
    pub size_name: String,
    /// The bytes FreeType read and the face index: for drawing glyphs.
    pub src: Option<(std::rc::Rc<Vec<u8>>, isize)>,
}

/// Bitmap fonts of a Mac resource fork: one face per NFNT (or FONT)
/// resource, named from the FOND family record that lists it.
pub fn mac_bitmap_faces(fork: &[u8]) -> Vec<LegacyFace> {
    use super::dfont::resources;
    use super::nfnt;
    let fonds: Vec<nfnt::Fond> = resources(fork, b"FOND").into_iter().filter_map(|r| nfnt::parse_fond(r.name, &r.data)).collect();
    let mut out = Vec::new();
    for typ in [b"NFNT", b"FONT"] {
        for r in resources(fork, typ) {
            let Some(f) = nfnt::parse_nfnt(&r.data) else { continue };
            let assoc = fonds.iter().find_map(|fd| fd.assoc.iter().find(|a| a.id == r.id).map(|a| (fd, a.clone())));
            let (family, size, style) = match &assoc {
                Some((fd, a)) => (fd.family.clone(), a.size, a.style),
                None => (r.name.clone().unwrap_or_default(), 0, 0),
            };
            let style_text = nfnt::style_name(style);
            let style_text = if size > 0 { format!("{size} {style_text}") } else { style_text };
            out.push(LegacyFace {
                family,
                style: style_text,
                format: "Mac bitmap (NFNT)".into(),
                glyphs: f.glyph_count() as i64,
                sizes: vec![(f.rect_width, f.rect_height)],
                own_reader: true,
                nfnt: Some((f, size)),
                ..Default::default()
            });
        }
    }
    out
}

impl LegacyFace {
    /// A face from our own FNT header reader (vector fonts).
    pub fn from_winfont(w: super::winfnt::WinFont) -> LegacyFace {
        let h = &w.header;
        let (first, last, _, _) = h.chars;
        LegacyFace {
            family: w.face_name.clone(),
            format: "Windows FNT".into(),
            glyphs: (last as i64 - first as i64 + 1).max(0),
            sizes: if w.vector { Vec::new() } else { vec![(h.pixel_size.0 as i16, h.pixel_size.1 as i16)] },
            fnt: Some(w.header),
            own_reader: true,
            ..Default::default()
        }
    }
}

fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    latin1(unsafe { CStr::from_ptr(p) }.to_bytes())
}

/// Read every face. `attach` = metrics file (PFM or AFM) for a Type 1 font.
pub fn load(data: Vec<u8>, attach: Option<&[u8]>) -> Result<Vec<LegacyFace>, String> {
    let lib = Library::init().map_err(|e| e.to_string())?;
    let data = std::rc::Rc::new(data);
    let first = lib.new_memory_face(data.clone(), 0).map_err(|e| e.to_string())?;
    let count = first.num_faces().max(1) as isize;
    drop(first);
    let mut faces = Vec::new();
    for i in 0..count.min(256) {
        let Ok(mut face) = lib.new_memory_face(data.clone(), i) else { continue };
        let raw = face.raw_mut() as *mut ffi::FT_FaceRec;
        if let Some(m) = attach {
            let mut args = ffi::FT_Open_Args {
                flags: ffi::FT_OPEN_MEMORY,
                memory_base: m.as_ptr(),
                memory_size: m.len() as ffi::FT_Long,
                pathname: std::ptr::null_mut(),
                stream: std::ptr::null_mut(),
                driver: std::ptr::null_mut(),
                num_params: 0,
                params: std::ptr::null_mut(),
            };
            // FreeType reads the metrics during the call and keeps no pointer.
            unsafe { ffi::FT_Attach_Stream(raw, &mut args) };
        }
        let mut f = LegacyFace {
            family: face.family_name().unwrap_or_default(),
            style: face.style_name().unwrap_or_default(),
            postscript: face.postscript_name().unwrap_or_default(),
            format: cstr(unsafe { FT_Get_Font_Format(raw) }),
            glyphs: face.num_glyphs() as i64,
            kerning: face.has_kerning(),
            scalable: face.is_scalable(),
            fs_type: unsafe { ffi::FT_Get_FSType_Flags(raw) },
            src: Some((data.clone(), i)),
            ..Default::default()
        };
        let r = unsafe { &*raw };
        if r.num_fixed_sizes > 0 && !r.available_sizes.is_null() {
            let sizes = unsafe { std::slice::from_raw_parts(r.available_sizes, r.num_fixed_sizes as usize) };
            f.sizes = sizes.iter().map(|s| (s.width, s.height)).collect();
        }
        let mut ps: PsFontInfoRec = unsafe { std::mem::zeroed() };
        if unsafe { FT_Get_PS_Font_Info(raw, &mut ps) } == 0 {
            f.ps = Some(PsInfo {
                version: cstr(ps.version),
                notice: cstr(ps.notice),
                full_name: cstr(ps.full_name),
                family_name: cstr(ps.family_name),
                weight: cstr(ps.weight),
                italic_angle: ps.italic_angle as i64,
                is_fixed_pitch: ps.is_fixed_pitch != 0,
                underline_position: ps.underline_position,
                underline_thickness: ps.underline_thickness,
            });
        }
        let mut h: WinFntHeaderRec = unsafe { std::mem::zeroed() };
        if unsafe { FT_Get_WinFNT_Header(raw, &mut h) } == 0 {
            let end = h.copyright.iter().position(|&c| c == 0).unwrap_or(60);
            f.fnt = Some(FntInfo {
                version: h.version,
                copyright: latin1(&h.copyright[..end]),
                file_type: h.file_type,
                point_size: h.nominal_point_size,
                resolution: (h.horizontal_resolution, h.vertical_resolution),
                ascent: h.ascent,
                leading: (h.internal_leading, h.external_leading),
                italic: h.italic != 0,
                underline: h.underline != 0,
                strike_out: h.strike_out != 0,
                weight: h.weight,
                charset: h.charset,
                pixel_size: (h.pixel_width, h.pixel_height),
                pitch_and_family: h.pitch_and_family,
                avg_width: h.avg_width,
                max_width: h.max_width,
                chars: (h.first_char, h.last_char, h.default_char, h.break_char),
            });
        }
        faces.push(f);
    }
    if faces.is_empty() { Err("no faces".into()) } else { Ok(faces) }
}

/// Is FreeType able to open this file at all?
pub fn can_open(data: &[u8]) -> bool {
    let Ok(lib) = Library::init() else { return false };
    lib.new_memory_face2(data, 0).is_ok()
}

/// Format line: "PostScript Type 1", "Windows FNT (raster)".
fn format_text(f: &LegacyFace, container: &str) -> String {
    let base = match f.format.as_str() {
        "Type 1" => "PostScript Type 1".to_string(),
        "Windows FNT" => {
            let kind = match &f.fnt {
                Some(h) if h.file_type & 1 != 0 => "vector",
                _ => "raster",
            };
            format!("Windows FNT ({kind})")
        }
        "" => "?".to_string(),
        other => other.to_string(),
    };
    if container.is_empty() { base } else { format!("{base}, {container}") }
}

/// The Info document for a face read with FreeType.
pub fn info(faces: &[LegacyFace], index: usize, container: &str, pfm: Option<&Pfm>) -> InfoDoc {
    let f = &faces[index.min(faces.len() - 1)];
    let ps = f.ps.clone().unwrap_or_default();
    let fnt = f.fnt.as_ref();

    let family = if !f.family.is_empty() { f.family.clone() } else { pfm.map(|p| p.face.clone()).unwrap_or_default() };
    // FNT: the style as Windows shows it (FreeType calls weight 700 "Regular").
    let style = match (fnt, pfm) {
        (Some(h), _) => labels::style_from(h.weight, h.italic),
        _ if !f.style.is_empty() => f.style.clone(),
        (_, Some(p)) => p.style(),
        _ => String::new(),
    };
    // "Family · Style", then the size of a bitmap face.
    let title = [super::sfnt::join_title(&family, &style), f.size_name.clone()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");

    let mut general = Section::new(tr("SecGeneral"));
    general.field(tr("Family"), family.clone());
    general.field(tr("Style"), style.clone());
    general.field(tr("Version"), ps.version.clone());
    general.field(tr("Glyphs"), f.glyphs.to_string());
    general.field(tr("Faces"), faces.len().to_string());
    general.field(tr("FullName"), ps.full_name.clone());
    let psname = if f.postscript.is_empty() { pfm.map(|p| p.postscript_name.clone()).unwrap_or_default() } else { f.postscript.clone() };
    general.field(tr("PostscriptName"), psname);

    let mut creator = Section::new(tr("SecCreator"));
    creator.field(tr("Description"), f.description.clone());

    let mut legal = Section::new(tr("SecLegal"));
    let mut copyright = ps.notice.clone();
    if copyright.is_empty() {
        copyright = fnt.map(|h| h.copyright.clone()).or_else(|| pfm.map(|p| p.copyright.clone())).unwrap_or_default();
    }
    legal.field(tr("Copyright"), copyright);
    if f.scalable {
        legal.field(tr("Embedding"), labels::embedding(f.fs_type));
    }

    let mut details = Section::new(tr("SecDetails"));
    details.field(tr("Format"), format_text(f, container));
    details.field(tr("Kerning"), tr(if f.kerning { "Yes" } else { "No" }));
    let charset = fnt.map(|h| h.charset).or_else(|| pfm.map(|p| p.charset));
    if let Some(cs) = charset {
        details.field(tr("Languages"), labels::charset(cs));
    }

    let mut tech = super::model::Section::of_kind(tr("SecTechSpecs"), super::model::SecKind::TechSpecs);
    if let Some(p) = &f.ps {
        tech.table_heading("FontInfo", "Type 1 font dictionary");
        tech.field("version", p.version.clone());
        tech.field("Notice", p.notice.clone());
        tech.field("FullName", p.full_name.clone());
        tech.field("FamilyName", p.family_name.clone());
        tech.field("Weight", p.weight.clone());
        tech.field("ItalicAngle", p.italic_angle.to_string());
        tech.field("isFixedPitch", p.is_fixed_pitch.to_string());
        tech.field("UnderlinePosition", p.underline_position.to_string());
        tech.field("UnderlineThickness", p.underline_thickness.to_string());
    }
    if let Some(h) = fnt {
        tech.table_heading("FNT", "Windows font header");
        tech.field("dfVersion", format!("{:#06X}", h.version));
        tech.field("dfCopyright", h.copyright.clone());
        tech.field("dfType", format!("{:#06X} {}", h.file_type, if h.file_type & 1 != 0 { "vector" } else { "raster" }));
        tech.field("dfPoints", h.point_size.to_string());
        tech.field("dfHorizRes, dfVertRes", format!("{}, {}", h.resolution.0, h.resolution.1));
        tech.field("dfAscent", h.ascent.to_string());
        tech.field("dfInternalLeading, dfExternalLeading", format!("{}, {}", h.leading.0, h.leading.1));
        tech.field("dfItalic, dfUnderline, dfStrikeOut", format!("{}, {}, {}", h.italic, h.underline, h.strike_out));
        tech.field("dfWeight", format!("{} {}", h.weight, labels::weight_class(h.weight)));
        tech.field("dfCharSet", format!("{} {}", h.charset, labels::charset(h.charset)));
        tech.field("dfPixWidth, dfPixHeight", format!("{}, {}", h.pixel_size.0, h.pixel_size.1));
        tech.field("dfPitchAndFamily", format!("{:#04X}", h.pitch_and_family));
        tech.field("dfAvgWidth, dfMaxWidth", format!("{}, {}", h.avg_width, h.max_width));
        let (a, b, c, d) = h.chars;
        tech.field("dfFirstChar, dfLastChar, dfDefaultChar, dfBreakChar", format!("{a}, {b}, {c}, {d}"));
    }
    if let Some((n, size)) = &f.nfnt {
        tech.table_heading("NFNT", "Mac bitmap font");
        tech.field("Point size", size.to_string());
        tech.field("fontType", format!("{:#06X}", n.font_type));
        tech.field("firstChar, lastChar", format!("{}, {}", n.first_char, n.last_char));
        tech.field("widMax, kernMax", format!("{}, {}", n.wid_max, n.kern_max));
        tech.field("fRectWidth, fRectHeight", format!("{}, {}", n.rect_width, n.rect_height));
        tech.field("ascent, descent, leading", format!("{}, {}, {}", n.ascent, n.descent, n.leading));
        tech.field("rowWords", n.row_words.to_string());
    }
    if !f.sizes.is_empty() {
        tech.heading("Bitmap sizes");
        let rows = f.sizes.iter().map(|(w, h)| vec![w.to_string(), h.to_string()]).collect();
        tech.grid(&["Width", "Height"], rows);
    }
    if let Some(p) = pfm {
        tech.table_heading("PFM", "Printer font metrics");
        for (k, v) in p.fields() {
            tech.field(k, v);
        }
    }
    if f.own_reader {
        tech.heading("Reader");
        tech.field("Read by", "FontLister (FreeType does not read this font)");
    } else {
        tech.heading("FreeType");
        tech.field("Driver format", f.format.clone());
    }
    tech.field("Faces in file", faces.len().to_string());

    tech.fields_to_grids();
    InfoDoc { title, sections: vec![general, creator, legal, details, tech].into_iter().filter(|s| !s.items.is_empty()).collect() }
}
