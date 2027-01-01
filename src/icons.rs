//! Icons from Lucide (https://lucide.dev): chevron-down, chevron-up,
//! chevron-right, x, funnel, panel-top, check, circle-check, triangle-alert,
//! plus, trash-2, text-align-start, text-align-center, text-align-end,
//! text-align-justify, a-large-small, list-indent-increase,
//! between-horizontal-end, panel-right-open, panel-right-close,
//! line-height, letter-spacing, list-restart, chevrons-down, chevrons-up,
//! hand, hand-grab, panel-top-close, panel-top-open, chevron-left,
//! rotate-ccw, clipboard-copy, save, menu.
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
/// menu: `<path d="M4 5h16"/><path d="M4 12h16"/><path d="M4 19h16"/>`
pub const MENU: Icon = &[&[(4.0, 5.0), (20.0, 5.0)], &[(4.0, 12.0), (20.0, 12.0)], &[(4.0, 19.0), (20.0, 19.0)]];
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
/// Lucide `info`: a circle, the stem (12,16 to 12,12) and the dot at (12,8).
pub const INFO: Icon = &[CIRCLE, &[(12.0, 16.0), (12.0, 12.0)], &[(12.0, 8.0), (12.01, 8.0)]];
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
/// Lucide minus.
pub const MINUS: Icon = &[&[(5.0, 12.0), (19.0, 12.0)]];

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
/// chevrons-down: `<path d="m7 6 5 5 5-5"/><path d="m7 13 5 5 5-5"/>`
pub const CHEVRONS_DOWN: Icon = &[&[(7.0, 6.0), (12.0, 11.0), (17.0, 6.0)], &[(7.0, 13.0), (12.0, 18.0), (17.0, 13.0)]];
/// chevrons-up: `<path d="m17 11-5-5-5 5"/><path d="m17 18-5-5-5 5"/>`
pub const CHEVRONS_UP: Icon = &[&[(17.0, 11.0), (12.0, 6.0), (7.0, 11.0)], &[(17.0, 18.0), (12.0, 13.0), (7.0, 18.0)]];
/// panel-top-close: the frame, `<path d="M3 9h18"/><path d="m9 16 3-3 3 3"/>`
pub const PANEL_TOP_CLOSE: Icon = &[PANEL_FRAME, &[(3.0, 9.0), (21.0, 9.0)], &[(9.0, 16.0), (12.0, 13.0), (15.0, 16.0)]];
/// panel-top-open: the frame, `<path d="M3 9h18"/><path d="m15 14-3 3-3-3"/>`
pub const PANEL_TOP_OPEN: Icon = &[PANEL_FRAME, &[(3.0, 9.0), (21.0, 9.0)], &[(15.0, 14.0), (12.0, 17.0), (9.0, 14.0)]];
/// chevron-left: `<path d="m15 18-6-6 6-6"/>`
pub const CHEVRON_LEFT: Icon = &[&[(15.0, 18.0), (9.0, 12.0), (15.0, 6.0)]];
/// rotate-ccw: `<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/>
/// <path d="M3 3v5h5"/>`; the arcs as segments.
pub const ROTATE_CCW: Icon = &[
    &[
        (3.0, 12.0), (3.31, 14.33), (4.21, 16.5), (5.64, 18.36), (7.5, 19.79), (9.67, 20.69), (12.0, 21.0), (14.33, 20.69), (16.5, 19.79),
        (18.36, 18.36), (19.79, 16.5), (20.69, 14.33), (21.0, 12.0), (20.69, 9.67), (19.79, 7.5), (18.36, 5.64), (16.5, 4.21), (14.33, 3.31),
        (12.0, 3.0), (10.1, 3.19), (8.28, 3.75), (6.6, 4.66), (5.26, 5.74), (3.0, 8.0),
    ],
    &[(3.0, 3.0), (3.0, 8.0), (8.0, 8.0)],
];
/// clipboard-copy: `<path d="m15 11-3 3 3 3"/><path d="M16 4h2a2 2 0 0 1 2
/// 2v4"/><path d="M20 14h-8"/><path d="M8 4H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2
/// 2h12a2 2 0 0 0 2-2v-2"/><rect x="8" y="2" width="8" height="4" rx="1"/>`;
/// corners as two segments, radius 1 cut.
/// Lucide `save`: `<path d="M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6
/// 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M17
/// 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7"/><path d="M7 3v4a1 1 0 0 0 1
/// 1h7"/>`; corners as two segments.
pub const SAVE: Icon = &[
    &[(15.2, 3.0), (15.97, 3.15), (16.6, 3.6), (20.4, 7.4), (20.85, 8.03), (21.0, 8.8), (21.0, 19.0), (20.41, 20.41), (19.0, 21.0), (5.0, 21.0), (3.59, 20.41), (3.0, 19.0), (3.0, 5.0), (3.59, 3.59), (5.0, 3.0), (15.2, 3.0)],
    &[(17.0, 21.0), (17.0, 14.0), (16.71, 13.29), (16.0, 13.0), (8.0, 13.0), (7.29, 13.29), (7.0, 14.0), (7.0, 21.0)],
    &[(7.0, 3.0), (7.0, 7.0), (7.29, 7.71), (8.0, 8.0), (15.0, 8.0)],
];

