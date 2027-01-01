#!/usr/bin/env python3
"""Turns selectors into case IDs, from the checklist: checklist.py <checklist.md> SELECTOR...
A selector is a case ID (CAP-01), a section (CAP), a level (S, F or M) or K: the cases that
also run on KDE (a "K" after the level in the checklist, Linux only)."""
import re
import sys

ROW = re.compile(r"^\|\s*([A-Z]+-\d+)\s*\|\s*([SFM](?: K)?)\s*\|")


def cases(path):
    """[(id, level)] in the order of the checklist; the level is S, F or M, then " K" for KDE."""
    with open(path, encoding="utf-8") as f:
        return [m.groups() for m in map(ROW.match, f) if m]


def select(rows, selectors):
    """IDs in checklist order; raises ValueError for a selector that matches nothing."""
    chosen = set()
    for s in selectors:
        s = s.upper()
        if s in ("S", "F", "M"):
            found = [i for i, level in rows if level[0] == s]
        elif s == "K":
            found = [i for i, level in rows if level.endswith("K")]
        elif "-" in s:
            found = [i for i, _ in rows if i == s]
        else:
            found = [i for i, _ in rows if i.split("-")[0] == s]
        if not found:
            raise ValueError("no case in the checklist for %r" % s)
        chosen.update(found)
    return [i for i, _ in rows if i in chosen]


if __name__ == "__main__":
    try:
        print(" ".join(select(cases(sys.argv[1]), sys.argv[2:])))
    except (OSError, ValueError) as e:
        sys.exit(str(e))
