//! FontLister — Total Commander Lister plugin (WLX) to view font files.
//! Font reading (`font`), settings and translations are platform independent
//! and tested on any system; the window code is Windows only.

pub mod blocks;
pub mod color;
pub mod config;
pub mod coverage;
pub mod font;
pub mod fontstyle;
pub mod fuzzy;
pub mod i18n;
pub mod icons;
pub mod inifile;
pub mod langs;
pub mod outline;
pub mod pack;
pub mod paths;
pub mod render;
pub mod shaping;
pub mod specimen;
pub mod unicode;

#[cfg(windows)]
#[macro_use]
mod log;
#[cfg(windows)]
mod coverage_page;
#[cfg(windows)]
mod gdi;
#[cfg(windows)]
mod fontlist;
#[cfg(windows)]
mod glyphs_page;
#[cfg(windows)]
mod info_page;
#[cfg(windows)]
mod ini;
#[cfg(windows)]
mod keyhook;
#[cfg(windows)]
mod outline_panel;
#[cfg(windows)]
mod plugin;
#[cfg(windows)]
mod popup_menu;
#[cfg(windows)]
mod settings_page;
#[cfg(windows)]
mod specimen_page;
#[cfg(windows)]
mod typetester_page;
#[cfg(windows)]
mod viewer;
#[cfg(windows)]
mod wide;
#[cfg(windows)]
mod widgets;
