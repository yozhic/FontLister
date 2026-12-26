//! The Specimen and Typetester tabs, platform independent part: the sample
//! texts (config\charmap.cfg, pangrams.cfg, custom.cfg, typetester.cfg next to
//! the plugin), the rows chosen in [Specimen] CharMap and Pangrams, lines of
//! shaped text broken to a width and set in a paragraph (alignment, first
//! line indent). Covered by tests.

/// Built-in charmap.cfg (when the file is missing).
pub const CHARMAP_DEFAULT: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ
abcdefghijklmnopqrstuvwxyz
0123456789 .,:;!?&@#%*()[]{}\"'«»–—
АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ
абвгдеёжзийклмнопрстуфхцчшщъыьэюя
";

/// Built-in pangrams.cfg.
pub const PANGRAMS_DEFAULT: &str = "The quick brown fox jumps over the lazy dog
Съешь ещё этих мягких французских булок, да выпей же чаю
Ξεσκεπάζω την ψυχοφθόρα σας βδελυγμία
";

/// Built-in custom.cfg and typetester.cfg: the files shipped in config.
pub const CUSTOM_DEFAULT: &str = include_str!("../config/custom.cfg");
pub const TYPETESTER_DEFAULT: &str = include_str!("../config/typetester.cfg");

/// Rows of the Character Map that cannot be deleted; of Pangrams.
pub const CHARMAP_MIN: usize = 3;
pub const PANGRAMS_MIN: usize = 1;

/// Items of a .cfg file: one per line (UTF-8, a BOM allowed); lines that
/// start with `;` are comments; empty lines at the end do not count.
pub fn cfg_lines(text: &str) -> Vec<String> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut v: Vec<String> = text.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.starts_with(';')).map(str::to_string).collect();
    while v.last().is_some_and(|l| l.trim().is_empty()) {
        v.pop();
    }
    v
}

/// A text of custom.cfg or typetester.cfg: the heading (`;# Heading`, without
/// `;#`; empty for the lines before the first heading) and its lines.
#[derive(Clone, Debug, PartialEq)]
pub struct CfgText {
    pub title: String,
    pub text: String,
}

/// Texts of a file with headings: each runs from its `;#` line to the
/// next one or to the end of the file; comments (`;`) are left out, and so
/// are empty lines at the start and the end of a text. Lines before the
/// first heading make a text without a title (when they are not empty).
pub fn cfg_texts(text: &str) -> Vec<CfgText> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut out: Vec<(String, Vec<&str>)> = vec![(String::new(), Vec::new())];
    for line in text.lines().map(|l| l.trim_end_matches('\r')) {
        if let Some(title) = line.strip_prefix(";#") {
            out.push((title.trim().to_string(), Vec::new()));
        } else if !line.starts_with(';') {
            out.last_mut().unwrap().1.push(line);
        }
    }
    let mut texts: Vec<CfgText> = out
        .into_iter()
        .map(|(title, lines)| {
            let start = lines.iter().position(|l| !l.trim().is_empty()).unwrap_or(lines.len());
            let end = lines.iter().rposition(|l| !l.trim().is_empty()).map_or(start, |e| e + 1);
            CfgText { title, text: lines[start..end.max(start)].join("\n") }
        })
        .collect();
    if texts[0].text.is_empty() {
        texts.remove(0);
    }
    texts
}

/// "1,2,3" → rows 0, 1, 2 (numbers of lines of the file, from 1).
pub fn parse_rows(s: &str) -> Vec<usize> {
    s.split(',').filter_map(|p| p.trim().parse::<usize>().ok()).filter(|&n| (1..=9999).contains(&n)).map(|n| n - 1).collect()
}

pub fn rows_text(rows: &[usize]) -> String {
    rows.iter().map(|r| (r + 1).to_string()).collect::<Vec<_>>().join(",")
}

/// At least `min` rows: the missing ones are lines 1, 2, … of the file.
pub fn with_min(mut rows: Vec<usize>, min: usize) -> Vec<usize> {
    while rows.len() < min {
        rows.push(rows.len());
    }
    rows
}

/// A new row: the first line of the file not shown yet (else the first).
pub fn next_row(rows: &[usize], lines: usize) -> usize {
    (0..lines).find(|l| !rows.contains(l)).unwrap_or(0)
}

