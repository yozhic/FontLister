//! Font families and their styles as the Settings window shows them, in the
//! words of the font dialogs of Windows (Font, Font Style), and the numbers
//! of the INI file (font-weight of CSS: 1–950).
//!
//! The family and the style of a font come from its `name` table: the
//! typographic names (16, 17), else the names of Windows (1, 2); in a
//! variable font, the name of its named instance (fvar). Of the words of the
//! style only the weight stays in Font Style; the words of the width
//! (Condensed …) and the others (Text, Display …) go to Font: "Bahnschrift"
//! "SemiBold SemiCondensed" is Bahnschrift SemiCondensed, Semibold. A word
//! of the family stays in the family ("Arial Black", "Regular": Arial Black,
//! Regular). A font without the table (Type 1) and a name of the INI file:
//! the words of the styles at the end of the name ("Segoe UI Light": Segoe
//! UI, Light; "Black Ops One" is a family). Italic styles are left out.
//! Platform independent, covered by tests; the fonts of Windows are read by
//! `fontlist`.

use crate::config::nearest_weight;

/// A style (upright): from the lightest to the heaviest.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Style {
    Hairline,
    Thin,
    ExtraLight,
    Light,
    Semilight,
    Regular,
    Book,
    Medium,
    Semibold,
    Bold,
    ExtraBold,
    Black,
    ExtraBlack,
}

impl Style {
    pub const ALL: [Style; 13] = [
        Style::Hairline,
        Style::Thin,
        Style::ExtraLight,
        Style::Light,
        Style::Semilight,
        Style::Regular,
        Style::Book,
        Style::Medium,
        Style::Semibold,
        Style::Bold,
        Style::ExtraBold,
        Style::Black,
        Style::ExtraBlack,
    ];

    /// Translation key of its name.
    pub fn key(self) -> &'static str {
        match self {
            Style::Hairline => "WeightHairline",
            Style::Thin => "Weight100",
            Style::ExtraLight => "Weight200",
            Style::Light => "Weight300",
            Style::Semilight => "WeightSemilight",
            Style::Regular => "Weight400",
            Style::Book => "WeightBook",
            Style::Medium => "Weight500",
            Style::Semibold => "Weight600",
            Style::Bold => "Weight700",
            Style::ExtraBold => "Weight800",
            Style::Black => "Weight900",
            Style::ExtraBlack => "WeightExtraBlack",
        }
    }

    /// The number of the INI file (CSS, usWeightClass; Semilight 350 as
    /// DWRITE_FONT_WEIGHT_SEMI_LIGHT, Book 450 as News of FontLab 8,
    /// Hairline 1 and Extra Black 950 as FontLab 8).
    pub fn number(self) -> i32 {
        match self {
            Style::Hairline => 1,
            Style::Thin => 100,
            Style::ExtraLight => 200,
            Style::Light => 300,
            Style::Semilight => 350,
            Style::Regular => 400,
            Style::Book => 450,
            Style::Medium => 500,
            Style::Semibold => 600,
            Style::Bold => 700,
            Style::ExtraBold => 800,
            Style::Black => 900,
            Style::ExtraBlack => 950,
        }
    }

    /// The style of a weight of the font (LOGFONT lfWeight, usWeightClass)
    /// without a style word: the nearest one.
    pub fn of_weight(w: i32) -> Style {
        match w {
            ..50 => Style::Hairline,
            50..150 => Style::Thin,
            150..250 => Style::ExtraLight,
            250..325 => Style::Light,
            325..375 => Style::Semilight,
            375..425 => Style::Regular,
            425..475 => Style::Book,
            475..550 => Style::Medium,
            550..650 => Style::Semibold,
            650..750 => Style::Bold,
            750..850 => Style::ExtraBold,
            850..925 => Style::Black,
            _ => Style::ExtraBlack,
        }
    }
}

/// What a word of a font name says.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Word {
    Weight(Style),
    Width,
    Italic,
}

