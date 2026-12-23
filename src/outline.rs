//! The outline panel of the Glyphs tab, platform independent part: a glyph
//! as a technical drawing. The points of the outline as the font has them
//! (FreeType: on-curve nodes, off-curve handles, quadratic or cubic), the
//! curves and their exact bounds (kurbo), and the drawing (tiny-skia):
//! metric lines, side bearing lines, the bounding box, the filled glyph,
//! the outline with its nodes and handles, dimension lines. Text (labels,
//! values) is drawn by the caller with GDI at the places given here.
//! Covered by tests.

use kurbo::{BezPath, Point, Shape};
use tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, PixmapMut, Stroke, StrokeDash, Transform};

/// A point of an outline, font units (y up): on the curve or a control
/// point; a control point of a cubic curve (CFF) or of a quadratic one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
    pub on: bool,
    pub cubic: bool,
}

/// The contours of a glyph and its advance width, font units; for a colour
/// glyph without contours the box of its picture (x0, y0, x1, y1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outline {
    pub contours: Vec<Vec<Pt>>,
    pub advance: f32,
    pub image_box: Option<(f32, f32, f32, f32)>,
}

impl Outline {
    /// The curves: two quadratic control points in a row have an on-curve
    /// point between them (TrueType); a contour without on-curve points
    /// starts between its first two points.
    pub fn path(&self) -> BezPath {
        let mut p = BezPath::new();
        let kp = |q: &Pt| Point::new(q.x as f64, q.y as f64);
        let mid = |a: &Pt, b: &Pt| Pt { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0, on: true, cubic: false };
        for c in &self.contours {
            let n = c.len();
            if n == 0 {
                continue;
            }
            // Start on the curve; the points after it, then the start again.
            let (start, seq): (Pt, Vec<Pt>) = match c.iter().position(|q| q.on) {
                Some(s) => (c[s], (1..=n).map(|k| c[(s + k) % n]).collect()),
                None => {
                    let m = mid(&c[n - 1], &c[0]);
                    (m, c.iter().copied().chain(std::iter::once(m)).collect())
                }
            };
            p.move_to(kp(&start));
            let mut i = 0;
            while i < seq.len() {
                let q = seq[i];
                if q.on {
                    p.line_to(kp(&q));
                    i += 1;
                } else if q.cubic {
                    let c2 = seq.get(i + 1).copied().unwrap_or(start);
                    let to = seq.get(i + 2).copied().unwrap_or(start);
                    p.curve_to(kp(&q), kp(&c2), kp(&to));
                    i += 3;
                } else {
                    let r = seq.get(i + 1).copied().unwrap_or(start);
                    if r.on {
                        p.quad_to(kp(&q), kp(&r));
                        i += 2;
                    } else {
                        p.quad_to(kp(&q), kp(&mid(&q, &r)));
                        i += 1;
                    }
                }
            }
            p.close_path();
        }
        p
    }

    /// Exact bounds of the curves (not of the control points); None: no
    /// contours (a space).
    pub fn bbox(&self) -> Option<kurbo::Rect> {
        if self.contours.iter().all(|c| c.is_empty()) {
            return self.image_box.map(|(x0, y0, x1, y1)| kurbo::Rect::new(x0 as f64, y0 as f64, x1 as f64, y1 as f64));
        }
        Some(self.path().bounding_box())
    }
}

/// Font units to pixels of the drawing: x right, y down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub k: f32,
    pub ox: f32,
    pub oy: f32,
}

impl View {
    pub fn x(&self, fx: f32) -> f32 {
        self.ox + fx * self.k
    }

    pub fn y(&self, fy: f32) -> f32 {
        self.oy - fy * self.k
    }

    /// The font point at pixel (x, y).
    pub fn font(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.ox) / self.k, (self.oy - y) / self.k)
    }

    /// The view that shows the font box `fb` (x0, y0, x1, y1) in the pixel
    /// box `area` at its middle, as large as fits, times `zoom`; `at`: the
    /// font point in the middle of the area (None: the middle of `fb`).
    pub fn fit(fb: (f32, f32, f32, f32), area: (f32, f32, f32, f32), zoom: f32, at: Option<(f32, f32)>) -> View {
        let (w, h) = ((fb.2 - fb.0).max(1.0), (fb.3 - fb.1).max(1.0));
        let k = ((area.2 - area.0) / w).min((area.3 - area.1) / h).max(1e-4) * zoom;
        let (cx, cy) = at.unwrap_or(((fb.0 + fb.2) / 2.0, (fb.1 + fb.3) / 2.0));
        let (mx, my) = ((area.0 + area.2) / 2.0, (area.1 + area.3) / 2.0);
        View { k, ox: mx - cx * k, oy: my + cy * k }
    }
}

