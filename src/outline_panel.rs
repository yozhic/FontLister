//! The outline panel of the Glyphs tab: the selected glyph as a technical
//! drawing (outline.rs) in a window over the tables, as the language panel
//! of the Coverage tab: it opens and closes with an animation, a light
//! shadow, a thin frame, a title row with the Unicode name and a close
//! button. Double click on a glyph or Enter opens it; Esc and the close
//! button close it; Left and Right go to the previous and the next glyph;
//! Ctrl+wheel, Ctrl+plus/minus/0 zoom; Space held fills the glyph solid
//! and, with the left button, moves the drawing.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::gdi::{self, Canvas, Palette, draw_text, fill, in_rect, line_height, make_font, rect, scale, text_width, with_font};
use crate::i18n::tr;
use crate::icons;
use crate::outline::{self, Colors, Guides, View};
use crate::render::Glyphs;
use crate::widgets;

const OPEN_MS: f32 = 180.0;
const CLOSE_MS: f32 = 140.0;
/// Zoom over the drawing fitted to the panel: when it opens (a third of the
/// panel, 15 % and then 30 % more: the glyph whole with room around it),
/// least, most.
const ZOOM_START: f32 = 1.0 / 3.0 * 1.15 * 1.3;
const ZOOM_MIN: f32 = 0.05;
const ZOOM_MAX: f32 = 64.0;

struct Anim {
    opening: bool,
    start: std::time::Instant,
}

#[derive(Clone, Copy)]
struct Geo {
    frame: RECT,
    title: RECT,
    close: RECT,
    body: RECT,
}

struct Fonts {
    title: HFONT,
    /// Labels of the drawing (metrics, dimensions): a point larger than
    /// the small interface text; Units Per eM and Zoom: two points larger.
    label: HFONT,
    info: HFONT,
    ui: HFONT,
}

/// The glyph shown: its title (Unicode name or U+XXXX) and number in the font.
pub struct Shown {
    pub title: String,
    pub gid: Option<u32>,
}

pub struct OutlinePanel {
    open: bool,
    /// Animate (the Windows setting of animation in windows).
    pub animate: bool,
    anim: Option<Anim>,
    /// Zoom over the fitted drawing and the font point in the middle of the
    /// drawing (None: the middle of the glyph and its metrics).
    zoom: f32,
    at: Option<(f32, f32)>,
    /// The view of the last drawing and the middle of its area: zoom keeps
    /// the point under the mouse.
    view: Option<(View, (f32, f32))>,
    /// Space held: the glyph filled solid, without its points; the left
    /// button moves the drawing.
    pub solid: bool,
    /// Moving: the mouse and the font point in the middle where it began.
    pan: Option<((i32, i32), (f32, f32))>,
    pub hover_close: bool,
    /// Show Nodes (the viewer keeps it in [Cache] GlyphNodes); its switch
    /// at the bottom left, its width known once drawn.
    pub nodes: bool,
    pub hover_nodes: bool,
    nodes_w: i32,
    /// The colour of the glyph, 0xRRGGBB ([Glyphs] OutlineFill…Color).
    pub fill: u32,
    geo: Option<Geo>,
    fonts: Option<Fonts>,
}

impl Default for OutlinePanel {
    fn default() -> OutlinePanel {
        OutlinePanel { open: false, animate: false, anim: None, zoom: ZOOM_START, at: None, view: None, solid: false, pan: None, hover_close: false, nodes: true, hover_nodes: false, nodes_w: 0, fill: 0xC7DEF1, geo: None, fonts: None }
    }
}

impl OutlinePanel {
    pub fn make_fonts(&mut self, face: &str, ui_h: i32, dpi: i32) {
        self.delete_fonts();
        let h = ui_h.abs().max(1);
        let small = (h * 9 / 10).max(1);
        let pt = |n: f32| (n * dpi as f32 / 72.0).round() as i32;
        self.fonts = Some(Fonts {
            title: make_font(face, -(h * 3 / 2), 400, false),
            label: make_font(face, -(small + pt(1.0)), 400, false),
            info: make_font(face, -(small + pt(2.0)), 400, false),
            ui: make_font(face, ui_h, 400, false),
        });
    }

