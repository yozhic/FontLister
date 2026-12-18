//! Friendly names of OpenType layout feature tags: the Microsoft OpenType
//! "Registered features" list
//! (https://learn.microsoft.com/typography/opentype/spec/featuretags).

const NAMES: &[(&str, &str)] = &[
    ("aalt", "Access All Alternates"),
    ("abvf", "Above-base Forms"),
    ("abvm", "Above-base Mark Positioning"),
    ("abvs", "Above-base Substitutions"),
    ("afrc", "Alternative Fractions"),
    ("akhn", "Akhand"),
    ("apkn", "Kerning for Alternate Proportional Widths"),
    ("blwf", "Below-base Forms"),
    ("blwm", "Below-base Mark Positioning"),
    ("blws", "Below-base Substitutions"),
    ("c2pc", "Petite Capitals From Capitals"),
    ("c2sc", "Small Capitals From Capitals"),
    ("calt", "Contextual Alternates"),
    ("case", "Case-sensitive Forms"),
    ("ccmp", "Glyph Composition / Decomposition"),
    ("cfar", "Conjunct Form After Ro"),
    ("chws", "Contextual Half-width Spacing"),
    ("cjct", "Conjunct Forms"),
    ("clig", "Contextual Ligatures"),
    ("cpct", "Centered CJK Punctuation"),
    ("cpsp", "Capital Spacing"),
    ("cswh", "Contextual Swash"),
    ("curs", "Cursive Positioning"),
    ("dist", "Distances"),
    ("dlig", "Discretionary Ligatures"),
    ("dnom", "Denominators"),
    ("dtls", "Dotless Forms"),
    ("expt", "Expert Forms"),
    ("falt", "Final Glyph on Line Alternates"),
    ("fin2", "Terminal Forms #2"),
    ("fin3", "Terminal Forms #3"),
    ("fina", "Terminal Forms"),
    ("flac", "Flattened Accent Forms"),
    ("frac", "Fractions"),
    ("fwid", "Full Widths"),
    ("half", "Half Forms"),
    ("haln", "Halant Forms"),
    ("halt", "Alternate Half Widths"),
    ("hist", "Historical Forms"),
    ("hkna", "Horizontal Kana Alternates"),
    ("hlig", "Historical Ligatures"),
    ("hngl", "Hangul"),
    ("hojo", "Hojo Kanji Forms"),
    ("hwid", "Half Widths"),
    ("init", "Initial Forms"),
    ("isol", "Isolated Forms"),
    ("ital", "Italics"),
    ("jalt", "Justification Alternates"),
    ("jp04", "JIS2004 Forms"),
    ("jp78", "JIS78 Forms"),
    ("jp83", "JIS83 Forms"),
    ("jp90", "JIS90 Forms"),
    ("kern", "Kerning"),
    ("lfbd", "Left Bounds"),
    ("liga", "Standard Ligatures"),
    ("ljmo", "Leading Jamo Forms"),
    ("lnum", "Lining Figures"),
    ("locl", "Localized Forms"),
    ("ltra", "Left-to-right Alternates"),
    ("ltrm", "Left-to-right Mirrored Forms"),
    ("mark", "Mark Positioning"),
    ("med2", "Medial Forms #2"),
    ("medi", "Medial Forms"),
    ("mgrk", "Mathematical Greek"),
    ("mkmk", "Mark to Mark Positioning"),
    ("mset", "Mark Positioning via Substitution"),
    ("nalt", "Alternate Annotation Forms"),
    ("nlck", "NLC Kanji Forms"),
    ("nukt", "Nukta Forms"),
    ("numr", "Numerators"),
    ("onum", "Oldstyle Figures"),
    ("opbd", "Optical Bounds"),
    ("ordn", "Ordinals"),
    ("ornm", "Ornaments"),
    ("palt", "Proportional Alternate Widths"),
    ("pcap", "Petite Capitals"),
    ("pkna", "Proportional Kana"),
    ("pnum", "Proportional Figures"),
    ("pref", "Pre-base Forms"),
    ("pres", "Pre-base Substitutions"),
    ("pstf", "Post-base Forms"),
    ("psts", "Post-base Substitutions"),
    ("pwid", "Proportional Widths"),
    ("qwid", "Quarter Widths"),
    ("rand", "Randomize"),
    ("rclt", "Required Contextual Alternates"),
    ("rkrf", "Rakar Forms"),
    ("rlig", "Required Ligatures"),
    ("rphf", "Reph Form"),
    ("rtbd", "Right Bounds"),
    ("rtla", "Right-to-left Alternates"),
    ("rtlm", "Right-to-left Mirrored Forms"),
    ("ruby", "Ruby Notation Forms"),
    ("rvrn", "Required Variation Alternates"),
    ("salt", "Stylistic Alternates"),
    ("sinf", "Scientific Inferiors"),
    ("size", "Optical size"),
    ("smcp", "Small Capitals"),
    ("smpl", "Simplified Forms"),
    ("ssty", "Math Script-style Alternates"),
    ("stch", "Stretching Glyph Decomposition"),
    ("subs", "Subscript"),
    ("sups", "Superscript"),
    ("swsh", "Swash"),
    ("titl", "Titling"),
    ("tjmo", "Trailing Jamo Forms"),
    ("tnam", "Traditional Name Forms"),
    ("tnum", "Tabular Figures"),
    ("trad", "Traditional Forms"),
    ("twid", "Third Widths"),
    ("unic", "Unicase"),
    ("valt", "Alternate Vertical Metrics"),
    ("vapk", "Kerning for Alternate Proportional Vertical Metrics"),
    ("vatu", "Vattu Variants"),
    ("vchw", "Vertical Contextual Half-width Spacing"),
    ("vert", "Vertical Alternates"),
    ("vhal", "Alternate Vertical Half Metrics"),
    ("vjmo", "Vowel Jamo Forms"),
    ("vkna", "Vertical Kana Alternates"),
    ("vkrn", "Vertical Kerning"),
    ("vpal", "Proportional Alternate Vertical Metrics"),
    ("vrt2", "Vertical Alternates and Rotation"),
    ("vrtr", "Vertical Alternates for Rotation"),
    ("zero", "Slashed Zero"),
];

