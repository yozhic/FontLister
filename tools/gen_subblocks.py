"""Build data/subblocks.z for the Unicode part of the Coverage tab: the
subblocks (subheadings) of the Unicode blocks, their notes and characters,
from the Unicode names list.

Usage: python tools/gen_subblocks.py <dir with NamesList.txt, Blocks.txt,
UnicodeData.txt>

Source:
  https://www.unicode.org/Public/18.0.0/ucd/  (Unicode License V3)

The characters: those of UnicodeData.txt without controls (Cc), private
use (Co) and surrogates (Cs) — the count of the Unicode Standard (18.0:
172,808). The names list gives their subblocks; characters it does not list
(CJK ideographs, Tangut, Hangul syllables) and those before the first
subheading of a block go to a subblock without a name.

A subblock that the names list breaks off and goes on with later in the
same block (the same subheading again) is one subblock. Characters before
the first subheading of a block: a subblock without a name. Private Use and
Surrogates blocks are left out.

Output: zlib-compressed UTF-8 text, one record per line:
  V;18.0.0                    version of the names list
  S;block start;name          a subblock (block start hex; name may be empty)
  C;text                      note of the subblock above (@+ lines)
  R;start;end                 characters of the subblock above (hex, runs)
"""
import os, re, sys, zlib

src = sys.argv[1]
out_path = os.path.join(os.path.dirname(__file__), "..", "data", "subblocks.z")

blocks = []
for line in open(os.path.join(src, "Blocks.txt"), encoding="utf-8"):
    line = line.split("#")[0].strip()
    if not line:
        continue
    r, name = line.split(";")
    a, b = r.split("..")
    blocks.append((int(a, 16), int(b, 16), name.strip()))

def block_of(cp):
    for a, b, n in blocks:
        if a <= cp <= b:
            return a, n
    return None

# The characters counted, by UnicodeData.txt (ranges <..., First> / <..., Last>).
counted = set()
first_ud = None
for line in open(os.path.join(src, "UnicodeData.txt"), encoding="utf-8"):
    f = line.split(";")
    cp, name, cat = int(f[0], 16), f[1], f[2]
    if name.endswith(", First>"):
        first_ud = cp
        continue
    run = range(first_ud, cp + 1) if name.endswith(", Last>") and first_ud is not None else [cp]
    first_ud = None
    if cat not in ("Cc", "Co", "Cs"):
        counted.update(run)

version = None
subs = []          # [block start, name, [notes], [code points]]
index = {}         # (block start, name) -> subs index
cur = None         # current subheading name per block
cur_block = None
last = None        # what @+ lines belong to: a subblock index, or None
first = None       # start of a <..., First> range
lines = open(os.path.join(src, "NamesList.txt"), encoding="utf-8").read().split("\n")
i = 0
while i < len(lines):
    line = lines[i]
    i += 1
    if line.startswith("@@@\t"):
        m = re.search(r"(\d+\.\d+\.\d+)", line)
        if m:
            version = m.group(1)
        continue
    if line.startswith("@@\t"):
        cur, cur_block, last = None, int(line.split("\t")[1], 16), None
        continue
    if line.startswith("@\t"):
        cur = line.split("\t")[-1].strip()
        key = (cur_block, cur)
        if key not in index:
            index[key] = len(subs)
            subs.append([cur_block, cur, [], []])
        last = index[key]
        continue
    if line.startswith("@+"):
        text = line.split("\t", 1)[1].strip() if "\t" in line else ""
        # Continued on the lines that start with a tab.
        while i < len(lines) and lines[i].startswith("\t") and not re.match(r"^\t[=*x#:%~]", lines[i]):
            text += " " + lines[i].strip()
            i += 1
        if last is not None and text and text not in subs[last][2]:
            subs[last][2].append(text)
        continue
    m = re.match(r"^([0-9A-F]{4,6})\t(.*)$", line)
    if not m:
        continue
    last = None
    cp, name = int(m.group(1), 16), m.group(2)
    blk = block_of(cp)
    if blk is None or "Private Use" in blk[1] or "Surrogates" in blk[1]:
        continue
    key = (blk[0], cur or "")
    if key not in index:
        index[key] = len(subs)
        subs.append([blk[0], cur or "", [], []])
    s = subs[index[key]]
    if name.endswith(", First>"):
        first = cp
        continue
    if name.endswith(", Last>") and first is not None:
        s[3].extend(range(first, cp + 1))
        first = None
        continue
    s[3].append(cp)

# Characters the names list leaves out: a subblock without a name.
listed = set(c for s in subs for c in s[3])
for cp in sorted(counted - listed):
    blk = block_of(cp)
    if blk is None:
        continue
    key = (blk[0], "")
    if key not in index:
        index[key] = len(subs)
        subs.append([blk[0], "", [], []])
    subs[index[key]][3].append(cp)
for s in subs:
    s[3] = [c for c in s[3] if c in counted]
# In the order of the blocks (unnamed subblocks added last go to their block).
order = {b[0]: i for i, b in enumerate(blocks)}
subs.sort(key=lambda s: order.get(s[0], 0))

out = ["V;" + (version or "")]
total = 0
for start, name, notes, cps in subs:
    if not cps:
        continue
    cps = sorted(set(cps))
    total += len(cps)
    out.append("S;%X;%s" % (start, name))
    for n in notes:
        out.append("C;" + n)
    a = b = cps[0]
    for c in cps[1:]:
        if c == b + 1:
            b = c
        else:
            out.append("R;%X;%X" % (a, b))
            a = b = c
    out.append("R;%X;%X" % (a, b))
data = zlib.compress("\n".join(out).encode("utf-8"), 9)
open(out_path, "wb").write(data)
print("%d subblocks, %d characters, %d bytes -> %s" % (sum(1 for s in subs if s[3]), total, len(data), out_path))
