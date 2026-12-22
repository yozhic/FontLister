//! Icons from Lucide (https://lucide.dev): chevron-down, chevron-up,
//! chevron-right, x, funnel, panel-top, check, circle-check, triangle-alert,
//! plus, trash-2, text-align-start, text-align-center, text-align-end,
//! text-align-justify, a-large-small, list-indent-increase,
//! between-horizontal-end, panel-right-open, panel-right-close,
//! line-height, letter-spacing, list-restart, square-chevron-down,
//! square-chevron-up.
//! chevron-down and chevron-up come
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

/// panel-top: `<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18"/>`;
/// the corners (radius 2) as two segments.
pub const PANEL_TOP: Icon = &[
    &[
        (5.0, 3.0),
        (19.0, 3.0),
        (20.41, 3.59),
        (21.0, 5.0),
        (21.0, 19.0),
        (20.41, 20.41),
        (19.0, 21.0),
        (5.0, 21.0),
        (3.59, 20.41),
        (3.0, 19.0),
        (3.0, 5.0),
        (3.59, 3.59),
        (5.0, 3.0),
    ],
    &[(3.0, 9.0), (21.0, 9.0)],
];

/// check: `<path d="M20 6 9 17l-5-5"/>`
pub const CHECK: Icon = &[&[(20.0, 6.0), (9.0, 17.0), (4.0, 12.0)]];

/// The circle `<circle cx="12" cy="12" r="10"/>` as 32 segments.
const CIRCLE: &[(f32, f32)] = &[
    (22.00, 12.00),
    (21.81, 13.95),
    (21.24, 15.83),
    (20.31, 17.56),
    (19.07, 19.07),
    (17.56, 20.31),
    (15.83, 21.24),
    (13.95, 21.81),
    (12.00, 22.00),
    (10.05, 21.81),
    (8.17, 21.24),
    (6.44, 20.31),
    (4.93, 19.07),
    (3.69, 17.56),
    (2.76, 15.83),
    (2.19, 13.95),
    (2.00, 12.00),
    (2.19, 10.05),
    (2.76, 8.17),
    (3.69, 6.44),
    (4.93, 4.93),
    (6.44, 3.69),
    (8.17, 2.76),
    (10.05, 2.19),
    (12.00, 2.00),
    (13.95, 2.19),
    (15.83, 2.76),
    (17.56, 3.69),
    (19.07, 4.93),
    (20.31, 6.44),
    (21.24, 8.17),
    (21.81, 10.05),
    (22.00, 12.00),
];

/// circle-check: `<circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/>`
pub const CIRCLE_CHECK: Icon = &[CIRCLE, &[(9.0, 12.0), (11.0, 14.0), (15.0, 10.0)]];

/// triangle-alert: `<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4
/// 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>`; the
/// rounded corners as three segments each.
pub const TRIANGLE_ALERT: Icon = &[
    &[
        (21.73, 18.00),
        (13.73, 4.00),
        (13.00, 3.27),
        (12.00, 3.00),
        (11.00, 3.27),
        (10.27, 4.00),
        (2.27, 18.00),
        (2.00, 19.00),
        (2.27, 20.00),
        (3.00, 20.73),
        (4.00, 21.00),
        (20.00, 21.00),
        (21.00, 20.73),
        (21.73, 20.00),
        (22.00, 19.00),
        (21.73, 18.00),
    ],
    &[(12.0, 9.0), (12.0, 13.0)],
    &[(12.0, 17.0), (12.01, 17.0)],
];

/// plus: `<path d="M5 12h14"/><path d="M12 5v14"/>`
pub const PLUS: Icon = &[&[(5.0, 12.0), (19.0, 12.0)], &[(12.0, 5.0), (12.0, 19.0)]];

/// trash-2: `<path d="M10 11v6"/><path d="M14 11v6"/><path d="M19 6v14a2 2 0 0
/// 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2
/// 2 0 0 1 2 2v2"/>`; the corners (radius 2) as two segments.
pub const TRASH_2: Icon = &[
    &[(10.0, 11.0), (10.0, 17.0)],
    &[(14.0, 11.0), (14.0, 17.0)],
    &[(19.0, 6.0), (19.0, 20.0), (18.41, 21.41), (17.0, 22.0), (7.0, 22.0), (5.59, 21.41), (5.0, 20.0), (5.0, 6.0)],
    &[(3.0, 6.0), (21.0, 6.0)],
    &[(8.0, 6.0), (8.0, 4.0), (8.59, 2.59), (10.0, 2.0), (14.0, 2.0), (15.41, 2.59), (16.0, 4.0), (16.0, 6.0)],
];

