//! Windows side of the settings: find wincmd.ini and FontLister.ini, read and write keys.
//! FontLister.ini is read and written in UTF-8 by our own code (inifile.rs);
//! wincmd.ini (a Total Commander file) is read with the Windows ini functions.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE,
    GetFileAttributesW, INVALID_FILE_ATTRIBUTES, OPEN_EXISTING,
};
use windows_sys::Win32::System::Environment::{ExpandEnvironmentStringsW, GetEnvironmentVariableW};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
    GetModuleHandleExW,
};
use windows_sys::Win32::System::WindowsProgramming::GetPrivateProfileStringW;

use crate::config::Settings;
use crate::inifile::{self, IniFile};
use crate::paths;
use crate::wide::{ansi_to_string, from_wide, wide, wide_path};

pub const PLUGIN_INI_NAME: &str = "FontLister.ini";

/// DefaultIniName from ListSetDefaultParams (normally lsplugin.ini); used only to
/// find wincmd.ini when %COMMANDER_INI% is not set.
static DEFAULT_INI: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn set_default_ini(path: Option<PathBuf>) {
    if let Ok(mut g) = DEFAULT_INI.lock() {
        *g = path;
    }
}

fn default_ini() -> Option<PathBuf> {
    DEFAULT_INI.lock().ok().and_then(|g| g.clone())
}

pub fn module_handle() -> windows_sys::Win32::Foundation::HMODULE {
    let mut h = std::ptr::null_mut();
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            module_handle as *const () as *const u16,
            &mut h,
        );
    }
    h
}

/// Load the interface language (`code` = three letters; "eng" = built-in).
pub fn load_language(code: &str) {
    let map = if code == "eng" {
        None
    } else {
        let path = plugin_dir().map(|d| d.join("langs").join(format!("{code}.lng")));
        match path.as_ref().and_then(|p| std::fs::read(p).ok()) {
            Some(bytes) => Some(crate::i18n::parse(&String::from_utf8_lossy(&bytes))),
            None => {
                dlog!("language file not found: {:?}", path);
                None
            }
        }
    };
    crate::i18n::set(map);
}

/// The language files of the langs folder: (code, name). The name is the
/// "; Language:" line of the file (else the code). Sorted by name.
pub fn languages() -> Vec<(String, String)> {
    let Some(dir) = plugin_dir().map(|d| d.join("langs")) else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut out: Vec<(String, String)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lng")) {
                return None;
            }
            let code = crate::i18n::valid_code(&p.file_stem()?.to_string_lossy())?;
            let text = String::from_utf8_lossy(&std::fs::read(&p).ok()?).into_owned();
            let name = text
                .lines()
                .take(40)
                .find_map(|l| l.trim().strip_prefix(';').map(str::trim).and_then(|l| l.strip_prefix("Language:")).map(|n| n.trim().to_string()))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| code.clone());
            Some((code, name))
        })
        .collect();
    out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    out
}

