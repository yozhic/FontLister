//! 2D tile packing for narrow tables on the Info tab (horizontal rows and
//! skyline packing). Platform independent, covered by tests.

/// A tile placed at `(x, y)` relative to the packing region origin `(0, 0)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Original index of the tile in the input slice.
    pub index: usize,
    pub x: i32,
    pub y: i32,
}

/// Place `(width, height)` tiles left-to-right in horizontal rows of width `max_w`
/// with horizontal spacing `gap`. Returns placements and total height.
pub fn pack_rows(sizes: &[(i32, i32)], max_w: i32, gap: i32) -> (Vec<Placed>, i32) {
    let mut out = Vec::with_capacity(sizes.len());
    let mut y = 0;
    let mut row_x = 0;
    let mut row_h = 0;
    let mut in_row = false;
    for (index, &(w, h)) in sizes.iter().enumerate() {
        let w = w.clamp(1, max_w.max(1));
        if in_row && row_x + gap + w <= max_w {
            let x = row_x + gap;
            out.push(Placed { index, x, y });
            row_x = x + w;
            row_h = row_h.max(h);
        } else {
            if in_row {
                y += row_h;
            }
            in_row = true;
            out.push(Placed { index, x: 0, y });
            row_x = w;
            row_h = h;
        }
    }
    if in_row {
        y += row_h;
    }
    (out, y)
}

#[derive(Clone, Copy, Debug)]
struct Seg {
    x: i32,
    w: i32,
    y: i32,
}

/// Place `(width, height)` tiles into `[0, max_w]` using bottom-left skyline
/// packing with horizontal gap `gap`. Each tile goes into the highest (smallest y),
/// then leftmost position where `[x, min(x + w + gap, max_w)]` fits.
/// Returns placements and total height.
pub fn pack_skyline(sizes: &[(i32, i32)], max_w: i32, gap: i32) -> (Vec<Placed>, i32) {
    let max_w = max_w.max(1);
    let mut segs = vec![Seg { x: 0, w: max_w, y: 0 }];
    let mut out = Vec::with_capacity(sizes.len());

    for (index, &(raw_w, h)) in sizes.iter().enumerate() {
        let w = raw_w.clamp(1, max_w);
        let mut best: Option<(i32, i32)> = None; // (y, x)
        for i in 0..segs.len() {
            let x = segs[i].x;
            if x + w > max_w {
                break;
            }
            let end = (x + w + gap).min(max_w);
            let mut y = 0;
            for s in &segs[i..] {
                if s.x >= end {
                    break;
                }
                y = y.max(s.y);
            }
            if best.is_none_or(|(by, bx)| (y, x) < (by, bx)) {
                best = Some((y, x));
            }
        }
        let (py, px) = best.unwrap_or((segs.iter().map(|s| s.y).max().unwrap_or(0), 0));
        out.push(Placed { index, x: px, y: py });

        // Raise skyline over [px, end) to py + h.
        let end = (px + w + gap).min(max_w);
        let ny = py + h;
        let mut next: Vec<Seg> = Vec::with_capacity(segs.len() + 2);
        let mut inserted = false;
        for s in segs {
            let s_end = s.x + s.w;
            if s_end <= px {
                next.push(s);
            } else if s.x >= end {
                if !inserted {
                    next.push(Seg { x: px, w: end - px, y: ny });
                    inserted = true;
                }
                next.push(s);
            } else {
                if s.x < px {
                    next.push(Seg { x: s.x, w: px - s.x, y: s.y });
                }
                if !inserted {
                    next.push(Seg { x: px, w: end - px, y: ny });
                    inserted = true;
                }
                if s_end > end {
                    next.push(Seg { x: end, w: s_end - end, y: s.y });
                }
            }
        }
        if !inserted {
            next.push(Seg { x: px, w: end - px, y: ny });
        }
        // Merge adjacent segments with the same y.
        segs = Vec::with_capacity(next.len());
        for s in next {
            if s.w <= 0 {
                continue;
            }
            match segs.last_mut() {
                Some(last) if last.y == s.y => last.w += s.w,
                _ => segs.push(s),
            }
        }
    }

    let total_h = segs.iter().map(|s| s.y).max().unwrap_or(0);
    (out, total_h)
}