/// text-align-start: `<path d="M21 5H3"/><path d="M15 12H3"/><path d="M17 19H3"/>`
pub const ALIGN_LEFT: Icon = &[&[(21.0, 5.0), (3.0, 5.0)], &[(15.0, 12.0), (3.0, 12.0)], &[(17.0, 19.0), (3.0, 19.0)]];
/// text-align-center: `<path d="M21 5H3"/><path d="M17 12H7"/><path d="M19 19H5"/>`
pub const ALIGN_CENTER: Icon = &[&[(21.0, 5.0), (3.0, 5.0)], &[(17.0, 12.0), (7.0, 12.0)], &[(19.0, 19.0), (5.0, 19.0)]];
/// text-align-end: `<path d="M21 5H3"/><path d="M21 12H9"/><path d="M21 19H7"/>`
pub const ALIGN_RIGHT: Icon = &[&[(21.0, 5.0), (3.0, 5.0)], &[(21.0, 12.0), (9.0, 12.0)], &[(21.0, 19.0), (7.0, 19.0)]];
/// text-align-justify: `<path d="M3 5h18"/><path d="M3 12h18"/><path d="M3 19h18"/>`
pub const ALIGN_JUSTIFY: Icon = &[&[(3.0, 5.0), (21.0, 5.0)], &[(3.0, 12.0), (21.0, 12.0)], &[(3.0, 19.0), (21.0, 19.0)]];
/// a-large-small: `<path d="m15 16 2.536-7.328a1.02 1.02 1 0 1 1.928 0L22 16"/>
/// <path d="M15.697 14h5.606"/><path d="m2 16 4.039-9.69a.5.5 0 0 1 .923 0L11
/// 16"/><path d="M3.304 13h6.392"/>`; the arcs as short segments.
pub const SIZE: Icon = &[
    &[(15.0, 16.0), (17.536, 8.672), (17.9, 8.2), (18.5, 7.99), (19.1, 8.2), (19.464, 8.672), (22.0, 16.0)],
    &[(15.697, 14.0), (21.303, 14.0)],
    &[(2.0, 16.0), (6.039, 6.31), (6.5, 5.95), (6.962, 6.31), (11.0, 16.0)],
    &[(3.304, 13.0), (9.696, 13.0)],
];
/// list-indent-increase: `<path d="M21 5H11"/><path d="M21 12H11"/><path
/// d="M21 19H11"/><path d="m3 8 4 4-4 4"/>`
pub const INDENT: Icon = &[&[(21.0, 5.0), (11.0, 5.0)], &[(21.0, 12.0), (11.0, 12.0)], &[(21.0, 19.0), (11.0, 19.0)], &[(3.0, 8.0), (7.0, 12.0), (3.0, 16.0)]];
/// between-horizontal-end: `<rect width="13" height="7" x="3" y="3"
/// rx="1"/><path d="m22 15-3-3 3-3"/><rect width="13" height="7" x="3" y="14"
/// rx="1"/>`; the corners (radius 1) cut.
pub const SPACE_AFTER: Icon = &[
    &[(4.0, 3.0), (15.0, 3.0), (16.0, 4.0), (16.0, 9.0), (15.0, 10.0), (4.0, 10.0), (3.0, 9.0), (3.0, 4.0), (4.0, 3.0)],
    &[(22.0, 15.0), (19.0, 12.0), (22.0, 9.0)],
    &[(4.0, 14.0), (15.0, 14.0), (16.0, 15.0), (16.0, 20.0), (15.0, 21.0), (4.0, 21.0), (3.0, 20.0), (3.0, 15.0), (4.0, 14.0)],
];
/// The frame of panel-right: `<rect width="18" height="18" x="3" y="3"
/// rx="2"/><path d="M15 3v18"/>`; the corners (radius 2) as two segments.
const PANEL_FRAME: &[(f32, f32)] =
    &[(5.0, 3.0), (19.0, 3.0), (20.41, 3.59), (21.0, 5.0), (21.0, 19.0), (20.41, 20.41), (19.0, 21.0), (5.0, 21.0), (3.59, 20.41), (3.0, 19.0), (3.0, 5.0), (3.59, 3.59), (5.0, 3.0)];
