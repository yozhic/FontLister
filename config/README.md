# config

Settings files for the plugin tabs. Every file of this folder except this
README goes to the `config` folder of the plugin package.

Specimen tab (UTF-8 text, one item per line):

- `charmap.cfg` — rows of the Character Map section. Their numbers (from 1)
  are in `[Specimen] CharMap` of FontLister.ini; the menu of a row lists
  every line of the file.
- `pangrams.cfg` — rows of the Pangrams section (`[Specimen] Pangrams`).
- `custom.cfg` — the Custom Text section as it is, with its line breaks.
  Empty: the section is not shown.
