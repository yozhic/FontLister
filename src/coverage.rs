//! Language coverage of a font by the Hyperglot database (data/coverage.z,
//! built by tools/gen_coverage.py; Apache License 2.0, Rosetta Type). The
//! checks are Hyperglot's own: every required character of an orthography is
//! in the character map, and with a shaper its shaping checks pass (joining
//! forms, mark attachment, Devanagari conjuncts and half forms). One
//! difference: a letter with marks the font has as one character passes the
//! mark check (docs/DEVMEMO.md, 18.12).
//! Platform independent, covered by tests.

use std::cmp::Ordering;
use std::rc::Rc;
use std::sync::OnceLock;

const DATA: &[u8] = include_bytes!("../data/coverage.z");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validity {
    Draft,
    Preliminary,
    Verified,
}

impl Validity {
    pub fn letter(self) -> char {
        match self {
            Validity::Draft => 'D',
            Validity::Preliminary => 'P',
            Validity::Verified => 'V',
        }
    }

    /// Translation key of the name.
    pub fn key(self) -> &'static str {
        match self {
            Validity::Draft => "Draft",
            Validity::Preliminary => "Preliminary",
            Validity::Verified => "Verified",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LangStatus {
    Living,
    Historical,
    Constructed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrthStatus {
    Primary,
    Local,
    Secondary,
    Historical,
    Transliteration,
}

impl OrthStatus {
    pub fn name(self) -> &'static str {
        match self {
            OrthStatus::Primary => "primary",
            OrthStatus::Local => "local",
            OrthStatus::Secondary => "secondary",
            OrthStatus::Historical => "historical",
            OrthStatus::Transliteration => "transliteration",
        }
    }
}

/// When an orthography record applies: merged groups differ with the
/// secondary orthographies on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum When {
    Always,
    SecondaryOff,
    SecondaryOn,
}

#[derive(Debug)]
pub struct Orth {
    pub script: String,
    pub status: OrthStatus,
    when: When,
    /// Scripts that must be supported together (Serbian: Cyrillic, Latin).
    pub group: Vec<String>,
    pub autonym: String,
    pub base: Vec<u32>,
    /// Combining marks that the base letters cannot do without.
    pub required_marks: Vec<u32>,
    pub base_marks: Vec<u32>,
    pub auxiliary: Vec<u32>,
    pub auxiliary_marks: Vec<u32>,
    pub punctuation: Vec<u32>,
    pub numerals: Vec<u32>,
    pub currency: Vec<u32>,
    pub note: String,
    /// Design requirements: (characters, text).
    pub requirements: Vec<(String, String)>,
    /// Characters of the letter sets that are not of the script (Unicode
    /// Script property Common, Inherited or another script).
    shared: Vec<u32>,
    /// Characters of punctuation, numerals and currency of the script.
    native: Vec<u32>,
    /// Shaping checks: base + mark clusters (sequence, its marks, the entry
    /// when it is one character), joining
    /// characters (type D/R/L, character), conjuncts, half forms.
    clusters: [Vec<(String, String, Option<char>)>; 2],
    joining: [Vec<(char, char)>; 2],
    conjuncts: Vec<String>,
    halfforms: Vec<String>,
}

#[derive(Debug)]
pub struct Lang {
    pub iso: String,
    pub name: String,
    pub autonym: String,
    pub speakers: Option<u64>,
    pub status: LangStatus,
    pub validity: Validity,
    /// Authors of the data, comma-separated.
    pub contributors: String,
    pub sources: Vec<String>,
    pub orths: Vec<Orth>,
}

pub struct Db {
    pub version: String,
    pub langs: Vec<Lang>,
}

pub fn db() -> &'static Db {
    static DB: OnceLock<Db> = OnceLock::new();
    DB.get_or_init(|| {
        let text = miniz_oxide::inflate::decompress_to_vec_zlib(DATA).unwrap_or_default();
        parse(&String::from_utf8_lossy(&text))
    })
}

/// Characters one after another; U+0001 between two = the whole range.
fn chars(s: &str) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    let mut range = false;
    for c in s.chars() {
        let c = c as u32;
        if c == 1 {
            range = true;
        } else if std::mem::take(&mut range) {
            let from = out.last().map_or(c, |l| l + 1);
            out.extend(from..=c);
        } else {
            out.push(c);
        }
    }
    out
}

/// Items separated by U+001E.
fn list(s: &str) -> impl Iterator<Item = &str> {
    s.split('\u{1e}').filter(|x| !x.is_empty())
}

fn parse(text: &str) -> Db {
    let mut db = Db { version: String::new(), langs: Vec::new() };
    for line in text.split('\n') {
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "V" if f.len() > 1 => db.version = f[1].to_string(),
            "L" if f.len() >= 9 => db.langs.push(Lang {
                iso: f[1].into(),
                name: f[2].into(),
                autonym: f[3].into(),
                speakers: f[4].parse().ok(),
                status: match f[5] {
                    "historical" => LangStatus::Historical,
                    "constructed" => LangStatus::Constructed,
                    _ => LangStatus::Living,
                },
                validity: match f[6] {
                    "verified" => Validity::Verified,
                    "preliminary" => Validity::Preliminary,
                    _ => Validity::Draft,
                },
                contributors: f[7].into(),
                sources: list(f[8]).map(str::to_string).collect(),
                orths: Vec::new(),
            }),
            "O" if f.len() >= 24 => {
                let Some(lang) = db.langs.last_mut() else { continue };
                lang.orths.push(Orth {
                    script: f[1].into(),
                    status: match f[2] {
                        "local" => OrthStatus::Local,
                        "secondary" => OrthStatus::Secondary,
                        "historical" => OrthStatus::Historical,
                        "transliteration" => OrthStatus::Transliteration,
                        _ => OrthStatus::Primary,
                    },
                    when: match f[3] {
                        "p" => When::SecondaryOff,
                        "s" => When::SecondaryOn,
                        _ => When::Always,
                    },
                    group: f[4].split(',').filter(|s| !s.is_empty()).map(str::to_string).collect(),
                    autonym: f[5].into(),
                    base: chars(f[6]),
                    required_marks: chars(f[7]),
                    base_marks: chars(f[8]),
                    auxiliary: chars(f[9]),
                    auxiliary_marks: chars(f[10]),
                    punctuation: chars(f[11]),
                    numerals: chars(f[12]),
                    currency: chars(f[13]),
                    note: f[14].into(),
                    requirements: f[15]
                        .split('\u{1e}')
                        .filter(|r| !r.is_empty())
                        .map(|r| r.split_once('\u{1f}').map_or((String::new(), r.to_string()), |(a, b)| (a.into(), b.into())))
                        .collect(),
                    shared: chars(f[16]),
                    native: chars(f[17]),
                    clusters: [18, 19].map(|i| {
                        list(f[i])
                            .map(|c| {
                                let mut p = c.split('\u{1f}');
                                let mut next = || p.next().unwrap_or_default().to_string();
                                (next(), next(), next().chars().next())
                            })
                            .collect()
                    }),
                    joining: [20, 21].map(|i| {
                        let v: Vec<char> = f[i].chars().collect();
                        v.chunks_exact(2).map(|p| (p[0], p[1])).collect()
                    }),
                    conjuncts: list(f[22]).map(str::to_string).collect(),
                    halfforms: list(f[23]).map(str::to_string).collect(),
                });
            }
            _ => {}
        }
    }
    db
}

