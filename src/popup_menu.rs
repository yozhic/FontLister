//! A pop-up menu drawn by the plugin: rows with Lucide icons in the colours
//! of the theme (the menu of Windows has no icons of its own and no dark
//! theme in a plugin window). It runs like TrackPopupMenu: shown at a point
//! on the screen, it returns the row chosen (None: closed without a
//! choice). Mouse: a row under the mouse is lit, a click chooses it, a
//! click elsewhere closes the menu. Keys: Up, Down, Home, End move, Enter
//! chooses, Esc closes.
//!
//! A list (`show_list`, the drop-down boxes of Settings) is a menu of at
//! most 20 rows with a scroll bar of its own: the wheel, the bar (drag the
//! thumb, click the track), PgUp, PgDn and the first letters of a row
//! (typed within a second) scroll it; the row chosen before has a check
//! mark and is in view when the list opens.
//!
//! The window is layered (per-pixel alpha): rounded corners and a soft
//! shadow (`widgets::menu_compose`), rows of 22 px as in the menus of
//! Windows 11.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::gdi::{self, Palette, draw_text, fill, rect, scale, text_width, with_font};
use crate::icons;
use crate::wide::wide;
use crate::widgets;

/// A menu is open: the keyboard hook leaves the keys to it.
pub static ACTIVE: AtomicBool = AtomicBool::new(false);

const CLASS: &str = "FontListerMenu";

/// A row of the menu, or a separator line.
pub struct Item {
    pub icon: Option<icons::Icon>,
    pub text: String,
    pub enabled: bool,
    pub separator: bool,
}

impl Item {
    pub fn new(icon: icons::Icon, text: impl Into<String>) -> Item {
        Item { icon: Some(icon), text: text.into(), enabled: true, separator: false }
    }

    /// A row without an icon (a menu without icons has no icon column).
    pub fn text(text: impl Into<String>) -> Item {
        Item { icon: None, text: text.into(), enabled: true, separator: false }
    }

    pub fn separator() -> Item {
        Item { icon: None, text: String::new(), enabled: false, separator: true }
    }

    pub fn enabled(mut self, on: bool) -> Item {
        self.enabled = on;
        self
    }

    fn can_choose(&self) -> bool {
        self.enabled && !self.separator
    }
}

/// Sizes at 96 dpi: a row, a separator, the padding above and below the rows.
const ROW: i32 = 22;
const SEP: i32 = 9;
const PAD: i32 = 4;
/// A list: rows in view at most; the scroll bar: width, room on its right.
const LIST_ROWS: i32 = 20;
const BAR_W: i32 = 6;
const BAR_PAD: i32 = 3;

struct State {
    hwnd: HWND,
    items: Vec<Item>,
    pal: Palette,
    dark: bool,
    font: HFONT,
    dpi: i32,
    /// Top of each row in the body; the last one is the bottom of the rows.
    tops: Vec<i32>,
    /// The body (the menu itself) inside the window: left, top, width, height.
    body: (i32, i32, i32, i32),
    /// The window on the screen: left, top, width, height.
    win: (i32, i32, i32, i32),
    hover: Option<usize>,
    /// Some: the menu is over (Some(row) chosen, None closed).
    done: Option<Option<usize>>,
    /// A list (type-ahead, PgUp, PgDn).
    list: bool,
    /// Pixels of the rows scrolled up out of view.
    scroll: i32,
    /// The thumb is dragged: the mouse y and the scroll at the press.
    drag: Option<(i32, i32)>,
    /// Type-ahead: the letters typed, the time of the last one.
    typed: String,
    typed_at: Option<std::time::Instant>,
}

impl State {
    /// The rows in view: top and bottom in the window.
    fn view(&self) -> (i32, i32) {
        view(self.body, self.dpi)
    }

    fn max_scroll(&self) -> i32 {
        max_scroll(self.body, &self.tops, self.dpi)
    }

    fn bar(&self) -> Option<(RECT, RECT)> {
        bar(self.body, &self.tops, self.dpi, self.scroll)
    }

    fn set_scroll(&mut self, v: i32) -> bool {
        let v = v.clamp(0, self.max_scroll());
        let ch = v != self.scroll;
        self.scroll = v;
        ch
    }

