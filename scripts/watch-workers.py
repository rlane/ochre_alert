#!/usr/bin/env python3
"""Wait for arena workers to finish, printing their progress (used by scripts/run-round.sh).

  scripts/watch-workers.py <round> <bot_id>=<path_prefix> ...

run-round.sh writes these files: <path_prefix>.pid is the worker's first run, <path_prefix>.nudge.pid its second one,
which not every worker gets, and <path_prefix>.finish.pid the process that waits for both.

Every poll prints new model thoughts; every ROUND_STATUS_INTERVAL seconds (default 60), and whenever a run starts or ends,
prints one status line per worker. "steps" are model responses; "evals" is the arena-worker.sh budget counter.
Transcripts are located through the ids the launchers save in ai_arena/{claude,gemini}_sessions/.
"""
import datetime, glob, json, os, re, sys, time

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CLAUDE_HOME = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.expanduser("~/.claude")
AGY_HOME = os.path.expanduser("~/.gemini/antigravity-cli")
POLL_SECS = 2
STATUS_SECS = float(os.environ.get("ROUND_STATUS_INTERVAL", "60"))


def read(path):
    try:
        with open(path, errors="replace") as f:
            return f.read()
    except OSError:
        return ""


def pid_alive(pid):
    stat = read(f"/proc/{pid}/stat")
    return bool(stat) and stat.rsplit(")", 1)[1].split()[0] not in "ZX"


def max_budget():
    if os.environ.get("ARENA_MAX_GAMES"):
        return ("games", os.environ["ARENA_MAX_GAMES"])
    env_txt = read(f"{REPO}/ai_arena/current_leaders.env")
    mg = re.search(r"^MAX_GAMES=(\d+)", env_txt, re.M)
    if mg:
        return ("games", mg.group(1))
    if os.environ.get("ARENA_MAX_EVALS"):
        return ("evals", os.environ["ARENA_MAX_EVALS"])
    me = re.search(r"^MAX_EVALS=(\d+)", env_txt, re.M)
    return ("games", str(int(me.group(1)) * 64)) if me else ("games", "512")


def find_transcript(bot):
    sid = read(f"{REPO}/ai_arena/claude_sessions/{bot}.session_id").strip()
    if sid:
        return next(iter(glob.glob(f"{CLAUDE_HOME}/projects/*/{sid}.jsonl")), None)
    # agy picks its own conversation id, and logs it as soon as the conversation starts.
    m = re.search(r"(?:Created|Streaming) conversation ([0-9a-f-]{36})", read(f"{REPO}/ai_arena/gemini_sessions/{bot}.agy.log"))
    cid = m.group(1) if m else read(f"{REPO}/ai_arena/gemini_sessions/{bot}.conversation_id").strip()
    return f"{AGY_HOME}/brain/{cid}/.system_generated/logs/transcript_full.jsonl" if cid else None


def describe_tool(name, args):
    args = args if isinstance(args, dict) else {}
    for key in ("command", "CommandLine", "file_path", "Path", "pattern"):
        if args.get(key):
            return f"{name}: {' '.join(str(args[key]).split())}"
    return name