/// What counts: the check boxes of the summary and the Character sets
/// buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub historical: bool,
    pub constructed: bool,
    pub secondary: bool,
    /// Character sets "All": also auxiliary, all marks, punctuation, numerals
    /// and currency; else "Base": base characters and the marks they need, as
    /// Hyperglot checks by default.
    pub all_sets: bool,
    pub draft: bool,
    pub preliminary: bool,
    pub verified: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { historical: false, constructed: false, secondary: false, all_sets: false, draft: true, preliminary: true, verified: true }
    }
}

impl Options {
    fn lang(&self, l: &Lang) -> bool {
        let status = match l.status {
            LangStatus::Living => true,
            LangStatus::Historical => self.historical,
            LangStatus::Constructed => self.constructed,
        };
        let validity = match l.validity {
            Validity::Draft => self.draft,
            Validity::Preliminary => self.preliminary,
            Validity::Verified => self.verified,
        };
        status && validity
    }

    fn orth(&self, o: &Orth) -> bool {
        let status = match o.status {
            OrthStatus::Primary => true,
            OrthStatus::Historical => self.historical,
            OrthStatus::Local | OrthStatus::Secondary | OrthStatus::Transliteration => self.secondary,
        };
        let when = match o.when {
            When::Always => true,
            When::SecondaryOff => !self.secondary,
            When::SecondaryOn => self.secondary,
        };
        status && when
    }
}

/// Hyperglot or (later) the Unicode scripts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Hyperglot,
    Unicode,
}

/// What the tab keeps between sessions ([Cache], the data check boxes in
/// [Coverage]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub options: Options,
    /// Show the languages the font does not support (and the scripts with
    /// only such languages).
    pub unsupported_langs: bool,
    pub scripts: Sort,
    pub langs: Sort,
    pub source: Source,
    /// Unicode: the sort of the blocks ([Cache] CoverageBlockSort) and the
    /// width of the Block column, percent of the table ([Coverage] BlockColumnWidth).
    pub blocks: Sort,
    pub block_width: u32,
    /// The width of the Subblock column, percent of the table ([Coverage]
    /// SubblockColumnWidth).
    pub sub_width: u32,
    /// Unicode: show the blocks the font has nothing of.
    pub unsupported_blocks: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            options: Options::default(),
            unsupported_langs: true,
            scripts: Sort::default(),
            langs: Sort::default(),
            source: Source::Hyperglot,
            blocks: crate::blocks::default_sort(),
            block_width: BLOCK_WIDTH,
            sub_width: SUB_WIDTH,
            unsupported_blocks: true,
        }
    }
}

/// The width of the Block column of the Unicode list, percent of the table
/// (default, least, most).
pub const BLOCK_WIDTH: u32 = 20;
pub const BLOCK_WIDTH_MIN: u32 = 15;
pub const BLOCK_WIDTH_MAX: u32 = 70;
/// The width of the Subblock column (default; least and most as Block).
pub const SUB_WIDTH: u32 = 25;

/// The yes/no settings of the tab, by number (see `State::flag`).
pub const FLAGS: usize = 9;
pub const HISTORICAL: usize = 0;
pub const CONSTRUCTED: usize = 1;
pub const SECONDARY: usize = 2;
pub const VERIFIED: usize = 3;
pub const PRELIMINARY: usize = 4;
pub const DRAFT: usize = 5;
pub const UNSUPPORTED_LANGS: usize = 6;
pub const ALL_SETS: usize = 7;
pub const UNSUPPORTED_BLOCKS: usize = 8;

impl State {
    fn flags(&mut self) -> [&mut bool; FLAGS] {
        let o = &mut self.options;
        [
            &mut o.historical,
            &mut o.constructed,
            &mut o.secondary,
            &mut o.verified,
            &mut o.preliminary,
            &mut o.draft,
            &mut self.unsupported_langs,
            &mut o.all_sets,
            &mut self.unsupported_blocks,
        ]
    }

    pub fn flag(&self, i: usize) -> bool {
        let mut s = *self;
        s.flags().get(i).is_some_and(|b| **b)
    }

    pub fn set(&mut self, i: usize, v: bool) {
        if let Some(b) = self.flags().into_iter().nth(i) {
            *b = v;
        }
    }

    pub fn flip(&mut self, i: usize) {
        self.set(i, !self.flag(i));
    }
}

/// The characters of a font as a bit set.
pub struct CharSet(Vec<u64>);

impl CharSet {
    pub fn new(chars: impl Iterator<Item = u32>) -> CharSet {
        let mut bits = vec![0u64; 0x110000 / 64];
        for c in chars.filter(|&c| c < 0x110000) {
            bits[c as usize / 64] |= 1 << (c % 64);
        }
        CharSet(bits)
    }

