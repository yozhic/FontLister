//! A pop-up menu drawn by the plugin: rows with Lucide icons in the colours
//! of the theme (the menu of Windows has no icons of its own and no dark
//! theme in a plugin window). It runs like TrackPopupMenu: shown at a point
//! on the screen, it returns the row chosen (None: closed without a
//! choice). Mouse: a row under the mouse is lit, a click chooses it, a
//! click elsewhere closes the menu. Keys: Up, Down, Home, End move, Enter
//! chooses, Esc closes.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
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

/// A row of the menu.
pub struct Item {
    pub icon: Option<icons::Icon>,
    pub text: String,
}

struct State {
    items: Vec<Item>,
    pal: Palette,
    font: HFONT,
    dpi: i32,
    row_h: i32,
    hover: Option<usize>,
    /// Some: the menu is over (Some(row) chosen, None closed).
    done: Option<Option<usize>>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn pad(dpi: i32) -> i32 {
    scale(4, dpi)
}

/// Show the menu at `at` (screen): Ok(the row chosen, None: closed);
/// Err: the window could not be made (the caller shows the menu of Windows).
pub fn show(owner: HWND, at: POINT, items: Vec<Item>, pal: &Palette, font: HFONT, dpi: i32) -> Result<Option<usize>, ()> {
    if items.is_empty() {
        return Ok(None);
    }
    let class = wide(CLASS);
    let module = crate::ini::module_handle();
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DROPSHADOW,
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
    let row_h = scale(30, dpi);
    let w = (scale(12 + 16 + 12, dpi) + text_w + scale(24, dpi)).max(scale(180, dpi));
    let h = items.len() as i32 * row_h + 2 * pad(dpi);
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
    STATE.with(|s| *s.borrow_mut() = Some(State { items, pal: *pal, font, dpi, row_h, hover: None, done: None }));
    let hwnd = unsafe {
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, class.as_ptr(), std::ptr::null(), WS_POPUP, x, y, w, h, owner, std::ptr::null_mut(), module, std::ptr::null())
    };
    if hwnd.is_null() {
        STATE.with(|s| s.borrow_mut().take());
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
                key(hwnd, msg.wParam as u16);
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

fn key(hwnd: HWND, vk: u16) {
    let mut redraw = false;
    STATE.with(|s| {
        let mut b = s.borrow_mut();
        let Some(st) = b.as_mut() else { return };
        let n = st.items.len();
        let cur = st.hover;
        let next = match vk {
            VK_DOWN => Some(cur.map_or(0, |i| (i + 1) % n)),
            VK_UP => Some(cur.map_or(n - 1, |i| (i + n - 1) % n)),
            VK_HOME => Some(0),
            VK_END => Some(n - 1),
            VK_RETURN | VK_SPACE => {
                st.done = Some(cur);
                None
            }
            VK_ESCAPE | VK_MENU | VK_TAB => {
                st.done = Some(None);
                None
            }
            _ => None,
        };
        if next.is_some() && next != cur {
            st.hover = next;
            redraw = true;
        }
    });
    if redraw {
        unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
    }
}

/// The row at a point of the menu window.
fn row_at(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    let mut c = rect(0, 0, 0, 0);
    unsafe { GetClientRect(hwnd, &mut c) };
    STATE.with(|s| {
        let b = s.borrow();
        let st = b.as_ref()?;
        if x < 0 || x >= c.right || y < pad(st.dpi) {
            return None;
        }
        let i = ((y - pad(st.dpi)) / st.row_h) as usize;
        (i < st.items.len()).then_some(i)
    })
}

fn xy(lparam: LPARAM) -> (i32, i32) {
    ((lparam & 0xFFFF) as u16 as i16 as i32, ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32)
}

unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            let dc = unsafe { BeginPaint(hwnd, &mut ps) };
            paint(hwnd, dc);
            unsafe { EndPaint(hwnd, &ps) };
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lparam);
            let row = row_at(hwnd, x, y);
            let changed = STATE.with(|s| {
                let mut b = s.borrow_mut();
                let Some(st) = b.as_mut() else { return false };
                let ch = st.hover != row;
                st.hover = row;
                ch
            });
            if changed {
                unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
            }
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lparam);
            if let Some(r) = row_at(hwnd, x, y) {
                finish(Some(r));
            }
            0
        }
        // A press outside the menu closes it.
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let (x, y) = xy(lparam);
            let mut c = rect(0, 0, 0, 0);
            unsafe { GetClientRect(hwnd, &mut c) };
            if !gdi::in_rect(&c, x, y) {
                finish(None);
            }
            0
        }
        WM_RBUTTONUP => {
            let (x, y) = xy(lparam);
            if let Some(r) = row_at(hwnd, x, y) {
                finish(Some(r));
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

fn paint(hwnd: HWND, dc: HDC) {
    let mut c = rect(0, 0, 0, 0);
    unsafe { GetClientRect(hwnd, &mut c) };
    let (w, h) = (c.right.max(1), c.bottom.max(1));
    STATE.with(|s| {
        let b = s.borrow();
        let Some(st) = b.as_ref() else { return };
        let pal = &st.pal;
        unsafe {
            let mem = CreateCompatibleDC(dc);
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(mem);
                return;
            }
            let canvas = gdi::Canvas { bits: bits as *mut u32, w, h };
            let old = SelectObject(mem, bmp);
            SetBkMode(mem, TRANSPARENT as _);
            // A thin frame; the shadow is the window's (CS_DROPSHADOW).
            fill(mem, &c, pal.line);
            fill(mem, &rect(1, 1, w - 1, h - 1), pal.back);
            let p = pad(st.dpi);
            let mut icons_to_draw = Vec::new();
            for (i, item) in st.items.iter().enumerate() {
                let top = p + i as i32 * st.row_h;
                let row = rect(p, top, w - p, top + st.row_h);
                let hot = st.hover == Some(i);
                if hot {
                    fill(mem, &row, pal.hover);
                }
                let ir = rect(row.left + scale(8, st.dpi), row.top, row.left + scale(8 + 16, st.dpi), row.bottom);
                if let Some(icon) = item.icon {
                    icons_to_draw.push((icon, ir, if hot { pal.text } else { pal.dim }));
                }
                with_font(mem, st.font, || {
                    gdi::text_color(mem, pal.text);
                    draw_text(mem, &item.text, &rect(ir.right + scale(12, st.dpi), row.top, row.right - scale(8, st.dpi), row.bottom), gdi::LINE);
                });
            }
            gdi::flush();
            for (icon, r, col) in icons_to_draw {
                widgets::icon(canvas, icon, &r, scale(16, st.dpi), col, &c);
            }
            BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
        }
    });
}