    /// Scroll so that row `i` is in view.
    fn show_row(&mut self, i: usize) {
        let (t, b) = self.view();
        let (rt, rb) = (self.body.1 + self.tops[i] - self.scroll, self.body.1 + self.tops[i + 1] - self.scroll);
        if rt < t {
            self.set_scroll(self.scroll - (t - rt));
        } else if rb > b {
            self.set_scroll(self.scroll + (rb - b));
        }
    }
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Show the menu at `at` (screen): Ok(the row chosen, None: closed);
/// Err: the window could not be made (the caller shows the menu of Windows).
pub fn show(owner: HWND, at: POINT, items: Vec<Item>, pal: &Palette, dark: bool, font: HFONT, dpi: i32) -> Result<Option<usize>, ()> {
    run(owner, at, at.y, 0, items, None, false, pal, dark, font, dpi)
}

/// A drop-down list under `drop` (screen; above it when it does not fit
/// below), at least as wide: Ok(the row chosen, None: closed); Err: the
/// window could not be made. `checked`: the row chosen before (a check
/// mark, in view and lit); `rule`: a line after this row.
#[allow(clippy::too_many_arguments)]
pub fn show_list(owner: HWND, drop: RECT, rows: &[String], checked: Option<usize>, rule: Option<usize>, pal: &Palette, dark: bool, font: HFONT, dpi: i32) -> Result<Option<usize>, ()> {
    let mut items = Vec::new();
    let mut map = Vec::new();
    for (i, t) in rows.iter().enumerate() {
        let mut it = Item::text(t.clone());
        if Some(i) == checked {
            it.icon = Some(icons::CHECK);
        }
        items.push(it);
        map.push(Some(i));
        if Some(i) == rule {
            items.push(Item::separator());
            map.push(None);
        }
    }
    let at = POINT { x: drop.left, y: drop.bottom };
    let row = checked.and_then(|c| map.iter().position(|m| *m == Some(c)));
    let got = run(owner, at, drop.top, drop.right - drop.left, items, row, true, pal, dark, font, dpi)?;
    Ok(got.and_then(|i| map.get(i).copied().flatten()))
}

#[allow(clippy::too_many_arguments)]
fn run(owner: HWND, at: POINT, above: i32, min_w: i32, items: Vec<Item>, checked: Option<usize>, list: bool, pal: &Palette, dark: bool, font: HFONT, dpi: i32) -> Result<Option<usize>, ()> {
    if !items.iter().any(Item::can_choose) {
        return Ok(None);
    }
    let class = wide(CLASS);
    let module = crate::ini::module_handle();
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(menu_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: module,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        // Already registered by another menu: fine.
        RegisterClassExW(&wc);
    }
    // Size: the icon column, the longest text, room on the right.
    let dc = unsafe { GetDC(owner) };
    let text_w = with_font(dc, font, || items.iter().map(|i| text_width(dc, &i.text)).max().unwrap_or(0));
    unsafe { ReleaseDC(owner, dc) };
    let tops = row_tops(&items, dpi);
    let full = tops.last().copied().unwrap_or(0) + scale(PAD, dpi);
    // A list: at most LIST_ROWS rows in view, the scroll bar beside them.
    let mut h = if list { full.min(scale(2 * PAD + LIST_ROWS * ROW, dpi)) } else { full };
    let bar = if h < full { scale(BAR_W + BAR_PAD + 4, dpi) } else { 0 };
    let w = (scale(PAD + icon_column(&items), dpi) + text_w + scale(28, dpi) + bar).max(scale(180, dpi)).max(min_w);
    // On the monitor: the menu goes left or up when it does not fit.
    let (mut x, mut y) = (at.x, at.y);
    unsafe {
        let mon = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) != 0 {
            let r = mi.rcWork;
            if x + w > r.right {
                x = (x - w).max(r.left);
            }
            if list {
                // Below or above the box, where there is more room; no
                // higher than that room.
                let (down, up) = (r.bottom - at.y, above - r.top);
                if h > down && up > down {
                    h = h.min(up);
                    y = above - h;
                } else {
                    h = h.min(down);
                }
            } else if y + h > r.bottom {
                y = (y - h).max(r.top);
            }
        }
    }
    let (ms, mt, mb) = widgets::menu_margins(dpi);
    let win = (x - ms, y - mt, w + 2 * ms, h + mt + mb);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED,
            class.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            win.0,
            win.1,
            win.2,
            win.3,
            owner,
            std::ptr::null_mut(),
            module,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        return Err(());
    }
    STATE.with(|s| {
        let mut st = State { hwnd, items, pal: *pal, dark, font, dpi, tops, body: (ms, mt, w, h), win, hover: None, done: None, list, scroll: 0, drag: None, typed: String::new(), typed_at: None };
        // The row chosen before: lit, in view with a few rows above it.
        if let Some(c) = checked.filter(|&c| st.items.get(c).is_some_and(Item::can_choose)) {
            st.hover = Some(c);
            st.set_scroll(st.tops[c] - st.tops[0] - scale(3 * ROW, dpi));
            st.show_row(c);
        }
        *s.borrow_mut() = Some(st)
    });
    if !render() {
        STATE.with(|s| s.borrow_mut().take());
        unsafe { DestroyWindow(hwnd) };
        return Err(());
    }
    ACTIVE.store(true, Ordering::SeqCst);
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetCapture(hwnd);
        SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_ARROW));
    }
    // The loop of the menu: keys go to it, the rest is dispatched.
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        if STATE.with(|s| s.borrow().as_ref().is_none_or(|st| st.done.is_some())) {
            break;
        }
        let r = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
        if r == 0 || r == -1 {
            // WM_QUIT: closed; the quit message is posted again for the owner.
            if r == 0 {
                unsafe { PostQuitMessage(msg.wParam as i32) };
            }
            finish(None);
            break;
        }
        match msg.message {
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                key(msg.wParam as u16);
                // A list takes letters too (type-ahead).
                if list && msg.message == WM_KEYDOWN {
                    unsafe { TranslateMessage(&msg) };
                }
                continue;
            }
            WM_CHAR if list => {
                type_ahead(msg.wParam as u32);
                continue;
            }
            // The wheel goes to the window with the focus: the list takes it.
            WM_MOUSEWHEEL if list => {
                wheel(((msg.wParam >> 16) & 0xFFFF) as u16 as i16 as i32);
                continue;
            }
            WM_CHAR | WM_SYSCHAR | WM_KEYUP | WM_SYSKEYUP => continue,
            _ => {}
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    ACTIVE.store(false, Ordering::SeqCst);
    unsafe {
        if GetCapture() == hwnd {
            ReleaseCapture();
        }
        DestroyWindow(hwnd);
    }
    Ok(STATE.with(|s| s.borrow_mut().take()).and_then(|st| st.done.flatten()))
}

