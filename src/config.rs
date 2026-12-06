//! Settings from FontLister.ini. Platform independent, covered by tests.

pub const SEC_PREFS: &str = "Preferences";
pub const SEC_CACHE: &str = "Cache";
pub const SEC_INFO: &str = "Info";
pub const KEY_TAB: &str = "Tab";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiTheme {
    /// As in Total Commander: the lcp_darkmode flag from Lister (TC 10+).
    Tc,
    Light,
    Dark,
}

impl UiTheme {
    pub fn parse(s: &str) -> Option<UiTheme> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tc" | "auto" => Some(UiTheme::Tc),
            "light" => Some(UiTheme::Light),
            "dark" => Some(UiTheme::Dark),
            _ => None,
        }
    }
}

/// The tabs in order: (ini name, translation key).
pub const TABS: &[(&str, &str)] = &[
    ("specimen", "TabSpecimen"),
    ("glyphs", "TabGlyphs"),
    ("coverage", "TabCoverage"),
    ("info", "TabInfo"),
    ("tester", "TabTester"),
    ("settings", "TabSettings"),
    ("about", "TabAbout"),
];

pub const TAB_INFO: usize = 3;
pub const TAB_ABOUT: usize = 6;

pub fn tab_index(name: &str) -> Option<usize> {
    let n = name.trim().to_ascii_lowercase();
    TABS.iter().position(|(k, _)| *k == n)
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub language: String,
    pub ui_theme: UiTheme,
    pub debug_log: bool,
    /// Tab shown when a file is opened (the last one used).
    pub tab: usize,
    /// Interface font of the tabs and the Info page; empty = Windows message font.
    pub ui_font: String,
    /// Points; 0 = size of the Windows message font.
    pub ui_font_size: i32,
    /// Info: size of the title (font name) in points.
    pub info_title_size: i32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: "eng".into(),
            ui_theme: UiTheme::Tc,
            debug_log: false,
            tab: TAB_INFO,
            ui_font: String::new(),
            ui_font_size: 0,
            info_title_size: 18,
        }
    }
}

impl Settings {
    pub fn from_lookup(get: impl Fn(&str, &str) -> Option<String>) -> Settings {
        let get = |sec: &str, key: &str| get(sec, key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let int = |sec: &str, key: &str, min: i32, max: i32| -> Option<i32> {
            get(sec, key).and_then(|v| v.parse::<i32>().ok()).filter(|v| (min..=max).contains(v))
        };
        let mut s = Settings::default();
        if let Some(code) = get(SEC_PREFS, "Language").and_then(|v| crate::i18n::valid_code(&v)) {
            s.language = code;
        }
        if let Some(t) = get(SEC_PREFS, "UITheme").and_then(|v| UiTheme::parse(&v)) {
            s.ui_theme = t;
        }
        s.debug_log = int(SEC_PREFS, "DebugLog", 0, 1) == Some(1);
        if let Some(f) = get(SEC_PREFS, "Font").filter(|v| v.chars().count() < 32) {
            s.ui_font = f;
        }
        if let Some(v) = int(SEC_PREFS, "FontSize", 6, 36) {
            s.ui_font_size = v;
        }
        if let Some(v) = int(SEC_INFO, "TitleSize", 6, 96) {
            s.info_title_size = v;
        }
        if let Some(t) = get(SEC_CACHE, KEY_TAB).and_then(|v| tab_index(&v)) {
            s.tab = t;
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inifile::IniFile;

    #[test]
    fn defaults_and_values() {
        let s = Settings::from_lookup(|_, _| None);
        assert_eq!(s.tab, TAB_INFO);
        assert_eq!(s.info_title_size, 18);
        let ini = IniFile::parse("[Preferences]\nUITheme=dark\nLanguage=RUS\nFontSize=500\n[Info]\nTitleSize=24\n[Cache]\nTab=About\n");
        let s = Settings::from_lookup(|a, b| ini.get(a, b));
        assert_eq!(s.ui_theme, UiTheme::Dark);
        assert_eq!(s.language, "rus");
        assert_eq!(s.ui_font_size, 0, "out of range: default");
        assert_eq!(s.info_title_size, 24);
        assert_eq!(s.tab, TAB_ABOUT);
    }

    /// The shipped sample has every key the plugin reads, with valid values.
    #[test]
    fn sample_ini_parses() {
        let text = include_str!("../FontLister.sample.ini");
        let ini = IniFile::parse(text);
        let s = Settings::from_lookup(|a, b| ini.get(a, b));
        assert_eq!(s.ui_theme, UiTheme::Tc);
        assert_eq!(s.language, "eng");
        assert_eq!(s.info_title_size, 18);
        assert_eq!(s.tab, TAB_INFO);
        for key in ["UITheme", "Language", "Font", "FontSize", "DebugLog"] {
            assert!(text.contains(&format!("\n{key}=")), "{key}");
        }
    }
}
