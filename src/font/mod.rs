//! Font files: format detection, unpacking and the Info document.
//! Platform independent, covered by tests.

pub mod be;
pub mod cff;
pub mod checks;
pub mod dfont;
pub mod eot;
pub mod features;
pub mod labels;
pub mod legacy;
pub mod model;
pub mod nfnt;
pub mod panose;
pub mod pfm;
pub mod sfnt;
pub mod typ1;
pub mod ttc;
pub mod winfnt;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use read_fonts::{FileRef, FontRef};

use model::InfoDoc;
use sfnt::Wrapper;

/// The format of the file as found by its first bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// TrueType / OpenType, one font.
    Sfnt,
    /// TrueType / OpenType collection (TTC, OTC).
    Collection,
    Woff,
    Woff2,
    /// A Mac resource fork: DFONT, or a classic suitcase without extension.
    Dfont,
    /// MacBinary (II, III) with a font in its resource fork.
    MacBinary,
    /// PostScript Type 1 (PFB binary, PFA text).
    Type1,
    /// Printer Font Metrics: shown with its PFB when one lies next to it.
    Pfm,
    /// Windows FON (several FNT in an executable) or one FNT.
    WinFont,
    /// Embedded OpenType (.eot, .fntdata in PowerPoint files).
    Eot,
}

/// Format by the first bytes. `data` may be only the start of the file
/// (4 KB); `file_len` is the whole size.
pub fn detect(data: &[u8], file_len: usize, ext: &str) -> Option<Kind> {
    let head = data.get(..4)?;
    match head {
        [0, 1, 0, 0] | b"true" | b"OTTO" | b"typ1" => return Some(Kind::Sfnt),
        b"ttcf" => return Some(Kind::Collection),
        b"wOFF" => return Some(Kind::Woff),
        b"wOF2" => return Some(Kind::Woff2),
        _ => {}
    }
    // EOT first: its first bytes are a size and may look like anything.
    if eot::looks_like(data, file_len) {
        return Some(Kind::Eot);
    }
    if data[0] == 0x80 && data[1] == 0x01 || data.starts_with(b"%!PS-AdobeFont") || data.starts_with(b"%!FontType1") {
        return Some(Kind::Type1);
    }
    if data.starts_with(b"MZ") {
        return Some(Kind::WinFont);
    }
    if nfnt::is_macbinary(data, file_len) {
        return Some(Kind::MacBinary);
    }
    let ext = ext.to_ascii_lowercase();
    if pfm::looks_like_len(data, file_len) && ext != "fnt" {
        return Some(Kind::Pfm);
    }
    // FNT: version 0x0200 or 0x0300, dfSize close to the file size.
    let ver = u16::from_le_bytes([data[0], data[1]]);
    let size = u32::from_le_bytes([data[2], data[3], *data.get(4)?, *data.get(5)?]) as usize;
    if (ver == 0x0200 || ver == 0x0300 || ver == 0x0100) && size <= file_len + 16 && size >= 118 {
        return Some(Kind::WinFont);
    }
    if dfont::looks_like_len(data, file_len) {
        return Some(Kind::Dfont);
    }
    None
}

/// The faces of a file, ready to show.
pub enum Faces {
    /// sfnt data (one font, or a collection unpacked from WOFF2) and how it
    /// was wrapped. Shared with the Glyphs tab without a copy.
    Sfnt { data: Rc<Vec<u8>>, wrapper: Wrapper, count: usize, otc: bool },
    /// A TTC / OTC file: only the table directories are in memory; the face
    /// to show is read from the file when needed (`ttc::extract`). Large
    /// collections (hundreds of MB) do not fit a 32-bit Total Commander twice.
    Collection { path: PathBuf, faces: Vec<ttc::FaceDir>, otc: bool },
    /// Resource fork (DFONT, suitcase, MacBinary): one sfnt per resource.
    Many { fonts: Vec<Rc<Vec<u8>>>, wrapper: Wrapper },
    /// Read with FreeType.
    Legacy { faces: Vec<legacy::LegacyFace>, container: String, pfm: Option<pfm::Pfm> },
}

pub struct FontFile {
    pub path: PathBuf,
    pub kind: Kind,
    pub faces: Faces,
    /// The EOT header, for an EOT file.
    pub eot: Option<eot::EotHeader>,
    /// What the face menu lists (`finish`).
    slots: Vec<Slot>,
}