fn finish(choice: Option<usize>) {
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            if st.done.is_none() {
                st.done = Some(choice);
            }
        }
    });
}

fn set_hover(row: Option<usize>) {
    let changed = STATE.with(|s| {
        let mut b = s.borrow_mut();
        let Some(st) = b.as_mut() else { return false };
        let row = row.filter(|&i| st.items.get(i).is_some_and(Item::can_choose));
        let ch = st.hover != row;
        st.hover = row;
        ch
    });
    if changed {
        render();
    }
}

fn key(vk: u16) {
    let next = STATE.with(|s| {
        let mut b = s.borrow_mut();
        let st = b.as_mut()?;
        let n = st.items.len();
        // The next row that can be chosen in direction `by`, round the end.
        let step = |from: Option<usize>, by: isize| -> Option<usize> {
            let mut i = from.unwrap_or(if by > 0 { n - 1 } else { 0 });
            for _ in 0..n {
                i = (i as isize + by).rem_euclid(n as isize) as usize;
                if st.items[i].can_choose() {
                    return Some(i);
                }
            }
            None
        };
        // A page of rows: PgUp, PgDn.
        let page = |from: Option<usize>, by: isize| -> Option<usize> {
            let (t, b) = st.view();
            let rows = ((b - t) / scale(ROW, st.dpi)).max(1) as isize - 1;
            let mut i = from.map_or(if by > 0 { 0 } else { n as isize - 1 }, |f| f as isize + by * rows.max(1));
            i = i.clamp(0, n as isize - 1);
            // The nearest row that can be chosen, in the direction, else back.
            let fwd = (i as usize..n).chain((0..i as usize).rev());
            let back = (0..=i as usize).rev().chain(i as usize + 1..n);
            let mut it: Box<dyn Iterator<Item = usize>> = if by > 0 { Box::new(back) } else { Box::new(fwd) };
            it.find(|&k| st.items[k].can_choose())
        };
        let typing = st.list && !st.typed.is_empty() && st.typed_at.is_some_and(|t| t.elapsed().as_millis() < 1000);
        let next = match vk {
            VK_DOWN => step(st.hover, 1),
            VK_UP => step(st.hover, -1),
            VK_HOME => step(None, 1),
            VK_END => step(None, -1),
            VK_NEXT if st.list => page(st.hover, 1),
            VK_PRIOR if st.list => page(st.hover, -1),
            // A space within a name typed: a letter of it.
            VK_SPACE if typing => None,
            VK_RETURN | VK_SPACE => {
                if st.hover.is_some() {
                    st.done = Some(st.hover);
                }
                None
            }
            VK_ESCAPE | VK_MENU | VK_TAB | VK_APPS => {
                st.done = Some(None);
                None
            }
            _ => None,
        };
        if let Some(i) = next {
            st.show_row(i);
        }
        next
    });
    if next.is_some() {
        set_hover(next);
        render();
    }
}

