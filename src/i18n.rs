//! Interface translations: langs\<code>.lng next to the plugin, selected with
//! [Preferences] Language=<code> (three letters, e.g. rus). English is built in.
//!
//! File format (UTF-8, BOM allowed): `Key=Text` per line, `;` starts a comment,
//! `[Section]` lines are allowed and ignored. An empty or missing text falls
//! back to English. `%1`, `%2` are replaced with values; `\n` is a line break.
//! Platform independent, covered by tests.

use std::collections::HashMap;
use std::sync::RwLock;

/// (group, key, English text). The order is the order in the .lng files.
pub const STRINGS: &[(&str, &str, &str)] = &[
    ("Tabs", "TabSpecimen", "Specimen"),
    ("Tabs", "TabCoverage", "Coverage"),
    ("Tabs", "TabGlyphs", "Glyphs"),
    ("Tabs", "TabInfo", "Info"),
    ("Tabs", "TabTester", "Tester"),
    ("Tabs", "TabSettings", "Settings"),
    ("Tabs", "TabAbout", "About"),
    ("Faces", "FaceOf", "Face %1/%2"),
    ("Info sections", "SecGeneral", "General"),
    ("Info sections", "SecCreator", "Creator"),
    ("Info sections", "SecLegal", "Legal"),
    ("Info sections", "SecDetails", "Details"),
    ("Info sections", "SecTechSpecs", "Tech Specs"),
    ("Info fields", "Family", "Family"),
    ("Info fields", "Style", "Style"),
    ("Info fields", "Version", "Version"),
    ("Info fields", "Glyphs", "Glyphs"),
    ("Info fields", "Faces", "Faces"),
    ("Info fields", "FullName", "Full name"),
    ("Info fields", "PostscriptName", "Postscript name"),
    ("Info fields", "UniqueId", "Unique ID"),
    ("Info fields", "CreationDate", "Creation date"),
    ("Info fields", "ModificationDate", "Modification date"),
    ("Info fields", "Description", "Description"),
    ("Info fields", "Designer", "Designer"),
    ("Info fields", "Manufacturer", "Manufacturer"),
    ("Info fields", "Vendor", "Vendor"),
    ("Info fields", "DesignerUrl", "Designer URL"),
    ("Info fields", "VendorUrl", "Vendor URL"),
    ("Info fields", "Copyright", "Copyright"),
    ("Info fields", "Trademark", "Trademark"),
    ("Info fields", "LicenseUrl", "License URL"),
    ("Info fields", "License", "License"),
    ("Info fields", "Embedding", "Embedding"),
    ("Info fields", "Format", "Format"),
    ("Info fields", "DesignLanguages", "Design Languages"),
    ("Info fields", "Languages", "Supported Languages"),
    ("Info fields", "Features", "OpenType Features"),
    ("Info fields", "CharacterVariants", "Character Variants"),
    ("Info fields", "StylisticSets", "Stylistic Sets"),
    ("Info fields", "Kerning", "Kerning"),
    ("Info fields", "Hinting", "Hinting"),
    ("Info fields", "Panose", "PANOSE"),
    ("Info fields", "UnitsPerEm", "Units per EM"),
    ("Info fields", "Yes", "Yes"),
    ("Info fields", "No", "No"),
    ("Glyphs", "AllGlyphs", "All Glyphs: %1"),
    ("Glyphs", "OtherCodes", "Other code points: %1"),
    ("Glyphs", "Unencoded", "Unencoded glyphs: %1"),
    ("Glyphs", "ColrComponents", "COLR components: %1"),
    ("Glyphs", "UnicodeRanges", "Unicode Ranges"),
    ("Glyphs", "NotCoveredSwitch", "Not covered"),
    ("Glyphs", "CellSize", "Cell Size"),
    ("Glyphs", "ShowMetrics", "Show Metrics"),
    ("Glyphs", "RangesOff", "Unicode Ranges is off"),
    ("Glyphs", "TocFilter", "Filter"),
    ("Glyphs", "MetricAscender", "ascender"),
    ("Glyphs", "MetricCapHeight", "cap height"),
    ("Glyphs", "MetricXHeight", "x-height"),
    ("Glyphs", "MetricBaseline", "baseline"),
    ("Glyphs", "MetricDescender", "descender"),
    ("Coverage", "NofM", "%1 of %2"),
    ("Coverage", "StatLanguages", "Languages"),
    ("Coverage", "StatSpeakers", "Speakers"),
    ("Coverage", "StatScripts", "Scripts"),
    ("Coverage", "StatMethod", "Characters only, shaping is not checked"),
    ("Coverage", "ColScript", "Script"),
    ("Coverage", "ColCoverage", "Coverage"),
    ("Coverage", "ColLangs", "Langs"),
    ("Coverage", "ColLanguage", "Language"),
    ("Coverage", "ColSpeakers", "Speakers"),
    ("Coverage", "HistoricalLangs", "Historical languages"),
    ("Coverage", "ConstructedLangs", "Constructed languages"),
    ("Coverage", "SecondaryOrths", "Secondary orthographies"),
    ("Coverage", "UncoveredLangs", "Uncovered languages"),
    ("Coverage", "LettersOnly", "Letters only"),
    ("Coverage", "CoverageFilter", "Filter by script, language or ISO code"),
    ("Coverage", "NothingFound", "Nothing found."),
    ("Coverage", "NoUnicodeMap", "This font has no Unicode character map: its language coverage is unknown."),
    ("Coverage", "Back", "Back"),
    ("Coverage", "NofMChars", "%1 of %2 characters"),
    ("Coverage", "NSpeakers", "%1 speakers"),
    ("Coverage", "OrthStatus", "%1 orthography"),
    ("Coverage", "StatusHistorical", "historical language"),
    ("Coverage", "StatusConstructed", "constructed language"),
    ("Coverage", "ValidityDraft", "draft language data"),
    ("Coverage", "ValidityPreliminary", "preliminary language data"),
    ("Coverage", "ValidityVerified", "verified language data"),
    ("Coverage", "GroupNote", "This language needs all its scripts together: %1. The characters below are of all of them."),
    ("Coverage", "MissingChars", "Missing characters"),
    ("Coverage", "NothingMissing", "The font has every required character."),
    ("Coverage", "SetBase", "Base characters"),
    ("Coverage", "SetMarks", "Marks"),
    ("Coverage", "SetAuxiliary", "Auxiliary"),
    ("Coverage", "SetPunctuation", "Punctuation"),
    ("Coverage", "SetNumerals", "Numerals"),
    ("Coverage", "SetCurrency", "Currency"),
    ("Coverage", "NotCounted", "not counted (Letters only)"),
    ("Coverage", "Requirements", "Design requirements"),
    ("Coverage", "Note", "Note"),
    ("Context menu", "CopyValue", "Copy Value"),
    ("Context menu", "CopyRow", "Copy Row"),
    ("Context menu", "CopySection", "Copy Section"),
    ("Context menu", "CopySubsection", "Copy Subsection"),
    ("Context menu", "CopyAll", "Copy All"),
    ("Context menu", "OpenLink", "Open Link"),
    ("Messages", "NotReady", "This tab is not ready yet."),
    ("Messages", "ErrLoad", "Unable to read the font: %1"),
    ("About", "AboutText", "FontLister %1\nA Lister plugin for Total Commander to view font files.\n\nFont tables: read-fonts (Google Fontations). WOFF and WOFF2: wuff. Type 1, FON, FNT: FreeType. OpenType-SVG, COLR v1: resvg. EOT: eot-parse. Character names: Unicode 17.0. Language names: IANA Language Subtag Registry. Language coverage: Hyperglot (Rosetta Type)."),
];

