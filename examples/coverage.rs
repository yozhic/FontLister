//! Languages a font covers, by script (compare with Hyperglot):
//! cargo run --example coverage -- <font> [base|full] [s][h][c][n]
//! (secondary, historical, constructed, n = no shaping checks)
use fontlister::coverage::{CharSet, Options, Shaper, db, report};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let path = std::path::Path::new(&a[1]);
    let f = fontlister::font::load(path).unwrap();
    let g = fontlister::render::Glyphs::of(&f, 0);
    let flags = a.get(3).cloned().unwrap_or_default();
    let opt = Options {
        all_sets: a.get(2).is_some_and(|m| m == "full"),
        secondary: flags.contains('s'),
        historical: flags.contains('h'),
        constructed: flags.contains('c'),
        ..Options::default()
    };
    let shaper = if flags.contains('n') { None } else { fontlister::shaping::FontShaper::new(std::fs::read(path).unwrap(), 0) };
    let t = std::time::Instant::now();
    let r = report(db(), &opt, &CharSet::new(g.cmap.iter().map(|c| c.0)), shaper.as_ref().map(|s| s as &dyn Shaper));
    eprintln!("{}/{} languages, {} scripts, {} speakers, {:?}", r.covered, r.total, r.scripts_covered, r.speakers, t.elapsed());
    for s in &r.scripts {
        let mut isos: Vec<&str> = s.langs.iter().filter(|l| l.covered()).map(|l| db().langs[l.lang].iso.as_str()).collect();
        isos.sort();
        if a.get(4).is_some_and(|v| v == "bars") {
            eprintln!("{:24} {:3}% parts {:?}", s.name, s.percent(), s.share.parts());
        }
        if !isos.is_empty() {
            println!("{} {} {}", s.name, isos.len(), isos.join(","));
        }
    }
}