/// A letter typed in a list: the first row that begins with the letters
/// typed within a second; the same letter again: the next such row.
fn type_ahead(c: u32) {
    let Some(ch) = char::from_u32(c).filter(|c| !c.is_control()) else { return };
    let next = STATE.with(|s| {
        let mut b = s.borrow_mut();
        let st = b.as_mut()?;
        if st.typed_at.is_none_or(|t| t.elapsed().as_millis() >= 1000) {
            st.typed.clear();
        }
        st.typed_at = Some(std::time::Instant::now());
        st.typed.extend(ch.to_lowercase());
        let n = st.items.len();
        let starts = |i: usize, p: &str| st.items[i].can_choose() && st.items[i].text.to_lowercase().starts_with(p);
        let first = st.typed.chars().next()?;
        let found = if st.typed.chars().all(|c| c == first) {
            // One letter (again): the next row of it after the lit one.
            let p = first.to_string();
            let from = st.hover.map_or(0, |h| h + 1);
            (0..n).map(|k| (from + k) % n).find(|&k| starts(k, &p))
        } else {
            // More letters: the lit row if it still fits, else the next one.
            let from = st.hover.unwrap_or(0);
            (0..n).map(|k| (from + k) % n).find(|&k| starts(k, &st.typed))
        };
        let i = found?;
        st.show_row(i);
        Some(i)
    });
    if next.is_some() {
        set_hover(next);
        render();
    }
}

/// The wheel over a list: three rows a notch.
fn wheel(delta: i32) {
    let ch = STATE.with(|s| {
        let mut b = s.borrow_mut();
        let Some(st) = b.as_mut() else { return false };
        let by = -delta * 3 * scale(ROW, st.dpi) / 120;
        st.set_scroll(st.scroll + by)
    });
    if ch {
        // The row under the mouse now.
        let mut p = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut p) };
        let (wx, wy) = STATE.with(|s| s.borrow().as_ref().map_or((0, 0), |st| (st.win.0, st.win.1)));
        STATE.with(|s| {
            if let Some(st) = s.borrow_mut().as_mut() {
                st.hover = None;
            }
        });
        set_hover(row_at(p.x - wx, p.y - wy));
        render();
    }
}

/// The row at a point of the menu window (rows that cannot be chosen too).
fn row_at(x: i32, y: i32) -> Option<usize> {
    STATE.with(|s| {
        let b = s.borrow();
        let st = b.as_ref()?;
        let (bl, bt, bw, _) = st.body;
        let (vt, vb) = st.view();
        if y < vt || y >= vb || st.bar().is_some_and(|(tr, _)| x >= tr.left - scale(BAR_PAD, st.dpi)) {
            return None;
        }
        let (x, y) = (x - bl, y - bt + st.scroll);
        if x < 0 || x >= bw {
            return None;
        }
        st.tops.windows(2).position(|t| y >= t[0] && y < t[1])
    })
}

fn in_body(x: i32, y: i32) -> bool {
    STATE.with(|s| {
        s.borrow().as_ref().is_some_and(|st| {
            let (l, t, w, h) = st.body;
            gdi::in_rect(&rect(l, t, l + w, t + h), x, y)
        })
    })
}

fn xy(lparam: LPARAM) -> (i32, i32) {
    ((lparam & 0xFFFF) as u16 as i16 as i32, ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32)
}

unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => {
            let (x, y) = xy(lparam);
            // Dragging the thumb: the rows follow it.
            let dragged = STATE.with(|s| {
                let mut b = s.borrow_mut();
                let st = b.as_mut()?;
                let (y0, s0) = st.drag?;
                let (track, thumb) = st.bar()?;
                let room = (track.bottom - track.top) - (thumb.bottom - thumb.top);
                let v = if room > 0 { s0 + ((y - y0) as i64 * st.max_scroll() as i64 / room as i64) as i32 } else { s0 };
                Some(st.set_scroll(v))
            });
            match dragged {
                Some(true) => {
                    render();
                }
                Some(false) => {}
                None => set_hover(row_at(x, y)),
            }
            0
        }
        WM_LBUTTONUP if STATE.with(|s| s.borrow().as_ref().is_some_and(|st| st.drag.is_some())) => {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.drag = None;
                }
            });
            0
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let (x, y) = xy(lparam);
            let row = row_at(x, y);
            let ok = STATE.with(|s| s.borrow().as_ref().is_some_and(|st| row.is_some_and(|i| st.items[i].can_choose())));
            if ok {
                finish(row);
            }
            0
        }
        // A press outside the menu closes it.
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let (x, y) = xy(lparam);
            if !in_body(x, y) {
                finish(None);
                return 0;
            }
            // The scroll bar: the thumb is dragged, the track pages.
            if msg == WM_LBUTTONDOWN {
                let hit = STATE.with(|s| {
                    let mut b = s.borrow_mut();
                    let st = b.as_mut()?;
                    let (track, thumb) = st.bar()?;
                    if x < track.left - scale(BAR_PAD, st.dpi) {
                        return None;
                    }
                    let (vt, vb) = st.view();
                    if y >= thumb.top && y < thumb.bottom {
                        st.drag = Some((y, st.scroll));
                    } else if y >= vt && y < vb {
                        let by = if y < thumb.top { -(vb - vt) } else { vb - vt };
                        st.set_scroll(st.scroll + by);
                    }
                    Some(())
                });
                if hit.is_some() {
                    render();
                }
            }
            0
        }
        WM_CAPTURECHANGED => {
            finish(None);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Draw the menu into its layered window. False: the window cannot show it.
fn render() -> bool {
    STATE.with(|s| {
        let b = s.borrow();
        let Some(st) = b.as_ref() else { return false };
        let (_, _, w, h) = st.win;
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            let mem = CreateCompatibleDC(screen);
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(mem);
                ReleaseDC(std::ptr::null_mut(), screen);
                return false;
            }
            let canvas = gdi::Canvas { bits: bits as *mut u32, w, h };
            let old = SelectObject(mem, bmp);
            SetBkMode(mem, TRANSPARENT as _);
            paint_list(mem, canvas, &st.items, &st.tops, st.hover, &st.pal, st.font, st.dpi, st.body, st.scroll, st.drag.is_some());
            gdi::flush();
            let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
            widgets::menu_compose(px, w, h, st.body, st.pal.line, st.dpi, st.dark);
            let pos = POINT { x: st.win.0, y: st.win.1 };
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let ok = UpdateLayeredWindow(st.hwnd, screen, &pos, &size, mem, &src, 0, &blend, ULW_ALPHA) != 0;
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
            ReleaseDC(std::ptr::null_mut(), screen);
            ok
        }
    })
}

/// The rows in view of a body (left, top, width, height): top and bottom.
fn view(body: (i32, i32, i32, i32), dpi: i32) -> (i32, i32) {
    let pad = scale(PAD, dpi);
    (body.1 + pad, body.1 + body.3 - pad)
}

fn max_scroll(body: (i32, i32, i32, i32), tops: &[i32], dpi: i32) -> i32 {
    let (t, b) = view(body, dpi);
    let content = tops.last().copied().unwrap_or(0) - tops[0];
    (content - (b - t)).max(0)
}

/// The scroll bar (Some when the rows do not fit): the track and the
/// thumb, in the window.
fn bar(body: (i32, i32, i32, i32), tops: &[i32], dpi: i32, scroll: i32) -> Option<(RECT, RECT)> {
    let max = max_scroll(body, tops, dpi);
    if max == 0 {
        return None;
    }
    let (t, b) = view(body, dpi);
    let r = body.0 + body.2 - scale(BAR_PAD, dpi);
    let track = rect(r - scale(BAR_W, dpi), t, r, b);
    let th = ((b - t) * (b - t) / (b - t + max)).max(scale(20, dpi)).min(b - t);
    let y = t + ((b - t - th) as i64 * scroll as i64 / max as i64) as i32;
    Some((track, rect(track.left, y, track.right, y + th)))
}

