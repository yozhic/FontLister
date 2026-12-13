"""Build data/langs.z: English names of language, script and region
subtags, for the language tags of the `meta` table (dlng, slng).

Usage: python tools/gen_langs.py <language-subtag-registry>

Source: IANA Language Subtag Registry,
  https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry
  CC0 1.0 (https://www.iana.org/help/licensing-terms).

Output: zlib-compressed UTF-8 text, one record per line:
  L;subtag;Name     language (ISO 639-1 / 639-3 and others)
  S;Subtag;Name     script (ISO 15924)
  R;SUBTAG;Name     region (ISO 3166-1, UN M.49)
The first Description of each subtag is kept. Private-use ranges are left out.
"""
import os, sys, zlib

out_path = os.path.join(os.path.dirname(__file__), "..", "data", "langs.z")
text = open(sys.argv[1], encoding="utf-8").read()
kinds = {"language": "L", "script": "S", "region": "R"}
lines, date = [], ""
for rec in text.split("\n%%\n"):
    fields, last = {}, None
    for line in rec.split("\n"):
        if line.startswith("  ") and last:
            fields[last][-1] += " " + line.strip()
            continue
        if ": " not in line:
            continue
        k, v = line.split(": ", 1)
        fields.setdefault(k, []).append(v)
        last = k
    if "File-Date" in fields:
        date = fields["File-Date"][0]
    t = fields.get("Type", [""])[0]
    if t not in kinds or "Subtag" not in fields or ".." in fields["Subtag"][0]:
        continue
    name = fields["Description"][0]
    if "Private use" in name:
        continue
    lines.append(f"{kinds[t]};{fields['Subtag'][0]};{name}")
raw = ("#" + date + "\n" + "\n".join(lines) + "\n").encode("utf-8")
open(out_path, "wb").write(zlib.compress(raw, 9))
print(len(lines), "records,", len(raw), "bytes ->", os.path.getsize(out_path))
