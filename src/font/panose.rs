//! PANOSE 1.0 (OS/2 panose) in words. The meaning of digits 1–9 depends on
//! digit 0, the Family Kind; names after the DirectWrite enumerations
//! (DWRITE_PANOSE_*, dwrite_1.h). Platform independent, covered by tests.

type Names = &'static [&'static str];

const KIND: Names = &["Any", "No Fit", "Latin Text", "Latin Hand Written", "Latin Decorative", "Latin Symbol"];
const WEIGHT: Names =
    &["Any", "No Fit", "Very Light", "Light", "Thin", "Book", "Medium", "Demi", "Bold", "Heavy", "Black", "Extra Black"];
const SERIF: Names = &[
    "Any", "No Fit", "Cove", "Obtuse Cove", "Square Cove", "Obtuse Square Cove", "Square", "Thin", "Oval", "Exaggerated", "Triangle",
    "Normal Sans", "Obtuse Sans", "Perpendicular Sans", "Flared", "Rounded", "Script",
];
const PROPORTION: Names =
    &["Any", "No Fit", "Old Style", "Modern", "Even Width", "Expanded", "Condensed", "Very Expanded", "Very Condensed", "Monospaced"];
const CONTRAST: Names = &[
    "Any", "No Fit", "None", "Very Low", "Low", "Medium Low", "Medium", "Medium High", "High", "Very High", "Horizontal Low",
    "Horizontal Medium", "Horizontal High", "Broken",
];
const STROKE: Names = &[
    "Any", "No Fit", "No Variation", "Gradual/Diagonal", "Gradual/Transitional", "Gradual/Vertical", "Gradual/Horizontal", "Rapid/Vertical",
    "Rapid/Horizontal", "Instant/Vertical", "Instant/Horizontal",
];
const ARM: Names = &[
    "Any", "No Fit", "Straight Arms/Horizontal", "Straight Arms/Wedge", "Straight Arms/Vertical", "Straight Arms/Single Serif",
    "Straight Arms/Double Serif", "Nonstraight Arms/Horizontal", "Nonstraight Arms/Wedge", "Nonstraight Arms/Vertical",
    "Nonstraight Arms/Single Serif", "Nonstraight Arms/Double Serif",
];
const LETTERFORM: Names = &[
    "Any", "No Fit", "Normal/Contact", "Normal/Weighted", "Normal/Boxed", "Normal/Flattened", "Normal/Rounded", "Normal/Off Center",
    "Normal/Square", "Oblique/Contact", "Oblique/Weighted", "Oblique/Boxed", "Oblique/Flattened", "Oblique/Rounded", "Oblique/Off Center",
    "Oblique/Square",
];
const MIDLINE: Names = &[
    "Any", "No Fit", "Standard/Trimmed", "Standard/Pointed", "Standard/Serifed", "High/Trimmed", "High/Pointed", "High/Serifed",
    "Constant/Trimmed", "Constant/Pointed", "Constant/Serifed", "Low/Trimmed", "Low/Pointed", "Low/Serifed",
];
const X_HEIGHT: Names = &[
    "Any", "No Fit", "Constant/Small", "Constant/Standard", "Constant/Large", "Ducking/Small", "Ducking/Standard", "Ducking/Large",
];
const TOOL: Names = &[
    "Any", "No Fit", "Flat Nib", "Pressure Point", "Engraved", "Ball", "Brush", "Rough", "Felt Pen/Brush Tip", "Wild Brush",
];
const SPACING: Names = &["Any", "No Fit", "Proportional Spaced", "Monospaced"];
const ASPECT_RATIO: Names = &["Any", "No Fit", "Very Condensed", "Condensed", "Normal", "Expanded", "Very Expanded"];
const TOPOLOGY: Names = &[
    "Any", "No Fit", "Roman Disconnected", "Roman Trailing", "Roman Connected", "Cursive Disconnected", "Cursive Trailing",
    "Cursive Connected", "Blackletter Disconnected", "Blackletter Trailing", "Blackletter Connected",
];
const FORM: Names = &[
    "Any", "No Fit", "Upright/No Wrapping", "Upright/Some Wrapping", "Upright/More Wrapping", "Upright/Extreme Wrapping",
    "Oblique/No Wrapping", "Oblique/Some Wrapping", "Oblique/More Wrapping", "Oblique/Extreme Wrapping", "Exaggerated/No Wrapping",
    "Exaggerated/Some Wrapping", "Exaggerated/More Wrapping", "Exaggerated/Extreme Wrapping",
];
const FINIALS: Names = &[
    "Any", "No Fit", "None/No Loops", "None/Closed Loops", "None/Open Loops", "Sharp/No Loops", "Sharp/Closed Loops", "Sharp/Open Loops",
    "Tapered/No Loops", "Tapered/Closed Loops", "Tapered/Open Loops", "Round/No Loops", "Round/Closed Loops", "Round/Open Loops",
];
const X_ASCENT: Names = &["Any", "No Fit", "Very Low", "Low", "Medium", "High", "Very High"];
const CLASS: Names = &[
    "Any", "No Fit", "Derivative", "Nonstandard Topology", "Nonstandard Elements", "Nonstandard Aspect", "Initials", "Cartoon",
    "Picture Stems", "Ornamented", "Text and Background", "Collage", "Montage",
];
const ASPECT: Names = &[
    "Any", "No Fit", "Super Condensed", "Very Condensed", "Condensed", "Normal", "Extended", "Very Extended", "Super Extended", "Monospaced",
];
const FILL: Names =
    &["Any", "No Fit", "Standard Solid Fill", "No Fill", "Patterned Fill", "Complex Fill", "Shaped Fill", "Drawn/Distressed"];
