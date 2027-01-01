//! The outline panel of the Glyphs tab: the selected glyph as a technical
//! drawing (outline.rs) in a window over the tables, as the language panel
//! of the Coverage tab: it opens and closes with an animation, a light
//! shadow, a thin frame, a title row with the Unicode name and a close
//! button. Double click on a glyph or Enter opens it; Esc and the close
//! button close it; Left and Right go to the previous and the next glyph;
//! the buttons at the sides (shown when the mouse comes near) too;
//! Ctrl+wheel, Ctrl+plus/minus/0 and the buttons of the status bar zoom;
//! the Fill switch fills the glyph with the colour of the text, Space held
//! turns the fill over (filled / drawing with nodes); Space held or the
//! Hand button: the left button moves the drawing (letting Space go turns
//! the Hand button off too). The status bar at the bottom: Nodes, Fill,
//! Units Per eM, the Hand button, the zoom. Colour glyphs (COLR, SVG, CBDT, sbix) are drawn as images under
//! the guides.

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
/// Zoom: a share of the drawing fitted to the panel (1: the glyph and its
/// metrics fill it). The default ([Glyphs] OutlineZoom, percent), least,
/// most.
pub const ZOOM_START: f32 = 0.5;
pub const ZOOM_MIN: f32 = 0.05;
pub const ZOOM_MAX: f32 = 64.0;

/// What the mouse is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PHover {
    None,
    Close,
    Nodes,
    Fill,
    Hand,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Prev,
    Next,
}

/// What a click did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    None,
    Closed,
    Nodes,
    Fill,
    Hand,
    Zoomed,
    Prev,
    Next,
}

struct Anim {
    opening: bool,
    start: std::time::Instant,
}

#[derive(Clone, Copy)]
struct Geo {
    frame: RECT,
    title: RECT,
    close: RECT,
    /// The drawing (under the title row, the status bar over its bottom).
    body: RECT,
    status: RECT,
    zoom_in: RECT,
    zoom_out: RECT,
    zoom_reset: RECT,
    prev: RECT,
    next: RECT,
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
    /// Space held: the fill turned over (see `fill_on`); the left button
    /// moves the drawing.
    pub space: bool,
    /// The Fill switch: the glyph filled with the colour of the text, without
    /// its points ([Cache] GlyphFill).
    pub fill_on: bool,
    /// The Hand button pressed: the left button moves the drawing.
    pub hand_on: bool,
    /// Moving: the mouse and the font point in the middle where it began.
    pan: Option<((i32, i32), (f32, f32))>,
    pub hover: PHover,
    /// The mouse near the left (-1) or the right (1) side: its button shows.
    near: i8,
    /// The default zoom ([Glyphs] OutlineZoom).
    pub zoom_default: f32,
    /// Show Nodes (the viewer keeps it in [Cache] GlyphNodes); its switch
    /// at the left of the status bar, its width known once drawn.
    pub nodes: bool,
    nodes_w: i32,
    fill_w: i32,
    /// The Hand button: left of the zoom text, placed when drawn.
    hand: Option<RECT>,
    /// The colour of the glyph, 0xRRGGBB ([Glyphs] OutlineFill…Color).
    pub fill: u32,
    geo: Option<Geo>,
    fonts: Option<Fonts>,
}

impl Default for OutlinePanel {
    fn default() -> OutlinePanel {
        OutlinePanel { open: false, animate: false, anim: None, zoom: ZOOM_START, at: None, view: None, space: false, fill_on: false, hand_on: false, pan: None, hover: PHover::None, near: 0, zoom_default: ZOOM_START, nodes: true, nodes_w: 0, fill_w: 0, hand: None, fill: 0xC7DEF1, geo: None, fonts: None }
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
        self.space = false;
        self.hand_on = false;
        self.pan = None;
        self.hover = PHover::None;
        self.near = 0;
        self.anim = (self.animate && self.geo.is_some()).then(|| Anim { opening: false, start: std::time::Instant::now() });
        true
    }

    /// Another font: closed at once.
    pub fn reset(&mut self) {
        self.open = false;
        self.anim = None;
        self.space = false;
        self.hand_on = false;
    }