/// A dimension line between two points (pixels), its text; horizontal or
/// vertical. Ticks at the ends, as on a technical drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Dim {
    pub a: (f32, f32),
    pub b: (f32, f32),
    pub text: String,
    /// Where the text goes when the line is shorter than it: -1 left of
    /// the line, 1 right of it, 0 over its middle anyway.
    pub side: i8,
}

/// Dimensions of a glyph: below the drawing (at pixel y `row`, and a row
/// lower) the left side bearing, the width of the bounds and the right side
/// bearing, then the advance width; right of the bounds (at pixel x `col`)
/// their height. `names`: LSB, bounds, RSB, advance.
pub fn dims(o: &Outline, v: &View, row: f32, row_gap: f32, col: f32, names: [&str; 4]) -> Vec<Dim> {
    let mut out = Vec::new();
    let adv = o.advance;
    let num = |v: f64| format!("{}", v.round() as i64);
    if let Some(b) = o.bbox() {
        let (x0, x1) = (b.x0 as f32, b.x1 as f32);
        let h = |fa: f32, fb: f32, text: String, side: i8| Dim { a: (v.x(fa), row), b: (v.x(fb), row), text, side };
        out.push(h(0.0, x0, format!("{} {}", names[0], num(b.x0)), -1));
        out.push(h(x0, x1, format!("{} {}", names[1], num(b.x1 - b.x0)), 0));
        out.push(h(x1, adv, format!("{} {}", names[2], num(adv as f64 - b.x1)), 1));
        out.push(Dim { a: (col, v.y(b.y1 as f32)), b: (col, v.y(b.y0 as f32)), text: format!("{} {}", names[1], num(b.y1 - b.y0)), side: 0 });
    }
    let r = if out.is_empty() { row } else { row + row_gap };
    out.push(Dim { a: (v.x(0.0), r), b: (v.x(adv), r), text: format!("{} {}", names[3], num(adv as f64)), side: 0 });
    out
}

/// Colours of the drawing, 0xRRGGBB.
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub back: u32,
    pub text: u32,
    pub dim: u32,
    pub line: u32,
    pub accent: u32,
    /// The glyph, opaque.
    pub fill: u32,
}

fn color(c: u32, a: u8) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a)
}

fn paint(c: u32, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c, a));
    p.anti_alias = true;
    p
}

fn stroke(w: f32, dash: bool) -> Stroke {
    Stroke { width: w, line_cap: LineCap::Butt, dash: if dash { StrokeDash::new(vec![4.0 * w.max(1.0), 3.0 * w.max(1.0)], 0.0) } else { None }, ..Stroke::default() }
}

fn line(pm: &mut PixmapMut, a: (f32, f32), b: (f32, f32), c: u32, alpha: u8, w: f32, dash: bool) {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.line_to(b.0, b.1);
    if let Some(p) = pb.finish() {
        pm.stroke_path(&p, &paint(c, alpha), &stroke(w, dash), Transform::identity(), None);
    }
}

/// A node: on the curve a square (a corner) or a circle (a smooth point:
/// the points before and after it on one line); a control point a small
/// circle.
fn smooth(c: &[Pt], i: usize) -> bool {
    let n = c.len();
    if n < 3 {
        return false;
    }
    let (p, q, r) = (c[(i + n - 1) % n], c[i], c[(i + 1) % n]);
    let (ax, ay, bx, by) = (q.x - p.x, q.y - p.y, r.x - q.x, r.y - q.y);
    let (la, lb) = ((ax * ax + ay * ay).sqrt(), (bx * bx + by * by).sqrt());
    if la < 0.5 || lb < 0.5 || (p.on && r.on) {
        return false;
    }
    let cross = (ax * by - ay * bx) / (la * lb);
    let dot = ax * bx + ay * by;
    cross.abs() < 0.02 && dot > 0.0
}

/// What the drawing shows besides the glyph: metric lines (font y,
/// baseline or not) from pixel x `from`, and the dimensions.
pub struct Guides<'a> {
    pub metrics: &'a [(f32, bool)],
    pub from: f32,
    pub dims: &'a [Dim],
}