/// A named instance of a variable font (fvar): what Windows lists as its
/// styles ("Thin" … "Black").
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    /// Number in fvar (0-based).
    pub index: u16,
    /// Typographic family of the font, the name of the instance.
    pub family: String,
    pub name: String,
    pub ps_name: Option<String>,
    /// (axis tag, value) in the order of the axes.
    pub coords: Vec<(String, f32)>,
    /// Every axis at its default: the font as it is.
    pub default: bool,
}

/// One entry of the face menu: a face of the file, or a named instance of a
/// variable face.
#[derive(Clone, Debug)]
pub struct Slot {
    pub face: usize,
    pub inst: Option<Instance>,
}

impl FontFile {
    /// No faces: a placeholder while the next file loads.
    pub fn empty(path: &Path) -> FontFile {
        FontFile {
            path: path.to_path_buf(),
            kind: Kind::Sfnt,
            faces: Faces::Legacy { faces: Vec::new(), container: String::new(), pfm: None },
            eot: None,
            slots: Vec::new(),
        }
    }

    /// Faces of the file (fonts of a collection).
    fn font_count(&self) -> usize {
        match &self.faces {
            Faces::Sfnt { count, .. } => *count,
            Faces::Collection { faces, .. } => faces.len(),
            Faces::Many { fonts, .. } => fonts.len(),
            Faces::Legacy { faces, .. } => faces.len(),
        }
    }

    /// Entries of the face menu: the faces, each variable one as its named
    /// instances.
    pub fn face_count(&self) -> usize {
        self.slots.len()
    }

    pub fn slot(&self, index: usize) -> Option<&Slot> {
        self.slots.get(index)
    }

    /// The entry to show first: the default instance of a variable font
    /// (the font as it is), else the first face.
    pub fn default_face(&self) -> usize {
        self.slots.iter().position(|s| s.inst.as_ref().is_some_and(|i| i.default)).unwrap_or(0)
    }

    /// The named instances of every face.
    fn finish(mut self) -> FontFile {
        let mut slots = Vec::new();
        for face in 0..self.font_count() {
            let insts = match &self.faces {
                Faces::Sfnt { data, .. } => FontRef::from_index(data, face as u32).map(|f| sfnt::instances(&f)).unwrap_or_default(),
                Faces::Collection { path, faces, .. } if faces[face].has(b"fvar") => std::fs::File::open(path)
                    .ok()
                    .and_then(|mut f| ttc::extract(&mut f, &faces[face], Some(&[*b"fvar", *b"name"])).ok())
                    .and_then(|d| FontRef::new(&d).ok().map(|f| sfnt::instances(&f)))
                    .unwrap_or_default(),
                Faces::Many { fonts, .. } => FontRef::new(&fonts[face]).map(|f| sfnt::instances(&f)).unwrap_or_default(),
                _ => Vec::new(),
            };
            if insts.is_empty() {
                slots.push(Slot { face, inst: None });
            }
            slots.extend(insts.into_iter().map(|i| Slot { face, inst: Some(i) }));
        }
        self.slots = slots;
        self
    }

    /// Info document for face `index` (0-based).
    pub fn info(&self, index: usize) -> InfoDoc {
        let mut doc = self.face_info(index);
        if let (Some(h), Some(tech)) = (&self.eot, doc.sections.iter_mut().find(|s| s.kind == model::SecKind::TechSpecs)) {
            tech.table_heading("EOT", "Embedded OpenType header");
            tech.grid(&["Property", "Value"], h.rows());
        }
        doc
    }

    fn face_info(&self, index: usize) -> InfoDoc {
        let count = self.face_count();
        let Some(slot) = self.slots.get(index.min(count.saturating_sub(1))) else { return broken("no face") };
        let (index, inst) = (slot.face, slot.inst.as_ref());
        match &self.faces {
            Faces::Sfnt { data, wrapper, otc, .. } => match FontRef::from_index(data, index as u32) {
                Ok(f) => sfnt::info(&f, data, index as u32, inst, *wrapper, *otc, count, None),
                Err(e) => broken(&e.to_string()),
            },
            Faces::Collection { path, faces, otc } => match ttc::extract_file(path, &faces[index], None) {
                Ok(d) => match FontRef::new(&d) {
                    // Offsets in the Tables grid are those of the file, not of the copy.
                    Ok(f) => sfnt::info(&f, &d, 0, inst, Wrapper::Collection, *otc, count, Some(&faces[index].file_offsets())),
                    Err(e) => broken(&e.to_string()),
                },
                Err(e) => broken(&e),
            },
            Faces::Many { fonts, wrapper } => match FontRef::new(&fonts[index]) {
                Ok(f) => sfnt::info(&f, &fonts[index], 0, inst, *wrapper, false, count, None),
                Err(e) => broken(&e.to_string()),
            },
            Faces::Legacy { faces, container, pfm } => legacy::info(faces, index, container, pfm.as_ref()),
        }
    }