/// Fill the free space on the right ("justify"): tiles that start at the
/// same y form a row; each tile of a row gets the same extra width and moves
/// right by the extra of the tiles before it; the last one takes what is left
/// up to the right edge or to the nearest tile beside it. A tile never comes
/// closer than `gap` to a tile of another row (their left edges only move
/// right, so the limits taken from the old positions stay safe).
/// Returns (x, width) for each tile, by tile index.
pub fn justify(sizes: &[(i32, i32)], placed: &[Placed], max_w: i32, gap: i32) -> Vec<(i32, i32)> {
    let mut out: Vec<(i32, i32)> = vec![(0, 0); sizes.len()];
    for p in placed {
        out[p.index] = (p.x, sizes[p.index].0);
    }
    let mut ys: Vec<i32> = placed.iter().map(|p| p.y).collect();
    ys.sort();
    ys.dedup();
    for y in ys {
        let mut row: Vec<&Placed> = placed.iter().filter(|p| p.y == y).collect();
        row.sort_by_key(|p| p.x);
        // Room on the right of each tile of the row: the edge, or a tile of
        // another row beside it.
        let slack: Vec<i32> = row
            .iter()
            .map(|t| {
                let (w, h) = sizes[t.index];
                let right = t.x + w;
                let mut limit = max_w;
                for o in placed.iter().filter(|o| o.y != y) {
                    let (_, oh) = sizes[o.index];
                    if o.y < t.y + h && t.y < o.y + oh && o.x >= right {
                        limit = limit.min(o.x - gap);
                    }
                }
                (limit - right).max(0)
            })
            .collect();
        // Tile i moves by i·e and grows by e: (i + 1)·e ≤ slack[i].
        let e = slack.iter().enumerate().map(|(i, &s)| s / (i as i32 + 1)).min().unwrap_or(0);
        let n = row.len();
        for (i, t) in row.iter().enumerate() {
            let (x, w) = &mut out[t.index];
            *x += i as i32 * e;
            *w += e;
            if i + 1 == n {
                *w += slack[i] - n as i32 * e;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_no_overlap(sizes: &[(i32, i32)], placed: &[Placed], max_w: i32, gap: i32) {
        assert_eq!(sizes.len(), placed.len());
        for a in placed {
            let (aw, ah) = sizes[a.index];
            assert!(a.x >= 0 && a.x + aw <= max_w, "out of bounds: {a:?} w={aw} max={max_w}");
            for b in placed {
                if a.index >= b.index {
                    continue;
                }
                let (bw, bh) = sizes[b.index];
                let v_overlap = a.y < b.y + bh && b.y < a.y + ah;
                if v_overlap {
                    let h_sep = (b.x - (a.x + aw)).max(a.x - (b.x + bw));
                    assert!(h_sep >= gap, "horizontal overlap/too close: {a:?} ({aw}x{ah}) vs {b:?} ({bw}x{bh}), sep={h_sep}");
                }
            }
        }
    }

    #[test]
    fn skyline_fills_gap_under_short_tables() {
        // Mirrors TABLES_TILES.png: post, cmap, GSUB (tall), GPOS, DSIG.
        let sizes = [(180, 180), (280, 130), (460, 430), (280, 180), (170, 100)];
        let (rows, rows_h) = pack_rows(&sizes, 1000, 24);
        let (sky, sky_h) = pack_skyline(&sizes, 1000, 24);
        assert_no_overlap(&sizes, &rows, 1000, 24);
        assert_no_overlap(&sizes, &sky, 1000, 24);
        // Row layout pushes GPOS/DSIG below GSUB (430 + 180 = 610).
        assert_eq!(rows_h, 610);
        // Skyline places GPOS and DSIG directly under post and cmap: total height stays 430!
        assert_eq!(sky_h, 430);
        // GPOS (idx 3) goes under cmap at y=130, DSIG (idx 4) goes under post at y=180.
        assert_eq!(sky[3], Placed { index: 3, x: 204, y: 130 });
        assert_eq!(sky[4], Placed { index: 4, x: 0, y: 180 });
    }

    #[test]
    fn skyline_respects_right_neighbor_gap() {
        // Tile 0 (180x180) at x=0, Tile 1 (280x300) at x=204.
        // Tile 2 (190x100) is wider than 180 so it cannot squeeze into [0..204) with 24px gap;
        // it must wait until y=300 rather than leaving only 14px beside Tile 1.
        let sizes = [(180, 180), (280, 300), (190, 100)];
        let (sky, _) = pack_skyline(&sizes, 500, 24);
        assert_no_overlap(&sizes, &sky, 500, 24);
        assert_eq!(sky[2], Placed { index: 2, x: 0, y: 300 });
    }

    #[test]
    fn justify_fills_the_right_side() {
        let sizes = [(180, 180), (280, 130), (460, 430), (280, 180), (170, 100)];
        for (placed, _) in [pack_skyline(&sizes, 1000, 24), pack_rows(&sizes, 1000, 24)] {
            let j = justify(&sizes, &placed, 1000, 24);
            let new_sizes: Vec<(i32, i32)> = j.iter().zip(sizes).map(|(&(_, w), (_, h))| (w, h)).collect();
            let moved: Vec<Placed> = placed.iter().map(|p| Placed { index: p.index, x: j[p.index].0, y: p.y }).collect();
            assert_no_overlap(&new_sizes, &moved, 1000, 24);
            for (i, &(x, w)) in j.iter().enumerate() {
                assert!(w >= sizes[i].0 && x >= placed.iter().find(|p| p.index == i).unwrap().x);
            }
            // The first row reaches the right edge.
            let right = placed.iter().filter(|p| p.y == 0).map(|p| j[p.index].0 + j[p.index].1).max().unwrap();
            assert_eq!(right, 1000);
        }
        // Skyline: GSUB (idx 2) ends the first row at the edge; post, cmap and
        // GSUB get the same extra width.
        let (sky, _) = pack_skyline(&sizes, 1000, 24);
        let j = justify(&sizes, &sky, 1000, 24);
        // Under the first row: DSIG (idx 4, x 0) grows up to GPOS (idx 3) minus the gap.
        assert_eq!(j[4], (0, 204 - 24));
        assert_eq!(j[0].1 - 180, j[1].1 - 280);
    }

    #[test]
    fn skyline_narrow_single_column() {
        let sizes = [(220, 100), (220, 120), (220, 80)];
        let (sky, h) = pack_skyline(&sizes, 250, 24);
        assert_no_overlap(&sizes, &sky, 250, 24);
        assert_eq!(h, 300);
        assert_eq!(sky[0], Placed { index: 0, x: 0, y: 0 });
        assert_eq!(sky[1], Placed { index: 1, x: 0, y: 100 });
        assert_eq!(sky[2], Placed { index: 2, x: 0, y: 220 });
    }
}
