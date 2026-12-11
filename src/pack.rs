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
