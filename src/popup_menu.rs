//! A pop-up menu drawn by the plugin: rows with Lucide icons in the colours
//! of the theme (the menu of Windows has no icons of its own and no dark
//! theme in a plugin window). It runs like TrackPopupMenu: shown at a point
//! on the screen, it returns the row chosen (None: closed without a
//! choice). Mouse: a row under the mouse is lit, a click chooses it, a
//! click elsewhere closes the menu. Keys: Up, Down, Home, End move, Enter
//! chooses, Esc closes.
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
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Show the menu at `at` (screen): Ok(the row chosen, None: closed);
/// Err: the window could not be made (the caller shows the menu of Windows).
pub fn show(owner: HWND, at: POINT, items: Vec<Item>, pal: &Palette, dark: bool, font: HFONT, dpi: i32) -> Result<Option<usize>, ()> {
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
    let w = (scale(PAD + icon_column(&items), dpi) + text_w + scale(28, dpi)).max(scale(180, dpi));
    let h = tops.last().copied().unwrap_or(0) + scale(PAD, dpi);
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
            if y + h > r.bottom {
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
        *s.borrow_mut() = Some(State { hwnd, items, pal: *pal, dark, font, dpi, tops, body: (ms, mt, w, h), win, hover: None, done: None })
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
        match vk {
            VK_DOWN => step(st.hover, 1),
            VK_UP => step(st.hover, -1),
            VK_HOME => step(None, 1),
            VK_END => step(None, -1),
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
        }
    });
    if next.is_some() {
        set_hover(next);
    }
}

/// The row at a point of the menu window (rows that cannot be chosen too).
fn row_at(x: i32, y: i32) -> Option<usize> {
    STATE.with(|s| {
        let b = s.borrow();
        let st = b.as_ref()?;
        let (bl, bt, bw, _) = st.body;
        let (x, y) = (x - bl, y - bt);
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
            set_hover(row_at(x, y));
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
        let (bl, bt, bw, bh) = st.body;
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
            let body = rect(bl, bt, bl + bw, bt + bh);
            paint_body(mem, canvas, &st.items, &st.tops, st.hover, &st.pal, st.font, st.dpi, &body);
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

/// The body of the menu, opaque: background, the lit row, separators,
/// texts and icons (`widgets::menu_compose` cuts the corners after).
#[allow(clippy::too_many_arguments)]
pub fn paint_body(dc: HDC, canvas: gdi::Canvas, items: &[Item], tops: &[i32], hover: Option<usize>, pal: &Palette, font: HFONT, dpi: i32, body: &RECT) {
    let k = dpi as f32 / 96.0;
    fill(dc, body, pal.back);
    let disabled = icons::mix(pal.dim, pal.back, 100);
    for (i, item) in items.iter().enumerate() {
        let (top, bottom) = (body.top + tops[i], body.top + tops[i + 1]);
        let row = rect(body.left + scale(PAD, dpi), top, body.right - scale(PAD, dpi), bottom);
        if item.separator {
            let y = (top + bottom) / 2;
            fill(dc, &rect(body.left + 1, y, body.right - 1, y + 1), pal.line);
            continue;
        }
        let hot = hover == Some(i);
        if hot {
            gdi::flush();
            canvas.round_rect(row.left as f32, row.top as f32, row.right as f32, row.bottom as f32, 4.0 * k, pal.hover, body);
        }
        let ir = rect(row.left + scale(8, dpi), row.top, row.left + scale(8 + 16, dpi), row.bottom);
        with_font(dc, font, || {
            gdi::text_color(dc, if item.enabled { pal.text } else { disabled });
            draw_text(dc, &item.text, &rect(row.left + scale(icon_column(items), dpi), row.top, row.right - scale(8, dpi), row.bottom), gdi::LINE);
        });
        if let Some(icon) = item.icon {
            gdi::flush();
            let color = if !item.enabled { disabled } else if hot { pal.text } else { pal.dim };
            widgets::icon(canvas, icon, &ir, scale(16, dpi), color, body);
        }
    }
}

/// The room before the texts at 96 dpi: the icon column, if a row has an icon.
fn icon_column(items: &[Item]) -> i32 {
    if items.iter().any(|i| i.icon.is_some()) { 8 + 16 + 12 } else { 12 }
}

/// Tops of the rows for `items` (the last: the bottom), for `paint_body`.
pub fn row_tops(items: &[Item], dpi: i32) -> Vec<i32> {
    let mut tops = vec![scale(PAD, dpi)];
    for i in items {
        tops.push(tops.last().copied().unwrap_or(0) + scale(if i.separator { SEP } else { ROW }, dpi));
    }
    tops
}
