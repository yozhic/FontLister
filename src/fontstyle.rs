//! Font families and their styles as the Settings window shows them, in the
//! words of the font dialogs of Windows (Font, Font Style), and the numbers
//! of the INI file (font-weight of CSS, as usWeightClass: 100–900).
//!
//! Windows keeps some weights of a typeface as families of their own
//! ("Segoe UI Light", "Segoe UI Semibold", "Segoe UI Black"): a family is a
//! font name without the words of the styles, and its styles are those of
//! all the names of the family ("Sitka Text Light", "Sitka Text Regular":
//! Sitka Text, Light and Regular; "Sitka Display Bold": Sitka Display, Bold).
//! Italic styles are left out. Platform independent, covered by tests; the
//! fonts of Windows are read by `fontlist`.

use crate::config::nearest_weight;

/// A style (upright): from the lightest to the heaviest.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Style {
    Thin,
    ExtraLight,
    Light,
    Semilight,
    Regular,
    Medium,
    Semibold,
    Bold,
    ExtraBold,
    Black,
}

impl Style {
    pub const ALL: [Style; 10] = [
        Style::Thin,
        Style::ExtraLight,
        Style::Light,
        Style::Semilight,
        Style::Regular,
        Style::Medium,
        Style::Semibold,
        Style::Bold,
        Style::ExtraBold,
        Style::Black,
    ];

    /// Translation key of its name.
    pub fn key(self) -> &'static str {
        match self {
            Style::Thin => "Weight100",
            Style::ExtraLight => "Weight200",
            Style::Light => "Weight300",
            Style::Semilight => "WeightSemilight",
            Style::Regular => "Weight400",
            Style::Medium => "Weight500",
            Style::Semibold => "Weight600",
            Style::Bold => "Weight700",
            Style::ExtraBold => "Weight800",
            Style::Black => "Weight900",
        }
    }

    /// The number of the INI file. Where a family has Semilight, its Light
    /// is 200 and Semilight 300 (Segoe UI); else Light is 300. No font has
    /// Semilight and Extra Light both.
    pub fn number(self, semilight: bool) -> i32 {
        match self {
            Style::Thin => 100,
            Style::ExtraLight => 200,
            Style::Light if semilight => 200,
            Style::Light | Style::Semilight => 300,
            Style::Regular => 400,
            Style::Medium => 500,
            Style::Semibold => 600,
            Style::Bold => 700,
            Style::ExtraBold => 800,
            Style::Black => 900,
        }
    }

    /// The style of a weight of the font (LOGFONT lfWeight, usWeightClass):
    /// the nearest one (350: Semilight, as Segoe UI Semilight).
    pub fn of_weight(w: i32) -> Style {
        match w {
            ..150 => Style::Thin,
            150..250 => Style::ExtraLight,
            250..325 => Style::Light,
            325..375 => Style::Semilight,
            375..450 => Style::Regular,
            450..550 => Style::Medium,
            550..650 => Style::Semibold,
            650..750 => Style::Bold,
            750..850 => Style::ExtraBold,
            _ => Style::Black,
        }
    }
}

/// Words of the styles in font names, lower case; two words or one
/// (hyphens and the case do not count): "Extra Light", "ExtraLight",
/// "Ultra-Light" …
const WORDS: [(&str, Style); 15] = [
    ("thin", Style::Thin),
    ("hairline", Style::Thin),
    ("extralight", Style::ExtraLight),
    ("ultralight", Style::ExtraLight),
    ("light", Style::Light),
    ("semilight", Style::Semilight),
    ("regular", Style::Regular),
    ("medium", Style::Medium),
    ("semibold", Style::Semibold),
    ("demibold", Style::Semibold),
    ("bold", Style::Bold),
    ("extrabold", Style::ExtraBold),
    ("ultrabold", Style::ExtraBold),
    ("black", Style::Black),
    ("heavy", Style::Black),
];

fn word_style(w: &str) -> Option<Style> {
    let w: String = w.chars().filter(|c| *c != '-' && *c != '_').collect::<String>().to_lowercase();
    WORDS.iter().find(|(k, _)| *k == w).map(|(_, s)| *s)
}

/// A font name as family and style: the words of the styles taken out
/// ("Segoe UI Light": Segoe UI, Light; "Arial Black": Arial, Black; "Sitka
/// Text": Sitka Text, none). A name of style words only stays as it is.
pub fn split(name: &str) -> (String, Option<Style>) {
    let words: Vec<&str> = name.split_whitespace().collect();
    let mut keep: Vec<&str> = Vec::new();
    let mut style = None;
    let mut i = 0;
    while i < words.len() {
        // Two words: "Extra Light", "Semi Bold", "Demi Bold" …
        if let Some(next) = words.get(i + 1) {
            let first = words[i].to_lowercase();
            if ["extra", "ultra", "semi", "demi"].contains(&first.as_str()) {
                if let Some(s) = word_style(&format!("{first}{next}")) {
                    style = Some(s);
                    i += 2;
                    continue;
                }
            }
        }
        match word_style(words[i]) {
            Some(s) => style = Some(s),
            None => keep.push(words[i]),
        }
        i += 1;
    }
    if keep.is_empty() {
        return (name.trim().to_string(), None);
    }
    (keep.join(" "), style)
}