/// A glyph of shaped text, pixels: its number (0 = the font has no glyph
/// for the character), the cluster (byte offset in the shaped text), the
/// advance and the offsets (dy up). `space`: set by `layout` for the glyphs
/// of spaces (justified lines widen them); `tab`: a tab (to the next stop).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub id: u32,
    pub cluster: usize,
    pub advance: f32,
    pub dx: f32,
    pub dy: f32,
    pub space: bool,
    pub tab: bool,
}

impl Glyph {
    pub fn new(id: u32, cluster: usize, advance: f32, dx: f32, dy: f32) -> Glyph {
        Glyph { id, cluster, advance, dx, dy, space: false, tab: false }
    }
}

/// Tab stops: every four spaces.
pub const TAB_SPACES: f32 = 4.0;

/// A line of text: glyphs with their pen position from the left edge.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub glyphs: Vec<(Glyph, f32)>,
    pub width: f32,
    /// Right-to-left: the line stands at the right edge.
    pub rtl: bool,
    /// The first and the last line of its paragraph.
    pub first: bool,
    pub last: bool,
}

/// Right-to-left: the first letter with a direction is Hebrew, Arabic,
/// Syriac, Thaana, N'Ko …
pub fn is_rtl(text: &str) -> bool {
    for c in text.chars() {
        let u = c as u32;
        if matches!(u, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF) {
            return true;
        }
        if c.is_alphabetic() {
            return false;
        }
    }
    false
}

/// Text broken into lines of at most `width` pixels: by paragraphs (line
/// breaks), then by words (each word shaped with the spaces after it); a
/// word wider than the line breaks between its clusters. The first line of
/// a paragraph is `indent` pixels shorter. A right-to-left paragraph puts
/// its words from the right. A tab goes to the next stop (every
/// `TAB_SPACES` spaces), drawn as a space.
pub fn layout(text: &str, width: f32, indent: f32, shape: &mut dyn FnMut(&str) -> Vec<Glyph>) -> Vec<Line> {
    let mut out = Vec::new();
    let space = if text.contains('\t') { shape(" ").first().copied() } else { None };
    let tab_w = space.map_or(width * 0.05, |g| g.advance * TAB_SPACES).max(1.0);
    for para in text.split('\n') {
        let para = para.trim_end_matches('\r');
        let rtl = is_rtl(para);
        let mut lines: Vec<Vec<Vec<Glyph>>> = vec![Vec::new()];
        let mut line_w = 0.0f32;
        let room = |lines: &Vec<Vec<Vec<Glyph>>>| if lines.len() == 1 { (width - indent).max(width * 0.25) } else { width };
        for word in words(para) {
            let mut glyphs = shape(word);
            for g in &mut glyphs {
                let c = word.get(g.cluster..).and_then(|t| t.chars().next());
                g.space = c.is_some_and(is_space);
                if c == Some('\t') {
                    // Measured as a whole stop; placed at the next stop below.
                    (g.tab, g.space, g.advance) = (true, false, tab_w);
                    if let Some(sp) = space {
                        g.id = sp.id;
                    }
                }
            }
            let w: f32 = glyphs.iter().map(|g| g.advance).sum();
            // Spaces at the end of a line may stick out.
            let ink: f32 = w - glyphs.iter().rev().take_while(|g| g.space).map(|g| g.advance).sum::<f32>();
            if line_w > 0.0 && line_w + ink > room(&lines) {
                lines.push(Vec::new());
                line_w = 0.0;
            }
            if ink <= room(&lines) || glyphs.len() < 2 {
                lines.last_mut().unwrap().push(glyphs);
                line_w += w;
                continue;
            }
            // A word wider than the line: pieces between clusters.
            let mut piece: Vec<Glyph> = Vec::new();
            let mut piece_w = 0.0;
            for (i, g) in glyphs.iter().enumerate() {
                let boundary = i > 0 && g.cluster != glyphs[i - 1].cluster;
                if boundary && !g.space && piece_w + g.advance > room(&lines) && !piece.is_empty() {
                    lines.last_mut().unwrap().push(std::mem::take(&mut piece));
                    lines.push(Vec::new());
                    piece_w = 0.0;
                }
                piece.push(*g);
                piece_w += g.advance;
            }
            lines.last_mut().unwrap().push(piece);
            line_w = piece_w;
        }
        let n = lines.len();
        for (i, mut words) in lines.into_iter().enumerate() {
            if rtl {
                words.reverse();
            }
            let mut line = Line { rtl, first: i == 0, last: i + 1 == n, ..Line::default() };
            let mut x = 0.0;
            for mut g in words.into_iter().flatten() {
                if g.tab {
                    g.advance = ((x / tab_w).floor() + 1.0) * tab_w - x;
                }
                line.glyphs.push((g, x));
                x += g.advance;
            }
            line.width = x;
            out.push(line);
        }
    }
    out
}