/// square-chevron-down: the frame (as panel-right) and `<path d="m16 10-4 4-4-4"/>`
pub const SQUARE_CHEVRON_DOWN: Icon = &[PANEL_FRAME, &[(16.0, 10.0), (12.0, 14.0), (8.0, 10.0)]];
/// square-chevron-up: the frame and `<path d="m8 14 4-4 4 4"/>`
pub const SQUARE_CHEVRON_UP: Icon = &[PANEL_FRAME, &[(8.0, 14.0), (12.0, 10.0), (16.0, 14.0)]];
/// panel-right-open: the frame and `<path d="m10 15-3-3 3-3"/>`
pub const PANEL_RIGHT_OPEN: Icon = &[PANEL_FRAME, &[(15.0, 3.0), (15.0, 21.0)], &[(10.0, 15.0), (7.0, 12.0), (10.0, 9.0)]];
/// panel-right-close: the frame and `<path d="m8 9 3 3-3 3"/>`
pub const PANEL_RIGHT_CLOSE: Icon = &[PANEL_FRAME, &[(15.0, 3.0), (15.0, 21.0)], &[(8.0, 9.0), (11.0, 12.0), (8.0, 15.0)]];

/// line-height: `<path d="M15 14H9"/><path d="M21 21H3"/><path d="M21 3H3"/>
/// <path d="m8 16 3.453-7.648a.6.6 0 0 1 1.094.001L16 16"/>`; the arc as segments.
pub const LINE_HEIGHT: Icon = &[
    &[(15.0, 14.0), (9.0, 14.0)],
    &[(21.0, 21.0), (3.0, 21.0)],
    &[(21.0, 3.0), (3.0, 3.0)],
    &[(8.0, 16.0), (11.45, 8.35), (12.0, 8.0), (12.55, 8.35), (16.0, 16.0)],
];
/// letter-spacing: `<path d="M15 14H9"/><path d="M21 3v18"/><path d="M3 3v18"/>
/// <path d="m8 16 3.453-7.648a.6.6 0 0 1 1.094.001L16 16"/>`
pub const LETTER_SPACING: Icon = &[
    &[(15.0, 14.0), (9.0, 14.0)],
    &[(21.0, 3.0), (21.0, 21.0)],
    &[(3.0, 3.0), (3.0, 21.0)],
    &[(8.0, 16.0), (11.45, 8.35), (12.0, 8.0), (12.55, 8.35), (16.0, 16.0)],
];
/// list-restart: `<path d="M21 5H3"/><path d="M7 12H3"/><path d="M7 19H3"/><path
/// d="M12 18a5 5 0 0 0 9-3 4.5 4.5 0 0 0-4.5-4.5c-1.33 0-2.54.54-3.41 1.41L11
/// 14"/><path d="M11 10v4h4"/>`; the arcs and the curve as segments.
pub const RESTART: Icon = &[
    &[(21.0, 5.0), (3.0, 5.0)],
    &[(7.0, 12.0), (3.0, 12.0)],
    &[(7.0, 19.0), (3.0, 19.0)],
    &[(12.0, 18.0), (12.4, 18.47), (12.87, 18.9), (13.38, 19.26), (13.93, 19.55), (14.51, 19.77), (15.12, 19.92), (15.74, 19.99), (16.36, 19.99), (16.98, 19.9), (17.58, 19.74), (18.16, 19.51), (18.7, 19.21), (19.21, 18.84), (19.66, 18.41), (20.06, 17.92), (20.39, 17.4), (20.65, 16.83), (20.84, 16.24), (20.96, 15.62), (21.0, 15.0), (20.98, 14.61), (20.93, 14.22), (20.85, 13.84), (20.73, 13.46), (20.58, 13.1), (20.4, 12.75), (20.19, 12.42), (19.95, 12.11), (19.68, 11.82), (19.39, 11.55), (19.08, 11.31), (18.75, 11.1), (18.4, 10.92), (18.04, 10.77), (17.66, 10.65), (17.28, 10.57), (16.89, 10.52), (16.5, 10.5), (16.01, 10.52), (15.53, 10.6), (15.07, 10.72), (14.62, 10.88), (14.2, 11.08), (13.8, 11.32), (13.43, 11.6), (13.09, 11.91), (11.0, 14.0)],
    &[(11.0, 10.0), (11.0, 14.0), (15.0, 14.0)],
];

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
