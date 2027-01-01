#!/usr/bin/env python3
"""Rotate the dual Hall of Fame for round N (no model needed).

    scripts/rotate-hof.py <N> <winner_bot> <commit>

The Round N-1 winner `<winner_bot>` as of `<commit>` becomes hof_prev1.
If `<winner_bot>` is a different bot line than the previous hof_prev1, hof_prev1 moves to hof_prev2.
If `<winner_bot>` is the same bot line (repeat winner), existing hof_prev2 is kept so both HoF
slots are never occupied by the same bot line.
Also updates crates/rts-arena/src/policy.rs and docs/WORKER_PLAYBOOK.md. Does not commit.
"""
import json, os, re, shutil, subprocess, sys

def sh(*a, **k):
    return subprocess.run(a, check=True, capture_output=True, text=True, **k).stdout

def info(d):
    src = open(f"{d}/mod.rs").read()
    hid = re.search(r"fn id\(&self\) -> &'static str \{\s*\"([^\"]+)\"", src).group(1)
    disp = re.search(r"fn display_name\(&self\) -> &'static str \{\s*\"([^\"]+)\"", src).group(1)
    k = int(re.match(r"hof_r(\d+)_", hid).group(1))
    bot = re.search(r"R\d+ #1 (\w+)\)", disp).group(1)
    commit = (re.search(r"@ `([0-9a-f]+)`", src) or [None, "unknown"])[1]
    return dict(id=hid, k=k, short=hid.split("_", 2)[2], bot=bot, commit=commit)

def header_block(src):
    lines = src.split("\n")
    i = 0
    while i < len(lines) and lines[i].startswith("//!"):
        i += 1
    return i, lines

def set_header(path, header):
    src = open(path).read()
    i, lines = header_block(src)
    open(path, "w").write(header.rstrip("\n") + "\n" + "\n".join(lines[i:]))

def subfn(src, fn, value):
    pat = re.compile(r"(fn %s\(&self\) -> &'static str \{\s*)\"[^\"]*\"" % fn)
    new, n = pat.subn(lambda m: m.group(1) + '"' + value + '"', src)
    assert n == 1, f"fn {fn} not found"
    return new

def rewrite_rs_tree(root_dir, old_prefix, new_prefix):
    for dirpath, _, filenames in os.walk(root_dir):
        for fn in filenames:
            if fn.endswith(".rs"):
                fp = os.path.join(dirpath, fn)
                src = open(fp).read()
                if old_prefix in src:
                    open(fp, "w").write(src.replace(old_prefix, new_prefix))

