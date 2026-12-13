//! Draw characters of a font into a PNG sheet (as the Glyphs tab draws
//! them: colour glyphs, outlines), with the baseline marked.
//! cargo run --example sheet -- <font> <out.png> <chars> [px]

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn png(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(h * (w * 3 + 1));
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * w * 3..(y + 1) * w * 3]);
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |tag: &[u8], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let mut c = tag.to_vec();
        c.extend_from_slice(data);
        out.extend_from_slice(&c);
        out.extend(crc32(&c).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend((w as u32).to_be_bytes());
    ihdr.extend((h as u32).to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6));
    chunk(b"IEND", &[]);
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let font = fontlister::font::load(std::path::Path::new(&args[1])).unwrap();
    let mut g = fontlister::render::Glyphs::of(&font, 0);
    let px: u32 = args.get(4).and_then(|v| v.parse().ok()).unwrap_or(64);
    let chars: Vec<char> = args[3].chars().collect();
    let cell = px as usize * 3 / 2;
    let (w, h) = (cell * chars.len().max(1), cell);
    let mut rgb = vec![255u8; w * h * 3];
    let base = cell * 3 / 4;
    for x in 0..w {
        let i = (base * w + x) * 3;
        rgb[i..i + 3].copy_from_slice(&[200, 200, 255]);
    }
    for (n, ch) in chars.iter().enumerate() {
        let Some(gid) = g.gid(*ch as u32) else { continue };
        let Some(bm) = g.render(gid, px) else { continue };
        let pen = n * cell + cell / 2 - bm.advance.max(0) as usize / 2;
        for y in 0..bm.h {
            for x in 0..bm.w {
                let (dx, dy) = (pen as i32 + bm.left + x as i32, base as i32 - bm.top + y as i32);
                if dx < 0 || dy < 0 || dx as usize >= w || dy as usize >= h {
                    continue;
                }
                let o = (dy as usize * w + dx as usize) * 3;
                let (b, gr, r, a) = if bm.bgra.is_empty() {
                    (0, 0, 0, bm.alpha[y * bm.w + x])
                } else {
                    let p = &bm.bgra[(y * bm.w + x) * 4..][..4];
                    (p[0], p[1], p[2], p[3])
                };
                // Premultiplied colour over the background.
                let over = |src: u8, dst: u8| (src as u32 + dst as u32 * (255 - a as u32) / 255).min(255) as u8;
                let pm = |c: u8| if bm.bgra.is_empty() { (c as u32 * a as u32 / 255) as u8 } else { c };
                rgb[o] = over(pm(r), rgb[o]);
                rgb[o + 1] = over(pm(gr), rgb[o + 1]);
                rgb[o + 2] = over(pm(b), rgb[o + 2]);
            }
        }
    }
    std::fs::write(&args[2], png(w, h, &rgb)).unwrap();
}
