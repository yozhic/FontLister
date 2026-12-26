//! The Unicode part of the Coverage tab: blocks (Blocks.txt), their
//! subblocks (the subheadings of NamesList.txt) and how much of them a font
//! covers. Data: data/subblocks.z (tools/gen_subblocks.py, Unicode 18.0.0,
//! Unicode License V3): the characters the Unicode Standard counts
//! (controls, private use and surrogates left out), by subblock. Platform
//! independent, covered by tests.

use std::cmp::Ordering;
use std::sync::OnceLock;

use crate::coverage::{CharSet, Dir, Sort};

const DATA: &[u8] = include_bytes!("../data/subblocks.z");

/// A subblock: its name (empty: the characters without a subheading), its
/// notes and characters (runs of code points).
#[derive(Clone, Debug, Default)]
pub struct Sub {
    pub name: String,
    pub note: String,
    pub runs: Vec<(u32, u32)>,
    pub total: usize,
}

impl Sub {
    pub fn chars(&self) -> impl Iterator<Item = u32> + '_ {
        self.runs.iter().flat_map(|&(a, b)| a..=b)
    }
}

#[derive(Clone, Debug)]
pub struct Block {
    pub start: u32,
    pub end: u32,
    pub name: String,
    pub subs: Vec<Sub>,
    pub total: usize,
}

pub struct Db {
    /// "18.0.0".
    pub version: String,
    /// Blocks with characters (not Private Use, not Surrogates), by start.
    pub blocks: Vec<Block>,
    /// Characters in all blocks.
    pub chars: usize,
}

impl Db {
    /// "18.0".
    pub fn short_version(&self) -> String {
        let mut parts: Vec<&str> = self.version.split('.').collect();
        while parts.len() > 2 && parts.last() == Some(&"0") {
            parts.pop();
        }
        parts.join(".")
    }
}

pub fn db() -> &'static Db {
    static DB: OnceLock<Db> = OnceLock::new();
    DB.get_or_init(|| {
        let text = miniz_oxide::inflate::decompress_to_vec_zlib(DATA).unwrap_or_default();
        parse(&String::from_utf8_lossy(&text))
    })
}

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s.trim(), 16).unwrap_or(0)
}

fn parse(text: &str) -> Db {
    let ucd = crate::unicode::ucd();
    let mut db = Db { version: String::new(), blocks: Vec::new(), chars: 0 };
    for line in text.lines() {
        let f: Vec<&str> = line.splitn(3, ';').collect();
        match f.as_slice() {
            ["V", v] => db.version = v.to_string(),
            ["S", start, name] => {
                let start = hex(start);
                if db.blocks.last().is_none_or(|b| b.start != start) {
                    let (end, bname) = ucd.blocks.iter().find(|b| b.start == start).map_or((start, String::new()), |b| (b.end, b.name.clone()));
                    db.blocks.push(Block { start, end, name: bname, subs: Vec::new(), total: 0 });
                }
                if let Some(b) = db.blocks.last_mut() {
                    b.subs.push(Sub { name: name.to_string(), ..Sub::default() });
                }
            }
            ["C", note] => {
                if let Some(s) = db.blocks.last_mut().and_then(|b| b.subs.last_mut()) {
                    if !s.note.is_empty() {
                        s.note.push(' ');
                    }
                    s.note.push_str(note);
                }
            }
            ["R", a, b] => {
                if let Some(s) = db.blocks.last_mut().and_then(|b| b.subs.last_mut()) {
                    let (a, b) = (hex(a), hex(b));
                    s.runs.push((a, b));
                    s.total += (b - a + 1) as usize;
                }
            }
            _ => {}
        }
    }
    for b in &mut db.blocks {
        b.total = b.subs.iter().map(|s| s.total).sum();
        db.chars += b.total;
    }
    db.blocks.sort_by_key(|b| b.start);
    db
}

/// How much of a subblock the font has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubRow {
    pub sub: usize,
    pub have: usize,
    pub total: usize,
}

/// How much of a block the font has; its subblocks in their order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockRow {
    pub block: usize,
    pub have: usize,
    pub total: usize,
    pub subs: Vec<SubRow>,
}

/// 0–100, rounded down near the ends: 100 only when full, 0 only when empty.
pub fn percent(have: usize, total: usize) -> u32 {
    crate::coverage::percent(have, total)
}