    pub fn delete_fonts(&mut self) {
        if let Some(f) = self.fonts.take() {
            for h in [f.title, f.label, f.info, f.ui] {
                gdi::delete_font(h);
            }
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        if !self.open {
            self.open = true;
            self.zoom = ZOOM_START;
            self.at = None;
            self.anim = self.animate.then(|| Anim { opening: true, start: std::time::Instant::now() });
        }
    }

    /// Close; false: it was not open.
    pub fn close(&mut self) -> bool {
        if !self.open {
            return false;
        }
        self.open = false;
        self.solid = false;
        self.pan = None;
        self.hover_close = false;
        self.anim = (self.animate && self.geo.is_some()).then(|| Anim { opening: false, start: std::time::Instant::now() });
        true
    }

    /// Another font: closed at once.
    pub fn reset(&mut self) {
        self.open = false;
        self.anim = None;
        self.solid = false;
    }

    /// Another glyph: the whole of it again.
    pub fn new_glyph(&mut self) {
        self.zoom = ZOOM_START;
        self.at = None;
    }

    /// Is (x, y) over the drawing (under the title row)?
    pub fn over_body(&self, x: i32, y: i32) -> bool {
        self.open && self.geo.is_some_and(|g| in_rect(&g.body, x, y))
    }

    /// Space and the left button down over the drawing: moving begins.
    pub fn pan_start(&mut self, x: i32, y: i32) -> bool {
        if !self.solid || !self.over_body(x, y) {
            return false;
        }
        let Some((v, mid)) = self.view else { return false };
        self.pan = Some(((x, y), self.at.unwrap_or_else(|| v.font(mid.0, mid.1))));
        true
    }

    pub fn panning(&self) -> bool {
        self.pan.is_some()
    }

    /// The mouse moved while moving; true: the drawing moved.
    pub fn pan_to(&mut self, x: i32, y: i32) -> bool {
        let (Some(((x0, y0), (ax, ay))), Some((v, _))) = (self.pan, self.view) else { return false };
        self.at = Some((ax - (x - x0) as f32 / v.k, ay + (y - y0) as f32 / v.k));
        true
    }

    pub fn pan_end(&mut self) -> bool {
        self.pan.take().is_some()
    }

    pub fn animating(&self) -> bool {
        self.anim.is_some()
    }

    /// Next frame of the animation; false when it is over.
    pub fn tick(&mut self) -> bool {
        if self.progress().is_none_or(|(_, t)| t >= 1.0) {
            self.anim = None;
        }
        self.anim.is_some()
    }

    fn progress(&self) -> Option<(bool, f32)> {
        let a = self.anim.as_ref()?;
        let ms = a.start.elapsed().as_secs_f32() * 1000.0;
        Some((a.opening, (ms / if a.opening { OPEN_MS } else { CLOSE_MS }).clamp(0.0, 1.0)))
    }

    /// A frame of the animation at `t` (0–1): for drawing it to a picture.
    #[allow(dead_code)]
    pub fn freeze_anim(&mut self, t: f32) {
        if let Some(a) = &mut self.anim {
            let ms = t * if a.opening { OPEN_MS } else { CLOSE_MS };
            a.start = std::time::Instant::now() - std::time::Duration::from_secs_f32(ms / 1000.0);
        }
    }

    /// Places: over the page from under the tab bar to the tool bar, 20 px
    /// from the sides.
    pub fn layout(&mut self, client: &RECT, bar_h: i32, toolbar_top: i32, dpi: i32) {
        let p = scale(20, dpi);
        // The top edge on the bottom line of the tab bar, the bottom edge on
        // the top line of the tool bar.
        let frame = rect(p, bar_h - 1, client.right - p, (toolbar_top + 1).max(bar_h + scale(80, dpi)));
        let title_h = scale(42, dpi);
        let title = rect(frame.left + scale(17, dpi), frame.top + 1, frame.right - scale(48, dpi), frame.top + title_h);
        let cs = scale(28, dpi);
        let close = rect(frame.right - scale(10, dpi) - cs, frame.top + (title_h - cs) / 2, frame.right - scale(10, dpi), frame.top + (title_h - cs) / 2 + cs);
        let body = rect(frame.left + 1, frame.top + title_h + 1, frame.right - 1, frame.bottom - 1);
        self.geo = Some(Geo { frame, title, close, body });
    }

    /// Is (x, y) over the open panel (the page under it takes no mouse)?
    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.open && self.geo.is_some_and(|g| in_rect(&g.frame, x, y))
    }

    /// The Show Nodes switch: at the bottom left of the drawing.
    fn nodes_rect(&self) -> Option<RECT> {
        let g = self.geo?;
        let (l, b) = (g.body.left + (g.body.right - g.body.left).min(17), g.body.bottom - 12);
        Some(rect(l, b - 28, l + self.nodes_w.max(1), b))
    }