/// Words of the styles, lower case, written together: "Extra Light",
/// "ExtraLight", "Extra-Light" are "extralight".
const WORDS: [(&str, Word); 34] = [
    ("hairline", Word::Weight(Style::Hairline)),
    ("thin", Word::Weight(Style::Thin)),
    ("extralight", Word::Weight(Style::ExtraLight)),
    ("ultralight", Word::Weight(Style::ExtraLight)),
    ("light", Word::Weight(Style::Light)),
    ("semilight", Word::Weight(Style::Semilight)),
    ("demilight", Word::Weight(Style::Semilight)),
    ("regular", Word::Weight(Style::Regular)),
    ("book", Word::Weight(Style::Book)),
    ("medium", Word::Weight(Style::Medium)),
    ("semibold", Word::Weight(Style::Semibold)),
    ("demibold", Word::Weight(Style::Semibold)),
    ("demi", Word::Weight(Style::Semibold)),
    ("bold", Word::Weight(Style::Bold)),
    ("extrabold", Word::Weight(Style::ExtraBold)),
    ("ultrabold", Word::Weight(Style::ExtraBold)),
    ("black", Word::Weight(Style::Black)),
    ("heavy", Word::Weight(Style::Black)),
    ("extrablack", Word::Weight(Style::ExtraBlack)),
    ("ultrablack", Word::Weight(Style::ExtraBlack)),
    ("ultracondensed", Word::Width),
    ("extracondensed", Word::Width),
    ("condensed", Word::Width),
    ("semicondensed", Word::Width),
    ("semiexpanded", Word::Width),
    ("expanded", Word::Width),
    ("extraexpanded", Word::Width),
    ("ultraexpanded", Word::Width),
    ("narrow", Word::Width),
    ("wide", Word::Width),
    ("italic", Word::Italic),
    ("oblique", Word::Italic),
    // The upright style in the names 2 and 17.
    ("normal", Word::Weight(Style::Regular)),
    ("roman", Word::Weight(Style::Regular)),
];

/// First words of the words in two ("Extra Light", "Semi Condensed").
const FIRST: [&str; 4] = ["extra", "ultra", "semi", "demi"];

fn word_of(w: &str) -> Option<Word> {
    let w: String = w.chars().filter(|c| *c != '-' && *c != '_').collect::<String>().to_lowercase();
    WORDS.iter().find(|(k, _)| *k == w).map(|(_, s)| *s)
}

/// The words of a name with what each says, the words in two together.
fn words(name: &str) -> Vec<(String, Option<Word>)> {
    let t: Vec<&str> = name.split_whitespace().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if let Some(next) = t.get(i + 1) {
            if FIRST.contains(&t[i].to_lowercase().as_str()) {
                if let Some(w) = word_of(&format!("{}{next}", t[i])) {
                    out.push((format!("{} {next}", t[i]), Some(w)));
                    i += 2;
                    continue;
                }
            }
        }
        out.push((t[i].to_string(), word_of(t[i])));
        i += 1;
    }
    out
}

/// A font name as family and style (the general rule): the words of the
/// styles at the end of the name are taken out ("Segoe UI Light": Segoe UI,
/// Light; "Arial Black": Arial, Black); a width word among them stays in
/// the family ("Bahnschrift SemiBold SemiCondensed": Bahnschrift
/// SemiCondensed, Semibold). A style word before the others is of the
/// family ("Black Ops One"); a name of style words only stays as it is.
pub fn split(name: &str) -> (String, Option<Style>) {
    let w = words(name);
    let tail = w.iter().rev().take_while(|(_, k)| k.is_some()).count();
    if tail == w.len() {
        return (name.trim().to_string(), None);
    }
    let (head, end) = w.split_at(w.len() - tail);
    let mut family: Vec<&str> = head.iter().map(|(t, _)| t.as_str()).collect();
    let mut style = None;
    for (t, k) in end {
        match k {
            Some(Word::Weight(s)) => style = style.or(Some(*s)),
            Some(Word::Width) => family.push(t),
            _ => {}
        }
    }
    (family.join(" "), style)
}

