//! The Checks section of the Info tab: common problems of an OpenType font
//! that show in use (clipped glyphs, different line spacing on Windows and
//! macOS, a blank box for missing characters, wrong monospace flags …).
//! Own code; what is checked and the limits follow fontspector
//! (https://github.com/fonttools/fontspector, Apache-2.0): its check is named
//! at each check. Platform independent, covered by tests.

use read_fonts::model::Font as ModelFont;
use read_fonts::model::glyph::outline::{ControlBoundsSink, DrawMemory, DrawOptions};
use read_fonts::types::{GlyphId, GlyphId16};
use read_fonts::{FontRef, TableProvider};

use crate::i18n::{tr, trf};

/// What the checks found: (check name, text) for each problem.
#[derive(Debug, Default)]
pub struct Report {
    pub problems: Vec<(String, String)>,
    /// Checks that ran (a check without the tables it needs does not run).
    pub ran: usize,
    /// Checks with problems.
    pub failed: usize,
}

struct Ctx<'a> {
    font: &'a FontRef<'a>,
    model: Option<ModelFont>,
    upem: i32,
}

impl Ctx<'_> {
    fn glyph(&self, c: u32) -> Option<GlyphId> {
        self.font.cmap().ok()?.map_codepoint(c).filter(|g| g.to_u32() != 0)
    }

    /// (yMin, yMax) of the outline of a glyph; None: no outline.
    fn y_bounds(&self, g: GlyphId) -> Option<(f32, f32)> {
        let outline = self.model.as_ref()?.outline_glyphs().get(g)?;
        let mut sink = ControlBoundsSink::new();
        outline.draw(&DrawOptions::default(), DrawMemory::Scratch, &mut sink).ok()?;
        sink.bounding_box().map(|b| (b.y_min, b.y_max))
    }

    fn advance(&self, g: GlyphId) -> Option<u16> {
        self.font.hmtx().ok()?.advance(g)
    }

    fn num_glyphs(&self) -> u32 {
        self.font.maxp().map_or(0, |m| m.num_glyphs() as u32)
    }

    /// More than 150 Chinese, Japanese or Korean characters (fontspector
    /// TestFont::is_cjk_font).
    fn is_cjk(&self) -> bool {
        let Ok(cmap) = self.font.cmap() else { return false };
        let ranges = [0x3040..0x3100, 0x3400..0x4DC0, 0x4E00..0xA000, 0xAC00..0xD7A4, 0xF900..0xFB00];
        ranges.into_iter().flatten().filter(|&c| cmap.map_codepoint(c as u32).is_some()).take(151).count() > 150
    }
}

/// Run the checks on an OpenType face. `data`, `index`: the bytes `font` was
/// read from and the face number in them (for the outlines).
pub fn run(font: &FontRef, data: &[u8], index: u32) -> Report {
    let upem = font.head().map_or(1000, |h| h.units_per_em() as i32);
    let cx = Ctx { font, model: ModelFont::new(data.to_vec(), index), upem };
    let mut r = Report::default();
    let checks: [(&str, fn(&Ctx) -> Option<Vec<String>>); 10] = [
        ("CheckNotdef", notdef),
        ("CheckClipping", clipping),
        ("CheckLineSpacing", line_spacing),
        ("CheckMonospace", monospace),
        ("CheckPanose", panose),
        ("CheckHeights", heights),
        ("CheckSpaces", spaces),
        ("CheckUpm", units_per_em),
        ("CheckAvgWidth", avg_width),
        ("CheckMaxWidth", max_width),
    ];
    for (key, check) in checks {
        if let Some(found) = check(&cx) {
            r.ran += 1;
            if !found.is_empty() {
                r.failed += 1;
            }
            r.problems.extend(found.into_iter().map(|t| (tr(key), t)));
        }
    }
    r
}