    pub fn hover_at(&mut self, x: i32, y: i32) -> bool {
        let h = self.open && self.geo.is_some_and(|g| in_rect(&g.close, x, y));
        let n = self.open && self.nodes_rect().is_some_and(|r| in_rect(&r, x, y));
        let changed = h != self.hover_close || n != self.hover_nodes;
        (self.hover_close, self.hover_nodes) = (h, n);
        changed
    }

    /// Is the mouse over a button of the panel (the hand cursor)?
    pub fn is_button(&self) -> bool {
        self.hover_close || self.hover_nodes
    }

    /// A click on the panel; true: it closed.
    pub fn click(&mut self, x: i32, y: i32) -> bool {
        if self.open && self.geo.is_some_and(|g| in_rect(&g.close, x, y)) {
            return self.close();
        }
        false
    }

    /// A click on Show Nodes: true when it was there.
    pub fn click_nodes(&mut self, x: i32, y: i32) -> bool {
        self.open && self.nodes_rect().is_some_and(|r| in_rect(&r, x, y))
    }

    pub fn tip(&self) -> Option<(usize, String)> {
        self.hover_close.then(|| (6 << 28 | 1, tr("CloseTip")))
    }

    /// Zoom by `steps` (×1.25 each) keeping the point under (x, y) (None:
    /// the middle); None steps: the whole drawing again.
    pub fn zoom(&mut self, steps: Option<i32>, at: Option<(i32, i32)>) {
        let Some(steps) = steps else {
            self.zoom = ZOOM_START;
            self.at = None;
            return;
        };
        let new = (self.zoom * 1.25f32.powi(steps)).clamp(ZOOM_MIN, ZOOM_MAX);
        let Some((v, mid)) = self.view else {
            self.zoom = new;
            return;
        };
        let body = self.geo.map_or((0, 0), |g| (g.body.left, g.body.top));
        let (px, py) = at.map_or(mid, |(x, y)| ((x - body.0) as f32, (y - body.1) as f32));
        let (fx, fy) = v.font(px, py);
        let k = v.k * new / self.zoom;
        // The font point in the middle that keeps (fx, fy) at (px, py).
        self.at = Some((fx - (px - mid.0) / k, fy + (py - mid.1) / k));
        self.zoom = new;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(&mut self, dc: HDC, canvas: Canvas, pal: &Palette, dpi: i32, glyphs: Option<&mut Glyphs>, shown: &Shown, toolbar_top: i32) {
        let (Some(g0), Some(f)) = (self.geo, &self.fonts) else { return };
        let (title_f, label, info, ui) = (f.title, f.label, f.info, f.ui);
        let anim = self.progress();
        let ease_out = |t: f32| 1.0 - (1.0 - t).powi(3);
        // Open, opening (fades in and rises a little), closing (fades out).
        let (dy, alpha) = match (self.open, anim) {
            (true, Some((true, t))) => (((1.0 - ease_out(t)) * scale(16, dpi) as f32) as i32, ease_out(t)),
            (true, _) => (0, 1.0),
            (false, Some((false, t))) => ((t * t * scale(8, dpi) as f32) as i32, 1.0 - t * t),
            _ => return,
        };
        let mv = |r: RECT| rect(r.left, r.top + dy, r.right, r.bottom + dy);
        let g = Geo { frame: mv(g0.frame), title: mv(g0.title), close: mv(g0.close), body: mv(g0.body) };
        let fr = g.frame;
        let band = scale(16, dpi);
        gdi::flush();
        // The tab bar stays as it is: nothing is drawn over it.
        let top = g0.frame.top + 1;
        let area = rect(0, top, canvas.w, toolbar_top.min(canvas.h));
        let kept = (alpha < 1.0).then(|| widgets::snapshot(canvas, &area));
        let page = rect(0, top, canvas.w, toolbar_top.min(canvas.h));
        let dark = pal.back & 0xFF < 0x80;
        widgets::shadow(canvas, &fr, band, if dark { 70 } else { 16 }, &page);
        fill(dc, &fr, pal.line);
        fill(dc, &rect(fr.left + 1, fr.top + 1, fr.right - 1, fr.bottom - 1), pal.back);
        with_font(dc, title_f, || {
            gdi::text_color(dc, pal.text);
            draw_text(dc, &shown.title, &g.title, gdi::LINE);
        });
        fill(dc, &rect(fr.left + 1, g.body.top - 1, fr.right - 1, g.body.top), pal.line);
        if self.hover_close {
            fill(dc, &g.close, pal.hover);
        }
        gdi::flush();
        widgets::icon(canvas, icons::X, &g.close, scale(16, dpi), if self.hover_close { pal.text } else { pal.dim }, &fr);
        self.paint_body(dc, canvas, pal, dpi, glyphs, shown, &g.body, label, info, ui);
        if let Some(kept) = kept {
            gdi::flush();
            widgets::fade_over(canvas, &area, &kept, alpha);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_body(&mut self, dc: HDC, canvas: Canvas, pal: &Palette, dpi: i32, glyphs: Option<&mut Glyphs>, shown: &Shown, body: &RECT, small: HFONT, info: HFONT, ui: HFONT) {
        let message = |key: &str| {
            with_font(dc, ui, || {
                gdi::text_color(dc, pal.dim);
                let p = scale(17, dpi);
                draw_text(dc, &tr(key), &rect(body.left + p, body.top + p, body.right - p, body.bottom - p), gdi::WRAP);
            });
        };
        let Some(gl) = glyphs else { return };
        let Some(gid) = shown.gid else { return message("OutlineNoGlyph") };
        let Some(o) = gl.outline(gid) else { return message("OutlineBitmap") };
        let m = gl.metrics;
        let rgb = |c: u32| (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16) & 0xFF;
        // Metric lines: (name, font y).
        let mut metrics: Vec<(&str, i32)> = vec![("ascender", m.ascender)];
        metrics.extend(m.cap_height.map(|c| ("cap height", c)));
        metrics.extend(m.x_height.map(|x| ("x-height", x)));
        metrics.push(("baseline", 0));
        metrics.push(("descender", m.descender));
        // Room around the drawing: the metric labels on the left, the
        // dimensions below and on the right, the UPM above.
        let lh = with_font(dc, small, || line_height(dc));
        let label_w = with_font(dc, small, || metrics.iter().map(|(n, v)| text_width(dc, &format!("{}  {v}", crate::glyphs_page::tr_metric(n)))).max().unwrap_or(0));
        let (w, h) = (body.right - body.left, body.bottom - body.top);
        let (left, right, top, bottom) = (label_w + scale(28, dpi), scale(110, dpi), lh + scale(20, dpi), 2 * lh + scale(56, dpi));
        let area = (left as f32, top as f32, (w - right).max(left + 10) as f32, (h - bottom).max(top + 10) as f32);
        let bb = o.bbox();
        let fb = (
            bb.map_or(0.0, |b| b.x0 as f32).min(0.0),
            bb.map_or(m.descender as f32, |b| b.y0 as f32).min(m.descender as f32),
            bb.map_or(o.advance, |b| b.x1 as f32).max(o.advance),
            bb.map_or(m.ascender as f32, |b| b.y1 as f32).max(m.ascender as f32),
        );
        let v = View::fit(fb, area, self.zoom, self.at);
        let mid = ((area.0 + area.2) / 2.0, (area.1 + area.3) / 2.0);
        self.view = Some((v, mid));
        // Dimensions: two rows under the lowest of the descender and the
        // glyph, a column right of the glyph.
        let row = v.y(fb.1) + lh as f32 + scale(12, dpi) as f32;
        let col = v.x(bb.map_or(o.advance, |b| b.x1 as f32).max(o.advance)) + scale(24, dpi) as f32;
        let names = [tr("DimLsb"), tr("DimBounds"), tr("DimRsb"), tr("DimAdvance")];
        let dims = outline::dims(&o, &v, row, (lh + scale(12, dpi)) as f32, col, [&names[0], &names[1], &names[2], &names[3]]);
        let lines: Vec<(f32, bool)> = metrics.iter().map(|(n, y)| (*y as f32, *n == "baseline")).collect();
        let colors = Colors {
            back: rgb(pal.back),
            text: rgb(pal.text),
            dim: rgb(pal.dim),
            line: rgb(pal.line),
            accent: rgb(pal.accent),
            fill: self.fill,
        };
        // Nodes as large as when the em is 700 px and more, smaller below.
        let hair = dpi as f32 / 96.0;
        let node_k = (m.upem.max(1) as f32 * v.k / (700.0 * hair)).min(1.0);
        let mode = outline::Mode { hair, solid: self.solid, nodes: self.nodes, node_k };
        gdi::flush();
        let part = (body.left.max(0) as usize, body.top.max(0) as usize, (body.right.min(canvas.w) - body.left.max(0)).max(0) as usize, (body.bottom.min(canvas.h) - body.top.max(0)).max(0) as usize);
        let bits = unsafe { std::slice::from_raw_parts_mut(canvas.bits, (canvas.w * canvas.h) as usize) };
        outline::with_pixmap(bits, canvas.w as usize, part, |pm| {
            outline::draw(pm, &o, &v, &Guides { metrics: &lines, from: (left - scale(6, dpi)) as f32, dims: &dims }, &colors, &mode);
        });
        // Labels: the metrics at the left edge (pushed apart when lines are
        // close), the dimensions, the UPM.
        gdi::clip(dc, body);
        with_font(dc, small, || {
            let mut placed: Vec<(i32, &str, i32)> = metrics.iter().map(|(n, y)| (body.top + v.y(*y as f32).round() as i32 - lh / 2, *n, *y)).collect();
            placed.sort_by_key(|p| p.0);
            for i in 1..placed.len() {
                placed[i].0 = placed[i].0.max(placed[i - 1].0 + lh);
            }
            let (l, r) = (body.left + scale(12, dpi), body.left + left - scale(12, dpi));
            for (t, n, y) in placed {
                let lr = rect(l, t, r, t + lh);
                fill(dc, &lr, pal.back);
                gdi::text_color(dc, pal.dim);
                draw_text(dc, &crate::glyphs_page::tr_metric(n), &lr, DT_LEFT | DT_SINGLELINE | DT_NOPREFIX);
                gdi::text_color(dc, pal.text);
                draw_text(dc, &y.to_string(), &lr, DT_RIGHT | DT_SINGLELINE | DT_NOPREFIX);
            }
            gdi::text_color(dc, pal.dim);
            for d in &dims {
                let (ax, ay, bx, by) = (body.left as f32 + d.a.0, body.top as f32 + d.a.1, body.left as f32 + d.b.0, body.top as f32 + d.b.1);
                let tw = text_width(dc, &d.text);
                let r = if (ay - by).abs() < 0.5 {
                    let (l, rr) = (ax.min(bx).round() as i32, ax.max(bx).round() as i32);
                    let y = ay.round() as i32 - lh - scale(3, dpi);
                    // Shorter than its text: LSB to the left, RSB to the right.
                    let x = match d.side {
                        -1 if rr - l < tw + scale(8, dpi) => rr.min(l) - scale(6, dpi) - tw,
                        1 if rr - l < tw + scale(8, dpi) => rr.max(l) + scale(6, dpi),
                        _ => (l + rr) / 2 - tw / 2,
                    };
                    rect(x, y, x + tw + 1, y + lh)
                } else {
                    let cy = ((ay + by) / 2.0).round() as i32;
                    let x = ax.round() as i32 + scale(8, dpi);
                    rect(x, cy - lh / 2, x + tw + 1, cy + lh / 2 + 1)
                };
                draw_text(dc, &d.text, &r, DT_LEFT | DT_SINGLELINE | DT_NOPREFIX);
            }
        });
        // Units Per eM at the top right, the zoom at the bottom right: the
        // zoom is pixels per font unit (100 %: a unit is a pixel).
        with_font(dc, info, || {
            gdi::text_color(dc, pal.dim);
            let ih = line_height(dc);
            let (pr, pt) = (scale(20, dpi), scale(14, dpi));
            if m.upem > 0 {
                let r = rect(body.left, body.top + pt, body.right - pr, body.top + pt + ih);
                fill(dc, &rect(r.right - text_width(dc, &crate::i18n::trf("UnitsPerEmValue", &[&m.upem.to_string()])) - 4, r.top, r.right + 2, r.bottom), pal.back);
                draw_text(dc, &crate::i18n::trf("UnitsPerEmValue", &[&m.upem.to_string()]), &r, DT_RIGHT | DT_SINGLELINE | DT_NOPREFIX);
            }
            let pct = v.k * 100.0;
            let zoom = if pct < 10.0 { format!("{pct:.1}") } else { format!("{}", pct.round() as i64) };
            let text = crate::i18n::trf("ZoomValue", &[&zoom]);
            let r = rect(body.left, body.bottom - pt - ih, body.right - pr, body.bottom - pt);
            fill(dc, &rect(r.right - text_width(dc, &text) - 4, r.top, r.right + 2, r.bottom), pal.back);
            draw_text(dc, &text, &r, DT_RIGHT | DT_SINGLELINE | DT_NOPREFIX);
        });
        gdi::unclip(dc);
        // Show Nodes at the bottom left.
        self.nodes_w = widgets::switch_width(dc, ui, dpi, &tr("ShowNodes"));
        if let Some(r) = self.nodes_rect() {
            let r = rect(r.left, r.top - (self.geo.map_or(0, |g| g.body.bottom) - body.bottom), r.right, r.bottom - (self.geo.map_or(0, |g| g.body.bottom) - body.bottom));
            fill(dc, &r, pal.back);
            widgets::switch(dc, canvas, ui, pal, dpi, &r, self.nodes, true, &tr("ShowNodes"), self.hover_nodes);
        }
    }
}