    /// Short names of all faces, for the face menu. sfnt faces: only the
    /// `name` table is read (a collection may hold hundreds of faces).
    pub fn face_names(&self) -> Vec<String> {
        let numbered = |i: usize, t: String| if t.is_empty() { format!("#{}", i + 1) } else { t };
        let faces = self.font_names();
        self.slots
            .iter()
            .enumerate()
            .map(|(i, s)| match &s.inst {
                Some(inst) => sfnt::instance_title(inst),
                None => numbered(i, faces.get(s.face).cloned().unwrap_or_default()),
            })
            .collect()
    }

    /// Names of the faces of the file (without instances).
    fn font_names(&self) -> Vec<String> {
        let numbered = |i: usize, t: String| if t.is_empty() { format!("#{}", i + 1) } else { t };
        match &self.faces {
            Faces::Sfnt { data, .. } => (0..self.face_count())
                .map(|i| numbered(i, FontRef::from_index(data, i as u32).map(|f| sfnt::title(&f)).unwrap_or_default()))
                .collect(),
            Faces::Collection { path, faces, .. } => {
                let mut file = std::fs::File::open(path).ok();
                faces
                    .iter()
                    .enumerate()
                    .map(|(i, dir)| {
                        let t = file
                            .as_mut()
                            .and_then(|f| ttc::extract(f, dir, Some(&[*b"name"])).ok())
                            .and_then(|d| FontRef::new(&d).ok().map(|f| sfnt::title(&f)))
                            .unwrap_or_default();
                        numbered(i, t)
                    })
                    .collect()
            }
            Faces::Many { fonts, .. } => {
                fonts.iter().enumerate().map(|(i, d)| numbered(i, FontRef::new(d).map(|f| sfnt::title(&f)).unwrap_or_default())).collect()
            }
            Faces::Legacy { .. } => (0..self.font_count()).map(|i| numbered(i, self.info(i).title)).collect(),
        }
    }

    /// sfnt bytes of entry `index` and its index inside them, for FreeType:
    /// the face, and a named instance in bits 16 and up (1-based).
    /// None for the formats FreeType reads from other data (Legacy).
    pub fn face_data(&self, index: usize) -> Option<Result<(Rc<Vec<u8>>, isize), String>> {
        let slot = self.slots.get(index)?;
        let inst = slot.inst.as_ref().map_or(0, |i| (i.index as isize + 1) << 16);
        let index = slot.face;
        let r = match &self.faces {
            Faces::Sfnt { data, .. } => Ok((data.clone(), index as isize)),
            Faces::Collection { path, faces, .. } => {
                let dir = faces.get(index)?;
                ttc::extract_file(path, dir, None).map(|d| (Rc::new(d), 0))
            }
            Faces::Many { fonts, .. } => Ok((fonts.get(index)?.clone(), 0)),
            Faces::Legacy { .. } => return None,
        };
        Some(r.map(|(d, i)| (d, i | inst)))
    }
}

fn broken(msg: &str) -> InfoDoc {
    let mut s = model::Section::new(crate::i18n::tr("SecGeneral"));
    s.note(crate::i18n::trf("ErrLoad", &[msg]));
    InfoDoc { title: String::new(), sections: vec![s] }
}

/// Number of fonts in sfnt data (1 for a single font), None if unreadable.
fn sfnt_count(data: &[u8]) -> Option<usize> {
    match FileRef::new(data).ok()? {
        FileRef::Font(_) => Some(1),
        FileRef::Collection(c) => Some(c.len() as usize).filter(|&n| n > 0),
    }
}

/// Is any face of the collection CFF-based (OTC rather than TTC)?
fn is_otc(data: &[u8]) -> bool {
    FileRef::new(data).ok().is_some_and(|f| {
        f.fonts().flatten().any(|font| font.table_data(read_fonts::types::Tag::new(b"CFF ")).is_some())
    })
}

/// A file next to `path` with the same name and another extension (any case).
fn sibling(path: &Path, exts: &[&str]) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_string_lossy().to_lowercase();
    let dir = path.parent()?;
    let entries = std::fs::read_dir(dir).ok()?;
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == stem)
                && p.extension().is_some_and(|e| exts.iter().any(|x| e.to_string_lossy().eq_ignore_ascii_case(x)))
        })
        .collect();
    // Prefer the order of `exts`.
    found.sort_by_key(|p| {
        let e = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        exts.iter().position(|x| *x == e).unwrap_or(usize::MAX)
    });
    found.into_iter().next()
}