    /// Another glyph: in the middle again, at the same zoom.
    pub fn new_glyph(&mut self) {
        self.at = None;
    }

    /// The zoom now (kept in [Cache] OutlineZoom) and setting it.
    pub fn zoom_value(&self) -> f32 {
        self.zoom
    }

    pub fn set_zoom(&mut self, z: f32) {
        self.zoom = z.clamp(ZOOM_MIN, ZOOM_MAX);
    }

    /// Is (x, y) over the drawing (under the title row, above the status bar)?
    pub fn over_body(&self, x: i32, y: i32) -> bool {
        self.open && self.geo.is_some_and(|g| in_rect(&g.body, x, y) && y < g.status.top)
    }

    /// The drawing (under the title row, above the status bar), window coordinates.
    pub fn drawing(&self) -> Option<RECT> {
        let g = self.geo.filter(|_| self.open)?;
        Some(rect(g.body.left, g.body.top, g.body.right, g.status.top))
    }

    /// The glyph is drawn filled: the Fill switch, turned over by Space.
    pub fn solid(&self) -> bool {
        self.fill_on != self.space
    }

    /// The left button moves the drawing: Space held or the Hand button.
    pub fn hand_ready(&self) -> bool {
        self.space || self.hand_on
    }

    /// Space let go: the fill back, the Hand button off, moving over;
    /// true: moving was going on.
    pub fn space_up(&mut self) -> bool {
        self.space = false;
        self.hand_on = false;
        self.pan_end()
    }

    /// The left button down over the drawing with Space or the Hand
    /// button: moving begins.
    pub fn pan_start(&mut self, x: i32, y: i32) -> bool {
        // Not on the page buttons at the sides.
        self.hover_at(x, y);
        if !self.hand_ready() || !self.over_body(x, y) || self.hover != PHover::None {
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
        // The status bar: Show nodes on the left, Units Per eM in the middle,
        // the zoom, its up-down buttons and its reset button on the right.
        let status = rect(body.left, body.bottom - scale(36, dpi), body.right, body.bottom);
        let mid = (status.top + status.bottom) / 2;
        let bs = scale(28, dpi);
        let zoom_reset = rect(status.right - scale(12, dpi) - bs, mid - bs / 2, status.right - scale(12, dpi), mid - bs / 2 + bs);
        let (uw, uh) = (scale(18, dpi), scale(13, dpi));
        let ux = zoom_reset.left - scale(10, dpi) - uw;
        let zoom_in = rect(ux, mid - uh, ux + uw, mid);
        let zoom_out = rect(ux, mid, ux + uw, mid + uh);
        // The page buttons at the sides, in the middle of the drawing.
        let ps = scale(36, dpi);
        let pm = (body.top + status.top) / 2;
        let prev = rect(body.left + scale(12, dpi), pm - ps / 2, body.left + scale(12, dpi) + ps, pm - ps / 2 + ps);
        let next = rect(body.right - scale(12, dpi) - ps, pm - ps / 2, body.right - scale(12, dpi), pm - ps / 2 + ps);
        self.geo = Some(Geo { frame, title, close, body, status, zoom_in, zoom_out, zoom_reset, prev, next });
    }

    /// Is (x, y) over the open panel (the page under it takes no mouse)?
    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.open && self.geo.is_some_and(|g| in_rect(&g.frame, x, y))
    }

    /// The Nodes switch: at the left of the status bar.
    fn nodes_rect(&self) -> Option<RECT> {
        let g = self.geo?;
        let l = g.status.left + 17.min(g.status.right - g.status.left);
        Some(rect(l, g.status.top + 4, l + self.nodes_w.max(1), g.status.bottom - 4))
    }

    /// The Fill switch: right of Nodes.
    fn fill_rect(&self) -> Option<RECT> {
        let n = self.nodes_rect()?;
        let l = n.right + 24;
        Some(rect(l, n.top, l + self.fill_w.max(1), n.bottom))
    }