/// fontspector mandatory_glyphs: glyph 0 is .notdef, with a drawing, without
/// a code point.
fn notdef(cx: &Ctx) -> Option<Vec<String>> {
    if cx.num_glyphs() == 0 {
        return None;
    }
    let mut out = Vec::new();
    let g0 = GlyphId::new(0);
    if cx.model.is_some() && cx.y_bounds(g0).is_none() {
        out.push(tr("NotdefBlank"));
    }
    if let Ok(post) = cx.font.post() {
        let name = |g: u32| post.glyph_name(GlyphId16::new(g as u16));
        if name(0).is_some_and(|n| n != ".notdef") {
            if let Some(g) = (1..cx.num_glyphs().min(65536)).find(|&g| name(g) == Some(".notdef")) {
                out.push(trf("NotdefNotFirst", &[&g.to_string()]));
            }
        }
    }
    if let Some((_, _, sub)) = cx.font.cmap().ok().and_then(|c| c.best_subtable()) {
        // U+FFFF to glyph 0 ends every format 4 subtable: not a code point.
        if let Some((cp, _)) = sub.iter().find(|&(c, g)| g.to_u32() == 0 && c != 0xFFFF) {
            out.push(trf("NotdefCodePoint", &[&format!("U+{cp:04X}")]));
        }
    }
    Some(out)
}

/// fontspector family/win_ascent_and_descent: usWinAscent and usWinDescent
/// reach the highest and the lowest points (head yMax, yMin), and are less
/// than double of them.
fn clipping(cx: &Ctx) -> Option<Vec<String>> {
    let (os2, head) = (cx.font.os2().ok()?, cx.font.head().ok()?);
    let (asc, desc) = (os2.us_win_ascent() as i32, os2.us_win_descent() as i32);
    let (y_max, y_min) = (head.y_max() as i32, head.y_min() as i32);
    let mut out = Vec::new();
    if asc < y_max {
        out.push(trf("WinAscentLow", &[&asc.to_string(), &y_max.to_string()]));
    } else if y_max > 0 && asc > 2 * y_max {
        out.push(trf("WinAscentHigh", &[&asc.to_string(), &y_max.to_string()]));
    }
    if desc < -y_min {
        out.push(trf("WinDescentLow", &[&desc.to_string(), &(-y_min).to_string()]));
    } else if y_min < 0 && desc > -2 * y_min {
        out.push(trf("WinDescentHigh", &[&desc.to_string(), &(-y_min).to_string()]));
    }
    Some(out)
}

/// fontspector os2_metrics_match_hhea: the typographic metrics of OS/2 and
/// those of hhea are the same (not for CJK fonts).
fn line_spacing(cx: &Ctx) -> Option<Vec<String>> {
    let (os2, hhea) = (cx.font.os2().ok()?, cx.font.hhea().ok()?);
    if cx.is_cjk() {
        return None;
    }
    let pairs = [
        ("sTypoAscender", os2.s_typo_ascender(), "ascender", hhea.ascender().to_i16()),
        ("sTypoDescender", os2.s_typo_descender(), "descender", hhea.descender().to_i16()),
        ("sTypoLineGap", os2.s_typo_line_gap(), "lineGap", hhea.line_gap().to_i16()),
    ];
    Some(
        pairs
            .iter()
            .filter(|(_, a, _, b)| a != b)
            .map(|(an, a, bn, b)| trf("MetricsDiffer", &[an, &a.to_string(), bn, &b.to_string()]))
            .collect(),
    )
}

/// Widths of the glyphs: monospaced? (fontspector monospace: more than 80 %
/// of the ASCII characters one width, or, with fewer ASCII characters, at
/// most two widths of all characters.) None: no character map.
fn seems_monospaced(cx: &Ctx) -> Option<bool> {
    let cmap = cx.font.cmap().ok()?;
    let ascii: Vec<GlyphId> = (32u32..127).filter_map(|c| cmap.map_codepoint(c)).collect();
    if ascii.len() > 76 {
        let widths: Vec<u16> = ascii.iter().filter_map(|&g| cx.advance(g)).filter(|&w| w != 0).collect();
        let mut counts = std::collections::HashMap::new();
        for w in &widths {
            *counts.entry(*w).or_insert(0usize) += 1;
        }
        let most = counts.values().copied().max().unwrap_or(0);
        return Some(most as f32 > widths.len() as f32 * 0.8);
    }
    let (_, _, sub) = cmap.best_subtable()?;
    let mut widths = std::collections::HashSet::new();
    for (c, g) in sub.iter() {
        let skip = char::from_u32(c).is_none_or(|c| c.is_control() || c == '\u{2028}' || c == '\u{2029}');
        if let (false, Some(w)) = (skip, cx.advance(g)) {
            if w != 0 {
                widths.insert(w);
            }
        }
        if widths.len() > 2 {
            return Some(false);
        }
    }
    Some(!widths.is_empty())
}