pub fn plugin_dir() -> Option<PathBuf> {
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetModuleFileNameW(module_handle(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    PathBuf::from(from_wide(&buf[..n])).parent().map(Path::to_path_buf)
}

fn env(name: &str) -> Option<String> {
    let name = wide(name);
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetEnvironmentVariableW(name.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    Some(from_wide(&buf[..n]))
}

fn expand_env(s: &str) -> String {
    let src = wide(s);
    let mut buf = vec![0u16; 2048];
    let n = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n > buf.len() {
        return s.to_string();
    }
    // n includes the terminating NUL.
    from_wide(&buf[..n.saturating_sub(1)])
}

pub fn file_exists(path: &Path) -> bool {
    let p = wide_path(path);
    let attr = unsafe { GetFileAttributesW(p.as_ptr()) };
    attr != INVALID_FILE_ATTRIBUTES && attr & FILE_ATTRIBUTE_DIRECTORY == 0
}

fn file_writable(path: &Path) -> bool {
    let p = wide_path(path);
    unsafe {
        let h = CreateFileW(
            p.as_ptr(),
            GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            false
        } else {
            CloseHandle(h);
            true
        }
    }
}

/// wincmd.ini that Total Commander uses: %COMMANDER_INI%, then fallbacks.
pub fn wincmd_ini() -> Option<PathBuf> {
    if let Some(p) = env("COMMANDER_INI").map(|v| PathBuf::from(expand_env(&v))) {
        if file_exists(&p) {
            return Some(p);
        }
    }
    if let Some(p) = default_ini().and_then(|d| d.parent().map(|dir| dir.join("wincmd.ini"))) {
        if file_exists(&p) {
            return Some(p);
        }
    }
    if let Some(p) = env("APPDATA").map(|a| PathBuf::from(a).join("GHISLER").join("wincmd.ini")) {
        if file_exists(&p) {
            return Some(p);
        }
    }
    None
}

pub const SAMPLE_INI_NAME: &str = "FontLister.sample.ini";

/// No FontLister.ini anywhere: copy FontLister.sample.ini from the plugin folder,
/// first to the plugin folder, then (read-only folder) next to wincmd.ini.
fn create_from_sample(plugin_ini: Option<&Path>, side_ini: Option<&Path>) {
    let exists = |p: Option<&Path>| p.is_some_and(file_exists);
    if exists(plugin_ini) || exists(side_ini) {
        return;
    }
    let Some(sample) = plugin_dir().map(|d| d.join(SAMPLE_INI_NAME)).filter(|p| file_exists(p)) else { return };
    for target in [plugin_ini, side_ini].into_iter().flatten() {
        if std::fs::copy(&sample, target).is_ok() {
            dlog!("created {} from {}", target.display(), sample.display());
            return;
        }
    }
}

#[allow(dead_code)]
pub fn read_string(file: &Path, section: &str, key: &str) -> Option<String> {
    let f = wide_path(file);
    let s = wide(section);
    let k = wide(key);
    let def = wide("");
    let mut buf = vec![0u16; 1024];
    let n = unsafe {
        GetPrivateProfileStringW(s.as_ptr(), k.as_ptr(), def.as_ptr(), buf.as_mut_ptr(), buf.len() as u32, f.as_ptr())
    } as usize;
    if n == 0 {
        return None;
    }
    Some(from_wide(&buf[..n]))
}

/// FontLister.ini parsed; None if the file can't be read.
fn read_ini(file: &Path) -> Option<IniFile> {
    let bytes = std::fs::read(file).ok()?;
    Some(IniFile::parse(&inifile::decode(&bytes, &ansi_to_string)))
}

/// Apply the changed keys and save the file once in UTF-8 (a missing file is
/// created).
fn write_strings(file: &Path, changes: &[(String, String, String)]) -> bool {
    let mut ini = if file_exists(file) {
        match read_ini(file) {
            Some(f) => f,
            None => return false,
        }
    } else {
        IniFile::empty()
    };
    for (section, key, value) in changes {
        ini.set(section, key, value);
    }
    match std::fs::write(file, ini.to_bytes()) {
        Ok(()) => true,
        Err(e) => {
            dlog!("write {} failed: {e}", file.display());
            false
        }
    }
}

/// Settings files for one Lister window.
pub struct Store {
    /// FontLister.ini files in read order; the write target is first.
    read: Vec<PathBuf>,
    target: Option<PathBuf>,
    /// Changed keys kept in memory until `flush` (the window closes).
    pending: Vec<(String, String, String)>,
}

impl Store {
    pub fn locate() -> Store {
        let wincmd = wincmd_ini();
        let plugin = plugin_dir().map(|d| d.join(PLUGIN_INI_NAME));
        let side = wincmd.as_ref().and_then(|w| w.parent().map(|d| d.join(PLUGIN_INI_NAME)));
        create_from_sample(plugin.as_deref(), side.as_deref());
        let (read, target) = paths::plan(plugin, side, file_exists, file_writable);
        Store { read, target, pending: Vec::new() }
    }

    /// Settings from FontLister.ini.
    pub fn load(&self) -> Settings {
        let files: Vec<IniFile> = self.read.iter().filter_map(|f| read_ini(f)).collect();
        // Raw values: an empty key means "empty" (H3Text=), not "missing".
        Settings::from_lookup(|s, k| files.iter().find_map(|f| f.get_raw(s, k)))
    }

    /// Remember one changed key; the file is written by `flush`.
    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        if self.target.is_none() {
            return;
        }
        self.pending.retain(|(s, k, _)| !(s.eq_ignore_ascii_case(section) && k.eq_ignore_ascii_case(key)));
        self.pending.push((section.to_string(), key.to_string(), value.to_string()));
    }

    /// Write all remembered keys to the write target in one go.
    pub fn flush(&mut self) {
        let Some(f) = &self.target else { return };
        if self.pending.is_empty() {
            return;
        }
        // A new file (created by the write) is read first from now on.
        if write_strings(f, &self.pending) && self.read.first() != Some(f) {
            self.read.insert(0, f.clone());
        }
        self.pending.clear();
    }
}
