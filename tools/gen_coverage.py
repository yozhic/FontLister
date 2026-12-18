"""Build data/coverage.z for the Coverage tab from the Hyperglot database.

Usage: pip install hyperglot==0.8.2 fonttools; python tools/gen_coverage.py

Source: Hyperglot, Copyright Rosetta Type / Research and contributors,
  Apache License 2.0, https://github.com/rosettatype/hyperglot
Changes: the YAML files are converted by the Hyperglot library itself
(inheritance resolved, characters and marks parsed); the strings for its
shaping checks are prepared here; conjunct frequencies are left out.
The Unicode Script property comes from fontTools.unicodedata (Unicode data).

Output: zlib-compressed UTF-8 text, one record per line, tab-separated:
  V  version
  L  iso  name  autonym  speakers ("" = no data)  status  validity
     contributors (", ")  sources (U+001E between them)
  O  script  status  when  group  autonym  base  required marks  all base marks
     auxiliary  auxiliary marks  punctuation  numerals  currency  note  requirements
     shared letters  own others
     base clusters  auxiliary clusters  base joining  auxiliary joining
     conjuncts  half forms
An O line belongs to the last L line. `when`: * always; p = only while
secondary orthographies are off, s = only while they are on (orthographies that
must be supported together are merged over the ones in use). `group`: scripts
that must be supported together, comma-separated.
Characters are written one after another; U+0001 between two characters means
the whole range. Requirements: "characters U+001F text" joined by U+001E.

Own and shared characters (Unicode Script property, UAX #24): a character is
the orthography's own when its Script is the script of the orthography;
Common and Inherited ones (punctuation, digits 0-9, combining accents, the
apostrophe U+02BC) and letters of other scripts are shared. `shared letters`:
characters of the letter sets (base, auxiliary, marks) that are shared;
`own others`: characters of punctuation, numerals and currency that are own.

Shaping (Hyperglot 0.8.2 checks with shaping on, threshold 0.01):
  clusters: base + mark sequences, as the mark attachment check shapes them:
    "sequence U+001F its marks U+001F the entry if it is one character",
    U+001E between them (empty when the orthography has no base marks: the
    check does not run then);
  joining: Arabic, N'Ko, Syriac characters that join, "type character"
    (D dual, R right, L left);
  conjuncts: consonant + virama + consonant clusters of Devanagari used more
    often than the threshold; half forms: consonant + virama. U+001E between.
"""
import logging, os, re, unicodedata, zlib

logging.disable(logging.CRITICAL)
import hyperglot
import yaml
from fontTools import unicodedata as ud
from hyperglot.languages import Languages
from hyperglot.orthography import Orthography
from hyperglot.parse import get_joining_type, parse_chars
from hyperglot.checks.check_brahmi_conjuncts import Check as Conjuncts
from hyperglot.checks.check_brahmi_halfforms import Check as Halfforms

PRIMARY = ["primary"]
MORE = ["primary", "local", "secondary", "transliteration"]
THRESHOLD = 0.01
JOINING = ("Arabic", "N'Ko", "Syriac")
out_path = os.path.join(os.path.dirname(__file__), "..", "data", "coverage.z")

names = os.path.join(os.path.dirname(hyperglot.__file__), "extra_data", "script-names.yaml")
CODES = {k: {v["iso_15924"]} for k, v in yaml.safe_load(open(names, encoding="utf-8")).items()}
# Modern Georgian is Mkhedruli (Geor); the list names only Khutsuri (Geok).
CODES["Georgian"] = {"Geor", "Geok"}
# Japanese is written with all three together.
for k in ("Hiragana", "Katakana", "Kanji"):
    CODES[k] = {"Hira", "Kana", "Hani"}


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


def source(s):
    # Markdown emphasis of the YAML files: *Title* -> Title.
    return text(s).strip("'").replace("*", "")


def requirements(o):
    res = []
    for d in o["design_requirements"] or []:
        if isinstance(d, dict):
            res.append(text(d.get("alternates")) + "\x1f" + text(d.get("note")))
        else:
            res.append("\x1f" + text(d))
    return "\x1e".join(res)


def own(c, script):
    return ud.script(c) in CODES.get(script, set())


def split_own(o, letters, others):
    script = o["script"]
    letters = [c for group in letters for s in group for c in s if not c.isspace() and c != "◌"]
    others = [c for group in others for s in group for c in s if not c.isspace() and c != "◌"]
    return chars(c for c in letters if not own(c, script)), chars(c for c in others if own(c, script))


def clusters(o, entries):
    """Entries the mark attachment check can fail, with the sequence it
    shapes (Hyperglot decomposes and reorders the marks): several characters,
    or one that decomposes into three or more (one that decomposes into two
    composes back into its own glyph, which the coverage check requires)."""
    if not o.base_marks:
        return ""
    out = []
    for e in entries:
        nfc = unicodedata.normalize("NFC", e)
        seq = parse_chars(nfc, decompose=True, retain_decomposed=False)
        marks = [c for c in seq if unicodedata.category(c).startswith("Mn")]
        if marks and (len(nfc) > 1 or len(seq) > 2):
            out.append("".join(seq) + "\x1f" + "".join(marks) + "\x1f" + (nfc if len(nfc) == 1 else ""))
    return "\x1e".join(dict.fromkeys(out))


def joining(o, entries):
    if o["script"] not in JOINING:
        return ""
    return "".join(get_joining_type(c) + c for c in dict.fromkeys(entries) if get_joining_type(c) in ("D", "R", "L"))


def brahmi(o):
    if o["script"] != "Devanagari" or not o.combinations:
        return "", ""
    conj, half = Conjuncts(), Halfforms()
    conjuncts = [c.strip() for c, f in o.combinations.items() if f > THRESHOLD and conj.filter_conjuncts((c, f))]
    halfforms = [c for c in o.combinations if half.filter_halfforms(c)]
    return "\x1e".join(conjuncts), "\x1e".join(halfforms)


def record(raw, when, group):
    o = Orthography(raw) if not isinstance(raw, Orthography) else raw
    aux_marks = o.auxiliary_marks if o["auxiliary"] else []
    letters = (o.base_chars, o.required_base_marks, o.base_marks, o.auxiliary_chars, aux_marks)
    others = (o.punctuation, o.numerals, o.currency)
    shared, native = split_own(o, letters, others)
    conjuncts, halfforms = brahmi(o)
    return "\t".join(
        ["O", o["script"], o["status"], when, ",".join(group), text(o["autonym"])]
        + [chars(c) for c in letters + others]
        + [text(o.get("note")), requirements(o), shared, native]
        + [clusters(o, o.base), clusters(o, o.auxiliary), joining(o, o.base), joining(o, o.auxiliary)]
        + [conjuncts, halfforms]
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
    contributors = ", ".join(text(c) for c in l.get("contributors") or [])
    sources = "\x1e".join(source(s) for s in l.get("sources") or [])
    lines.append("\t".join(["L", iso, text(l.name), text(l.get("autonym")), speakers, l.status, l.validity, contributors, sources]))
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
