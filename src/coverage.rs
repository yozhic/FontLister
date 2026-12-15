//! Language coverage of a font by the Hyperglot database (data/coverage.z,
//! built by tools/gen_coverage.py; Apache License 2.0, Rosetta Type). The
//! check is Hyperglot's own coverage check: every required character of an
//! orthography is in the character map. Shaping is not checked.
//! Platform independent, covered by tests.

use std::cmp::Ordering;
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
}

#[derive(Debug)]
pub struct Lang {
    pub iso: String,
    pub name: String,
    pub autonym: String,
    pub speakers: Option<u64>,
    pub status: LangStatus,
    pub validity: Validity,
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

fn parse(text: &str) -> Db {
    let mut db = Db { version: String::new(), langs: Vec::new() };
    for line in text.split('\n') {
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "V" if f.len() > 1 => db.version = f[1].to_string(),
            "L" if f.len() >= 7 => db.langs.push(Lang {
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
                orths: Vec::new(),
            }),
            "O" if f.len() >= 16 => {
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
                });
            }
            _ => {}
        }
    }
    db
}

/// What counts: the switches of the tool bar and the [Coverage] ini keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub historical: bool,
    pub constructed: bool,
    pub secondary: bool,
    /// Only the base characters, as Hyperglot does by default; else also
    /// auxiliary, all marks, punctuation, numerals and currency.
    pub letters_only: bool,
    pub draft: bool,
    pub preliminary: bool,
    pub verified: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { historical: false, constructed: false, secondary: false, letters_only: true, draft: true, preliminary: true, verified: true }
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

/// What the tab keeps between sessions ([Cache]) and reads from [Coverage].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub options: Options,
    /// Show the languages with 0 %.
    pub uncovered: bool,
    pub scripts: Sort,
    pub langs: Sort,
}

impl Default for State {
    fn default() -> State {
        State { options: Options::default(), uncovered: true, scripts: Sort::default(), langs: Sort::default() }
    }
}

impl State {
    pub fn switch(&self, i: usize) -> bool {
        let o = &self.options;
        [o.historical, o.constructed, o.secondary, self.uncovered, o.letters_only][i]
    }

    pub fn flip(&mut self, i: usize) {
        let o = &mut self.options;
        let v = [&mut o.historical, &mut o.constructed, &mut o.secondary, &mut self.uncovered, &mut o.letters_only];
        if let Some(b) = v.into_iter().nth(i) {
            *b = !*b;
        }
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

/// The characters an orthography needs under the options, without repeats.
pub fn required(o: &Orth, letters_only: bool) -> Vec<u32> {
    let sets: Vec<&Vec<u32>> = if letters_only {
        vec![&o.base, &o.required_marks]
    } else {
        vec![&o.base, &o.base_marks, &o.auxiliary, &o.auxiliary_marks, &o.punctuation, &o.numerals, &o.currency]
    };
    let mut v: Vec<u32> = sets.into_iter().flatten().copied().collect();
    let mut seen = std::collections::HashSet::new();
    v.retain(|c| seen.insert(*c));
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

/// A language in a script: its best covered orthography.
#[derive(Clone, Debug, PartialEq)]
pub struct LangRow {
    /// Index in `Db::langs`, index in `Lang::orths`.
    pub lang: usize,
    pub orth: usize,
    pub have: usize,
    pub total: usize,
}

impl LangRow {
    pub fn percent(&self) -> u32 {
        percent(self.have, self.total)
    }

    pub fn covered(&self) -> bool {
        self.have == self.total
    }
}

#[derive(Clone, Debug)]
pub struct ScriptRow {
    pub name: String,
    pub langs: Vec<LangRow>,
    pub covered: usize,
}

impl ScriptRow {
    pub fn percent(&self) -> u32 {
        percent(self.covered, self.langs.len())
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
}

pub fn report(db: &Db, opt: &Options, font: &CharSet) -> Report {
    let mut r = Report::default();
    let mut by_script: std::collections::BTreeMap<&str, ScriptRow> = std::collections::BTreeMap::new();
    for (li, l) in db.langs.iter().enumerate().filter(|(_, l)| opt.lang(l)) {
        let mut rows: Vec<(&str, LangRow)> = Vec::new();
        for (oi, o) in l.orths.iter().enumerate().filter(|(_, o)| opt.orth(o)) {
            let need = required(o, opt.letters_only);
            let row = LangRow { lang: li, orth: oi, have: need.iter().filter(|&&c| font.has(c)).count(), total: need.len() };
            match rows.iter_mut().find(|(s, _)| *s == o.script) {
                // Several orthographies in one script: the better covered one.
                Some((_, old)) if row.have * old.total > old.have * row.total => *old = row,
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
        }
        for (s, row) in rows {
            let e = by_script.entry(s).or_insert_with(|| ScriptRow { name: s.to_string(), langs: Vec::new(), covered: 0 });
            e.covered += row.covered() as usize;
            e.langs.push(row);
        }
    }
    r.scripts = by_script.into_values().collect();
    r.scripts_covered = r.scripts.iter().filter(|s| s.covered > 0).count();
    r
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
/// languages found by name, autonym or ISO code stay. `uncovered` = false
/// leaves out languages with 0 %.
pub fn filter(db: &Db, scripts: &[ScriptRow], query: &str, uncovered: bool) -> Vec<(ScriptRow, bool)> {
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
        let mut langs: Vec<LangRow> = s.langs.iter().filter(|r| uncovered || r.have > 0).cloned().collect();
        let mut open = false;
        if !query.is_empty() && crate::fuzzy::score(&s.name, query).is_none_or(|v| v > limit) {
            langs.retain(|r| lang_score(r).is_some_and(|v| v <= limit));
            open = true;
        }
        if !langs.is_empty() {
            out.push((ScriptRow { name: s.name.clone(), langs, covered: s.covered }, open));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Numbers as text

/// "150,000,000".
pub fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "5.21 billion", "34 million", "8,400".
pub fn round_number(n: u64) -> String {
    let f = n as f64;
    if n >= 1_000_000_000 {
        format!("{:.2} billion", f / 1e9)
    } else if n >= 10_000_000 {
        format!("{:.0} million", f / 1e6)
    } else if n >= 1_000_000 {
        format!("{:.1} million", f / 1e6)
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
            report(db(), o, &f).scripts.into_iter().filter(|s| s.covered > 0).map(|s| (s.name, s.covered)).collect()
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
        let r = report(db(), &Options::default(), &CharSet::new(cyr.into_iter()));
        let row = r.scripts.iter().find(|s| s.name == "Cyrillic").unwrap().langs.iter().find(|l| l.lang == srp).unwrap().clone();
        assert!(!row.covered() && (40..70).contains(&row.percent()), "{row:?}");
    }

    fn script(name: &str, covered: usize, total: usize) -> ScriptRow {
        ScriptRow { name: name.into(), covered, langs: (0..total).map(|i| LangRow { lang: i, orth: 0, have: 0, total: 1 }).collect() }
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
        let f = CharSet::new(0x20..0x250);
        let r = report(db(), &Options::default(), &f);
        let names = |q: &str, unc: bool| filter(db(), &r.scripts, q, unc);
        assert_eq!(names("", true).len(), r.scripts.len());
        // Only Latin letters: other scripts have nothing at 0 %.
        assert!(names("", false).iter().all(|(s, _)| s.langs.iter().all(|l| l.have > 0)));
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
