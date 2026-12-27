#!/usr/bin/env python3
"""Print the names of a bot's game plans in order, one per line.

    scripts/plan-names.py <bot_id> [<git-ref>]    # of the working tree, or as of a commit

Reads the source, so it needs no build. Finds `Plan { name: "..."` with the name written out.
"""
import re, subprocess, sys

folder = f"crates/rts-ai/src/competitors/{sys.argv[1]}/"
ref = sys.argv[2] if len(sys.argv) > 2 else None


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


if ref:
    files = [f for f in git("ls-tree", "-r", "--name-only", ref, folder).split() if f.endswith(".rs")]
    sources = [git("show", f"{ref}:{f}") for f in files]
else:
    import glob
    sources = [open(f).read() for f in sorted(glob.glob(folder + "**/*.rs", recursive=True))]
for source in sources:
    print(*re.findall(r'\bPlan\s*\{\s*name:\s*"([^"]+)"', source), sep="\n", end="")
    if re.search(r'\bPlan\s*\{\s*name:\s*"', source):
        print()