/// PANOSE says monospaced (fontspector panose_is_monospaced).
fn panose_mono(p: &[u8]) -> bool {
    matches!((p[0], p[3]), (2, 9) | (3, 3) | (5, 3))
}

/// fontspector monospace: post.isFixedPitch and PANOSE agree with the widths.
fn monospace(cx: &Ctx) -> Option<Vec<String>> {
    let post = cx.font.post().ok()?;
    let fixed = post.is_fixed_pitch() != 0;
    let panose = cx.font.os2().ok().map(|o| o.panose_10().to_vec()).filter(|p| p.len() == 10);
    let mut out = Vec::new();
    match seems_monospaced(cx) {
        Some(true) => {
            if !fixed {
                out.push(tr("MonoNotFixed"));
            }
            if let Some(p) = panose.as_ref().filter(|p| !panose_mono(p) && matches!(p[0], 2 | 3 | 5)) {
                let (name, value) = if p[0] == 2 { ("Proportion", 9) } else { ("Spacing", 3) };
                out.push(trf("MonoPanose", &[name, &p[3].to_string(), &value.to_string()]));
            }
        }
        Some(false) => {
            if fixed {
                out.push(tr("PropFixed"));
            }
            if panose.as_ref().is_some_and(|p| p[3] == 9 && p[0] == 2) {
                out.push(tr("PropPanose"));
            }
        }
        None => return None,
    }
    Some(out)
}

/// PANOSE digits that the Family Kind does not define (panose.rs).
fn panose(cx: &Ctx) -> Option<Vec<String>> {
    let os2 = cx.font.os2().ok()?;
    let p: [u8; 10] = os2.panose_10().try_into().ok()?;
    Some(super::panose::decode(&p, None).warnings)
}

/// OS/2 sxHeight and sCapHeight are the heights of x and H (OpenType
/// specification). Not in fontspector; own limit: 1 % of the em.
fn heights(cx: &Ctx) -> Option<Vec<String>> {
    let os2 = cx.font.os2().ok()?;
    let (sx, scap) = (os2.sx_height()?, os2.s_cap_height()?);
    cx.model.as_ref()?;
    let mut out = Vec::new();
    let mut any = false;
    for (field, value, ch) in [("sxHeight", sx, 'x'), ("sCapHeight", scap, 'H')] {
        let Some((_, top)) = cx.glyph(ch as u32).and_then(|g| cx.y_bounds(g)) else { continue };
        any = true;
        let top = top.round() as i32;
        if (value as i32 - top).abs() > (cx.upem / 100).max(2) {
            out.push(trf("HeightDiffers", &[field, &value.to_string(), &ch.to_string(), &top.to_string()]));
        }
    }
    any.then_some(out)
}

/// fontspector whitespace_widths: space and no-break space are as wide.
fn spaces(cx: &Ctx) -> Option<Vec<String>> {
    let (s, n) = (cx.glyph(0x20)?, cx.glyph(0xA0)?);
    let (ws, wn) = (cx.advance(s)?, cx.advance(n)?);
    Some(if ws != wn { vec![trf("SpacesDiffer", &[&ws.to_string(), &wn.to_string()])] } else { Vec::new() })
}

/// fontspector opentype/unitsperem: 16 to 16384; best a power of 2, or 1000, 2000.
fn units_per_em(cx: &Ctx) -> Option<Vec<String>> {
    let u = cx.font.head().ok()?.units_per_em() as u32;
    let n = u.to_string();
    Some(if !(16..=16384).contains(&u) {
        vec![trf("UpmRange", &[&n])]
    } else if !u.is_power_of_two() && u != 1000 && u != 2000 {
        vec![trf("UpmOdd", &[&n])]
    } else {
        Vec::new()
    })
}