    pub fn has(&self, c: u32) -> bool {
        self.0.get(c as usize / 64).is_some_and(|b| b & (1 << (c % 64)) != 0)
    }
}

/// A set of characters of an orthography, as the panel shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    Base,
    Auxiliary,
    Marks,
    Punctuation,
    Numerals,
    Currency,
}

impl Set {
    pub const ALL: [Set; 6] = [Set::Base, Set::Auxiliary, Set::Marks, Set::Punctuation, Set::Numerals, Set::Currency];

    /// Translation key of the name.
    pub fn key(self) -> &'static str {
        match self {
            Set::Base => "SetBase",
            Set::Auxiliary => "SetAuxiliary",
            Set::Marks => "SetMarks",
            Set::Punctuation => "SetPunctuation",
            Set::Numerals => "SetNumerals",
            Set::Currency => "SetCurrency",
        }
    }
}

impl Orth {
    /// The characters of a set, as the panel shows them: auxiliary marks
    /// that are not base marks go with the auxiliary letters.
    pub fn set(&self, s: Set) -> Vec<u32> {
        match s {
            Set::Base => self.base.clone(),
            Set::Auxiliary => {
                self.auxiliary.iter().chain(self.auxiliary_marks.iter().filter(|m| !self.base_marks.contains(m))).copied().collect()
            }
            Set::Marks => self.base_marks.clone(),
            Set::Punctuation => self.punctuation.clone(),
            Set::Numerals => self.numerals.clone(),
            Set::Currency => self.currency.clone(),
        }
    }

    /// Is the character of the script of the orthography? (Unicode Script
    /// property; see tools/gen_coverage.py.)
    pub fn own(&self, c: u32, in_letters: bool) -> bool {
        if in_letters { !self.shared.contains(&c) } else { self.native.contains(&c) }
    }

    /// Which sets count: the names for "In sets".
    pub fn counted_sets(&self, all_sets: bool) -> Vec<Set> {
        Set::ALL
            .into_iter()
            .filter(|&s| match s {
                Set::Base => true,
                Set::Marks => all_sets && !self.base_marks.is_empty() || !self.required_marks.is_empty(),
                _ => all_sets && !self.set(s).is_empty(),
            })
            .collect()
    }
}

/// The characters an orthography needs under the options, without repeats:
/// (character, of the script itself).
pub fn required(o: &Orth, all_sets: bool) -> Vec<(u32, bool)> {
    let sets: Vec<(&Vec<u32>, bool)> = if all_sets {
        vec![
            (&o.base, true),
            (&o.base_marks, true),
            (&o.auxiliary, true),
            (&o.auxiliary_marks, true),
            (&o.punctuation, false),
            (&o.numerals, false),
            (&o.currency, false),
        ]
    } else {
        vec![(&o.base, true), (&o.required_marks, true)]
    };
    let mut seen = std::collections::HashSet::new();
    let mut v = Vec::new();
    for (set, letters) in sets {
        for &c in set {
            if seen.insert(c) {
                v.push((c, o.own(c, letters)));
            }
        }
    }
    v
}

/// Percent for the progress bar: rounded, but 100 only when complete and 0
/// only when there is nothing.
pub fn percent(have: usize, total: usize) -> u32 {
    match (have, total) {
        (0, _) | (_, 0) => 0,
        (h, t) if h >= t => 100,
        (h, t) => ((h as f64 * 100.0 / t as f64).round() as u32).clamp(1, 99),
    }
}

/// Characters counted for a bar: all of them and those of the script itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub have: usize,
    pub total: usize,
    pub own_have: usize,
    pub own_total: usize,
}

impl Count {
    fn of(need: &[(u32, bool)], font: &CharSet) -> Count {
        let mut n = Count::default();
        for &(c, own) in need {
            let has = font.has(c);
            n.total += 1;
            n.have += has as usize;
            n.own_total += own as usize;
            n.own_have += (own && has) as usize;
        }
        n
    }

    pub fn percent(&self) -> u32 {
        percent(self.have, self.total)
    }

    /// The parts of the bar in percent: own characters, then shared ones.
    pub fn parts(&self) -> (u32, u32) {
        let t = self.total.max(1) as f64;
        parts(self.percent(), self.own_have as f64 / t, (self.have - self.own_have) as f64 / t)
    }

    /// Supported: some character of the script itself is there (shared
    /// characters such as digits or the apostrophe alone do not count).
    pub fn supported(&self) -> bool {
        if self.own_total > 0 { self.own_have > 0 } else { self.have > 0 }
    }
}

/// Split `all` percent into the own and shared parts by their shares (0–1).
/// Together they make `all`; a part that is not 0 is at least 1.
fn parts(all: u32, own: f64, shared: f64) -> (u32, u32) {
    if all == 0 {
        return (0, 0);
    }
    let mut o = if own > 0.0 { ((own * 100.0).round() as u32).clamp(1, all) } else { 0 };
    if shared > 0.0 && o == all && o > 1 {
        o -= 1;
    }
    (o, all - o)
}

/// The bar of a script: the average of the bars of its languages.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Share {
    /// Shares of all the characters: own ones, shared ones (0–1).
    pub own: f64,
    pub shared: f64,
    /// Every language has every character.
    pub full: bool,
    /// Some language is supported (`Count::supported`).
    pub supported: bool,
    /// Some character is there.
    pub any: bool,
}

impl Share {
    fn of(langs: &[LangRow]) -> Share {
        let n = langs.len().max(1) as f64;
        let mut s = Share { full: !langs.is_empty(), ..Share::default() };
        for l in langs {
            let c = &l.count;
            let t = c.total.max(1) as f64;
            s.own += c.own_have as f64 / t / n;
            s.shared += (c.have - c.own_have) as f64 / t / n;
            s.full &= c.have == c.total;
            s.supported |= c.supported();
            s.any |= c.have > 0;
        }
        s
    }

    pub fn percent(&self) -> u32 {
        match (self.any, self.full) {
            (false, _) => 0,
            (_, true) => 100,
            _ => (((self.own + self.shared) * 100.0).round() as u32).clamp(1, 99),
        }
    }

