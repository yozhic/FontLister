//! Dev tool: draw one character as text art. cargo run --example glyph -- <file> <char> [px]
fn main() {
    let mut a = std::env::args().skip(1);
    let path = a.next().unwrap();
    let c = a.next().unwrap().chars().next().unwrap();
    let px: u32 = a.next().and_then(|s| s.parse().ok()).unwrap_or(24);
    let f = fontlister::font::load(std::path::Path::new(&path)).unwrap();
    let mut g = fontlister::render::Glyphs::of(&f, 0);
    println!("glyphs {} cmap {} unencoded {} metrics {:?} no_images {:?}", g.num_glyphs, g.cmap.len(), g.unencoded.len(), g.metrics, g.no_images);
    let Some(gid) = g.gid(c as u32) else { println!("no glyph"); return };
    println!("gid {gid} name {:?}", g.glyph_name(gid));
    let b = g.render(gid, px).unwrap();
    println!("w {} h {} left {} top {} adv {}", b.w, b.h, b.left, b.top, b.advance);
    for y in 0..b.h {
        println!("{}", (0..b.w).map(|x| if b.alpha[y * b.w + x] > 127 { '#' } else if b.alpha[y * b.w + x] > 30 { '+' } else { '.' }).collect::<String>());
    }
}