/// A font of Windows as the enumeration gives it (ENUMLOGFONTEXW).
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// lfFaceName (31 characters at most): "Segoe UI Light".
    pub name: String,
    /// elfFullName: "Bahnschrift SemiBold SemiCondensed".
    pub full: String,
    /// elfStyle: "Regular", "Bold Italic".
    pub style: String,
    pub weight: i32,
    pub italic: bool,
}

/// The names of a font from its tables (GetFontData).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tables {
    /// Typographic family (16), else the family (1).
    pub family: String,
    /// Typographic subfamily (17), else the subfamily (2).
    pub sub: String,
    /// The named instances of a variable font: name, wght.
    pub instances: Vec<(String, f32)>,
}

/// The names of a font from its `name` and `fvar` tables. None: no family.
pub fn tables(name: &[u8], fvar: Option<&[u8]>) -> Option<Tables> {
    use crate::font::sfnt::{best_name, instances, names};
    // A font of the two tables only, for read-fonts.
    let mut list: Vec<(&[u8; 4], &[u8])> = vec![(b"name", name)];
    if let Some(f) = fvar {
        list.insert(0, (b"fvar", f));
    }
    let dir = 12 + 16 * list.len();
    let mut data: Vec<u8> = Vec::new();
    data.extend(0x0001_0000u32.to_be_bytes());
    data.extend((list.len() as u16).to_be_bytes());
    data.extend([0u8; 6]);
    let mut body: Vec<u8> = Vec::new();
    for (tag, t) in &list {
        data.extend(*tag);
        data.extend(0u32.to_be_bytes());
        data.extend(((dir + body.len()) as u32).to_be_bytes());
        data.extend((t.len() as u32).to_be_bytes());
        body.extend(*t);
        while body.len() % 4 != 0 {
            body.push(0);
        }
    }
    data.extend(body);
    let font = read_fonts::FontRef::new(&data).ok()?;
    let all = names(&font).0;
    let n = |id: u16| best_name(&all, id).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let family = n(16).or_else(|| n(1))?;
    let sub = n(17).or_else(|| n(2)).unwrap_or_default();
    let instances = instances(&font)
        .into_iter()
        .map(|i| (i.name, i.coords.iter().find(|(t, _)| t == "wght").map_or(400.0, |c| c.1)))
        .collect();
    Some(Tables { family, sub, instances })
}

/// Letters only, lower case: to compare names.
fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

impl Tables {
    /// The style name of the font `f` of the tables: that of its named
    /// instance in a variable font (by the full name, else by the name of
    /// Windows, 31 characters at most, and the weight), else the subfamily.
    fn sub_of(&self, f: &Face) -> String {
        if self.instances.is_empty() {
            return self.sub.clone();
        }
        let full = norm(&f.full);
        if let Some((n, _)) = self.instances.iter().find(|(n, _)| norm(&format!("{} {n}", self.family)) == full) {
            return n.clone();
        }
        // The name of Windows: the family and the words of the instance
        // other than Regular, Bold, Italic (those are in the LOGFONT).
        let gdi = norm(&f.name);
        let cut = f.name.encode_utf16().count() >= 31;
        let legacy = |n: &str| {
            let w: Vec<&str> = n.split_whitespace().filter(|w| !["regular", "bold", "italic"].contains(&w.to_lowercase().as_str())).collect();
            norm(&format!("{} {}", self.family, w.join(" ")))
        };
        let best = self
            .instances
            .iter()
            .filter(|(n, _)| {
                let l = legacy(n);
                l == gdi || (cut && l.starts_with(&gdi))
            })
            .min_by(|a, b| (a.1 - f.weight as f32).abs().total_cmp(&(b.1 - f.weight as f32).abs()));
        match best {
            Some((n, _)) => n.clone(),
            None => {
                let full = f.full.trim();
                match full.get(..self.family.len()) {
                    Some(head) if head.eq_ignore_ascii_case(&self.family) && full.len() > head.len() => full[head.len()..].trim().to_string(),
                    _ => f.style.clone(),
                }
            }
        }
    }
}

/// A style of a family, for the Font Style list.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleOf {
    pub style: Style,
    /// The font that gives it: its name of Windows and weight.
    pub face: String,
    pub weight: i32,
}