    pub fn parts(&self) -> (u32, u32) {
        parts(self.percent(), self.own, self.shared)
    }
}

/// Result of the shaping checks of a language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shaping {
    /// The orthography has no shaping checks.
    None,
    /// Not checked: characters are missing, or the font is not OpenType.
    Unchecked,
    Passed,
    Failed,
}

/// A language in a script: its best covered orthography.
#[derive(Clone, Debug, PartialEq)]
pub struct LangRow {
    /// Index in `Db::langs`, index in `Lang::orths`.
    pub lang: usize,
    pub orth: usize,
    pub count: Count,
    pub shaping: Shaping,
}

impl LangRow {
    pub fn percent(&self) -> u32 {
        self.count.percent()
    }

    /// Supported by Hyperglot's rule: every character, and shaping passes.
    pub fn covered(&self) -> bool {
        self.count.have == self.count.total && self.shaping != Shaping::Failed
    }
}

#[derive(Clone, Debug)]
pub struct ScriptRow {
    pub name: String,
    pub langs: Vec<LangRow>,
    /// Languages covered.
    pub covered: usize,
    /// The bar: the average of its languages (all of them, hidden or not).
    pub share: Share,
}

impl ScriptRow {
    pub fn percent(&self) -> u32 {
        self.share.percent()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub scripts: Vec<ScriptRow>,
    /// Languages covered in at least one script, of all that count.
    pub covered: usize,
    pub total: usize,
    /// Speakers of the covered languages.
    pub speakers: u64,
    pub scripts_covered: usize,
    /// Languages not covered that have every character in some script but
    /// fail its shaping checks.
    pub failed_shaping: usize,
}

pub fn report(db: &Db, opt: &Options, font: &CharSet, shaper: Option<&dyn Shaper>) -> Report {
    let mut r = Report::default();
    let mut by_script: std::collections::BTreeMap<&str, ScriptRow> = std::collections::BTreeMap::new();
    for (li, l) in db.langs.iter().enumerate().filter(|(_, l)| opt.lang(l)) {
        let mut rows: Vec<(&str, LangRow)> = Vec::new();
        for (oi, o) in l.orths.iter().enumerate().filter(|(_, o)| opt.orth(o)) {
            let count = Count::of(&required(o, opt.all_sets), font);
            let shaping = if !o.shaping_checks(opt.all_sets) {
                Shaping::None
            } else if count.have < count.total {
                Shaping::Unchecked
            } else {
                match shaper {
                    Some(sh) if shaping_problems(o, opt.all_sets, sh, true).is_empty() => Shaping::Passed,
                    Some(_) => Shaping::Failed,
                    None => Shaping::Unchecked,
                }
            };
            let row = LangRow { lang: li, orth: oi, count, shaping };
            let better = |a: &LangRow, b: &LangRow| {
                (a.covered(), a.count.have * b.count.total) > (b.covered(), b.count.have * a.count.total)
            };
            match rows.iter_mut().find(|(s, _)| *s == o.script) {
                // Several orthographies in one script: the better covered one.
                Some((_, old)) if better(&row, old) => *old = row,
                Some(_) => {}
                None => rows.push((&o.script, row)),
            }
        }
        if rows.is_empty() {
            continue;
        }
        r.total += 1;
        if rows.iter().any(|(_, row)| row.covered()) {
            r.covered += 1;
            r.speakers += l.speakers.unwrap_or(0);
        } else if rows.iter().any(|(_, row)| row.count.have == row.count.total && row.shaping == Shaping::Failed) {
            r.failed_shaping += 1;
        }
        for (s, row) in rows {
            let e = by_script.entry(s).or_insert_with(|| ScriptRow { name: s.to_string(), langs: Vec::new(), covered: 0, share: Share::default() });
            e.covered += row.covered() as usize;
            e.langs.push(row);
        }
    }
    r.scripts = by_script
        .into_values()
        .map(|mut s| {
            s.share = Share::of(&s.langs);
            s
        })
        .collect();
    r.scripts_covered = r.scripts.iter().filter(|s| s.covered > 0).count();
    r
}

// ---------------------------------------------------------------------------
// Shaping checks (hyperglot/checks, shaping on, threshold 0.01)

/// A shaped glyph: its number and offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub id: u32,
    pub dx: i32,
    pub dy: i32,
}

/// Text shaping by the font (src/shaping.rs).
pub trait Shaper {
    fn shape(&self, text: &str) -> Rc<Vec<Glyph>>;
    /// The glyph of a character by the character map (not 0).
    fn glyph(&self, c: u32) -> Option<u32>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// Arabic, N'Ko, Syriac letters change their form when joined.
    Joining,
    /// Marks of base + mark clusters are attached.
    Marks,
    /// Devanagari conjuncts form.
    Conjuncts,
    /// Devanagari half forms form.
    HalfForms,
}

impl Check {
    /// Translation key of the name.
    pub fn key(self) -> &'static str {
        match self {
            Check::Joining => "ShapingJoining",
            Check::Marks => "ShapingMarks",
            Check::Conjuncts => "ShapingConjuncts",
            Check::HalfForms => "ShapingHalfForms",
        }
    }
}

/// A failed check and what failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub check: Check,
    pub items: Vec<String>,
}

const ZWJ: char = '\u{200D}';
const VIRAMA: char = '\u{094D}';

impl Orth {
    fn sets(all_sets: bool) -> usize {
        if all_sets { 2 } else { 1 }
    }

    /// Does the orthography have shaping checks?
    pub fn shaping_checks(&self, all_sets: bool) -> bool {
        !self.checks(all_sets).is_empty()
    }

    /// The checks that run, in the order Hyperglot runs them.
    pub fn checks(&self, all_sets: bool) -> Vec<Check> {
        let n = Orth::sets(all_sets);
        let mut v = Vec::new();
        if self.clusters[..n].iter().any(|c| !c.is_empty()) {
            v.push(Check::Marks);
        }
        if self.joining[..n].iter().any(|j| !j.is_empty()) {
            v.push(Check::Joining);
        }
        if !self.conjuncts.is_empty() {
            v.push(Check::Conjuncts);
        }
        if !self.halfforms.is_empty() {
            v.push(Check::HalfForms);
        }
        v
    }
}