/// Alignment of the lines of a paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
}

impl Align {
    pub const ALL: [Align; 4] = [Align::Left, Align::Center, Align::Right, Align::Justify];

    pub fn parse(s: &str) -> Option<Align> {
        match s.trim().to_ascii_lowercase().as_str() {
            "left" => Some(Align::Left),
            "center" | "centre" => Some(Align::Center),
            "right" => Some(Align::Right),
            "justify" => Some(Align::Justify),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
            Align::Justify => "justify",
        }
    }
}

/// Pen positions of the glyphs of a line set in `width` pixels: aligned,
/// the first line of a paragraph indented at its start (the left edge, the
/// right one for right-to-left text). Spaces at the ends of the line take
/// no room; a justified line (not the last of its paragraph) widens its
/// spaces to fill the width.
pub fn place(line: &Line, width: f32, indent: f32, align: Align) -> Vec<f32> {
    let g = &line.glyphs;
    let lead: f32 = g.iter().take_while(|(x, _)| x.space).map(|(x, _)| x.advance).sum();
    let trail: f32 = if lead >= line.width { 0.0 } else { g.iter().rev().take_while(|(x, _)| x.space).map(|(x, _)| x.advance).sum() };
    let ink = (line.width - lead - trail).max(0.0);
    let indent = if line.first { indent.min(width) } else { 0.0 };
    // The room of the line: [from, to].
    let (from, to) = if line.rtl { (0.0, width - indent) } else { (indent, width) };
    let start = if line.rtl { to - ink } else { from };
    let (x0, extra) = match align {
        Align::Left => (from, 0.0),
        Align::Right => (to - ink, 0.0),
        Align::Center => (from + (to - from - ink) / 2.0, 0.0),
        Align::Justify if line.last => (start, 0.0),
        Align::Justify => {
            // Spaces inside the line, between its first and last letters.
            let inner = g.iter().filter(|(x, pos)| x.space && *pos >= lead && *pos < line.width - trail).count();
            if inner == 0 { (start, 0.0) } else { (from, ((to - from - ink) / inner as f32).max(0.0)) }
        }
    };
    let mut add = 0.0;
    g.iter()
        .map(|(x, pos)| {
            let at = x0 - lead + pos + add;
            if extra > 0.0 && x.space && *pos >= lead && *pos < line.width - trail {
                add += extra;
            }
            at
        })
        .collect()
}

/// Sliders of a tool bar in rows: how many in each row. `preferred` is kept
/// when every row of it fits `width` at the smallest slider width `min`;
/// else as many rows as needed (at least `rows_min`), filled evenly, the
/// longer rows first.
pub fn slider_rows(n: usize, preferred: &[usize], rows_min: usize, width: i32, gap: i32, min: i32) -> Vec<usize> {
    let fit = (((width + gap) / (min + gap).max(1)).max(1)) as usize;
    if preferred.iter().sum::<usize>() == n && preferred.iter().all(|&c| c <= fit) {
        return preferred.to_vec();
    }
    let rows = n.div_ceil(fit).max(rows_min).max(1);
    (0..rows).map(|r| n / rows + usize::from(r < n % rows)).filter(|&c| c > 0).collect()
}

/// Label of an axis slider under the heading Variable Axes: the name and
/// the tag, `Optical size (opsz)`, `Parametric Uppercase Height (YTUC)`;
/// without a name, the tag alone.
pub fn axis_title(tag: &str, font_name: Option<&str>) -> String {
    let name = registered_axis(tag).map(crate::i18n::tr).or_else(|| font_name.map(str::to_string)).filter(|n| !n.trim().is_empty());
    match name {
        Some(n) => format!("{n} ({tag})"),
        None => tag.to_string(),
    }
}

