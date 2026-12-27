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

<table>
    <tr>
        <th>Keys</th>
        <th>Action</th>
    </tr>
    <tr>
        <th colspan="2">All tabs</th>
    </tr>
    <tr>
        <td><kbd>Ctrl+Tab</kbd>, <kbd>Ctrl+Shift+Tab</kbd></td>
        <td>Next / previous tab.</td>
    </tr>
    <tr>
        <td><kbd>Ctrl+PgDn</kbd>, <kbd>Ctrl+PgUp</kbd></td>
        <td>Next / previous face of a collection (TTC, OTC, DFONT).</td>
    </tr>
    <tr>
        <td><kbd>Ctrl+C</kbd></td>
        <td>Copy the tab as text (Info, Coverage, Specimen, Typetester).</td>
    </tr>
    <tr>
        <td><kbd>↑</kbd> <kbd>↓</kbd> <kbd>PgUp</kbd> <kbd>PgDn</kbd> <kbd>Home</kbd> <kbd>End</kbd>, mouse wheel</td>
        <td>Scroll the page (Glyphs, Coverage: move the selection).</td>
    </tr>
    <tr>
        <td><kbd>Esc</kbd></td>
        <td>Close the open panel (glyph panel, language or block panel); in a filter field: clear it, again: leave it. Otherwise Lister closes.</td>
    </tr>
    <tr>
        <td>Right click, <kbd>Menu</kbd></td>
        <td>Copy menu (Info; Glyphs, see below).</td>
    </tr>
    <tr>
        <th colspan="2">Specimen</th>
    </tr>
    <tr>
        <td><kbd>Ctrl</kbd>+wheel, <kbd>Ctrl++</kbd>, <kbd>Ctrl+−</kbd></td>
        <td>Size of the text under the mouse (Custom Text, or Character Map and Pangrams).</td>
    </tr>
    <tr>
        <td><kbd>Ctrl+0</kbd></td>
        <td>That size back to its default.</td>
    </tr>
    <tr>
        <td>Wheel over a slider</td>
        <td>Change the value of the slider.</td>
    </tr>
    <tr>
        <td><kbd>Ctrl</kbd>+click on a slider</td>
        <td>The factory value of the slider.</td>
    </tr>
    <tr>
        <td>Double click on Custom Text</td>
        <td>Edit the text in place (several lines; <kbd>Ctrl+Tab</kbd> types a tab: Total Commander takes <kbd>Tab</kbd>).</td>
    </tr>
    <tr>
        <td><kbd>Ctrl+Enter</kbd>, the Apply button</td>
        <td>Keep the edited Custom Text.</td>
    </tr>
    <tr>
        <td><kbd>Esc</kbd> in the Custom Text editor</td>
        <td>Leave the text as it was.</td>
    </tr>
    <tr>
        <td><kbd>Ctrl+F</kbd>, <kbd>F7</kbd>, <kbd>F3</kbd></td>
        <td>A note: there is nothing to search on this tab.</td>
    </tr>
    <tr>
        <th colspan="2">Typetester</th>
    </tr>
    <tr>
        <td><kbd>Ctrl</kbd>+wheel, <kbd>Ctrl++</kbd>, <kbd>Ctrl+−</kbd>, <kbd>Ctrl+0</kbd></td>
        <td>Text size; <kbd>Ctrl+0</kbd>: its default.</td>
    </tr>
    <tr>
        <td>Wheel over a slider</td>
        <td>Change the value of the slider; over the side panel: scroll it.</td>
    </tr>
    <tr>
        <td><kbd>Ctrl</kbd>+click on a slider or an axis</td>
        <td>The factory value.</td>
    </tr>
    <tr>
        <td><kbd>Ctrl+F</kbd>, <kbd>F7</kbd>, <kbd>F3</kbd></td>
        <td>A note: there is nothing to search on this tab.</td>
    </tr>
    <tr>
        <th colspan="2">Glyphs</th>
    </tr>
    <tr>
        <td><kbd>←</kbd> <kbd>→</kbd> <kbd>↑</kbd> <kbd>↓</kbd> <kbd>PgUp</kbd> <kbd>PgDn</kbd> <kbd>Home</kbd> <kbd>End</kbd></td>
        <td>Move the selection in the table.</td>
    </tr>
    <tr>
        <td><kbd>Enter</kbd>, double click on a glyph or on the preview of the side panel</td>
        <td>Open the glyph panel.</td>
    </tr>
    <tr>
        <td>The panel button at the right of the tool bar</td>
        <td>Show / hide the side panel.</td>
    </tr>
    <tr>
        <td><kbd>Ctrl</kbd>+wheel</td>
        <td>Cell size (by 4 px); the wheel over the size slider: by 1 px.</td>
    </tr>
    <tr>
        <td>Right click on a cell, <kbd>Menu</kbd></td>
        <td>Menu: copy the names and codes, the SVG code; save SVG code or a picture to a file.</td>
    </tr>
    <tr>
        <td>Right click on the names and codes of the side panel</td>
        <td>Menu: copy the names and codes.</td>
    </tr>
    <tr>
        <td>Right click on the preview of the side panel</td>
        <td>Menu: SVG code, SVG code to file, picture to file.</td>
    </tr>
    <tr>
        <td><kbd>Ctrl+F</kbd>, <kbd>F7</kbd> / <kbd>F3</kbd></td>
        <td>Find a glyph by its name or code (Lister search) / find next.</td>
    </tr>
    <tr>
        <td><kbd>Enter</kbd> in the Unicode Ranges filter</td>
        <td>Go to the first range found.</td>
    </tr>
    <tr>
        <th colspan="2">Glyph panel</th>
    </tr>
    <tr>
        <td><kbd>←</kbd> <kbd>→</kbd>, the buttons at the sides</td>
        <td>Previous / next glyph (with Not covered on: characters the font lacks are passed over).</td>
    </tr>
    <tr>
        <td><kbd>Ctrl</kbd>+wheel, <kbd>Ctrl++</kbd>, <kbd>Ctrl+−</kbd></td>
        <td>Zoom (the wheel: at the mouse).</td>
    </tr>
    <tr>
        <td><kbd>Ctrl+0</kbd>, the reset button</td>
        <td>Default zoom.</td>
    </tr>
    <tr>
        <td><kbd>Space</kbd> held</td>
        <td>Turn the fill over (Fill switch on: the outline with its nodes; off: filled).</td>
    </tr>
    <tr>
        <td><kbd>Space</kbd> held + drag</td>
        <td>Move the drawing. Letting <kbd>Space</kbd> go also turns the Hand button off.</td>
    </tr>
    <tr>
        <td>The Hand button + drag</td>
        <td>Move the drawing without the keyboard.</td>
    </tr>
    <tr>
        <td>Right click on the drawing, <kbd>Menu</kbd></td>
        <td>Menu: SVG code, SVG code to file, picture to file.</td>
    </tr>
    <tr>
        <td><kbd>Esc</kbd>, the close button</td>
        <td>Close the panel.</td>
    </tr>
    <tr>
        <th colspan="2">Coverage</th>
    </tr>
    <tr>
        <td>Click on a script or block</td>
        <td>Open / close its languages or subblocks.</td>
    </tr>
    <tr>
        <td><kbd>Shift</kbd>+click on a script or block</td>
        <td>Open / close all scripts or blocks.</td>
    </tr>
    <tr>
        <td><kbd>→</kbd> / <kbd>←</kbd></td>
        <td>Open / close the selected script or block; on a language or subblock: open its panel / back to its script or block.</td>
    </tr>
    <tr>
        <td>Double click on a language or subblock, the button left of it</td>
        <td>Open the language or block panel (from a subblock: its heading lit; a click on the panel puts the light out).</td>
    </tr>
    <tr>
        <td><kbd>Enter</kbd> in the filter field</td>
        <td>Open the panel of the only language or subblock found.</td>
    </tr>
    <tr>
        <td>Click on a column head</td>
        <td>Sort by the column (Coverage: down, up, off).</td>
    </tr>
    <tr>
        <td><kbd>Ctrl+F</kbd>, <kbd>F7</kbd>, <kbd>F3</kbd></td>
        <td>Go to the filter field (an open panel closes).</td>
    </tr>
    <tr>
        <th colspan="2">Info</th>
    </tr>
    <tr>
        <td><kbd>Ctrl+F</kbd>, <kbd>F7</kbd> / <kbd>F3</kbd></td>
        <td>Find text (Lister search) / find next.</td>
    </tr>
    <tr>
        <td>Right click</td>
        <td>Menu: copy the value, the row, the subsection, the section, everything; open a link.</td>
    </tr>
    <tr>
        <th colspan="2">Menus of the plugin</th>
    </tr>
    <tr>
        <td><kbd>↑</kbd> <kbd>↓</kbd> <kbd>Home</kbd> <kbd>End</kbd>, <kbd>Enter</kbd>, <kbd>Esc</kbd></td>
        <td>Move, choose, close.</td>
    </tr>
