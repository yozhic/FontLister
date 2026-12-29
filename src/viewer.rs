//! The Lister child window: tab bar, face menu, pages, keys, theme, settings.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::{
    EM_SETCUEBANNER, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, SetScrollInfo, SetWindowTheme, TOOLTIPS_CLASSW, TTF_ABSOLUTE, TTF_TRACK,
    TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH, TTM_TRACKACTIVATE, TTM_TRACKPOSITION, TTM_UPDATETIPTEXTW, TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::config::{COVERAGE_KEYS, KEY_TAB, SEC_CACHE, SEC_SPECIMEN, SEC_TYPETESTER, Settings, TAB_ABOUT, TAB_COVERAGE, TAB_GLYPHS, TAB_INFO, TAB_SETTINGS, TAB_SPECIMEN, TAB_TYPETESTER, TABS, UiTheme};
use crate::specimen_page::{self, SpecimenView};
use crate::typetester_page::{self, TypetesterView};
use crate::coverage_page::{self, Action, CoverageView, PageFonts};
use crate::font::{self, FontFile, model::InfoDoc};
use crate::gdi::{self, Palette, draw_text, fill, in_rect, make_font, rect, scale, text_width};
use crate::i18n::{tr, trf};
use crate::glyphs_page::{self, GHover, GlyphsView};
use crate::outline_panel::{OutlinePanel, Shown};
use crate::info_page::{self, Ctx, FoldKey, Fonts, HoverAt, Layout};
use std::collections::HashSet;
use crate::ini::{self, Store};
use crate::keyhook;
use crate::popup_menu;
use crate::plugin::*;
use crate::wide::wide;

const CLASS_NAME: &str = "FontListerWindow";
static LIVE_WINDOWS: AtomicUsize = AtomicUsize::new(0);
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

const CMD_COPY_VALUE: usize = 1;
const CMD_COPY_ROW: usize = 2;
const CMD_COPY_SECTION: usize = 3;
const CMD_COPY_ALL: usize = 4;
const CMD_OPEN_LINK: usize = 5;
const CMD_COPY_SUBSECTION: usize = 6;
const CMD_FACE_BASE: usize = 1000;
/// Lines of the menu of a Specimen row; texts of the Typetester.
const CMD_ROW_BASE: usize = 20000;
const CMD_TEXT_BASE: usize = 30000;
/// The EDIT control of the TOC filter (Glyphs tab).
const ID_TOC_FILTER: usize = 100;
/// The EDIT control of the filter on the Coverage tab.
const ID_COV_FILTER: usize = 101;
/// Enter in the TOC filter: go to the first range found.
const WM_TOC_ENTER: u32 = WM_APP + 2;
/// The Custom Text editor: Ctrl+Enter applies, Esc cancels.
const WM_CUSTOM_APPLY: u32 = WM_APP + 3;
const WM_CUSTOM_CANCEL: u32 = WM_APP + 4;
const ID_CUSTOM_EDIT: usize = 102;
/// Settings: a field edited in place, Enter and Esc in it.
const ID_FIELD_EDIT: usize = 103;
const WM_FIELD_APPLY: u32 = WM_APP + 5;
const WM_FIELD_CANCEL: u32 = WM_APP + 6;
const MK_CONTROL_FLAG: usize = 0x0008;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hover {
    None,
    Tab(usize),
    /// The face combo box.
    Face,
    Block(usize),
    /// Fold button of a block.
    Button(usize),
    /// A switch of the Info tool bar: Checks, Tech Spec.
    InfoSwitch(usize),
}

struct Viewer {
    hwnd: HWND,
    vbar: HWND,
    toc_bar: HWND,
    /// The horizontal scroll bar of the Settings tab (a narrow window).
    hbar: HWND,
    /// TOC filter field and the tooltip for long TOC rows.
    toc_edit: HWND,
    cov_edit: HWND,
    /// Custom Text edited in place (Specimen): the EDIT over the sample (null:
    /// not editing), its frame and the Apply button, the mouse over it.
    custom_edit: HWND,
    /// The window that holds the editor: the part of it on the page (the
    /// rest is cut off by this window, not by a window region).
    custom_clip: HWND,
    custom_frame: Option<RECT>,
    custom_apply: Option<RECT>,
    custom_cancel: Option<RECT>,
    /// The button under the mouse: Apply (true) or Cancel (false).
    custom_hot: Option<bool>,
    /// Settings: the EDIT over a colour code (null: not editing) and its
    /// cell (row, theme).
    field_edit: HWND,
    edit_field: Option<crate::settings_page::Field>,
    /// Total Commander shows the dark theme (the last word of Lister).
    tc_dark: bool,
    /// The General values the Settings page shows.
    general: crate::settings_page::General,
    /// The locale of Number Format, kept while System is chosen.
    number_locale: String,
    /// The font families of Windows for the font menus (read once).
    font_families: Option<Vec<String>>,
    /// The custom colours of the colour dialog (while the window is open).
    custom_colors: [u32; 16],
    tip: HWND,
    /// What the tooltip shows: a TOC section, a place of the Coverage tab.
    tip_for: Option<usize>,
    edit_brush: HBRUSH,
    edit_brush_color: u32,
    store: Store,
    settings: Settings,
    dark: bool,
    pal: Palette,
    dpi: i32,
    file: FontFile,
    face: usize,
    doc: InfoDoc,
    tab: usize,
    fonts: Fonts,
    bar_h: i32,
    tab_rects: Vec<RECT>,
    /// The tool bar of the Info tab: its height and the two switches.
    info_bar_h: i32,
    info_switches: [RECT; 2],
    /// "Face 3/52" label and the combo box with the face names.
    face_label_rect: Option<RECT>,
    face_rect: Option<RECT>,
    face_names: Vec<String>,
    /// Unfolded blocks of the Info page.
    open: HashSet<FoldKey>,
    layout: Layout,
    top: i32,
    hover: Hover,
    tracking_leave: bool,
    found: Option<usize>,
    /// Fading highlight after jumping from a `Tables` row to its H3 heading.
    flash: Option<(usize, std::time::Instant)>,
    /// A note under the tab bar ("Nothing to search on this tab"), shown
    /// for a while, then fading.
    notice: Option<(String, std::time::Instant)>,
    wheel_rest: i32,
    /// Glyphs tab state.
    gv: GlyphsView,
    /// Coverage tab state.
    cv: CoverageView,
    sv: SpecimenView,
    tv: TypetesterView,
    stv: crate::settings_page::SettingsView,
    /// The outline panel of the Glyphs tab; its hand cursors (open, closed).
    op: OutlinePanel,
    hands: [HCURSOR; 2],
    /// Interface font face and height (pixels) for the Glyphs fonts.
    ui_face: String,
    ui_h: i32,
    /// H1 of the Coverage tab ([Coverage] H1).
    cov_h1: HFONT,
}

const TIMER_FLASH: usize = 1;
/// Opening and closing of the language panel (Coverage).
const TIMER_ANIM: usize = 2;
/// The note under the tab bar: shown, then fading.
const TIMER_NOTICE: usize = 3;
const NOTICE_HOLD_MS: u128 = 2500;
const NOTICE_FADE_MS: u128 = 500;
const FLASH_HOLD_MS: u128 = 300;
const FLASH_FADE_MS: u128 = 900;

// ---------------------------------------------------------------------------
// Window pointer

#[cfg(target_pointer_width = "64")]
unsafe fn set_ptr(hwnd: HWND, p: *mut Viewer) {
    unsafe { SetWindowLongPtrW(hwnd, 0, p as isize) };
}
#[cfg(target_pointer_width = "64")]
unsafe fn get_ptr(hwnd: HWND) -> *mut Viewer {
    unsafe { GetWindowLongPtrW(hwnd, 0) as *mut Viewer }
}
#[cfg(target_pointer_width = "32")]
unsafe fn set_ptr(hwnd: HWND, p: *mut Viewer) {
    unsafe { SetWindowLongW(hwnd, 0, p as i32) };
}
#[cfg(target_pointer_width = "32")]
unsafe fn get_ptr(hwnd: HWND) -> *mut Viewer {
    unsafe { GetWindowLongW(hwnd, 0) as usize as *mut Viewer }
}

fn viewer_of(hwnd: HWND) -> Option<&'static mut Viewer> {
    if hwnd.is_null() {
        return None;
    }
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if String::from_utf16_lossy(&buf[..n.max(0) as usize]) != CLASS_NAME {
        return None;
    }
    let p = unsafe { get_ptr(hwnd) };
    if p.is_null() { None } else { Some(unsafe { &mut *p }) }
}

fn ensure_class() -> bool {
    let name = wide(CLASS_NAME);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(wnd_proc),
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
    // ERROR_CLASS_ALREADY_EXISTS (1410) is fine: another Lister window is open.
    unsafe { RegisterClassExW(&wc) != 0 || windows_sys::Win32::Foundation::GetLastError() == 1410 }
}

fn release_class() {
    if LIVE_WINDOWS.fetch_sub(1, Ordering::SeqCst) == 1 {
        let name = wide(CLASS_NAME);
        unsafe { UnregisterClassW(name.as_ptr(), ini::module_handle()) };
    }
}

// ---------------------------------------------------------------------------
// Entry points used by plugin.rs

pub fn create(parent: HWND, path: &Path, show_flags: i32) -> Option<HWND> {
    let store = Store::locate();
    let settings = store.load();
    crate::log::set_enabled(settings.debug_log);
    ini::load_language(&settings.language);
    apply_number_format(&settings.number_format);

    // A file we cannot read goes back to Lister (other plugins, own viewer).
    let file = match font::load(path) {
        Ok(f) => f,
        Err(e) => {
            dlog!("load {} failed: {e}", path.display());
            return None;
        }
    };

    if !ensure_class() {
        return None;
    }
    let mut pr = rect(0, 0, 0, 0);
    unsafe { GetClientRect(parent, &mut pr) };
    let name = wide(CLASS_NAME);
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            name.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
            0,
            0,
            pr.right - pr.left,
            pr.bottom - pr.top,
            parent,
            std::ptr::null_mut(),
            ini::module_handle(),
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        if LIVE_WINDOWS.load(Ordering::SeqCst) == 0 {
            let name = wide(CLASS_NAME);
            unsafe { UnregisterClassW(name.as_ptr(), ini::module_handle()) };
        }
        return None;
    }
    LIVE_WINDOWS.fetch_add(1, Ordering::SeqCst);
    keyhook::add();

    let sb = wide("SCROLLBAR");
    let vbar = unsafe {
        CreateWindowExW(
            0,
            sb.as_ptr(),
            std::ptr::null(),
            WS_CHILD | SBS_VERT as u32,
            0,
            0,
            0,
            0,
            hwnd,
            std::ptr::null_mut(),
            ini::module_handle(),
            std::ptr::null(),
        )
    };

    let hbar = unsafe { CreateWindowExW(0, sb.as_ptr(), std::ptr::null(), WS_CHILD | SBS_HORZ as u32, 0, 0, 0, 0, hwnd, std::ptr::null_mut(), ini::module_handle(), std::ptr::null()) };
    let toc_bar = unsafe {
        CreateWindowExW(
            0,
            sb.as_ptr(),
            std::ptr::null(),
            WS_CHILD | SBS_VERT as u32,
            0,
            0,
            0,
            0,
            hwnd,
            std::ptr::null_mut(),
            ini::module_handle(),
            std::ptr::null(),
        )
    };
    let edit_class = wide("EDIT");
    let make_edit = |id: usize| unsafe {
        CreateWindowExW(
            0,
            edit_class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | ES_AUTOHSCROLL as u32,
            0,
            0,
            0,
            0,
            hwnd,
            id as _,
            ini::module_handle(),
            std::ptr::null(),
        )
    };
    let (toc_edit, cov_edit) = (make_edit(ID_TOC_FILTER), make_edit(ID_COV_FILTER));
    for e in [toc_edit, cov_edit] {
        if !e.is_null() {
            unsafe { SetWindowSubclass(e, Some(toc_edit_proc), 1, 0) };
        }
    }
    let tip = unsafe {
        let icc = INITCOMMONCONTROLSEX { dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES };
        InitCommonControlsEx(&icc);
        CreateWindowExW(
            WS_EX_TOPMOST,
            TOOLTIPS_CLASSW,
            std::ptr::null(),
            WS_POPUP | TTS_NOPREFIX | TTS_ALWAYSTIP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            hwnd,
            std::ptr::null_mut(),
            ini::module_handle(),
            std::ptr::null(),
        )
    };
    if !tip.is_null() {
        let mut empty = [0u16; 1];
        let ti = tool_info(hwnd, empty.as_mut_ptr());
        unsafe {
            SendMessageW(tip, TTM_ADDTOOLW, 0, &ti as *const TTTOOLINFOW as LPARAM);
            SendMessageW(tip, TTM_SETMAXTIPWIDTH, 0, scale(600, gdi::screen_dpi()) as LPARAM);
        }
    }
    let dark = resolve_dark(&settings, show_flags);
    let tab = settings.tab;
    // A variable font opens at its default instance.
    let face = file.default_face();
    let doc = file.info(face);
    let v = Box::new(Viewer {
        hwnd,
        vbar,
        toc_bar,
        hbar,
        toc_edit,
        cov_edit,
        custom_edit: std::ptr::null_mut(),
        custom_clip: std::ptr::null_mut(),
        custom_frame: None,
        custom_apply: None,
        custom_cancel: None,
        custom_hot: None,
        field_edit: std::ptr::null_mut(),
        edit_field: None,
        tc_dark: show_flags & LCP_DARKMODE != 0,
        general: Default::default(),
        number_locale: if settings.number_format == "system" { String::new() } else { settings.number_format.clone() },
        font_families: None,
        custom_colors: [0x00FF_FFFF; 16],
        tip,
        tip_for: None,
        edit_brush: std::ptr::null_mut(),
        edit_brush_color: 0,
        store,
        dark,
        pal: palette(&settings, dark),
        dpi: gdi::screen_dpi(),
        file,
        face,
        doc,
        tab,
        fonts: Fonts {
            ui: std::ptr::null_mut(),
            bold: std::ptr::null_mut(),
            link: std::ptr::null_mut(),
            code: std::ptr::null_mut(),
            h: [std::ptr::null_mut(); 3],
            h_small: [std::ptr::null_mut(); 3],
        },
        settings,
        bar_h: 0,
        tab_rects: Vec::new(),
        info_bar_h: 0,
        info_switches: [rect(0, 0, 0, 0); 2],
        face_label_rect: None,
        face_rect: None,
        face_names: Vec::new(),
        open: HashSet::new(),
        layout: Layout::default(),
        top: 0,
        hover: Hover::None,
        tracking_leave: false,
        found: None,
        flash: None,
        notice: None,
        wheel_rest: 0,
        gv: GlyphsView::new(0),
        cv: CoverageView::default(),
        sv: SpecimenView::default(),
        tv: TypetesterView::default(),
        stv: crate::settings_page::SettingsView::default(),
        op: OutlinePanel::default(),
        hands: [std::ptr::null_mut(); 2],
        ui_face: String::new(),
        ui_h: 0,
        cov_h1: std::ptr::null_mut(),
    });
    let p = Box::into_raw(v);
    unsafe { set_ptr(hwnd, p) };
    let v = unsafe { &mut *p };
    v.cv.animate = gdi::animations_on();
    v.op.animate = v.cv.animate;
    v.gv.animate = v.cv.animate;
    v.sv.animate = v.cv.animate;
    v.tv.animate = v.cv.animate;
    v.op.zoom_default = v.settings.outline_zoom_default;
    v.op.set_zoom(v.settings.outline_zoom);
    v.face_names = v.file.face_names();
    v.make_fonts();
    v.apply_scrollbar_theme();
    v.relayout();
    if v.tab == TAB_GLYPHS {
        v.ensure_glyphs();
    }
    if v.tab == TAB_COVERAGE {
        v.ensure_coverage();
    }
    if v.tab == TAB_SPECIMEN {
        v.ensure_specimen();
    }
    if v.tab == TAB_TYPETESTER {
        v.ensure_typetester();
    }
    Some(hwnd)
}

pub fn load_next(hwnd: HWND, path: &Path, show_flags: i32) -> bool {
    let Some(v) = viewer_of(hwnd) else { return false };
    // Free the previous font (and its glyph images) first: two large fonts at
    // once may not fit a 32-bit Total Commander. If the new file fails, Lister
    // closes this window anyway.
    v.gv.glyphs = None;
    v.gv.sections.clear();
    v.file = FontFile::empty(path);
    let file = match font::load(path) {
        Ok(f) => f,
        Err(e) => {
            dlog!("load_next {} failed: {e}", path.display());
            return false;
        }
    };
    v.file = file;
    v.face = v.file.default_face();
    v.doc = v.file.info(v.face);
    v.face_names = v.file.face_names();
    v.open.clear();
    v.top = 0;
    v.reset_glyphs();
    v.found = None;
    v.stop_flash();
    v.tc_dark = show_flags & LCP_DARKMODE != 0;
    if v.settings.ui_theme == UiTheme::Tc {
        v.set_dark(resolve_dark(&v.settings, show_flags));
    }
    v.relayout();
    true
}

pub fn close(hwnd: HWND) {
    let ours = viewer_of(hwnd).is_some();
    unsafe { DestroyWindow(hwnd) };
    if ours {
        keyhook::remove();
        release_class();
    }
}

/// Keyboard hook: plugin shortcuts that Lister / TC would take first.
pub fn hook_key(vk: u16) -> bool {
    // Our pop-up menu is open: the keys are its own.
    if popup_menu::ACTIVE.load(std::sync::atomic::Ordering::SeqCst) {
        return false;
    }
    // The focus is in our window or in a filter field inside it.
    let focus = unsafe { GetFocus() };
    let Some(v) = viewer_of(focus).or_else(|| viewer_of(unsafe { GetParent(focus) })) else { return false };
    let ctrl = unsafe { GetKeyState(VK_CONTROL as i32) } < 0;
    let alt = unsafe { GetKeyState(VK_MENU as i32) } < 0;
    let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    dlog!("key vk={vk:#04x} ctrl={ctrl} alt={alt} shift={shift}");
    // Lister closes on Esc: first the filter field and the language panel take it.
    if vk == VK_ESCAPE && !ctrl && !alt && !shift {
        return v.on_escape(focus);
    }
    // The Custom Text editor takes every other key (Tab, Ctrl+Enter, Ctrl+C …).
    if !v.custom_edit.is_null() && focus == v.custom_edit {
        return false;
    }
    // A field editor of Settings: Enter, Ctrl+A …
    if !v.field_edit.is_null() && focus == v.field_edit {
        return false;
    }
    // Glyphs: Enter opens the outline panel; Space held fills the glyph.
    if v.tab == TAB_GLYPHS && focus == v.hwnd && !ctrl && !alt {
        if vk == VK_RETURN && !shift && !v.op.is_open() && v.gv.sel.is_some() {
            v.open_outline();
            return true;
        }
        if vk == VK_SPACE && v.op.is_open() {
            if !v.op.space {
                v.op.space = true;
                v.set_outline_cursor();
                v.invalidate();
            }
            return true;
        }
    }
    if !ctrl || alt {
        return false;
    }
    match vk {
        VK_TAB => {
            let n = TABS.len();
            v.set_tab(if shift { (v.tab + n - 1) % n } else { (v.tab + 1) % n });
            true
        }
        // Specimen: Ctrl+plus, Ctrl+minus, Ctrl+0: the size of the text under the mouse.
        0xBB | 0xBD | 0x6B | 0x6D | 0x30 | 0x60 if v.tab == TAB_SPECIMEN => {
            let by = match vk {
                0xBB | 0x6B => Some(2),
                0xBD | 0x6D => Some(-2),
                _ => None,
            };
            let mut pt = POINT { x: 0, y: 0 };
            unsafe {
                GetCursorPos(&mut pt);
                ScreenToClient(v.hwnd, &mut pt);
            }
            v.specimen_zoom(by, pt.y);
            true
        }
        // The outline panel: zoom.
        0xBB | 0xBD | 0x6B | 0x6D | 0x30 | 0x60 if v.tab == TAB_GLYPHS && v.op.is_open() => {
            v.op.zoom(
                match vk {
                    0xBB | 0x6B => Some(1),
                    0xBD | 0x6D => Some(-1),
                    _ => None,
                },
                None,
            );
            v.settings.outline_zoom = v.op.zoom_value();
            v.invalidate();
            true
        }
        // Typetester: the same keys, the size of the text.
        0xBB | 0xBD | 0x6B | 0x6D | 0x30 | 0x60 if v.tab == TAB_TYPETESTER => {
            let by = match vk {
                0xBB | 0x6B => Some(2),
                0xBD | 0x6D => Some(-2),
                _ => None,
            };
            v.typetester_zoom(by);
            true
        }
        VK_NEXT | VK_PRIOR if v.file.face_count() > 1 => {
            // Stops at the first and the last face.
            let n = v.file.face_count();
            v.set_face(if vk == VK_NEXT { (v.face + 1).min(n - 1) } else { v.face.saturating_sub(1) });
            true
        }
        _ => false,
    }
}