/// The family of a font name.
pub fn family_of(name: &str) -> String {
    split(name).0
}

/// A style of the fonts of Windows: its font name and weight (the LOGFONT
/// that gives it).
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// lfFaceName: "Segoe UI Light".
    pub name: String,
    /// The style name of the enumeration (ENUMLOGFONTEX elfStyle): "Regular", "Bold Italic".
    pub style: String,
    pub weight: i32,
    pub italic: bool,
}

/// A style of a family, for the Font Style list.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleOf {
    pub style: Style,
    /// The font that gives it: its name and weight.
    pub face: String,
    pub weight: i32,
}

/// The families of the font names, sorted, once each (case does not count).
pub fn families<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = names.into_iter().filter(|n| !n.is_empty() && !n.starts_with('@')).map(family_of).collect();
    out.sort_by_key(|a| a.to_lowercase());
    out.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    out
}

/// The upright styles of `family` among the fonts `faces`, from the
/// lightest. The style of a font: the style word of its name ("Segoe UI
/// Light"), else that of its enumeration ("Bold"), else its weight. A style
/// given by a font of its own name ("Segoe UI Semibold") goes before the
/// same one of the family itself.
pub fn styles(family: &str, faces: &[Face]) -> Vec<StyleOf> {
    let mut out: Vec<(StyleOf, bool)> = Vec::new();
    for f in faces.iter().filter(|f| !f.italic) {
        let (fam, by_name) = split(&f.name);
        if !fam.eq_ignore_ascii_case(family) {
            continue;
        }
        let by_enum = split(&f.style).1.or_else(|| (f.style.trim().eq_ignore_ascii_case("normal")).then_some(Style::Regular));
        let style = match (by_name, by_enum) {
            (Some(a), None | Some(Style::Regular)) => a,
            (Some(a), Some(b)) if a == b => a,
            (None, Some(b)) => b,
            _ => Style::of_weight(f.weight),
        };
        let own = by_name.is_some();
        match out.iter_mut().find(|(s, _)| s.style == style) {
            Some(e) if own && !e.1 => *e = (StyleOf { style, face: f.name.clone(), weight: f.weight }, own),
            Some(_) => {}
            None => out.push((StyleOf { style, face: f.name.clone(), weight: f.weight }, own)),
        }
    }
    let mut out: Vec<StyleOf> = out.into_iter().map(|e| e.0).collect();
    out.sort_by_key(|s| s.style);
    out
}

/// The INI number of each style of a family.
pub fn numbers(styles: &[StyleOf]) -> Vec<i32> {
    let semilight = styles.iter().any(|s| s.style == Style::Semilight);
    styles.iter().map(|s| s.style.number(semilight)).collect()
}

/// The style nearest to an INI number (the rules of CSS).
pub fn nearest(styles: &[StyleOf], number: i32) -> Option<usize> {
    let n = numbers(styles);
    let w = nearest_weight(number, &n)?;
    n.iter().position(|&x| x == w)
}