</table>

## Settings

`FontLister.ini` in the plugin folder, or next to `wincmd.ini`. If there is none, the plugin creates it from `FontLister.sample.ini`. All keys are described in the sample file.

## Acknowledgements

- [Capitaine cursors](https://github.com/keeferrourke/capitaine-cursors) by Keefer Rourke — the hand cursor of the glyph panel.
- [eot-parse](https://github.com/kiedtl/eot-rs) — EOT (Embedded OpenType) fonts.
- [fontspector](https://github.com/fonttools/fontspector) — the idea and limits of the checks of the Info tab.
- [FreeType](https://freetype.org) — Type 1 and Windows fonts. Portions of this software are copyright © 2023 The FreeType Project (www.freetype.org). All rights reserved.
- [HarfRust](https://github.com/harfbuzz/harfrust) — text shaping for the Coverage checks (a Rust port of HarfBuzz).
- [Hyperglot](https://github.com/rosettatype/hyperglot) by Rosetta Type — languages of the Coverage tab.
- [IANA Language Subtag Registry](https://www.iana.org/assignments/language-subtag-registry) — names of languages, scripts and regions.
- [kurbo](https://github.com/linebender/kurbo) — curves of the glyph panel, SVG code of glyphs.
- libpng and zlib, built into FreeType.
- [Lucide](https://lucide.dev) — icons.
- [miniz_oxide](https://github.com/Frommi/miniz_oxide) — zlib data.
- [read-fonts](https://github.com/googlefonts/fontations) — OpenType tables.
- [resvg and usvg](https://github.com/linebender/resvg) — OpenType-SVG and COLR v1 colour glyphs.
- [tiny-skia](https://github.com/linebender/tiny-skia) — anti-aliased drawing, PNG pictures of glyphs.
- [Unicode Character Database](https://www.unicode.org/ucd/) — character names and blocks.
- [Volantes cursors](https://github.com/varlesh/volantes-cursors) by Alexey Varfolomeev — other hand cursors of the glyph panel (in `cursors`, chosen in `FontLister.ini`).
- [WHATWG HTML entities](https://html.spec.whatwg.org/entities.json) — HTML names of characters.
- [windows-rs](https://github.com/microsoft/windows-rs) (windows-sys) — Windows API.
- [wuff](https://github.com/nicoburns/wuff) — WOFF and WOFF2 decoding.

Licenses and notices: `docs\NOTICE-libraries.txt`, `docs\NOTICE-data.txt` and the `docs\LICENSE-*.txt` files.