impl BlockRow {
    pub fn percent(&self) -> u32 {
        percent(self.have, self.total)
    }

    pub fn full(&self) -> bool {
        self.total > 0 && self.have == self.total
    }
}

/// The blocks for a font, in the order of the database.
pub fn report(font: &CharSet) -> Vec<BlockRow> {
    db().blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let subs: Vec<SubRow> = b.subs.iter().enumerate().map(|(k, s)| SubRow { sub: k, have: s.chars().filter(|&c| font.has(c)).count(), total: s.total }).collect();
            BlockRow { block: i, have: subs.iter().map(|s| s.have).sum(), total: b.total, subs }
        })
        .collect()
}

/// The summary: fully and partly covered blocks, characters the font has.
pub fn summary(rows: &[BlockRow]) -> (usize, usize, usize) {
    let full = rows.iter().filter(|r| r.full()).count();
    let part = rows.iter().filter(|r| r.have > 0 && !r.full()).count();
    (full, part, rows.iter().map(|r| r.have).sum())
}

/// Sort the blocks: Coverage first when on; then Start (`Column::Count`) or
/// Block (`Column::Name`).
pub fn sort(rows: &mut [BlockRow], sort: &Sort) {
    let d = db();
    let by = |dir: Dir, down: Ordering| if dir == Dir::Down { down } else { down.reverse() };
    rows.sort_by(|a, b| {
        let (ba, bb) = (&d.blocks[a.block], &d.blocks[b.block]);
        let start = ba.start.cmp(&bb.start);
        let name = ba.name.to_lowercase().cmp(&bb.name.to_lowercase());
        // Down: the best covered first (equal percents: the one with more characters).
        let cover = (b.percent(), b.have).cmp(&(a.percent(), a.have));
        let first = sort.coverage.map_or(Ordering::Equal, |dir| by(dir, cover));
        let second = if sort.by_count { by(sort.dir, start) } else { by(sort.dir, name) };
        first.then(second).then(start)
    });
}

/// The default sort of the blocks: by start, coverage off.
pub fn default_sort() -> Sort {
    Sort { coverage: None, by_count: true, dir: Dir::Down }
}

/// A code point typed into the filter: "0410", "U+0410", "u+1F600".
fn code_of(query: &str) -> Option<u32> {
    let q = query.trim();
    let h = q.strip_prefix("U+").or_else(|| q.strip_prefix("u+")).unwrap_or(q);
    (h.len() >= 2 && h.len() <= 6 && h.chars().all(|c| c.is_ascii_hexdigit())).then(|| u32::from_str_radix(h, 16).ok()).flatten()
}