/// Keyboard hook, a key released: Space ends the solid fill of the outline panel.
pub fn hook_key_up(vk: u16) -> bool {
    if popup_menu::ACTIVE.load(std::sync::atomic::Ordering::SeqCst) {
        return false;
    }
    if vk != VK_SPACE {
        return false;
    }
    let focus = unsafe { GetFocus() };
    let Some(v) = viewer_of(focus) else { return false };
    if v.op.space {
        // Space let go: the fill back, the Hand button off, moving over.
        if v.op.space_up() {
            unsafe { ReleaseCapture() };
        }
        v.set_outline_cursor();
        v.invalidate();
        return true;
    }
    false
}

/// Lister's search keys (see plugin::ListSearchDialog): true when the tab
/// takes them.
pub fn search_dialog(hwnd: HWND, _find_next: bool) -> bool {
    let Some(v) = viewer_of(hwnd) else { return false };
    match v.tab {
        TAB_SPECIMEN | TAB_TYPETESTER => {
            v.show_notice(tr("NothingToSearch"));
            true
        }
        TAB_COVERAGE => {
            // The filter field shows under the list; the panel over it closes.
            if v.cv.close_panel() {
                v.start_anim();
                v.layout_coverage();
            }
            v.place_cov_edit();
            if v.cv.filter_rect().is_some() && !v.cov_edit.is_null() {
                unsafe {
                    SetFocus(v.cov_edit);
                    SendMessageW(v.cov_edit, windows_sys::Win32::UI::Controls::EM_SETSEL, 0, -1);
                }
            } else {
                v.show_notice(tr("NothingToSearch"));
            }
            true
        }
        _ => false,
    }
}