/// How to draw: `hair` the width of a thin line (1 at 100 % scale),
/// `solid` the glyph filled in the text colour without its points (Space
/// held), `nodes` the nodes and handles shown, `node_k` their size (1 when
/// the glyph is large, smaller as it gets smaller), `fill` the outline
/// filled (not for a colour glyph: its picture is under the drawing).
#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub hair: f32,
    pub solid: bool,
    pub nodes: bool,
    pub node_k: f32,
    pub fill: bool,
}

/// Draw the glyph into `pm` (pixels of the drawing). The fill is opaque
/// and goes first, the guides over it (seen through the glyph); filled
/// solid the glyph goes over the guides.
pub fn draw(pm: &mut PixmapMut, o: &Outline, v: &View, g: &Guides, c: &Colors, m: &Mode) {
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    let hair = m.hair.max(1.0);
    let tf = Transform::from_row(v.k, 0.0, 0.0, -v.k, v.ox, v.oy);
    let path = to_skia(&o.path());
    if let (Some(path), false, true) = (&path, m.solid, m.fill) {
        pm.fill_path(path, &paint(c.fill, 255), FillRule::Winding, tf, None);
    }
    // Metric lines across, side bearing lines down.
    for &(fy, base) in g.metrics {
        let y = v.y(fy).round() + 0.5;
        line(pm, (g.from, y), (w, y), if base { c.dim } else { c.accent }, 200, hair, !base);
    }
    for fx in [0.0, o.advance] {
        let x = v.x(fx).round() + 0.5;
        line(pm, (x, 0.0), (x, h), c.accent, 200, hair, false);
    }
    // The bounds. Their sides go on: up a little, fading; down to the
    // dimension line of the side bearings, then a little lower, fading.
    // Their top and bottom the same way: left a little, fading; right to
    // the dimension line of their height, then a little further, fading.
    if let Some(b) = o.bbox() {
        let (x0, x1, y0, y1) = (v.x(b.x0 as f32).round() + 0.5, v.x(b.x1 as f32).round() + 0.5, v.y(b.y1 as f32).round() + 0.5, v.y(b.y0 as f32).round() + 0.5);
        for (a, bb) in [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))] {
            line(pm, a, bb, c.dim, 150, hair, true);
        }
        let fade = 28.0 * hair;
        let row = g.dims.iter().find(|d| d.side == -1).map(|d| d.a.1);
        let col = g.dims.iter().find(|d| (d.a.0 - d.b.0).abs() < 0.5).map(|d| d.a.0);
        for x in [x0, x1] {
            dashes(pm, (x, y0), (x, y0 - fade), c.dim, 150.0, 0.0, hair);
            if let Some(row) = row.filter(|&r| r > y1) {
                dashes(pm, (x, y1), (x, row), c.dim, 150.0, 150.0, hair);
                dashes(pm, (x, row), (x, row + fade), c.dim, 150.0, 0.0, hair);
            }
        }
        for y in [y0, y1] {
            dashes(pm, (x0, y), (x0 - fade, y), c.dim, 150.0, 0.0, hair);
            if let Some(col) = col.filter(|&c| c > x1) {
                dashes(pm, (x1, y), (col, y), c.dim, 150.0, 150.0, hair);
                dashes(pm, (col, y), (col + fade, y), c.dim, 150.0, 0.0, hair);
            }
        }
    }
    // The glyph.
    if let Some(path) = &path {
        if m.solid {
            pm.fill_path(path, &paint(c.text, 255), FillRule::Winding, tf, None);
        } else {
            let mut s = stroke(1.25 * hair, false);
            s.width /= v.k;
            pm.stroke_path(path, &paint(c.text, 230), &s, tf, None);
        }
    }
    if !m.solid && m.nodes {
        let pt = |q: &Pt| (v.x(q.x), v.y(q.y));
        let k = m.node_k.clamp(0.05, 1.0) * hair;
        // The outline of a node: thin, the same at every size (a small node
        // becomes a dot of its outline).
        let edge = 0.75 * hair;
        // Handles: from a node on the curve to a control point next to it;
        // two control points in a row are not joined.
        for cont in &o.contours {
            let n = cont.len();
            for i in 0..n {
                let (q, r) = (&cont[i], &cont[(i + 1) % n]);
                if q.on != r.on && n > 1 {
                    line(pm, pt(q), pt(r), c.dim, 200, hair, false);
                }
            }
        }
        for cont in &o.contours {
            for (i, q) in cont.iter().enumerate() {
                let (x, y) = pt(q);
                // A control point: a filled dot, its edge softened by a
                // faint ring.
                if !q.on {
                    for (r, a) in [(3.2 * k, 70), (2.4 * k, 255)] {
                        if let Some(p) = tiny_skia::PathBuilder::from_circle(x, y, r.max(0.4)) {
                            pm.fill_path(&p, &paint(c.accent, a), FillRule::Winding, Transform::identity(), None);
                        }
                    }
                    continue;
                }
                let mut pb = PathBuilder::new();
                if smooth(cont, i) {
                    pb.push_circle(x, y, (3.5 * k).max(0.5));
                } else {
                    let s = (3.0 * k).max(0.5);
                    if let Some(r) = tiny_skia::Rect::from_ltrb(x - s, y - s, x + s, y + s) {
                        pb.push_rect(r);
                    }
                }
                if let Some(p) = pb.finish() {
                    pm.fill_path(&p, &paint(c.back, 255), FillRule::Winding, Transform::identity(), None);
                    // The first point of a contour stands out: accent colour.
                    let col = if i == 0 { c.accent } else { c.text };
                    pm.stroke_path(&p, &paint(col, 255), &stroke(edge, false), Transform::identity(), None);
                }
            }
        }
    }
    // Dimension lines with ticks.
    for d in g.dims {
        let horizontal = (d.a.1 - d.b.1).abs() < 0.5;
        let (a, b) = if horizontal { ((d.a.0, d.a.1.round() + 0.5), (d.b.0, d.b.1.round() + 0.5)) } else { ((d.a.0.round() + 0.5, d.a.1), (d.b.0.round() + 0.5, d.b.1)) };
        line(pm, a, b, c.dim, 230, hair, false);
        // Ticks at the ends; the dashed lines of the bounds and the side
        // bearing lines cross there.
        let t = 4.0 * hair;
        for e in [a, b] {
            line(pm, (e.0 - t, e.1 + t), (e.0 + t, e.1 - t), c.dim, 230, hair, false);
        }
    }
}

