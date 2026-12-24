# FontLister

> [!WARNING]
> Made by a robot.

A Total Commander Lister plugin for viewing font files.

> [!IMPORTANT]
> **Requirements.** Total Commander 10 or later, Windows 10 or later.

Code written with Claude Opus 5.5 \<noreply@anthropic.com\>.

... работаем, только начали...  

## Description

The plugin comes in a 32-bit build (`FontLister.wlx`) and a 64-bit build (`FontLister.wlx64`).  

Список расширений для начала: TTF, OTF, TTC, OTC, WOFF, WOFF2, FON, FNT, PFB (with PFM or AFM next to it), PFM, DFONT.

## Вкладки

- [x] Specimen
  - [x] V-axes Toolbar
- [x] Coverage
  - [x] Hyperglot
  - [ ] Unicode
- [x] Glyphs
  - [x] Glyph panel
- [x] Info
- [x] Typetester
  - [x] Sidebar
- [ ] Settings
- [ ] About

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| <kbd>Ctrl+Tab</kbd>, <kbd>Ctrl+Shift+Tab</kbd> | Next / previous tab |
| <kbd>Ctrl+PgDn</kbd>, <kbd>Ctrl+PgUp</kbd> | Next / previous face of a collection |
| <kbd>Ctrl+C</kbd> | Copy the Info tab as text |

## Settings

`FontLister.ini` in the plugin folder, or next to `wincmd.ini`. If there is none, the plugin creates it from `FontLister.sample.ini`. All keys are described in the sample file.

## Acknowledgements

- [read-fonts](https://github.com/googlefonts/fontations) — OpenType tables.
- [wuff](https://github.com/nicoburns/wuff) — WOFF and WOFF2 decoding.
- [FreeType](https://freetype.org) — Type 1 and Windows fonts. Portions of this software are copyright © 2023 The FreeType Project (www.freetype.org). All rights reserved.
- libpng and zlib, built into FreeType.
- [resvg and usvg](https://github.com/linebender/resvg) — OpenType-SVG and COLR v1 colour glyphs.
- [tiny-skia](https://github.com/linebender/tiny-skia) — anti-aliased drawing, PNG pictures of glyphs.
- [kurbo](https://github.com/linebender/kurbo) — curves of the glyph panel, SVG code of glyphs.
- [HarfRust](https://github.com/harfbuzz/harfrust) — text shaping for the Coverage checks (a Rust port of HarfBuzz).
- [eot-parse](https://github.com/kiedtl/eot-rs) — EOT (Embedded OpenType) fonts.
- [miniz_oxide](https://github.com/Frommi/miniz_oxide) — zlib data.
- [windows-rs](https://github.com/microsoft/windows-rs) (windows-sys) — Windows API.
- [fontspector](https://github.com/fonttools/fontspector) — the idea and limits of the checks of the Info tab.
- [Hyperglot](https://github.com/rosettatype/hyperglot) by Rosetta Type — languages of the Coverage tab.
- [Unicode Character Database](https://www.unicode.org/ucd/) — character names and blocks.
- [WHATWG HTML entities](https://html.spec.whatwg.org/entities.json) — HTML names of characters.
- [IANA Language Subtag Registry](https://www.iana.org/assignments/language-subtag-registry) — names of languages, scripts and regions.
- [Lucide](https://lucide.dev) — icons.
- [Capitaine cursors](https://github.com/keeferrourke/capitaine-cursors) by Keefer Rourke — the hand cursor of the glyph panel.

Licenses and notices: `docs\NOTICE-libraries.txt`, `docs\NOTICE-data.txt` and the `docs\LICENSE-*.txt` files.