/// Blocks to show for the filter text: (block, whether the filter opens
/// it). A block found by its name or start keeps all its subblocks; else the
/// subblocks found by name stay; a code point (hex, U+ optional) finds its
/// block and subblock.
pub fn filter(rows: &[BlockRow], query: &str, unsupported: bool) -> Vec<(BlockRow, bool)> {
    // Without `unsupported`: the blocks the font has nothing of go.
    let kept: Vec<BlockRow> = rows.iter().filter(|r| unsupported || r.have > 0).cloned().collect();
    let rows = &kept[..];
    let d = db();
    let query = query.trim();
    if query.is_empty() {
        return rows.iter().map(|r| (r.clone(), false)).collect();
    }
    let code = code_of(query);
    let score = |s: &str| crate::fuzzy::score(s, query);
    let named = |r: &BlockRow| d.blocks[r.block].subs.iter().filter(|s| !s.name.is_empty()).map(|s| s.name.as_str()).collect::<Vec<_>>();
    // Scattered letters count only when nothing matches better.
    let best = rows.iter().flat_map(|r| std::iter::once(d.blocks[r.block].name.as_str()).chain(named(r))).filter_map(score).min().unwrap_or(0);
    let limit = best.max(1);
    let mut out = Vec::new();
    for r in rows {
        let b = &d.blocks[r.block];
        if let Some(c) = code {
            // A start typed in full keeps the whole block; another code its subblock.
            if c == b.start {
                out.push((r.clone(), false));
                continue;
            }
            if (b.start..=b.end).contains(&c) {
                let subs: Vec<SubRow> = r.subs.iter().filter(|s| b.subs[s.sub].runs.iter().any(|&(x, y)| (x..=y).contains(&c))).copied().collect();
                out.push((BlockRow { subs, ..r.clone() }, true));
                continue;
            }
        }
        if score(&b.name).is_some_and(|v| v <= limit) {
            out.push((r.clone(), false));
            continue;
        }
        let subs: Vec<SubRow> = r.subs.iter().filter(|s| score(&b.subs[s.sub].name).is_some_and(|v| v <= limit)).copied().collect();
        if !subs.is_empty() {
            out.push((BlockRow { subs, ..r.clone() }, true));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database() {
        let d = db();
        assert_eq!(d.version, "18.0.0");
        assert_eq!(d.short_version(), "18.0");
        // The count of the Unicode Standard 18.0: 172,808 characters.
        assert_eq!(d.chars, 172_808);
        assert_eq!(d.blocks.len(), 347);
        assert!(!d.blocks.iter().any(|b| b.name.contains("Private Use") || b.name.contains("Surrogates")));
        // Latin-1 Supplement: controls left out; subblocks broken off in the
        // names list are one.
        let l1 = d.blocks.iter().find(|b| b.name == "Latin-1 Supplement").unwrap();
        assert_eq!((l1.start, l1.end, l1.total), (0x80, 0xFF, 96));
        let names: Vec<&str> = l1.subs.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Latin-1 punctuation and symbols", "Vulgar fractions", "Punctuation", "Uppercase letters", "Mathematical operator", "Lowercase letters"]);
        let upper = &l1.subs[3];
        assert_eq!(upper.total, 30);
        assert!(upper.chars().any(|c| c == 0xD8) && !upper.chars().any(|c| c == 0xD7));
        let basic = &d.blocks[0];
        assert_eq!((basic.name.as_str(), basic.total), ("Basic Latin", 95));
        // No subheadings: one subblock without a name.
        let cjk = d.blocks.iter().find(|b| b.name == "CJK Unified Ideographs").unwrap();
        assert_eq!((cjk.subs.len(), cjk.subs[0].name.as_str()), (1, ""));
        assert!(cjk.total > 20_000);
        assert!(d.blocks.iter().any(|b| b.subs.iter().any(|s| s.note == "Based on ISO/IEC 646.")));
    }

    #[test]
    fn coverage_sort_filter() {
        let font = CharSet::new((0x20..0x7F).chain(0xC0..=0xFF));
        let mut rows = report(&font);
        let (full, part, have) = summary(&rows);
        assert_eq!((full, part, have), (1, 1, 95 + 64));
        let l1 = &rows[1];
        assert_eq!((l1.have, l1.total, l1.percent()), (64, 96, 67));
        sort(&mut rows, &Sort { coverage: Some(Dir::Down), by_count: true, dir: Dir::Down });
        assert_eq!(db().blocks[rows[0].block].name, "Basic Latin");
        assert_eq!(db().blocks[rows[1].block].name, "Latin-1 Supplement");
        sort(&mut rows, &Sort { coverage: None, by_count: false, dir: Dir::Down });
        assert_eq!(db().blocks[rows[0].block].name, "Adlam");
        sort(&mut rows, &default_sort());
        assert_eq!(rows[0].block, 0);
        // By name; by a subblock name; by a code point.
        let f = filter(&rows, "cyrillic ext", true);
        let names: Vec<String> = f.iter().map(|(r, open)| format!("{}{}", db().blocks[r.block].name, if *open { "+" } else { "" })).collect();
        // Blocks by name (closed), the Cyrillic block by its subblock "Cyrillic extensions" (open).
        assert_eq!(names, ["Cyrillic+", "Cyrillic Extended-C", "Cyrillic Extended-A", "Cyrillic Extended-B", "Cyrillic Extended-D"]);
        let f = filter(&rows, "vulgar fractions", true);
        assert!(f.iter().any(|(r, open)| db().blocks[r.block].name == "Latin-1 Supplement" && *open && r.subs.len() == 1));
        let f = filter(&rows, "U+00D8", true);
        assert_eq!(f.len(), 1);
        assert_eq!((db().blocks[f[0].0.block].subs[f[0].0.subs[0].sub].name.as_str(), f[0].1), ("Uppercase letters", true));
        let f = filter(&rows, "0400", true);
        // Unsupported blocks off: only the two the font has something of.
        assert_eq!(filter(&rows, "", false).len(), 2);
        assert!(f.iter().any(|(r, open)| db().blocks[r.block].name == "Cyrillic" && !open));
    }
}