/// fontspector opentype/xavgcharwidth: OS/2 version 3 and later, the average
/// of all non-zero widths; earlier versions, the weighted average of a–z and
/// the space. A warning above 10 units off.
fn avg_width(cx: &Ctx) -> Option<Vec<String>> {
    const WEIGHTS: [(char, u32); 27] = [
        ('a', 64),
        ('b', 14),
        ('c', 27),
        ('d', 35),
        ('e', 100),
        ('f', 20),
        ('g', 14),
        ('h', 42),
        ('i', 63),
        ('j', 3),
        ('k', 6),
        ('l', 35),
        ('m', 20),
        ('n', 56),
        ('o', 56),
        ('p', 17),
        ('q', 4),
        ('r', 49),
        ('s', 56),
        ('t', 71),
        ('u', 31),
        ('v', 10),
        ('w', 18),
        ('x', 3),
        ('y', 18),
        ('z', 2),
        (' ', 166),
    ];
    let os2 = cx.font.os2().ok()?;
    let hmtx = cx.font.hmtx().ok()?;
    let expected = if os2.version() >= 3 {
        let w: Vec<u32> = (0..cx.num_glyphs()).filter_map(|g| hmtx.advance(GlyphId::new(g))).map(u32::from).filter(|&w| w > 0).collect();
        if w.is_empty() {
            return None;
        }
        w.iter().sum::<u32>() / w.len() as u32
    } else {
        let mut sum = 0;
        for (c, k) in WEIGHTS {
            sum += cx.advance(cx.glyph(c as u32)?)? as u32 * k;
        }
        sum / 1000
    };
    let actual = os2.x_avg_char_width() as i32;
    Some(if (actual - expected as i32).abs() > 10 { vec![trf("AvgWidth", &[&actual.to_string(), &expected.to_string()])] } else { Vec::new() })
}

/// fontspector opentype/maxadvancewidth: hhea.advanceWidthMax is the largest
/// width in hmtx.
fn max_width(cx: &Ctx) -> Option<Vec<String>> {
    let (hhea, hmtx) = (cx.font.hhea().ok()?, cx.font.hmtx().ok()?);
    let widest = (0..cx.num_glyphs()).filter_map(|g| hmtx.advance(GlyphId::new(g))).max()?;
    let max = hhea.advance_width_max().to_u16();
    Some(if max != widest { vec![trf("MaxWidth", &[&max.to_string(), &widest.to_string()])] } else { Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(path: &str) -> Option<Report> {
        let data = std::fs::read(path).ok()?;
        let font = FontRef::new(&data).ok()?;
        Some(run(&font, &data, 0))
    }

    #[test]
    fn dejavu() {
        let Some(r) = check("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf") else { return };
        // OS/2 version 1: no sxHeight, sCapHeight to check.
        assert_eq!(r.ran, 9, "{r:?}");
        // DejaVu Sans: hhea and OS/2 typographic metrics differ; tall stacks
        // of marks go above usWinAscent.
        assert!(r.problems.iter().any(|(_, t)| t.contains("usWinAscent is 1901")), "{r:?}");
        assert!(r.problems.iter().any(|(_, t)| t.contains("sTypoAscender")), "{r:?}");
        assert!(!r.problems.iter().any(|(n, _)| n == &tr("CheckNotdef")), "{r:?}");
        assert!(!r.problems.iter().any(|(n, _)| n == &tr("CheckMonospace")), "{r:?}");
    }

    #[test]
    fn noto() {
        // The end of the format 4 subtable (U+FFFF to glyph 0) is no code point.
        let Some(r) = check("/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf") else { return };
        assert!(!r.problems.iter().any(|(n, _)| n == &tr("CheckNotdef")), "{r:?}");
    }

    #[test]
    fn mono() {
        let Some(r) = check("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf") else { return };
        assert!(!r.problems.iter().any(|(n, _)| n == &tr("CheckMonospace")), "{r:?}");
    }
}