pub fn load(path: &Path) -> Result<FontFile, String> {
    use std::io::Read;
    // Files without extension and .bin files reach the plugin too: look at
    // the first 4 KB before reading the whole file.
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let file_len = f.metadata().map_err(|e| e.to_string())?.len() as usize;
    let mut head = vec![0u8; file_len.min(4096)];
    f.read_exact(&mut head).map_err(|e| e.to_string())?;
    let ext = path.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
    let kind = detect(&head, file_len, &ext).ok_or_else(|| "unknown format".to_string())?;
    if kind == Kind::Collection {
        // Table directories only; the faces stay in the file.
        use std::io::Seek;
        f.seek(std::io::SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        let faces = ttc::directories(&mut f, file_len as u64)?;
        let otc = faces.iter().any(|d| d.has(b"CFF ") || d.has(b"CFF2"));
        let faces = Faces::Collection { path: path.to_path_buf(), faces, otc };
        return Ok(FontFile { path: path.to_path_buf(), kind, faces, eot: None, slots: Vec::new() }.finish());
    }
    let data = read_all(&mut f, file_len)?;
    load_bytes(path, data, kind)
}

/// The whole file. A failed allocation is an error, not an abort of Total
/// Commander (in a 32-bit process a few hundred MB in one block may not be
/// available after an hour of work).
fn read_all(f: &mut std::fs::File, len: usize) -> Result<Vec<u8>, String> {
    use std::io::{Read, Seek};
    f.seek(std::io::SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    data.try_reserve_exact(len).map_err(|_| ttc::no_memory(len))?;
    f.read_to_end(&mut data).map_err(|e| e.to_string())?;
    Ok(data)
}

/// Fonts of a Mac resource fork: sfnt resources; else PostScript (POST,
/// read by FreeType from the original bytes); else bitmap fonts (NFNT, FONT).
fn resource_fork_faces(fork: &[u8], original: Vec<u8>, wrapper: Wrapper) -> Result<Faces, String> {
    let fonts: Vec<Rc<Vec<u8>>> =
        dfont::sfnt_resources(fork).into_iter().filter(|f| FontRef::new(f).is_ok()).map(Rc::new).collect();
    if !fonts.is_empty() {
        return Ok(Faces::Many { fonts, wrapper });
    }
    let container = sfnt::wrapper_text(wrapper).to_string();
    // Apple sfnt-wrapped Type 1 ("typ1"): rebuilt as PFA for FreeType. The
    // family comes from the FOND record (the Type 1 FamilyName is often short).
    // The style too: the FOND entry of size 0 that points to the resource.
    let fonds: Vec<nfnt::Fond> =
        dfont::resources(fork, b"FOND").into_iter().filter_map(|r| nfnt::parse_fond(r.name, &r.data)).collect();
    let mut faces = Vec::new();
    for r in dfont::resources(fork, b"sfnt") {
        let Some(pfa) = typ1::sfnt_typ1_to_pfa(&r.data) else { continue };
        let Ok(mut fs) = legacy::load(pfa, None) else { continue };
        let entry = fonds.iter().find_map(|fd| fd.assoc.iter().find(|a| a.id == r.id && a.size == 0).map(|a| (fd, a.style)));
        for f in &mut fs {
            if let Some((fd, style)) = entry.filter(|(fd, _)| !fd.family.is_empty()) {
                f.family = fd.family.clone();
                f.style = if style == 0 { "Regular".into() } else { nfnt::style_name(style) };
            }
            f.format = "Type 1 (Apple sfnt wrapper)".into();
        }
        faces.extend(fs);
    }
    if !faces.is_empty() {
        return Ok(Faces::Legacy { faces, container, pfm: None });
    }
    if !dfont::resources(fork, b"POST").is_empty() {
        let faces = legacy::load(original, None)?;
        return Ok(Faces::Legacy { faces, container, pfm: None });
    }
    let faces = legacy::mac_bitmap_faces(fork);
    if faces.is_empty() {
        return Err("no font in the resource fork".into());
    }
    Ok(Faces::Legacy { faces, container, pfm: None })
}

fn sfnt_faces(data: Vec<u8>, wrapper: Wrapper) -> Result<Faces, String> {
    let count = sfnt_count(&data).ok_or_else(|| "damaged sfnt data".to_string())?;
    let collection = data.starts_with(b"ttcf");
    let otc = collection && is_otc(&data);
    let wrapper = if collection && wrapper == Wrapper::None { Wrapper::Collection } else { wrapper };
    Ok(Faces::Sfnt { data: Rc::new(data), wrapper, count, otc })
}

pub fn load_bytes(path: &Path, data: Vec<u8>, kind: Kind) -> Result<FontFile, String> {
    let mut eot_header = None;
    let faces = match kind {
        Kind::Eot => {
            let (h, ttf) = eot::unpack(&data)?;
            drop(data);
            let wrapper = Wrapper::Eot(h.compressed());
            eot_header = Some(h);
            sfnt_faces(ttf, wrapper)?
        }
        Kind::Sfnt | Kind::Collection => sfnt_faces(data, Wrapper::None)?,
        Kind::Woff => sfnt_faces(wuff::decompress_woff1(&data).map_err(|e| format!("WOFF: {e:?}"))?, Wrapper::Woff)?,
        Kind::Woff2 => sfnt_faces(wuff::decompress_woff2(&data).map_err(|e| format!("WOFF2: {e:?}"))?, Wrapper::Woff2)?,
        Kind::Dfont | Kind::MacBinary => {
            let (fork, wrapper) = if kind == Kind::MacBinary {
                let fork = nfnt::macbinary_resource_fork(&data).ok_or_else(|| "damaged MacBinary".to_string())?.to_vec();
                (fork, Wrapper::MacBinary)
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dfont")) {
                (data.clone(), Wrapper::Dfont)
            } else {
                (data.clone(), Wrapper::Suitcase)
            };
            resource_fork_faces(&fork, data, wrapper)?
        }
        Kind::Type1 => {
            // Metrics next to the font: PFM (Windows) or AFM.
            let metrics_path = sibling(path, &["pfm", "afm"]);
            let metrics = metrics_path.as_ref().and_then(|p| std::fs::read(p).ok());
            let pfm = metrics.as_deref().and_then(pfm::parse);
            let faces = legacy::load(data, metrics.as_deref())?;
            Faces::Legacy { faces, container: String::new(), pfm }
        }
        Kind::Pfm => {
            let p = pfm::parse(&data).ok_or_else(|| "damaged PFM".to_string())?;
            match sibling(path, &["pfb", "pfa"]).and_then(|f| std::fs::read(f).ok()) {
                Some(font) => {
                    let faces = legacy::load(font, Some(&data))?;
                    Faces::Legacy { faces, container: String::new(), pfm: Some(p) }
                }
                None => {
                    // Metrics only: show what the PFM says.
                    let face = legacy::LegacyFace {
                        family: p.face.clone(),
                        style: p.style(),
                        postscript: p.postscript_name.clone(),
                        format: "PFM".into(),
                        kerning: p.kern_pairs > 0,
                        ..Default::default()
                    };
                    Faces::Legacy { faces: vec![face], container: "metrics only, no PFB found".into(), pfm: Some(p) }
                }
            }
        }
        Kind::WinFont => {
            // FreeType reads raster fonts; vector fonts (and anything FreeType
            // refuses) are read from the headers by our own code.
            let (own, description) = winfnt::parse(&data);
            let mut faces = match legacy::load(data, None) {
                Ok(f) => f,
                Err(e) if own.is_empty() => return Err(e),
                Err(_) => own.into_iter().map(legacy::LegacyFace::from_winfont).collect(),
            };
            for f in &mut faces {
                f.description = description.clone();
            }
            name_sizes(&mut faces);
            Faces::Legacy { faces, container: String::new(), pfm: None }
        }
    };
    Ok(FontFile { path: path.to_path_buf(), kind, faces, eot: eot_header, slots: Vec::new() }.finish())
}

/// A FON holds a font per size, often under one name (Terminal Regular six
/// times in app850.fon): when two faces share family and style, every face
/// gets its size in pixels after the name, "Terminal Regular 7×12" (width ×
/// height; a proportional font: "12 px").
fn name_sizes(faces: &mut [legacy::LegacyFace]) {
    let key = |f: &legacy::LegacyFace| (f.family.clone(), f.style.clone());
    let shared = faces.iter().enumerate().any(|(i, a)| faces[..i].iter().any(|b| key(a) == key(b)));
    if !shared {
        return;
    }
    for f in faces.iter_mut() {
        let Some(h) = &f.fnt else { continue };
        let (w, px) = h.pixel_size;
        f.size_name = if w > 0 { format!("{w}\u{00D7}{px}") } else { format!("{px} px") };
    }
}

#[cfg(test)]
mod tests;
