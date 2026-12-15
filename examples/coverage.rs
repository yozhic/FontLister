//! Languages a font covers, by script (compare with Hyperglot):
//! cargo run --example coverage -- <font> [base|full] [s][h][c] (secondary, historical, constructed)
use fontlister::coverage::{CharSet, Options, db, report};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = fontlister::font::load(std::path::Path::new(&a[1])).unwrap();
    let g = fontlister::render::Glyphs::of(&f, 0);
    let flags = a.get(3).cloned().unwrap_or_default();
    let opt = Options {
        letters_only: a.get(2).is_none_or(|m| m != "full"),
        secondary: flags.contains('s'),
        historical: flags.contains('h'),
        constructed: flags.contains('c'),
        ..Options::default()
    };
    let t = std::time::Instant::now();
    let r = report(db(), &opt, &CharSet::new(g.cmap.iter().map(|c| c.0)));
    eprintln!("{}/{} languages, {} scripts, {} speakers, {:?}", r.covered, r.total, r.scripts_covered, r.speakers, t.elapsed());
    for s in r.scripts.iter().filter(|s| s.covered > 0) {
        let mut isos: Vec<&str> = s.langs.iter().filter(|l| l.covered()).map(|l| db().langs[l.lang].iso.as_str()).collect();
        isos.sort();
        println!("{} {} {}", s.name, isos.len(), isos.join(","));
    }
}