/// Parse a .lng file: Key=Text lines.
pub fn parse(text: &str) -> HashMap<String, String> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim().replace("\\n", "\n");
            if !v.is_empty() {
                map.insert(k.trim().to_string(), v);
            }
        }
    }
    map
}

/// A valid language code: three ASCII letters. "eng" means built-in English.
pub fn valid_code(code: &str) -> Option<String> {
    let c = code.trim().to_ascii_lowercase();
    (c.len() == 3 && c.chars().all(|ch| ch.is_ascii_lowercase())).then_some(c)
}

static CURRENT: RwLock<Option<HashMap<String, String>>> = RwLock::new(None);

/// Use these translations (None = English).
pub fn set(map: Option<HashMap<String, String>>) {
    if let Ok(mut g) = CURRENT.write() {
        *g = map;
    }
}

fn english(key: &str) -> &'static str {
    STRINGS.iter().find(|(_, k, _)| *k == key).map(|(_, _, t)| *t).unwrap_or("?")
}

fn lookup(map: Option<&HashMap<String, String>>, key: &str) -> String {
    map.and_then(|m| m.get(key).cloned()).unwrap_or_else(|| english(key).to_string())
}

/// Text for `key` in the current language.
pub fn tr(key: &str) -> String {
    let g = CURRENT.read().ok();
    lookup(g.as_ref().and_then(|g| g.as_ref()), key)
}