pub fn search(hwnd: HWND, needle: &str, params: i32) -> bool {
    let Some(v) = viewer_of(hwnd) else { return false };
    if needle.is_empty() {
        return false;
    }
    let case = params & LCS_MATCHCASE != 0;
    let whole = params & LCS_WHOLEWORDS != 0;
    let first = params & LCS_FINDFIRST != 0;
    let back = params & LCS_BACKWARDS != 0;

    if v.tab == TAB_GLYPHS {
        v.ensure_glyphs();
        if let Some(sel) = v.gv.search_lister(needle, case, whole, first, back) {
            v.gv.sel = Some(sel);
            v.show_selected();
            return true;
        }
        return false;
    }
    if v.tab != TAB_INFO {
        return false;
    }
    let fold = |s: &str| if case { s.to_string() } else { s.to_lowercase() };
    let needle = fold(needle);
    let n = v.layout.blocks.len();
    let start = match (first, v.found) {
        (false, Some(f)) => Some(f),
        _ => None,
    };
    let order: Vec<usize> = if back {
        let from = start.unwrap_or(n);
        (0..from).rev().collect()
    } else {
        let from = start.map(|f| f + 1).unwrap_or(0);
        (from..n).collect()
    };
    let matches_info = |text: &str| -> bool {
        let hay = fold(text);
        if !whole {
            return hay.contains(&needle);
        }
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut from = 0;
        while let Some(pos) = hay[from..].find(&needle) {
            let start = from + pos;
            let end = start + needle.len();
            let left_ok = hay[..start].chars().next_back().is_none_or(|c| !is_word(c));
            let right_ok = hay[end..].chars().next().is_none_or(|c| !is_word(c));
            if left_ok && right_ok {
                return true;
            }
            let step = hay[start..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            from = start + step;
        }
        false
    };
    for i in order {
        if matches_info(&info_page::block_text(&v.doc, &v.layout.blocks[i])) {
            v.found = Some(i);
            let b = &v.layout.blocks[i];
            let view_h = v.page().bottom - v.info_top();
            // The title is in the fixed header: always in sight.
            if b.y >= 0 && (b.y < v.top || b.y + b.h > v.top + view_h) {
                v.scroll_to(b.y - view_h / 3);
            }
            v.invalidate();
            return true;
        }
    }
    false
}

/// Colours of the theme with the Coverage bar colours of the settings.
fn palette(s: &Settings, dark: bool) -> Palette {
    let c = s.bar_colors;
    let t = dark as usize;
    let (own, shared) = if dark { (c[1], c[3]) } else { (c[0], c[2]) };
    gdi::palette_of(&s.theme[t], own, shared)
}

pub fn command(hwnd: HWND, cmd: i32, param: i32) -> bool {
    let Some(v) = viewer_of(hwnd) else { return false };
    match cmd {
        LC_COPY => {
            let text = match v.tab {
                TAB_COVERAGE => v.cv.to_text(&v.doc.title),
                TAB_SPECIMEN => v.sv.to_text(&v.settings.specimen),
                TAB_TYPETESTER => v.tv.to_text(&v.settings.typetester),
                _ => v.info_text(),
            };
            gdi::set_clipboard(v.hwnd, &text);
            true
        }
        LC_NEWPARAMS => {
            v.tc_dark = param & LCP_DARKMODE != 0;
            if v.settings.ui_theme == UiTheme::Tc {
                v.set_dark(param & LCP_DARKMODE != 0);
            }
            true
        }
        _ => false,
    }
}

/// [General] NumberFormat: the thousands separator and the decimal sign
/// of a locale from Windows ("system": the user's region settings). A
/// locale Windows does not know: 1,234.5.
fn apply_number_format(name: &str) {
    use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SDECIMAL, LOCALE_STHOUSAND};
    let locale = (!name.eq_ignore_ascii_case("system")).then(|| wide(&name.replace('_', "-")));
    let ptr = locale.as_ref().map_or(std::ptr::null(), |l| l.as_ptr());
    let get = |what: u32| {
        let mut buf = [0u16; 8];
        let n = unsafe { GetLocaleInfoEx(ptr, what, buf.as_mut_ptr(), buf.len() as i32) };
        (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
    };
    let (t, d) = match (get(LOCALE_STHOUSAND), get(LOCALE_SDECIMAL)) {
        (Some(t), Some(d)) => (t, d),
        _ => (",".to_string(), ".".to_string()),
    };
    // A plain space would break a number at the end of a line.
    let t = if t == " " { "\u{a0}".to_string() } else { t };
    crate::coverage::set_number_format(&t, &d);
}

fn resolve_dark(settings: &Settings, show_flags: i32) -> bool {
    match settings.ui_theme {
        UiTheme::Light => false,
        UiTheme::Dark => true,
        UiTheme::Tc => show_flags & LCP_DARKMODE != 0,
    }
}

// ---------------------------------------------------------------------------

impl Viewer {
    fn make_fonts(&mut self) {
        self.delete_fonts();
        let (sys_face, sys_h) = gdi::message_font();
        let face = if self.settings.ui_font.is_empty() { sys_face } else { self.settings.ui_font.clone() };
        let h = if self.settings.ui_font_size > 0 { gdi::pt_to_px(self.settings.ui_font_size, self.dpi) } else { sys_h };
        let heading = |i: usize, small: bool| {
            let st = &self.settings.headings[i];
            // Synthesized small capitals: 80 % of the size.
            let pt = if small { st.size * 0.80 } else { st.size };
            let px = -((pt * self.dpi as f32 / 72.0).round() as i32).max(1);
            make_font(&st.face, px, st.weight, false)
        };
        let ch = &self.settings.coverage_h1;
        self.cov_h1 = make_font(&ch.face, -((ch.size * self.dpi as f32 / 72.0).round() as i32).max(1), ch.weight, false);
        self.fonts = Fonts {
            ui: make_font(&face, h, FW_NORMAL as i32, false),
            bold: make_font(&face, h, FW_SEMIBOLD as i32, false),
            link: make_font(&face, h, FW_NORMAL as i32, true),
            code: make_font("Consolas", h, FW_NORMAL as i32, false),
            h: [heading(0, false), heading(1, false), heading(2, false)],
            h_small: [heading(0, true), heading(1, true), heading(2, true)],
        };
        self.bar_h = h.abs() * 4 / 3 + scale(20, self.dpi);
        self.ui_face = face.clone();
        self.ui_h = h;
        self.gv.make_fonts(&self.settings, &face, h, self.dpi);
        self.cv.make_fonts(&face, h, self.dpi);
        self.sv.make_fonts(&self.settings.specimen, &face, h, self.dpi);
        self.tv.make_fonts(&face, h);
        self.op.make_fonts(&face, h, self.dpi);
        // Editors open while the fonts change take the new ones.
        for e in [self.custom_edit, self.field_edit] {
            if !e.is_null() {
                let f = if e == self.field_edit && matches!(self.edit_field, Some(crate::settings_page::Field::Code(..))) { self.fonts.code } else { self.fonts.ui };
                unsafe { SendMessageW(e, WM_SETFONT, f as WPARAM, 1) };
            }
        }
        for (edit, key) in [(self.toc_edit, "TocFilter"), (self.cov_edit, "CoverageFilter")] {
            if !edit.is_null() {
                let cue = wide(&tr(key));
                unsafe {
                    SendMessageW(edit, WM_SETFONT, self.fonts.ui as WPARAM, 1);
                    SendMessageW(edit, EM_SETCUEBANNER, 0, cue.as_ptr() as LPARAM);
                }
            }
        }
    }

    fn delete_fonts(&mut self) {
        let f = &self.fonts;
        let all = [f.ui, f.bold, f.link, f.code, f.h[0], f.h[1], f.h[2], f.h_small[0], f.h_small[1], f.h_small[2], self.cov_h1];
        for f in all {
            if !f.is_null() {
                unsafe { DeleteObject(f) };
            }
        }
    }

    /// What the Info page needs to lay out and draw.
    fn ctx(&self) -> Ctx<'_> {
        let hs = &self.settings.headings;
        let color = |i: usize| gdi::rgb(if self.dark { hs[i].dark } else { hs[i].light });
        Ctx {
            show: [self.settings.info_checks, self.settings.info_tech],
            fonts: &self.fonts,
            dpi: self.dpi,
            fold_lines: self.settings.fold_lines,
            open: &self.open,
            margins: [hs[0].margin, hs[1].margin, hs[2].margin],
            variants: [hs[0].variant, hs[1].variant, hs[2].variant],
            colors: [color(0), color(1), color(2)],
            tables_layout: self.settings.tables_layout,
        }
    }

    fn client(&self) -> RECT {
        let mut c = rect(0, 0, 0, 0);
        unsafe { GetClientRect(self.hwnd, &mut c) };
        c
    }

    fn sb_width(&self) -> i32 {
        unsafe { GetSystemMetrics(SM_CXVSCROLL) }
    }

    /// The scrolling area of the tab, its content height and scroll offset.
    fn scroll_view(&self) -> Option<(RECT, i32, i32)> {
        let c = self.client();
        match self.tab {
            TAB_INFO => Some((rect(0, self.info_top(), c.right, (c.bottom - self.info_bar_h).max(self.info_top())), self.layout.height, self.top)),
            TAB_GLYPHS => Some((self.geo().area, self.gv.height, self.gv.top)),
            TAB_COVERAGE => self.cv.list_rect().map(|r| (r, self.cv.height(), self.cv.top())),
            TAB_SPECIMEN => self.sv.page_rect().map(|r| (r, self.sv.height(), self.sv.top)),
            TAB_TYPETESTER => self.tv.page_rect().map(|r| (r, self.tv.height(), self.tv.top)),
            TAB_SETTINGS => self.stv.page_rect().map(|r| (r, self.stv.height(), self.stv.top)),
            _ => None,
        }
    }

    fn needs_bar(&self) -> bool {
        self.scroll_view().is_some_and(|(r, h, _)| h > r.bottom - r.top)
    }

    fn geo(&self) -> glyphs_page::Geo {
        glyphs_page::geo(&self.client(), self.bar_h, self.dpi, self.sb_width(), self.gv.header_h, self.settings.glyph_panel)
    }

    /// The page area under the tab bar (without the scroll bar).
    fn page(&self) -> RECT {
        let c = self.client();
        // Glyphs: the scroll bar belongs to the table area, not the page.
        let right = if self.needs_bar() && self.tab == TAB_INFO { c.right - self.sb_width() } else { c.right };
        let bottom = if self.tab == TAB_INFO { c.bottom - self.info_bar_h } else { c.bottom };
        rect(0, self.bar_h, right.max(0), bottom.max(self.bar_h))
    }

    fn invalidate(&self) {
        unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
    }

    /// Tab rectangles, face button, Info layout, scroll bar.
    fn relayout(&mut self) {
        self.stop_flash();
        let c = self.client();
        let dc = unsafe { GetDC(self.hwnd) };
        let old = unsafe { SelectObject(dc, self.fonts.ui) };
        let pad = scale(14, self.dpi);
        let mut x = scale(8, self.dpi);
        self.tab_rects = TABS
            .iter()
            .map(|(_, key)| {
                let w = text_width(dc, &tr(key)) + 2 * pad;
                let r = rect(x, 0, x + w, self.bar_h);
                x += w;
                r
            })
            .collect();
        // Faces: "Face 3/52" and a combo box with the face names on the right.
        if self.file.face_count() > 1 {
            let edge = c.right - scale(16, self.dpi);
            let names_w = self.face_names.iter().map(|n| text_width(dc, n)).max().unwrap_or(0);
            let combo_w = (names_w + scale(40, self.dpi)).clamp(scale(120, self.dpi), scale(280, self.dpi));
            let combo_l = (edge - combo_w).max(x + scale(8, self.dpi));
            let vpad = scale(7, self.dpi);
            self.face_rect = Some(rect(combo_l, vpad, edge.max(combo_l + scale(40, self.dpi)), self.bar_h - vpad));
            let lw = text_width(dc, &self.face_label()) + scale(10, self.dpi);
            self.face_label_rect = Some(rect(combo_l - lw, 0, combo_l, self.bar_h));
        } else {
            self.face_rect = None;
            self.face_label_rect = None;
        }
        // The tool bar of the Info tab: two switches on the left.
        let line = scale(30, self.dpi);
        self.info_bar_h = 2 * scale(11, self.dpi) + line;
        let mut sx = scale(20, self.dpi);
        let top = c.bottom - self.info_bar_h + scale(11, self.dpi);
        for (i, key) in ["InfoChecksSwitch", "InfoTechSwitch"].iter().enumerate() {
            let w = crate::widgets::switch_width(dc, self.fonts.ui, self.dpi, &tr(key));
            self.info_switches[i] = rect(sx, top, sx + w, top + line);
            sx += w + scale(36, self.dpi);
        }
        // Layout for the width without a scroll bar; if the page is taller
        // than the window, again for the width with the bar.
        let mut width = c.right;
        let lay = info_page::build(dc, &self.doc, &self.ctx(), width);
        self.layout = lay;
        // Under the fixed header (known now).
        let page_h = c.bottom - self.info_top() - self.info_bar_h;
        if self.layout.height > page_h {
            width = c.right - self.sb_width();
            let lay = info_page::build(dc, &self.doc, &self.ctx(), width);
            self.layout = lay;
        }
        unsafe {
            SelectObject(dc, old);
            ReleaseDC(self.hwnd, dc);
        }
        if self.tab == TAB_GLYPHS {
            self.layout_glyphs();
        }
        if self.tab == TAB_COVERAGE {
            self.layout_coverage();
        }
        if self.tab == TAB_SPECIMEN {
            self.layout_specimen();
        }
        if self.tab == TAB_TYPETESTER {
            self.layout_typetester();
        }
        if self.tab == TAB_SETTINGS {
            self.layout_settings();
        }
        self.update_scrollbar();
        self.invalidate();
    }

    /// The Info document as text, without the sections the tool bar hides.
    fn info_text(&self) -> String {
        let ctx = self.ctx();
        self.doc.text_of(|k| ctx.shown(k))
    }

    fn face_label(&self) -> String {
        trf("FaceOf", &[&(self.face + 1).to_string(), &self.file.face_count().to_string()])
    }

    /// Open or fold a block; the block stays where it is on the screen.
    fn toggle(&mut self, key: FoldKey) {
        if !self.open.remove(&key) {
            self.open.insert(key);
        }
        self.relayout();
    }

    fn set_top(&mut self, top: i32) {
        match self.tab {
            TAB_GLYPHS => self.gv.top = top,
            TAB_COVERAGE => self.cv.set_top(top),
            TAB_SPECIMEN => self.sv.top = top,
            TAB_TYPETESTER => self.tv.top = top,
            TAB_SETTINGS => self.stv.top = top,
            _ => self.top = top,
        }
    }

    fn toc_sb_width(&self) -> i32 {
        if self.tab != TAB_GLYPHS || !self.settings.glyph_ranges {
            return 0;
        }
        let g = self.geo();
        let view_h = (g.toc_list.bottom - g.toc_list.top - 2).max(0);
        if self.gv.toc_height > view_h && view_h > 0 { self.sb_width() } else { 0 }
    }

    fn update_toc_scrollbar(&mut self) {
        self.place_toc_edit();
        if self.tab != TAB_GLYPHS || !self.settings.glyph_ranges {
            unsafe { ShowWindow(self.toc_bar, SW_HIDE) };
            return;
        }
        let toc = self.geo().toc_list;
        let view_h = (toc.bottom - toc.top - 2).max(0);
        let content = self.gv.toc_height;
        self.gv.toc_top = self.gv.toc_top.clamp(0, (content - view_h).max(0));
        let show = content > view_h && view_h > 0 && toc.right - toc.left > self.sb_width() + 4 && !self.outline_covers() && !self.gv.animating();
        unsafe {
            if show {
                let w = self.sb_width();
                MoveWindow(self.toc_bar, toc.right - 1 - w, toc.top + 1, w, view_h, 1);
                let si = SCROLLINFO {
                    cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
                    nMin: 0,
                    nMax: content - 1,
                    nPage: view_h as u32,
                    nPos: self.gv.toc_top,
                    nTrackPos: 0,
                };
                SetScrollInfo(self.toc_bar, SB_CTL, &si, 1);
            }
            ShowWindow(self.toc_bar, if show { SW_SHOWNA } else { SW_HIDE });
        }
    }

    /// The filter field of the Coverage tab.
    fn place_cov_edit(&mut self) {
        if self.cov_edit.is_null() {
            return;
        }
        let place = self.cv.filter_rect().filter(|_| self.tab == TAB_COVERAGE);
        unsafe {
            match place {
                Some(f) => {
                    let r = crate::widgets::filter_row_edit_rect(&f, self.cv.funnel_x(), self.dpi, self.ui_h.abs());
                    MoveWindow(self.cov_edit, r.left, r.top, r.right - r.left, r.bottom - r.top, 1);
                    ShowWindow(self.cov_edit, SW_SHOWNA);
                }
                None => {
                    if GetFocus() == self.cov_edit {
                        SetFocus(self.hwnd);
                    }
                    ShowWindow(self.cov_edit, SW_HIDE);
                }
            }
        }
    }

    /// The TOC filter field: shown on the Glyphs tab with Unicode Ranges on.
    fn place_toc_edit(&mut self) {
        if self.toc_edit.is_null() {
            return;
        }
        let g = self.geo();
        let show = self.tab == TAB_GLYPHS && self.settings.glyph_ranges && g.toc_filter.bottom - g.toc_filter.top >= scale(20, self.dpi) && !self.outline_covers() && !self.gv.animating();
        unsafe {
            if show {
                let r = glyphs_page::toc_edit_rect(&g, self.dpi, self.ui_h.abs());
                MoveWindow(self.toc_edit, r.left, r.top, r.right - r.left, r.bottom - r.top, 1);
                ShowWindow(self.toc_edit, SW_SHOWNA);
            } else {
                if GetFocus() == self.toc_edit {
                    SetFocus(self.hwnd);
                }
                ShowWindow(self.toc_edit, SW_HIDE);
            }
        }
    }

    /// The text of the Coverage filter changed.
    fn on_cov_filter(&mut self) {
        self.cv.set_filter(window_text(self.cov_edit), &self.settings.coverage);
        self.hide_tip();
        self.layout_coverage();
    }

    /// The text of the TOC filter changed.
    fn on_toc_filter(&mut self) {
        let text = window_text(self.toc_edit);
        if text != self.gv.toc_filter {
            self.gv.toc_filter = text;
            self.gv.apply_toc_filter(&self.settings);
            self.hide_tip();
            self.update_toc_scrollbar();
            self.invalidate();
        }
    }

    /// Show the tooltip with the full name of TOC row `si`, or hide it.
    fn update_tip(&mut self, si: Option<usize>) {
        if self.tip.is_null() || si == self.tip_for {
            return;
        }
        let text = si.and_then(|si| {
            let dc = unsafe { GetDC(self.hwnd) };
            let t = self.gv.toc_truncated(dc, self.dpi, &self.geo(), self.toc_sb_width(), si);
            unsafe { ReleaseDC(self.hwnd, dc) };
            t
        });
        self.show_tip(si.zip(text));
    }

    /// Show a tooltip at the mouse (a number to tell tooltips apart, text), or hide it.
    fn show_tip(&mut self, tip: Option<(usize, String)>) {
        let Some((id, text)) = tip.filter(|_| !self.tip.is_null()) else {
            self.hide_tip();
            return;
        };
        if self.tip_for == Some(id) {
            return;
        }
        self.tip_for = Some(id);
        let mut w = wide(&text);
        let ti = tool_info(self.hwnd, w.as_mut_ptr());
        let mut pt = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut pt);
            let lp = ((pt.x + scale(12, self.dpi)) as u16 as u32 | (((pt.y + scale(20, self.dpi)) as u16 as u32) << 16)) as LPARAM;
            SendMessageW(self.tip, TTM_UPDATETIPTEXTW, 0, &ti as *const TTTOOLINFOW as LPARAM);
            SendMessageW(self.tip, TTM_TRACKPOSITION, 0, lp);
            SendMessageW(self.tip, TTM_TRACKACTIVATE, 1, &ti as *const TTTOOLINFOW as LPARAM);
        }
    }

    fn hide_tip(&mut self) {
        if self.tip_for.take().is_some() && !self.tip.is_null() {
            let mut empty = [0u16; 1];
            let ti = tool_info(self.hwnd, empty.as_mut_ptr());
            unsafe { SendMessageW(self.tip, TTM_TRACKACTIVATE, 0, &ti as *const TTTOOLINFOW as LPARAM) };
        }
    }

    /// Enter in the filter: go to the first range found.
    fn toc_enter(&mut self) {
        if self.tab == TAB_COVERAGE {
            if self.cv.open_single() {
                unsafe { SetFocus(self.hwnd) };
                self.layout_coverage();
            }
            return;
        }
        if let Some(&si) = self.gv.toc_items.first() {
            self.go_to_section(si);
        }
    }

    fn go_to_section(&mut self, si: usize) {
        if let Some(sec) = self.gv.sections.get(si) {
            let target = (sec.y_title - scale(6, self.dpi)).max(0);
            self.scroll_to(target);
        }
    }

    /// Brush for the background of the TOC filter field.
    fn edit_brush(&mut self) -> HBRUSH {
        let c = self.pal.back;
        if self.edit_brush.is_null() || self.edit_brush_color != c {
            if !self.edit_brush.is_null() {
                unsafe { DeleteObject(self.edit_brush) };
            }
            self.edit_brush = unsafe { CreateSolidBrush(c) };
            self.edit_brush_color = c;
        }
        self.edit_brush
    }

    fn scroll_toc_to(&mut self, top: i32) {
        let toc = self.geo().toc_list;
        let view_h = (toc.bottom - toc.top - 2).max(0);
        let top = top.clamp(0, (self.gv.toc_height - view_h).max(0));
        if top != self.gv.toc_top {
            self.gv.toc_top = top;
            self.update_toc_scrollbar();
            self.invalidate();
        }
    }

    fn update_scrollbar(&mut self) {
        self.update_toc_scrollbar();
        self.place_cov_edit();
        self.update_hbar();
        let Some((r, content, top)) = self.scroll_view() else {
            self.place_custom_edit();
            self.place_field_edit();
            unsafe { ShowWindow(self.vbar, SW_HIDE) };
            return;
        };
        let view_h = (r.bottom - r.top).max(0);
        let top = top.clamp(0, (content - view_h).max(0));
        self.set_top(top);
        // After the page position is final: the editors follow their text.
        self.place_custom_edit();
        self.place_field_edit();
        // Child windows draw over the page: hidden under the outline panel.
        let show = content > view_h && !self.outline_covers();
        unsafe {
            if show {
                let w = self.sb_width();
                MoveWindow(self.vbar, r.right - w, r.top, w, view_h, 1);
                let si = SCROLLINFO {
                    cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
                    nMin: 0,
                    nMax: content - 1,
                    nPage: view_h as u32,
                    nPos: top,
                    nTrackPos: 0,
                };
                SetScrollInfo(self.vbar, SB_CTL, &si, 1);
            }
            ShowWindow(self.vbar, if show { SW_SHOWNA } else { SW_HIDE });
        }
    }

    /// The horizontal scroll bar of Settings (a window narrower than the
    /// settings).
    fn update_hbar(&mut self) {
        let bar = (self.tab == TAB_SETTINGS).then(|| self.stv.hbar()).flatten();
        unsafe {
            match bar {
                Some((r, content, view, left)) => {
                    MoveWindow(self.hbar, r.left, r.top, r.right - r.left, r.bottom - r.top, 1);
                    let si = SCROLLINFO {
                        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                        fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
                        nMin: 0,
                        nMax: content - 1,
                        nPage: view.max(0) as u32,
                        nPos: left,
                        nTrackPos: 0,
                    };
                    SetScrollInfo(self.hbar, SB_CTL, &si, 1);
                    ShowWindow(self.hbar, SW_SHOWNA);
                }
                None => {
                    ShowWindow(self.hbar, SW_HIDE);
                }
            }
        }
    }

    fn scroll_left_to(&mut self, left: i32) {
        if self.stv.set_left(left) {
            self.update_hbar();
            self.place_field_edit();
            self.invalidate();
            if !self.field_edit.is_null() {
                unsafe { RedrawWindow(self.hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_UPDATENOW | RDW_ALLCHILDREN) };
            }
        }
    }

    fn on_hscroll(&mut self, code: i32) {
        let Some((_, _, view, cur)) = self.stv.hbar() else { return };
        let step = self.line_step();
        let left = match code as u32 {
            x if x == SB_LINELEFT as u32 => cur - step,
            x if x == SB_LINERIGHT as u32 => cur + step,
            x if x == SB_PAGELEFT as u32 => cur - view,
            x if x == SB_PAGERIGHT as u32 => cur + view,
            x if x == SB_LEFT as u32 => 0,
            x if x == SB_RIGHT as u32 => i32::MAX / 2,
            x if x == SB_THUMBTRACK as u32 || x == SB_THUMBPOSITION as u32 => {
                let mut si = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_TRACKPOS, nMin: 0, nMax: 0, nPage: 0, nPos: 0, nTrackPos: 0 };
                unsafe { GetScrollInfo(self.hbar, SB_CTL, &mut si) };
                si.nTrackPos
            }
            _ => return,
        };
        self.scroll_left_to(left);
    }

    fn scroll_to(&mut self, top: i32) {
        let Some((r, content, cur)) = self.scroll_view() else { return };
        let top = top.clamp(0, (content - (r.bottom - r.top)).max(0));
        if top != cur {
            self.set_top(top);
            self.update_scrollbar();
            self.invalidate();
            // An editor on the page has moved already: the page is drawn at
            // once too (not after the next wheel messages), so the two do
            // not part for a moment.
            if !self.custom_edit.is_null() || !self.field_edit.is_null() {
                unsafe { RedrawWindow(self.hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_UPDATENOW | RDW_ALLCHILDREN) };
            }
        }
    }

    /// Height of the scrolling area.
    fn view_h(&self) -> i32 {
        self.scroll_view().map(|(r, _, _)| r.bottom - r.top).unwrap_or(0)
    }

    // -- Glyphs tab --

    fn reset_glyphs(&mut self) {
        self.gv.glyphs = None;
        self.gv.sections.clear();
        self.gv.sel = None;
        self.gv.top = 0;
        self.gv.toc_top = 0;
        self.gv.toc_height = 0;
        self.cv.reset();
        self.op.reset();
        self.sv.reset();
        self.tv.reset();
        if self.tab == TAB_GLYPHS {
            self.ensure_glyphs();
        }
        if self.tab == TAB_COVERAGE {
            self.ensure_coverage();
        }
        if self.tab == TAB_SPECIMEN {
            self.ensure_specimen();
        }
        if self.tab == TAB_TYPETESTER {
            self.ensure_typetester();
        }
    }

    /// Esc: empties a filter field, leaves it, closes the language panel.
    /// false: nothing to do here, Lister closes as usual.
    fn on_escape(&mut self, focus: HWND) -> bool {
        if !self.field_edit.is_null() {
            self.end_field_edit(false);
            return true;
        }
        // The open editor takes Esc even when the focus left it.
        if !self.custom_edit.is_null() && (focus == self.custom_edit || self.tab == TAB_SPECIMEN) {
            self.end_custom_edit(false);
            return true;
        }
        if focus == self.toc_edit || focus == self.cov_edit {
            if unsafe { GetWindowTextLengthW(focus) } > 0 {
                clear_text(focus);
            } else {
                unsafe { SetFocus(self.hwnd) };
            }
            return true;
        }
        if self.tab == TAB_GLYPHS && self.op.close() {
            self.hide_tip();
            self.start_anim();
            self.update_scrollbar();
            self.invalidate();
            return true;
        }
        if self.tab == TAB_COVERAGE && self.cv.close_panel() {
            self.hide_tip();
            self.layout_coverage();
            self.start_anim();
            return true;
        }
        false
    }

    // -- Coverage tab --

    /// Count the languages of the current face (first use of the tab).
    fn ensure_coverage(&mut self) {
        self.load_glyphs();
        if !self.cv.loaded() {
            if let Some(g) = &self.gv.glyphs {
                self.cv.set_font(g, &self.settings.coverage);
            }
        }
        self.layout_coverage();
    }

    fn page_fonts(&self) -> PageFonts {
        let ch = &self.settings.coverage_h1;
        PageFonts {
            ui: self.fonts.ui,
            bold: self.fonts.bold,
            link: self.fonts.link,
            h1: if self.cov_h1.is_null() { self.fonts.h[0] } else { self.cov_h1 },
            h1_color: gdi::rgb(if self.dark { ch.dark } else { ch.light }),
            h1_margin: ch.margin,
        }
    }

    fn layout_coverage(&mut self) {
        // The hint of the filter field: what the source can be filtered by.
        if !self.cov_edit.is_null() {
            let key = if self.settings.coverage.source == crate::coverage::Source::Unicode { "CoverageFilterUnicode" } else { "CoverageFilter" };
            let cue = wide(&tr(key));
            unsafe { SendMessageW(self.cov_edit, EM_SETCUEBANNER, 0, cue.as_ptr() as LPARAM) };
        }
        let (c, f, sb) = (self.client(), self.page_fonts(), self.sb_width());
        let dc = unsafe { GetDC(self.hwnd) };
        self.cv.layout(dc, &f, &c, self.bar_h, self.dpi, sb, &self.settings.coverage);
        unsafe { ReleaseDC(self.hwnd, dc) };
        self.update_scrollbar();
        self.invalidate();
    }

    // -- Specimen tab --

    /// The texts of config\*.cfg next to the plugin (built-in ones when a
    /// file is missing), the font name and the line under it.
    fn specimen_texts(&mut self) {
        let dir = ini::plugin_dir().map(|d| d.join("config"));
        let read = |name: &str| dir.as_ref().and_then(|d| std::fs::read_to_string(d.join(name)).ok());
        let charmap = crate::specimen::cfg_lines(&read("charmap.cfg").unwrap_or_else(|| crate::specimen::CHARMAP_DEFAULT.into()));
        let pangrams = crate::specimen::cfg_lines(&read("pangrams.cfg").unwrap_or_else(|| crate::specimen::PANGRAMS_DEFAULT.into()));
        let custom = crate::specimen::cfg_texts(&read("custom.cfg").unwrap_or_else(|| crate::specimen::CUSTOM_DEFAULT.into()));
        let field = |key: &str| {
            let label = tr(key);
            self.doc.sections.first().and_then(|s| {
                s.items.iter().find_map(|i| match i {
                    font::model::Item::Field(f) if f.label == label => Some(f.value.clone()),
                    _ => None,
                })
            })
        };
        let mut sub: Vec<String> = Vec::new();
        if let Some(v) = field("Version") {
            sub.push(v);
        }
        if let Some(n) = field("Glyphs").and_then(|g| g.parse::<u64>().ok()) {
            sub.push(trf("NGlyphs", &[&crate::coverage::grouped(n)]));
        }
        // Faces of the file (a collection, named instances), a variable font.
        if self.file.face_count() > 1 {
            sub.push(trf("NFaces", &[&self.file.face_count().to_string()]));
        }
        if self.sv.has_axes() {
            sub.push(tr("VariableFont"));
        }
        self.sv.set_texts(charmap, pangrams, custom, self.doc.title.clone(), sub.join("  \u{b7}  "));
    }

    fn ensure_specimen(&mut self) {
        if self.sv.face != Some(self.face) {
            let g = crate::render::Glyphs::of(&self.file, self.face);
            let inst = self.file.slot(self.face).and_then(|s| s.inst.as_ref()).map(|i| i.coords.clone());
            self.sv.set_font(g, self.face, inst.as_deref());
        }
        self.specimen_texts();
        self.layout_specimen();
    }

    /// Double click on Custom Text: an editor over it (several lines, tabs),
    /// the Apply button under it.
    fn start_custom_edit(&mut self) {
        if !self.custom_edit.is_null() {
            return;
        }
        let Some(text) = self.sv.custom_text(&self.settings.specimen).map(str::to_string) else { return };
        // The holder: a plain child window the size of the visible part of
        // the editor; the editor inside it moves with the page.
        let holder = wide("STATIC");
        let clip = unsafe { CreateWindowExW(0, holder.as_ptr(), std::ptr::null(), WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, 0, 0, 0, 0, self.hwnd, std::ptr::null_mut(), ini::module_handle(), std::ptr::null()) };
        if clip.is_null() {
            return;
        }
        let class = wide("EDIT");
        let style = WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32;
        let e = unsafe { CreateWindowExW(0, class.as_ptr(), std::ptr::null(), style, 0, 0, 0, 0, clip, ID_CUSTOM_EDIT as _, ini::module_handle(), std::ptr::null()) };
        if e.is_null() {
            unsafe { DestroyWindow(clip) };
            return;
        }
        unsafe { SetWindowSubclass(clip, Some(custom_clip_proc), 4, 0) };
        let t = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
        unsafe {
            SendMessageW(e, WM_SETFONT, self.fonts.ui as WPARAM, 1);
            SetWindowTextW(e, t.as_ptr());
            SetWindowSubclass(e, Some(custom_edit_proc), 2, 0);
            // Its scroll bar in the colours of the theme.
            let theme = wide(if self.dark { "DarkMode_Explorer" } else { "Explorer" });
            SetWindowTheme(e, theme.as_ptr(), std::ptr::null());
        }
        self.custom_edit = e;
        self.custom_clip = clip;
        self.sv.editing = true;
        self.hide_tip();
        // Drawn once when everything is in place (no flashing between the
        // steps: room, scroll, editor).
        unsafe { SendMessageW(self.hwnd, WM_SETREDRAW, 0, 0) };
        // Room under the page for the editor, then the page scrolls so the
        // editor and the buttons are wholly visible.
        self.layout_specimen();
        if let Some((a, page)) = self.sv.custom_area().zip(self.sv.page_rect()) {
            let (f, b, _) = self.custom_edit_geo(&a, &page);
            let gap = scale(8, self.dpi);
            let mut delta = (b.bottom + gap - page.bottom).max(0);
            if f.top - delta < page.top {
                delta = f.top - page.top - gap.min(f.top - page.top).max(0);
            }
            if delta != 0 {
                self.scroll_to(self.sv.top + delta);
            }
        }
        self.place_custom_edit();
        unsafe {
            SetFocus(e);
            SendMessageW(e, windows_sys::Win32::UI::Controls::EM_SETSEL, usize::MAX, -1);
            SendMessageW(self.hwnd, WM_SETREDRAW, 1, 0);
            RedrawWindow(self.hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW);
        }
    }

    /// The editor over Custom Text and, under its right end, Apply and
    /// Cancel: at least six lines high (less when the page is lower) and
    /// never higher than the page has room for together with the buttons.
    fn custom_edit_geo(&self, a: &RECT, page: &RECT) -> (RECT, RECT, RECT) {
        let dc = unsafe { GetDC(self.hwnd) };
        let (lh, aw, cw) = gdi::with_font(dc, self.fonts.ui, || (gdi::line_height(dc), text_width(dc, &tr("Apply")), text_width(dc, &tr("Cancel"))));
        unsafe { ReleaseDC(self.hwnd, dc) };
        let s8 = scale(8, self.dpi);
        let bw = |w: i32| (w + scale(32, self.dpi)).max(scale(80, self.dpi));
        let bh = scale(28, self.dpi);
        let want = (a.bottom - a.top).max(lh * 6 + s8);
        let room = page.bottom - page.top - s8 - bh - s8;
        let fh = want.min(room).max(lh * 2 + s8);
        let frame = rect(a.left, a.top, a.right, a.top + fh);
        let top = frame.bottom + s8;
        let cancel = rect(frame.right - bw(cw), top, frame.right, top + bh);
        let apply = rect(cancel.left - s8 - bw(aw), top, cancel.left - s8, top + bh);
        (frame, apply, cancel)
    }

    /// Room the editor needs under the Custom Text row (with the page end
    /// padding of 10 + 16 px already there).
    fn custom_edit_extra(&self) -> i32 {
        let Some((a, page)) = self.sv.custom_area().zip(self.sv.page_rect()) else { return 0 };
        let (_, b, _) = self.custom_edit_geo(&a, &page);
        (b.bottom + scale(8, self.dpi) - (a.bottom + scale(26, self.dpi))).max(0)
    }

    /// The editor follows Custom Text, cut by the page edges as the text
    /// under it (hidden when off the page or on another tab).
    fn place_custom_edit(&mut self) {
        if self.custom_edit.is_null() {
            return;
        }
        let place = (self.tab == TAB_SPECIMEN).then(|| self.sv.custom_area().zip(self.sv.page_rect())).flatten().and_then(|(a, page)| {
            let (frame, apply, cancel) = self.custom_edit_geo(&a, &page);
            (frame.bottom > page.top && frame.top < page.bottom).then_some((frame, apply, cancel, page))
        });
        unsafe {
            match place {
                Some((f, a, c, page)) => {
                    let (x, y, w, h) = (f.left + 1, f.top + 1, f.right - f.left - 2, f.bottom - f.top - 2);
                    // The holder covers only the part on the page (not the
                    // header, not the tool bar); the editor sits in it at
                    // its place on the page. Moved, not redrawn: the
                    // visible pixels move with it.
                    let (top, bottom) = (y.max(page.top), (y + h).min(page.bottom));
                    if bottom > top {
                        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW;
                        SetWindowPos(self.custom_clip, std::ptr::null_mut(), x, top, w, bottom - top, flags);
                        SetWindowPos(self.custom_edit, std::ptr::null_mut(), 0, y - top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
                    } else {
                        ShowWindow(self.custom_clip, SW_HIDE);
                    }
                    (self.custom_frame, self.custom_apply, self.custom_cancel) = (Some(f), Some(a), Some(c));
                }
                None => {
                    ShowWindow(self.custom_clip, SW_HIDE);
                    (self.custom_frame, self.custom_apply, self.custom_cancel) = (None, None, None);
                }
            }
        }
    }

    /// The Apply (true) or Cancel (false) button at a point on the page.
    fn custom_button_at(&self, x: i32, y: i32) -> Option<bool> {
        let page = self.sv.page_rect()?;
        if !in_rect(&page, x, y) {
            return None;
        }
        if self.custom_apply.is_some_and(|b| in_rect(&b, x, y)) {
            return Some(true);
        }
        self.custom_cancel.is_some_and(|b| in_rect(&b, x, y)).then_some(false)
    }

    /// The editor closes: `apply` keeps its text ([Cache] CustomText,
    /// [Specimen] Custom=0; empty: back to custom.cfg), else it is dropped.
    fn end_custom_edit(&mut self, apply: bool) {
        if self.custom_edit.is_null() {
            return;
        }
        if apply {
            let text = window_text(self.custom_edit).replace("\r\n", "\n");
            self.settings.specimen.custom_own = (!text.trim().is_empty()).then_some(text);
        }
        // The page under the editor is drawn before it shows (no flash of an
        // undrawn area where the editor was): drawing waits until all is done.
        unsafe {
            SendMessageW(self.hwnd, WM_SETREDRAW, 0, 0);
            SetFocus(self.hwnd);
            // The editor goes with its holder.
            DestroyWindow(self.custom_clip);
        }
        self.custom_edit = std::ptr::null_mut();
        self.custom_clip = std::ptr::null_mut();
        self.sv.editing = false;
        (self.custom_frame, self.custom_apply, self.custom_cancel, self.custom_hot) = (None, None, None, None);
        self.hide_tip();
        self.layout_specimen();
        unsafe {
            SendMessageW(self.hwnd, WM_SETREDRAW, 1, 0);
            RedrawWindow(self.hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW);
        }
    }

    /// The frame of the editor and the Apply and Cancel buttons (after the
    /// page, cut by its edges).
    fn paint_custom_edit(&self, dc: HDC, canvas: gdi::Canvas) {
        let (Some(f), Some(a), Some(c), Some(page)) = (self.custom_frame, self.custom_apply, self.custom_cancel, self.sv.page_rect()) else { return };
        let save = unsafe { SaveDC(dc) };
        unsafe { IntersectClipRect(dc, page.left, page.top, page.right, page.bottom) };
        fill(dc, &rect(f.left, f.bottom, f.right, a.bottom + scale(4, self.dpi)), self.pal.back);
        gdi::frame(dc, &f, self.pal.accent);
        unsafe { GdiFlush() };
        let r = scale(4, self.dpi) as f32;
        let mix = |c: u32| crate::icons::mix(c, self.pal.text, 40);
        let apply = if self.custom_hot == Some(true) { mix(self.pal.accent) } else { self.pal.accent };
        canvas.round_rect(a.left as f32, a.top as f32, a.right as f32, a.bottom as f32, r, apply, &page);
        // Cancel: the quiet button (the colour of hovered rows).
        let cancel = if self.custom_hot == Some(false) { crate::icons::mix(self.pal.hover, self.pal.text, 15) } else { self.pal.hover };
        canvas.round_rect(c.left as f32, c.top as f32, c.right as f32, c.bottom as f32, r, cancel, &page);
        gdi::with_font(dc, self.fonts.ui, || {
            gdi::text_color(dc, self.pal.back);
            draw_text(dc, &tr("Apply"), &a, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            gdi::text_color(dc, self.pal.text);
            draw_text(dc, &tr("Cancel"), &c, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        });
        unsafe { RestoreDC(dc, save) };
    }

    fn layout_specimen(&mut self) {
        let (c, sb) = (self.client(), self.sb_width());
        let dc = unsafe { GetDC(self.hwnd) };
        let st = self.settings.specimen.clone();
        self.sv.layout(dc, &c, self.bar_h, self.dpi, sb, &st);
        // The open Custom Text editor needs room under the page.
        let extra = if self.custom_edit.is_null() { 0 } else { self.custom_edit_extra() };
        if extra != self.sv.extra {
            self.sv.extra = extra;
            self.sv.layout(dc, &c, self.bar_h, self.dpi, sb, &st);
        }
        unsafe { ReleaseDC(self.hwnd, dc) };
        self.update_scrollbar();
        self.invalidate();
    }

    /// Ctrl+wheel, Ctrl+plus/minus (`by` points) and Ctrl+0 (None): the size
    /// of Custom Text when the mouse is over it, else of the other sections.
    fn specimen_zoom(&mut self, by: Option<i32>, y: i32) {
        let custom = self.sv.over_custom(y);
        let st = &mut self.settings.specimen;
        let default = if custom { st.custom_default } else { st.size_default };
        let v = if custom { &mut st.custom_size } else { &mut st.size };
        let new = by.map_or(default, |b| specimen_page::sized(*v, b));
        if new != *v {
            *v = new;
            self.layout_specimen();
        }
    }

    fn specimen_click(&mut self, x: i32, y: i32) {
        match self.sv.click(&mut self.settings.specimen, self.dpi, x, y, ctrl_down()) {
            specimen_page::Action::None => {}
            specimen_page::Action::Relayout => {
                if self.sv.drag.is_some() {
                    unsafe { SetCapture(self.hwnd) };
                }
                self.hide_tip();
                self.layout_specimen();
                self.start_anim();
            }
            specimen_page::Action::Menu { section, row, at } => {
                self.hide_tip();
                let items: Vec<String> = self.sv.menu_items(section);
                let current = self.sv.menu_current(&self.settings.specimen, section, row);
                let custom = section == specimen_page::Section::Custom;
                let chosen = unsafe {
                    let menu = CreatePopupMenu();
                    for (i, line) in items.iter().enumerate() {
                        if line.trim().is_empty() {
                            continue;
                        }
                        // Custom Text: the headings alone.
                        let label = wide(&if custom { line.replace('&', "&&") } else { specimen_page::menu_text(i, line) });
                        let flags = MF_STRING | if Some(i) == current { MF_CHECKED } else { 0 };
                        AppendMenuW(menu, flags, CMD_ROW_BASE + i, label.as_ptr());
                    }
                    let mut pt = POINT { x: at.right, y: at.bottom };
                    ClientToScreen(self.hwnd, &mut pt);
                    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_TOPALIGN, pt.x, pt.y, 0, self.hwnd, std::ptr::null());
                    DestroyMenu(menu);
                    (cmd as usize).checked_sub(CMD_ROW_BASE)
                };
                if let Some(line) = chosen {
                    self.sv.set_row(&mut self.settings.specimen, section, row, line);
                    self.layout_specimen();
                }
            }
        }
    }

    // -- Typetester tab --

    fn ensure_typetester(&mut self) {
        let dir = ini::plugin_dir().map(|d| d.join("config"));
        let text = dir.and_then(|d| std::fs::read_to_string(d.join("typetester.cfg")).ok()).unwrap_or_else(|| crate::specimen::TYPETESTER_DEFAULT.into());
        self.tv.set_texts(crate::specimen::cfg_texts(&text));
        if self.tv.face != Some(self.face) {
            let g = crate::render::Glyphs::of(&self.file, self.face);
            let inst = self.file.slot(self.face).and_then(|s| s.inst.as_ref()).map(|i| i.coords.clone());
            self.tv.set_font(g, self.face, inst.as_deref());
        }
        self.layout_typetester();
    }

    fn layout_typetester(&mut self) {
        let (c, sb) = (self.client(), self.sb_width());
        self.tv.font_notdef = self.settings.specimen.notdef == crate::config::NotDef::Font;
        let dc = unsafe { GetDC(self.hwnd) };
        let st = self.settings.typetester.clone();
        self.tv.layout(dc, &c, self.bar_h, self.dpi, sb, &st);
        unsafe { ReleaseDC(self.hwnd, dc) };
        self.update_scrollbar();
        self.invalidate();
    }

    // -- Settings tab --

    fn settings_fonts(&self) -> crate::settings_page::PageFonts {
        crate::settings_page::PageFonts { ui: self.fonts.ui, bold: self.fonts.bold, code: self.fonts.code }
    }

    fn layout_settings(&mut self) {
        let (c, sb) = (self.client(), self.sb_width());
        let hb = unsafe { GetSystemMetrics(SM_CYHSCROLL) };
        self.general = self.general_values();
        let dc = unsafe { GetDC(self.hwnd) };
        let f = self.settings_fonts();
        self.stv.layout(dc, &c, self.bar_h, self.dpi, sb, hb, &f, &self.general);
        unsafe { ReleaseDC(self.hwnd, dc) };
        self.update_scrollbar();
        self.invalidate();
    }

    fn settings_click(&mut self, x: i32, y: i32) {
        use crate::settings_page::Action;
        self.stv.hover = self.stv.hover_at(self.dpi, x, y);
        match self.stv.click(self.dpi, x, y) {
            Action::None => {}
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
                    self.start_field_edit(crate::settings_page::Field::Locale);
                } else {
                    self.end_field_edit(true);
                    if self.settings.number_format != self.number_locale {
                        self.settings.number_format = self.number_locale.clone();
                        self.refresh_ui();
                    }
                }
            }
            Action::ToggleDebugLog => {
                self.end_field_edit(true);
                self.settings.debug_log = !self.settings.debug_log;
                crate::log::set_enabled(self.settings.debug_log);
                self.layout_settings();
            }
        }
    }

    /// The values of General as the Settings page shows them.
    fn general_values(&self) -> crate::settings_page::General {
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
        crate::settings_page::General {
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

    /// A menu under a drop-down box (`at`, window coordinates): the row
    /// chosen. `checked`: the current value; `rule`: a line after this row.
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
            ClientToScreen(self.hwnd, &mut pt);
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN, pt.x, pt.y, 0, self.hwnd, std::ptr::null());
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
    fn settings_menu(&mut self, d: crate::settings_page::Drop, at: RECT) {
        use crate::settings_page::{Drop, NOTDEFS, UI_THEMES, VARIANTS, WEIGHTS, head, head_mut, notdef_label, variant_label, weight_label};
        self.hide_tip();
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
                let mut rows = vec![crate::i18n::trf("GenFontWindows", &[&self.general.font_default])];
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

    /// The headings, sizes or .notdef of Specimen changed: their fonts again;
    /// Specimen and Typetester lay out with them when opened.
    fn specimen_changed(&mut self) {
        self.make_fonts();
        self.layout_settings();
    }

    /// − or + of a spin box.
    fn settings_step(&mut self, s: crate::settings_page::Spin, by: i32) {
        use crate::config::{SPECIMEN_SIZE_MAX, SPECIMEN_SIZE_MIN};
        use crate::settings_page::{Spin, head_mut};
        let sp = &mut self.settings.specimen;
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
                let st = head_mut(sp, h);
                st.size = (st.size + by as f32).clamp(5.0, 96.0);
            }
            Spin::Top(h) => {
                let st = head_mut(sp, h);
                st.margin.0 = (st.margin.0 + by).clamp(0, 200);
            }
            Spin::Bottom(1) => sp.sh_margin_bottom = (sp.sh_margin_bottom + by).clamp(0, 200),
            Spin::Bottom(h) => {
                let st = head_mut(sp, h);
                st.margin.1 = (st.margin.1 + by).clamp(0, 200);
            }
            Spin::SpecimenSize => sp.size_default = (sp.size_default + by).clamp(SPECIMEN_SIZE_MIN, SPECIMEN_SIZE_MAX),
            // Below the smallest size: Off (0).
            Spin::CustomSize => {
                sp.custom_default = match (sp.custom_default, by) {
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
    /// when opened).
    fn refresh_ui(&mut self) {
        apply_number_format(&self.settings.number_format);
        self.doc = self.file.info(self.face);
        self.face_names = self.file.face_names();
        self.reset_glyphs();
        self.make_fonts();
        self.relayout();
        if self.tab == TAB_SETTINGS {
            self.layout_settings();
        }
    }

    /// A theme colour changed: the palette of the theme in use follows at
    /// once (every tab).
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
    }

    /// A colour of Settings: of the theme or of a Specimen heading.
    fn set_color(&mut self, c: crate::settings_page::Color, v: u32) {
        use crate::settings_page::{Color, head_mut};
        match c {
            Color::Theme(row, t) => self.set_theme_color(row, t, v),
            Color::Head(h, t) => {
                let st = head_mut(&mut self.settings.specimen, h);
                if t == 0 {
                    st.light = v;
                } else {
                    st.dark = v;
                }
                self.invalidate();
            }
        }
    }

    /// The factory value of a colour (an empty code).
    fn default_color(c: crate::settings_page::Color) -> u32 {
        use crate::settings_page::{Color, head};
        match c {
            Color::Theme(row, 0) => crate::config::THEME_COLORS[row].1,
            Color::Theme(row, _) => crate::config::THEME_COLORS[row].2,
            Color::Head(h, t) => {
                let d = crate::config::SpecimenSettings::default();
                let st = head(&d, h);
                if t == 0 { st.light } else { st.dark }
            }
        }
    }

    /// The colour dialog of Windows (all colours open, the custom colours
    /// kept while the window is open).
    fn pick_color(&mut self, c: crate::settings_page::Color) {
        use windows_sys::Win32::UI::Controls::Dialogs::{CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW};
        self.end_field_edit(true);
        self.hide_tip();
        let mut cc: CHOOSECOLORW = unsafe { std::mem::zeroed() };
        cc.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
        cc.hwndOwner = self.hwnd;
        cc.rgbResult = gdi::rgb(crate::settings_page::color_of(c, &self.settings.theme, &self.settings.specimen));
        cc.lpCustColors = self.custom_colors.as_mut_ptr();
        cc.Flags = CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR;
        if unsafe { ChooseColorW(&mut cc) } != 0 {
            // COLORREF (0x00BBGGRR) back to 0xRRGGBB: the same swap.
            self.set_color(c, gdi::rgb(cc.rgbResult));
        }
    }

    /// The text of a field as the editor starts with it.
    fn field_text(&self, field: crate::settings_page::Field) -> String {
        use crate::settings_page::{Field, Spin, spin_text};
        match field {
            Field::Code(c) => crate::config::hex(crate::settings_page::color_of(c, &self.settings.theme, &self.settings.specimen)),
            Field::Locale => self.number_locale.clone(),
            Field::Spin(Spin::UiSize) => if self.settings.ui_font_size > 0 { self.settings.ui_font_size.to_string() } else { String::new() },
            Field::Spin(Spin::CustomSize) => self.settings.specimen.custom_default.to_string(),
            Field::Spin(s) => spin_text(s, &self.general, &self.settings.specimen).0,
        }
    }

    fn field_font(&self, field: crate::settings_page::Field) -> HFONT {
        if matches!(field, crate::settings_page::Field::Code(..)) { self.fonts.code } else { self.fonts.ui }
    }

    /// Click on a field: an EDIT over it with its text selected; Enter or a
    /// click elsewhere keeps it, Esc drops it.
    fn start_field_edit(&mut self, field: crate::settings_page::Field) {
        if self.edit_field == Some(field) {
            return;
        }
        self.end_field_edit(true);
        let class = wide("EDIT");
        let centred = if matches!(field, crate::settings_page::Field::Spin(_)) { ES_CENTER as u32 } else { 0 };
        let style = WS_CHILD | ES_AUTOHSCROLL as u32 | centred;
        let e = unsafe { CreateWindowExW(0, class.as_ptr(), std::ptr::null(), style, 0, 0, 0, 0, self.hwnd, ID_FIELD_EDIT as _, ini::module_handle(), std::ptr::null()) };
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
        self.hide_tip();
        self.place_field_edit();
        unsafe {
            SetFocus(e);
            SendMessageW(e, windows_sys::Win32::UI::Controls::EM_SETSEL, 0, -1);
        }
        self.invalidate();
    }

    /// The field editor follows its field (scrolling); hidden off the page.
    fn place_field_edit(&mut self) {
        let Some(field) = self.edit_field else { return };
        let at = (self.tab == TAB_SETTINGS).then(|| self.stv.field_rect(self.dpi, field)).flatten();
        let font = self.field_font(field);
        let spin = matches!(field, crate::settings_page::Field::Spin(_));
        unsafe {
            match at {
                Some(r) => {
                    let dc = GetDC(self.hwnd);
                    let h = gdi::with_font(dc, font, || gdi::line_height(dc)) + 2;
                    ReleaseDC(self.hwnd, dc);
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
    fn end_field_edit(&mut self, apply: bool) {
        use crate::config::{CUSTOM_SIZE, SPECIMEN_SIZE, SPECIMEN_SIZE_MAX, SPECIMEN_SIZE_MIN, SpecimenSettings};
        use crate::settings_page::{Field, Spin, head, head_mut};
        if self.field_edit.is_null() {
            return;
        }
        let text = window_text(self.field_edit);
        let field = self.edit_field.take();
        let e = std::mem::replace(&mut self.field_edit, std::ptr::null_mut());
        unsafe {
            if GetFocus() == e {
                SetFocus(self.hwnd);
            }
            DestroyWindow(e);
        }
        let t = text.trim();
        let int = |lo: i32, hi: i32| t.parse::<i32>().ok().filter(|v| (lo..=hi).contains(v));
        let factory = SpecimenSettings::default();
        match (apply, field) {
            (true, Some(Field::Code(c))) => {
                if let Some(v) = if t.is_empty() { Some(Self::default_color(c)) } else { crate::config::parse_hex(t) } {
                    self.set_color(c, v);
                }
            }
            (true, Some(Field::Locale)) => {
                let v = crate::config::valid_number_format(t);
                if let Some(v) = v {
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
                let sp = &mut self.settings.specimen;
                let changed = match s {
                    Spin::Size(h) => {
                        let v = if t.is_empty() { Some(head(&factory, h).size) } else { t.replace(',', ".").parse::<f32>().ok().filter(|v| (5.0..=96.0).contains(v)) };
                        v.map(|v| head_mut(sp, h).size = (v * 10.0).round() / 10.0).is_some()
                    }
                    Spin::Top(h) => (if t.is_empty() { Some(head(&factory, h).margin.0) } else { int(0, 200) }).map(|v| head_mut(sp, h).margin.0 = v).is_some(),
                    Spin::Bottom(1) => (if t.is_empty() { Some(factory.sh_margin_bottom) } else { int(0, 200) }).map(|v| sp.sh_margin_bottom = v).is_some(),
                    Spin::Bottom(h) => (if t.is_empty() { Some(head(&factory, h).margin.1) } else { int(0, 200) }).map(|v| head_mut(sp, h).margin.1 = v).is_some(),
                    Spin::SpecimenSize => (if t.is_empty() { Some(SPECIMEN_SIZE) } else { int(SPECIMEN_SIZE_MIN, SPECIMEN_SIZE_MAX) }).map(|v| sp.size_default = v).is_some(),
                    Spin::CustomSize => (if t.is_empty() { Some(CUSTOM_SIZE) } else { int(0, SPECIMEN_SIZE_MAX).filter(|v| *v == 0 || *v >= SPECIMEN_SIZE_MIN) }).map(|v| sp.custom_default = v).is_some(),
                    Spin::UiSize => false,
                };
                if changed {
                    self.make_fonts();
                }
            }
            _ => {}
        }
        if self.tab == TAB_SETTINGS {
            self.layout_settings();
        }
        self.invalidate();
    }

    /// Ctrl+wheel, Ctrl+plus/minus (`by` points) and Ctrl+0 (None): the size
    /// of the Typetester text.
    fn typetester_zoom(&mut self, by: Option<i32>) {
        let t = &mut self.settings.typetester;
        let default = t.default.size;
        let v = &mut t.look.size;
        let new = by.map_or(default, |b| typetester_page::sized(*v, b));
        if new != *v {
            *v = new;
            self.layout_typetester();
        }
    }

    fn typetester_click(&mut self, x: i32, y: i32) {
        match self.tv.click(&mut self.settings.typetester, self.dpi, x, y, ctrl_down()) {
            typetester_page::Action::None => {}
            typetester_page::Action::Relayout => {
                if self.tv.drag.is_some() {
                    unsafe { SetCapture(self.hwnd) };
                }
                self.hide_tip();
                self.layout_typetester();
                self.start_anim();
            }
            typetester_page::Action::TextMenu { at } => {
                self.hide_tip();
                let titles = self.tv.titles();
                let current = self.tv.current(&self.settings.typetester);
                let chosen = unsafe {
                    let menu = CreatePopupMenu();
                    for (i, t) in titles.iter().enumerate() {
                        let label = wide(&if t.is_empty() { (i + 1).to_string() } else { t.replace('&', "&&") });
                        let flags = MF_STRING | if i == current { MF_CHECKED } else { 0 };
                        AppendMenuW(menu, flags, CMD_TEXT_BASE + i, label.as_ptr());
                    }
                    // Above the button: the tool bar is at the bottom.
                    let mut pt = POINT { x: at.left, y: at.top };
                    ClientToScreen(self.hwnd, &mut pt);
                    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, self.hwnd, std::ptr::null());
                    DestroyMenu(menu);
                    (cmd as usize).checked_sub(CMD_TEXT_BASE)
                };
                if let Some(i) = chosen.filter(|&i| i != current) {
                    self.settings.typetester.text = i;
                    self.tv.top = 0;
                    self.layout_typetester();
                }
            }
        }
    }

    fn coverage_click(&mut self, x: i32, y: i32, double: bool) {
        let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
        let action = self.cv.click(&mut self.settings.coverage, self.dpi, x, y, double, shift);
        self.coverage_action(action);
    }

    fn coverage_action(&mut self, a: Action) {
        match a {
            Action::None => self.invalidate(),
            Action::Relayout => {
                self.hide_tip();
                self.layout_coverage();
            }
            Action::ClearFilter => {
                clear_text(self.cov_edit);
                unsafe { SetFocus(self.cov_edit) };
            }
            Action::OpenUrl(url) => open_url(self.hwnd, &url),
        }
        self.start_anim();
    }

    /// The language panel opens or closes: redraw until it is done.
    fn start_anim(&mut self) {
        if self.cv.animating() || self.op.animating() || self.sv.animating() || self.tv.animating() || self.gv.animating() {
            unsafe { SetTimer(self.hwnd, TIMER_ANIM, 15, None) };
        }
    }

    /// Keys of the Coverage tab; the panel scrolls, the list moves the selection.
    fn coverage_key(&mut self, vk: u16) {
        let page = (self.view_h() - self.line_step()).max(1);
        if self.cv.panel_open() {
            let (cur, step) = (self.cv.top(), self.line_step());
            match vk {
                VK_UP => self.scroll_to(cur - step),
                VK_DOWN => self.scroll_to(cur + step),
                VK_PRIOR => self.scroll_to(cur - page),
                VK_NEXT => self.scroll_to(cur + page),
                VK_HOME => self.scroll_to(0),
                VK_END => self.scroll_to(i32::MAX / 2),
                VK_LEFT => {
                    let a = self.cv.side_key(false);
                    self.coverage_action(a);
                }
                _ => {}
            }
            return;
        }
        let rows = (page / self.line_step()).max(1);
        let by = match vk {
            VK_UP => -1,
            VK_DOWN => 1,
            VK_PRIOR => -rows,
            VK_NEXT => rows,
            VK_HOME => i32::MIN / 2,
            VK_END => i32::MAX / 2,
            VK_LEFT | VK_RIGHT => {
                let a = self.cv.side_key(vk == VK_RIGHT);
                self.coverage_action(a);
                return;
            }
            _ => return,
        };
        if let Some((t, b)) = self.cv.step(by) {
            let (top, h) = (self.cv.top(), self.view_h());
            if t < top {
                self.scroll_to(t);
            } else if b > top + h {
                self.scroll_to(b - h);
            }
            self.invalidate();
        }
    }

    /// Load the glyphs of the current face (first use of the tab) and lay
    /// out the tables.
    fn ensure_glyphs(&mut self) {
        self.load_glyphs();
        self.layout_glyphs();
    }

    fn load_glyphs(&mut self) {
        if self.gv.glyphs.is_none() || self.gv.face != self.face {
            self.gv.glyphs = Some(crate::render::Glyphs::of(&self.file, self.face));
            self.gv.face = self.face;
            self.gv.sel = None;
            self.gv.top = 0;
            self.gv.toc_top = 0;
        }
    }

    fn layout_glyphs(&mut self) {
        if self.gv.glyphs.is_none() {
            return;
        }
        let g = self.geo();
        let dc = unsafe { GetDC(self.hwnd) };
        let full = g.area.right - g.area.left;
        self.gv.build(dc, &self.settings, &self.doc.title, full, self.dpi);
        // The header height is known after the first build.
        let g = self.geo();
        if self.gv.height > g.area.bottom - g.area.top {
            self.gv.build(dc, &self.settings, &self.doc.title, full - self.sb_width(), self.dpi);
        }
        unsafe { ReleaseDC(self.hwnd, dc) };
        let c = self.client();
        self.op.layout(&c, self.bar_h, g.toolbar.top, self.dpi);
        self.update_scrollbar();
        self.invalidate();
    }

    /// The glyph of the outline panel: the selected one.
    fn shown_glyph(&self) -> Shown {
        let gl = self.gv.glyphs.as_ref();
        match self.gv.sel {
            // "Latin Capital Letter A · U+0041"; without a name the code alone.
            Some(glyphs_page::Sel::Cp(c)) => {
                let name = crate::unicode::ucd().title_name(c).filter(|n| !n.trim().is_empty());
                let title = match name {
                    Some(n) => format!("{n} \u{b7} U+{c:04X}"),
                    None => format!("U+{c:04X}"),
                };
                Shown { title, gid: gl.and_then(|g| g.gid(c)) }
            }
            Some(glyphs_page::Sel::Gid(g)) => Shown { title: gl.and_then(|gl| gl.glyph_name(g)).unwrap_or_else(|| format!("#{g}")), gid: Some(g) },
            None => Shown { title: String::new(), gid: None },
        }
    }

    /// The outline panel: the previous (-1) or the next (1) glyph; cells of
    /// characters the font lacks (Not covered) are passed over.
    fn outline_step(&mut self, by: i32) {
        let was = self.gv.sel;
        let mut moved = false;
        for _ in 0..200_000 {
            if !self.gv.step(by, 0) {
                break;
            }
            if self.shown_glyph().gid.is_some() {
                moved = true;
                break;
            }
        }
        if moved {
            self.op.new_glyph();
            self.show_selected();
        } else {
            self.gv.sel = was;
        }
        self.invalidate();
    }

    /// The outline panel is over the Glyphs tab (open, opening or closing).
    fn outline_covers(&self) -> bool {
        self.tab == TAB_GLYPHS && (self.op.is_open() || self.op.animating())
    }

    /// Open the outline panel for the selected glyph.
    fn open_outline(&mut self) {
        if self.tab == TAB_GLYPHS && self.gv.sel.is_some() && !self.op.is_open() {
            self.hide_tip();
            self.op.open();
            self.start_anim();
            self.update_scrollbar();
            self.invalidate();
        }
    }

    /// Scroll so that the selected cell is visible.
    fn show_selected(&mut self) {
        let Some((si, ci)) = self.gv.sel.and_then(|s| self.gv.find_cell(s)) else { return };
        let dc = unsafe { GetDC(self.hwnd) };
        let plaque = self.gv.plaque_h(dc, self.dpi);
        unsafe { ReleaseDC(self.hwnd, dc) };
        let r = self.gv.cell_rect(&self.settings, self.dpi, plaque, si, ci);
        let vh = self.view_h();
        if r.top < self.gv.top {
            self.scroll_to(r.top - scale(8, self.dpi));
        } else if r.bottom > self.gv.top + vh {
            self.scroll_to(r.bottom - vh + scale(8, self.dpi));
        }
        self.invalidate();
    }

    fn glyph_setting(&mut self, f: impl FnOnce(&mut Settings)) {
        f(&mut self.settings);
        self.make_fonts();
        self.layout_glyphs();
        self.show_selected();
    }

    fn line_step(&self) -> i32 {
        (-gdi::message_font().1).max(12) * 3 / 2
    }

    fn set_tab(&mut self, tab: usize) {
        if tab != self.tab && tab < TABS.len() {
            self.tab = tab;
            self.stop_notice();
            if tab != TAB_INFO {
                self.stop_flash();
            }
            if tab == TAB_GLYPHS {
                self.ensure_glyphs();
            }
            if tab == TAB_COVERAGE {
                self.ensure_coverage();
            }
            if tab == TAB_SPECIMEN {
                self.ensure_specimen();
            }
            if tab == TAB_TYPETESTER {
                self.ensure_typetester();
            }
            if tab == TAB_SETTINGS {
                self.layout_settings();
            }
            self.hide_tip();
            self.update_scrollbar();
            self.invalidate();
        }
    }

    fn set_face(&mut self, face: usize) {
        if face != self.face && face < self.file.face_count() {
            self.face = face;
            self.doc = self.file.info(face);
            self.open.clear();
            self.top = 0;
            self.found = None;
            self.relayout();
            self.reset_glyphs();
        }
    }

    fn set_dark(&mut self, dark: bool) {
        if dark != self.dark {
            self.dark = dark;
            self.pal = palette(&self.settings, dark);
            self.apply_scrollbar_theme();
            self.invalidate();
        }
    }

    /// System scroll bars; dark: the per-window "DarkMode_Explorer" theme.
    fn apply_scrollbar_theme(&self) {
        let theme = wide(if self.dark { "DarkMode_Explorer" } else { "Explorer" });
        unsafe {
            for sb in [self.vbar, self.toc_bar, self.hbar] {
                SetWindowTheme(sb, theme.as_ptr(), std::ptr::null());
                InvalidateRect(sb, std::ptr::null(), 1);
            }
            if !self.tip.is_null() {
                SetWindowTheme(self.tip, theme.as_ptr(), std::ptr::null());
            }
            if !self.custom_edit.is_null() {
                SetWindowTheme(self.custom_edit, theme.as_ptr(), std::ptr::null());
            }
            for e in [self.toc_edit, self.cov_edit, self.custom_edit] {
                if !e.is_null() {
                    InvalidateRect(e, std::ptr::null(), 1);
                }
            }
        }
    }

    fn save_settings(&mut self) {
        if self.tab != self.settings.tab {
            self.store.set(SEC_CACHE, KEY_TAB, TABS[self.tab].0);
        }
        // Glyphs tab state: only what changed since the file was read.
        let old = self.store.load();
        let s = &self.settings;
        let b = |v: bool| if v { "1" } else { "0" };
        let changes = [
            ("GlyphRanges", old.glyph_ranges != s.glyph_ranges, b(s.glyph_ranges).to_string()),
            ("GlyphNotCovered", old.glyph_not_covered != s.glyph_not_covered, b(s.glyph_not_covered).to_string()),
            ("GlyphCellSize", old.glyph_cell != s.glyph_cell, s.glyph_cell.to_string()),
            ("GlyphMetrics", old.glyph_metrics != s.glyph_metrics, b(s.glyph_metrics).to_string()),
            ("GlyphNodes", old.glyph_nodes != s.glyph_nodes, b(s.glyph_nodes).to_string()),
            ("GlyphFill", old.glyph_fill != s.glyph_fill, b(s.glyph_fill).to_string()),
            ("GlyphPanel", old.glyph_panel != s.glyph_panel, b(s.glyph_panel).to_string()),
            ("OutlineZoom", (old.outline_zoom - s.outline_zoom).abs() > 1e-4, format!("{:.1}", s.outline_zoom * 100.0).trim_end_matches(".0").to_string()),
            ("InfoChecks", old.info_checks != s.info_checks, b(s.info_checks).to_string()),
            ("InfoTechSpecs", old.info_tech != s.info_tech, b(s.info_tech).to_string()),
        ];
        for (k, changed, v) in changes {
            if changed {
                self.store.set(SEC_CACHE, k, &v);
            }
        }
        let (c, o) = (&self.settings.coverage, &old.coverage);
        for (i, (sec, k)) in COVERAGE_KEYS.iter().enumerate() {
            if c.flag(i) != o.flag(i) {
                self.store.set(sec, k, b(c.flag(i)));
            }
        }
        let (sp, osp) = (&self.settings.specimen, &old.specimen);
        if sp.charmap != osp.charmap {
            self.store.set(SEC_SPECIMEN, "CharMap", &crate::specimen::rows_text(&sp.charmap));
        }
        if sp.pangrams != osp.pangrams {
            self.store.set(SEC_SPECIMEN, "Pangrams", &crate::specimen::rows_text(&sp.pangrams));
        }
        if sp.axes_open != osp.axes_open {
            self.store.set(SEC_CACHE, "SpecimenAxes", b(sp.axes_open));
        }
        if sp.custom != osp.custom || sp.custom_own.is_some() != osp.custom_own.is_some() {
            // 0: the text edited in place ([Cache] CustomText).
            let v = if sp.custom_own.is_some() { 0 } else { sp.custom + 1 };
            self.store.set(SEC_SPECIMEN, "Custom", &v.to_string());
        }
        if sp.custom_own != osp.custom_own {
            let v = sp.custom_own.as_ref().map(|t| crate::specimen::base64_encode(t.as_bytes())).unwrap_or_default();
            self.store.set(SEC_CACHE, "CustomText", &v);
        }
        if sp.size != osp.size {
            self.store.set(SEC_CACHE, "SpecimenSize", &sp.size.to_string());
        }
        if sp.custom_size != osp.custom_size {
            self.store.set(SEC_CACHE, "CustomTextSize", &sp.custom_size.to_string());
        }
        let (t, ot) = (&self.settings.typetester, &old.typetester);
        if t.text != ot.text {
            self.store.set(SEC_TYPETESTER, "Text", &(t.text + 1).to_string());
        }
        let (features, features_was) = (t.features, ot.features);
        let (t, ot) = (&t.look, &ot.look);
        let typetester = [
            ("TypetesterAlign", t.align != ot.align, t.align.name().to_string()),
            ("TypetesterSize", t.size != ot.size, t.size.to_string()),
            ("TypetesterLeading", t.leading != ot.leading, t.leading.to_string()),
            ("TypetesterTracking", t.tracking != ot.tracking, t.tracking.to_string()),
            ("TypetesterIndent", t.indent != ot.indent, crate::config::ems_text(t.indent)),
            ("TypetesterSpaceAfter", t.space != ot.space, crate::config::ems_text(t.space)),
            ("TypetesterFeatures", features != features_was, b(features).to_string()),
        ];
        for (k, changed, v) in typetester {
            if changed {
                self.store.set(SEC_CACHE, k, &v);
            }
        }
        if c.source != o.source {
            self.store.set(SEC_CACHE, "CoverageSource", if c.source == crate::coverage::Source::Unicode { "unicode" } else { "hyperglot" });
        }
        // [General] (the Settings tab).
        let prefs: [(&str, String, String); 6] = [
            ("UITheme", s.ui_theme.to_text().into(), old.ui_theme.to_text().into()),
            ("Language", s.language.clone(), old.language.clone()),
            ("NumberFormat", s.number_format.clone(), old.number_format.clone()),
            ("Font", s.ui_font.clone(), old.ui_font.clone()),
            ("FontSize", if s.ui_font_size > 0 { s.ui_font_size.to_string() } else { String::new() }, if old.ui_font_size > 0 { old.ui_font_size.to_string() } else { String::new() }),
            ("DebugLog", b(s.debug_log).into(), b(old.debug_log).into()),
        ];
        for (k, new, was) in prefs {
            if new != was {
                self.store.set(crate::config::SEC_PREFS, k, &new);
            }
        }
        // Theme colours: [ThemeLight], [ThemeDark]; the Settings switch.
        for (t, sec) in crate::config::SEC_THEMES.iter().enumerate() {
            for (i, (key, ..)) in crate::config::THEME_COLORS.iter().enumerate() {
                if self.settings.theme[t][i] != old.theme[t][i] {
                    self.store.set(sec, key, &crate::config::hex(self.settings.theme[t][i]));
                }
            }
        }
        // [Specimen] from the Settings tab: headings, factory sizes, .notdef.
        for (h, key) in ["H1", "SH", "H2"].iter().enumerate() {
            let (n, o) = (crate::settings_page::head(sp, h), crate::settings_page::head(osp, h));
            if n.to_text() != o.to_text() {
                self.store.set(SEC_SPECIMEN, key, &n.to_text());
            }
            if h != 1 && n.margin != o.margin {
                self.store.set(SEC_SPECIMEN, &format!("{key}Margin"), &n.margin_text());
            }
            if n.light != o.light {
                self.store.set(SEC_SPECIMEN, &format!("{key}LightColor"), &crate::config::hex(n.light));
            }
            if n.dark != o.dark {
                self.store.set(SEC_SPECIMEN, &format!("{key}DarkColor"), &crate::config::hex(n.dark));
            }
        }
        if sp.sh_margin_bottom != osp.sh_margin_bottom {
            self.store.set(SEC_SPECIMEN, "SHMarginBottom", &sp.sh_margin_bottom.to_string());
        }
        if sp.size_default != osp.size_default {
            self.store.set(SEC_SPECIMEN, "SpecimenSize", &sp.size_default.to_string());
        }
        if sp.custom_default != osp.custom_default {
            self.store.set(SEC_SPECIMEN, "CustomTextSize", &sp.custom_default.to_string());
        }
        if sp.notdef != osp.notdef {
            self.store.set(SEC_SPECIMEN, "NotDef", if sp.notdef == crate::config::NotDef::Box { "box" } else { "font" });
        }
        for (k, new, was) in [("CoverageScriptSort", c.scripts, o.scripts), ("CoverageLangSort", c.langs, o.langs), ("CoverageBlockSort", c.blocks, o.blocks)] {
            if new != was {
                self.store.set(SEC_CACHE, k, &new.to_text());
            }
        }
    }

    // -- drawing --

    fn paint(&mut self, dc: HDC) {
        let c = self.client();
        let (w, h) = (c.right.max(1), c.bottom.max(1));
        unsafe {
            // The back buffer is a 32-bit DIB: glyphs and anti-aliased shapes
            // are written into its pixels (gdi::Canvas).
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
            fill(mem, &c, self.pal.back);
            self.paint_bar(mem);
            let page = self.page();
            let save = SaveDC(mem);
            IntersectClipRect(mem, page.left, page.top, page.right, page.bottom);
            match self.tab {
                TAB_INFO => {
                    let hover = match self.hover {
                        Hover::Block(b) => HoverAt::Block(b),
                        Hover::Button(b) => HoverAt::Button(b),
                        _ => HoverAt::None,
                    };
                    let ctx = self.ctx();
                    let flash = self.flash_alpha();
                    let view = rect(page.left, self.info_top(), page.right, page.bottom.max(self.info_top()));
                    info_page::paint(mem, &self.doc, &self.layout, &ctx, &self.pal, &view, self.top, hover, self.found, flash);
                }
                TAB_GLYPHS => {
                    let geo = self.geo();
                    let title = self.doc.title.clone();
                    let toc_sb = self.toc_sb_width();
                    self.gv.paint(mem, canvas, &self.settings, &self.pal, self.dark, self.dpi, &geo, &title, toc_sb);
                    if self.op.is_open() || self.op.animating() {
                        let shown = self.shown_glyph();
                        self.op.nodes = self.settings.glyph_nodes;
                        self.op.fill_on = self.settings.glyph_fill;
                        self.op.fill = self.settings.outline_fill[self.dark as usize];
                        self.op.paint(mem, canvas, &self.pal, self.dpi, self.gv.glyphs.as_mut(), &shown, geo.toolbar.top);
                    }
                }
                TAB_COVERAGE => {
                    let f = self.page_fonts();
                    let st = self.settings.coverage;
                    self.cv.paint(mem, canvas, &f, &self.pal, self.dpi, &st, &self.doc.title, self.gv.glyphs.as_mut());
                }
                TAB_ABOUT => self.paint_message(mem, &page, &trf("AboutText", &[env!("CARGO_PKG_VERSION")]), self.pal.text),
                TAB_SPECIMEN => {
                    let st = self.settings.specimen.clone();
                    self.sv.paint(mem, canvas, &self.pal, self.dark, self.dpi, &st, &c);
                    self.paint_custom_edit(mem, canvas);
                }
                TAB_TYPETESTER => {
                    let st = self.settings.typetester.clone();
                    self.tv.paint(mem, canvas, &self.pal, self.dpi, &st);
                }
                TAB_SETTINGS => {
                    let f = self.settings_fonts();
                    self.stv.paint(mem, canvas, &f, &self.pal, self.dpi, &self.settings.theme, &self.general, &self.settings.specimen, self.edit_field);
                }
                _ => self.paint_message(mem, &page, &tr("NotReady"), self.pal.dim),
            }
            RestoreDC(mem, save);
            if self.tab == TAB_INFO {
                // The line of the fixed header to the right edge (over the scroll bar too).
                if self.layout.header_h > 0 {
                    let it = self.info_top();
                    fill(mem, &rect(page.right, self.bar_h, c.right, it - 1), self.pal.back);
                    fill(mem, &rect(0, it - 1, c.right, it), self.pal.line);
                }
                self.paint_info_bar(mem, canvas);
            }
            self.paint_notice(mem, canvas);
            BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old_bmp);
            DeleteObject(bmp);
            DeleteDC(mem);
        }
    }

    /// The tool bar of the Info tab.
    fn paint_info_bar(&self, dc: HDC, canvas: gdi::Canvas) {
        let c = self.client();
        let bar = rect(0, c.bottom - self.info_bar_h, c.right, c.bottom);
        fill(dc, &bar, self.pal.bar);
        fill(dc, &rect(0, bar.top, c.right, bar.top + 1), self.pal.line);
        let on = [self.settings.info_checks, self.settings.info_tech];
        for (i, key) in ["InfoChecksSwitch", "InfoTechSwitch"].iter().enumerate() {
            let hover = self.hover == Hover::InfoSwitch(i);
            crate::widgets::switch(dc, canvas, self.fonts.ui, &self.pal, self.dpi, &self.info_switches[i], on[i], true, &tr(key), hover);
        }
    }

    fn paint_bar(&self, dc: HDC) {
        let c = self.client();
        let bar = rect(0, 0, c.right, self.bar_h);
        fill(dc, &bar, self.pal.bar);
        fill(dc, &rect(0, self.bar_h - 1, c.right, self.bar_h), self.pal.line);
        let line = scale(2, self.dpi).max(2);
        unsafe {
            let old = SelectObject(dc, self.fonts.ui);
            for (i, r) in self.tab_rects.iter().enumerate() {
                let selected = i == self.tab;
                if !selected && self.hover == Hover::Tab(i) {
                    fill(dc, &rect(r.left, r.top + line, r.right, r.bottom - 1), self.pal.hover);
                }
                if selected {
                    let inset = scale(10, self.dpi);
                    fill(dc, &rect(r.left + inset, r.bottom - line - 1, r.right - inset, r.bottom - 1), self.pal.accent);
                }
                SetTextColor(dc, if selected { self.pal.text } else { self.pal.dim });
                SelectObject(dc, if selected { self.fonts.bold } else { self.fonts.ui });
                draw_text(dc, &tr(TABS[i].1), r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            }
            if let (Some(l), Some(r)) = (&self.face_label_rect, &self.face_rect) {
                SelectObject(dc, self.fonts.ui);
                SetTextColor(dc, self.pal.dim);
                draw_text(dc, &self.face_label(), l, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                // Combo box: current face name and a chevron (Lucide chevron-down).
                let back = if self.hover == Hover::Face { self.pal.hover } else { self.pal.back };
                fill(dc, r, back);
                gdi::frame(dc, r, self.pal.line);
                let btn = scale(24, self.dpi);
                let pad = scale(8, self.dpi);
                SetTextColor(dc, self.pal.text);
                let name = self.face_names.get(self.face).cloned().unwrap_or_default();
                draw_text(dc, &name, &rect(r.left + pad, r.top, r.right - btn, r.bottom), gdi::LINE);
                let ir = rect(r.right - btn, r.top, r.right, r.bottom);
                info_page::icon(dc, crate::icons::CHEVRON_DOWN, &ir, scale(16, self.dpi), self.pal.dim, back);
            }
            SelectObject(dc, old);
        }
    }

    fn paint_message(&self, dc: HDC, page: &RECT, text: &str, color: u32) {
        let pad = scale(24, self.dpi);
        unsafe {
            let old = SelectObject(dc, self.fonts.ui);
            SetTextColor(dc, color);
            let r = rect(page.left + pad, page.top + pad, page.right - pad, page.bottom - pad);
            draw_text(dc, text, &r, gdi::WRAP);
            SelectObject(dc, old);
        }
    }

    // -- input --

    /// Page coordinates of a window point (y includes the scroll).
    /// Info: the top of the scrolling content (under the fixed header with H1).
    fn info_top(&self) -> i32 {
        self.bar_h + if self.layout.header_h > 0 { self.layout.header_h + 1 } else { 0 }
    }

    /// Info: window y to page y; the header (the title) is above the
    /// content, negative, and does not scroll.
    fn page_y(&self, y: i32) -> i32 {
        let top = self.info_top();
        if y < top { y - top } else { y - top + self.top }
    }

    fn hover_at(&self, x: i32, y: i32) -> Hover {
        if y < self.bar_h {
            if let Some(i) = self.tab_rects.iter().position(|r| in_rect(r, x, y)) {
                return Hover::Tab(i);
            }
            if self.face_rect.as_ref().is_some_and(|r| in_rect(r, x, y)) {
                return Hover::Face;
            }
            return Hover::None;
        }
        if self.tab == TAB_INFO {
            if let Some(i) = self.info_switches.iter().position(|r| in_rect(r, x, y)) {
                return Hover::InfoSwitch(i);
            }
        }
        if self.tab != TAB_INFO || !in_rect(&self.page(), x, y) {
            return Hover::None;
        }
        let py = self.page_y(y);
        let Some(b) = info_page::hit(&self.layout, x, py) else { return Hover::None };
        let dc = unsafe { GetDC(self.hwnd) };
        let line_h = unsafe {
            let old = SelectObject(dc, self.fonts.ui);
            let lh = gdi::line_height(dc);
            SelectObject(dc, old);
            lh
        };
        if let Some(r) = info_page::button_rect(&self.layout.blocks[b], &self.layout, self.dpi, line_h) {
            if in_rect(&r, x, py) {
                unsafe { ReleaseDC(self.hwnd, dc) };
                return Hover::Button(b);
            }
        }
        let link = info_page::over_link(&self.layout, &self.doc, b, x, dc, &self.fonts);
        unsafe { ReleaseDC(self.hwnd, dc) };
        let row = matches!(self.layout.blocks[b].kind, info_page::Kind::GridRow { .. });
        if link || row { Hover::Block(b) } else { Hover::None }
    }

    fn is_link(&self, h: Hover) -> bool {
        match h {
            Hover::Block(b) => {
                matches!(self.layout.blocks[b].kind, info_page::Kind::Field { url: true, .. })
                    || info_page::table_target(&self.layout, &self.doc, b).is_some()
            }
            Hover::Button(_) | Hover::InfoSwitch(_) => true,
            _ => false,
        }
    }

    fn stop_flash(&mut self) {
        if self.flash.take().is_some() {
            unsafe { KillTimer(self.hwnd, TIMER_FLASH) };
        }
    }

    fn jump_to_block(&mut self, bi: usize) {
        if bi >= self.layout.blocks.len() {
            return;
        }
        let target_top = (self.layout.blocks[bi].y - scale(16, self.dpi)).max(0);
        self.scroll_to(target_top);
        self.flash = Some((bi, std::time::Instant::now()));
        unsafe { SetTimer(self.hwnd, TIMER_FLASH, 30, None) };
        self.invalidate();
    }

    fn flash_alpha(&self) -> Option<(usize, u8)> {
        let (bi, start) = self.flash?;
        let ms = start.elapsed().as_millis();
        if ms >= FLASH_HOLD_MS + FLASH_FADE_MS {
            return None;
        }
        let a = if ms <= FLASH_HOLD_MS {
            255
        } else {
            let t = (ms - FLASH_HOLD_MS) as f32 / FLASH_FADE_MS as f32;
            let k = (1.0 - t).clamp(0.0, 1.0);
            (k * k * 255.0).round() as u8
        };
        Some((bi, a))
    }

    fn show_notice(&mut self, text: String) {
        self.notice = Some((text, std::time::Instant::now()));
        unsafe { SetTimer(self.hwnd, TIMER_NOTICE, 30, None) };
        self.invalidate();
    }

    /// The note and how much of it shows (1: all, then fading to 0).
    fn notice_alpha(&self) -> Option<(&str, f32)> {
        let (text, start) = self.notice.as_ref()?;
        let ms = start.elapsed().as_millis();
        if ms >= NOTICE_HOLD_MS + NOTICE_FADE_MS {
            return None;
        }
        let a = if ms <= NOTICE_HOLD_MS || !gdi::animations_on() { 1.0 } else { 1.0 - (ms - NOTICE_HOLD_MS) as f32 / NOTICE_FADE_MS as f32 };
        Some((text, a))
    }

    fn stop_notice(&mut self) {
        if self.notice.take().is_some() {
            unsafe { KillTimer(self.hwnd, TIMER_NOTICE) };
            self.invalidate();
        }
    }

    /// The note: a plate under the tab bar, in the middle, an info icon
    /// before the text, a light shadow.
    fn paint_notice(&self, dc: HDC, canvas: gdi::Canvas) {
        let Some((text, alpha)) = self.notice_alpha() else { return };
        let c = self.client();
        let dpi = self.dpi;
        let tw = gdi::with_font(dc, self.fonts.ui, || text_width(dc, text));
        let (pad, icon) = (scale(14, dpi), scale(16, dpi));
        let w = (pad + icon + scale(10, dpi) + tw + pad).min(c.right - scale(40, dpi)).max(scale(120, dpi));
        let h = scale(36, dpi);
        let left = (c.right - w) / 2;
        let top = self.bar_h + scale(12, dpi);
        let r = rect(left, top, left + w, top + h);
        let band = scale(12, dpi);
        let area = rect(r.left - band, r.top - band, r.right + band, r.bottom + band);
        unsafe { GdiFlush() };
        let kept = (alpha < 1.0).then(|| crate::widgets::snapshot(canvas, &area));
        let page = rect(0, 0, c.right, c.bottom);
        let rad = scale(6, dpi) as f32;
        crate::widgets::shadow_round(canvas, &r, rad, band, if self.dark { 70 } else { 18 }, &page);
        let (f, b) = (r.left as f32, r.top as f32);
        canvas.round_rect(f, b, r.right as f32, r.bottom as f32, rad, crate::icons::mix(self.pal.back, self.pal.accent, 110), &page);
        canvas.round_rect(f + 1.0, b + 1.0, r.right as f32 - 1.0, r.bottom as f32 - 1.0, rad - 1.0, crate::icons::mix(self.pal.back, self.pal.accent, 28), &page);
        let ir = rect(r.left + pad, r.top, r.left + pad + icon, r.bottom);
        crate::widgets::icon(canvas, crate::icons::INFO, &ir, icon, self.pal.accent, &page);
        gdi::with_font(dc, self.fonts.ui, || {
            gdi::text_color(dc, self.pal.text);
            draw_text(dc, text, &rect(ir.right + scale(10, dpi), r.top, r.right - pad, r.bottom), gdi::LINE);
        });
        if let Some(kept) = kept {
            unsafe { GdiFlush() };
            crate::widgets::fade_over(canvas, &area, &kept, alpha);
        }
    }

    fn on_timer(&mut self, id: usize) {
        if id == TIMER_NOTICE {
            if self.notice_alpha().is_none() {
                self.stop_notice();
            }
            self.invalidate();
            return;
        }
        if id == TIMER_ANIM {
            let was = self.op.animating();
            let glyphs_was = self.gv.animating();
            let (a, b, c, d) = (self.cv.tick(), self.op.tick(), self.sv.tick(), self.tv.tick());
            let e = self.gv.tick();
            if !a && !b && !c && !d && !e {
                unsafe { KillTimer(self.hwnd, TIMER_ANIM) };
            }
            // The outline panel closed, the side panel slid in: the scroll
            // bars and the filter fields back.
            if (was && !b) || (glyphs_was && !e) {
                self.update_scrollbar();
            }
            self.invalidate();
            return;
        }
        if id != TIMER_FLASH {
            return;
        }
        if self.flash_alpha().is_none() {
            self.stop_flash();
        }
        self.invalidate();
    }

    fn on_mouse_move(&mut self, x: i32, y: i32) {
        if !self.tracking_leave {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            unsafe { TrackMouseEvent(&mut tme) };
            self.tracking_leave = true;
        }
        let h = self.hover_at(x, y);
        if h != self.hover {
            self.hover = h;
            self.invalidate();
        }
        if self.tab == TAB_SPECIMEN {
            let hot = self.custom_button_at(x, y);
            if hot != self.custom_hot {
                self.custom_hot = hot;
                self.invalidate();
            }
            if hot.is_some() {
                self.hide_tip();
                return;
            }
            if self.sv.drag.is_some() {
                if self.sv.drag_to(&mut self.settings.specimen, self.dpi, x) {
                    self.layout_specimen();
                }
                return;
            }
            let h = self.sv.hover_at(self.dpi, x, y);
            if h != self.sv.hover {
                self.sv.hover = h;
                self.invalidate();
            }
            self.show_tip(self.sv.tip());
        }
        if self.tab == TAB_TYPETESTER {
            if self.tv.drag.is_some() {
                if self.tv.drag_to(&mut self.settings.typetester, self.dpi, x, y) {
                    self.layout_typetester();
                }
                return;
            }
            let h = self.tv.hover_at(x, y);
            if h != self.tv.hover {
                self.tv.hover = h;
                self.invalidate();
            }
            self.show_tip(self.tv.tip(&self.settings.typetester));
        }
        if self.tab == TAB_SETTINGS {
            let h = self.stv.hover_at(self.dpi, x, y);
            if h != self.stv.hover {
                self.stv.hover = h;
                self.invalidate();
            }
        }
        if self.tab == TAB_COVERAGE {
            let h = self.cv.hover_at(self.dpi, x, y);
            if h != self.cv.hover {
                self.cv.hover = h;
                self.invalidate();
            }
            self.show_tip(self.cv.tip());
        }
        if self.op.panning() {
            if self.op.pan_to(x, y) {
                self.invalidate();
            }
            return;
        }
        if self.tab == TAB_GLYPHS && self.op.is_open() {
            if self.op.hover_at(x, y) {
                self.invalidate();
            }
            if self.op.covers(x, y) {
                if self.gv.hover != GHover::None {
                    self.gv.hover = GHover::None;
                    self.invalidate();
                }
                self.show_tip(self.op.tip());
                return;
            }
        }
        if self.tab == TAB_GLYPHS {
            if self.gv.slider_drag {
                let v = glyphs_page::slider_value(&self.geo().slider, self.dpi, x);
                if v != self.settings.glyph_cell {
                    self.glyph_setting(|s| s.glyph_cell = v);
                }
                return;
            }
            let gh = self.glyph_hover(x, y);
            if gh != self.gv.hover {
                self.gv.hover = gh;
                self.invalidate();
            }
            self.update_tip(match gh {
                GHover::Toc(si) => Some(si),
                _ => None,
            });
        }
    }

    fn glyph_hover(&self, x: i32, y: i32) -> GHover {
        if y < self.bar_h || self.gv.fonts.is_none() || self.op.covers(x, y) {
            return GHover::None;
        }
        let dc = unsafe { GetDC(self.hwnd) };
        let plaque = self.gv.plaque_h(dc, self.dpi);
        let row_h = self.gv.toc_row_h(dc, self.dpi);
        unsafe { ReleaseDC(self.hwnd, dc) };
        glyphs_page::hover_at(&self.gv, &self.settings, self.dpi, plaque, row_h, self.toc_sb_width(), &self.geo(), x, y)
    }

    /// A click on the Glyphs tab (below the tab bar).
    fn glyph_click(&mut self, x: i32, y: i32) {
        match self.glyph_hover(x, y) {
            GHover::Cell(s, c) => {
                self.gv.sel = self.gv.sections.get(s).and_then(|sec| sec.cells.get(c)).and_then(|cell| match (cell.cp, cell.gid) {
                    (Some(cp), _) => Some(glyphs_page::Sel::Cp(cp)),
                    (None, Some(g)) => Some(glyphs_page::Sel::Gid(g)),
                    _ => None,
                });
                self.invalidate();
            }
            GHover::Ranges => {
                self.gv.toc_top = 0;
                self.hide_tip();
                self.glyph_setting(|s| s.glyph_ranges = !s.glyph_ranges);
            }
            GHover::NotCovered => self.glyph_setting(|s| s.glyph_not_covered = !s.glyph_not_covered),
            GHover::Metrics => {
                self.settings.glyph_metrics = !self.settings.glyph_metrics;
                self.invalidate();
            }
            GHover::Slider => {
                self.gv.slider_drag = true;
                unsafe { SetCapture(self.hwnd) };
                let v = glyphs_page::slider_value(&self.geo().slider, self.dpi, x);
                if v != self.settings.glyph_cell {
                    self.glyph_setting(|s| s.glyph_cell = v);
                }
            }
            GHover::Toc(si) => self.go_to_section(si),
            GHover::PanelBtn => {
                let was = self.geo();
                self.settings.glyph_panel = !self.settings.glyph_panel;
                self.gv.slide_panel(self.settings.glyph_panel, &was);
                self.gv.hover = GHover::None;
                self.hide_tip();
                self.layout_glyphs();
                self.show_selected();
                self.start_anim();
            }
            GHover::TocClear => {
                clear_text(self.toc_edit);
                unsafe { SetFocus(self.toc_edit) };
            }
            GHover::None => {}
        }
    }

    /// The cursor over the outline panel: a hand while Space is held (a
    /// closed hand while moving), else the arrow.
    fn set_outline_cursor(&mut self) {
        let mut pt = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut pt);
            ScreenToClient(self.hwnd, &mut pt);
        }
        if !self.op.panning() && !self.op.over_body(pt.x, pt.y) {
            return;
        }
        let c = if self.op.hand_ready() && (self.op.panning() || self.op.over_body(pt.x, pt.y)) { self.hand_cursor(self.op.panning()) } else { std::ptr::null_mut() };
        unsafe { SetCursor(if c.is_null() { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) } else { c }) };
    }

    /// The hand cursors, made once: the SVG files of [Glyphs] HandCursor
    /// and HandGrabbingCursor (a name in the cursors folder of the plugin or
    /// a full path; Capitaine by default), drawn at the size of the file
    /// times the screen scale, the hot spot in the middle; a file that cannot
    /// be read: Lucide hand and hand-grab (black on a white rim) at the size
    /// of the Windows cursor.
    fn hand_cursor(&mut self, grab: bool) -> HCURSOR {
        let i = grab as usize;
        if self.hands[i].is_null() {
            let name = std::path::PathBuf::from(&self.settings.hand_cursors[i]);
            let path = if name.is_absolute() { Some(name) } else { ini::plugin_dir().map(|d| d.join("cursors").join(name)) };
            let svg = path.and_then(|p| std::fs::read(p).ok());
            let theme = svg.and_then(|doc| crate::color::svg_cursor_image(&doc, self.dpi as f32 / 96.0));
            let (image, size, hot) = theme.unwrap_or_else(|| {
                let size = unsafe { GetSystemMetrics(SM_CXCURSOR) }.clamp(16, 128);
                (crate::icons::cursor_image(if grab { crate::icons::HAND_GRAB } else { crate::icons::HAND }, size, size * 5 / 8, 1.5 * size as f32 / 32.0), size, (size / 2, size / 2))
            });
            self.hands[i] = make_cursor(&image, size, hot);
        }
        self.hands[i]
    }

    fn on_click(&mut self, x: i32, y: i32, double: bool) {
        if self.tab == TAB_COVERAGE && y >= self.bar_h {
            self.coverage_click(x, y, double);
            return;
        }
        if self.tab == TAB_SPECIMEN && y >= self.bar_h {
            if let Some(apply) = self.custom_button_at(x, y) {
                self.end_custom_edit(apply);
                return;
            }
            if self.custom_frame.is_some_and(|f| in_rect(&f, x, y)) && self.sv.page_rect().is_some_and(|p| in_rect(&p, x, y)) {
                return;
            }
            if double && self.custom_edit.is_null() && self.sv.custom_area().is_some_and(|a| in_rect(&a, x, y)) {
                self.start_custom_edit();
                return;
            }
            self.specimen_click(x, y);
            return;
        }
        if self.tab == TAB_TYPETESTER && y >= self.bar_h {
            self.typetester_click(x, y);
            return;
        }
        if self.tab == TAB_SETTINGS && y >= self.bar_h {
            self.settings_click(x, y);
            return;
        }
        if self.tab == TAB_GLYPHS && y >= self.bar_h {
            // Space held: the left button moves the drawing.
            if self.op.pan_start(x, y) {
                unsafe { SetCapture(self.hwnd) };
                self.set_outline_cursor();
                return;
            }
            match self.op.click(x, y) {
                crate::outline_panel::Click::None => {}
                crate::outline_panel::Click::Closed => {
                    self.hide_tip();
                    self.start_anim();
                    self.update_scrollbar();
                    self.invalidate();
                    return;
                }
                crate::outline_panel::Click::Nodes => {
                    self.settings.glyph_nodes = !self.settings.glyph_nodes;
                    self.invalidate();
                    return;
                }
                crate::outline_panel::Click::Fill => {
                    self.settings.glyph_fill = !self.settings.glyph_fill;
                    self.invalidate();
                    return;
                }
                crate::outline_panel::Click::Hand => {
                    self.set_outline_cursor();
                    self.invalidate();
                    return;
                }
                crate::outline_panel::Click::Zoomed => {
                    self.settings.outline_zoom = self.op.zoom_value();
                    self.invalidate();
                    return;
                }
                crate::outline_panel::Click::Prev | crate::outline_panel::Click::Next => {
                    let by = if self.op.click_side() < 0 { -1 } else { 1 };
                    self.outline_step(by);
                    return;
                }
            }
            if self.op.covers(x, y) {
                return;
            }
            // A double click on the preview of the side panel: the outline
            // panel of the glyph shown there.
            if double && self.gv.sel.is_some() && in_rect(&self.geo().preview, x, y) {
                self.open_outline();
                return;
            }
            // A double click on a glyph opens the outline panel.
            let cell = matches!(self.glyph_hover(x, y), GHover::Cell(..));
            self.glyph_click(x, y);
            if double && cell {
                self.open_outline();
            }
            return;
        }
        match self.hover_at(x, y) {
            Hover::Tab(i) => self.set_tab(i),
            Hover::Face => self.face_menu(),
            Hover::InfoSwitch(i) => {
                let s = &mut self.settings;
                if i == 0 { s.info_checks = !s.info_checks } else { s.info_tech = !s.info_tech }
                self.top = 0;
                self.relayout();
            }
            Hover::Button(b) => {
                if let Some(k) = info_page::fold_key(&self.layout.blocks[b]) {
                    self.toggle(k);
                }
            }
            Hover::Block(b) => {
                if let Some(target) = info_page::table_target(&self.layout, &self.doc, b) {
                    self.jump_to_block(target);
                } else if matches!(self.layout.blocks[b].kind, info_page::Kind::Field { url: true, .. }) {
                    let blk = &self.layout.blocks[b];
                    if let font::model::Item::Field(f) = &self.doc.sections[blk.sec].items[blk.item] {
                        open_url(self.hwnd, &f.value);
                    }
                }
            }
            _ => {}
        }
    }

    fn face_menu(&mut self) {
        let Some(r) = self.face_rect else { return };
        let names = self.face_names.clone();
        unsafe {
            let menu = CreatePopupMenu();
            for (i, n) in names.iter().enumerate() {
                let label = wide(&format!("{}  {}", i + 1, n.replace('&', "&&")));
                let flags = MF_STRING | if i == self.face { MF_CHECKED } else { 0 };
                AppendMenuW(menu, flags, CMD_FACE_BASE + i, label.as_ptr());
            }
            // The right edge of the list on the right edge of the combo box.
            let mut pt = POINT { x: r.right, y: r.bottom };
            ClientToScreen(self.hwnd, &mut pt);
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_TOPALIGN, pt.x, pt.y, 0, self.hwnd, std::ptr::null());
            DestroyMenu(menu);
            if cmd as usize >= CMD_FACE_BASE {
                self.set_face(cmd as usize - CMD_FACE_BASE);
            }
        }
    }

    fn context_menu(&mut self, screen: Option<(i32, i32)>) {
        if self.tab == TAB_GLYPHS {
            self.glyph_menu(screen);
            return;
        }
        if self.tab != TAB_INFO {
            return;
        }
        let (sx, sy, cx, cy) = match screen {
            Some((sx, sy)) => {
                let mut pt = POINT { x: sx, y: sy };
                unsafe { ScreenToClient(self.hwnd, &mut pt) };
                (sx, sy, pt.x, pt.y)
            }
            None => {
                let mut pt = POINT { x: scale(16, self.dpi), y: self.bar_h + scale(16, self.dpi) };
                unsafe { ClientToScreen(self.hwnd, &mut pt) };
                (pt.x, pt.y, scale(16, self.dpi), self.bar_h + scale(16, self.dpi))
            }
        };
        let block = if cy >= self.bar_h { info_page::hit(&self.layout, cx, self.page_y(cy)) } else { None };
        let copies = block.map(|b| info_page::copies(&self.layout, &self.doc, b, cx));
        unsafe {
            let menu = CreatePopupMenu();
            let add = |id: usize, key: &str, on: bool| {
                let t = wide(&tr(key));
                AppendMenuW(menu, MF_STRING | if on { 0 } else { MF_GRAYED }, id, t.as_ptr());
            };
            let c = copies.as_ref();
            add(CMD_COPY_VALUE, "CopyValue", c.is_some_and(|c| c.value.is_some()));
            add(CMD_COPY_ROW, "CopyRow", c.is_some_and(|c| c.row.is_some()));
            add(CMD_COPY_SUBSECTION, "CopySubsection", c.is_some_and(|c| c.subsection.is_some()));
            add(CMD_COPY_SECTION, "CopySection", c.is_some());
            add(CMD_COPY_ALL, "CopyAll", true);
            if c.is_some_and(|c| c.url.is_some()) {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                add(CMD_OPEN_LINK, "OpenLink", true);
            }
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, sx, sy, 0, self.hwnd, std::ptr::null());
            DestroyMenu(menu);
            let text = match cmd as usize {
                CMD_COPY_VALUE => c.and_then(|c| c.value.clone()),
                CMD_COPY_ROW => c.and_then(|c| c.row.clone()),
                CMD_COPY_SECTION => c.map(|c| c.section.clone()),
                CMD_COPY_SUBSECTION => c.and_then(|c| c.subsection.clone()),
                CMD_COPY_ALL => Some(self.info_text()),
                CMD_OPEN_LINK => {
                    if let Some(u) = c.and_then(|c| c.url.clone()) {
                        open_url(self.hwnd, &u);
                    }
                    None
                }
                _ => None,
            };
            if let Some(t) = text {
                gdi::set_clipboard(self.hwnd, &t);
            }
        }
    }

    /// Names and codes of the selected glyph, as the side panel shows them:
    /// "Copyright Sign", "U+00A9", "&copy;", "copyright", "169".
    fn glyph_copies(&self) -> Vec<String> {
        let u = crate::unicode::ucd();
        let gl = self.gv.glyphs.as_ref();
        let name_of = |g: u32| gl.and_then(|gl| gl.glyph_name(g));
        let mut out: Vec<String> = Vec::new();
        match self.gv.sel {
            Some(glyphs_page::Sel::Cp(c)) => {
                out.extend(u.title_name(c));
                out.push(format!("U+{c:04X}"));
                out.push(u.html(c));
                out.extend(gl.and_then(|g| g.gid(c)).and_then(name_of));
                out.push(c.to_string());
            }
            Some(glyphs_page::Sel::Gid(g)) => out.extend(name_of(g)),
            None => {}
        }
        let mut seen = Vec::new();
        out.retain(|t| !t.trim().is_empty() && !seen.contains(t) && {
            seen.push(t.clone());
            true
        });
        out
    }

    /// Right click in the Glyphs tab: on a cell (it is selected first) the
    /// whole menu; on the names and codes of the side panel the copies of
    /// them; on the preview of the side panel the SVG and picture commands.
    fn glyph_menu(&mut self, screen: Option<(i32, i32)>) {
        let (sx, sy, copies, files) = match screen {
            Some((sx, sy)) => {
                let mut pt = POINT { x: sx, y: sy };
                unsafe { ScreenToClient(self.hwnd, &mut pt) };
                let (cx, cy) = (pt.x, pt.y);
                let g = self.geo();
                let names = rect(g.panel.left + 1, g.preview.bottom, g.panel.right, g.info_bottom);
                let free = !self.op.covers(cx, cy);
                // The drawing of the outline panel: the SVG and picture commands.
                if self.outline_covers() {
                    if !self.op.over_body(cx, cy) {
                        return;
                    }
                    (sx, sy, false, true)
                } else {
                    match self.glyph_hover(cx, cy) {
                        GHover::Cell(..) => {
                            self.glyph_click(cx, cy);
                            unsafe { UpdateWindow(self.hwnd) };
                            (sx, sy, true, true)
                        }
                        GHover::None if free && gdi::in_rect(&names, cx, cy) => (sx, sy, true, false),
                        GHover::None if free && gdi::in_rect(&g.preview, cx, cy) => (sx, sy, false, true),
                        _ => return,
                    }
                }
            }
            // The menu key: the whole menu at the names of the side panel;
            // over the outline panel the SVG and picture commands in the
            // middle of its drawing.
            None => {
                if self.outline_covers() {
                    let Some(d) = self.op.drawing() else { return };
                    let mut pt = POINT { x: (d.left + d.right) / 2, y: (d.top + d.bottom) / 2 };
                    unsafe { ClientToScreen(self.hwnd, &mut pt) };
                    (pt.x, pt.y, false, true)
                } else {
                    let g = self.geo();
                    let mut pt = POINT { x: g.panel.left + scale(14, self.dpi), y: g.preview.bottom + scale(20, self.dpi) };
                    unsafe { ClientToScreen(self.hwnd, &mut pt) };
                    (pt.x, pt.y, true, true)
                }
            }
        };
        if self.gv.sel.is_none() {
            return;
        }
        enum Act {
            Copy(String),
            CopySvg,
            SaveSvg,
            SavePng,
        }
        let gid = self.shown_glyph().gid;
        // The SVG of the glyph, if it has a vector drawing.
        let svg = if files { gid.and_then(|g| self.gv.glyphs.as_mut().and_then(|gl| gl.glyph_svg(g))) } else { None };
        let mut acts: Vec<Option<Act>> = Vec::new();
        let mut items = Vec::new();
        if copies {
            for t in self.glyph_copies() {
                items.push(popup_menu::Item::new(crate::icons::CLIPBOARD_COPY, t.clone()));
                acts.push(Some(Act::Copy(t)));
            }
        }
        if files {
            if !items.is_empty() {
                items.push(popup_menu::Item::separator());
                acts.push(None);
            }
            items.push(popup_menu::Item::new(crate::icons::CLIPBOARD_COPY, tr("CopySvg")).enabled(svg.is_some()));
            acts.push(Some(Act::CopySvg));
            items.push(popup_menu::Item::separator());
            acts.push(None);
            items.push(popup_menu::Item::new(crate::icons::SAVE, tr("SaveSvg")).enabled(svg.is_some()));
            acts.push(Some(Act::SaveSvg));
            items.push(popup_menu::Item::new(crate::icons::SAVE, trf("SavePng", &[&self.settings.picture_size.to_string()])).enabled(gid.is_some()));
            acts.push(Some(Act::SavePng));
        }
        if !items.iter().any(|i| i.enabled) {
            return;
        }
        let pt = POINT { x: sx, y: sy };
        let chosen = match popup_menu::show(self.hwnd, pt, items.iter().map(|i| popup_menu::Item { icon: i.icon, text: i.text.clone(), enabled: i.enabled, separator: i.separator }).collect(), &self.pal, self.dark, self.fonts.ui, self.dpi) {
            Ok(c) => c,
            // No window of our own: the menu of Windows, without icons.
            Err(()) => unsafe {
                let menu = CreatePopupMenu();
                for (i, it) in items.iter().enumerate() {
                    if it.separator {
                        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                    } else {
                        let w = wide(&it.text.replace('&', "&&"));
                        AppendMenuW(menu, MF_STRING | if it.enabled { 0 } else { MF_GRAYED }, i + 1, w.as_ptr());
                    }
                }
                let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, sx, sy, 0, self.hwnd, std::ptr::null());
                DestroyMenu(menu);
                (cmd as usize).checked_sub(1)
            },
        };
        // Space let go while the menu was open (the menu took the key).
        if self.op.space && unsafe { GetKeyState(VK_SPACE as i32) } >= 0 && self.op.space_up() {
            unsafe { ReleaseCapture() };
        }
        self.invalidate();
        let Some(act) = chosen.and_then(|i| acts.get_mut(i)).and_then(Option::take) else { return };
        match act {
            Act::Copy(t) => gdi::set_clipboard(self.hwnd, &t),
            Act::CopySvg => {
                if let Some(s) = &svg {
                    gdi::set_clipboard(self.hwnd, s);
                }
            }
            Act::SaveSvg => {
                if let Some(s) = &svg {
                    self.save_glyph_file("svg", s.as_bytes());
                }
            }
            Act::SavePng => {
                let size = self.settings.picture_size;
                let png = gid.and_then(|g| self.gv.glyphs.as_mut().and_then(|gl| gl.glyph_png(g, size)));
                self.invalidate();
                match png {
                    Some(p) => self.save_glyph_file("png", &p),
                    None => self.message(&trf("SaveFailed", &[&tr("NoPicture")])),
                }
            }
        }
    }

    /// The name offered for a saved glyph: "<font file> U+00A9" or
    /// "<font file> <glyph name>" (characters Windows forbids in names: "_").
    fn glyph_file_name(&self) -> String {
        let stem = self.file.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let what = match self.gv.sel {
            Some(glyphs_page::Sel::Cp(c)) => format!("U+{c:04X}"),
            Some(glyphs_page::Sel::Gid(g)) => self.gv.glyphs.as_ref().and_then(|gl| gl.glyph_name(g)).unwrap_or_else(|| format!("glyph{g}")),
            None => String::new(),
        };
        let name = format!("{stem} {what}").trim().to_string();
        name.chars().map(|c| if "<>:\"/\\|?*".contains(c) || (c as u32) < 32 { '_' } else { c }).collect()
    }

    /// Ask where to save (the Save As dialog of Windows) and write `data`.
    fn save_glyph_file(&mut self, ext: &str, data: &[u8]) {
        use windows_sys::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_EXPLORER, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW};
        let kind = tr(if ext == "svg" { "SvgFiles" } else { "PngFiles" });
        // "SVG image (*.svg)\0*.svg\0\0"
        let mut filter: Vec<u16> = format!("{kind} (*.{ext})").encode_utf16().collect();
        filter.push(0);
        filter.extend(format!("*.{ext}").encode_utf16());
        filter.extend([0, 0]);
        let mut buf = vec![0u16; 1024];
        let name: Vec<u16> = format!("{}.{ext}", self.glyph_file_name()).encode_utf16().take(1000).collect();
        buf[..name.len()].copy_from_slice(&name);
        let def_ext = wide(ext);
        let title = wide(&if ext == "svg" { tr("SaveSvg") } else { trf("SavePng", &[&self.settings.picture_size.to_string()]) });
        let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = self.hwnd;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrDefExt = def_ext.as_ptr();
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
        if unsafe { GetSaveFileNameW(&mut ofn) } == 0 {
            return;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let path = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len]));
        if let Err(e) = std::fs::write(&path, data) {
            dlog!("save {} failed: {e}", path.display());
            self.message(&trf("SaveFailed", &[&e.to_string()]));
        }
    }

    /// A message box over the plugin window.
    fn message(&self, text: &str) {
        let (t, c) = (wide(text), wide("FontLister"));
        unsafe { MessageBoxW(self.hwnd, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONWARNING) };
    }

    fn on_key(&mut self, vk: u16) {
        if self.tab == TAB_COVERAGE {
            self.coverage_key(vk);
            return;
        }
        // The outline panel: Left and Right, the previous and the next glyph.
        if self.tab == TAB_GLYPHS && self.op.is_open() {
            match vk {
                VK_LEFT => self.outline_step(-1),
                VK_RIGHT => self.outline_step(1),
                _ => {}
            }
            return;
        }
        if self.tab == TAB_GLYPHS {
            let cols = self.gv.cols;
            let rows_page = (self.view_h() / scale(self.settings.glyph_cell * 3 / 2, self.dpi).max(1)).max(1);
            let moved = match vk {
                VK_LEFT => self.gv.step(-1, 0),
                VK_RIGHT => self.gv.step(1, 0),
                VK_UP => self.gv.step(0, -1),
                VK_DOWN => self.gv.step(0, 1),
                VK_PRIOR => self.gv.step(-cols * rows_page, 0),
                VK_NEXT => self.gv.step(cols * rows_page, 0),
                VK_HOME => self.gv.step(i32::MIN / 2, 0),
                VK_END => self.gv.step(i32::MAX / 2, 0),
                _ => false,
            };
            if moved {
                self.show_selected();
            }
            return;
        }
        if !matches!(self.tab, TAB_INFO | TAB_SPECIMEN | TAB_TYPETESTER | TAB_SETTINGS) {
            return;
        }
        let page_h = self.view_h();
        let step = self.line_step();
        let top = self.scroll_view().map_or(0, |v| v.2);
        match vk {
            VK_UP => self.scroll_to(top - step),
            VK_DOWN => self.scroll_to(top + step),
            VK_PRIOR => self.scroll_to(top - page_h + step),
            VK_NEXT => self.scroll_to(top + page_h - step),
            VK_HOME => self.scroll_to(0),
            VK_END => self.scroll_to(i32::MAX / 2),
            _ => {}
        }
    }

    fn on_scroll(&mut self, code: i32) {
        let page_h = self.view_h();
        let step = self.line_step();
        let cur = self.scroll_view().map(|v| v.2).unwrap_or(0);
        let top = match code as u32 {
            x if x == SB_LINEUP as u32 => cur - step,
            x if x == SB_LINEDOWN as u32 => cur + step,
            x if x == SB_PAGEUP as u32 => cur - page_h,
            x if x == SB_PAGEDOWN as u32 => cur + page_h,
            x if x == SB_TOP as u32 => 0,
            x if x == SB_BOTTOM as u32 => i32::MAX / 2,
            x if x == SB_THUMBTRACK as u32 || x == SB_THUMBPOSITION as u32 => {
                let mut si = SCROLLINFO {
                    cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_TRACKPOS,
                    nMin: 0,
                    nMax: 0,
                    nPage: 0,
                    nPos: 0,
                    nTrackPos: 0,
                };
                unsafe { GetScrollInfo(self.vbar, SB_CTL, &mut si) };
                si.nTrackPos
            }
            _ => return,
        };
        self.scroll_to(top);
    }

    fn on_toc_scroll(&mut self, code: i32) {
        let toc = self.geo().toc_list;
        let page_h = (toc.bottom - toc.top - 2).max(1);
        let step = self.line_step();
        let cur = self.gv.toc_top;
        let top = match code as u32 {
            x if x == SB_LINEUP as u32 => cur - step,
            x if x == SB_LINEDOWN as u32 => cur + step,
            x if x == SB_PAGEUP as u32 => cur - page_h,
            x if x == SB_PAGEDOWN as u32 => cur + page_h,
            x if x == SB_TOP as u32 => 0,
            x if x == SB_BOTTOM as u32 => i32::MAX / 2,
            x if x == SB_THUMBTRACK as u32 || x == SB_THUMBPOSITION as u32 => {
                let mut si = SCROLLINFO {
                    cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_TRACKPOS,
                    nMin: 0,
                    nMax: 0,
                    nPage: 0,
                    nPos: 0,
                    nTrackPos: 0,
                };
                unsafe { GetScrollInfo(self.toc_bar, SB_CTL, &mut si) };
                si.nTrackPos
            }
            _ => return,
        };
        self.scroll_toc_to(top);
    }

    /// Mouse wheel. Glyphs tab: Ctrl+wheel changes Cell Size by 4, the wheel
    /// over the Cell Size slider by 1. Ctrl+wheel does nothing on other tabs.
    fn on_wheel(&mut self, delta: i32, ctrl: bool) {
        if !matches!(self.tab, TAB_INFO | TAB_GLYPHS | TAB_COVERAGE | TAB_SPECIMEN | TAB_TYPETESTER | TAB_SETTINGS) {
            return;
        }
        if ctrl && !matches!(self.tab, TAB_GLYPHS | TAB_SPECIMEN | TAB_TYPETESTER) {
            return;
        }
        self.wheel_rest += delta;
        let notches = self.wheel_rest / 120;
        self.wheel_rest %= 120;
        if notches != 0 {
            let mut pt = POINT { x: 0, y: 0 };
            unsafe {
                GetCursorPos(&mut pt);
                ScreenToClient(self.hwnd, &mut pt);
            }
            if self.tab == TAB_SPECIMEN {
                // Ctrl+wheel: the size of the text under the mouse; the wheel
                // over a slider: its value.
                if ctrl {
                    self.specimen_zoom(Some(notches * 2), pt.y);
                    return;
                }
                if let Some(i) = self.sv.slider_at(pt.x, pt.y) {
                    if self.sv.wheel_slider(&mut self.settings.specimen, i, notches) {
                        self.layout_specimen();
                    }
                    return;
                }
            }
            if self.tab == TAB_TYPETESTER {
                // Ctrl+wheel: the text size; the wheel over a slider: its
                // value; over the panel: the panel scrolls.
                if ctrl {
                    self.typetester_zoom(Some(notches * 2));
                    return;
                }
                match self.tv.wheel(&mut self.settings.typetester, pt.x, pt.y, notches, self.dpi) {
                    Some(true) => {
                        self.layout_typetester();
                        return;
                    }
                    Some(false) => {
                        self.invalidate();
                        return;
                    }
                    None => {}
                }
            }
            // The outline panel: Ctrl+wheel zooms at the mouse; the page
            // under it does not scroll.
            if self.tab == TAB_GLYPHS && self.op.is_open() {
                if ctrl {
                    self.op.zoom(Some(notches), Some((pt.x, pt.y)));
                    self.settings.outline_zoom = self.op.zoom_value();
                    self.invalidate();
                }
                return;
            }
            if self.tab == TAB_GLYPHS {
                let over_slider = in_rect(&self.geo().slider, pt.x, pt.y);
                if ctrl || over_slider {
                    let step = if ctrl { 4 } else { 1 };
                    let v = (self.settings.glyph_cell + notches * step).clamp(crate::config::GLYPH_CELL_MIN, crate::config::GLYPH_CELL_MAX);
                    if v != self.settings.glyph_cell {
                        self.glyph_setting(|s| s.glyph_cell = v);
                    }
                    return;
                }
            }
            if self.tab == TAB_GLYPHS && self.settings.glyph_ranges {
                if in_rect(&self.geo().toc, pt.x, pt.y) {
                    self.scroll_toc_to(self.gv.toc_top - notches * self.line_step() * 2);
                    return;
                }
            }
            let cur = self.scroll_view().map(|v| v.2).unwrap_or(0);
            self.scroll_to(cur - notches * self.line_step() * 2);
        }
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.delete_fonts();
        self.gv.delete_fonts();
        self.cv.delete_fonts();
        self.sv.delete_fonts();
        self.tv.delete_fonts();
        self.op.delete_fonts();
        for c in self.hands {
            if !c.is_null() {
                unsafe { DestroyCursor(c) };
            }
        }
        if !self.edit_brush.is_null() {
            unsafe { DeleteObject(self.edit_brush) };
        }
        if !self.tip.is_null() {
            unsafe { DestroyWindow(self.tip) };
        }
    }
}