    /// The mouse moved; true: something changed (draw again).
    pub fn hover_at(&mut self, x: i32, y: i32) -> bool {
        let Some(g) = self.geo.filter(|_| self.open) else { return false };
        let at = |r: &RECT| in_rect(r, x, y);
        let h = if at(&g.close) {
            PHover::Close
        } else if self.nodes_rect().is_some_and(|r| at(&r)) && !self.fill_on {
            PHover::Nodes
        } else if self.fill_rect().is_some_and(|r| at(&r)) {
            PHover::Fill
        } else if self.hand.is_some_and(|r| at(&r)) {
            PHover::Hand
        } else if at(&g.zoom_in) {
            PHover::ZoomIn
        } else if at(&g.zoom_out) {
            PHover::ZoomOut
        } else if at(&g.zoom_reset) {
            PHover::ZoomReset
        } else if at(&g.prev) {
            PHover::Prev
        } else if at(&g.next) {
            PHover::Next
        } else {
            PHover::None
        };
        // Near a side of the drawing (above the status bar): its button.
        let reach = 100.min((g.body.right - g.body.left) / 3);
        let inside = y >= g.body.top && y < g.status.top;
        let near = if inside && x >= g.body.left && x < g.body.left + reach {
            -1
        } else if inside && x < g.body.right && x >= g.body.right - reach {
            1
        } else {
            0
        };
        let changed = h != self.hover || near != self.near;
        (self.hover, self.near) = (h, near);
        changed
    }

    /// Is the mouse over a button of the panel (the hand cursor)?
    pub fn is_button(&self) -> bool {
        self.hover != PHover::None
    }

    pub fn click(&mut self, x: i32, y: i32) -> Click {
        if !self.open {
            return Click::None;
        }
        self.hover_at(x, y);
        match self.hover {
            PHover::Close => {
                self.close();
                Click::Closed
            }
            PHover::Nodes => Click::Nodes,
            PHover::Fill => Click::Fill,
            PHover::Hand => {
                self.hand_on = !self.hand_on;
                Click::Hand
            }
            PHover::ZoomIn => {
                self.zoom(Some(1), None);
                Click::Zoomed
            }
            PHover::ZoomOut => {
                self.zoom(Some(-1), None);
                Click::Zoomed
            }
            PHover::ZoomReset => {
                self.zoom(None, None);
                Click::Zoomed
            }
            PHover::Prev => Click::Prev,
            PHover::Next => Click::Next,
            PHover::None => Click::None,
        }
    }

    /// The side of the page button clicked last: -1 previous, 1 next.
    pub fn click_side(&self) -> i32 {
        if self.hover == PHover::Prev { -1 } else { 1 }
    }

    pub fn tip(&self) -> Option<(usize, String)> {
        let key = match self.hover {
            PHover::Close => "CloseTip",
            PHover::ZoomIn => "ZoomInTip",
            PHover::ZoomOut => "ZoomOutTip",
            PHover::ZoomReset => "ZoomResetTip",
            PHover::Hand => "HandTip",
            PHover::Prev => "PrevGlyphTip",
            PHover::Next => "NextGlyphTip",
            _ => return None,
        };
        Some((6 << 28 | self.hover as usize, tr(key)))
    }

