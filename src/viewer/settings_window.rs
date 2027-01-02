//! The Settings and About windows: pop-up windows of their own (they can be
//! moved off the plugin window to watch the settings take effect), drawn
//! as the panels of the plugin: a thin frame, a title row with the close
//! button; the shadow of the menus of the plugin (a click-through layered
//! window of its own over the windows behind it). Settings: sections on
//! the left, the page on the right; the window can be moved by its title
//! row (the hand cursor over it, the grabbing hand while it moves) and
//! sized by its edges. About: the text, moved by its title row. Both rise
//! 16 px to their place and fade in as they open, sink 8 px and fade out
//! as they close (as the panels of the plugin). Every change takes effect at once in the plugin window; the
//! INI file is written when the plugin window closes.

use super::*;
use crate::settings_page::{self as sp, AboutView, Field, PageFonts as PanelFonts, SettingsView};

const PANEL_CLASS: &str = "FontListerPanel";
/// The edge of the Settings window that sizes it (96 dpi).
const GRIP: i32 = 6;
const SHADOW_CLASS: &str = "FontListerShadow";
/// The windows open and close (ms), as the panels of Coverage.
const OPEN_MS: f32 = 180.0;
const CLOSE_MS: f32 = 140.0;
/// The rows of the label of all glyphs fold and unfold: the timer, how long (ms).
const FOLD_TIMER: usize = 1;
const FOLD_MS: f32 = 160.0;
/// Default Glyph Zoom (%): from, to.
const ZOOM_RANGE: (i32, i32) = (5, 6400);

pub(super) fn register_class() -> bool {
    let name = wide(PANEL_CLASS);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(panel_proc),
        cbClsExtra: 0,
        cbWndExtra: std::mem::size_of::<usize>() as i32,
        hInstance: ini::module_handle(),
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: name.as_ptr(),
        hIconSm: std::ptr::null_mut(),
    };
    let ok = unsafe { RegisterClassExW(&wc) != 0 || windows_sys::Win32::Foundation::GetLastError() == 1410 };
    let shadow = wide(SHADOW_CLASS);
    let wc = WNDCLASSEXW { style: 0, lpfnWndProc: Some(shadow_proc), cbWndExtra: 0, lpszClassName: shadow.as_ptr(), ..wc };
    unsafe { RegisterClassExW(&wc) };
    ok
}

pub(super) fn unregister_class() {
    for c in [PANEL_CLASS, SHADOW_CLASS] {
        let name = wide(c);
        unsafe { UnregisterClassW(name.as_ptr(), ini::module_handle()) };
    }
}

// -- the shadow of a Settings or About window --

/// A shadow window: owned by its panel (so always over it in the order of
/// windows, drawn only outside it, and gone with it), click-through.
struct Shadow {
    panel: HWND,
    hwnd: HWND,
    /// The picture drawn for: size, theme, dpi.
    drawn: Option<(i32, i32, bool, i32)>,
    dark: bool,
    dpi: i32,
    /// With the panel as it fades (0–255).
    alpha: u8,
}

thread_local! {
    static SHADOWS: std::cell::RefCell<Vec<Shadow>> = const { std::cell::RefCell::new(Vec::new()) };
}

unsafe extern "system" fn shadow_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Make the shadow of a panel (before it shows).
fn shadow_attach(panel: HWND, dpi: i32, dark: bool) {
    let class = wide(SHADOW_CLASS);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            panel,
            std::ptr::null_mut(),
            ini::module_handle(),
            std::ptr::null(),
        )
    };
    if !hwnd.is_null() {
        SHADOWS.with(|s| s.borrow_mut().push(Shadow { panel, hwnd, drawn: None, dark, dpi, alpha: 255 }));
    }
}

/// The panel is gone: so is its shadow (the system destroys owned windows).
fn shadow_forget(panel: HWND) {
    SHADOWS.with(|s| s.borrow_mut().retain(|sh| sh.panel != panel));
}

/// Follow the panel: its place, size, visibility; `alpha`, `dark`, `dpi` when given.
fn shadow_follow(panel: HWND, alpha: Option<u8>, look: Option<(bool, i32)>) {
    SHADOWS.with(|s| {
        let mut list = s.borrow_mut();
        let Some(sh) = list.iter_mut().find(|sh| sh.panel == panel) else { return };
        if let Some(a) = alpha {
            sh.alpha = a;
        }
        if let Some((dark, dpi)) = look {
            (sh.dark, sh.dpi) = (dark, dpi);
        }
        unsafe {
            if IsWindowVisible(panel) == 0 {
                ShowWindow(sh.hwnd, SW_HIDE);
                return;
            }
            let mut r = rect(0, 0, 0, 0);
            GetWindowRect(panel, &mut r);
            let (side, top, bottom) = crate::widgets::menu_margins(sh.dpi);
            let (pw, ph) = (r.right - r.left, r.bottom - r.top);
            let (w, h) = (pw + 2 * side, ph + top + bottom);
            let pos = POINT { x: r.left - side, y: r.top - top };
            let size = windows_sys::Win32::Foundation::SIZE { cx: w, cy: h };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: sh.alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
            let key = (w, h, sh.dark, sh.dpi);
            if sh.drawn == Some(key) {
                // The same picture: moved, or faded.
                UpdateLayeredWindow(sh.hwnd, std::ptr::null_mut(), &pos, &size, std::ptr::null_mut(), std::ptr::null(), 0, &blend, ULW_ALPHA);
            } else {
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
                if !bmp.is_null() && !bits.is_null() {
                    let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
                    crate::widgets::window_shadow(px, w, h, (side, top, pw, ph), sh.dpi, sh.dark);
                    let old = SelectObject(mem, bmp);
                    let src = POINT { x: 0, y: 0 };
                    if UpdateLayeredWindow(sh.hwnd, screen, &pos, &size, mem, &src, 0, &blend, ULW_ALPHA) != 0 {
                        sh.drawn = Some(key);
                    }
                    SelectObject(mem, old);
                    DeleteObject(bmp);
                }
                DeleteDC(mem);
                ReleaseDC(std::ptr::null_mut(), screen);
            }
            ShowWindow(sh.hwnd, SW_SHOWNOACTIVATE);
        }
    });
}

/// Open (rise 16 px to the place and fade in) or close (sink 8 px, fade
/// out, hide) a panel window; the shadow goes with it. False: the window
/// cannot fade (not layered).
fn animate_panel(w: HWND, opening: bool, dpi: i32) -> bool {
    let ease_out = |t: f32| 1.0 - (1.0 - t).powi(3);
    unsafe {
        let ex = GetWindowLongW(w, GWL_EXSTYLE);
        SetWindowLongW(w, GWL_EXSTYLE, ex | WS_EX_LAYERED as i32);
        if SetLayeredWindowAttributes(w, 0, if opening { 0 } else { 255 }, LWA_ALPHA) == 0 {
            SetWindowLongW(w, GWL_EXSTYLE, ex);
            return false;
        }
        let mut r = rect(0, 0, 0, 0);
        GetWindowRect(w, &mut r);
        let (up, down) = (scale(16, dpi) as f32, scale(8, dpi) as f32);
        let frame = |t: f32| {
            let (dy, a) = if opening { (((1.0 - ease_out(t)) * up).round() as i32, ease_out(t)) } else { ((t * t * down).round() as i32, 1.0 - t * t) };
            let a = (a * 255.0).round().clamp(0.0, 255.0) as u8;
            SetLayeredWindowAttributes(w, 0, a, LWA_ALPHA);
            shadow_follow(w, Some(a), None);
            SetWindowPos(w, std::ptr::null_mut(), r.left, r.top + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        };
        if opening {
            frame(0.0);
            ShowWindow(w, SW_SHOW);
            RedrawWindow(w, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN);
        }
        let total = if opening { OPEN_MS } else { CLOSE_MS };
        let start = std::time::Instant::now();
        loop {
            let t = (start.elapsed().as_secs_f32() * 1000.0 / total).min(1.0);
            frame(t);
            if t >= 1.0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        if opening {
            // Opaque again: not layered (the edit fields and scroll bars draw as usual).
            SetWindowLongW(w, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as i32));
            RedrawWindow(w, std::ptr::null(), std::ptr::null_mut(), RDW_ERASE | RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN);
        } else {
            ShowWindow(w, SW_HIDE);
        }
    }
    true
}

/// The viewer of a Settings or About window (None: being closed).
fn viewer_of_panel(hwnd: HWND) -> Option<&'static mut Viewer> {
    let p = unsafe { get_ptr(hwnd) };
    if p.is_null() { None } else { Some(unsafe { &mut *p }) }
}