const LINING: Names = &["Any", "No Fit", "None", "Inline", "Outline", "Engraved", "Shadow", "Relief", "Backdrop"];
const DECO_TOPOLOGY: Names = &[
    "Any", "No Fit", "Standard", "Square", "Multiple Segment", "Art Deco", "Uneven Weighting", "Diverse Arms", "Diverse Forms",
    "Lombardic Forms", "Upper Case in Lower Case", "Implied Topology", "Horseshoe E and A", "Cursive", "Blackletter", "Swash Variance",
];
const RANGE: Names = &["Any", "No Fit", "Extended Collection", "Literals", "No Lower Case", "Small Caps"];
const SYMBOL: Names = &[
    "Any", "No Fit", "Montages", "Pictures", "Shapes", "Scientific", "Music", "Expert", "Patterns", "Borders", "Icons", "Logos",
    "Industry Specific",
];
const SYMBOL_RATIO: Names = &[
    "Any", "No Fit", "No Width", "Exceptionally Wide", "Super Wide", "Very Wide", "Wide", "Normal", "Narrow", "Very Narrow",
];

/// Digits 1–9 by Family Kind 2–5.
const TEXT: [(&str, Names); 9] = [
    ("Serif Style", SERIF),
    ("Weight", WEIGHT),
    ("Proportion", PROPORTION),
    ("Contrast", CONTRAST),
    ("Stroke Variation", STROKE),
    ("Arm Style", ARM),
    ("Letterform", LETTERFORM),
    ("Midline", MIDLINE),
    ("X-height", X_HEIGHT),
];
const HAND: [(&str, Names); 9] = [
    ("Tool Kind", TOOL),
    ("Weight", WEIGHT),
    ("Spacing", SPACING),
    ("Aspect Ratio", ASPECT_RATIO),
    ("Contrast", CONTRAST),
    ("Topology", TOPOLOGY),
    ("Form", FORM),
    ("Finials", FINIALS),
    ("X-ascent", X_ASCENT),
];
const DECORATIVE: [(&str, Names); 9] = [
    ("Class", CLASS),
    ("Weight", WEIGHT),
    ("Aspect", ASPECT),
    ("Contrast", CONTRAST),
    ("Serif Variant", SERIF),
    ("Treatment", FILL),
    ("Lining", LINING),
    ("Topology", DECO_TOPOLOGY),
    ("Range of Characters", RANGE),
];
const SYMBOLS: [(&str, Names); 9] = [
    ("Kind", SYMBOL),
    ("Weight", WEIGHT),
    ("Spacing", SPACING),
    ("Aspect Ratio and Contrast", &["Any", "No Fit"]),
    ("Aspect Ratio of Character 94", SYMBOL_RATIO),
    ("Aspect Ratio of Character 119", SYMBOL_RATIO),
    ("Aspect Ratio of Character 157", SYMBOL_RATIO),
    ("Aspect Ratio of Character 163", SYMBOL_RATIO),
    ("Aspect Ratio of Character 211", SYMBOL_RATIO),
];

/// The PANOSE field of the Details section.
#[derive(Debug, Default, PartialEq)]
pub struct Decoded {
    /// (digit index, value, "Weight: Medium")
    pub rows: Vec<(usize, u8, String)>,
    pub warnings: Vec<String>,
}