/// A dashed line from `a` to `b` whose opacity goes from `a0` to `a1`
/// (0–255).
fn dashes(pm: &mut PixmapMut, a: (f32, f32), b: (f32, f32), c: u32, a0: f32, a1: f32, hair: f32) {
    let (on, off) = (4.0 * hair, 3.0 * hair);
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    if len < 0.5 {
        return;
    }
    let (dx, dy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    let mut s = 0.0;
    while s < len {
        let e = (s + on).min(len);
        let alpha = a0 + (a1 - a0) * ((s + e) / 2.0 / len);
        if alpha >= 1.0 {
            line(pm, (a.0 + dx * s, a.1 + dy * s), (a.0 + dx * e, a.1 + dy * e), c, alpha as u8, hair, false);
        }
        s += on + off;
    }
}

fn to_skia(p: &BezPath) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    for el in p.elements() {
        match *el {
            kurbo::PathEl::MoveTo(a) => pb.move_to(a.x as f32, a.y as f32),
            kurbo::PathEl::LineTo(a) => pb.line_to(a.x as f32, a.y as f32),
            kurbo::PathEl::QuadTo(a, b) => pb.quad_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32),
            kurbo::PathEl::CurveTo(a, b, c) => pb.cubic_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32, c.x as f32, c.y as f32),
            kurbo::PathEl::ClosePath => pb.close(),
        }
    }
    pb.finish()
}