/// A font of Windows with its family.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub family: String,
    pub style: StyleOf,
}

/// The family and the style of a font of Windows; None: italic, vertical
/// (@), no name. With its tables: the typographic names, else those of
/// Windows (the words of the family stay in it); without: the general rule
/// on the name of Windows and the style of the enumeration.
pub fn place(f: &Face, t: Option<&Tables>) -> Option<Placed> {
    if f.italic || f.name.trim().is_empty() || f.name.starts_with('@') {
        return None;
    }
    let (family, style) = match t {
        Some(t) => {
            let mut family = vec![t.family.clone()];
            let mut style = None;
            for (text, k) in words(&t.sub_of(f)) {
                match k {
                    Some(Word::Weight(s)) => style = style.or(Some(s)),
                    Some(Word::Italic) => return None,
                    Some(Word::Width) | None => family.push(text),
                }
            }
            (family.join(" "), style)
        }
        None => {
            let (family, by_name) = split(&f.name);
            let mut by_enum = None;
            for (_, k) in words(&f.style) {
                match k {
                    Some(Word::Weight(s)) => by_enum = by_enum.or(Some(s)),
                    Some(Word::Italic) => return None,
                    _ => {}
                }
            }
            // "Segoe UI Light", "Regular": Light.
            let style = match (by_name, by_enum) {
                (Some(a), None | Some(Style::Regular)) => Some(a),
                (_, Some(b)) => Some(b),
                (None, None) => None,
            };
            (family, style)
        }
    };
    let style = style.unwrap_or_else(|| Style::of_weight(f.weight));
    Some(Placed { family, style: StyleOf { style, face: f.name.clone(), weight: f.weight } })
}

/// The families, sorted, once each (case does not count).
pub fn families(placed: &[Placed]) -> Vec<String> {
    let mut out: Vec<String> = placed.iter().map(|p| p.family.clone()).collect();
    out.sort_by_key(|a| a.to_lowercase());
    out.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    out
}

/// The styles of `family`, from the lightest; a style given by two fonts:
/// the first.
pub fn styles(family: &str, placed: &[Placed]) -> Vec<StyleOf> {
    let mut out: Vec<StyleOf> = Vec::new();
    for p in placed.iter().filter(|p| p.family.eq_ignore_ascii_case(family)) {
        if !out.iter().any(|s| s.style == p.style.style) {
            out.push(p.style.clone());
        }
    }
    out.sort_by_key(|s| s.style);
    out
}

/// The INI number of each style of a family.
pub fn numbers(styles: &[StyleOf]) -> Vec<i32> {
    styles.iter().map(|s| s.style.number()).collect()
}

/// The style nearest to an INI number (the rules of CSS).
pub fn nearest(styles: &[StyleOf], number: i32) -> Option<usize> {
    let n = numbers(styles);
    let w = nearest_weight(number, &n)?;
    n.iter().position(|&x| x == w)
}