    /// Zoom by `steps` (×1.25 each) keeping the point under (x, y) (None:
    /// the middle); None steps: the whole drawing again.
    pub fn zoom(&mut self, steps: Option<i32>, at: Option<(i32, i32)>) {
        let Some(steps) = steps else {
            self.zoom = self.zoom_default;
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
        let g = Geo {
            frame: mv(g0.frame),
            title: mv(g0.title),
            close: mv(g0.close),
            body: mv(g0.body),
            status: mv(g0.status),
            zoom_in: mv(g0.zoom_in),
            zoom_out: mv(g0.zoom_out),
            zoom_reset: mv(g0.zoom_reset),
            prev: mv(g0.prev),
            next: mv(g0.next),
        };
        let fr = g.frame;
        gdi::flush();
        // The tab bar stays as it is: nothing is drawn over it. The panel
        // ends on the line of the tool bar: moving, it goes under the tool
        // bar, which is kept and put back.
        let top = g0.frame.top + 1;
        let area = rect(0, top, canvas.w, canvas.h);
        let kept = (alpha < 1.0).then(|| widgets::snapshot(canvas, &area));
        let bottom = (toolbar_top + 1).min(canvas.h);
        let tool_bar = rect(0, bottom, canvas.w, canvas.h);
        let under = widgets::snapshot(canvas, &tool_bar);
        fill(dc, &fr, pal.line);
        fill(dc, &rect(fr.left + 1, fr.top + 1, fr.right - 1, fr.bottom - 1), pal.back);
        with_font(dc, title_f, || {
            gdi::text_color(dc, pal.text);
            draw_text(dc, &shown.title, &g.title, gdi::LINE);
        });
        fill(dc, &rect(fr.left + 1, g.body.top - 1, fr.right - 1, g.body.top), pal.line);
        let close_hot = self.hover == PHover::Close;
        if close_hot {
            fill(dc, &g.close, pal.hover);
        }
        gdi::flush();
        widgets::icon(canvas, icons::X, &g.close, scale(16, dpi), if close_hot { pal.text } else { pal.dim }, &fr);
        let upem = self.paint_body(dc, canvas, pal, dpi, glyphs, shown, &g, label, ui);
        self.paint_status(dc, canvas, pal, dpi, &g, info, ui, upem);
        // The tool bar back; the shadow of the panel, as that of the menus,
        // over the page and the tool bar.
        gdi::flush();
        widgets::fade_over(canvas, &tool_bar, &under, 0.0);
        let dark = pal.back & 0xFF < 0x80;
        widgets::panel_shadow(canvas, &rect(fr.left, fr.top, fr.right, fr.bottom.min(bottom)), dpi, dark, &area);
        if let Some(kept) = kept {
            widgets::fade_over(canvas, &area, &kept, alpha);
        }
    }

    /// The drawing; returns Units Per eM (None: nothing drawn).
    #[allow(clippy::too_many_arguments)]
    fn paint_body(&mut self, dc: HDC, canvas: Canvas, pal: &Palette, dpi: i32, glyphs: Option<&mut Glyphs>, shown: &Shown, g: &Geo, small: HFONT, ui: HFONT) -> Option<i32> {
        // The drawing ends at the status bar.
        let body = &rect(g.body.left, g.body.top, g.body.right, g.status.top);
        let message = |key: &str| {
            with_font(dc, ui, || {
                gdi::text_color(dc, pal.dim);
                let p = scale(17, dpi);
                draw_text(dc, &tr(key), &rect(body.left + p, body.top + p, body.right - p, body.bottom - p), gdi::WRAP);
            });
        };
        let gl = glyphs?;
        let Some(gid) = shown.gid else {
            message("OutlineNoGlyph");
            return None;
        };
        let m = gl.metrics;
        let upem = m.upem.max(1);
        gl.set_foreground(pal.text);
        // A colour glyph: its picture (at 64 px to find out, then at the size
        // drawn); its box and advance from the picture when it has no outline.
        let color = gl.render(gid, 64).filter(|b| !b.bgra.is_empty()).is_some();
        let mut o = match gl.outline(gid) {
            Some(o) => o,
            None if color => outline::Outline::default(),
            None => {
                message("OutlineBitmap");
                return Some(m.upem);
            }
        };
        if color && o.contours.is_empty() {
            if let Some(b) = gl.render(gid, 256) {
                let k = upem as f32 / 256.0;
                o.image_box = Some((b.left as f32 * k, (b.top - b.h as i32) as f32 * k, (b.left + b.w as i32) as f32 * k, b.top as f32 * k));
                if o.advance == 0.0 {
                    o.advance = b.advance as f32 * k;
                }
            }
        }
        let rgb = |c: u32| (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16) & 0xFF;
        // Metric lines: (name, font y).
        let mut metrics: Vec<(&str, i32)> = vec![("ascender", m.ascender)];
        metrics.extend(m.cap_height.map(|c| ("cap height", c)));
        metrics.extend(m.x_height.map(|x| ("x-height", x)));
        metrics.push(("baseline", 0));
        metrics.push(("descender", m.descender));
        // Room around the drawing: the metric labels on the left, the
        // dimensions below and on the right.
        let lh = with_font(dc, small, || line_height(dc));
        let label_w = with_font(dc, small, || metrics.iter().map(|(n, v)| text_width(dc, &format!("{}  {v}", crate::glyphs_page::tr_metric(n)))).max().unwrap_or(0));
        let (w, h) = (body.right - body.left, body.bottom - body.top);
        let (left, right, top, bottom) = (label_w + scale(28, dpi), scale(110, dpi), lh + scale(20, dpi), 2 * lh + scale(40, dpi));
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
        let colors = Colors { back: rgb(pal.back), text: rgb(pal.text), dim: rgb(pal.dim), line: rgb(pal.line), accent: rgb(pal.accent), fill: self.fill };
        // Nodes as large as when the em is 700 px and more, smaller below.
        let hair = dpi as f32 / 96.0;
        let node_k = (upem as f32 * v.k / (700.0 * hair)).min(1.0);
        let mode = outline::Mode { hair, solid: self.solid(), nodes: self.nodes, node_k, fill: !color };
        gdi::flush();
        if color {
            draw_picture(canvas, gl, gid, &v, upem, body);
        }
        let part = (body.left.max(0) as usize, body.top.max(0) as usize, (body.right.min(canvas.w) - body.left.max(0)).max(0) as usize, (body.bottom.min(canvas.h) - body.top.max(0)).max(0) as usize);
        let bits = unsafe { std::slice::from_raw_parts_mut(canvas.bits, (canvas.w * canvas.h) as usize) };
        outline::with_pixmap(bits, canvas.w as usize, part, |pm| {
            outline::draw(pm, &o, &v, &Guides { metrics: &lines, from: (left - scale(6, dpi)) as f32, dims: &dims }, &colors, &mode);
        });
        // Labels: the metrics at the left edge (pushed apart when lines are
        // close; on plates with room around the text), the dimensions.
        gdi::clip(dc, body);
        with_font(dc, small, || {
            let mut placed: Vec<(i32, &str, i32)> = metrics.iter().map(|(n, y)| (body.top + v.y(*y as f32).round() as i32 - lh / 2, *n, *y)).collect();
            placed.sort_by_key(|p| p.0);
            for i in 1..placed.len() {
                placed[i].0 = placed[i].0.max(placed[i - 1].0 + lh);
            }
            let (l, r) = (body.left + scale(12, dpi), body.left + left - scale(12, dpi));
            let (px, pb) = (scale(3, dpi), scale(2, dpi));
            for (t, n, y) in placed {
                let lr = rect(l, t, r, t + lh);
                fill(dc, &rect(l - px, t, r + px, t + lh + pb), pal.back);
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
        gdi::unclip(dc);
        // The page buttons: when the mouse is near a side.
        for (side, r, shape, hv) in [(-1, g.prev, icons::CHEVRON_LEFT, PHover::Prev), (1, g.next, icons::CHEVRON_RIGHT, PHover::Next)] {
            if self.near != side && self.hover != hv {
                continue;
            }
            let hot = self.hover == hv;
            fill(dc, &r, pal.line);
            fill(dc, &rect(r.left + 1, r.top + 1, r.right - 1, r.bottom - 1), if hot { pal.hover } else { pal.back });
            gdi::flush();
            widgets::icon(canvas, shape, &r, scale(20, dpi), if hot { pal.text } else { pal.dim }, body);
        }
        Some(m.upem)
    }

    /// The status bar over the bottom of the drawing.
    #[allow(clippy::too_many_arguments)]
    fn paint_status(&mut self, dc: HDC, canvas: Canvas, pal: &Palette, dpi: i32, g: &Geo, info: HFONT, ui: HFONT, upem: Option<i32>) {
        let s = g.status;
        fill(dc, &s, pal.back);
        fill(dc, &rect(s.left, s.top, s.right, s.top + 1), pal.line);
        self.nodes_w = widgets::switch_width(dc, ui, dpi, &tr("ShowNodes"));
        self.fill_w = widgets::switch_width(dc, ui, dpi, &tr("FillSwitch"));
        // While opening or closing the status bar moves with the panel.
        let dy = s.top - self.geo.map_or(s.top, |g0| g0.status.top);
        let moved = |r: RECT| rect(r.left, r.top + dy, r.right, r.bottom + dy);
        if let Some(r) = self.nodes_rect() {
            // Filled: no nodes, the switch grey.
            widgets::switch(dc, canvas, ui, pal, dpi, &moved(r), self.nodes, !self.fill_on, &tr("ShowNodes"), self.hover == PHover::Nodes);
        }
        if let Some(r) = self.fill_rect() {
            widgets::switch(dc, canvas, ui, pal, dpi, &moved(r), self.fill_on, true, &tr("FillSwitch"), self.hover == PHover::Fill);
        }
        let pct = self.zoom * 100.0;
        let zoom = if pct < 10.0 { format!("{pct:.1}") } else { format!("{}", pct.round() as i64) };
        let zoom = crate::i18n::trf("ZoomValue", &[&zoom]);
        // The Hand button left of the zoom text.
        let zoom_right = g.zoom_in.left - scale(8, dpi);
        let zw = with_font(dc, info, || text_width(dc, &zoom));
        let bs = g.zoom_reset.bottom - g.zoom_reset.top;
        let hl = zoom_right - zw - scale(16, dpi) - bs;
        // `g` moves with the panel; the mouse is matched with its place when open.
        let hand = rect(hl, g.zoom_reset.top, hl + bs, g.zoom_reset.bottom);
        self.hand = Some(rect(hand.left, hand.top - dy, hand.right, hand.bottom - dy));
        if self.hand_on {
            // Pressed: a darker plate with a frame.
            fill(dc, &hand, pal.line);
            fill(dc, &rect(hand.left + 1, hand.top + 1, hand.right - 1, hand.bottom - 1), icons::mix(pal.hover, pal.line, 128));
        } else if self.hover == PHover::Hand {
            fill(dc, &hand, pal.hover);
        }
        with_font(dc, info, || {
            gdi::text_color(dc, pal.dim);
            if let Some(u) = upem.filter(|&u| u > 0) {
                draw_text(dc, &crate::i18n::trf("UnitsPerEmValue", &[&u.to_string()]), &s, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            }
            draw_text(dc, &zoom, &rect(s.left, s.top, zoom_right, s.bottom), DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        });
        // The up-down buttons and the reset button of the zoom.
        for (r, hv) in [(g.zoom_in, PHover::ZoomIn), (g.zoom_out, PHover::ZoomOut), (g.zoom_reset, PHover::ZoomReset)] {
            if self.hover == hv {
                fill(dc, &r, pal.hover);
            }
        }
        gdi::flush();
        let col = |hv: PHover| if self.hover == hv { pal.text } else { pal.dim };
        widgets::icon(canvas, icons::CHEVRON_UP, &g.zoom_in, scale(14, dpi), col(PHover::ZoomIn), &s);
        widgets::icon(canvas, icons::CHEVRON_DOWN, &g.zoom_out, scale(14, dpi), col(PHover::ZoomOut), &s);
        widgets::icon(canvas, icons::ROTATE_CCW, &g.zoom_reset, scale(16, dpi), col(PHover::ZoomReset), &s);
        // The hand: blue while Space is held.
        let hand_col = if self.space { pal.accent } else if self.hand_on || self.hover == PHover::Hand { pal.text } else { pal.dim };
        widgets::icon(canvas, icons::HAND, &hand, scale(16, dpi), hand_col, &s);
    }
}

/// A colour glyph (its picture from `Glyphs::render`) at the view: drawn at
/// the em size of the view (at most 1024 px, then enlarged smoothly).
fn draw_picture(canvas: Canvas, gl: &mut Glyphs, gid: u32, v: &View, upem: i32, clip: &RECT) {
    let em = upem as f32 * v.k;
    // A colour bitmap (CBDT, sbix) larger than its largest strike: its own
    // pixels, enlarged as squares (smoothing would only blur them).
    if let Some((s, ppem)) = gl.strike(gid) {
        let f = em / ppem.max(1) as f32;
        if f >= 1.0 && s.w > 0 && s.h > 0 {
            let (ox, oy) = (clip.left as f32 + v.x(0.0) + s.left as f32 * f, clip.top as f32 + v.y(0.0) - s.top as f32 * f);
            let (x0, y0) = (ox.floor().max(clip.left as f32) as i32, oy.floor().max(clip.top as f32) as i32);
            let (x1, y1) = ((ox + s.w as f32 * f).ceil().min(clip.right as f32) as i32, (oy + s.h as f32 * f).ceil().min(clip.bottom as f32) as i32);
            for y in y0..y1 {
                let sy = ((y as f32 + 0.5 - oy) / f).floor() as i32;
                if sy < 0 || sy >= s.h as i32 {
                    continue;
                }
                for x in x0..x1 {
                    let sx = ((x as f32 + 0.5 - ox) / f).floor() as i32;
                    if sx < 0 || sx >= s.w as i32 {
                        continue;
                    }
                    let o = (sy as usize * s.w + sx as usize) * 4;
                    if s.bgra[o + 3] > 0 {
                        canvas.blend_premul(x, y, s.bgra[o] as u32, s.bgra[o + 1] as u32, s.bgra[o + 2] as u32, s.bgra[o + 3] as u32, clip);
                    }
                }
            }
            return;
        }
    }
    let px = em.round().clamp(8.0, 1024.0) as u32;
    let Some(b) = gl.render(gid, px) else { return };
    if b.bgra.is_empty() || b.w == 0 || b.h == 0 {
        return;
    }
    // Picture pixels per screen pixel.
    let f = em / px as f32;
    let (ox, oy) = (clip.left as f32 + v.x(0.0) + b.left as f32 * f, clip.top as f32 + v.y(0.0) - b.top as f32 * f);
    let (x0, y0) = (ox.floor().max(clip.left as f32) as i32, oy.floor().max(clip.top as f32) as i32);
    let (x1, y1) = ((ox + b.w as f32 * f).ceil().min(clip.right as f32) as i32, (oy + b.h as f32 * f).ceil().min(clip.bottom as f32) as i32);
    let at = |x: i32, y: i32| -> [f32; 4] {
        let (x, y) = (x.clamp(0, b.w as i32 - 1) as usize, y.clamp(0, b.h as i32 - 1) as usize);
        let o = (y * b.w + x) * 4;
        [b.bgra[o] as f32, b.bgra[o + 1] as f32, b.bgra[o + 2] as f32, b.bgra[o + 3] as f32]
    };
    for y in y0..y1 {
        for x in x0..x1 {
            // Bilinear: premultiplied pixels mix without dark edges.
            let (sx, sy) = ((x as f32 + 0.5 - ox) / f - 0.5, (y as f32 + 0.5 - oy) / f - 0.5);
            if sx < -1.0 || sy < -1.0 || sx > b.w as f32 || sy > b.h as f32 {
                continue;
            }
            let (ix, iy) = (sx.floor() as i32, sy.floor() as i32);
            let (tx, ty) = (sx - ix as f32, sy - iy as f32);
            let outside = |x: i32, y: i32| x < 0 || y < 0 || x >= b.w as i32 || y >= b.h as i32;
            let px = |x: i32, y: i32| if outside(x, y) { [0.0; 4] } else { at(x, y) };
            let (p00, p10, p01, p11) = (px(ix, iy), px(ix + 1, iy), px(ix, iy + 1), px(ix + 1, iy + 1));
            let mut c = [0u32; 4];
            for k in 0..4 {
                let top = p00[k] + (p10[k] - p00[k]) * tx;
                let bot = p01[k] + (p11[k] - p01[k]) * tx;
                c[k] = (top + (bot - top) * ty).round().clamp(0.0, 255.0) as u32;
            }
            if c[3] > 0 {
                canvas.blend_premul(x, y, c[0], c[1], c[2], c[3], clip);
            }
        }
    }
}