pub const CLIPBOARD_COPY: Icon = &[
    &[(15.0, 11.0), (12.0, 14.0), (15.0, 17.0)],
    &[(16.0, 4.0), (18.0, 4.0), (19.41, 4.59), (20.0, 6.0), (20.0, 10.0)],
    &[(20.0, 14.0), (12.0, 14.0)],
    &[(8.0, 4.0), (6.0, 4.0), (4.59, 4.59), (4.0, 6.0), (4.0, 20.0), (4.59, 21.41), (6.0, 22.0), (18.0, 22.0), (19.41, 21.41), (20.0, 20.0), (20.0, 18.0)],
    &[(9.0, 2.0), (15.0, 2.0), (16.0, 3.0), (16.0, 5.0), (15.0, 6.0), (9.0, 6.0), (8.0, 5.0), (8.0, 3.0), (9.0, 2.0)],
];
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

/// hand (the cursor that moves the outline drawing): `<path d="M18 11V6a2
/// 2 0 0 0-2-2 2 2 0 0 0-2 2"/><path d="M14 10V4a2 2 0 0 0-2-2 2 2 0 0 0-2
/// 2v2"/><path d="M10 10.5V6a2 2 0 0 0-2-2 2 2 0 0 0-2 2v8"/><path d="M18 8a2
/// 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1
/// 2.83-2.82L7 15"/>`; arcs and curves as segments.
pub const HAND: Icon = &[
    &[(18.0, 11.0), (18.0, 6.0), (17.96, 5.61), (17.85, 5.23), (17.66, 4.89), (17.41, 4.59), (17.11, 4.34), (16.77, 4.15), (16.39, 4.04), (16.0, 4.0), (15.61, 4.04), (15.23, 4.15), (14.89, 4.34), (14.59, 4.59), (14.34, 4.89), (14.15, 5.23), (14.04, 5.61), (14.0, 6.0)],
    &[(14.0, 10.0), (14.0, 4.0), (13.96, 3.61), (13.85, 3.23), (13.66, 2.89), (13.41, 2.59), (13.11, 2.34), (12.77, 2.15), (12.39, 2.04), (12.0, 2.0), (11.61, 2.04), (11.23, 2.15), (10.89, 2.34), (10.59, 2.59), (10.34, 2.89), (10.15, 3.23), (10.04, 3.61), (10.0, 4.0), (10.0, 6.0)],
    &[(10.0, 10.5), (10.0, 6.0), (9.96, 5.61), (9.85, 5.23), (9.66, 4.89), (9.41, 4.59), (9.11, 4.34), (8.77, 4.15), (8.39, 4.04), (8.0, 4.0), (7.61, 4.04), (7.23, 4.15), (6.89, 4.34), (6.59, 4.59), (6.34, 4.89), (6.15, 5.23), (6.04, 5.61), (6.0, 6.0), (6.0, 14.0)],
    &[(18.0, 8.0), (18.15, 7.23), (18.59, 6.59), (19.23, 6.15), (20.0, 6.0), (20.77, 6.15), (21.41, 6.59), (21.85, 7.23), (22.0, 8.0), (22.0, 14.0), (21.99, 14.39), (21.96, 14.78), (21.91, 15.17), (21.85, 15.56), (21.76, 15.94), (21.66, 16.32), (21.53, 16.7), (21.39, 17.06), (21.23, 17.42), (21.06, 17.77), (20.86, 18.11), (20.65, 18.44), (20.43, 18.77), (20.18, 19.08), (19.93, 19.37), (19.66, 19.66), (19.37, 19.93), (19.08, 20.18), (18.77, 20.43), (18.44, 20.65), (18.11, 20.86), (17.77, 21.06), (17.42, 21.23), (17.06, 21.39), (16.7, 21.53), (16.32, 21.66), (15.94, 21.76), (15.56, 21.85), (15.17, 21.91), (14.78, 21.96), (14.39, 21.99), (14.0, 22.0), (12.0, 22.0), (11.0, 21.96), (10.09, 21.84), (9.27, 21.65), (8.51, 21.39), (7.82, 21.05), (7.18, 20.65), (6.58, 20.19), (6.01, 19.66), (2.41, 16.06), (2.02, 15.41), (1.9, 14.67), (2.06, 13.93), (2.48, 13.3), (3.11, 12.88), (3.85, 12.72), (4.59, 12.85), (5.24, 13.24), (7.0, 15.0)],
];
/// hand-grab (moving): `<path d="M18 11.5V9a2 2 0 0 0-2-2 2 2 0 0 0-2
/// 2v1.4"/><path d="M14 10V8a2 2 0 0 0-2-2 2 2 0 0 0-2 2v2"/><path d="M10
/// 9.9V9a2 2 0 0 0-2-2 2 2 0 0 0-2 2v5"/><path d="M6 14a2 2 0 0 0-2-2 2 2 0
/// 0 0-2 2"/><path d="M18 11a2 2 0 1 1 4 0v3a8 8 0 0 1-8 8h-4a8 8 0 0 1-8-8
/// 2 2 0 1 1 4 0"/>`
pub const HAND_GRAB: Icon = &[
    &[(18.0, 11.5), (18.0, 9.0), (17.96, 8.61), (17.85, 8.23), (17.66, 7.89), (17.41, 7.59), (17.11, 7.34), (16.77, 7.15), (16.39, 7.04), (16.0, 7.0), (15.61, 7.04), (15.23, 7.15), (14.89, 7.34), (14.59, 7.59), (14.34, 7.89), (14.15, 8.23), (14.04, 8.61), (14.0, 9.0), (14.0, 10.4)],
    &[(14.0, 10.0), (14.0, 8.0), (13.96, 7.61), (13.85, 7.23), (13.66, 6.89), (13.41, 6.59), (13.11, 6.34), (12.77, 6.15), (12.39, 6.04), (12.0, 6.0), (11.61, 6.04), (11.23, 6.15), (10.89, 6.34), (10.59, 6.59), (10.34, 6.89), (10.15, 7.23), (10.04, 7.61), (10.0, 8.0), (10.0, 10.0)],
    &[(10.0, 9.9), (10.0, 9.0), (9.96, 8.61), (9.85, 8.23), (9.66, 7.89), (9.41, 7.59), (9.11, 7.34), (8.77, 7.15), (8.39, 7.04), (8.0, 7.0), (7.61, 7.04), (7.23, 7.15), (6.89, 7.34), (6.59, 7.59), (6.34, 7.89), (6.15, 8.23), (6.04, 8.61), (6.0, 9.0), (6.0, 14.0)],
    &[(6.0, 14.0), (5.96, 13.61), (5.85, 13.23), (5.66, 12.89), (5.41, 12.59), (5.11, 12.34), (4.77, 12.15), (4.39, 12.04), (4.0, 12.0), (3.61, 12.04), (3.23, 12.15), (2.89, 12.34), (2.59, 12.59), (2.34, 12.89), (2.15, 13.23), (2.04, 13.61), (2.0, 14.0)],
    &[(18.0, 11.0), (18.15, 10.23), (18.59, 9.59), (19.23, 9.15), (20.0, 9.0), (20.77, 9.15), (21.41, 9.59), (21.85, 10.23), (22.0, 11.0), (22.0, 14.0), (21.99, 14.39), (21.96, 14.78), (21.91, 15.17), (21.85, 15.56), (21.76, 15.94), (21.66, 16.32), (21.53, 16.7), (21.39, 17.06), (21.23, 17.42), (21.06, 17.77), (20.86, 18.11), (20.65, 18.44), (20.43, 18.77), (20.18, 19.08), (19.93, 19.37), (19.66, 19.66), (19.37, 19.93), (19.08, 20.18), (18.77, 20.43), (18.44, 20.65), (18.11, 20.86), (17.77, 21.06), (17.42, 21.23), (17.06, 21.39), (16.7, 21.53), (16.32, 21.66), (15.94, 21.76), (15.56, 21.85), (15.17, 21.91), (14.78, 21.96), (14.39, 21.99), (14.0, 22.0), (10.0, 22.0), (9.61, 21.99), (9.22, 21.96), (8.83, 21.91), (8.44, 21.85), (8.06, 21.76), (7.68, 21.66), (7.3, 21.53), (6.94, 21.39), (6.58, 21.23), (6.23, 21.06), (5.89, 20.86), (5.56, 20.65), (5.23, 20.43), (4.92, 20.18), (4.63, 19.93), (4.34, 19.66), (4.07, 19.37), (3.82, 19.08), (3.57, 18.77), (3.35, 18.44), (3.14, 18.11), (2.94, 17.77), (2.77, 17.42), (2.61, 17.06), (2.47, 16.7), (2.34, 16.32), (2.24, 15.94), (2.15, 15.56), (2.09, 15.17), (2.04, 14.78), (2.01, 14.39), (2.0, 14.0), (2.15, 13.23), (2.59, 12.59), (3.23, 12.15), (4.0, 12.0), (4.77, 12.15), (5.41, 12.59), (5.85, 13.23), (6.0, 14.0)],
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
    raster_stroke(icon, x0, y0, size, 2.0)
}

