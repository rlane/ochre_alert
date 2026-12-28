#!/usr/bin/env python3
"""League standings of round N: strength, and how good and how different the plans of a bot are.

    scripts/score-round.py <N>

Reads ai_arena/tournaments/round_<N>_{1v1,2v2}.json and the plan reports in
ai_arena/rounds/round_<N>/plans_<bot_id>.json (`rts-arena plans --json-out`). Writes
ai_arena/tournaments/round_<N>_plans.{json,md}. Does not commit.

    league score = (tournament score + score of the worst plan) / 2 - 10 for each missing plan

Every bot needs three plans that an opponent can tell apart. Lookalikes count as one.
"""
import json, sys

WANTED_PLANS = 3
MISSING_PLAN_COST = 10.0

n = int(sys.argv[1])
base = f"ai_arena/tournaments/round_{n}"
scores = {}
for mode in ("1v1", "2v2"):
    with open(f"{base}_{mode}.json") as f:
        for x in json.load(f)["standings"]:
            if not x["name"].startswith(("hof_", "exp_")):
                scores.setdefault(x["name"], []).append(100 * x["avg_score"])

bots = {}
for bot, both in scores.items():
    with open(f"ai_arena/rounds/round_{n}/plans_{bot}.json") as f:
        report = json.load(f)
    strength = sum(both) / len(both)
    worst = min(report["plans"], key=lambda p: p["score"])
    missing = max(0, WANTED_PLANS - report["different"])
    league = (strength + 100 * worst["score"]) / 2 - MISSING_PLAN_COST * missing
    bots[bot] = {"league": league, "strength": strength, "worst": worst["name"], "missing": missing, **report}
ranking = sorted(bots, key=lambda b: -bots[b]["league"])
with open(f"{base}_plans.json", "w") as f:
    json.dump({"round": n, "ranking": ranking, "bots": bots}, f, indent=1)
    f.write("\n")

out = [
    f"# League standings of Round {n}",
    "",
    "League score = (tournament score + score of the worst plan) / 2, minus "
    f"{MISSING_PLAN_COST:.0f} for each plan short of {WANTED_PLANS} different ones. "
    "A timeout scores at most 25 for the side ahead and 0 for the other.",
    "",
    "| Rank | Competitor | League score | Tournament score | Worst plan | Different plans |",
    "| :---: | :--- | :---: | :---: | :--- | :---: |",
]
for i, bot in enumerate(ranking, 1):
    b = bots[bot]
    worst = 100 * min(p["score"] for p in b["plans"])
    out.append(f"| #{i} | `{bot}` | **{b['league']:.1f}** | {b['strength']:.1f} | `{b['worst']}` {worst:.1f} "
               f"| {b['different']} of {WANTED_PLANS} |")
out += ["", "## Plans", "", "| Plan | Score | Timeouts | Closest to | An opponent can tell them apart | What it does |",
        "| :--- | :---: | :---: | :--- | :---: | :--- |"]
for bot in ranking:
    for p in bots[bot]["plans"]:
        apart = "-" if p["closest"] is None else "yes" if p["is_different"] else "**no**"
        out.append(f"| `{bot}#{p['name']}` | {100 * p['score']:.1f} ± {100 * p['standard_error']:.1f} "
                   f"| {100 * p['timeouts'] / p['games']:.0f}% "
                   f"| {p['closest'] or '-'} | {apart} | {p['summary']} |")
with open(f"{base}_plans.md", "w") as f:
    f.write("\n".join(out) + "\n")
print("\n".join(out))