/// Number of a stylistic set (ss01–ss20) or character variant (cv01–cv99).
pub fn numbered(tag: &str, prefix: &str, max: u32) -> Option<u32> {
    let n: u32 = tag.strip_prefix(prefix)?.parse().ok()?;
    (tag.len() == 4 && (1..=max).contains(&n)).then_some(n)
}

pub fn is_stylistic_set(tag: &str) -> bool {
    numbered(tag, "ss", 20).is_some()
}

pub fn is_character_variant(tag: &str) -> bool {
    numbered(tag, "cv", 99).is_some()
}

/// Numbers of stylistic sets or character variants for the Details
/// section: "1, 2, 5–8" (runs of three and more without gaps joined by an
/// en dash); a number with a name stands alone, the name after a middle
/// dot: "1 · Reference Mark, 2 · Dotted Cross, 4–6".
pub fn number_list(items: &[(u32, Option<String>)]) -> String {
    let mut items: Vec<(u32, Option<String>)> = items.to_vec();
    items.sort_by_key(|i| i.0);
    items.dedup_by_key(|i| i.0);
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let (n, name) = &items[i];
        if let Some(name) = name {
            out.push(format!("{n} \u{b7} {name}"));
            i += 1;
            continue;
        }
        // A run of unnamed consecutive numbers.
        let mut j = i;
        while j + 1 < items.len() && items[j + 1].1.is_none() && items[j + 1].0 == items[j].0 + 1 {
            j += 1;
        }
        match j - i {
            0 => out.push(n.to_string()),
            // Two neighbours: a comma, not a range.
            1 => out.push(format!("{n}, {}", items[j].0)),
            _ => out.push(format!("{n}\u{2013}{}", items[j].0)),
        }
        i = j + 1;
    }
    out.join(", ")
}

/// Numbered features with names as lines of columns: "<Tab>1.<Tab>Name"
/// (the number right-aligned, then the name); a number without a name has
/// an empty name.
pub fn number_lines(items: &[(u32, Option<String>)]) -> Vec<String> {
    let mut items: Vec<(u32, Option<String>)> = items.to_vec();
    items.sort_by_key(|i| i.0);
    items.dedup_by_key(|i| i.0);
    items.iter().map(|(n, name)| format!("\t{n}.\t{}", name.as_deref().unwrap_or(""))).collect()
}

/// "Stylistic set 3", "Character variant 12", "Kerning"; empty if unknown.
pub fn functionality(tag: &str) -> String {
    let tag = tag.trim();
    if let Some(n) = numbered(tag, "ss", 20) {
        return format!("Stylistic set {n}");
    }
    if let Some(n) = numbered(tag, "cv", 99) {
        return format!("Character variant {n}");
    }
    if tag == "RQD" {
        return "Required feature (legacy)".into();
    }
    NAMES.iter().find(|(t, _)| *t == tag).map(|(_, n)| n.to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(functionality("aalt"), "Access All Alternates");
        assert_eq!(functionality("ss03"), "Stylistic set 3");
        assert_eq!(functionality("cv12"), "Character variant 12");
        assert_eq!(functionality("ss21"), "");
        let n = |v: &[u32]| v.iter().map(|&x| (x, None)).collect::<Vec<_>>();
        assert_eq!(number_list(&n(&[1, 3, 5, 7, 8, 9, 10, 11, 12])), "1, 3, 5, 7\u{2013}12");
        assert_eq!(number_list(&n(&[4, 3, 2, 1])), "1\u{2013}4");
        assert_eq!(number_list(&n(&[1, 2])), "1, 2");
        assert_eq!(number_list(&n(&[1, 2, 4, 5, 6])), "1, 2, 4\u{2013}6");
        let named = [(1, Some("Reference Mark".to_string())), (2, Some("Dotted Cross".into())), (3, None), (4, None), (6, None)];
        assert_eq!(number_list(&named), "1 \u{b7} Reference Mark, 2 \u{b7} Dotted Cross, 3, 4, 6");
        assert_eq!(functionality("xyzw"), "");
        assert!(is_stylistic_set("ss20") && !is_stylistic_set("ss00"));
        assert!(is_character_variant("cv99") && !is_character_variant("cvxx"));
        // Sorted, so a reader can find a tag quickly; no repeats.
        assert!(NAMES.windows(2).all(|w| w[0].0 < w[1].0));
    }
}