/// Draw with tiny-skia into a part of a 32-bit DIB (0x00RRGGBB pixels,
/// `stride` pixels a row): the part is copied out as RGBA, drawn, copied
/// back.
pub fn with_pixmap(bits: &mut [u32], stride: usize, part: (usize, usize, usize, usize), f: impl FnOnce(&mut PixmapMut)) {
    let (x0, y0, w, h) = part;
    if w == 0 || h == 0 {
        return;
    }
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let p = bits[(y0 + y) * stride + x0 + x];
            let o = (y * w + x) * 4;
            rgba[o..o + 4].copy_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]);
        }
    }
    if let Some(mut pm) = PixmapMut::from_bytes(&mut rgba, w as u32, h as u32) {
        f(&mut pm);
    }
    for y in 0..h {
        for x in 0..w {
            let o = (y * w + x) * 4;
            bits[(y0 + y) * stride + x0 + x] = (rgba[o] as u32) << 16 | (rgba[o + 1] as u32) << 8 | rgba[o + 2] as u32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(x: f32, y: f32, on: bool) -> Pt {
        Pt { x, y, on, cubic: false }
    }

    #[test]
    fn curves_and_bounds() {
        // A TrueType "o": four quadratic control points only, the on-curve
        // points implied between them; a circle of radius 100 around (0, 0).
        let o = Outline { contours: vec![vec![pt(100.0, 100.0, false), pt(-100.0, 100.0, false), pt(-100.0, -100.0, false), pt(100.0, -100.0, false)]], advance: 300.0, image_box: None };
        let b = o.bbox().unwrap();
        assert!((b.x0 + 100.0).abs() < 0.01 && (b.y1 - 100.0).abs() < 0.01, "{b:?}");
        // The bounds are those of the curve, not of the control points.
        let o = Outline { contours: vec![vec![pt(0.0, 0.0, true), pt(50.0, 100.0, false), pt(100.0, 0.0, true)]], advance: 120.0, image_box: None };
        let b = o.bbox().unwrap();
        assert!((b.y1 - 50.0).abs() < 0.01, "{b:?}");
        assert_eq!(Outline::default().bbox(), None);
        // Dimensions: LSB, bounds, RSB, advance; then the height.
        let v = View { k: 1.0, ox: 10.0, oy: 200.0 };
        let d = dims(&o, &v, 300.0, 20.0, 400.0, ["LSB", "box", "RSB", "advance"]);
        let t: Vec<&str> = d.iter().map(|d| d.text.as_str()).collect();
        assert_eq!(t, ["LSB 0", "box 100", "RSB 20", "box 50", "advance 120"]);
        assert_eq!(d[4].a, (10.0, 320.0));
        // A view: the box in the middle; zoom 2 around the same middle.
        let v = View::fit((0.0, -200.0, 600.0, 800.0), (0.0, 0.0, 300.0, 500.0), 1.0, None);
        assert!((v.k - 0.5).abs() < 1e-6 && (v.x(300.0) - 150.0).abs() < 1e-3 && (v.y(300.0) - 250.0).abs() < 1e-3);
        let (fx, fy) = v.font(150.0, 250.0);
        assert!((fx - 300.0).abs() < 1e-3 && (fy - 300.0).abs() < 1e-3);
        // Cubic (CFF): two control points between nodes.
        let c = |x, y, on| Pt { x, y, on, cubic: !on };
        let o = Outline { contours: vec![vec![c(0.0, 0.0, true), c(0.0, 100.0, false), c(100.0, 100.0, false), c(100.0, 0.0, true)]], advance: 100.0, image_box: None };
        assert!((o.bbox().unwrap().y1 - 75.0).abs() < 0.01);
        assert!(!smooth(&o.contours[0], 0));
    }

    #[test]
    fn draws() {
        let mut bits = vec![0x00FF_FFFFu32; 64 * 64];
        let o = Outline { contours: vec![vec![pt(10.0, 10.0, true), pt(50.0, 10.0, true), pt(50.0, 50.0, true), pt(10.0, 50.0, true)]], advance: 60.0, image_box: None };
        let v = View { k: 1.0, ox: 0.0, oy: 64.0 };
        let c = Colors { back: 0xFFFFFF, text: 0x000000, dim: 0x808080, line: 0xDDDDDD, accent: 0x0067C0, fill: 0xC7DEF1 };
        with_pixmap(&mut bits, 64, (0, 0, 64, 64), |pm| draw(pm, &o, &v, &Guides { metrics: &[(0.0, true)], from: 0.0, dims: &[] }, &c, &Mode { hair: 1.0, solid: true, nodes: true, node_k: 1.0, fill: true }));
        // Solid: black inside the square (y 30 up = row 34).
        assert_eq!(bits[34 * 64 + 30], 0);
        with_pixmap(&mut bits, 64, (0, 0, 64, 64), |pm| draw(pm, &o, &v, &Guides { metrics: &[], from: 0.0, dims: &[] }, &c, &Mode { hair: 1.0, solid: false, nodes: true, node_k: 0.3, fill: true }));
    }
}
