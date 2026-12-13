//! English names of BCP 47 language tags, for the `meta` table (dlng, slng)
//! and later the Coverage tab. Data: data/langs.z, built by
//! tools/gen_langs.py from the IANA Language Subtag Registry (CC0 1.0).
//! Decompressed on first use. Platform independent, covered by tests.

use std::collections::HashMap;
use std::sync::OnceLock;

const DATA: &[u8] = include_bytes!("../data/langs.z");

struct Names {
    languages: HashMap<String, String>,
    scripts: HashMap<String, String>,
    regions: HashMap<String, String>,
}

fn names() -> &'static Names {
    static N: OnceLock<Names> = OnceLock::new();
    N.get_or_init(|| {
        let text = miniz_oxide::inflate::decompress_to_vec_zlib(DATA).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let mut n = Names { languages: HashMap::new(), scripts: HashMap::new(), regions: HashMap::new() };
        for line in text.lines() {
            let mut f = line.splitn(3, ';');
            let (Some(k), Some(tag), Some(name)) = (f.next(), f.next(), f.next()) else { continue };
            let map = match k {
                "L" => &mut n.languages,
                "S" => &mut n.scripts,
                "R" => &mut n.regions,
                _ => continue,
            };
            map.insert(tag.to_ascii_lowercase(), name.to_string());
        }
        n
    })
}

/// "en" → "English", "sr-Cyrl" → "Serbian (Cyrillic)", "Latn" → "Latin",
/// "en-US" → "English (United States)". Unknown parts: the tag as it is.
pub fn tag_name(tag: &str) -> String {
    let tag = tag.trim();
    let n = names();
    let parts: Vec<&str> = tag.split(['-', '_']).filter(|p| !p.is_empty()).collect();
    let Some(first) = parts.first() else { return String::new() };
    let low = |s: &str| s.to_ascii_lowercase();
    let is_script = |s: &str| s.len() == 4 && s.chars().all(|c| c.is_ascii_alphabetic());
    let mut rest = &parts[1..];
    // A script alone ("Latn"), or with an undetermined language ("und-Latn").
    let lang = if is_script(first) {
        rest = &parts[..];
        None
    } else if low(first) == "und" {
        None
    } else {
        match n.languages.get(&low(first)) {
            Some(l) => Some(l.clone()),
            None => return tag.to_string(),
        }
    };
    let mut extra: Vec<String> = Vec::new();
    for p in rest {
        let name = if is_script(p) { n.scripts.get(&low(p)) } else { n.regions.get(&low(p)) };
        match name {
            Some(v) => extra.push(v.clone()),
            None => return tag.to_string(),
        }
    }
    match (lang, extra.is_empty()) {
        (Some(l), true) => l,
        (Some(l), false) => format!("{l} ({})", extra.join(", ")),
        (None, false) => extra.join(", "),
        (None, true) => tag.to_string(),
    }
}

/// A comma-separated list of tags (`meta` dlng / slng) as names, without repeats.
pub fn list_names(list: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for t in list.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        let name = tag_name(t);
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags() {
        assert_eq!(tag_name("en"), "English");
        assert_eq!(tag_name("ru"), "Russian");
        assert_eq!(tag_name("fil"), "Filipino");
        assert_eq!(tag_name("Latn"), "Latin");
        assert_eq!(tag_name("sr-Cyrl"), "Serbian (Cyrillic)");
        assert_eq!(tag_name("en-US"), "English (United States)");
        assert_eq!(tag_name("zh-Hant-TW"), "Chinese (Han (Traditional variant), Taiwan, Province of China)");
        assert_eq!(tag_name("und-Cyrl"), "Cyrillic");
        assert_eq!(tag_name("qqq-Zzzx"), "qqq-Zzzx");
        assert_eq!(list_names("en, ru,en ,Latn"), "English, Russian, Latin");
    }
}