fn ids(g: &[Glyph]) -> Vec<u32> {
    g.iter().map(|g| g.id).collect()
}

/// check_joining: the shaping with zero width joiners differs from the one
/// with spaces in every position the joining type allows.
fn joins(sh: &dyn Shaper, t: char, c: char) -> bool {
    let variants = |j: char| -> Vec<String> {
        match t {
            'R' => vec![format!("{j}{c}")],
            'D' => vec![format!("{j}{c}"), format!("{j}{c}{j}"), format!("{c}{j}")],
            'L' => vec![format!("{c}{j}")],
            _ => Vec::new(),
        }
    };
    if sh.shape(&c.to_string()).first().is_none_or(|g| g.id == 0) {
        return false;
    }
    variants(' ').iter().zip(variants(ZWJ)).all(|(plain, joined)| ids(&sh.shape(plain)) != ids(&sh.shape(&joined)))
}

/// check_mark_attachment: every mark of the cluster is moved by GPOS (or
/// the cluster becomes one glyph). `single`: the entry when it is one
/// character. Unlike Hyperglot, a character the font has passes: Hyperglot
/// decomposes it and reorders the marks, so DejaVu Sans failed Vietnamese and
/// Greek with all their letters drawn right (owner's decision, 18.12).
fn attached(sh: &dyn Shaper, seq: &str, marks: &str, single: Option<char>) -> bool {
    if single.is_some_and(|c| sh.glyph(c as u32).is_some()) {
        return true;
    }
    let single = single.is_some();
    let data = sh.shape(seq);
    if data.len() == 1 && (!single || seq.chars().count() == 2) {
        return true;
    }
    let bases: Vec<Option<u32>> = seq.chars().filter(|c| !marks.contains(*c)).map(|c| sh.glyph(c as u32)).collect();
    let marks: Vec<Option<u32>> = marks.chars().map(|c| sh.glyph(c as u32)).collect();
    data.iter().all(|g| g.id != 0 && (bases.contains(&Some(g.id)) || !marks.contains(&Some(g.id)) || g.dx != 0 || g.dy != 0))
}

/// check_brahmi_conjuncts: no missing glyph or dotted circle, and the virama
/// goes away (or stays after ZWNJ).
fn conjunct(sh: &dyn Shaper, s: &str) -> bool {
    let data = sh.shape(s);
    let dotted = sh.glyph(0x25CC);
    if data.iter().any(|g| g.id == 0 || Some(g.id) == dotted) {
        return false;
    }
    if !s.contains(VIRAMA) || s.starts_with(VIRAMA) || s.ends_with(VIRAMA) {
        return true;
    }
    let Some(v) = sh.glyph(VIRAMA as u32) else { return false };
    let consumed = s.contains("\u{94D}\u{200D}");
    let remains = !consumed && s.contains("\u{94D}\u{200C}");
    let has = data.iter().any(|g| g.id == v);
    if remains { has } else { !has }
}

/// check_brahmi_halfforms: consonant + virama + ZWJ loses the virama.
fn halfform(sh: &dyn Shaper, s: &str) -> bool {
    let Some(v) = sh.glyph(VIRAMA as u32) else { return false };
    !sh.shape(&format!("{s}{ZWJ}")).iter().any(|g| g.id == v)
}

