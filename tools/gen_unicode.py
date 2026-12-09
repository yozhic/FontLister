"""Build data/unicode.z for the Glyphs tab from the Unicode Character
Database and the WHATWG list of HTML character references.

Usage: python tools/gen_unicode.py <dir with UnicodeData.txt, Blocks.txt,
NameAliases.txt, entities.json>

Sources:
  https://www.unicode.org/Public/17.0.0/ucd/  (Unicode License V3)
  https://html.spec.whatwg.org/entities.json  (HTML Standard, CC BY 4.0)

Output: zlib-compressed UTF-8 text, one record per line:
  B;start;end;assigned;Block name     Unicode blocks, assigned = characters in UnicodeData
  N;cp;NAME                           character names (control characters: their alias)
  R;start;end;PREFIX                  ranges named "PREFIX-XXXX" (CJK, Tangut, ...)
  H;start;end                         Hangul syllables (names by the Unicode algorithm)
  E;cp;name                           HTML named character reference (without & and ;)
Code points are hex.
"""
import json, os, sys, zlib

src = sys.argv[1]
out_path = os.path.join(os.path.dirname(__file__), "..", "data", "unicode.z")

aliases = {}
for line in open(os.path.join(src, "NameAliases.txt"), encoding="utf-8"):
    line = line.split("#")[0].strip()
    if not line:
        continue
    cp, alias, kind = line.split(";")
    cp = int(cp, 16)
    # Prefer the control name, then the abbreviation.
    rank = {"control": 0, "figment": 1, "abbreviation": 2}.get(kind, 9)
    if cp not in aliases or rank < aliases[cp][0]:
        aliases[cp] = (rank, alias)

names, ranges, hangul, assigned = [], [], [], []
first = None
for line in open(os.path.join(src, "UnicodeData.txt"), encoding="utf-8"):
    f = line.split(";")
    cp, name = int(f[0], 16), f[1]
    if name.endswith(", First>"):
        first = (cp, name[1:-8])
        continue
    if name.endswith(", Last>"):
        start, label = first
        assigned.append((start, cp))
        if label.startswith("Hangul Syllable"):
            hangul.append((start, cp))
        elif label.startswith("CJK Ideograph"):
            ranges.append((start, cp, "CJK UNIFIED IDEOGRAPH"))
        elif label.startswith("Tangut Ideograph"):
            ranges.append((start, cp, "TANGUT IDEOGRAPH"))
        elif "Private Use" in label or "Surrogate" in label:
            pass
        else:
            ranges.append((start, cp, label.upper()))
        continue
    assigned.append((cp, cp))
    if name == "<control>":
        if cp in aliases:
            names.append((cp, aliases[cp][1]))
        continue
    names.append((cp, name))

def count(a, b):
    return sum(max(0, min(b, e) - max(a, s) + 1) for s, e in assigned)

lines = []
for line in open(os.path.join(src, "Blocks.txt"), encoding="utf-8"):
    line = line.split("#")[0].strip()
    if not line:
        continue
    rng, name = line.split(";")
    a, b = (int(x, 16) for x in rng.split(".."))
    lines.append(f"B;{a:X};{b:X};{count(a, b)};{name.strip()}")
lines += [f"N;{cp:X};{n}" for cp, n in names]
lines += [f"R;{a:X};{b:X};{p}" for a, b, p in ranges]
lines += [f"H;{a:X};{b:X}" for a, b in hangul]

ents = json.load(open(os.path.join(src, "entities.json"), encoding="utf-8"))
best = {}
for k, v in ents.items():
    if not k.endswith(";") or len(v["codepoints"]) != 1:
        continue
    cp, name = v["codepoints"][0], k[1:-1]
    # Shortest name; for equal length the lower-case one, then alphabetical.
    key = (len(name), not name.islower(), name)
    if cp not in best or key < best[cp][0]:
        best[cp] = (key, name)
lines += [f"E;{cp:X};{best[cp][1]}" for cp in sorted(best)]

data = zlib.compress("\n".join(lines).encode("utf-8"), 9)
open(out_path, "wb").write(data)
print(f"{len(lines)} records, {len(data)} bytes -> {os.path.normpath(out_path)}")
