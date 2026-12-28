#!/usr/bin/env python3
"""Turns selectors into case IDs, from the checklist: checklist.py <checklist.md> SELECTOR...
A selector is a case ID (CAP-01), a section (CAP) or a level (S or F)."""
import re
import sys

ROW = re.compile(r"^\|\s*([A-Z]+-\d+)\s*\|\s*([SF])\s*\|")


def cases(path):
    """[(id, level)] in the order of the checklist."""
    with open(path, encoding="utf-8") as f:
        return [m.groups() for m in map(ROW.match, f) if m]


def select(rows, selectors):
    """IDs in checklist order; raises ValueError for a selector that matches nothing."""
    chosen = set()
    for s in selectors:
        s = s.upper()
        if s in ("S", "F"):
            found = [i for i, level in rows if level == s]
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