/// The shaping checks that fail; `first` = stop at the first failure.
pub fn shaping_problems(o: &Orth, all_sets: bool, sh: &dyn Shaper, first: bool) -> Vec<Problem> {
    let n = Orth::sets(all_sets);
    let mut out = Vec::new();
    for check in o.checks(all_sets) {
        let mut items: Vec<String> = Vec::new();
        let mut fail = |s: String| {
            if !items.contains(&s) {
                items.push(s);
            }
            !first
        };
        match check {
            Check::Marks => {
                for (seq, marks, single) in o.clusters[..n].iter().flatten() {
                    if !attached(sh, seq, marks, *single) && !fail(single.map_or(seq.clone(), String::from)) {
                        break;
                    }
                }
            }
            Check::Joining => {
                for &(t, c) in o.joining[..n].iter().flatten() {
                    if !joins(sh, t, c) && !fail(c.to_string()) {
                        break;
                    }
                }
            }
            Check::Conjuncts => {
                for c in &o.conjuncts {
                    if !conjunct(sh, c) && !fail(c.clone()) {
                        break;
                    }
                }
            }
            Check::HalfForms => {
                for c in &o.halfforms {
                    if !halfform(sh, c) && !fail(c.clone()) {
                        break;
                    }
                }
            }
        }
        if !items.is_empty() {
            out.push(Problem { check, items });
            if first {
                break;
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Sorting

/// Sort columns of both lists: the name, the coverage, the number (languages
/// of a script, speakers of a language).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Name,
    Coverage,
    Count,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// ↓: names from A, numbers from the largest.
    Down,
    Up,
}

impl Dir {
    fn flip(self) -> Dir {
        if self == Dir::Down { Dir::Up } else { Dir::Down }
    }
}

/// Coverage sorts first when it is on; then the name or the number (one of
/// them is always on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub coverage: Option<Dir>,
    pub by_count: bool,
    pub dir: Dir,
}

impl Default for Sort {
    fn default() -> Sort {
        Sort { coverage: Some(Dir::Down), by_count: false, dir: Dir::Down }
    }
}

impl Sort {
    /// A click on a column head.
    pub fn click(&mut self, c: Column) {
        match c {
            Column::Coverage => {
                self.coverage = match self.coverage {
                    None => Some(Dir::Down),
                    Some(Dir::Down) => Some(Dir::Up),
                    Some(Dir::Up) => None,
                }
            }
            _ if self.by_count == (c == Column::Count) => self.dir = self.dir.flip(),
            _ => {
                self.by_count = c == Column::Count;
                self.dir = Dir::Down;
            }
        }
    }

    /// The arrow of a column head.
    pub fn arrow(&self, c: Column) -> Option<Dir> {
        match c {
            Column::Coverage => self.coverage,
            c => (self.by_count == (c == Column::Count)).then_some(self.dir),
        }
    }

    /// For the ini file: "coverage-down,name-up".
    pub fn to_text(self) -> String {
        let d = |d: Dir| if d == Dir::Down { "down" } else { "up" };
        let second = format!("{}-{}", if self.by_count { "count" } else { "name" }, d(self.dir));
        match self.coverage {
            Some(c) => format!("coverage-{},{second}", d(c)),
            None => second,
        }
    }

    pub fn parse(s: &str) -> Option<Sort> {
        let mut out = Sort { coverage: None, ..Sort::default() };
        for part in s.split(',') {
            let (col, dir) = part.trim().split_once('-')?;
            let dir = match dir {
                "down" => Dir::Down,
                "up" => Dir::Up,
                _ => return None,
            };
            match col {
                "coverage" => out.coverage = Some(dir),
                "name" | "count" => (out.by_count, out.dir) = (col == "count", dir),
                _ => return None,
            }
        }
        Some(out)
    }

    fn compare(&self, a: &Key, b: &Key) -> Ordering {
        let by = |d: Dir, down: Ordering| if d == Dir::Down { down } else { down.reverse() };
        let name = a.0.cmp(&b.0);
        let cover = b.1.cmp(&a.1);
        let first = self.coverage.map_or(Ordering::Equal, |d| by(d, cover));
        let second = if self.by_count { by(self.dir, b.2.cmp(&a.2)) } else { by(self.dir, name) };
        // Equal numbers: the better covered first, then by name.
        first.then(second).then(cover).then(name)
    }
}

/// Name (lower case), percent, number.
type Key = (String, u32, u64);

pub fn sort_scripts(rows: &mut [ScriptRow], sort: &Sort) {
    rows.sort_by(|a, b| {
        let key = |s: &ScriptRow| (s.name.to_lowercase(), s.percent(), s.langs.len() as u64);
        sort.compare(&key(a), &key(b))
    });
}

pub fn sort_langs(db: &Db, rows: &mut [LangRow], sort: &Sort) {
    rows.sort_by_cached_key(|r| db.langs[r.lang].name.to_lowercase());
    rows.sort_by(|a, b| {
        let key = |r: &LangRow| (db.langs[r.lang].name.to_lowercase(), r.percent(), db.langs[r.lang].speakers.unwrap_or(0));
        sort.compare(&key(a), &key(b))
    });
}

// ---------------------------------------------------------------------------
// Filter

/// Scripts to show for the filter text: (script, whether the filter opens
/// it). A script found by its name keeps all its languages; otherwise the
/// languages found by name, autonym or ISO code stay. Without
/// `unsupported_langs` the languages without a single character of their own
/// script go, and so the scripts with only such languages.
pub fn filter(db: &Db, scripts: &[ScriptRow], query: &str, unsupported_langs: bool) -> Vec<(ScriptRow, bool)> {
    let query = query.trim();
    let lang_score = |r: &LangRow| {
        let l = &db.langs[r.lang];
        if l.iso.eq_ignore_ascii_case(query) {
            return Some(0);
        }
        [&l.name, &l.autonym, &db.langs[r.lang].orths[r.orth].autonym].into_iter().filter_map(|s| crate::fuzzy::score(s, query)).min()
    };
    // Scattered letters count only when nothing matches better: in 800 names
    // they match far too much.
    let limit = if query.is_empty() {
        0
    } else {
        let names = scripts.iter().filter_map(|s| crate::fuzzy::score(&s.name, query));
        let best = scripts.iter().flat_map(|s| &s.langs).filter_map(lang_score).chain(names).min().unwrap_or(0);
        best.max(1)
    };
    let mut out = Vec::new();
    for s in scripts {
        let mut langs: Vec<LangRow> = s.langs.iter().filter(|r| unsupported_langs || r.count.supported()).cloned().collect();
        let mut open = false;
        if !query.is_empty() && crate::fuzzy::score(&s.name, query).is_none_or(|v| v > limit) {
            langs.retain(|r| lang_score(r).is_some_and(|v| v <= limit));
            open = true;
        }
        if !langs.is_empty() {
            out.push((ScriptRow { name: s.name.clone(), langs, covered: s.covered, share: s.share }, open));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Numbers as text

/// The thousands separator and the decimal sign ([Preferences]
/// NumberFormat, set by the window from Windows); empty: "," and ".".
static NUMBER_FORMAT: std::sync::Mutex<(String, String)> = std::sync::Mutex::new((String::new(), String::new()));

pub fn set_number_format(thousands: &str, decimal: &str) {
    if let Ok(mut f) = NUMBER_FORMAT.lock() {
        *f = (thousands.to_string(), decimal.to_string());
    }
}

fn number_format() -> (String, String) {
    let (t, d) = NUMBER_FORMAT.lock().map(|f| f.clone()).unwrap_or_default();
    (if t.is_empty() { ",".into() } else { t }, if d.is_empty() { ".".into() } else { d })
}

/// A number with decimals ("1.5") with the decimal sign of the number format.
pub fn decimal_text(s: &str) -> String {
    let (_, d) = number_format();
    if d == "." { s.to_string() } else { s.replace('.', &d) }
}

/// "150,000,000" (the separator of the number format).
pub fn grouped(n: u64) -> String {
    let sep = number_format().0;
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push_str(&sep);
        }
        out.push(c);
    }
    out
}

/// "5.21 billion", "34 million", "8,400".
pub fn round_number(n: u64) -> String {
    let f = n as f64;
    if n >= 1_000_000_000 {
        decimal_text(&format!("{:.2} billion", f / 1e9))
    } else if n >= 10_000_000 {
        format!("{:.0} million", f / 1e6)
    } else if n >= 1_000_000 {
        decimal_text(&format!("{:.1} million", f / 1e6))
    } else {
        grouped(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEJAVU: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";

    fn font_chars(path: &str) -> Option<CharSet> {
        use read_fonts::TableProvider;
        let data = std::fs::read(path).ok()?;
        let font = read_fonts::FontRef::from_index(&data, 0).ok()?;
        let cmap = font.cmap().ok()?;
        Some(CharSet::new((0..0x110000u32).filter(|&c| cmap.map_codepoint(c).is_some_and(|g| g.to_u32() != 0))))
    }

    #[test]
    fn data_loads() {
        let d = db();
        assert_eq!(d.version, "0.8.2");
        assert_eq!(d.langs.len(), 800);
        let rus = d.langs.iter().find(|l| l.iso == "rus").unwrap();
        assert_eq!((rus.name.as_str(), rus.speakers, rus.validity), ("Russian", Some(150_000_000), Validity::Verified));
        assert_eq!(rus.orths[0].base.len(), 66);
        assert!(rus.orths[0].requirements.iter().any(|(c, t)| c.contains('\u{306}') && t.contains("breve")));
        let srp = d.langs.iter().find(|l| l.iso == "srp").unwrap();
        assert_eq!(srp.orths[0].group, ["Cyrillic", "Latin"]);
        // Hangul syllables are one range.
        assert_eq!(d.langs.iter().find(|l| l.iso == "kor").unwrap().orths.iter().map(|o| o.base.len()).max(), Some(11172));
    }

    #[test]
    fn same_as_hyperglot() {
        // Numbers of hyperglot 0.8.2: Checker.get_supported_languages(
        // shaping=False) on the character map of DejaVu Sans.
        let Some(f) = font_chars(DEJAVU) else { return };
        let covered = |o: &Options| -> Vec<(String, usize)> {
            report(db(), o, &f, None).scripts.into_iter().filter(|s| s.covered > 0).map(|s| (s.name, s.covered)).collect()
        };
        let base = covered(&Options::default());
        let want = [
            ("Arabic", 35),
            ("Armenian", 2),
            ("Cree", 1),
            ("Cyrillic", 91),
            ("Greek", 3),
            ("Hebrew", 5),
            ("Inuktitut Syllabics", 1),
            ("Lao", 1),
            ("Latin", 551),
            ("Ojibwe Syllabics", 1),
        ];
        for (s, n) in want {
            assert!(base.contains(&(s.to_string(), n)), "{s} {n}: {base:?}");
        }
    }

    #[test]
    fn groups_need_every_script() {
        // Serbian letters in Cyrillic only: not covered, about a half.
        let srp = db().langs.iter().position(|l| l.iso == "srp").unwrap();
        let cyr: Vec<u32> = "АБВГДЕЖЗИКЛМНОПРСТУФХЦЧШЂЈЉЊЋЏабвгдежзиклмнопрстуфхцчшђјљњћџ\u{301}".chars().map(|c| c as u32).collect();
        let r = report(db(), &Options::default(), &CharSet::new(cyr.into_iter()), None);
        let row = r.scripts.iter().find(|s| s.name == "Cyrillic").unwrap().langs.iter().find(|l| l.lang == srp).unwrap().clone();
        assert!(!row.covered() && (40..70).contains(&row.percent()), "{row:?}");
    }

    #[test]
    fn shaping_checks() {
        // hyperglot 0.8.2 FontChecker.get_supported_languages(shaping=True,
        // shaping_threshold=0.01) on DejaVu Sans, but letters the font has
        // pass the mark check: Greek (ell) and Latin (soy, vie) gain.
        let (Some(f), Ok(data)) = (font_chars(DEJAVU), std::fs::read(DEJAVU)) else { return };
        let sh = crate::shaping::FontShaper::new(data, 0).unwrap();
        let r = report(db(), &Options::default(), &f, Some(&sh));
        let got: Vec<(String, usize)> = r.scripts.iter().filter(|s| s.covered > 0).map(|s| (s.name.clone(), s.covered)).collect();
        for (s, n) in [("Arabic", 35), ("Cyrillic", 88), ("Greek", 2), ("Hebrew", 2), ("Latin", 536)] {
            assert!(got.contains(&(s.to_string(), n)), "{s} {n}: {got:?}");
        }
        let row = |script: &str, iso: &str| {
            let s = r.scripts.iter().find(|s| s.name == script).unwrap();
            s.langs.iter().find(|l| db().langs[l.lang].iso == iso).unwrap().clone()
        };
        assert_eq!(row("Greek", "ell").shaping, Shaping::Passed);
        // Hebrew: every character, but the points are not attached.
        let heb = r.scripts.iter().find(|s| s.name == "Hebrew").unwrap();
        let failed = heb.langs.iter().find(|l| l.shaping == Shaping::Failed && l.count.have == l.count.total).unwrap();
        assert!(!failed.covered());
        let o = &db().langs[failed.lang].orths[failed.orth];
        assert_eq!(shaping_problems(o, false, &sh, false)[0].check, Check::Marks);
        assert!(r.failed_shaping >= 1);
        // Arabic letters join.
        let arb = db().langs.iter().find(|l| l.iso == "arb").unwrap();
        assert!(shaping_problems(&arb.orths[0], false, &sh, false).is_empty());
        assert!(arb.orths[0].checks(false).contains(&Check::Joining));
    }

    #[test]
    fn own_and_shared() {
        // Assamese: the apostrophe U+02BC of the base set is shared, the
        // Bengali digits of the numerals are its own.
        let asm = db().langs.iter().find(|l| l.iso == "asm").unwrap();
        let o = &asm.orths[0];
        let base = required(o, false);
        assert!(base.contains(&(0x2BC, false)) && base.contains(&(0x995, true)));
        let all = required(o, true);
        assert!(all.contains(&(0x9E6, true)) && all.contains(&(0x30, false)) && all.contains(&(0x2E, false)));
        // Its virama is a mark the base letters need.
        assert_eq!(o.counted_sets(false), [Set::Base, Set::Marks]);
        assert_eq!(o.counted_sets(true).len(), 6);
        // The bar: own characters, then shared ones; a part with characters shows.
        let c = Count { have: 3, total: 200, own_have: 0, own_total: 150 };
        assert_eq!((c.percent(), c.parts(), c.supported()), (2, (0, 2), false));
        let c = Count { have: 199, total: 200, own_have: 150, own_total: 150 };
        assert_eq!((c.percent(), c.parts(), c.supported()), (99, (75, 24), true));
        let c = Count { have: 100, total: 100, own_have: 99, own_total: 99 };
        assert_eq!(c.parts(), (99, 1));
        // Contributors and sources.
        assert!(!asm.contributors.is_empty() && asm.sources.iter().any(|s| s.contains("Wikipedia") && !s.contains('*')));
    }

    #[test]
    fn script_bar_counts_characters() {
        // Issues of 0.3.0: a script was 0 % while its languages had characters.
        let f = CharSet::new([0x2BC].into_iter().chain(0x20..0x7F).chain(0x400..0x500));
        for all_sets in [false, true] {
            let r = report(db(), &Options { all_sets, ..Options::default() }, &f, None);
            for s in &r.scripts {
                let any = s.langs.iter().any(|l| l.count.have > 0);
                assert_eq!(s.percent() > 0, any, "{} {all_sets}", s.name);
            }
            let cyr = r.scripts.iter().find(|s| s.name == "Cyrillic").unwrap();
            assert!(cyr.percent() > 50 && cyr.covered < cyr.langs.len(), "{:?}", cyr.share);
        }
    }

    fn script(name: &str, covered: usize, total: usize) -> ScriptRow {
        let row = |i| {
            let have = (i < covered) as usize;
            LangRow { lang: i, orth: 0, count: Count { have, total: 1, own_have: have, own_total: 1 }, shaping: Shaping::None }
        };
        let langs: Vec<LangRow> = (0..total).map(row).collect();
        ScriptRow { name: name.into(), covered, share: Share::of(&langs), langs }
    }

    #[test]
    fn script_sorting() {
        // The four examples of the specification.
        let mut rows: Vec<ScriptRow> = [
            ("Cyrillic", 53, 93),
            ("Arabic", 0, 50),
            ("Chinese", 0, 7),
            ("Devanagari", 15, 16),
            ("Egyptian", 0, 1),
            ("Georgian", 0, 4),
            ("Greek", 3, 4),
            ("Gujarati", 2, 2),
            ("Hebrew", 0, 5),
            ("Latin", 381, 568),
        ]
        .iter()
        .map(|&(n, c, t)| script(n, c, t))
        .collect();
        let mut order = |s: &Sort| {
            sort_scripts(&mut rows, s);
            rows.iter().map(|r| r.name[..2].to_string()).collect::<Vec<_>>().join(" ")
        };
        let mut s = Sort::default();
        assert_eq!(order(&s), "Gu De Gr La Cy Ar Ch Eg Ge He");
        s.click(Column::Count);
        assert_eq!(order(&s), "Gu De Gr La Cy Ar Ch He Ge Eg");
        s.click(Column::Coverage); // up
        assert_eq!(order(&s), "Ar Ch He Ge Eg Cy La Gr De Gu");
        s.click(Column::Coverage); // off
        assert_eq!(order(&s), "La Cy Ar De Ch He Gr Ge Gu Eg");
        s.click(Column::Name);
        assert_eq!(order(&s), "Ar Ch Cy De Eg Ge Gr Gu He La");
        s.click(Column::Name);
        assert_eq!(order(&s), "La He Gu Gr Ge Eg De Cy Ch Ar");
        assert_eq!(s.to_text(), "name-up");
        for t in ["name-up", "coverage-down,count-up", "coverage-up,name-down"] {
            assert_eq!(Sort::parse(t).unwrap().to_text(), t);
        }
        assert_eq!(Sort::parse("x"), None);
        assert_eq!((percent(381, 568), percent(15, 16), percent(999, 1000), percent(1, 900), percent(0, 4)), (67, 94, 99, 1, 0));
    }

    #[test]
    fn filtering() {
        let f = CharSet::new((0x20..0x250).chain([0x2BC]));
        let r = report(db(), &Options::default(), &f, None);
        let names = |q: &str, unc: bool| filter(db(), &r.scripts, q, unc);
        assert_eq!(names("", true).len(), r.scripts.len());
        // Only Latin letters: other scripts have nothing of their own.
        assert!(names("", false).iter().all(|(s, _)| s.langs.iter().all(|l| l.count.supported())));
        let scripts = filter(db(), &r.scripts, "", false);
        assert!(scripts.iter().any(|(s, _)| s.name == "Latin") && !scripts.iter().any(|(s, _)| s.name == "Bengali"));
        // Bengali still shows the apostrophe U+02BC of Assamese: shared, 1 %.
        let beng = r.scripts.iter().find(|s| s.name == "Bengali").unwrap();
        assert!(beng.percent() > 0 && beng.share.own == 0.0 && !beng.share.supported, "{:?}", beng.share);
        assert_eq!(beng.share.parts(), (0, 1));
        // A script by its name: closed, with all languages.
        let cyr = names("cyril", true);
        assert_eq!((cyr.len(), cyr[0].0.name.as_str(), cyr[0].1), (1, "Cyrillic", false));
        assert!(cyr[0].0.langs.len() > 80);
        // A language by its name, ISO code, autonym: its script opens.
        for q in ["russian", "rus", "Русск"] {
            let v = names(q, true);
            assert!(v.iter().any(|(s, open)| *open && s.langs.iter().any(|l| db().langs[l.lang].iso == "rus")), "{q}");
            assert!(v.iter().map(|(s, _)| s.langs.len()).sum::<usize>() < 12, "{q}");
        }
        assert!(names("qqqqq", true).is_empty());
    }

    #[test]
    fn numbers() {
        assert_eq!(grouped(150_000_000), "150,000,000");
        assert_eq!(grouped(950), "950");
        assert_eq!(round_number(5_214_000_000), "5.21 billion");
        assert_eq!(round_number(34_400_000), "34 million");
        assert_eq!(round_number(8_400), "8,400");
    }
}
