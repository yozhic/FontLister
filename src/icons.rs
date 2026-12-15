//! Icons from Lucide (https://lucide.dev): chevron-down, chevron-up, x,
//! funnel. chevron-down and chevron-up come
//! from Feather: MIT license, Cole Bemis; Lucide: ISC. Both texts are in
//! docs/LICENSE-Lucide.txt.
//! Lucide icons are 24×24 strokes, width 2, round caps and joins. The paths
//! used here are polylines; they are drawn pixel by pixel with anti-aliasing
//! (distance to the stroke), because GDI lines are not anti-aliased.
//! Platform independent, covered by tests.

/// An icon: one or more polylines in the 24×24 grid.
pub type Icon = &'static [&'static [(f32, f32)]];

/// chevron-down: `<path d="m6 9 6 6 6-6"/>`
pub const CHEVRON_DOWN: Icon = &[&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]];
/// chevron-up: `<path d="m18 15-6-6-6 6"/>`
pub const CHEVRON_UP: Icon = &[&[(18.0, 15.0), (12.0, 9.0), (6.0, 15.0)]];
/// chevron-right: `<path d="m9 18 6-6-6-6"/>`
pub const CHEVRON_RIGHT: Icon = &[&[(9.0, 18.0), (15.0, 12.0), (9.0, 6.0)]];
/// square-arrow-left-enter: `<path d="m15 8-4 4 4 4"/><path d="M21 12H11"/>
/// <path d="M21 16v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h14a2 2 0 0
/// 1 2 2v3"/>`; the corners (radius 2) as two segments.
pub const SQUARE_ARROW_LEFT_ENTER: Icon = &[
    &[(15.0, 8.0), (11.0, 12.0), (15.0, 16.0)],
    &[(21.0, 12.0), (11.0, 12.0)],
    &[
        (21.0, 16.0),
        (21.0, 19.0),
        (20.41, 20.41),
        (19.0, 21.0),
        (5.0, 21.0),
        (3.59, 20.41),
        (3.0, 19.0),
        (3.0, 5.0),
        (3.59, 3.59),
        (5.0, 3.0),
        (19.0, 3.0),
        (20.41, 3.59),
        (21.0, 5.0),
        (21.0, 8.0),
    ],
];
/// square-arrow-right-exit: `<path d="M11 12h10"/><path d="m17 16 4-4-4-4"/>
/// <path d="M21 6.33V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2
/// 0 0 0 2-2v-1.33"/>`.
pub const SQUARE_ARROW_RIGHT_EXIT: Icon = &[
    &[(11.0, 12.0), (21.0, 12.0)],
    &[(17.0, 16.0), (21.0, 12.0), (17.0, 8.0)],
    &[
        (21.0, 6.33),
        (21.0, 5.0),
        (20.41, 3.59),
        (19.0, 3.0),
        (5.0, 3.0),
        (3.59, 3.59),
        (3.0, 5.0),
        (3.0, 19.0),
        (3.59, 20.41),
        (5.0, 21.0),
        (19.0, 21.0),
        (20.41, 20.41),
        (21.0, 19.0),
        (21.0, 17.67),
    ],
];
/// x: `<path d="M18 6 6 18"/><path d="m6 6 12 12"/>`
pub const X: Icon = &[&[(18.0, 6.0), (6.0, 18.0)], &[(6.0, 6.0), (18.0, 18.0)]];
/// funnel: `<path d="M10 20a1 1 0 0 0 .553.895l2 1A1 1 0 0 0 14 21v-7a2 2 0 0
/// 1 .517-1.341L21.74 4.67A1 1 0 0 0 21 3H3a1 1 0 0 0-.742 1.67l7.225
/// 7.989A2 2 0 0 1 10 14z"/>`; the arcs (radius 1 and 2) as short segments.
pub const FUNNEL: Icon = &[&[
    (10.0, 14.0),
    (10.0, 20.0),
    (10.13, 20.5),
    (10.553, 20.895),
    (12.553, 21.895),
    (13.45, 21.9),
    (14.0, 21.0),
    (14.0, 14.0),
    (14.13, 13.24),
    (14.517, 12.659),
    (21.74, 4.67),
    (21.93, 3.6),
    (21.0, 3.0),
    (3.0, 3.0),
    (2.07, 3.6),
    (2.258, 4.67),
    (9.483, 12.659),
    (9.87, 13.24),
    (10.0, 14.0),
]];

fn dist_to_segment(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 { 0.0 } else { (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0) };
    let (qx, qy) = (a.0 + t * dx, a.1 + t * dy);
    ((px - qx).powi(2) + (py - qy).powi(2)).sqrt()
}

/// Pixels of a polyline icon drawn in a `size`×`size` square at (x0, y0).
/// Returns (x, y, coverage 1…255).
pub fn raster(icon: Icon, x0: i32, y0: i32, size: i32) -> Vec<(i32, i32, u8)> {
    let k = size as f32 / 24.0;
    // Stroke 2 of 24, at least one pixel.
    let stroke = (2.0 * k).max(1.0);
    let lines: Vec<Vec<(f32, f32)>> =
        icon.iter().map(|l| l.iter().map(|&(x, y)| (x0 as f32 + x * k, y0 as f32 + y * k)).collect()).collect();
    let mut out = Vec::new();
    for y in y0..y0 + size {
        for x in x0..x0 + size {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = lines
                .iter()
                .flat_map(|pts| pts.windows(2).map(|w| dist_to_segment(px, py, w[0], w[1])))
                .fold(f32::MAX, f32::min);
            let cov = (stroke / 2.0 + 0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                out.push((x, y, (cov * 255.0).round().max(1.0) as u8));
            }
        }
    }
    out
}

/// Mix two 0x00BBGGRR colours: `a` at 0, `b` at 255.
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = ((a >> s) & 0xFF, (b >> s) & 0xFF);
        ((x * (255 - t) + y * t + 127) / 255) << s
    };
    ch(0) | ch(8) | ch(16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chevrons_mirror() {
        let down = raster(CHEVRON_DOWN, 0, 0, 16);
        let up = raster(CHEVRON_UP, 0, 0, 16);
        let get = |v: &[(i32, i32, u8)], x: i32, y: i32| v.iter().find(|p| p.0 == x && p.1 == y).map(|p| p.2).unwrap_or(0);
        // Up is down turned upside down (the 24 grid is symmetric about y = 12).
        for &(x, y, c) in &down {
            assert_eq!(c, get(&up, x, 15 - y), "({x},{y})");
        }
        // Apex of the down chevron near the middle, below the centre.
        assert!(get(&down, 7, 9) > 100 || get(&down, 8, 9) > 100);
        assert_eq!(get(&down, 8, 2), 0);
        assert_eq!(mix(0x000000, 0xFFFFFF, 255), 0xFFFFFF);
        assert_eq!(mix(0x0000FF, 0x000000, 0), 0x0000FF);
    }
}