/// Text for `key` with %1, %2, … replaced by `args`.
pub fn trf(key: &str, args: &[&str]) -> String {
    let mut s = tr(key);
    for (i, a) in args.iter().enumerate().rev() {
        s = s.replace(&format!("%{}", i + 1), a);
    }
    s
}

/// Contents of a .lng file: every key with its English text as a comment;
/// `with_english` = the English text as the value (template), else empty.
#[cfg(test)]
pub fn make_file(header: &str, with_english: bool) -> String {
    let mut out = String::from(header);
    let mut group = "";
    for (g, k, t) in STRINGS {
        if *g != group {
            out.push_str(&format!("\n; --- {g} ---\n"));
            group = g;
        }
        let t = t.replace('\n', "\\n");
        out.push_str(&format!("; {t}\n{k}={}\n", if with_english { t.as_str() } else { "" }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_fallback() {
        let m = parse("\u{FEFF}; comment\n[Strings]\nFamily = Семейство\nStyle=\nFaceOf=Начертание %1 из %2\nBad line\n");
        assert_eq!(lookup(Some(&m), "Family"), "Семейство");
        // Empty value and missing key: English.
        assert_eq!(lookup(Some(&m), "Style"), "Style");
        assert_eq!(lookup(Some(&m), "Version"), "Version");
        assert_eq!(lookup(None, "Version"), "Version");
        assert_eq!(m.get("FaceOf").unwrap(), "Начертание %1 из %2");
    }

    #[test]
    fn codes() {
        assert_eq!(valid_code("RUS"), Some("rus".into()));
        assert_eq!(valid_code("ru"), None);
        assert_eq!(valid_code("../x"), None);
        assert_eq!(valid_code("r1s"), None);
    }

    #[test]
    fn keys_unique() {
        let mut keys: Vec<&str> = STRINGS.iter().map(|s| s.1).collect();
        keys.sort();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n, "duplicate keys");
    }

    /// The shipped .lng files contain exactly the plugin's keys.
    #[test]
    fn shipped_files_in_sync() {
        for (name, text) in [("template.lng", include_str!("../langs/template.lng"))] {
            let mut file_keys: Vec<String> = text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with(';') && !l.starts_with('[') && !l.starts_with('\u{FEFF}'))
                .filter_map(|l| l.split_once('=').map(|(k, _)| k.trim().to_string()))
                .collect();
            file_keys.sort();
            let mut keys: Vec<String> = STRINGS.iter().map(|s| s.1.to_string()).collect();
            keys.sort();
            assert_eq!(file_keys, keys, "{name}");
        }
        // The template's values are the English texts.
        let t = parse(include_str!("../langs/template.lng"));
        for (_, k, e) in STRINGS {
            assert_eq!(t.get(*k).map(String::as_str), Some(*e), "{k}");
        }
    }

    /// Writes langs/template.lng.
    /// Run: cargo test write_lang_files -- --ignored
    #[test]
    #[ignore]
    fn write_lang_files() {
        let head = "\u{FEFF}; FontLister interface language file (UTF-8).\n\
                    ; Use: copy this file to langs\\<code>.lng (three letters, e.g. deu.lng),\n\
                    ; write the translations after \"=\" and set [Preferences] Language=<code>\n\
                    ; in FontLister.ini. Lines starting with \";\" are comments.\n\
                    ; An empty or missing text uses the built-in English.\n\
                    ; %1, %2 = values inserted by the plugin. \\n = line break.\n\
                    ;\n; Language: English\n; Author:\n";
        let crlf = |s: String| s.replace('\n', "\r\n");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("langs");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("template.lng"), crlf(make_file(head, true))).unwrap();
    }
}