/// As `raster`, with a stroke `width` of 24 (a cursor: a wider white one
/// under the black one).
pub fn raster_stroke(icon: Icon, x0: i32, y0: i32, size: i32, width: f32) -> Vec<(i32, i32, u8)> {
    let k = size as f32 / 24.0;
    // At least one pixel.
    let stroke = (width * k).max(1.0);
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

/// A right curly brace "}" (the union sign of mathematics) from `top` to
/// `bottom`, its arms at `left`, the point `2·r` to the right, in the
/// middle; a stroke `width` pixels wide. Returns (x, y, coverage 1…255).
pub fn brace(left: i32, top: i32, bottom: i32, r: f32, width: f32) -> Vec<(i32, i32, u8)> {
    // The stroke on pixel centres: a 1 px line covers whole pixels.
    let h = width / 2.0;
    let (l, t, b) = (left as f32 + h, top as f32 + h, bottom as f32 - h);
    let mid = (t + b) / 2.0;
    let r = r.min((mid - t) / 2.0).max(1.0);
    let arc = |cx: f32, cy: f32, from: f32, to: f32, out: &mut Vec<(f32, f32)>| {
        const N: usize = 12;
        for i in 0..=N {
            let a = (from + (to - from) * i as f32 / N as f32).to_radians();
            out.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    };
    let mut pts = Vec::new();
    arc(l, t + r, -90.0, 0.0, &mut pts);
    arc(l + 2.0 * r, mid - r, 180.0, 90.0, &mut pts);
    arc(l + 2.0 * r, mid + r, 270.0, 180.0, &mut pts);
    arc(l, b - r, 0.0, 90.0, &mut pts);
    let mut out = Vec::new();
    let x1 = (l + 2.0 * r + width + 1.0).ceil() as i32;
    for y in top..bottom {
        for x in left..x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = pts.windows(2).map(|w| dist_to_segment(px, py, w[0], w[1])).fold(f32::MAX, f32::min);
            let cov = (h + 0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                out.push((x, y, (cov * 255.0).round().max(1.0) as u8));
            }
        }
    }
    out
}

/// A cursor picture of `size`×`size` pixels (0xAARRGGBB): the icon
/// `icon_px` pixels large in the middle, black strokes, the inside of the
/// closed shape white, a white rim of `rim` pixels around. Drawn four times
/// larger and reduced: smooth edges, the outer edge of the rim half
/// transparent (white at its share of cover). The cursor mask must keep the
/// screen under every pixel that is not opaque, else Windows mixes it with
/// black (the grey fringe of 0.6.2).
pub fn cursor_image(icon: Icon, size: i32, icon_px: i32, rim: f32) -> Vec<u32> {
    const S: i32 = 4;
    let (n, at) = (size * S, (size - icon_px) / 2 * S);
    let idx = |x: i32, y: i32| (y * n + x) as usize;
    // 0 nothing, 1 stroke, 2 inside or rim (white).
    let mut px = vec![0u8; (n * n) as usize];
    for (x, y, a) in raster_stroke(icon, at, at, icon_px * S, 2.0) {
        if (0..n).contains(&x) && (0..n).contains(&y) && a > 100 {
            px[idx(x, y)] = 1;
        }
    }
    // Outside: reached from the border without crossing a stroke.
    let mut outside = vec![false; px.len()];
    let mut todo: Vec<(i32, i32)> = (0..n).flat_map(|i| [(i, 0), (i, n - 1), (0, i), (n - 1, i)]).collect();
    while let Some((x, y)) = todo.pop() {
        if !(0..n).contains(&x) || !(0..n).contains(&y) || outside[idx(x, y)] || px[idx(x, y)] == 1 {
            continue;
        }
        outside[idx(x, y)] = true;
        todo.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
    }
    for i in 0..px.len() {
        if px[i] == 0 && !outside[i] {
            px[i] = 2;
        }
    }
    // The rim: outside pixels near the shape.
    let r = (rim * S as f32).round() as i32;
    let shape = px.clone();
    for y in 0..n {
        for x in 0..n {
            if shape[idx(x, y)] != 0 {
                continue;
            }
            let near = (-r..=r).any(|dy| (-r..=r).any(|dx| dx * dx + dy * dy <= r * r && (0..n).contains(&(x + dx)) && (0..n).contains(&(y + dy)) && shape[idx(x + dx, y + dy)] != 0));
            if near {
                px[idx(x, y)] = 2;
            }
        }
    }
    let mut out = vec![0u32; (size * size) as usize];
    for y in 0..size {
        for x in 0..size {
            let (mut cover, mut white) = (0u32, 0u32);
            for sy in 0..S {
                for sx in 0..S {
                    match px[idx(x * S + sx, y * S + sy)] {
                        1 => cover += 1,
                        2 => {
                            cover += 1;
                            white += 1;
                        }
                        _ => {}
                    }
                }
            }
            if cover > 0 {
                let a = cover * 255 / (S * S) as u32;
                let g = white * 255 / cover;
                out[(y * size + x) as usize] = a << 24 | g << 16 | g << 8 | g;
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
    fn brace_shape() {
        let px = brace(10, 0, 40, 4.0, 1.0);
        let at = |x: i32, y: i32| px.iter().find(|p| (p.0, p.1) == (x, y)).map_or(0, |p| p.2);
        // Arms at the left edge, top and bottom; the point 2r to the right in
        // the middle; the straight parts r to the right; nothing else there.
        assert!(at(10, 0) > 200 && at(10, 39) > 200);
        assert!(at(14, 10) > 200 && at(14, 29) > 200);
        assert!(at(18, 19) > 100 || at(18, 20) > 100);
        assert_eq!(at(12, 20), 0);
        assert!(px.iter().all(|p| (10..20).contains(&p.0) && (0..40).contains(&p.1)));
        // The same from top and bottom.
        for &(x, y, a) in &px {
            assert!((at(x, 39 - y) as i32 - a as i32).abs() <= 1, "{x} {y}");
        }
    }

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
        // The hand cursor: the palm is white (no hole), the strokes black,
        // the corners empty.
        let c = cursor_image(HAND, 32, 20, 1.5);
        assert_eq!(c[0], 0);
        let at = |x: usize, y: usize| c[y * 32 + x];
        assert_eq!(at(17, 20) >> 24, 255, "palm filled");
        assert_eq!(at(17, 20) & 0xFF, 255, "palm white");
        assert!(c.iter().any(|&p| p >> 24 == 255 && p & 0xFF == 0), "black strokes");
        assert!(c.iter().any(|&p| p >> 24 > 0 && p >> 24 < 255 && p & 0xFF == 255), "a smooth white rim");
    }
}
