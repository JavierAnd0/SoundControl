#!/usr/bin/env python3
"""Builds data/headphones.tsv from AutoEq's precomputed parametric EQs (github.com/jaakkopasanen/AutoEq, MIT).

Downloads only the ParametricEQ.txt files (a shallow, blob-filtered sparse git checkout), then writes one
line per headphone: name, "source type", preamp dB, filters as "KIND Hz dB Q|...". Rebuild the app after.

    python3 -I scripts/fetch_autoeq.py [checkout_dir]
"""
import pathlib
import re
import subprocess
import sys
import tempfile

REPO = "https://github.com/jaakkopasanen/AutoEq.git"
OUT = pathlib.Path(__file__).resolve().parent.parent / "data" / "headphones.tsv"
FILTER = re.compile(r"Filter \d+: ON (PK|LSC|HSC|LS|HS) Fc ([\d.]+) Hz Gain (-?[\d.]+) dB Q ([\d.]+)")
PREAMP = re.compile(r"Preamp: (-?[\d.]+) dB")


def checkout(dest: pathlib.Path) -> None:
    run = lambda *a: subprocess.run(["git", *a], cwd=dest, check=True)
    if not (dest / ".git").exists():
        subprocess.run(["git", "clone", "--depth", "1", "--filter=blob:none", "--no-checkout", REPO, str(dest)], check=True)
    run("sparse-checkout", "set", "--no-cone", "results/**/*ParametricEQ.txt")
    run("checkout")


def main() -> None:
    dest = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(tempfile.mkdtemp(prefix="autoeq-"))
    checkout(dest)
    rows = []
    for f in sorted((dest / "results").rglob("*ParametricEQ.txt")):
        text = f.read_text(errors="replace")
        pre = PREAMP.search(text)
        bands = FILTER.findall(text)
        if not pre or not bands:
            continue
        rel = f.relative_to(dest / "results").parts  # source, [type,] name, file
        name = f.parent.name
        category = " ".join(rel[:-2])
        filters = "|".join(f"{k} {hz} {db} {q}" for k, hz, db, q in bands)
        rows.append(f"{name}\t{category}\t{pre.group(1)}\t{filters}")
    header = "# AutoEq parametric EQs, made by scripts/fetch_autoeq.py. Columns: name, category (source/type), preamp dB, filters (KIND Hz dB Q, separated by |).\n"
    OUT.write_text(header + "\n".join(rows) + "\n")
    print(f"{len(rows)} profiles -> {OUT}")


if __name__ == "__main__":
    main()
