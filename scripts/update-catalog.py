#!/usr/bin/env python3
"""Update the player-facing bot catalog from a round's tournament JSON (no model needed).

    scripts/update-catalog.py <N>

Reads ai_arena/tournaments/round_<N>_{1v1,2v2,plans}.json, then rewrites in crates/rts-ai/src/lib.rs:
TOURNAMENT_ROUND, the BotProfile variant order (+ #[default] on #1), BotProfile::ALL and elo(); and the
DESIGN.md Section 7 bot table. Playstyle text comes from ai_arena/rounds/round_<N>/styles.json
({"<bot_id>": {"style": "...", "design": "..."}}, written by the Opus catalog job); missing entries keep their
old text. Finally regenerates aiCatalog.ts and the golden files. Does not commit.
"""
import json, os, re, subprocess, sys

n = int(sys.argv[1])
os.chdir(subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True).stdout.strip())
rows = {}
for mode in ("1v1", "2v2"):
    for x in json.load(open(f"ai_arena/tournaments/round_{n}_{mode}.json"))["standings"]:
        if not x["name"].startswith(("hof_", "exp_")):
            rows.setdefault(x["name"], []).append(x)
rank = json.load(open(f"ai_arena/tournaments/round_{n}_plans.json"))["ranking"]
elo = {b: round(sum(x["elo"] for x in rows[b]) / 2) for b in rows}
camel = lambda b: "".join(p.capitalize() for p in b.split("_"))
styles_path = f"ai_arena/rounds/round_{n}/styles.json"
styles = json.load(open(styles_path)) if os.path.exists(styles_path) else {}
if not styles:
    print(f"WARN: {styles_path} missing; keeping old playstyle text")

p = "crates/rts-ai/src/lib.rs"
s = open(p).read()
s = re.sub(r"(pub const TOURNAMENT_ROUND: u32 = )\d+;", rf"\g<1>{n};", s)
variants = "\n".join(("    #[default]\n" if i == 0 else "") + f"    {camel(b)}," for i, b in enumerate(rank))
s, c = re.subn(r"(pub enum BotProfile \{\n).*?(\n\})", lambda m: m.group(1) + variants + m.group(2), s, count=1, flags=re.S)
assert c == 1, "enum BotProfile not found"
allv = "\n".join(f"        Self::{camel(b)}," for b in rank)
s, c = re.subn(r"(pub const ALL: &'static \[BotProfile\] = &\[\n).*?(\n    \];)", lambda m: m.group(1) + allv + m.group(2), s, count=1, flags=re.S)
assert c == 1, "BotProfile::ALL not found"
def fn_body(s, name, fn):
    m = re.search(r"(fn %s\(self\)[^{]*\{\n\s*match self \{\n)(.*?)(\n\s*\}\n\s*\})" % name, s, re.S)
    assert m, name
    return s[:m.start(2)] + fn(m.group(2)) + s[m.end(2):]
s = fn_body(s, "elo", lambda body: "\n".join(f"            Self::{camel(b)} => {elo[b]}," for b in rank))
def style_body(body):
    old = dict(re.findall(r"Self::(\w+) => \"(.*)\",", body))
    return "\n".join(f"            Self::{camel(b)} => \"{styles.get(b, {}).get('style', old.get(camel(b), ''))}\"," for b in rank)
s = fn_body(s, "style", style_body)
open(p, "w").write(s)

p = "DESIGN.md"
s = open(p).read()
s = re.sub(r"\(\[Round \d+\]\(ai_arena/tournaments/round_\d+\.md\)\)", f"([Round {n}](ai_arena/tournaments/round_{n}.md))", s)
m = re.search(r"(\| Profile ID \| Display Name \| Elo \| Playstyle \|\n\| :--- \| :--- \| :---: \| :--- \|\n)((?:\|.*\n)+)", s)
assert m, "DESIGN.md bot table not found"
old = {}
for line in m.group(2).strip().split("\n"):
    c = [x.strip() for x in line.strip("|").split("|")]
    old[c[0].strip("`")] = (re.sub(r"\*\*|\s*\(default\)", "", c[1]).strip(), c[3])
def display_for(b):
    return old[b][0] if b in old else " ".join(p.capitalize() for p in b.split("_"))

def design_for(b):
    return styles.get(b, {}).get("design", old.get(b, ("", ""))[1])

table = "".join(f"| `{b}` | **{display_for(b)}**{' (default)' if i == 0 else ''} | {elo[b]} | {design_for(b)} |\n" for i, b in enumerate(rank))
s = s[:m.start(2)] + table + s[m.end(2):]
open(p, "w").write(s)

env = dict(os.environ, UPDATE_GOLDEN="1", CARGO_INCREMENTAL="0")
for p, t in (("rts-ai", "client_catalog"), ("rts-ai", "golden"), ("rts-server", "view_golden")):
    subprocess.run(["cargo", "test", "-p", p, "--test", t], env=env, check=True, capture_output=True)
print("catalog updated:", ", ".join(f"{b}={elo[b]}" for b in rank))
