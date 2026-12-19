//! The Specimen tab, platform independent part: the sample texts
//! (config\charmap.cfg, pangrams.cfg, custom.cfg next to the plugin), the
//! rows chosen in [Specimen] CharMap and Pangrams, and lines of shaped text
//! broken to a width. Covered by tests.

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

/// Rows of the Character Map that cannot be deleted; of Pangrams.
pub const CHARMAP_MIN: usize = 3;
pub const PANGRAMS_MIN: usize = 1;

/// Items of a .cfg file: one per line (UTF-8, a BOM allowed); empty lines
/// at the end do not count.
pub fn cfg_lines(text: &str) -> Vec<String> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut v: Vec<String> = text.lines().map(|l| l.trim_end_matches('\r').to_string()).collect();
    while v.last().is_some_and(|l| l.trim().is_empty()) {
        v.pop();
    }
    v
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
/// advance and the offsets (dy up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub id: u32,
    pub cluster: usize,
    pub advance: f32,
    pub dx: f32,
    pub dy: f32,
}

/// A line of text: glyphs with their pen position from the left edge.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub glyphs: Vec<(Glyph, f32)>,
    pub width: f32,
    /// Right-to-left: the line stands at the right edge.
    pub rtl: bool,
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
/// word wider than the line breaks between its clusters. A right-to-left
/// paragraph puts its words from the right.
pub fn layout(text: &str, width: f32, shape: &mut dyn FnMut(&str) -> Vec<Glyph>) -> Vec<Line> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let para = para.trim_end_matches('\r');
        let rtl = is_rtl(para);
        let mut lines: Vec<Vec<Vec<Glyph>>> = vec![Vec::new()];
        let mut line_w = 0.0f32;
        for word in words(para) {
            let glyphs = shape(word);
            let w: f32 = glyphs.iter().map(|g| g.advance).sum();
            if line_w > 0.0 && line_w + w > width {
                lines.push(Vec::new());
                line_w = 0.0;
            }
            if w <= width || glyphs.len() < 2 {
                lines.last_mut().unwrap().push(glyphs);
                line_w += w;
                continue;
            }
            // A word wider than the line: pieces between clusters.
            let mut piece: Vec<Glyph> = Vec::new();
            let mut piece_w = 0.0;
            for (i, g) in glyphs.iter().enumerate() {
                let boundary = i > 0 && g.cluster != glyphs[i - 1].cluster;
                if boundary && piece_w + g.advance > width && !piece.is_empty() {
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
        for mut words in lines {
            if rtl {
                words.reverse();
            }
            let mut line = Line { rtl, ..Line::default() };
            let mut x = 0.0;
            for g in words.into_iter().flatten() {
                line.glyphs.push((g, x));
                x += g.advance;
            }
            line.width = x;
            out.push(line);
        }
    }
    out
}

/// Words with the spaces after them.
fn words(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_space = false;
    for (i, c) in s.char_indices() {
        let space = c == ' ' || c == '\t' || c == '\u{3000}';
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
        s.char_indices().map(|(i, c)| Glyph { id: c as u32, cluster: i, advance: 10.0, dx: 0.0, dy: 0.0 }).collect()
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
        let lines = layout("ab cd ef", 60.0, &mut fake);
        assert_eq!(lines.iter().map(text).collect::<Vec<_>>(), ["ab cd ", "ef"]);
        // A long word breaks; a line break starts a paragraph.
        let lines = layout("abcdefgh\nxy", 30.0, &mut fake);
        assert_eq!(lines.iter().map(text).collect::<Vec<_>>(), ["abc", "def", "gh", "xy"]);
        assert_eq!(lines[1].glyphs[0].1, 0.0);
        assert_eq!(layout("", 30.0, &mut fake).len(), 1);
        // Right to left: the words from the right.
        assert!(is_rtl("  שלום") && !is_rtl("abc שלום") && is_rtl("مرحبا"));
        let l = &layout("אב גד", 100.0, &mut fake)[0];
        assert_eq!(text(l), "גדאב ");
    }
}