fn window_text(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) }.max(0) as usize;
    let mut buf = vec![0u16; len + 1];
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n.min(len)])
}

/// Empty an EDIT control (it reports EN_CHANGE).
fn clear_text(hwnd: HWND) {
    let empty = [0u16; 1];
    unsafe { SetWindowTextW(hwnd, empty.as_ptr()) };
}

/// The one tool of the tooltip: tracked, placed by the viewer.
fn tool_info(hwnd: HWND, text: *mut u16) -> TTTOOLINFOW {
    let mut ti: TTTOOLINFOW = unsafe { std::mem::zeroed() };
    ti.cbSize = std::mem::size_of::<TTTOOLINFOW>() as u32;
    ti.uFlags = TTF_TRACK | TTF_ABSOLUTE;
    ti.hwnd = hwnd;
    ti.uId = 1;
    ti.lpszText = text;
    ti
}

/// The TOC filter field: all keys are its own (Lister keys do not fire while
/// typing); Esc clears it (empty: back to the window), Enter goes to the
/// first range found.
/// The Custom Text editor: all keys are its own (Tab types a tab); Ctrl+Enter
/// applies, Esc cancels (the window does both).
unsafe extern "system" fn custom_edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let ctrl = unsafe { GetKeyState(VK_CONTROL as i32) } < 0;
    match msg {
        WM_GETDLGCODE => (DLGC_WANTALLKEYS | DLGC_WANTCHARS | DLGC_WANTTAB | DLGC_HASSETSEL) as LRESULT,
        // The viewer: the parent of the holder.
        WM_KEYDOWN if wparam as u16 == VK_RETURN && ctrl => {
            unsafe { PostMessageW(GetParent(GetParent(hwnd)), WM_CUSTOM_APPLY, 0, 0) };
            0
        }
        WM_KEYDOWN if wparam as u16 == VK_ESCAPE => {
            unsafe { PostMessageW(GetParent(GetParent(hwnd)), WM_CUSTOM_CANCEL, 0, 0) };
            0
        }
        // Ctrl+Enter types a line feed (0x0A); Esc beeps: neither.
        WM_CHAR if wparam == 0x0A || wparam == 0x1B => 0,
        // Ctrl+A: all the text (old EDIT controls do not).
        WM_CHAR if wparam == 0x01 => {
            unsafe { SendMessageW(hwnd, windows_sys::Win32::UI::Controls::EM_SETSEL, 0, -1) };
            0
        }
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}