pub fn decode(p: &[u8; 10], fixed_pitch: Option<bool>) -> Decoded {
    let mut d = Decoded::default();
    let word = |label: &str, names: Names, v: u8| match names.get(v as usize) {
        Some(n) => format!("{label}: {n}"),
        None => format!("{label}: unknown value"),
    };
    d.rows.push((0, p[0], word("Family Kind", KIND, p[0])));
    let table = match p[0] {
        2 => Some(&TEXT),
        3 => Some(&HAND),
        4 => Some(&DECORATIVE),
        5 => Some(&SYMBOLS),
        _ => None,
    };
    let Some(table) = table else {
        // Any, No Fit, unknown: only Weight means the same in every kind.
        for (i, &v) in p.iter().enumerate().skip(1) {
            if i == 2 {
                d.rows.push((i, v, word("Weight", WEIGHT, v)));
            } else if v > 1 {
                d.rows.push((i, v, "not defined for this Family Kind".into()));
            }
        }
        let bad: Vec<String> = (1..10).filter(|&i| i != 2 && p[i] > 1).map(|i| format!("#{i}")).collect();
        if !bad.is_empty() {
            let name = KIND.get(p[0] as usize).copied().unwrap_or("unknown");
            d.warnings.push(format!("Incorrect PANOSE: Family Kind is {} ({name}), but {} > 1", p[0], bad.join(", ")));
        }
        return d;
    };
    for (i, (label, names)) in table.iter().enumerate() {
        d.rows.push((i + 1, p[i + 1], word(label, names, p[i + 1])));
    }
    // Digit 3 says monospaced: 9 in Proportion and Aspect, 3 in Spacing.
    let (label, names) = table[2];
    let mono = if matches!(p[0], 2 | 4) { 9 } else { 3 };
    if let Some(fixed) = fixed_pitch {
        if p[3] == mono && !fixed {
            d.warnings.push(format!("PANOSE {label} is {mono} (Monospaced), but post.isFixedPitch is 0"));
        } else if p[3] > 1 && p[3] != mono && fixed {
            let name = names.get(p[3] as usize).copied().unwrap_or("unknown");
            d.warnings.push(format!("post.isFixedPitch is set, but PANOSE {label} is {} ({name}), not {mono} (Monospaced)", p[3]));
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_text() {
        let d = decode(&[2, 11, 6, 4, 2, 2, 2, 2, 2, 4], Some(false));
        let t: Vec<&str> = d.rows.iter().map(|r| r.2.as_str()).collect();
        assert_eq!(
            t,
            [
                "Family Kind: Latin Text",
                "Serif Style: Normal Sans",
                "Weight: Medium",
                "Proportion: Even Width",
                "Contrast: None",
                "Stroke Variation: No Variation",
                "Arm Style: Straight Arms/Horizontal",
                "Letterform: Normal/Contact",
                "Midline: Standard/Trimmed",
                "X-height: Constant/Large",
            ]
        );
        assert!(d.warnings.is_empty());
    }

    #[test]
    fn fixed_pitch() {
        let mono = [2, 11, 6, 9, 2, 2, 2, 2, 2, 4];
        assert!(decode(&mono, Some(true)).warnings.is_empty());
        assert!(decode(&mono, None).warnings.is_empty());
        assert_eq!(decode(&mono, Some(false)).warnings.len(), 1);
        assert_eq!(decode(&[2, 11, 6, 4, 2, 2, 2, 2, 2, 4], Some(true)).warnings.len(), 1);
        // Any says nothing against it.
        assert!(decode(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0], Some(true)).warnings.is_empty());
        assert_eq!(decode(&[3, 2, 6, 3, 0, 0, 0, 0, 0, 0], Some(false)).warnings.len(), 1);
    }

    #[test]
    fn any_and_no_fit() {
        let d = decode(&[0; 10], Some(true));
        assert_eq!(d.rows, [(0, 0, "Family Kind: Any".to_string()), (2, 0, "Weight: Any".to_string())]);
        assert!(d.warnings.is_empty());
        let d = decode(&[0, 0, 5, 0, 0, 0, 0, 0, 0, 0], None);
        assert_eq!(d.rows[1].2, "Weight: Book");
        assert!(d.warnings.is_empty());
        let d = decode(&[1, 1, 5, 9, 0, 2, 0, 0, 0, 0], None);
        assert_eq!(d.rows.iter().map(|r| r.0).collect::<Vec<_>>(), [0, 2, 3, 5]);
        assert_eq!(d.warnings, ["Incorrect PANOSE: Family Kind is 1 (No Fit), but #3, #5 > 1"]);
        assert_eq!(decode(&[9, 0, 0, 0, 0, 0, 0, 0, 0, 0], None).rows[0].2, "Family Kind: unknown value");
        assert_eq!(decode(&[2, 99, 0, 0, 0, 0, 0, 0, 0, 0], None).rows[1].2, "Serif Style: unknown value");
    }
}