/// The body of a menu or a list (left, top, width, height in the window):
/// the rows scrolled up by `scroll`, the scroll bar when they do not fit
/// (`dragged`: its thumb is held).
#[allow(clippy::too_many_arguments)]
pub fn paint_list(dc: HDC, canvas: gdi::Canvas, items: &[Item], tops: &[i32], hover: Option<usize>, pal: &Palette, font: HFONT, dpi: i32, body: (i32, i32, i32, i32), scroll: i32, dragged: bool) {
    let (bl, bt, bw, bh) = body;
    let r = rect(bl, bt, bl + bw, bt + bh);
    let (vt, vb) = view(body, dpi);
    let bar = bar(body, tops, dpi, scroll);
    let rows_r = if let Some((tr, _)) = bar { tr.left - scale(2, dpi) } else { r.right };
    paint_rows(dc, canvas, items, tops, hover, pal, font, dpi, &r, scroll, &rect(r.left, vt, rows_r, vb));
    if let Some((_, thumb)) = bar {
        gdi::flush();
        let k = dpi as f32 / 96.0;
        let color = icons::mix(pal.dim, pal.back, if dragged { 60 } else { 130 });
        canvas.round_rect(thumb.left as f32, thumb.top as f32, thumb.right as f32, thumb.bottom as f32, 3.0 * k, color, &r);
    }
}

/// The body of the menu, opaque: background, the lit row, separators,
/// texts and icons (`widgets::menu_compose` cuts the corners after).
/// The rows are scrolled up by `scroll` and drawn only in `view`.
#[allow(clippy::too_many_arguments)]
pub fn paint_rows(dc: HDC, canvas: gdi::Canvas, items: &[Item], tops: &[i32], hover: Option<usize>, pal: &Palette, font: HFONT, dpi: i32, body: &RECT, scroll: i32, view: &RECT) {
    let k = dpi as f32 / 96.0;
    fill(dc, body, pal.back);
    let disabled = icons::mix(pal.dim, pal.back, 100);
    let clipped = (view.left, view.top, view.right, view.bottom) != (body.left, body.top, body.right, body.bottom);
    if clipped {
        unsafe { IntersectClipRect(dc, view.left, view.top, view.right, view.bottom) };
    }
    for (i, item) in items.iter().enumerate() {
        let (top, bottom) = (body.top + tops[i] - scroll, body.top + tops[i + 1] - scroll);
        if bottom <= view.top || top >= view.bottom {
            continue;
        }
        let row = rect(body.left + scale(PAD, dpi), top, view.right.min(body.right) - scale(PAD, dpi), bottom);
        if item.separator {
            let y = (top + bottom) / 2;
            fill(dc, &rect(body.left + 1, y, body.right - 1, y + 1), pal.line);
            continue;
        }
        let hot = hover == Some(i);
        if hot {
            gdi::flush();
            canvas.round_rect(row.left as f32, row.top as f32, row.right as f32, row.bottom as f32, 4.0 * k, pal.hover, view);
        }
        let ir = rect(row.left + scale(8, dpi), row.top, row.left + scale(8 + 16, dpi), row.bottom);
        with_font(dc, font, || {
            gdi::text_color(dc, if item.enabled { pal.text } else { disabled });
            draw_text(dc, &item.text, &rect(row.left + scale(icon_column(items), dpi), row.top, row.right - scale(8, dpi), row.bottom), gdi::LINE);
        });
        if let Some(icon) = item.icon {
            gdi::flush();
            let color = if !item.enabled { disabled } else if hot || icon == icons::CHECK { pal.text } else { pal.dim };
            widgets::icon(canvas, icon, &ir, scale(16, dpi), color, view);
        }
    }
    if clipped {
        unsafe { SelectClipRgn(dc, std::ptr::null_mut()) };
    }
}

/// The room before the texts at 96 dpi: the icon column, if a row has an icon.
fn icon_column(items: &[Item]) -> i32 {
    if items.iter().any(|i| i.icon.is_some()) { 8 + 16 + 12 } else { 12 }
}

/// Tops of the rows for `items` (the last: the bottom), for `paint_rows`.
pub fn row_tops(items: &[Item], dpi: i32) -> Vec<i32> {
    let mut tops = vec![scale(PAD, dpi)];
    for i in items {
        tops.push(tops.last().copied().unwrap_or(0) + scale(if i.separator { SEP } else { ROW }, dpi));
    }
    tops
}