def main():
    n, bot, commit = int(sys.argv[1]), sys.argv[2], sys.argv[3]
    root = sh("git", "rev-parse", "--show-toplevel").strip()
    os.chdir(root)
    k = n - 1
    short = bot.split("_")[0]
    new_id = f"hof_r{k}_{short}"
    p1, p2 = "crates/rts-ai/src/hof_prev1", "crates/rts-ai/src/hof_prev2"
    old1, old2 = info(p1), info(p2)
    assert old1["id"] != new_id, f"{new_id} is already hof_prev1; refusing to rotate twice"
    full = sh("git", "rev-parse", "--short", commit).strip()

    # 1. Keep both HoF slots on distinct bot lines: on a repeat winner, keep existing hof_prev2
    keep_prev2 = old1["bot"] == bot
    if keep_prev2:
        shutil.rmtree(p1)
    else:
        shutil.rmtree(p2)
        shutil.move(p1, p2)
        rewrite_rs_tree(p2, "crate::hof_prev1", "crate::hof_prev2")
        for f in os.popen(f"grep -rln 'crate::hof_prev1' {p2}").read().split():
            sys.exit(f"ERROR: {f} still references crate::hof_prev1")
        set_header(f"{p2}/mod.rs",
            f"//! Frozen Hall-of-Fame anchor `hof:prev2` (`{old1['id']}`): Round {old1['k']} #1 `{old1['bot']}` @ `{old1['commit']}`.\n//!\n"
            "//! Winner of the round before `hof:prev1`; its Elo floats.\n"
            "//! It is frozen, so `rts-arena evolve` never tunes it. Do not edit.\n"
            "//! Gated behind the `hof_anchors` Cargo feature so routine worker builds stay fast.")
        s = open(f"{p2}/mod.rs").read().replace("HoF Prev1 (", "HoF Prev2 (")
        open(f"{p2}/mod.rs", "w").write(s)

    # 2. snapshot the winner as hof_prev1
    os.makedirs(p1)
    base = f"crates/rts-ai/src/competitors/{bot}/"
    for path in sh("git", "ls-tree", "-r", "--name-only", full, base).split():
        rel = path[len(base):]
        if rel == "NOTES.md":
            continue
        dest = f"{p1}/{rel}"
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        open(dest, "w").write(sh("git", "show", f"{full}:{path}"))
    genome = json.load(open(f"{p1}/genome.json")) if os.path.exists(f"{p1}/genome.json") else {"genes": {}}
    gtxt = ("is empty, so the defaults below are used" if not genome.get("genes")
            else f"holds the values evolved for Round {k}")
    set_header(f"{p1}/mod.rs",
        f"//! Frozen Hall-of-Fame anchor `hof:prev1` (`{new_id}`): Round {k} #1 `{bot}` @ `{full}`.\n//!\n"
        "//! Most recent winner: arena Elo is anchored on it at `1900.0`.\n"
        f"//! This is the exact Round {k} tournament version (including its evolved genome, if any).\n"
        "//! It is frozen, so `rts-arena evolve` never tunes it. Do not edit.\n"
        "//! Gated behind the `hof_anchors` Cargo feature so routine worker builds stay fast.")
    src = open(f"{p1}/mod.rs").read()
    src = subfn(src, "id", new_id)
    src = subfn(src, "display_name", f"HoF Prev1 (R{k} #1 {bot})")
    src, c = re.subn(r'(genome\.name = )"[^"]*"', lambda m: m.group(1) + f'"{new_id}"', src)
    if c == 0:
        print("note: no genome.name assignment in mod.rs (fine for refactored bots)")
    open(f"{p1}/mod.rs", "w").write(src)
    if os.path.exists(f"{p1}/genes.rs"):
        set_header(f"{p1}/genes.rs",
            f"//! Frozen gene table of `{new_id}`; `genome.json` {gtxt}.\n"
            "//! Do not edit: changing a default would change how the anchor plays.")
    rewrite_rs_tree(p1, f"crate::competitors::{bot}", "crate::hof_prev1")
    for f in os.popen(f"grep -rln 'competitors::{bot}' {p1}").read().split():
        sys.exit(f"ERROR: {f} still references crate::competitors::{bot}")

    # 3. policy.rs: old1 -> new (and old2 -> old1 unless keeping old2 for distinct bot lines)
    pol = "crates/rts-arena/src/policy.rs"
    s = open(pol).read()
    def swap(s, old, new):
        return (s.replace(f"hof:r{old['k']}_{old['short']}", f"hof:r{new[0]}_{new[1]}")
                 .replace(old["id"], f"hof_r{new[0]}_{new[1]}"))
    s = swap(s, old1, (k, short))
    if not keep_prev2:
        s = swap(s, old2, (old1["k"], old1["short"]))
    open(pol, "w").write(s)
    # Names of another length wrap differently, and the pre-commit hook checks that
    subprocess.run(["rustfmt", pol], check=True)

    # 4. WORKER_PLAYBOOK.md wording
    pb = "docs/WORKER_PLAYBOOK.md"
    s = open(pb).read()
    repls = [(f"(`{old1['id']}`, Round {old1['k']} #1 `{old1['bot']}`)", f"(`{new_id}`, Round {k} #1 `{bot}`)")]
    if not keep_prev2:
        repls.append((f"(`{old2['id']}`, Round {old2['k']} #1 `{old2['bot']}`", f"(`{old1['id']}`, Round {old1['k']} #1 `{old1['bot']}`"))
    for old, new in repls:
        if old not in s:
            print(f"WARN: playbook text not found: {old}")
        s = s.replace(old, new, 1)
    open(pb, "w").write(s)
    if keep_prev2:
        print(f"Rotated (kept hof_prev2 for distinct bot lines): hof_prev1={new_id}@{full}, hof_prev2={old2['id']}")
    else:
        print(f"Rotated: hof_prev1={new_id}@{full}, hof_prev2={old1['id']}")

main()
