#!/usr/bin/env python3
"""Git clean filter for mechanics.json: drops each value's private "source" note.

The working copy keeps them; the committed file has only names, values and units.
Set up once per clone:
  git config filter.nosource.clean "python3 -I scripts/strip_sources.py"
  git config filter.nosource.smudge cat
  git config filter.nosource.required true
"""
import json
import sys

sheet = json.load(sys.stdin)
for v in sheet.get("values", []):
    v.pop("source", None)
json.dump(sheet, sys.stdout, indent=2, ensure_ascii=False)
sys.stdout.write("\n")
