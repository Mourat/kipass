#!/usr/bin/env python3
"""Writes data/symbols.tsv from the Android app's Material Symbols drawables.

Lines: `S<TAB>names` (the 69 standard KeePass icons, in order, as drawable names),
`O<TAB>name<TAB>drawable` (the KiPass set, stored in databases as `kipass:<name>`),
`P<TAB>drawable<TAB>path` (vector path data, 960 units wide, only M, L, Q and Z).
Run it after the Android icons change; the output is committed.
"""
import pathlib, re

root = pathlib.Path(__file__).resolve().parents[3]
res = root / "android/app/src/main/res/drawable"
kt = (root / "android/app/src/main/kotlin/org/kipass/android/Icons.kt").read_text()
standard = re.findall(r"R\.drawable\.(\w+)", re.search(r"val standard = intArrayOf\((.*?)\n\)", kt, re.S).group(1))
own = re.findall(r'"(\w+)" to R\.drawable\.(\w+)', kt)
assert len(standard) == 69, len(standard)
used = sorted(set(standard) | {d for _, d in own})
out = ["S\t" + ",".join(standard)]
out += [f"O\t{n}\t{d}" for n, d in own]
for d in used:
    out.append(f"P\t{d}\t" + re.search(r'pathData="([^"]*)"', (res / f"{d}.xml").read_text()).group(1))
(root / "crates/kipass/data/symbols.tsv").write_text("\n".join(out) + "\n")
print(len(standard), "standard,", len(own), "own,", len(used), "paths")
