# config

Settings files for the plugin tabs. Every file of this folder except this
README goes to the `config` folder of the plugin package.

All files: UTF-8 text (a BOM is allowed). A line that starts with `;` is a
comment and is skipped.

Specimen tab (one item per line):

- `charmap.cfg` — rows of the Character Map section. Their numbers (from 1,
  comment lines not counted) are in `[Specimen] CharMap` of FontLister.ini;
  the menu of a row lists every line of the file.
- `pangrams.cfg` — rows of the Pangrams section (`[Specimen] Pangrams`).

Texts with headings:

- `custom.cfg` — the Custom Text section of the Specimen tab.
- `typetester.cfg` — the text of the Typetester tab.

A line that starts with `;#` is a heading: `;# Shakespeare, Sonnet 130`.
A text runs from its heading to the next heading or to the end of the file,
with its line breaks; comments are left out. The menu of Custom Text and the
text button of the Typetester list the headings (without `;#`); the number of
the heading chosen is in `[Specimen] Custom` and `[Typetester] Text`. In
`typetester.cfg` every line is a paragraph.