/// Translation key of the name of an axis registered by OpenType.
fn registered_axis(tag: &str) -> Option<&'static str> {
    match tag {
        "wght" => Some("AxisWght"),
        "wdth" => Some("AxisWdth"),
        "opsz" => Some("AxisOpsz"),
        "slnt" => Some("AxisSlnt"),
        "ital" => Some("AxisItal"),
        _ => None,
    }
}

fn is_space(c: char) -> bool {
    c == ' ' || c == '\t' || c == '\u{3000}'
}

/// Words with the spaces after them.
fn words(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_space = false;
    for (i, c) in s.char_indices() {
        let space = is_space(c);
        if !space && in_space {
            out.push(&s[start..i]);
            start = i;
        }
        in_space = space;
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character 10 px wide; its code as the glyph.
    fn fake(s: &str) -> Vec<Glyph> {
        s.char_indices().map(|(i, c)| Glyph::new(c as u32, i, 10.0, 0.0, 0.0)).collect()
    }

    fn text(l: &Line) -> String {
        l.glyphs.iter().map(|(g, _)| char::from_u32(g.id).unwrap()).collect()
    }

    #[test]
    fn files_and_rows() {
        assert_eq!(cfg_lines("\u{FEFF}a\r\nb\n\n"), ["a", "b"]);
        assert_eq!(cfg_lines(CHARMAP_DEFAULT).len(), 5);
        assert_eq!(cfg_lines(PANGRAMS_DEFAULT).len(), 3);
        assert_eq!(parse_rows("3, 1,x,2,0"), [2, 0, 1]);
        assert_eq!(rows_text(&[3, 4, 2]), "4,5,3");
        assert_eq!(with_min(vec![4], 3), [4, 1, 2]);
        assert_eq!(with_min(Vec::new(), 1), [0]);
        assert_eq!(next_row(&[0, 1, 2], 5), 3);
        assert_eq!(next_row(&[0, 1], 2), 0);
    }

    #[test]
    fn breaks_lines() {
        let lines = layout("ab cd ef", 60.0, 0.0, &mut fake);
        assert_eq!(lines.iter().map(text).collect::<Vec<_>>(), ["ab cd ", "ef"]);
        // A long word breaks; a line break starts a paragraph.
        let lines = layout("abcdefgh\nxy", 30.0, 0.0, &mut fake);
        assert_eq!(lines.iter().map(text).collect::<Vec<_>>(), ["abc", "def", "gh", "xy"]);
        assert_eq!(lines[1].glyphs[0].1, 0.0);
        assert_eq!(layout("", 30.0, 0.0, &mut fake).len(), 1);
        // Right to left: the words from the right.
        assert!(is_rtl("  שלום") && !is_rtl("abc שלום") && is_rtl("مرحبا"));
        let l = &layout("אב גד", 100.0, 0.0, &mut fake)[0];
        assert_eq!(text(l), "גדאב ");
    }

    #[test]
    fn texts_with_headings() {
        assert_eq!(cfg_lines("; note\na\n;# b\nc"), ["a", "c"]);
        let t = cfg_texts("\u{FEFF}; comment\n;# One\nx\ny\n\n; skip\n;#Two \r\n\nz\n");
        assert_eq!(t, [CfgText { title: "One".into(), text: "x\ny".into() }, CfgText { title: "Two".into(), text: "z".into() }]);
        // Lines before the first heading: a text without a title.
        let t = cfg_texts("a\nb\n;# H\nc");
        assert_eq!((t.len(), t[0].title.as_str(), t[0].text.as_str()), (2, "", "a\nb"));
        assert!(cfg_texts("").is_empty() && cfg_texts("; only\n").is_empty());
        let custom = cfg_texts(CUSTOM_DEFAULT);
        assert_eq!(custom.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Shakespeare, Sonnet 130", "Пушкин, О сколько", "Панграмма Александра Колесникова", "Σεφέρης, Ελένη"]);
        assert!(custom[0].text.starts_with("I grant") && custom[0].text.ends_with("false compare.") && custom[0].text.lines().count() == 4);
        let typetester = cfg_texts(TYPETESTER_DEFAULT);
        assert_eq!(typetester.len(), 5);
        assert!(typetester.iter().all(|t| !t.title.is_empty() && !t.text.contains("\n;")));
        assert_eq!(typetester[3].title, "Κωνσταντίνου Τσάτσου, Γλώσσα και έθνος");
    }

    #[test]
    fn rows_of_sliders() {
        // Room for 5 at 100 px: the preferred rows stay.
        assert_eq!(slider_rows(5, &[2, 3], 2, 600, 24, 100), [2, 3]);
        // 18 sliders (Roboto Flex), room for 6: three rows of 6.
        assert_eq!(slider_rows(18, &[], 2, 760, 24, 100), [6, 6, 6]);
        // A narrow window: 4 do not fit a row of room for 3.
        assert_eq!(slider_rows(7, &[3, 4], 2, 360, 24, 100), [3, 2, 2]);
        assert_eq!(slider_rows(4, &[4], 1, 1300, 28, 100), [4]);
        assert_eq!(slider_rows(15, &[15], 1, 1260, 28, 100), [8, 7]);
        assert_eq!(axis_title("opsz", Some("Optical Size")), "Optical size (opsz)");
        assert_eq!(axis_title("YTUC", Some("Parametric Uppercase Height")), "Parametric Uppercase Height (YTUC)");
        assert_eq!(axis_title("ABCD", None), "ABCD");
    }

    #[test]
    fn paragraphs() {
        let xs = |l: &Line, w: f32, ind: f32, a: Align| place(l, w, ind, a);
        // First line indented by 20: shorter.
        let lines = layout("ab cd ef gh", 60.0, 20.0, &mut fake);
        assert_eq!(lines.iter().map(text).collect::<Vec<_>>(), ["ab ", "cd ef ", "gh"]);
        assert!(lines[0].first && !lines[0].last && lines[2].last);
        assert_eq!(xs(&lines[0], 60.0, 20.0, Align::Left)[0], 20.0);
        // Right: the trailing space takes no room.
        assert_eq!(xs(&lines[1], 60.0, 20.0, Align::Right), [10.0, 20.0, 30.0, 40.0, 50.0, 60.0]);
        assert_eq!(xs(&lines[1], 60.0, 20.0, Align::Center)[0], 5.0);
        // Justify: the inner space widens by 10; the last line stays left.
        assert_eq!(xs(&lines[1], 60.0, 0.0, Align::Justify), [0.0, 10.0, 20.0, 40.0, 50.0, 60.0]);
        assert_eq!(xs(&lines[2], 60.0, 0.0, Align::Justify), [0.0, 10.0]);
        // Right to left: the indent at the right edge.
        let l = &layout("אב גד", 100.0, 10.0, &mut fake)[0];
        assert_eq!(xs(l, 100.0, 10.0, Align::Justify)[0], 50.0);
        assert_eq!(Align::parse("Justify"), Some(Align::Justify));
    }
}

/// Base64 (RFC 4648, with padding): a text of several lines on one line of
/// the ini file.
pub fn base64_encode(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let bytes: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let body: Vec<u8> = bytes.iter().copied().take_while(|&c| c != b'=').collect();
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    for c in body.chunks(4) {
        let mut n = 0u32;
        for (i, &b) in c.iter().enumerate() {
            n |= (val(b)? as u32) << (18 - 6 * i);
        }
        if c.len() == 1 {
            return None;
        }
        for i in 0..c.len() - 1 {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod base64_tests {
    use super::*;

    #[test]
    fn base64() {
        for (t, e) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64_encode(t.as_bytes()), e);
            assert_eq!(base64_decode(e).unwrap(), t.as_bytes());
        }
        let text = "Line one\n\tТаб — «кавычки»\r\n🙂";
        assert_eq!(base64_decode(&base64_encode(text.as_bytes())).unwrap(), text.as_bytes());
        assert!(base64_decode("Zm9v!").is_none());
    }

    #[test]
    fn tab_stops() {
        // Every character 10 px wide; a tab goes to the next 40 px stop.
        let mut shape = |w: &str| w.char_indices().map(|(i, _)| Glyph::new(1, i, 10.0, 0.0, 0.0)).collect::<Vec<_>>();
        let lines = layout("ab\tc\t\td", 1000.0, 0.0, &mut shape);
        let xs: Vec<f32> = lines[0].glyphs.iter().map(|(_, x)| *x).collect();
        assert_eq!(xs, [0.0, 10.0, 20.0, 40.0, 50.0, 80.0, 120.0]);
    }
}
