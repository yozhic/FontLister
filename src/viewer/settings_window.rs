//! The Settings and About windows: pop-up windows of their own (they can be
//! moved off the plugin window to watch the settings take effect), drawn
//! as the panels of the plugin: a thin frame, a title row with the close
//! button; the shadow of Windows (CS_DROPSHADOW). Settings: sections on
//! the left, the page on the right; the window can be moved by its title
//! row and sized by its edges. About: the text, moved by its title row.
//! Every change takes effect at once in the plugin window; the INI file is
//! written when the plugin window closes.

use super::*;
use crate::settings_page::{self as sp, AboutView, Field, PageFonts as PanelFonts, SettingsView};

const PANEL_CLASS: &str = "FontListerPanel";
/// The edge of the Settings window that sizes it (96 dpi).
const GRIP: i32 = 6;

pub(super) fn register_class() -> bool {
    let name = wide(PANEL_CLASS);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS | CS_DROPSHADOW,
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
    unsafe { RegisterClassExW(&wc) != 0 || windows_sys::Win32::Foundation::GetLastError() == 1410 }
}

pub(super) fn unregister_class() {
    let name = wide(PANEL_CLASS);
    unsafe { UnregisterClassW(name.as_ptr(), ini::module_handle()) };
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
        PanelFonts { ui: self.fonts.ui, bold: self.fonts.bold, code: self.fonts.code, title: self.panel_title }
    }

    /// The menu button of the tab bar: Settings, About.
    pub(super) fn main_menu(&mut self) {
        let Some(r) = self.menu_rect else { return };
        let mut pt = POINT { x: r.left, y: r.bottom };
        unsafe { ClientToScreen(self.hwnd, &mut pt) };
        let rows = [(crate::icons::SLIDERS, tr("MenuSettings")), (crate::icons::INFO, tr("MenuAbout"))];
        let items = rows.iter().map(|(i, t)| popup_menu::Item::new(i, t.clone())).collect();
        let chosen = match popup_menu::show(self.hwnd, pt, items, &self.pal, self.dark, self.fonts.ui, self.dpi) {
            Ok(c) => c,
            // No window of our own: the menu of Windows, without icons.
            Err(()) => unsafe {
                let menu = CreatePopupMenu();
                for (i, (_, t)) in rows.iter().enumerate() {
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
        self.general = self.general_values();
        let dc = unsafe { GetDC(self.hwnd) };
        let f = self.panel_fonts();
        let (size, _) = SettingsView::natural(dc, self.dpi, &f, &self.general, &self.settings.specimen);
        unsafe { ReleaseDC(self.hwnd, dc) };
        let sw = self.create_panel(&tr("MenuSettings"), size, self.sw_rect);
        if sw.is_null() {
            return;
        }
        let sb = wide("SCROLLBAR");
        let bar = |style: u32| unsafe { CreateWindowExW(0, sb.as_ptr(), std::ptr::null(), WS_CHILD | style, 0, 0, 0, 0, sw, std::ptr::null_mut(), ini::module_handle(), std::ptr::null()) };
        self.sw_vbar = bar(SBS_VERT as u32);
        self.sw_hbar = bar(SBS_HORZ as u32);
        self.sw = sw;
        self.stv.hover = sp::Hover::None;
        self.apply_scrollbar_theme();
        self.layout_settings();
        unsafe { ShowWindow(sw, SW_SHOW) };
    }

    /// Close Settings (the close button, Esc, the plugin window closes);
    /// a field being edited keeps its value.
    pub(super) fn close_settings(&mut self) {
        if self.sw.is_null() {
            return;
        }
        self.end_field_edit(true);
        let sw = std::mem::replace(&mut self.sw, std::ptr::null_mut());
        let mut r = rect(0, 0, 0, 0);
        unsafe {
            GetWindowRect(sw, &mut r);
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
        let w = self.create_panel(&tr("MenuAbout"), size, None);
        if w.is_null() {
            return;
        }
        self.about = w;
        self.av.hover = false;
        self.layout_about();
        unsafe { ShowWindow(w, SW_SHOW) };
    }

    pub(super) fn close_about(&mut self) {
        if self.about.is_null() {
            return;
        }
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
        self.stv.layout(dc, &c, self.dpi, sb, hb, &f, &self.general, &self.settings.specimen);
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
                        self.specimen_changed();
                    }
                    Toggle::H2Border => {
                        self.settings.specimen.h2_border = !self.settings.specimen.h2_border;
                        self.specimen_changed();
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

    /// The font families of Windows, sorted (without the vertical @ ones).
    fn font_families(&mut self) -> Vec<String> {
        if let Some(f) = &self.font_families {
            return f.clone();
        }
        unsafe extern "system" fn each(lf: *const LOGFONTW, _tm: *const TEXTMETRICW, _kind: u32, data: LPARAM) -> i32 {
            let names = unsafe { &mut *(data as *mut Vec<String>) };
            let face = unsafe { &(*lf).lfFaceName };
            let n = face.iter().position(|&c| c == 0).unwrap_or(face.len());
            let name = String::from_utf16_lossy(&face[..n]);
            if !name.is_empty() && !name.starts_with('@') {
                names.push(name);
            }
            1
        }
        let mut names: Vec<String> = Vec::new();
        unsafe {
            let dc = GetDC(self.hwnd);
            let mut lf: LOGFONTW = std::mem::zeroed();
            lf.lfCharSet = DEFAULT_CHARSET as u8;
            EnumFontFamiliesExW(dc, &lf, Some(each), &mut names as *mut Vec<String> as LPARAM, 0);
            ReleaseDC(self.hwnd, dc);
        }
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        self.font_families = Some(names.clone());
        names
    }

    /// A drop-down box of Settings: its menu; the value chosen takes effect
    /// at once.
    fn settings_menu(&mut self, d: sp::Drop, at: RECT) {
        use crate::settings_page::{Drop, NOTDEFS, UI_THEMES, VARIANTS, WEIGHTS, head, head_mut, notdef_label, variant_label, weight_label};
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
                let families = self.font_families();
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
            Drop::Face(h) => {
                let families = self.font_families();
                let cur = families.iter().position(|f| f.eq_ignore_ascii_case(&head(&self.settings.specimen, h).face));
                if let Some(i) = self.pick_menu(at, &families, cur, None) {
                    head_mut(&mut self.settings.specimen, h).face = families[i].clone();
                    self.specimen_changed();
                }
            }
            Drop::Weight(h) => {
                let rows = WEIGHTS.map(weight_label);
                let cur = WEIGHTS.iter().position(|&w| w == head(&self.settings.specimen, h).weight);
                if let Some(i) = self.pick_menu(at, &rows, cur, None) {
                    head_mut(&mut self.settings.specimen, h).weight = WEIGHTS[i];
                    self.specimen_changed();
                }
            }
            Drop::Variant(h) => {
                let rows = VARIANTS.map(variant_label);
                let cur = VARIANTS.iter().position(|&v| v == head(&self.settings.specimen, h).variant);
                if let Some(i) = self.pick_menu(at, &rows, cur, None) {
                    head_mut(&mut self.settings.specimen, h).variant = VARIANTS[i];
                    self.specimen_changed();
                }
            }
            Drop::NotDef => {
                let rows = NOTDEFS.map(notdef_label);
                let cur = NOTDEFS.iter().position(|&n| n == self.settings.specimen.notdef);
                if let Some(i) = self.pick_menu(at, &rows, cur, None) {
                    self.settings.specimen.notdef = NOTDEFS[i];
                    self.specimen_changed();
                }
            }
        }
    }

    /// The headings, sizes or .notdef of Specimen changed: their fonts and
    /// the open tab again, at once.
    fn specimen_changed(&mut self) {
        self.make_fonts();
        self.relayout();
        self.layout_settings();
    }

    /// − or + of a spin box.
    fn settings_step(&mut self, s: sp::Spin, by: i32) {
        use crate::config::{SPECIMEN_SIZE_MAX, SPECIMEN_SIZE_MIN};
        use crate::settings_page::{Spin, head_mut};
        let st = &mut self.settings.specimen;
        match s {
            Spin::UiSize => {
                let cur = if self.settings.ui_font_size > 0 { self.settings.ui_font_size } else { self.general.size_default };
                let r = crate::config::FONT_SIZE_RANGE;
                let v = (cur + by).clamp(*r.start(), *r.end());
                if v != self.settings.ui_font_size {
                    self.settings.ui_font_size = v;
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
            Spin::Bottom(1) => st.sh_margin_bottom = (st.sh_margin_bottom + by).clamp(0, 200),
            Spin::Bottom(h) => {
                let hs = head_mut(st, h);
                hs.margin.1 = (hs.margin.1 + by).clamp(0, 200);
            }
            Spin::SpecimenSize => st.size_default = (st.size_default + by).clamp(SPECIMEN_SIZE_MIN, SPECIMEN_SIZE_MAX),
            // Below the smallest size: Off (0).
            Spin::CustomSize => {
                st.custom_default = match (st.custom_default, by) {
                    (0, b) if b > 0 => SPECIMEN_SIZE_MIN,
                    (0, _) => 0,
                    (v, b) if v + b < SPECIMEN_SIZE_MIN => 0,
                    (v, b) => (v + b).min(SPECIMEN_SIZE_MAX),
                }
            }
        }
        self.specimen_changed();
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

    /// A colour of Settings: of the theme, of a Specimen heading, of the
    /// band behind H2.
    fn set_color(&mut self, c: sp::Color, v: u32) {
        use crate::settings_page::{Color, head_mut};
        match c {
            Color::Theme(row, t) => self.set_theme_color(row, t, v),
            Color::Head(h, t) => {
                let hs = head_mut(&mut self.settings.specimen, h);
                if t == 0 {
                    hs.light = v;
                } else {
                    hs.dark = v;
                }
                self.invalidate();
                self.invalidate_settings();
            }
            Color::Back(t) => {
                self.settings.specimen.h2_back[t] = Some(v);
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
                let d = crate::config::SpecimenSettings::default();
                let hs = head(&d, h);
                if t == 0 { hs.light } else { hs.dark }
            }
            Color::Back(t) => self.settings.theme[t][sp::BACK_ROW],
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
        cc.rgbResult = gdi::rgb(sp::color_of(c, &self.settings.theme, &self.settings.specimen));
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
            Field::Code(c) => crate::config::hex(sp::color_of(c, &self.settings.theme, &self.settings.specimen)),
            Field::Locale => self.number_locale.clone(),
            Field::Spin(Spin::UiSize) => if self.settings.ui_font_size > 0 { self.settings.ui_font_size.to_string() } else { String::new() },
            Field::Spin(Spin::CustomSize) => self.settings.specimen.custom_default.to_string(),
            Field::Spin(s) => spin_text(s, &self.general, &self.settings.specimen),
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
            SendMessageW(e, windows_sys::Win32::UI::Controls::EM_LIMITTEXT, 31, 0);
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
        use crate::config::{CUSTOM_SIZE, SPECIMEN_SIZE, SPECIMEN_SIZE_MAX, SPECIMEN_SIZE_MIN, SpecimenSettings};
        use crate::settings_page::{Spin, head, head_mut};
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
        let int = |lo: i32, hi: i32| t.parse::<i32>().ok().filter(|v| (lo..=hi).contains(v));
        let factory = SpecimenSettings::default();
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
                let v = if t.is_empty() { Some(0) } else { int(*r.start(), *r.end()) };
                if let Some(v) = v.filter(|v| *v != self.settings.ui_font_size) {
                    self.settings.ui_font_size = v;
                    self.refresh_ui();
                }
            }
            (true, Some(Field::Spin(s))) => {
                let st = &mut self.settings.specimen;
                let changed = match s {
                    Spin::Size(h) => {
                        let v = if t.is_empty() { Some(head(&factory, h).size) } else { t.replace(',', ".").parse::<f32>().ok().filter(|v| (5.0..=96.0).contains(v)) };
                        v.map(|v| head_mut(st, h).size = (v * 10.0).round() / 10.0).is_some()
                    }
                    Spin::Top(h) => (if t.is_empty() { Some(head(&factory, h).margin.0) } else { int(0, 200) }).map(|v| head_mut(st, h).margin.0 = v).is_some(),
                    Spin::Bottom(1) => (if t.is_empty() { Some(factory.sh_margin_bottom) } else { int(0, 200) }).map(|v| st.sh_margin_bottom = v).is_some(),
                    Spin::Bottom(h) => (if t.is_empty() { Some(head(&factory, h).margin.1) } else { int(0, 200) }).map(|v| head_mut(st, h).margin.1 = v).is_some(),
                    Spin::SpecimenSize => (if t.is_empty() { Some(SPECIMEN_SIZE) } else { int(SPECIMEN_SIZE_MIN, SPECIMEN_SIZE_MAX) }).map(|v| st.size_default = v).is_some(),
                    Spin::CustomSize => (if t.is_empty() { Some(CUSTOM_SIZE) } else { int(0, SPECIMEN_SIZE_MAX).filter(|v| *v == 0 || *v >= SPECIMEN_SIZE_MIN) }).map(|v| st.custom_default = v).is_some(),
                    Spin::UiSize => false,
                };
                if changed {
                    self.specimen_changed();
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
                self.stv.paint(mem, canvas, &f, &self.pal, self.dpi, &self.settings.theme, &self.general, &self.settings.specimen, self.edit_field);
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
            if in_rect(&self.stv.drag_rect(), x, y) {
                return HTCAPTION;
            }
        } else if in_rect(&self.av.drag_rect(), x, y) {
            return HTCAPTION;
        }
        HTCLIENT
    }
}

unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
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
        WM_GETMINMAXINFO if settings => {
            let dc = unsafe { GetDC(hwnd) };
            let (_, (w, h)) = SettingsView::natural(dc, v.dpi, &v.panel_fonts(), &v.general, &v.settings.specimen);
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
            if settings {
                v.settings_click(x, y);
            } else if v.av.over_close(x, y) {
                v.close_about();
            }
            Some(0)
        }
        WM_MOUSEMOVE => {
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
            let hand = settings && v.stv.is_button();
            unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), if hand { IDC_HAND } else { IDC_ARROW })) };
            Some(1)
        }
        _ => None,
    }
}