/// A Settings or About window, or a window in it (the field editor).
pub(super) fn panel_of(hwnd: HWND) -> Option<(&'static mut Viewer, HWND)> {
    for w in [hwnd, unsafe { GetParent(hwnd) }] {
        if w.is_null() {
            continue;
        }
        let mut buf = [0u16; 64];
        let n = unsafe { GetClassNameW(w, buf.as_mut_ptr(), buf.len() as i32) };
        if String::from_utf16_lossy(&buf[..n.max(0) as usize]) == PANEL_CLASS {
            return viewer_of_panel(w).map(|v| (v, w));
        }
    }
    None
}

impl Viewer {
    pub(super) fn panel_fonts(&self) -> PanelFonts {
        PanelFonts { ui: self.fonts.ui, bold: self.fonts.bold, code: self.fonts.code, title: self.panel_title, head: self.panel_head }
    }

    /// The menu button of the tab bar: Settings, About.
    pub(super) fn main_menu(&mut self) {
        let Some(r) = self.menu_rect else { return };
        let mut pt = POINT { x: r.left, y: r.bottom };
        unsafe { ClientToScreen(self.hwnd, &mut pt) };
        let rows = [tr("MenuSettings"), tr("MenuAbout")];
        let items = rows.iter().map(|t| popup_menu::Item::text(t.clone())).collect();
        let chosen = match popup_menu::show(self.hwnd, pt, items, &self.pal, self.dark, self.fonts.ui, self.dpi) {
            Ok(c) => c,
            // No window of our own: the menu of Windows, without icons.
            Err(()) => unsafe {
                let menu = CreatePopupMenu();
                for (i, t) in rows.iter().enumerate() {
                    let w = wide(&t.replace('&', "&&"));
                    AppendMenuW(menu, MF_STRING, i + 1, w.as_ptr());
                }
                let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN, pt.x, pt.y, 0, self.hwnd, std::ptr::null());
                DestroyMenu(menu);
                (cmd as usize).checked_sub(1)
            },
        };
        self.hover = Hover::None;
        self.invalidate();
        match chosen {
            Some(0) => self.open_settings(),
            Some(1) => self.open_about(),
            _ => {}
        }
    }

    /// A pop-up window of the panel class, owned by the window of Total
    /// Commander (it stays over it), at `at` or in the middle of the plugin
    /// window, inside the work area of its screen.
    fn create_panel(&mut self, title: &str, size: (i32, i32), at: Option<RECT>) -> HWND {
        if !register_class() {
            return std::ptr::null_mut();
        }
        let owner = unsafe { GetAncestor(self.hwnd, GA_ROOT) };
        let mut wr = rect(0, 0, 0, 0);
        let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        unsafe {
            GetWindowRect(self.hwnd, &mut wr);
            GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut mi);
        }
        let work = mi.rcWork;
        let m = scale(16, self.dpi);
        let (w, h) = match at {
            Some(r) => (r.right - r.left, r.bottom - r.top),
            None => size,
        };
        let w = w.min(work.right - work.left - 2 * m).max(1);
        let h = h.min(work.bottom - work.top - 2 * m).max(1);
        let (x, y) = match at {
            Some(r) => (r.left, r.top),
            None => ((wr.left + wr.right - w) / 2, (wr.top + wr.bottom - h) / 2),
        };
        let x = x.clamp(work.left, (work.right - w).max(work.left));
        let y = y.clamp(work.top, (work.bottom - h).max(work.top));
        let class = wide(PANEL_CLASS);
        let t = wide(title);
        let hwnd = unsafe {
            CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), t.as_ptr(), WS_POPUP | WS_CLIPCHILDREN, x, y, w, h, owner, std::ptr::null_mut(), ini::module_handle(), std::ptr::null())
        };
        if !hwnd.is_null() {
            unsafe { set_ptr(hwnd, self as *mut Viewer) };
        }
        hwnd
    }

    pub(super) fn open_settings(&mut self) {
        if !self.sw.is_null() {
            unsafe { SetForegroundWindow(self.sw) };
            return;
        }
        // The fonts of Windows for the Font lists, read in the background.
        crate::fontlist::read_all();
        self.general = self.general_values();
        // The same size at every opening, where it was last.
        let (w, h) = (scale(sp::SETTINGS_SIZE.0, self.dpi), scale(sp::SETTINGS_SIZE.1, self.dpi));
        let at = self.sw_rect.map(|r| rect(r.left, r.top, r.left + w, r.top + h));
        let sw = self.create_panel(&crate::i18n::title(&tr("MenuSettings")), (w, h), at);
        if sw.is_null() {
            return;
        }
        let sb = wide("SCROLLBAR");
        let bar = |style: u32| unsafe { CreateWindowExW(0, sb.as_ptr(), std::ptr::null(), WS_CHILD | style, 0, 0, 0, 0, sw, std::ptr::null_mut(), ini::module_handle(), std::ptr::null()) };
        self.sw_vbar = bar(SBS_VERT as u32);
        self.sw_hbar = bar(SBS_HORZ as u32);
        self.sw = sw;
        self.stv.hover = sp::Hover::None;
        // The section of the active tab, from its top.
        self.stv.section = sp::section_of_tab(self.tab);
        (self.stv.top, self.stv.left) = (0, 0);
        // The colour table spans the page as it is now.
        self.stv.themes_w = 0;
        self.stv.label_t = if self.settings.glyph_label.is_some() { 1.0 } else { 0.0 };
        self.label_anim = None;
        self.apply_scrollbar_theme();
        self.layout_settings();
        self.show_panel(sw);
    }

    /// Show a new panel window with its shadow: it rises and fades in.
    fn show_panel(&self, w: HWND) {
        shadow_attach(w, self.dpi, self.dark);
        if gdi::animations_on() && animate_panel(w, true, self.dpi) {
            return;
        }
        unsafe { ShowWindow(w, SW_SHOW) };
    }

    /// A panel window sinks and fades out before it is destroyed (not
    /// while the plugin window closes).
    fn hide_panel(&self, w: HWND) {
        if !self.quitting && gdi::animations_on() && unsafe { IsWindowVisible(w) } != 0 {
            animate_panel(w, false, self.dpi);
        }
    }

    /// The theme changed: the shadows of the open windows follow it.
    pub(super) fn restyle_shadows(&self) {
        for w in [self.sw, self.about] {
            if !w.is_null() {
                shadow_follow(w, None, Some((self.dark, self.dpi)));
            }
        }
    }

    /// Close Settings (the close button, Esc, the plugin window closes);
    /// a field being edited keeps its value.
    pub(super) fn close_settings(&mut self) {
        if self.sw.is_null() {
            return;
        }
        self.end_field_edit(true);
        self.end_panel_drag();
        let mut r = rect(0, 0, 0, 0);
        unsafe { GetWindowRect(self.sw, &mut r) };
        self.hide_panel(self.sw);
        let sw = std::mem::replace(&mut self.sw, std::ptr::null_mut());
        self.label_anim = None;
        unsafe {
            set_ptr(sw, std::ptr::null_mut());
            DestroyWindow(sw);
        }
        self.sw_rect = Some(r);
        self.sw_vbar = std::ptr::null_mut();
        self.sw_hbar = std::ptr::null_mut();
        self.sw_tracking = false;
        self.stv.hover = sp::Hover::None;
    }

    pub(super) fn open_about(&mut self) {
        if !self.about.is_null() {
            unsafe { SetForegroundWindow(self.about) };
            return;
        }
        let text = self.about_text();
        let dc = unsafe { GetDC(self.hwnd) };
        let size = AboutView::natural(dc, self.dpi, &self.panel_fonts(), &text);
        unsafe { ReleaseDC(self.hwnd, dc) };
        let w = self.create_panel(&crate::i18n::title(&tr("MenuAbout")), size, None);
        if w.is_null() {
            return;
        }
        self.about = w;
        self.av.hover = false;
        self.layout_about();
        self.show_panel(w);
    }

    pub(super) fn close_about(&mut self) {
        if self.about.is_null() {
            return;
        }
        self.end_panel_drag();
        self.hide_panel(self.about);
        let w = std::mem::replace(&mut self.about, std::ptr::null_mut());
        unsafe {
            set_ptr(w, std::ptr::null_mut());
            DestroyWindow(w);
        }
    }

    fn about_text(&self) -> String {
        trf("AboutText", &[env!("CARGO_PKG_VERSION")])
    }

    fn layout_about(&mut self) {
        if self.about.is_null() {
            return;
        }
        let mut c = rect(0, 0, 0, 0);
        unsafe { GetClientRect(self.about, &mut c) };
        self.av.layout(&c, self.dpi);
        unsafe { InvalidateRect(self.about, std::ptr::null(), 0) };
    }

    /// Settings, again for its window (a value changed, the window was sized).
    pub(super) fn layout_settings(&mut self) {
        if self.sw.is_null() {
            return;
        }
        let mut c = rect(0, 0, 0, 0);
        unsafe { GetClientRect(self.sw, &mut c) };
        self.general = self.general_values();
        let (sb, hb) = unsafe { (GetSystemMetrics(SM_CXVSCROLL), GetSystemMetrics(SM_CYHSCROLL)) };
        let dc = unsafe { GetDC(self.sw) };
        let f = self.panel_fonts();
        self.stv.layout(dc, &c, self.dpi, sb, hb, &f, &self.general, &self.settings);
        unsafe { ReleaseDC(self.sw, dc) };
        self.update_settings_bars();
        self.place_field_edit();
        self.invalidate_settings();
    }

    pub(super) fn invalidate_settings(&self) {
        for w in [self.sw, self.about] {
            if !w.is_null() {
                unsafe { InvalidateRect(w, std::ptr::null(), 0) };
            }
        }
    }

    fn update_settings_bars(&mut self) {
        for (bar, info) in [(self.sw_vbar, self.stv.vbar()), (self.sw_hbar, self.stv.hbar())] {
            unsafe {
                match info {
                    Some((r, content, view, pos)) => {
                        MoveWindow(bar, r.left, r.top, r.right - r.left, r.bottom - r.top, 1);
                        let si = SCROLLINFO {
                            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                            fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
                            nMin: 0,
                            nMax: content - 1,
                            nPage: view.max(0) as u32,
                            nPos: pos,
                            nTrackPos: 0,
                        };
                        SetScrollInfo(bar, SB_CTL, &si, 1);
                        ShowWindow(bar, SW_SHOWNA);
                    }
                    None => {
                        ShowWindow(bar, SW_HIDE);
                    }
                }
            }
        }
    }

    /// The page of Settings moved: the bars, the field editor, one redraw
    /// of everything together.
    fn settings_moved(&mut self) {
        self.update_settings_bars();
        self.place_field_edit();
        unsafe {
            InvalidateRect(self.sw, std::ptr::null(), 0);
            RedrawWindow(self.sw, std::ptr::null(), std::ptr::null_mut(), RDW_UPDATENOW | RDW_ALLCHILDREN);
        }
    }

    fn settings_scroll(&mut self, vertical: bool, code: i32) {
        let info = if vertical { self.stv.vbar() } else { self.stv.hbar() };
        let Some((_, _, view, cur)) = info else { return };
        let step = self.line_step();
        let to = match code as u32 {
            x if x == SB_LINEUP as u32 => cur - step,
            x if x == SB_LINEDOWN as u32 => cur + step,
            x if x == SB_PAGEUP as u32 => cur - view,
            x if x == SB_PAGEDOWN as u32 => cur + view,
            x if x == SB_TOP as u32 => 0,
            x if x == SB_BOTTOM as u32 => i32::MAX / 2,
            x if x == SB_THUMBTRACK as u32 || x == SB_THUMBPOSITION as u32 => {
                let mut si = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_TRACKPOS, nMin: 0, nMax: 0, nPage: 0, nPos: 0, nTrackPos: 0 };
                unsafe { GetScrollInfo(if vertical { self.sw_vbar } else { self.sw_hbar }, SB_CTL, &mut si) };
                si.nTrackPos
            }
            _ => return,
        };
        self.settings_scroll_to(vertical, to);
    }

    fn settings_scroll_to(&mut self, vertical: bool, to: i32) {
        let moved = if vertical { self.stv.set_top(to) } else { self.stv.set_left(to) };
        if moved {
            self.settings_moved();
        }
    }

    fn settings_wheel(&mut self, delta: i32, sideways: bool) {
        let by = delta * self.line_step() * 3 / 120;
        if sideways || self.stv.vbar().is_none() {
            if self.stv.hbar().is_some() {
                self.settings_scroll_to(false, self.stv.left + if sideways { by } else { -by });
            }
        } else {
            self.settings_scroll_to(true, self.stv.top - by);
        }
    }

    fn settings_mouse_move(&mut self, x: i32, y: i32) {
        if !self.sw_tracking {
            let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.sw, dwHoverTime: 0 };
            unsafe { TrackMouseEvent(&mut tme) };
            self.sw_tracking = true;
        }
        let h = self.stv.hover_at(self.dpi, x, y);
        if h != self.stv.hover {
            self.stv.hover = h;
            self.invalidate_settings();
        }
    }

    fn settings_click(&mut self, x: i32, y: i32) {
        use crate::settings_page::{Action, Toggle};
        self.stv.hover = self.stv.hover_at(self.dpi, x, y);
        match self.stv.click(self.dpi, x, y) {
            Action::None => {
                // A click on the page outside a field: the field keeps its value.
                self.end_field_edit(true);
            }
            Action::Close => self.close_settings(),
            Action::Section(i) => {
                self.end_field_edit(true);
                if i != self.stv.section {
                    self.stv.section = i;
                    self.stv.top = 0;
                    self.stv.left = 0;
                    self.layout_settings();
                }
            }
            Action::Edit(field) => self.start_field_edit(field),
            Action::Pick(c) => self.pick_color(c),
            Action::Menu(d, at) => {
                self.end_field_edit(true);
                self.settings_menu(d, at);
            }
            Action::Step(s, by) => {
                self.end_field_edit(true);
                self.settings_step(s, by);
            }
            Action::System(true) => {
                self.end_field_edit(true);
                if self.settings.number_format != "system" {
                    self.settings.number_format = "system".into();
                    self.refresh_ui();
                }
            }
            Action::System(false) => {
                // The locale typed before; none yet: type it.
                if self.number_locale.is_empty() {
                    self.start_field_edit(Field::Locale);
                } else {
                    self.end_field_edit(true);
                    if self.settings.number_format != self.number_locale {
                        self.settings.number_format = self.number_locale.clone();
                        self.refresh_ui();
                    }
                }
            }
            Action::Toggle(t) => {
                self.end_field_edit(true);
                match t {
                    Toggle::DebugLog => {
                        self.settings.debug_log = !self.settings.debug_log;
                        crate::log::set_enabled(self.settings.debug_log);
                        self.layout_settings();
                    }
                    Toggle::H2Back => {
                        // Off: the colours are kept for the next on.
                        let st = &mut self.settings.specimen;
                        if sp::h2_back_on(st) {
                            self.h2_back_kept = st.h2_back;
                            st.h2_back = [None, None];
                        } else {
                            for t in 0..2 {
                                st.h2_back[t] = Some(self.h2_back_kept[t].unwrap_or(self.settings.theme[t][sp::BACK_ROW]));
                            }
                        }
                        self.looks_changed();
                    }
                    Toggle::H2Border => {
                        self.settings.specimen.h2_border = !self.settings.specimen.h2_border;
                        self.looks_changed();
                    }
                    Toggle::Reserved => {
                        self.settings.glyph_show_reserved = !self.settings.glyph_show_reserved;
                        self.looks_changed();
                    }
                    Toggle::Controls => {
                        self.settings.glyph_show_controls = !self.settings.glyph_show_controls;
                        self.looks_changed();
                    }
                    Toggle::Label => {
                        // Off: the text is kept for the next on.
                        match self.settings.glyph_label.take() {
                            Some(t) => self.label_kept = t,
                            None => self.settings.glyph_label = Some(self.label_kept.clone()),
                        }
                        self.relayout();
                        self.fold_label();
                    }
                }
            }
        }
    }

    /// The values of General as the Settings page shows them.
    pub(super) fn general_values(&self) -> sp::General {
        let (sys_face, sys_h) = gdi::message_font();
        let language = if self.settings.language == "eng" {
            tr("GenLanguageBuiltIn")
        } else {
            let name = ini::languages().into_iter().find(|(c, _)| *c == self.settings.language).map(|(_, n)| n);
            match name {
                Some(n) if n != self.settings.language => format!("{n} ({})", self.settings.language),
                _ => self.settings.language.clone(),
            }
        };
        sp::General {
            ui_theme: UiTheme::ALL.iter().position(|&t| t == self.settings.ui_theme).unwrap_or(0),
            language,
            language_builtin: self.settings.language == "eng",
            system: self.settings.number_format == "system",
            locale: self.number_locale.clone(),
            font: self.settings.ui_font.clone(),
            font_default: sys_face,
            font_size: self.settings.ui_font_size,
            size_default: ((sys_h.abs() * 72) as f32 / self.dpi.max(1) as f32).round() as i32,
            debug_log: self.settings.debug_log,
        }
    }

    /// A menu under a drop-down box (`at`, coordinates of the Settings
    /// window): the row chosen. `checked`: the current value; `rule`: a line
    /// after this row.
    fn pick_menu(&self, at: RECT, rows: &[String], checked: Option<usize>, rule: Option<usize>) -> Option<usize> {
        // The list of the plugin (at most 20 rows, a scroll bar); the menu
        // of Windows when its window cannot be made.
        let (mut lt, mut rb) = (POINT { x: at.left, y: at.top }, POINT { x: at.right, y: at.bottom });
        unsafe {
            ClientToScreen(self.sw, &mut lt);
            ClientToScreen(self.sw, &mut rb);
        }
        if let Ok(c) = popup_menu::show_list(self.sw, RECT { left: lt.x, top: lt.y, right: rb.x, bottom: rb.y }, rows, checked, rule, &self.pal, self.dark, self.fonts.ui, self.dpi) {
            return c;
        }
        unsafe {
            let menu = CreatePopupMenu();
            for (i, label) in rows.iter().enumerate() {
                let w = wide(&label.replace('&', "&&"));
                let flags = MF_STRING | if Some(i) == checked { MF_CHECKED } else { 0 };
                AppendMenuW(menu, flags, CMD_TEXT_BASE + i, w.as_ptr());
                if Some(i) == rule {
                    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                }
            }
            let mut pt = POINT { x: at.left, y: at.bottom };
            ClientToScreen(self.sw, &mut pt);
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN, pt.x, pt.y, 0, self.sw, std::ptr::null());
            DestroyMenu(menu);
            (cmd as usize).checked_sub(CMD_TEXT_BASE).filter(|i| *i < rows.len())
        }
    }

    /// Font and Font Style of a heading as shown (that of the defaults for
    /// a font Windows has not): Some(family, the style in its list), and
    /// the number of that style.
    fn font_of(&self, h: crate::settings_page::HeadId) -> (Option<(String, usize)>, i32) {
        let hs = crate::settings_page::head(&self.settings, h);
        let d = crate::settings_page::default_head(h);
        match crate::fontlist::resolve(&hs.face, hs.weight).or_else(|| crate::fontlist::resolve(&d.face, d.weight)) {
            Some((family, list, i)) => {
                let n = crate::fontstyle::numbers(&list)[i];
                (Some((family, i)), n)
            }
            None => (None, hs.weight),
        }
    }

    /// A drop-down box of Settings: its menu; the value chosen takes effect
    /// at once.
    fn settings_menu(&mut self, d: sp::Drop, at: RECT) {
        use crate::config::{PICTURE_SIZES, TablesLayout};
        use crate::settings_page::{Drop, NOTDEFS, UI_THEMES, VARIANTS, align_label, head, head_mut, notdef_label, picture_label, style_label, tables_label, variant_label};
        use crate::specimen::Align;
        match d {
            Drop::UiTheme => {
                let rows = UI_THEMES.map(tr);
                let cur = UiTheme::ALL.iter().position(|&t| t == self.settings.ui_theme);
                if let Some(t) = self.pick_menu(at, &rows, cur, None).map(|i| UiTheme::ALL[i]).filter(|t| *t != self.settings.ui_theme) {
                    self.settings.ui_theme = t;
                    let dark = match t {
                        UiTheme::Light => false,
                        UiTheme::Dark => true,
                        UiTheme::Tc => self.tc_dark,
                    };
                    self.set_dark(dark);
                    self.layout_settings();
                }
            }
            Drop::Language => self.language_menu(at),
            Drop::UiFont => {
                let families = crate::fontlist::families();
                let mut rows = vec![trf("GenFontWindows", &[&self.general.font_default])];
                rows.extend(families.iter().cloned());
                let cur = if self.settings.ui_font.is_empty() { Some(0) } else { families.iter().position(|f| f.eq_ignore_ascii_case(&self.settings.ui_font)).map(|i| i + 1) };
                if let Some(i) = self.pick_menu(at, &rows, cur, Some(0)) {
                    let v = if i == 0 { String::new() } else { families[i - 1].clone() };
                    if v != self.settings.ui_font {
                        self.settings.ui_font = v;
                        self.refresh_ui();
                    }
                }
            }
            // Font: the families (font names without the style words); the
            // style nearest to the one shown.
            Drop::Face(h) => {
                let families = crate::fontlist::families();
                let (shown, number) = self.font_of(h);
                let cur = shown.as_ref().and_then(|(f, _)| families.iter().position(|x| x.eq_ignore_ascii_case(f)));
                if let Some(i) = self.pick_menu(at, families, cur, None) {
                    let family = families[i].clone();
                    let list = crate::fontlist::styles_of(&family);
                    let numbers = crate::fontstyle::numbers(&list);
                    let weight = crate::fontstyle::nearest(&list, number).map_or(number, |k| numbers[k]);
                    let hs = head_mut(&mut self.settings, h);
                    (hs.face, hs.weight) = (family, weight);
                    self.looks_changed();
                }
            }
            // Font Style: the upright styles of the family shown.
            Drop::Weight(h) => {
                let (shown, _) = self.font_of(h);
                let Some((family, i)) = shown else { return };
                let list = crate::fontlist::styles_of(&family);
                let rows: Vec<String> = list.iter().map(|s| style_label(s.style)).collect();
                if let Some(k) = self.pick_menu(at, &rows, Some(i), None) {
                    let hs = head_mut(&mut self.settings, h);
                    (hs.face, hs.weight) = (family, crate::fontstyle::numbers(&list)[k]);
                    self.looks_changed();
                }
            }
            Drop::Variant(h) => {
                let rows = VARIANTS.map(variant_label);
                let cur = VARIANTS.iter().position(|&v| v == head(&self.settings, h).variant);
                if let Some(i) = self.pick_menu(at, &rows, cur, None) {
                    head_mut(&mut self.settings, h).variant = VARIANTS[i];
                    self.looks_changed();
                }
            }
            Drop::NotDef => {
                let rows = NOTDEFS.map(notdef_label);
                let cur = NOTDEFS.iter().position(|&n| n == self.settings.specimen.notdef);
                if let Some(i) = self.pick_menu(at, &rows, cur, None) {
                    self.settings.specimen.notdef = NOTDEFS[i];
                    self.looks_changed();
                }
            }
            Drop::TablesLayout => {
                let rows = TablesLayout::ALL.map(tables_label);
                let cur = TablesLayout::ALL.iter().position(|&t| t == self.settings.tables_layout);
                if let Some(i) = self.pick_menu(at, &rows, cur, None) {
                    self.settings.tables_layout = TablesLayout::ALL[i];
                    self.looks_changed();
                }
            }
            Drop::PictureSize => {
                let rows = PICTURE_SIZES.map(picture_label);
                let cur = PICTURE_SIZES.iter().position(|&p| p == self.settings.picture_size);
                if let Some(i) = self.pick_menu(at, &rows, cur, None) {
                    self.settings.picture_size = PICTURE_SIZES[i];
                    self.layout_settings();
                }
            }
            Drop::Align => {
                let rows = Align::ALL.map(align_label);
                let cur = Align::ALL.iter().position(|&a| a == self.settings.typetester.default.align);
                if let Some(i) = self.pick_menu(at, &rows, cur, None) {
                    self.settings.typetester.default.align = Align::ALL[i];
                    self.looks_changed();
                }
            }
        }
    }

    /// A setting that shows in the tabs changed (headings, sizes, .notdef,
    /// the glyph table, the Info tables …): the fonts and the open tab
    /// again, at once.
    fn looks_changed(&mut self) {
        self.make_fonts();
        self.relayout();
        self.layout_settings();
    }

    /// The rows of the label of all glyphs fold (Show off) or unfold.
    fn fold_label(&mut self) {
        let to = if self.settings.glyph_label.is_some() { 1.0 } else { 0.0 };
        if self.sw.is_null() || !gdi::animations_on() {
            self.stv.label_t = to;
            self.label_anim = None;
        } else {
            self.label_anim = Some((std::time::Instant::now(), self.stv.label_t, to));
            unsafe { SetTimer(self.sw, FOLD_TIMER, 15, None) };
        }
        self.layout_settings();
    }

    fn fold_step(&mut self) {
        let Some((since, from, to)) = self.label_anim else {
            unsafe { KillTimer(self.sw, FOLD_TIMER) };
            return;
        };
        let k = (since.elapsed().as_secs_f32() * 1000.0 / FOLD_MS).min(1.0);
        // Ease out.
        let e = 1.0 - (1.0 - k).powi(3);
        self.stv.label_t = from + (to - from) * e;
        if k >= 1.0 {
            self.stv.label_t = to;
            self.label_anim = None;
            unsafe { KillTimer(self.sw, FOLD_TIMER) };
        }
        self.layout_settings();
    }

    /// − or + of a spin box.
    fn settings_step(&mut self, s: sp::Spin, by: i32) {
        use crate::config::{SPECIMEN_SIZE_MAX, SPECIMEN_SIZE_MIN, TYPETESTER_INDENT, TYPETESTER_LEADING, TYPETESTER_SIZE, TYPETESTER_SPACE, TYPETESTER_TRACKING};
        use crate::coverage::{BLOCK_WIDTH_MAX, BLOCK_WIDTH_MIN};
        use crate::settings_page::{Spin, bottom_mut, head_mut};
        let st = &mut self.settings;
        let tenth = |v: f32, d: f32, (lo, hi, _): (f32, f32, f32)| (((v + d) * 10.0).round() / 10.0).clamp(lo, hi);
        let width = |v: u32| (v as i32 + by).clamp(BLOCK_WIDTH_MIN as i32, BLOCK_WIDTH_MAX as i32) as u32;
        match s {
            Spin::UiSize => {
                let cur = if st.ui_font_size > 0 { st.ui_font_size } else { self.general.size_default };
                let r = crate::config::FONT_SIZE_RANGE;
                let v = (cur + by).clamp(*r.start(), *r.end());
                if v != st.ui_font_size {
                    st.ui_font_size = v;
                    self.refresh_ui();
                }
                return;
            }
            Spin::Size(h) => {
                let hs = head_mut(st, h);
                hs.size = (hs.size + by as f32).clamp(5.0, 96.0);
            }
            Spin::Top(h) => {
                let hs = head_mut(st, h);
                hs.margin.0 = (hs.margin.0 + by).clamp(0, 200);
            }
            Spin::Bottom(h) => {
                let b = bottom_mut(st, h);
                *b = (*b + by).clamp(0, 200);
            }
            Spin::SpecimenSize => st.specimen.size_default = (st.specimen.size_default + by).clamp(SPECIMEN_SIZE_MIN, SPECIMEN_SIZE_MAX),
            // Below the smallest size: Off (0).
            Spin::CustomSize => {
                let sp = &mut st.specimen;
                sp.custom_default = match (sp.custom_default, by) {
                    (0, b) if b > 0 => SPECIMEN_SIZE_MIN,
                    (0, _) => 0,
                    (v, b) if v + b < SPECIMEN_SIZE_MIN => 0,
                    (v, b) => (v + b).min(SPECIMEN_SIZE_MAX),
                }
            }
            Spin::BlockWidth => st.coverage.block_width = width(st.coverage.block_width),
            Spin::SubWidth => st.coverage.sub_width = width(st.coverage.sub_width),
            Spin::Zoom => {
                // By 1 % from 5 to 6400 %.
                let cur = (st.outline_zoom_default * 100.0).round() as i32;
                st.outline_zoom_default = (cur + by).clamp(ZOOM_RANGE.0, ZOOM_RANGE.1) as f32 / 100.0;
                self.op.zoom_default = st.outline_zoom_default;
                self.layout_settings();
                return;
            }
            Spin::FoldLines => st.fold_lines = (st.fold_lines + by).clamp(1, 20),
            Spin::TtSize => st.typetester.default.size = (st.typetester.default.size + by).clamp(TYPETESTER_SIZE.0, TYPETESTER_SIZE.1),
            Spin::TtTracking => st.typetester.default.tracking = (st.typetester.default.tracking + by).clamp(TYPETESTER_TRACKING.0, TYPETESTER_TRACKING.1),
            Spin::TtLeading => st.typetester.default.leading = (st.typetester.default.leading + by).clamp(TYPETESTER_LEADING.0, TYPETESTER_LEADING.1),
            Spin::TtIndent => st.typetester.default.indent = tenth(st.typetester.default.indent, 0.1 * by as f32, TYPETESTER_INDENT),
            Spin::TtSpace => st.typetester.default.space = tenth(st.typetester.default.space, 0.1 * by as f32, TYPETESTER_SPACE),
        }
        self.looks_changed();
    }

    /// The language menu: English (built in) and the files of the langs
    /// folder; the interface takes the chosen one at once.
    fn language_menu(&mut self, at: RECT) {
        let mut items = vec![("eng".to_string(), tr("GenLanguageBuiltIn"))];
        items.extend(ini::languages().into_iter().map(|(c, n)| {
            let label = if n == c { c.clone() } else { format!("{n} ({c})") };
            (c, label)
        }));
        let rows: Vec<String> = items.iter().map(|(_, l)| l.clone()).collect();
        let cur = items.iter().position(|(c, _)| *c == self.settings.language);
        if let Some((code, _)) = self.pick_menu(at, &rows, cur, None).and_then(|i| items.get(i)) {
            if *code != self.settings.language {
                self.settings.language = code.clone();
                ini::load_language(code);
                self.refresh_ui();
            }
        }
    }

    /// The language, the number format or the interface font changed:
    /// every text of the window again (the open tab at once, the others
    /// when opened), and of Settings and About.
    pub(super) fn refresh_ui(&mut self) {
        apply_number_format(&self.settings.number_format);
        self.doc = self.file.info(self.face);
        self.face_names = self.file.face_names();
        self.reset_glyphs();
        self.make_fonts();
        self.relayout();
        self.layout_settings();
        self.layout_about();
    }

    /// A theme colour changed: the palette of the theme in use follows at
    /// once (every tab, Settings, About).
    fn set_theme_color(&mut self, row: usize, theme: usize, c: u32) {
        if self.settings.theme[theme][row] == c {
            return;
        }
        self.settings.theme[theme][row] = c;
        if theme == self.dark as usize {
            self.pal = palette(&self.settings, self.dark);
            unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
            for e in [self.toc_edit, self.cov_edit, self.custom_edit, self.field_edit] {
                if !e.is_null() {
                    unsafe { InvalidateRect(e, std::ptr::null(), 1) };
                }
            }
        }
        self.invalidate();
        self.invalidate_settings();
    }

    /// A colour of Settings: of the theme, of a heading, of the band behind
    /// H2, of a Coverage bar, of the outline of the glyph panel.
    fn set_color(&mut self, c: sp::Color, v: u32) {
        use crate::settings_page::{Color, head_mut};
        match c {
            Color::Theme(row, t) => self.set_theme_color(row, t, v),
            Color::Head(h, t) => {
                let hs = head_mut(&mut self.settings, h);
                if t == 0 {
                    hs.light = v;
                } else {
                    hs.dark = v;
                }
                self.relayout();
                self.invalidate();
                self.invalidate_settings();
            }
            Color::Back(t) => {
                self.settings.specimen.h2_back[t] = Some(v);
                self.invalidate();
                self.invalidate_settings();
            }
            Color::Bar(i) => {
                self.settings.bar_colors[i] = v;
                // The bars take their colours from the palette.
                self.pal = palette(&self.settings, self.dark);
                self.invalidate();
                self.invalidate_settings();
            }
            Color::Fill(t) => {
                self.settings.outline_fill[t] = v;
                self.invalidate();
                self.invalidate_settings();
            }
        }
    }

    /// The factory value of a colour (an empty code).
    fn default_color(&self, c: sp::Color) -> u32 {
        use crate::settings_page::{Color, head};
        match c {
            Color::Theme(row, 0) => crate::config::THEME_COLORS[row].1,
            Color::Theme(row, _) => crate::config::THEME_COLORS[row].2,
            Color::Head(h, t) => {
                let d = Settings::default();
                let hs = head(&d, h);
                if t == 0 { hs.light } else { hs.dark }
            }
            Color::Back(t) => self.settings.theme[t][sp::BACK_ROW],
            Color::Bar(i) => crate::config::BAR_COLORS[i],
            Color::Fill(t) => crate::config::OUTLINE_FILL[t],
        }
    }

    /// The colour dialog of Windows (all colours open, the custom colours
    /// kept while the window is open).
    fn pick_color(&mut self, c: sp::Color) {
        use windows_sys::Win32::UI::Controls::Dialogs::{CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW};
        self.end_field_edit(true);
        let mut cc: CHOOSECOLORW = unsafe { std::mem::zeroed() };
        cc.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
        cc.hwndOwner = self.sw;
        cc.rgbResult = gdi::rgb(sp::color_of(c, &self.settings));
        cc.lpCustColors = self.custom_colors.as_mut_ptr();
        cc.Flags = CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR;
        if unsafe { ChooseColorW(&mut cc) } != 0 {
            // COLORREF (0x00BBGGRR) back to 0xRRGGBB: the same swap.
            self.set_color(c, gdi::rgb(cc.rgbResult));
        }
    }

    /// The text of a field as the editor starts with it.
    fn field_text(&self, field: Field) -> String {
        use crate::settings_page::{Spin, spin_text};
        match field {
            Field::Code(c) => crate::config::hex(sp::color_of(c, &self.settings)),
            Field::Locale => self.number_locale.clone(),
            Field::Spin(Spin::UiSize) => if self.settings.ui_font_size > 0 { self.settings.ui_font_size.to_string() } else { String::new() },
            Field::Spin(Spin::CustomSize) => self.settings.specimen.custom_default.to_string(),
            Field::Spin(s) => spin_text(s, &self.general, &self.settings),
            Field::Controls => crate::config::code_points_text(&self.settings.glyph_controls_always),
            Field::LabelText => self.settings.glyph_label.clone().unwrap_or_default(),
            Field::Cursor(i) => self.settings.hand_cursors[i].clone(),
        }
    }

    pub(super) fn field_font(&self, field: Field) -> HFONT {
        if matches!(field, Field::Code(..)) { self.fonts.code } else { self.fonts.ui }
    }

    /// Click on a field: an EDIT over it with its text selected; Enter or a
    /// click elsewhere keeps it, Esc drops it.
    fn start_field_edit(&mut self, field: Field) {
        if self.edit_field == Some(field) || self.sw.is_null() {
            return;
        }
        self.end_field_edit(true);
        let class = wide("EDIT");
        let centred = if matches!(field, Field::Spin(_)) { ES_CENTER as u32 } else { 0 };
        let style = WS_CHILD | ES_AUTOHSCROLL as u32 | centred;
        let e = unsafe { CreateWindowExW(0, class.as_ptr(), std::ptr::null(), style, 0, 0, 0, 0, self.sw, ID_FIELD_EDIT as _, ini::module_handle(), std::ptr::null()) };
        if e.is_null() {
            return;
        }
        let t = wide(&self.field_text(field));
        unsafe {
            SendMessageW(e, WM_SETFONT, self.field_font(field) as WPARAM, 1);
            SetWindowTextW(e, t.as_ptr());
            let limit = if matches!(field, Field::Controls | Field::LabelText | Field::Cursor(_)) { 260 } else { 31 };
            SendMessageW(e, windows_sys::Win32::UI::Controls::EM_LIMITTEXT, limit, 0);
            SetWindowSubclass(e, Some(field_edit_proc), 3, 0);
        }
        self.field_edit = e;
        self.edit_field = Some(field);
        self.place_field_edit();
        unsafe {
            SetFocus(e);
            SendMessageW(e, windows_sys::Win32::UI::Controls::EM_SETSEL, 0, -1);
        }
        self.invalidate_settings();
    }

    /// The field editor follows its field (scrolling); hidden off the page.
    pub(super) fn place_field_edit(&mut self) {
        let Some(field) = self.edit_field else { return };
        if self.sw.is_null() {
            return;
        }
        let at = self.stv.field_rect(self.dpi, field);
        let font = self.field_font(field);
        let spin = matches!(field, Field::Spin(_));
        unsafe {
            match at {
                Some(r) => {
                    let dc = GetDC(self.sw);
                    let h = gdi::with_font(dc, font, || gdi::line_height(dc)) + 2;
                    ReleaseDC(self.sw, dc);
                    let (x, right) = if spin { (r.left + 2, r.right - 2) } else { (r.left + scale(6, self.dpi), r.right - scale(4, self.dpi)) };
                    let top = r.top + (r.bottom - r.top - h) / 2;
                    MoveWindow(self.field_edit, x, top, (right - x).max(1), h, 1);
                    ShowWindow(self.field_edit, SW_SHOWNA);
                }
                None => {
                    ShowWindow(self.field_edit, SW_HIDE);
                }
            }
        }
    }

    /// The field editor closes: `apply` takes a valid value (empty: the
    /// default); a value that is not valid changes nothing.
    pub(super) fn end_field_edit(&mut self, apply: bool) {
        use crate::config::{CUSTOM_SIZE, HAND_CURSORS, OUTLINE_ZOOM, SPECIMEN_SIZE, SPECIMEN_SIZE_MAX, SPECIMEN_SIZE_MIN, TYPETESTER_INDENT, TYPETESTER_LEADING, TYPETESTER_SIZE, TYPETESTER_SPACE, TYPETESTER_TRACKING};
        use crate::coverage::{BLOCK_WIDTH, BLOCK_WIDTH_MAX, BLOCK_WIDTH_MIN, SUB_WIDTH};
        use crate::settings_page::{Spin, bottom, bottom_mut, head, head_mut};
        if self.field_edit.is_null() {
            return;
        }
        let text = window_text(self.field_edit);
        let field = self.edit_field.take();
        let e = std::mem::replace(&mut self.field_edit, std::ptr::null_mut());
        unsafe {
            if GetFocus() == e && !self.sw.is_null() {
                SetFocus(self.sw);
            }
            DestroyWindow(e);
        }
        let t = text.trim();
        let int = |lo: i32, hi: i32, d: i32| if t.is_empty() { Some(d) } else { t.parse::<i32>().ok().filter(|v| (lo..=hi).contains(v)) };
        // A number with one decimal (a comma too); a % sign is allowed.
        let float = |lo: f32, hi: f32, d: f32| {
            if t.is_empty() {
                return Some(d);
            }
            t.trim_end_matches('%').trim().replace(',', ".").parse::<f32>().ok().filter(|v| (lo..=hi).contains(v)).map(|v| (v * 10.0).round() / 10.0)
        };
        let factory = Settings::default();
        match (apply, field) {
            (true, Some(Field::Code(c))) => {
                if let Some(v) = if t.is_empty() { Some(self.default_color(c)) } else { crate::config::parse_hex(t) } {
                    self.set_color(c, v);
                }
            }
            (true, Some(Field::Locale)) => {
                if let Some(v) = crate::config::valid_number_format(t) {
                    self.number_locale = if v == "system" { String::new() } else { v.clone() };
                    if v != self.settings.number_format {
                        self.settings.number_format = v;
                        self.refresh_ui();
                    }
                }
            }
            (true, Some(Field::Spin(Spin::UiSize))) => {
                let r = crate::config::FONT_SIZE_RANGE;
                if let Some(v) = int(*r.start(), *r.end(), 0).filter(|v| *v != self.settings.ui_font_size) {
                    self.settings.ui_font_size = v;
                    self.refresh_ui();
                }
            }
            (true, Some(Field::Spin(Spin::Zoom))) => {
                if let Some(v) = float(5.0, 6400.0, OUTLINE_ZOOM * 100.0) {
                    self.settings.outline_zoom_default = v / 100.0;
                    self.op.zoom_default = self.settings.outline_zoom_default;
                }
            }
            (true, Some(Field::Spin(s))) => {
                let st = &mut self.settings;
                let tt = &mut st.typetester.default;
                let changed = match s {
                    Spin::Size(h) => float(5.0, 96.0, head(&factory, h).size).map(|v| head_mut(st, h).size = v).is_some(),
                    Spin::Top(h) => int(0, 200, head(&factory, h).margin.0).map(|v| head_mut(st, h).margin.0 = v).is_some(),
                    Spin::Bottom(h) => int(0, 200, bottom(&factory, h)).map(|v| *bottom_mut(st, h) = v).is_some(),
                    Spin::SpecimenSize => int(SPECIMEN_SIZE_MIN, SPECIMEN_SIZE_MAX, SPECIMEN_SIZE).map(|v| st.specimen.size_default = v).is_some(),
                    Spin::CustomSize => int(0, SPECIMEN_SIZE_MAX, CUSTOM_SIZE).filter(|v| *v == 0 || *v >= SPECIMEN_SIZE_MIN).map(|v| st.specimen.custom_default = v).is_some(),
                    Spin::BlockWidth => int(BLOCK_WIDTH_MIN as i32, BLOCK_WIDTH_MAX as i32, BLOCK_WIDTH as i32).map(|v| st.coverage.block_width = v as u32).is_some(),
                    Spin::SubWidth => int(BLOCK_WIDTH_MIN as i32, BLOCK_WIDTH_MAX as i32, SUB_WIDTH as i32).map(|v| st.coverage.sub_width = v as u32).is_some(),
                    Spin::FoldLines => int(1, 20, factory.fold_lines).map(|v| st.fold_lines = v).is_some(),
                    Spin::TtSize => int(TYPETESTER_SIZE.0, TYPETESTER_SIZE.1, TYPETESTER_SIZE.2).map(|v| tt.size = v).is_some(),
                    Spin::TtTracking => int(TYPETESTER_TRACKING.0, TYPETESTER_TRACKING.1, TYPETESTER_TRACKING.2).map(|v| tt.tracking = v).is_some(),
                    Spin::TtLeading => int(TYPETESTER_LEADING.0, TYPETESTER_LEADING.1, TYPETESTER_LEADING.2).map(|v| tt.leading = v).is_some(),
                    Spin::TtIndent => float(TYPETESTER_INDENT.0, TYPETESTER_INDENT.1, TYPETESTER_INDENT.2).map(|v| tt.indent = v).is_some(),
                    Spin::TtSpace => float(TYPETESTER_SPACE.0, TYPETESTER_SPACE.1, TYPETESTER_SPACE.2).map(|v| tt.space = v).is_some(),
                    Spin::UiSize | Spin::Zoom => false,
                };
                if changed {
                    self.looks_changed();
                }
            }
            (true, Some(Field::Controls)) => {
                // Empty: none; text without a code point is not valid.
                let v = crate::config::parse_code_points(t);
                if (t.is_empty() || !v.is_empty()) && v != self.settings.glyph_controls_always {
                    self.settings.glyph_controls_always = v;
                    self.looks_changed();
                }
            }
            (true, Some(Field::LabelText)) => {
                // Empty or 1: the built-in text; 0: no label.
                let v = crate::config::label_text(t);
                if v != self.settings.glyph_label {
                    let fold = v.is_some() != self.settings.glyph_label.is_some();
                    self.settings.glyph_label = v;
                    self.relayout();
                    if fold {
                        self.fold_label();
                    }
                }
            }
            (true, Some(Field::Cursor(i))) => {
                let v = if t.is_empty() { HAND_CURSORS[i].to_string() } else { t.trim_matches('"').trim().to_string() };
                if v != self.settings.hand_cursors[i] {
                    self.settings.hand_cursors[i] = v;
                    // Made again from the new file when next needed.
                    let c = std::mem::replace(&mut self.hands[i], std::ptr::null_mut());
                    if !c.is_null() {
                        unsafe { DestroyCursor(c) };
                    }
                }
            }
            _ => {}
        }
        self.layout_settings();
    }

    fn paint_panel(&mut self, hwnd: HWND, dc: HDC) {
        let mut c = rect(0, 0, 0, 0);
        unsafe { GetClientRect(hwnd, &mut c) };
        let (w, h) = (c.right.max(1), c.bottom.max(1));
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
            let old_bmp = SelectObject(mem, bmp);
            SetBkMode(mem, TRANSPARENT as _);
            let f = self.panel_fonts();
            if hwnd == self.sw {
                self.stv.paint(mem, canvas, &f, &self.pal, self.dpi, &self.general, &self.settings, self.edit_field);
            } else {
                let text = self.about_text();
                self.av.paint(mem, canvas, &f, &self.pal, self.dpi, &text);
            }
            BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old_bmp);
            DeleteObject(bmp);
            DeleteDC(mem);
        }
    }

    /// Where the mouse is over a panel window: the title row moves it, the
    /// edges of Settings size it.
    fn panel_hit(&self, hwnd: HWND, x: i32, y: i32) -> u32 {
        let mut c = rect(0, 0, 0, 0);
        unsafe { GetClientRect(hwnd, &mut c) };
        if hwnd == self.sw {
            let g = scale(GRIP, self.dpi);
            let (l, r, t, b) = (x < g, x >= c.right - g, y < g, y >= c.bottom - g);
            let edge = match (l, r, t, b) {
                (true, _, true, _) => Some(HTTOPLEFT),
                (_, true, true, _) => Some(HTTOPRIGHT),
                (true, _, _, true) => Some(HTBOTTOMLEFT),
                (_, true, _, true) => Some(HTBOTTOMRIGHT),
                (true, ..) => Some(HTLEFT),
                (_, true, ..) => Some(HTRIGHT),
                (_, _, true, _) => Some(HTTOP),
                (.., true) => Some(HTBOTTOM),
                _ => None,
            };
            if let Some(e) = edge {
                return e;
            }
        }
        HTCLIENT
    }

    /// The title row of a panel window (it moves the window).
    fn over_title(&self, hwnd: HWND, x: i32, y: i32) -> bool {
        let r = if hwnd == self.sw { self.stv.drag_rect() } else { self.av.drag_rect() };
        in_rect(&r, x, y)
    }

    /// Take a panel window by its title row: it follows the mouse, the
    /// grabbing hand shows.
    fn start_panel_drag(&mut self, hwnd: HWND) {
        let mut pt = POINT { x: 0, y: 0 };
        let mut wr = rect(0, 0, 0, 0);
        unsafe {
            GetCursorPos(&mut pt);
            GetWindowRect(hwnd, &mut wr);
        }
        self.panel_drag = Some((hwnd, POINT { x: pt.x - wr.left, y: pt.y - wr.top }));
        unsafe {
            SetCapture(hwnd);
            SetCursor(self.hand_cursor(true));
        }
    }

    /// The mouse moves while a panel window is held: true, it moved.
    fn panel_drag_move(&mut self, hwnd: HWND) -> bool {
        let Some((w, off)) = self.panel_drag else { return false };
        if w != hwnd {
            return false;
        }
        let mut pt = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut pt);
            SetWindowPos(hwnd, std::ptr::null_mut(), pt.x - off.x, pt.y - off.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            SetCursor(self.hand_cursor(true));
        }
        true
    }

    fn end_panel_drag(&mut self) {
        if let Some((w, _)) = self.panel_drag.take() {
            if unsafe { GetCapture() } == w {
                unsafe { ReleaseCapture() };
            }
        }
    }
}

unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // The shadow follows the window (moved, sized, shown, hidden); the
    // window goes on (WM_MOVE, WM_SIZE come from DefWindowProc).
    match msg {
        WM_WINDOWPOSCHANGED => shadow_follow(hwnd, None, None),
        WM_NCDESTROY => shadow_forget(hwnd),
        _ => {}
    }
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle_panel(hwnd, msg, wparam, lparam)));
    match r {
        Ok(Some(v)) => v,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn handle_panel(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let v = viewer_of_panel(hwnd)?;
    let settings = hwnd == v.sw;
    match msg {
        WM_ERASEBKGND => Some(1),
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            let dc = unsafe { BeginPaint(hwnd, &mut ps) };
            v.paint_panel(hwnd, dc);
            unsafe { EndPaint(hwnd, &ps) };
            Some(0)
        }
        WM_NCHITTEST => {
            let mut pt = POINT { x: (lparam & 0xFFFF) as u16 as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32 };
            unsafe { ScreenToClient(hwnd, &mut pt) };
            Some(v.panel_hit(hwnd, pt.x, pt.y) as LRESULT)
        }
        WM_TIMER if settings && wparam == FOLD_TIMER => {
            v.fold_step();
            Some(0)
        }
        WM_GETMINMAXINFO if settings => {
            let dc = unsafe { GetDC(hwnd) };
            let (w, h) = SettingsView::min_size(dc, v.dpi, &v.panel_fonts());
            unsafe { ReleaseDC(hwnd, dc) };
            let mm = unsafe { &mut *(lparam as *mut MINMAXINFO) };
            mm.ptMinTrackSize = POINT { x: w, y: h };
            Some(0)
        }
        WM_SIZE => {
            if settings {
                v.layout_settings();
            } else {
                v.layout_about();
            }
            Some(0)
        }
        WM_VSCROLL if settings => {
            v.settings_scroll(true, (wparam & 0xFFFF) as i32);
            Some(0)
        }
        WM_HSCROLL if settings => {
            v.settings_scroll(false, (wparam & 0xFFFF) as i32);
            Some(0)
        }
        WM_MOUSEWHEEL if settings => {
            let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i32;
            // Shift+wheel: sideways.
            v.settings_wheel(delta, wparam & 0x0004 != 0);
            Some(0)
        }
        WM_MOUSEHWHEEL if settings => {
            let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i32;
            v.settings_wheel(delta, true);
            Some(0)
        }
        WM_CTLCOLOREDIT => {
            if lparam as HWND != v.field_edit {
                return None;
            }
            let dc = wparam as HDC;
            unsafe {
                SetTextColor(dc, v.pal.text);
                SetBkColor(dc, v.pal.back);
            }
            Some(v.edit_brush() as LRESULT)
        }
        WM_FIELD_APPLY | WM_FIELD_CANCEL => {
            // Only for the editor that sent it (a later one may be open).
            if wparam as HWND == v.field_edit {
                v.end_field_edit(msg == WM_FIELD_APPLY);
            }
            Some(0)
        }
        WM_KEYDOWN => {
            let vk = wparam as u16;
            if vk == VK_ESCAPE {
                if settings { v.close_settings() } else { v.close_about() }
            } else if settings {
                let code = match vk {
                    VK_UP => Some(SB_LINEUP),
                    VK_DOWN => Some(SB_LINEDOWN),
                    VK_PRIOR => Some(SB_PAGEUP),
                    VK_NEXT => Some(SB_PAGEDOWN),
                    VK_HOME => Some(SB_TOP),
                    VK_END => Some(SB_BOTTOM),
                    _ => None,
                };
                if let Some(c) = code {
                    v.settings_scroll(true, c as i32);
                }
            }
            Some(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            unsafe { SetFocus(hwnd) };
            let (x, y) = lparam_xy(lparam);
            if v.over_title(hwnd, x, y) {
                if settings {
                    v.end_field_edit(true);
                }
                v.start_panel_drag(hwnd);
            } else if settings {
                v.settings_click(x, y);
            } else if v.av.over_close(x, y) {
                v.close_about();
            }
            Some(0)
        }
        WM_LBUTTONUP => {
            if v.panel_drag.is_some_and(|(w, _)| w == hwnd) {
                v.end_panel_drag();
            }
            Some(0)
        }
        WM_CAPTURECHANGED => {
            if v.panel_drag.is_some_and(|(w, _)| w == hwnd) {
                v.panel_drag = None;
            }
            Some(0)
        }
        WM_MOUSEMOVE => {
            if v.panel_drag_move(hwnd) {
                return Some(0);
            }
            let (x, y) = lparam_xy(lparam);
            if settings {
                v.settings_mouse_move(x, y);
            } else {
                let hot = v.av.over_close(x, y);
                if hot != v.av.hover {
                    if !v.about_tracking {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        unsafe { TrackMouseEvent(&mut tme) };
                        v.about_tracking = true;
                    }
                    v.av.hover = hot;
                    v.invalidate_settings();
                }
            }
            Some(0)
        }
        WM_MOUSELEAVE_MSG => {
            if settings {
                v.sw_tracking = false;
                if v.stv.hover != sp::Hover::None {
                    v.stv.hover = sp::Hover::None;
                    v.invalidate_settings();
                }
            } else {
                v.about_tracking = false;
                if v.av.hover {
                    v.av.hover = false;
                    v.invalidate_settings();
                }
            }
            Some(0)
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as u32 != HTCLIENT {
                return None;
            }
            // The title row: our hand (grabbing while held).
            let mut pt = POINT { x: 0, y: 0 };
            unsafe {
                GetCursorPos(&mut pt);
                ScreenToClient(hwnd, &mut pt);
            }
            let held = v.panel_drag.is_some_and(|(w, _)| w == hwnd);
            if held || v.over_title(hwnd, pt.x, pt.y) {
                let c = v.hand_cursor(held);
                unsafe { SetCursor(c) };
                return Some(1);
            }
            let hand = settings && v.stv.is_button();
            unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), if hand { IDC_HAND } else { IDC_ARROW })) };
            Some(1)
        }
        _ => None,
    }
}