/// A font of the INI file (font-family, font-weight) as Font and Font
/// Style: the family, its styles, the one chosen. The name is a family
/// (the number chooses the style); else a family and a style word at its
/// end (the word wins: "Segoe UI Light", 600 is Light; a style the family
/// has not: the nearest one); else a name of Windows ("Bahnschrift SemiBold
/// SemiConden"). None: no such font (a wrong name).
pub fn resolve(face: &str, weight: i32, placed: &[Placed]) -> Option<(String, Vec<StyleOf>, usize)> {
    let face = face.trim();
    let family_of = |name: &str| placed.iter().find(|p| p.family.eq_ignore_ascii_case(name)).map(|p| p.family.clone());
    if let Some(family) = family_of(face) {
        let list = styles(&family, placed);
        let i = nearest(&list, weight)?;
        return Some((family, list, i));
    }
    let (fam, word) = split(face);
    if let (Some(word), Some(family)) = (word, family_of(&fam)) {
        let list = styles(&family, placed);
        let i = match list.iter().position(|s| s.style == word) {
            Some(i) => i,
            None => nearest(&list, word.number())?,
        };
        return Some((family, list, i));
    }
    let own: Vec<&Placed> = placed.iter().filter(|p| p.style.face.eq_ignore_ascii_case(face)).collect();
    let family = own.first()?.family.clone();
    let list = styles(&family, placed);
    let mine: Vec<StyleOf> = own.iter().filter(|p| p.family == family).map(|p| p.style.clone()).collect();
    let k = nearest(&mine, weight)?;
    let i = list.iter().position(|s| s.style == mine[k].style)?;
    Some((family, list, i))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(name: &str, style: &str, weight: i32, italic: bool) -> Face {
        Face { name: name.into(), full: String::new(), style: style.into(), weight, italic }
    }

    fn t(family: &str, sub: &str) -> Tables {
        Tables { family: family.into(), sub: sub.into(), instances: Vec::new() }
    }

    /// Segoe UI of Windows 10 as GDI gives it, with the names of its tables.
    fn segoe() -> Vec<Placed> {
        [
            (face("Segoe UI", "Regular", 400, false), t("Segoe UI", "Regular")),
            (face("Segoe UI", "Italic", 400, true), t("Segoe UI", "Italic")),
            (face("Segoe UI", "Bold", 700, false), t("Segoe UI", "Bold")),
            (face("Segoe UI Light", "Regular", 300, false), t("Segoe UI", "Light")),
            (face("Segoe UI Semilight", "Regular", 350, false), t("Segoe UI", "Semilight")),
            (face("Segoe UI Semibold", "Regular", 600, false), t("Segoe UI", "Semibold")),
            (face("Segoe UI Black", "Regular", 900, false), t("Segoe UI", "Black")),
            (face("Segoe UI Emoji", "Regular", 400, false), t("Segoe UI Emoji", "Regular")),
            (face("Arial Black", "Regular", 900, false), t("Arial Black", "Regular")),
            (face("Arial", "Regular", 400, false), t("Arial", "Regular")),
        ]
        .iter()
        .filter_map(|(f, t)| place(f, Some(t)))
        .collect()
    }

    #[test]
    fn names_as_family_and_style() {
        assert_eq!(split("Segoe UI Light"), ("Segoe UI".into(), Some(Style::Light)));
        assert_eq!(split("Segoe UI"), ("Segoe UI".into(), None));
        assert_eq!(split("Arial Black"), ("Arial".into(), Some(Style::Black)));
        assert_eq!(split("Source Sans Extra Light"), ("Source Sans".into(), Some(Style::ExtraLight)));
        assert_eq!(split("Noto Sans Ultra-Bold"), ("Noto Sans".into(), Some(Style::ExtraBold)));
        assert_eq!(split("Bahnschrift SemiBold SemiCondensed"), ("Bahnschrift SemiCondensed".into(), Some(Style::Semibold)));
        assert_eq!(split("Sitka Text Semi Bold"), ("Sitka Text".into(), Some(Style::Semibold)));
        assert_eq!(split("Franklin Gothic Demi"), ("Franklin Gothic".into(), Some(Style::Semibold)));
        assert_eq!(split("URW Gothic Book"), ("URW Gothic".into(), Some(Style::Book)));
        assert_eq!(split("Lato Hairline"), ("Lato".into(), Some(Style::Hairline)));
        assert_eq!(split("Inter Extra Black"), ("Inter".into(), Some(Style::ExtraBlack)));
        // Style words before the others belong to the family.
        assert_eq!(split("Black Ops One"), ("Black Ops One".into(), None));
        assert_eq!(split("Black Han Sans"), ("Black Han Sans".into(), None));
        assert_eq!(split("Extra Sans"), ("Extra Sans".into(), None));
        assert_eq!(split("Bold"), ("Bold".into(), None));
        assert_eq!(split("Segoe UI Emoji"), ("Segoe UI Emoji".into(), None));
    }

    #[test]
    fn fonts_by_their_tables() {
        let p = |f: Face, t: Tables| place(&f, Some(&t)).map(|p| (p.family, p.style.style));
        // The typographic names.
        assert_eq!(p(face("Segoe UI Light", "Regular", 300, false), t("Segoe UI", "Light")), Some(("Segoe UI".into(), Style::Light)));
        // A word of the family (1) stays there.
        assert_eq!(p(face("Arial Black", "Regular", 900, false), t("Arial Black", "Regular")), Some(("Arial Black".into(), Style::Regular)));
        assert_eq!(p(face("Franklin Gothic Demi", "Regular", 700, false), t("Franklin Gothic Demi", "Regular")), Some(("Franklin Gothic Demi".into(), Style::Regular)));
        // Book and Demi of the subfamily (DejaVu Sans, URW Gothic).
        assert_eq!(p(face("DejaVu Sans", "Book", 400, false), t("DejaVu Sans", "Book")), Some(("DejaVu Sans".into(), Style::Book)));
        assert_eq!(p(face("URW Gothic", "Demi", 600, false), t("URW Gothic", "Demi")), Some(("URW Gothic".into(), Style::Semibold)));
        // Width and the other words go to the family.
        assert_eq!(
            p(face("Bahnschrift SemiBold SemiConden", "Regular", 600, false), t("Bahnschrift", "SemiBold SemiCondensed")),
            Some(("Bahnschrift SemiCondensed".into(), Style::Semibold))
        );
        assert_eq!(p(face("Sitka Display", "Bold", 700, false), t("Sitka", "Display Bold")), Some(("Sitka Display".into(), Style::Bold)));
        assert_eq!(p(face("Segoe UI", "Italic", 400, false), t("Segoe UI", "Italic")), None);
        // No weight word: by the weight.
        assert_eq!(p(face("Foo", "", 800, false), t("Foo", "")), Some(("Foo".into(), Style::ExtraBold)));
        // No tables: the general rule and the style of the enumeration.
        let q = |f: Face| place(&f, None).map(|p| (p.family, p.style.style));
        assert_eq!(q(face("URW Gothic Demi", "Regular", 600, false)), Some(("URW Gothic".into(), Style::Semibold)));
        assert_eq!(q(face("Sitka", "Semibold", 600, false)), Some(("Sitka".into(), Style::Semibold)));
        assert_eq!(q(face("Black Ops One", "Regular", 400, false)), Some(("Black Ops One".into(), Style::Regular)));
        assert_eq!(q(face("Sitka", "Condensed", 800, false)), Some(("Sitka".into(), Style::ExtraBold)));
    }

    #[test]
    fn instances_of_a_variable_font() {
        let w = |n: &str| match n.split_whitespace().next().unwrap() {
            "Light" => 300.0,
            "SemiLight" => 350.0,
            "SemiBold" => 600.0,
            "Bold" => 700.0,
            _ => 400.0,
        };
        let names = ["Light", "SemiLight", "Regular", "SemiBold", "Bold", "Light SemiCondensed", "SemiLight SemiCondensed", "SemiCondensed", "SemiBold SemiCondensed", "Bold SemiCondensed"];
        let b = Tables { family: "Bahnschrift".into(), sub: "Regular".into(), instances: names.iter().map(|n| (n.to_string(), w(n))).collect() };
        let p = |name: &str, full: &str, w: i32| place(&Face { name: name.into(), full: full.into(), style: "Regular".into(), weight: w, italic: false }, Some(&b)).map(|p| (p.family, p.style.style));
        // By the full name.
        assert_eq!(p("Bahnschrift SemiLight SemiConde", "Bahnschrift SemiLight SemiCondensed", 350), Some(("Bahnschrift SemiCondensed".into(), Style::Semilight)));
        // By the name of Windows (cut at 31) and the weight.
        assert_eq!(p("Bahnschrift SemiBold SemiConden", "", 600), Some(("Bahnschrift SemiCondensed".into(), Style::Semibold)));
        assert_eq!(p("Bahnschrift SemiCondensed", "", 700), Some(("Bahnschrift SemiCondensed".into(), Style::Bold)));
        assert_eq!(p("Bahnschrift SemiCondensed", "", 400), Some(("Bahnschrift SemiCondensed".into(), Style::Regular)));
        assert_eq!(p("Bahnschrift", "", 700), Some(("Bahnschrift".into(), Style::Bold)));
        assert_eq!(p("Bahnschrift Light", "", 300), Some(("Bahnschrift".into(), Style::Light)));
    }

    #[test]
    fn tables_of_a_font_file() {
        // The tables of a variable font of Ubuntu, if it is here.
        let Ok(data) = std::fs::read("/usr/share/fonts/truetype/ubuntu/UbuntuSansMono[wght].ttf") else { return };
        let font = read_fonts::FontRef::new(&data).unwrap();
        let tag = |t: &[u8; 4]| font.table_data(read_fonts::types::Tag::new(t)).map(|d| d.as_bytes().to_vec());
        let t = tables(&tag(b"name").unwrap(), tag(b"fvar").as_deref()).unwrap();
        assert_eq!(t.family, "Ubuntu Sans Mono");
        assert!(t.instances.iter().any(|(n, w)| n == "Thin" && *w == 100.0), "{:?}", t.instances);
        assert!(t.instances.iter().any(|(n, w)| n == "SemiBold" && *w == 600.0), "{:?}", t.instances);
        let f = Face { name: "Ubuntu Sans Mono SemiBold".into(), full: "Ubuntu Sans Mono SemiBold".into(), style: "Regular".into(), weight: 600, italic: false };
        assert_eq!(place(&f, Some(&t)).map(|p| (p.family, p.style.style)), Some(("Ubuntu Sans Mono".into(), Style::Semibold)));
        // A static font: DejaVu Sans, subfamily Book.
        let Ok(data) = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf") else { return };
        let font = read_fonts::FontRef::new(&data).unwrap();
        let name = font.table_data(read_fonts::types::Tag::new(b"name")).unwrap().as_bytes().to_vec();
        assert_eq!(tables(&name, None), Some(Tables { family: "DejaVu Sans".into(), sub: "Book".into(), instances: Vec::new() }));
    }

    #[test]
    fn styles_of_a_family() {
        let all = segoe();
        let st = styles("Segoe UI", &all);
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
        assert_eq!(numbers(&st), [300, 350, 400, 600, 700, 900]);
        assert_eq!(families(&all), ["Arial", "Arial Black", "Segoe UI", "Segoe UI Emoji"]);
    }

    #[test]
    fn ini_fonts() {
        let all = segoe();
        let pick = |face: &str, w: i32| resolve(face, w, &all).map(|(f, l, i)| (f, l[i].style));
        assert_eq!(pick("Segoe UI", 600), Some(("Segoe UI".into(), Style::Semibold)));
        assert_eq!(pick("segoe ui", 400), Some(("Segoe UI".into(), Style::Regular)));
        // The word of the name wins; the number is not looked at.
        assert_eq!(pick("Segoe UI Light", 900), Some(("Segoe UI".into(), Style::Light)));
        // Numbers of no style: the nearest (CSS).
        assert_eq!(pick("Segoe UI", 100), Some(("Segoe UI".into(), Style::Light)));
        assert_eq!(pick("Segoe UI", 300), Some(("Segoe UI".into(), Style::Light)));
        assert_eq!(pick("Segoe UI", 350), Some(("Segoe UI".into(), Style::Semilight)));
        assert_eq!(pick("Segoe UI", 500), Some(("Segoe UI".into(), Style::Regular)));
        assert_eq!(pick("Segoe UI", 800), Some(("Segoe UI".into(), Style::Black)));
        // A style word the family has not: the nearest to its number.
        assert_eq!(pick("Segoe UI Medium", 100), Some(("Segoe UI".into(), Style::Regular)));
        assert_eq!(pick("Segoe UI Emoji", 400), Some(("Segoe UI Emoji".into(), Style::Regular)));
        // A family wins over the general rule.
        assert_eq!(pick("Arial Black", 400), Some(("Arial Black".into(), Style::Regular)));
        assert_eq!(pick("Segoe IU", 400), None);
        // Every number is its own style.
        assert_eq!(Style::ALL.map(|s| Style::of_weight(s.number())), Style::ALL);
    }
}
