# cursors

The hand cursor of the outline panel (Glyphs tab: Space held over the
drawing): `capitaine-openhand.svg` (open hand) and
`capitaine-grabbing.svg` (closed hand, while moving). The plugin draws
them from these files at the size of the Windows cursor. Without the files
it draws its own hand (Lucide hand, hand-grab).

Source: Capitaine Cursors by Keefer Rourke and others, based on KDE Breeze,
https://github.com/keeferrourke/capitaine-cursors (commit 06c8843),
`src/svg/light/openhand.svg` and `src/svg/light/dnd-move.svg`, unchanged.

License: GNU Lesser General Public License, version 3 or later
(`docs/LICENSE-Capitaine.txt`; it builds on the GNU GPL version 3,
`docs/LICENSE-GPL-3.0.txt`). The files stay separate from the plugin: they
can be replaced with other SVG files of the same names.