/// A font of the INI file (font-family, font-weight) as Font and Font
/// Style: the family among `families`, its styles, the one chosen. A style
/// word in the name wins over the number ("Segoe UI Light", 600: Light);
/// a style the family has not: the nearest one. None: no such family
/// (a wrong name).
pub fn resolve(face: &str, weight: i32, families: &[String], styles_of: impl Fn(&str) -> Vec<StyleOf>) -> Option<(String, Vec<StyleOf>, usize)> {
    let (fam, word) = split(face);
    let family = families.iter().find(|f| f.eq_ignore_ascii_case(&fam))?.clone();
    let list = styles_of(&family);
    let semilight = list.iter().any(|s| s.style == Style::Semilight);
    let i = match word.and_then(|w| list.iter().position(|s| s.style == w)) {
        Some(i) => i,
        None => nearest(&list, word.map_or(weight, |w| w.number(semilight)))?,
    };
    Some((family, list, i))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(name: &str, style: &str, weight: i32, italic: bool) -> Face {
        Face { name: name.into(), style: style.into(), weight, italic }
    }

    /// Segoe UI of Windows 10 as GDI gives it.
    fn segoe() -> Vec<Face> {
        vec![
            face("Segoe UI", "Regular", 400, false),
            face("Segoe UI", "Italic", 400, true),
            face("Segoe UI", "Bold", 700, false),
            face("Segoe UI", "Bold Italic", 700, true),
            face("Segoe UI Light", "Regular", 300, false),
            face("Segoe UI Light", "Italic", 300, true),
            face("Segoe UI Semilight", "Regular", 350, false),
            face("Segoe UI Semibold", "Regular", 600, false),
            face("Segoe UI Black", "Regular", 900, false),
            face("Segoe UI Emoji", "Regular", 400, false),
        ]
    }

    #[test]
    fn names_as_family_and_style() {
        assert_eq!(split("Segoe UI Light"), ("Segoe UI".into(), Some(Style::Light)));
        assert_eq!(split("Segoe UI"), ("Segoe UI".into(), None));
        assert_eq!(split("Arial Black"), ("Arial".into(), Some(Style::Black)));
        assert_eq!(split("Source Sans Extra Light"), ("Source Sans".into(), Some(Style::ExtraLight)));
        assert_eq!(split("Noto Sans Ultra-Bold"), ("Noto Sans".into(), Some(Style::ExtraBold)));
        assert_eq!(split("Bahnschrift SemiBold SemiConden"), ("Bahnschrift SemiConden".into(), Some(Style::Semibold)));
        assert_eq!(split("Sitka Text Semi Bold"), ("Sitka Text".into(), Some(Style::Semibold)));
        assert_eq!(split("Extra Sans"), ("Extra Sans".into(), None));
        assert_eq!(split("Bold"), ("Bold".into(), None));
        assert_eq!(split("Segoe UI Emoji"), ("Segoe UI Emoji".into(), None));
        let names = ["Segoe UI", "Segoe UI Light", "Segoe UI Black", "Sitka Text Light", "Sitka Display Bold", "@MS Gothic", "arial", "Arial Black"];
        assert_eq!(families(names), ["arial", "Segoe UI", "Sitka Display", "Sitka Text"]);
    }

    #[test]
    fn styles_of_a_family() {
        let st = styles("Segoe UI", &segoe());
        let got: Vec<(Style, &str, i32)> = st.iter().map(|s| (s.style, s.face.as_str(), s.weight)).collect();
        assert_eq!(
            got,
            [
                (Style::Light, "Segoe UI Light", 300),
                (Style::Semilight, "Segoe UI Semilight", 350),
                (Style::Regular, "Segoe UI", 400),
                (Style::Semibold, "Segoe UI Semibold", 600),
                (Style::Bold, "Segoe UI", 700),
                (Style::Black, "Segoe UI Black", 900),
            ]
        );
        // Semilight in the family: Light is 200, Semilight 300.
        assert_eq!(numbers(&st), [200, 300, 400, 600, 700, 900]);
        // A weight of the family itself that GDI gives with its own style name.
        let st = styles("Sitka", &[face("Sitka", "Regular", 400, false), face("Sitka", "Semibold", 600, false), face("Sitka", "Condensed", 800, false)]);
        assert_eq!(st.iter().map(|s| s.style).collect::<Vec<_>>(), [Style::Regular, Style::Semibold, Style::ExtraBold]);
    }

    #[test]
    fn ini_fonts() {
        let faces = segoe();
        let fams = families(faces.iter().map(|f| f.name.as_str()));
        let of = |f: &str| styles(f, &faces);
        let pick = |face: &str, w: i32| resolve(face, w, &fams, of).map(|(f, l, i)| (f, l[i].style));
        assert_eq!(pick("Segoe UI", 600), Some(("Segoe UI".into(), Style::Semibold)));
        assert_eq!(pick("segoe ui", 400), Some(("Segoe UI".into(), Style::Regular)));
        // The word of the name wins; the number is not looked at.
        assert_eq!(pick("Segoe UI Light", 900), Some(("Segoe UI".into(), Style::Light)));
        // Numbers of no style: the nearest (CSS).
        assert_eq!(pick("Segoe UI", 100), Some(("Segoe UI".into(), Style::Light)));
        assert_eq!(pick("Segoe UI", 300), Some(("Segoe UI".into(), Style::Semilight)));
        assert_eq!(pick("Segoe UI", 500), Some(("Segoe UI".into(), Style::Regular)));
        assert_eq!(pick("Segoe UI", 800), Some(("Segoe UI".into(), Style::Black)));
        // A style word the family has not: the nearest to its number.
        assert_eq!(pick("Segoe UI Medium", 100), Some(("Segoe UI".into(), Style::Regular)));
        assert_eq!(pick("Segoe UI Emoji", 400), Some(("Segoe UI Emoji".into(), Style::Regular)));
        assert_eq!(pick("Segoe IU", 400), None);
        assert_eq!(Style::ALL.map(|s| Style::of_weight(s.number(false))), [
            Style::Thin,
            Style::ExtraLight,
            Style::Light,
            Style::Light,
            Style::Regular,
            Style::Medium,
            Style::Semibold,
            Style::Bold,
            Style::ExtraBold,
            Style::Black
        ]);
    }
}
