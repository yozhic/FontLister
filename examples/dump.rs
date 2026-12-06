//! Print the Info tab of a font as text: cargo run --example dump -- <file> [face]
fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("usage: dump <font file> [face number, 1-based]");
    let face: usize = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    match fontlister::font::load(std::path::Path::new(&path)) {
        Ok(f) => {
            println!("kind: {:?}, faces: {}", f.kind, f.face_count());
            print!("{}", f.info(face.saturating_sub(1)).to_text());
        }
        Err(e) => eprintln!("error: {e}"),
    }
}
