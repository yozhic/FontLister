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

## Вкладки по именам

- [x] Specimen
- [x] Coverage
- [x] Glyphs
- [x] Info
- [x] Typetester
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