class Worker:
    """One run of a bot."""

    def __init__(self, bot, pid_file, is_nudge=False):
        self.bot = bot
        self.is_nudge = is_nudge
        self.pid = int(read(pid_file) or 0)  # there is none if the worker was never launched
        self.started = os.path.getmtime(pid_file) if self.pid else time.time()
        self.alive = True
        self.file = None
        self.partial = b""
        self.tokens = {}  # response id -> output tokens
        self.steps = set()
        self.activity = "starting"
        self.last_event = self.started

    def new_thoughts(self):
        """Consume new transcript lines, returning the thoughts in them."""
        if self.file is None:
            path = find_transcript(self.bot)
            # A transcript untouched since launch belongs to an earlier round.
            if not path or not os.path.exists(path) or os.path.getmtime(path) < self.started:
                return []
            self.file = open(path, "rb")
        data = self.file.read()
        if not data:
            return []
        self.last_event = os.fstat(self.file.fileno()).st_mtime
        *lines, self.partial = (self.partial + data).split(b"\n")
        thoughts = []
        for line in lines:
            try:
                event = json.loads(line)
            except ValueError:
                continue
            if isinstance(event, dict):
                new = self.agy_event(event) if "step_index" in event else self.claude_event(event)
                # A resumed session's transcript starts with thoughts from before this launch.
                if new and event_time(event) >= int(self.started):
                    thoughts += new
        return [t.strip() for t in thoughts if t and t.strip()]

    def claude_event(self, event):
        msg = event.get("message")
        if event.get("type") == "user":
            self.activity = "thinking"
        if event.get("type") != "assistant" or not isinstance(msg, dict):
            return []
        # One response spans several lines, each repeating the response's usage.
        mid = msg.get("id")
        self.steps.add(mid)
        self.tokens[mid] = max(self.tokens.get(mid, 0), (msg.get("usage") or {}).get("output_tokens") or 0)
        thoughts = []
        for block in msg.get("content") or []:
            if block.get("type") == "thinking":
                thoughts.append(block.get("thinking"))
            elif block.get("type") == "tool_use":
                self.activity = describe_tool(block.get("name"), block.get("input"))
            elif block.get("type") == "text":
                self.activity = "responding"
        return thoughts

    def agy_event(self, event):
        step = event["step_index"]
        self.tokens[step] = max(self.tokens.get(step, 0), event.get("output_tokens") or 0)
        if event.get("type") != "PLANNER_RESPONSE":
            self.activity = "thinking"
            return []
        seen = step in self.steps
        self.steps.add(step)
        calls = event.get("tool_calls") or []
        self.activity = describe_tool(calls[-1].get("name"), calls[-1].get("args")) if calls else "responding"
        return [] if seen else [event.get("thinking")]

    def status(self, round_n, budget):
        kind, limit = budget
        games_used = read(f"/tmp/rts_arena_budget_r{round_n}_{self.bot}.games").strip()
        evals_used = read(f"/tmp/rts_arena_budget_r{round_n}_{self.bot}.count").strip() or "0"
        if kind == "games" and games_used:
            budget_str = f"games {games_used}/{limit}"
        else:
            budget_str = f"evals {evals_used}/{limit}"
        if self.alive:
            state, detail = "nudged" if self.is_nudge else "running", f"{self.activity[:70]} ({max(0, int(time.time() - self.last_event))}s ago)"
        else:
            state, detail = "exited", ""
        counts = (f"{len(self.steps):>4} steps {sum(self.tokens.values()):>8,} output tokens" if self.file
                  else f"{'(no transcript)':>33}")
        return clean(f"  {self.bot:<12} {state:<8}{counts}  {budget_str}  {detail}".rstrip())


def event_time(event):
    stamp = event.get("timestamp") or event.get("created_at")
    return datetime.datetime.fromisoformat(stamp.replace("Z", "+00:00")).timestamp() if stamp else time.time()


def clean(text):
    return "".join(c for c in text if c in "\n\t" or c.isprintable())


def main():
    args = sys.argv[1:]
    round_n, prefixes = args[0], dict(a.split("=", 1) for a in args[1:])
    workers = [Worker(bot, f"{prefix}.pid") for bot, prefix in prefixes.items()]
    finishers = [int(read(f"{prefix}.finish.pid")) for prefix in prefixes.values()]
    limit = max_budget()
    launch = min(w.started for w in workers)
    next_status = 0.0
    while True:
        changed = False
        # Look before reading the workers, so that the last pass sees everything they left.
        finished = not any(pid_alive(pid) for pid in finishers)
        for i, w in enumerate(workers):
            # Check liveness before reading, so an exiting worker's last lines are not missed.
            alive = w.alive and pid_alive(w.pid)
            for t in w.new_thoughts():
                print(f"[{time.strftime('%H:%M:%S')}] {w.bot} thought:\n    " + clean(t).replace("\n", "\n    "))
            changed |= w.alive != alive
            w.alive = alive
            nudge_file = f"{prefixes[w.bot]}.nudge.pid"
            if not alive and not w.is_nudge and read(nudge_file).strip():
                workers[i] = Worker(w.bot, nudge_file, is_nudge=True)
                changed = True
        if changed or finished or time.time() >= next_status:
            mins, secs = divmod(int(time.time() - launch), 60)
            print(f"--- [{time.strftime('%H:%M:%S')}] workers, {mins}m{secs:02d}s since launch ---")
            for w in workers:
                print(w.status(round_n, limit))
            next_status = time.time() + STATUS_SECS
        sys.stdout.flush()
        if finished:
            return
        time.sleep(POLL_SECS)


if __name__ == "__main__":
    main()
