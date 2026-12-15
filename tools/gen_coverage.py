"""Build data/coverage.z for the Coverage tab from the Hyperglot database.

Usage: pip install hyperglot==0.8.2; python tools/gen_coverage.py

Source: Hyperglot, Copyright Rosetta Type / Research and contributors,
  Apache License 2.0, https://github.com/rosettatype/hyperglot
Changes: the YAML files are converted by the Hyperglot library itself
(inheritance resolved, characters and marks parsed); sources, contributors
and conjunct frequencies are left out.

Output: zlib-compressed UTF-8 text, one record per line, tab-separated:
  V  version
  L  iso  name  autonym  speakers ("" = no data)  status  validity
  O  script  status  when  group  autonym  base  required marks  all base marks
     auxiliary  auxiliary marks  punctuation  numerals  currency  note  requirements
An O line belongs to the last L line. `when`: * always; p = only while
secondary orthographies are off, s = only while they are on (orthographies that
must be supported together are merged over the ones in use). `group`: scripts
that must be supported together, comma-separated.
Characters are written one after another; U+0001 between two characters means
the whole range. Requirements: "characters U+001F text" joined by U+001E.
"""
import logging, os, re, zlib

logging.disable(logging.CRITICAL)
import hyperglot
from hyperglot.languages import Languages

PRIMARY = ["primary"]
MORE = ["primary", "local", "secondary", "transliteration"]
out_path = os.path.join(os.path.dirname(__file__), "..", "data", "coverage.z")


def chars(items):
    cps = list(dict.fromkeys(ord(c) for s in items for c in s if not c.isspace() and c != "◌"))
    out, i = [], 0
    while i < len(cps):
        j = i
        while j + 1 < len(cps) and cps[j + 1] == cps[j] + 1:
            j += 1
        if j - i >= 3:
            out.append(chr(cps[i]) + "\x01" + chr(cps[j]))
        else:
            out.append("".join(map(chr, cps[i : j + 1])))
        i = j + 1
    return "".join(out)


def text(s):
    return re.sub(r"\s+", " ", str(s or "")).strip()


def requirements(o):
    res = []
    for d in o["design_requirements"] or []:
        if isinstance(d, dict):
            res.append(text(d.get("alternates")) + "\x1f" + text(d.get("note")))
        else:
            res.append("\x1f" + text(d))
    return "\x1e".join(res)


def record(o, when, group):
    return "\t".join(
        ["O", o["script"], o["status"], when, ",".join(group), text(o["autonym"])]
        + [
            chars(c)
            for c in (
                o.base_chars, o.required_base_marks, o.base_marks,
                o.auxiliary_chars, o.auxiliary_marks if o["auxiliary"] else [],
                o.punctuation, o.numerals, o.currency,
            )
        ]
        + [text(o.get("note")), requirements(o)]
    )


lines = [f"V\t{hyperglot.__version__}"]
langs = Languages()
count = 0
for iso in sorted(langs):
    l = langs[iso]
    orths = l.get("orthographies") or []
    if not orths:
        continue
    count += 1
    speakers = l["speakers"]
    speakers = "" if speakers in (None, "unknown") else str(int(speakers))
    lines.append("\t".join(["L", iso, text(l.name), text(l.get("autonym")), speakers, l.status, l.validity]))
    for o in orths:
        if not o["preferred_as_group"]:
            lines.append(record(o, "*", []))
    if any(o["preferred_as_group"] for o in orths):
        same = all(o["status"] == "primary" for o in orths if o["preferred_as_group"])
        for when, include in [("*", PRIMARY)] if same else [("p", PRIMARY), ("s", MORE)]:
            grouped = [o for o in l.get_check_orthographies(include) if o["preferred_as_group"]]
            scripts = list(dict.fromkeys(o["script"] for o in grouped))
            lines += [record(o, when, scripts) for o in grouped]
raw = ("\n".join(lines) + "\n").encode("utf-8")
open(out_path, "wb").write(zlib.compress(raw, 9))
print(count, "languages,", len(raw), "bytes ->", os.path.getsize(out_path))