/// The holder of the Custom Text editor: the colours of the editor and its
/// notifications come from the viewer; the wheel scrolls the page.
unsafe extern "system" fn custom_clip_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match msg {
        WM_CTLCOLOREDIT | WM_COMMAND | WM_MOUSEWHEEL => unsafe { SendMessageW(GetParent(hwnd), msg, wparam, lparam) },
        WM_ERASEBKGND => 1,
        // A static control lets the mouse through; this one holds the editor.
        WM_NCHITTEST => HTCLIENT as LRESULT,
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}

/// The colour code editor: Enter keeps the code, Esc drops it, leaving it
/// (another click) keeps it.
unsafe extern "system" fn field_edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match msg {
        WM_GETDLGCODE => (DLGC_WANTALLKEYS | DLGC_WANTCHARS | DLGC_HASSETSEL) as LRESULT,
        WM_KEYDOWN if wparam as u16 == VK_RETURN => {
            unsafe { PostMessageW(GetParent(hwnd), WM_FIELD_APPLY, hwnd as WPARAM, 0) };
            0
        }
        WM_KEYDOWN if wparam as u16 == VK_ESCAPE => {
            unsafe { PostMessageW(GetParent(hwnd), WM_FIELD_CANCEL, hwnd as WPARAM, 0) };
            0
        }
        WM_KILLFOCUS => {
            unsafe { PostMessageW(GetParent(hwnd), WM_FIELD_APPLY, hwnd as WPARAM, 0) };
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        // Enter and Esc beep in a one-line EDIT: neither.
        WM_CHAR if wparam == 0x0D || wparam == 0x1B => 0,
        WM_CHAR if wparam == 0x01 => {
            unsafe { SendMessageW(hwnd, windows_sys::Win32::UI::Controls::EM_SETSEL, 0, -1) };
            0
        }
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn toc_edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match msg {
        WM_GETDLGCODE => (DLGC_WANTALLKEYS | DLGC_WANTCHARS | DLGC_HASSETSEL) as LRESULT,
        WM_KEYDOWN if wparam as u16 == VK_ESCAPE => {
            let parent = unsafe { GetParent(hwnd) };
            if unsafe { GetWindowTextLengthW(hwnd) } > 0 {
                clear_text(hwnd);
            } else {
                unsafe { SetFocus(parent) };
            }
            0
        }
        WM_KEYDOWN if wparam as u16 == VK_RETURN => {
            unsafe { PostMessageW(GetParent(hwnd), WM_TOC_ENTER, 0, 0) };
            0
        }
        // No beep for Enter and Esc.
        WM_CHAR if wparam == 0x0D || wparam == 0x1B => 0,
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}

fn safe_url(url: &str) -> bool {
    let l = url.to_ascii_lowercase();
    (l.starts_with("http://") || l.starts_with("https://")) && !url.contains(['"', '\'', '<', '>', ' '])
}

fn open_url(hwnd: HWND, url: &str) {
    if !safe_url(url) {
        return;
    }
    let op = wide("open");
    let u = wide(url);
    unsafe { ShellExecuteW(hwnd, op.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// Ctrl is held (Ctrl+click: a slider back to its factory value).
fn ctrl_down() -> bool {
    unsafe { GetKeyState(VK_CONTROL as i32) < 0 }
}

/// A cursor from a picture of `size`×`size` pixels (0xAARRGGBB, straight
/// alpha), the hot spot at (`hot`, `hot`).
fn make_cursor(image: &[u32], size: i32, hot: (i32, i32)) -> HCURSOR {
    if image.len() != (size * size) as usize {
        return std::ptr::null_mut();
    }
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = size;
        bi.bmiHeader.biHeight = -size;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let dc = GetDC(std::ptr::null_mut());
        let color = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        ReleaseDC(std::ptr::null_mut(), dc);
        if color.is_null() || bits.is_null() {
            return std::ptr::null_mut();
        }
        std::slice::from_raw_parts_mut(bits as *mut u32, image.len()).copy_from_slice(&image);
        // The mask: 1 (the screen kept, the picture mixed over it) wherever
        // the picture is not opaque; 0 would mix it over black.
        let stride = ((size + 15) / 16 * 2) as usize;
        let mut mask_bits = vec![0u8; stride * size as usize];
        for (i, p) in image.iter().enumerate() {
            if p >> 24 < 255 {
                let (x, y) = (i % size as usize, i / size as usize);
                mask_bits[y * stride + x / 8] |= 0x80 >> (x % 8);
            }
        }
        let mask = CreateBitmap(size, size, 1, 1, mask_bits.as_ptr() as *const core::ffi::c_void);
        let info = ICONINFO { fIcon: 0, xHotspot: hot.0.clamp(0, size - 1) as u32, yHotspot: hot.1.clamp(0, size - 1) as u32, hbmMask: mask, hbmColor: color };
        let c = CreateIconIndirect(&info);
        DeleteObject(color);
        DeleteObject(mask);
        c
    }
}

fn lparam_xy(lparam: LPARAM) -> (i32, i32) {
    ((lparam & 0xFFFF) as u16 as i16 as i32, ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(hwnd, msg, wparam, lparam)));
    match r {
        Ok(Some(v)) => v,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn handle(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    match msg {
        WM_ERASEBKGND => Some(1),
        // Arrows only: character keys (N, P, …) stay with Lister.
        WM_GETDLGCODE => Some(DLGC_WANTARROWS as LRESULT),
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            let dc = unsafe { BeginPaint(hwnd, &mut ps) };
            if let Some(v) = viewer_of(hwnd) {
                v.paint(dc);
            }
            unsafe { EndPaint(hwnd, &ps) };
            Some(0)
        }
        WM_SIZE => {
            if let Some(v) = viewer_of(hwnd) {
                v.relayout();
            }
            Some(0)
        }
        WM_VSCROLL => {
            let v = viewer_of(hwnd)?;
            let code = (wparam & 0xFFFF) as i32;
            if lparam as HWND == v.toc_bar {
                v.on_toc_scroll(code);
            } else {
                v.on_scroll(code);
            }
            Some(0)
        }
        WM_HSCROLL => {
            let v = viewer_of(hwnd)?;
            if lparam as HWND == v.hbar {
                v.on_hscroll((wparam & 0xFFFF) as i32);
            }
            Some(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i32;
            let v = viewer_of(hwnd)?;
            // Shift+wheel: Settings scroll sideways in a narrow window.
            if v.tab == TAB_SETTINGS && wparam & 0x0004 != 0 && v.stv.hbar().is_some() {
                v.scroll_left_to(v.stv.left - delta * v.line_step() * 2 / 120);
                return Some(0);
            }
            v.on_wheel(delta, wparam & MK_CONTROL_FLAG != 0);
            Some(0)
        }
        // The tilt wheel and touch pads: sideways.
        WM_MOUSEHWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i32;
            let v = viewer_of(hwnd)?;
            if v.tab == TAB_SETTINGS && v.stv.hbar().is_some() {
                v.scroll_left_to(v.stv.left + delta * v.line_step() * 2 / 120);
            }
            Some(0)
        }
        WM_COMMAND => {
            let v = viewer_of(hwnd)?;
            if ((wparam >> 16) & 0xFFFF) as u32 != EN_CHANGE {
                return None;
            }
            match wparam & 0xFFFF {
                ID_TOC_FILTER => v.on_toc_filter(),
                ID_COV_FILTER => v.on_cov_filter(),
                _ => return None,
            }
            Some(0)
        }
        WM_CTLCOLOREDIT => {
            let v = viewer_of(hwnd)?;
            if ![v.toc_edit, v.cov_edit, v.custom_edit, v.field_edit].contains(&(lparam as HWND)) {
                return None;
            }
            let dc = wparam as HDC;
            unsafe {
                SetTextColor(dc, v.pal.text);
                SetBkColor(dc, v.pal.back);
            }
            Some(v.edit_brush() as LRESULT)
        }
        WM_TOC_ENTER => {
            viewer_of(hwnd)?.toc_enter();
            Some(0)
        }
        WM_CUSTOM_APPLY | WM_CUSTOM_CANCEL => {
            viewer_of(hwnd)?.end_custom_edit(msg == WM_CUSTOM_APPLY);
            Some(0)
        }
        WM_FIELD_APPLY | WM_FIELD_CANCEL => {
            // Only for the editor that sent it (a later one may be open).
            let v = viewer_of(hwnd)?;
            if wparam as HWND == v.field_edit {
                v.end_field_edit(msg == WM_FIELD_APPLY);
            }
            Some(0)
        }
        WM_KEYDOWN => {
            viewer_of(hwnd)?.on_key(wparam as u16);
            Some(0)
        }
        // The second press of a double click: a click like any other, except
        // on a language of the Coverage tab.
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            unsafe { SetFocus(hwnd) };
            let (x, y) = lparam_xy(lparam);
            viewer_of(hwnd)?.on_click(x, y, msg == WM_LBUTTONDBLCLK);
            Some(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = lparam_xy(lparam);
            viewer_of(hwnd)?.on_mouse_move(x, y);
            Some(0)
        }
        WM_MOUSELEAVE_MSG => {
            let v = viewer_of(hwnd)?;
            v.tracking_leave = false;
            let mut dirty = false;
            if v.hover != Hover::None {
                v.hover = Hover::None;
                dirty = true;
            }
            if v.gv.hover != GHover::None {
                v.gv.hover = GHover::None;
                dirty = true;
            }
            if v.op.hover_at(-1, -1) {
                dirty = true;
            }
            if v.cv.hover != coverage_page::Hover::None {
                v.cv.hover = coverage_page::Hover::None;
                dirty = true;
            }
            if v.sv.hover != specimen_page::Hover::None && v.sv.drag.is_none() {
                v.sv.hover = specimen_page::Hover::None;
                dirty = true;
            }
            if v.tv.hover != typetester_page::Hover::None && v.tv.drag.is_none() {
                v.tv.hover = typetester_page::Hover::None;
                dirty = true;
            }
            v.hide_tip();
            if dirty {
                v.invalidate();
            }
            Some(0)
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as u32 != HTCLIENT {
                return None;
            }
            let v = viewer_of(hwnd)?;
            let mut pt = POINT { x: 0, y: 0 };
            unsafe {
                GetCursorPos(&mut pt);
                ScreenToClient(hwnd, &mut pt);
            }
            // Space held over the outline drawing: the hand that moves it.
            if v.tab == TAB_SPECIMEN && v.custom_button_at(pt.x, pt.y).is_some() {
                unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND)) };
                return Some(1);
            }
            if v.tab == TAB_GLYPHS && v.op.hand_ready() && v.op.over_body(pt.x, pt.y) {
                v.set_outline_cursor();
                return Some(1);
            }
            if v.tab == TAB_GLYPHS && v.op.is_open() && v.op.is_button() {
                unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND)) };
                return Some(1);
            }
            let h = v.hover_at(pt.x, pt.y);
            let hand = v.is_link(h)
                || (v.tab == TAB_COVERAGE && pt.y >= v.bar_h && v.cv.is_button())
                || (v.tab == TAB_SPECIMEN && pt.y >= v.bar_h && v.sv.is_button())
                || (v.tab == TAB_TYPETESTER && pt.y >= v.bar_h && v.tv.is_button())
                || (v.tab == TAB_SETTINGS && pt.y >= v.bar_h && v.stv.is_button())
                || (v.tab == TAB_GLYPHS
                    && matches!(v.glyph_hover(pt.x, pt.y), GHover::Toc(_) | GHover::TocClear | GHover::Ranges | GHover::NotCovered | GHover::Metrics | GHover::PanelBtn));
            let cursor = if hand { IDC_HAND } else { IDC_ARROW };
            unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), cursor)) };
            Some(1)
        }
        WM_CONTEXTMENU => {
            let screen = if lparam == -1 { None } else { Some(lparam_xy(lparam)) };
            viewer_of(hwnd)?.context_menu(screen);
            Some(0)
        }
        WM_LBUTTONUP => {
            let v = viewer_of(hwnd)?;
            if v.gv.slider_drag {
                v.gv.slider_drag = false;
                unsafe { ReleaseCapture() };
                v.invalidate();
            }
            if v.sv.drag.take().is_some() {
                unsafe { ReleaseCapture() };
                v.invalidate();
            }
            if v.tv.drag.take().is_some() {
                unsafe { ReleaseCapture() };
                v.invalidate();
            }
            if v.op.pan_end() {
                unsafe { ReleaseCapture() };
                v.set_outline_cursor();
                v.invalidate();
            }
            Some(0)
        }
        WM_TIMER => {
            viewer_of(hwnd)?.on_timer(wparam);
            Some(0)
        }
        WM_DESTROY => {
            if let Some(v) = viewer_of(hwnd) {
                v.stop_flash();
                v.save_settings();
                // One write of FontLister.ini per window: all changes stay in
                // memory until the window closes.
                v.store.flush();
            }
            None
        }
        WM_NCDESTROY => {
            let p = unsafe { get_ptr(hwnd) };
            if !p.is_null() {
                unsafe {
                    set_ptr(hwnd, std::ptr::null_mut());
                    drop(Box::from_raw(p));
                }
            }
            None
        }
        _ => None,
    }
}
