# cursors

Hand cursors of the outline panel (Glyphs tab: the Hand button or Space
held over the drawing): an open hand and a closed hand (while moving). The
plugin takes the files named in `FontLister.ini`, [Glyphs] HandCursor and
HandGrabbingCursor (a name in this folder or a full path), and draws them
at the size of the file (larger on screens with a scale above 100 %), the
hot spot in the middle. Other SVG files can be put here and named there.
A file that cannot be read: the plugin draws its own hand (Lucide hand,
hand-grab).

The files of this folder are not part of the code of the plugin and keep
their own licenses (the plugin itself: MIT, `LICENSE.txt`).

## Capitaine (default)

`capitaine-handopen.svg`, `capitaine-handgrabbing.svg`.

Source: Capitaine Cursors by Keefer Rourke and others, based on KDE Breeze,
https://github.com/keeferrourke/capitaine-cursors (commit 06c8843),
`src/svg/light/openhand.svg` and `src/svg/light/dnd-move.svg`, unchanged
(renamed only).

License: GNU Lesser General Public License, version 3 or later
(`docs/LICENSE-Capitaine.txt`; it builds on the GNU GPL version 3,
`docs/LICENSE-GPL-3.0.txt`).

## Volantes

`volantes-black-handopen.svg`, `volantes-black-handgrabbing.svg` (black
hand, light rim), `volantes-white-handopen.svg`,
`volantes-white-handgrabbing.svg` (white hand, dark rim).

Source: Volantes Cursors by Alexey Varfolomeev,
https://github.com/varlesh/volantes-cursors (commit b13a4bb),
the 24 px files `src/volantes_cursors/openhand_24.svg`,
`src/volantes_cursors/dnd-move_24.svg`,
`src/volantes_light_cursors/openhand_24.svg`,
`src/volantes_light_cursors/dnd-move_24.svg`, unchanged (renamed only).

License: GNU General Public License, version 2 (`docs/LICENSE-Volantes.txt`).
