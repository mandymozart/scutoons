"""Run: python build.py (writes progress.html next to it, or into $PROGRESS_OUT). Update run.json first.
progress.html in the agents tool's Orchestration design (trial): orders, a selected order with its stages graph,
just built, running now, waiting for you. Data: the board (or its last read) + run.json (the orchestrator's notes)."""
import json, os, re, subprocess, html, datetime, sys, time, tempfile, hashlib, argparse

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.environ.get("PROGRESS_OUT", HERE)
REPO = r"C:\Development\scutoons"
args = argparse.ArgumentParser()
args.add_argument("--watch", action="store_true")
args.add_argument("--ensure-watch", action="store_true")
args.add_argument("--hook", action="store_true")
args.add_argument("--interval", type=int, default=30)
options = args.parse_args()
if options.ensure_watch:
    if options.hook:
        while sys.stdin.buffer.read(65536):
            pass
    detached = {"creationflags": subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP} if os.name == "nt" else {"start_new_session": True}
    subprocess.Popen([sys.executable, os.path.abspath(__file__), "--watch", "--interval", str(max(2, options.interval))], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, cwd=REPO, **detached)
    raise SystemExit(0)
if options.watch:
    lock_path = os.path.join(tempfile.gettempdir(), "scutoons-progress-" + hashlib.sha256(os.path.abspath(OUT).encode()).hexdigest()[:16] + ".lock")
    lock = open(lock_path, "a+b")
    lock.seek(0, os.SEEK_END)
    if not lock.tell():
        lock.write(b"0")
        lock.flush()
    lock.seek(0)
    try:
        if os.name == "nt":
            import msvcrt
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        raise SystemExit("Dashboard watcher already running for " + OUT)
    next_board = 0
    while True:
        env = dict(os.environ, BOARD_CACHE_ONLY="1" if time.monotonic() < next_board else "0")
        try:
            hidden = {"creationflags": subprocess.CREATE_NO_WINDOW} if os.name == "nt" else {}
            result = subprocess.run([sys.executable, os.path.abspath(__file__)], env=env, timeout=90, **hidden)
            if result.returncode:
                print("Dashboard refresh failed; retaining last complete page", flush=True)
        except (OSError, subprocess.TimeoutExpired) as error:
            print("Dashboard refresh failed: " + str(error), flush=True)
        if env["BOARD_CACHE_ONLY"] == "0":
            try:
                remaining = 1800 - max(0, time.time() - os.path.getmtime(os.path.join(HERE, "board-cache.json")))
            except OSError:
                remaining = 0
            next_board = time.monotonic() + (remaining if remaining > 0 else 1800)
        time.sleep(max(2, options.interval))
esc = html.escape
run_path = os.path.join(HERE, "run.json")
run = json.load(open(run_path, encoding="utf-8"))
notes_at = os.path.getmtime(run_path)
rendered_at = time.time()

CACHE = os.path.join(HERE, "board-cache.json")
src = "board"
MAX_AGE = int(os.environ.get("BOARD_MAX_AGE_MIN", "30")) * 60  # GitHub's GraphQL limit is shared: read the board at most every 30 minutes
import time
try:
    if os.path.exists(CACHE) and (os.environ.get("BOARD_CACHE_ONLY") == "1" or time.time() - os.path.getmtime(CACHE) < MAX_AGE):
        raise RuntimeError("cache is fresh")
    out = subprocess.run(["gh", "project", "item-list", "3", "--owner", "mandymozart", "--format", "json", "--limit", "1000"],
                         capture_output=True, text=True, encoding="utf-8", cwd=REPO, check=True, timeout=60).stdout
    items = json.loads(out)["items"]; json.dump(items, open(CACHE, "w", encoding="utf-8"))
except Exception:
    p = CACHE if os.path.exists(CACHE) else os.path.join(os.environ.get("TMP", ""), "items.json")
    d = json.load(open(p, encoding="utf-8")); items = d["items"] if isinstance(d, dict) else d
    src = "board as of " + datetime.datetime.fromtimestamp(os.path.getmtime(p)).strftime("%H:%M")

board = {}
for it in items:
    c = it.get("content") or {}
    if c.get("number"):
        board[c["number"]] = {"status": it.get("status") or "", "title": c.get("title", "")}
# A closed issue is done, whatever the cached board status says — GraphQL is shared, REST is not.
# Closed-issue list cached for 5 minutes alongside the board cache.
closed = set()
CL = os.path.join(HERE, "closed-cache.json")
try:
    if os.path.exists(CL) and time.time() - os.path.getmtime(CL) < 300:
        closed = set(json.load(open(CL, encoding="utf-8")))
    else:
        out = subprocess.run(["gh", "issue", "list", "--repo", "mandymozart/scutoons", "--state", "closed",
                              "--limit", "200", "--json", "number"], capture_output=True, text=True,
                             encoding="utf-8", cwd=REPO, check=True, timeout=30).stdout
        closed = {i["number"] for i in json.loads(out)}
        json.dump(sorted(closed), open(CL, "w", encoding="utf-8"))
except Exception:
    if os.path.exists(CL):
        closed = set(json.load(open(CL, encoding="utf-8")))
# Closed issue = merged = done for review. Board "Done"/"Deployed" stays trusted (really done).
for n in closed:
    e = board.setdefault(n, {"status": "Review on staging", "title": f"#{n}"})
    if e["status"] not in ("Deployed", "Done"):
        e["status"] = "Review on staging"
BUILT = {"Review on staging", "Deployed", "Done"}
over = {n: k for k, ns in run["status"].items() for n in ns}
def _git_common():
    try: return os.path.abspath(os.path.join(REPO, subprocess.run(["git", "rev-parse", "--git-common-dir"], capture_output=True, text=True, cwd=REPO).stdout.strip()))
    except Exception: return os.path.join(REPO, ".git")
GC = _git_common()
git_env = dict(os.environ, GIT_OPTIONAL_LOCKS="0")
live_rows = []
try:
    worktrees = subprocess.run(["git", "worktree", "list", "--porcelain"], cwd=REPO, env=git_env, capture_output=True, text=True, encoding="utf-8", errors="replace", check=True, timeout=10).stdout
    for block in worktrees.strip().split("\n\n"):
        fields = dict(line.split(" ", 1) for line in block.splitlines() if " " in line)
        branch = fields.get("branch", "").removeprefix("refs/heads/")
        lane = next((entry for entry in run["running"] if re.search(r"(?<!\d)" + str(entry["n"]) + r"(?!\d)", branch)), None)
        if not lane:
            continue
        path = fields["worktree"]
        commit = subprocess.run(["git", "log", "-1", "--format=%h%x09%cI%x09%s"], cwd=path, env=git_env, capture_output=True, text=True, encoding="utf-8", errors="replace", check=True, timeout=5).stdout.strip()
        dirty = subprocess.run(["git", "status", "--porcelain", "--untracked-files=normal"], cwd=path, env=git_env, capture_output=True, text=True, encoding="utf-8", errors="replace", check=True, timeout=5).stdout.splitlines()
        live_rows.append(f'<div class="ev"><b>#{lane["n"]}: {esc(branch)}</b><p>{esc(commit)}</p><span class="m">Working tree: {len(dirty)} changed paths. Observed directly from Git; not review or stage acceptance.</span></div>')
except (OSError, subprocess.SubprocessError) as error:
    live_rows.append('<div class="ev">Live Git observation unavailable: ' + esc(str(error)) + '</div>')
live_facts = ''.join(live_rows) or '<div class="ev">No matching worktree evidence available.</div>'
board_at = os.path.getmtime(CACHE if os.path.exists(CACHE) else p)
branch_of = {e.get("branch"): e["n"] for e in run["running"] if e.get("branch")}
def _nums(name):
    name = name.replace("_", "/")
    hit = [n for b, n in branch_of.items() if b and b.replace("_", "/") == name]
    return hit or [int(x) for x in re.findall(r"(?<!\d)(\d{3,4})(?!\d)", name) if int(x) != 1069]
holder = []
try: holder = _nums(open(os.path.join(GC, "heavy-check.lock"), encoding="utf-8").read().strip())
except Exception: pass
waiting_set = set(run["status"].get("waiting", [])) | {e["n"] for e in run["running"] if e.get("state") == "waiting"}
try:
    for f in os.listdir(os.path.join(GC, "heavy-queue")):
        waiting_set |= set(_nums(re.sub(r"^\d+-", "", f)))
except Exception: pass
waiting_set -= set(holder)

def kind(n):
    # claim kind only — where the claim comes from; ticket_state() decides the truth
    if n in over: return over[n]
    s = board.get(n, {}).get("status", "")
    return "built" if s in BUILT else "running" if s == "In progress" else "todo"

def ticket_state(n):
    """The ONE ticket-state resolver. Priority, top wins — every step is a
    verifiable fact, never a free-text claim:
      deployed — board lane Deployed or an explicit run.status deployed list
      built    — issue CLOSED (merged = done for review) or board Done/Review on staging
      you      — waiting-for-owner set
      lock     — queued on the shared heavy-check FIFO
      run      — a lane/mailbox currently observed working on it
      prog     — claimed in progress (board In progress / run.status running), unobserved
      todo     — anything else
    """
    bs = board.get(n, {}).get("status", "")
    if bs == "Deployed" or n in set(run["status"].get("deployed", [])):
        return "deployed"
    if n in closed or bs in ("Done", "Review on staging"):
        return "built"
    if n in owner_set:
        return "you"
    if n in waiting_set:
        return "lock"
    if n in worked:
        return "run"
    if kind(n) == "running":
        return "prog"
    return "todo"

def title(n):
    return run["titles"].get(str(n)) or board.get(n, {}).get("title") or f"#{n}"

COL = {"deployed": "#2f8a57", "built": "#202128", "run": "#6d74f6", "lock": "#e08a2c", "prog": "#b9bdf9", "you": "#a0521c", "todo": "#ececf0"}
ORDER = ["deployed", "built", "run", "lock", "prog", "you", "todo"]
NAME = {"deployed": "deployed", "built": "built, not pushed", "run": "reported active", "lock": "waiting for the lock", "prog": "in progress", "you": "waiting for you", "todo": "to do"}

def counts(states):
    states = list(states)
    return {k: sum(1 for x in states if x == k) for k in ORDER}

def ring(c, size=76, stroke=10, label=True):
    tot = max(1, sum(c.values())); R = (size - stroke) / 2; C = 2 * 3.14159 * R; cx = size / 2
    out = [f'<svg width="{size}" height="{size}" viewBox="0 0 {size} {size}"><circle r="{R}" cx="{cx}" cy="{cx}" fill="none" stroke="#ececf0" stroke-width="{stroke}"/>']
    off = 0
    for k in ORDER[:-1]:
        f = c[k] / tot
        if f: out.append(f'<circle r="{R}" cx="{cx}" cy="{cx}" fill="none" stroke="{COL[k]}" stroke-width="{stroke}" stroke-dasharray="{f*C:.2f} {C:.2f}" stroke-dashoffset="{-off*C:.2f}" transform="rotate(-90 {cx} {cx})"/>')
        off += f
    if label: out.append(f'<text x="{cx}" y="{cx+4}" text-anchor="middle" font-size="{size*0.17:.0f}" font-weight="500" fill="#202128">{round((c["built"]+c["deployed"])/tot*100)}%</text>')
    return "".join(out) + "</svg>"

def members(o):
    if "tickets" in o:
        return {n: k for k, ns in o["tickets"].items() for n in ns}
    if all("tickets" in st for st in o.get("stages", [])) and o.get("stages"):
        return {n: kind(n) for st in o["stages"] for n in st["tickets"]}
    ms = {}
    for n, b in board.items():
        if b["title"].startswith(o["prefix"]) and 1073 <= n <= 1200: ms[n] = kind(n)
    ms = {n: k for n, k in ms.items() if n not in o.get("exclude", [])}
    for n in o["singles"] + list(over):
        if n in o.get("exclude", []): continue
        if n in o["singles"] or (1073 <= n <= 1200 and title(n).startswith(o["prefix"])): ms[n] = kind(n)
    return ms

def stage_of(n):
    m = re.match(r"Unify ([A-Z])(\d)?(-\d)?", title(n))
    if not m: return None
    return "C2" if m.group(1) == "C" and m.group(2) == "2" and m.group(3) else m.group(1)

def lane_snapshot(lane):
    state = lane.get("state", "idle")
    source = "Dispatch record"
    try:
        observed = datetime.datetime.fromisoformat(lane.get("recorded_at", "").replace("Z", "+00:00")).timestamp()
    except (TypeError, ValueError):
        observed = 0
    mailbox = lane.get("mailbox", "")
    marker = lane.get("dispatch_id", "")
    if mailbox and marker and os.path.basename(mailbox) == mailbox:
        path = os.path.join(GC, "lines", mailbox)
        try:
            with open(path, encoding="utf-8", errors="replace") as messages:  # a cp1252 byte from a PowerShell append must not blind the whole lane
                events = []
                for line in messages:
                    event = re.search(re.escape(marker) + r"\s+(ACK|START|PROGRESS|RETURN|BLOCKED|DONE|COMPLETE)\b", line, re.I)
                    if not event:
                        event = re.search(r"\b(ACK|START|PROGRESS|RETURN|BLOCKED|DONE|COMPLETE)\s+" + re.escape(marker) + r"\b", line, re.I)
                    if event:
                        events.append((event.group(1).upper(), line))
            if events:
                event, line = events[-1]
                state = "working" if event in ("ACK", "START", "PROGRESS") else "blocked" if event == "BLOCKED" else "returned"
                stamp = re.search(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})", line)
                observed = datetime.datetime.fromisoformat(stamp.group().replace("Z", "+00:00")).timestamp() if stamp else os.path.getmtime(path)
                source = "Worker mailbox: " + mailbox
        except (OSError, ValueError):
            source = "Mailbox unavailable; dispatch record only"
    # live evidence beyond the mailbox: the lane holds the heavy lock, or its workspace moved (index / HEAD log)
    if state in {"working", "reviewing", "planning"}:
        if lane.get("current") in holder:
            observed, source = rendered_at, source + "; holds the heavy lock"
        ws = os.path.join(run.get("merge_target", {}).get("lanes_root", ""), lane.get("id", ""))
        try:
            gitdir = open(os.path.join(ws, ".git"), encoding="utf-8").read().split("gitdir:", 1)[1].strip()
            moved = max(os.path.getmtime(os.path.join(gitdir, f)) for f in ("index", "HEAD", os.path.join("logs", "HEAD")) if os.path.exists(os.path.join(gitdir, f)))
            if moved > observed:
                observed, source = moved, source + "; lane workspace active"
        except (OSError, IndexError, ValueError):
            pass
    if state in {"working", "reviewing", "planning"} and rendered_at - observed > 1200:
        state = "unverified"
    if state in {"working", "reviewing", "planning"} and lane.get("current") in waiting_set:
        state = "waiting"
        source += "; check queued in shared FIFO"
    if state not in {"working", "reviewing", "planning", "assigned", "waiting", "blocked", "parked", "returned", "unverified", "idle"}:
        state = "idle"
    if state != "parked" and lane.get("current") in closed:
        state = "idle"  # a closed ticket cannot be a lane's live work
    return state, observed, source


owner_set = set(run["status"].get("owner", []))
worked = {e["n"] for e in run["running"] if e.get("state") not in {"parked", "queued", "returned"} and e["n"] not in closed}
for _lane in run.get("lanes", []):
    _cur = _lane.get("current")
    if _cur and _cur not in closed and lane_snapshot(_lane)[0] in {"working", "reviewing", "planning"}:
        worked.add(_cur)

def state(n, k):
    return ticket_state(n)

orders = []
for o in run["orders"]:
    ms = members(o)
    if "tickets" in o:
        ms = {n: (over.get(n) or k) for n, k in ms.items()}
    ms = {n: state(n, k) for n, k in ms.items()}
    c = counts(ms.values())
    orders.append((o, ms, c["built"] + c["deployed"], c["run"], len(ms) - c["built"] - c["deployed"] - c["run"]))

waiting = run["waiting"]
B = sum(x[2] for x in orders); R = sum(x[3] for x in orders); T = sum(x[4] for x in orders)

vendor_color = {}
for lane in run.get("lanes", []):
    col = lane.get("color") or ""
    if not re.fullmatch(r"#[0-9a-fA-F]{3,8}", col):
        continue
    for n in [lane.get("current")] + [q.get("n") for q in lane.get("queue", [])]:
        if n:
            vendor_color.setdefault(int(n), (lane.get("vendor", ""), col))

LOGO = {"claude": "anthropic.svg", "mistral": "mistralai.svg", "codex": "openaigym.svg", "devin": "devin.ico", "deepseek": "deepseek.svg"}

def vlogo(col, vendor="", tip=""):
    src = LOGO.get((vendor or "").lower())
    if src:
        return f'<img class="vlogo" src="{src}" alt="{esc(vendor)}" title="{esc(tip or vendor)}">'
    return f'<i class="vdot" style="background:{col}" title="{esc(tip or vendor)}"></i>'

def vdot(n):
    hit = vendor_color.get(int(n))
    if not hit: return ""
    return vlogo(hit[1], hit[0])

def vdots(numbers):
    seen = {}
    for n in numbers:
        hit = vendor_color.get(int(n))
        if hit: seen[hit] = None
    return "".join(vlogo(col, v) for v, col in seen)

def kpis(c, extra=""):
    cells = "".join(f'<div class="kpi{" warn" if k == "you" else ""}"><b>{c[k]}</b>{f"<small> of {sum(c.values())}</small>" if k == "built" else ""}<span><i class="d" style="background:{COL[k]}"></i>{NAME[k]}</span></div>' for k in ORDER if c[k] or k in ("deployed", "built", "run", "todo"))
    return f'<div class="kpis">{ring(c)}{cells}{extra}</div>'

cards = "".join(
    f'<button class="ocard{" on" if i == 0 else ""}" data-o="{o["id"]}"><div class="oh"><b>{esc(o["title"])}</b><span class="tag">ORDER</span></div>'
    f'<div class="orow">{ring(counts(ms.values()),64,9)}<div><div class="big">{b}<small> of {b+r+t} tickets built</small></div>'
    f'<div class="m">{counts(ms.values())["run"]} running, {counts(ms.values())["lock"]} waiting for the lock, {counts(ms.values())["you"]} waiting for you</div><div class="olanes">{vdots(ms)}</div></div></div><div class="chips"><span class="chip">epic #{o["epic"]}</span>'
    + (f'<span class="chip">{len(o.get("singles",[]))} single tickets</span>' if o.get("singles") else "") + '</div></button>'
    for i, (o, ms, b, r, t) in enumerate(orders))

def stage_of_in(o, n):
    for st in o["stages"]:
        if n in st.get("tickets", []): return st["key"]
    return stage_of(n)

def stage_graph(o, ms):
    W, H, GX, GY = 150, 46, 46, 14
    pos = {s["key"]: s for s in o["stages"]}
    cols = max(s["col"] for s in o["stages"]) + 1; rows = max(s["row"] for s in o["stages"]) + 1
    w = cols * (W + GX); h = rows * (H + GY)
    xy = lambda k: (pos[k]["col"] * (W + GX), pos[k]["row"] * (H + GY))
    lines = []
    for a, z in o["edges"]:
        x1, y1 = xy(a); x2, y2 = xy(z); x1 += W; y1 += H / 2; y2 += H / 2; mx = x2 - GX / 2
        lines.append(f'<path d="M{x1} {y1} H{mx} V{y2} H{x2-6}" fill="none" stroke="#b9bac3" stroke-width="1.3" marker-end="url(#ar-{o["id"]})"/>')
    boxes = []
    for s in o["stages"]:
        ns = [n for n in ms if stage_of_in(o, n) == s["key"]]
        b = sum(1 for n in ns if ms[n] in ("built", "deployed")); r = sum(1 for n in ns if ms[n] in ("run", "lock", "prog"))
        x, y = xy(s["key"]); live = any(ms[n] == "run" for n in ns)
        cls = "done" if ns and b == len(ns) else ("act run" if live else "act" if (r or b) else "")
        boxes.append(f'<div class="st {cls}" data-st="{o["id"]}-{s["key"]}" style="left:{x}px;top:{y}px;width:{W}px;height:{H}px" title="{esc(", ".join(f"#{n} {title(n)}" for n in sorted(ns)))}">'
                     f'<span class="sr">{ring(counts(ms[n] for n in ns),22,4,False)}<small>{b}/{len(ns)}</small></span><span class="stc"><span class="stn">{esc(s["name"])}</span><span class="stvd">{vdots(ns)}</span></span></div>')
    nost = [n for n in ms if not stage_of_in(o, n)]
    nb = sum(1 for n in nost if ms[n] in ("built", "deployed")); nr = sum(1 for n in nost if ms[n] == "run")
    return (f'<div class="graph" style="width:{w}px;height:{h}px"><svg width="{w}" height="{h}"><defs><marker id="ar-{o["id"]}" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L8 4L0 8z" fill="#b9bac3"/></marker></defs>{"".join(lines)}</svg>{"".join(boxes)}</div>' +
            (f'<p class="m">In no stage: <span class="chip">{nb} of {len(nost)} single tickets built, {nr} running</span></p>' if nost else "")), \
           sum(1 for s in o["stages"] if [n for n in ms if stage_of_in(o, n) == s["key"]] and all(ms[n] in ("built", "deployed") for n in ms if stage_of_in(o, n) == s["key"])), len(o["stages"])

def tick(n, ms):
    k = ms[n]; who = next((e["agent"] for e in run["running"] if e["n"] == n), "")
    tip = esc(title(n) + f" ({NAME[k]}{', ' + who if who else ''})")
    icon = "<i class=spin></i>" if k == "run" else "<i class=pause></i>" if k == "lock" else ""
    return f'<span class="pill s-{k}" title="{tip}">{icon}{vdot(n)}#{n}</span>'

def pills(ms):
    return '<div class="chips">' + "".join(tick(n, ms) for n in sorted(ms)) + "</div>"

details = []
for i, (o, ms, b, r, t) in enumerate(orders):
    if "stages" in o:
        g, sb, sn = stage_graph(o, ms)
        extra = f'<div class="sep"></div><div class="kpi"><b>{sb}</b><small> of {sn}</small><span>stages built</span></div><div class="kpi"><b class="lv">{vdots(ms)}</b><span>vendor lanes</span></div>'
        rows = []
        for st in o["stages"]:
            ns = sorted(n for n in ms if stage_of_in(o, n) == st["key"])
            if ns:
                rows.append(f'<div class="tl" data-st="{o["id"]}-{st["key"]}"><span class="tlk">{esc(st["name"])}</span>{"".join(tick(n, ms) for n in ns)}</div>')
        rest = sorted(n for n in ms if not stage_of_in(o, n))
        if rest:
            rows.append(f'<div class="tl"><span class="tlk">In no stage</span>{"".join(tick(n, ms) for n in rest)}</div>')
        body = (f'<div class="sec"><div class="sh"><b>Stages, as the plan cut them</b></div>{g}</div>'
                f'<div class="sec"><div class="sh"><b>Tickets</b></div>{"".join(rows)}</div>')
    else:
        extra = ""; body = f'<div class="sec"><div class="sh"><b>Tickets</b></div>{pills(ms)}</div>'
    holds = f'<div class="sec"><div class="sh"><b>What it holds</b></div><div class="chips"><span class="chip"><em>EPIC</em> {esc(o["title"])} #{o["epic"]}</span>' + \
            (f'<span class="chip"><em>{len(o["singles"])} TICKETS</em> single, in no epic</span>' if o.get("singles") else "") + "</div></div>"
    details.append(f'<section class="card detail" data-d="{o["id"]}"{"" if i == 0 else " hidden"}><div class="ch"><h2>{esc(o["title"])}</h2><span class="tag">ORDER</span></div>'
                   f'{kpis(counts(ms.values()), extra)}{holds}{body}</section>')

STOPS = ["dispatch", "ack", "working", "returned", "review", "built"]
STOP_LABEL = {"dispatch": "mailbox tail", "ack": "watcher · ACK", "working": "working",
              "returned": "returned", "review": "review", "built": "built"}
STOP_OF_STATE = {"working": "working", "reviewing": "review", "planning": "working",
                 "assigned": "dispatch", "waiting": "dispatch", "blocked": "working",
                 "parked": None, "returned": "returned", "unverified": "working", "idle": None}

def lpill(n, col, cls="s-prog", tip="", vendor=""):
    return f'<span class="pill {cls}" style="border-color:{col}" title="{esc(tip)}">{vlogo(col, vendor)}#{n}</span>'

def gate_of(item):
    m = re.search(r"#(\d+)", item.get("note", ""))
    if m: return f"#{m.group(1)}"
    return (item.get("label") or item.get("note") or "")[:40]


def render_pool(lanes):
    labels = {"working": "Working", "reviewing": "Reviewing", "planning": "Planning", "assigned": "Awaiting ACK", "waiting": "Check queued", "blocked": "Blocked", "parked": "Unused", "returned": "Returned", "unverified": "Observation stale", "idle": "Idle"}
    rows = []
    total = 0
    held_total = 0
    for lane in lanes:
        state, observed, source = lane_snapshot(lane)
        queue = lane.get("queue", [])
        total += len(queue)
        held_total += sum(item.get("state") == "held" for item in queue)
        cur_stop = STOP_OF_STATE.get(state, "dispatch")
        cur = lane.get("current")
        raw = lane.get("color") or ""
        col = raw if re.fullmatch(r"#[0-9a-fA-F]{3,8}", raw) else "#999"
        vend = lane.get("vendor") or ""
        stops = []
        for s in STOPS:
            tkts = ""
            if s == "dispatch":
                tkts = "".join(
                    lpill(q["n"], col, "s-lock held" if q.get("state") == "held" else "s-prog",
                          (f'held — {gate_of(q)} — ' if q.get("state") == "held" else "") + q.get("note", "") + ((" — " + q["label"]) if q.get("label") else ""), vend)
                    for q in queue)
            elif s == cur_stop and cur:
                stamp = datetime.datetime.fromtimestamp(observed).strftime("%H:%M") if observed else "unknown"
                tkts = lpill(cur, col, "s-run cur", f'{lane.get("task", "")} — {labels[state]} — {source} — recorded: {stamp}', vend)
            stops.append(f'<div class="stop"><i class="dot" style="border-color:{col}"></i><div class="tkts">{tkts}</div></div>')
        stamp = datetime.datetime.fromtimestamp(observed).strftime("%H:%M") if observed else "unknown"
        rows.append(f'<div class="track" data-lane="{esc(lane["id"])}"><div class="lname" title="{esc(source)} — recorded: {stamp}">{vlogo(col, vend)}<b>{esc(lane["name"])}</b><span class="m lst">{labels[state]}</span></div>'
                    f'<div class="rail">{"".join(stops)}</div></div>')
    header = ('<div class="track"><div class="lname"></div><div class="rail hd">'
              + "".join(f'<div class="stop hd"><label>{STOP_LABEL[s]}</label></div>' for s in STOPS) + '</div></div>')
    tail = f' — {held_total} held' if held_total else ''
    return f'<section class="card vendor-lanes" aria-label="Vendor lanes"><div class="ch"><h2>Vendor lanes</h2><span class="m">{len(lanes)} lanes — Queued: {total}{tail}</span></div><div class="sec tracks">{header}' + ''.join(rows) + '</div></section>'


pool = render_pool(run.get("lanes", []))
vendor_col = {}
for lane in run.get("lanes", []):
    c = lane.get("color") or ""
    if lane.get("vendor") and re.fullmatch(r"#[0-9a-fA-F]{3,8}", c):
        vendor_col.setdefault(lane["vendor"].lower(), c)
def agent_logo(agent):
    names = [v for v in ("claude", "mistral", "devin", "codex") if re.search(r"\b" + v + r"\b", agent or "", re.I)]
    return "".join(vlogo(vendor_col.get(v, "#999"), v, agent) for v in names) or vlogo("#999", "", agent)
def agent_name(agent):
    a = re.sub(r",?\s*(line\s*\d+|[A-Z]\d+|[a-f0-9]{8})\b", "", agent or "", flags=re.I).strip(" ,:+")
    return a or "?"
bl = "".join(f'<div class="ev"><div class="et">{agent_logo(e["agent"])}<b>{esc(e["title"])}</b><span class="ag" title="{esc(e["agent"])}">{esc(agent_name(e["agent"]))}</span></div><p>{esc(e["text"])}</p><span class="m">#{e["n"]}, today {e["time"]}</span></div>' for e in run["built"][:6])
rn = "".join(f'<div class="ev"><div class="et">{"<i class=pause></i>" if e["n"] in waiting_set else "<i class=spin></i>" if e["n"] in worked else ""}{agent_logo(e["agent"])}<b>{esc(e["title"])}</b><span class="ag" title="{esc(e["agent"])}">{esc(agent_name(e["agent"]))}</span>{"<span class=wchip>waiting for the lock</span>" if e["n"] in waiting_set else ""}</div><span class="m">#{e["n"]}, {esc(e["note"])}</span></div>' for e in run["running"])
def wt_row(e):
    m = re.match(r"#(\d+)", e["title"])
    mark = vdot(int(m.group(1))) if m else ""
    return mark, bool(re.search(r"\bowner\b", e["title"] + " " + e["holds"], re.I))

owner_items, other_items = [], []
for e in waiting:
    mark, yours = wt_row(e)
    (owner_items if yours else other_items).append((mark, e))
wt = "".join(f'<div class="ev"><b>{mark}{esc(e["title"])}</b><p>{esc(e["holds"])}</p></div>' for mark, e in other_items)
you = "".join(f'<div class="ev you"><b>{mark}{esc(e["title"])}</b><span class="wchip">owner decision</span><p>{esc(e["holds"])}</p></div>' for mark, e in owner_items)
you_card = (f'<section class="card"><div class="ch"><h2>Waiting on you</h2><span class="m">{len(owner_items)} open</span></div>'
            f'<div class="sec yousec">{you or "<div class=ev><b>Nothing pending</b></div>"}</div></section>')
now = datetime.datetime.now().strftime("%H:%M")

page = f"""<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Orchestration</title><meta http-equiv="refresh" content="30">
<style>
*{{box-sizing:border-box}}body{{margin:0;background:#f1f1f3;color:#202128;font:14px/1.45 system-ui,"Segoe UI",sans-serif}}
header{{display:flex;justify-content:center;align-items:center;gap:14px;padding:12px 16px;background:#fff;border-bottom:1px solid #dcdce2}}
header nav{{display:flex;gap:2px;border:1px solid #dcdce2;border-radius:9px;padding:4px}}header nav span{{padding:5px 12px;font-weight:500}}header nav .on{{background:#eeeff2;border-radius:6px}}
.scope{{font-size:13px;color:#52535c}}
main{{max-width:1320px;margin:16px auto 40px;padding:0 16px;display:grid;gap:14px}}
.card{{background:#fff;border:1px solid #dcdce2;border-radius:10px;min-width:0}}
.ch{{display:flex;justify-content:space-between;align-items:center;padding:14px 18px;border-bottom:1px solid #e6e6ea}}h2{{margin:0;font-size:19px;font-weight:600;letter-spacing:-.02em}}
.tag{{font-size:11px;letter-spacing:.06em;color:#70717b}}.m{{color:#70717b;font-size:12.5px}}
.kpis{{display:flex;align-items:center;gap:30px;padding:16px 18px;border-bottom:1px solid #e6e6ea;flex-wrap:wrap}}
.kpi b{{font-size:24px;font-weight:500}}.kpi small{{color:#70717b}}.kpi span{{display:block;font-size:12.5px;color:#52535c}}.kpi.warn b,.kpi.warn span{{color:#a0521c}}
.sep{{width:1px;align-self:stretch;background:#e6e6ea}}
.d{{display:inline-block;width:8px;height:8px;border-radius:2px;margin-right:5px;vertical-align:middle}}.d.built{{background:#202128}}.d.run{{background:#6d74f6}}.d.todo{{background:#e2e2e7}}.d.wait{{background:#e08a2c}}
.ocards{{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:12px;padding:14px 18px}}
.ocard{{all:unset;cursor:pointer;border:1px solid #dcdce2;border-radius:9px;padding:12px 14px;display:grid;gap:8px}}.ocard.on{{border:2px solid #202128;padding:11px 13px}}
.oh{{display:flex;justify-content:space-between;align-items:center}}.oh b{{font-weight:600}}.orow{{display:flex;align-items:center;gap:14px}}
.big{{font-size:22px;font-weight:500}}.big small{{font-size:13px;color:#52535c;font-weight:400}}
.olanes{{display:flex;gap:5px;align-items:center;margin-top:5px}}.olanes .vlogo{{width:14px;height:14px;margin:0}}
.kpi .lv{{display:flex;gap:5px;align-items:center;min-height:26px}}.kpi .lv .vlogo{{width:18px;height:18px;margin:0}}
.chips{{display:flex;flex-wrap:wrap;gap:6px}}.chip{{border:1px solid #dcdce2;border-radius:99px;padding:1px 9px;font-size:12px;font-weight:500;background:#fff}}.chip em{{font-style:normal;font-size:10.5px;color:#70717b;letter-spacing:.04em;margin-right:3px}}
.sec{{padding:14px 18px;border-bottom:1px solid #e6e6ea;overflow:auto}}.sh{{display:flex;justify-content:space-between;margin-bottom:10px;gap:10px}}.sh b{{font-weight:600}}
.graph{{position:relative;margin:6px 0 10px}}.graph > svg{{position:absolute;inset:0}}
.st{{cursor:pointer;position:absolute;display:flex;align-items:center;gap:10px;border:1px solid #dcdce2;border-radius:8px;background:#fff;padding:4px 10px;font-size:13px;line-height:1.2}}
.st.done{{background:#f4f4f6}}.st.act{{border-color:#6d74f6}}.sr{{display:flex;flex-direction:column;align-items:center;gap:1px;width:28px;flex:none;line-height:1;font-size:10.5px;color:#70717b}}.sr svg{{display:block}}
@keyframes pulse{{0%{{box-shadow:0 0 0 0 #6d74f680}}70%{{box-shadow:0 0 0 7px #6d74f600}}100%{{box-shadow:0 0 0 0 #6d74f600}}}}
@keyframes spin{{to{{transform:rotate(360deg)}}}}
.st.run{{animation:pulse 1.8s infinite}}
.spin{{display:inline-block;width:9px;height:9px;margin-right:5px;border:2px solid #6d74f6;border-right-color:transparent;border-radius:50%;animation:spin .9s linear infinite;vertical-align:-1px}}
.tl[hidden]{{display:none}}
.st.sel{{outline:2px solid #202128;outline-offset:2px}}
.pause{{display:inline-block;width:7px;height:9px;margin-right:5px;border-left:2.5px solid #c98a3c;border-right:2.5px solid #c98a3c;vertical-align:-1px}}
.wchip{{border:1px dashed #c98a3c;color:#8a5a1c;border-radius:99px;padding:0 8px;font-size:11.5px;background:#fff7ed}}
.tl{{display:flex;flex-wrap:wrap;gap:6px;align-items:center;padding:6px 0;border-top:1px solid #f0f0f2}}.tl:first-child{{border:0}}
.tlk{{width:150px;flex:none;font-size:12.5px;color:#52535c;font-weight:500}}
.pill em{{font-style:normal;font-size:11px;color:#70717b}}.pill.built em{{color:#c9cad1}}
.pill{{border:1px solid #dcdce2;border-radius:99px;padding:1px 8px;font-size:12px}}
.pill.s-deployed{{background:#2f8a57;color:#fff;border-color:#2f8a57}}
.pill.s-built{{background:#202128;color:#fff;border-color:#202128}}
.pill.s-run{{background:#eef0ff;border-color:#6d74f6;color:#2b3480;animation:pulse 1.8s infinite}}
.pill.s-lock{{background:#fff7ed;border:1px dashed #e08a2c;color:#8a5a1c}}
.pill.s-prog{{background:#f3f4ff;border-color:#b9bdf9;color:#2b3480}}
.pill.s-you{{background:#fdf6f0;border-color:#a0521c;color:#a0521c}}
.cols{{display:grid;grid-template-columns:repeat(3,minmax(0,1fr))}}.col{{padding:14px 18px;border-right:1px solid #e6e6ea;display:grid;gap:12px;align-content:start}}.col:last-child{{border:0;background:#fdf6f0}}
.col .sh{{margin:0}}.col.w .sh b{{color:#a0521c}}
.ev p{{margin:2px 0}}.et{{display:flex;gap:8px;align-items:center;flex-wrap:wrap}}.et b{{font-weight:600}}.ag{{border:1px solid #dcdce2;border-radius:99px;padding:0 8px;font-size:11.5px;background:#fff}}
.ev{{min-width:0}}.ev b{{overflow-wrap:anywhere}}.ev p{{overflow-wrap:anywhere}}
.col.w .ev{{border-top:1px solid #f0f0f2;padding:8px 0}}
.col.w .ev b{{font-size:12.5px}}
.col.w .ev p{{font-size:12px;color:#52535c;line-height:1.4}}
.yousec{{background:#fdf6f0;display:grid;gap:10px}}
.yousec .ev b{{overflow-wrap:anywhere;color:#a0521c}}
.yousec .ev p{{font-size:12.5px;color:#52535c;line-height:1.45;overflow-wrap:anywhere;margin:3px 0}}
.yousec .wchip{{margin-left:6px}}
.vendor-lanes a{{text-decoration:none}}.vendor-lanes .tlk{{width:7rem}}.vendor-lanes .tl>.m{{font-size:.75rem}}
.vdot{{display:inline-block;width:.75em;height:.75em;border-radius:50%;margin-right:.3em;vertical-align:baseline}}
.lane-vendor{{display:inline-block;width:.7em;height:.7em;border-radius:50%;margin-right:.4em;vertical-align:baseline}}
.vlogo{{width:12px;height:12px;display:inline-block;margin-right:.3em;vertical-align:-2px}}
.lname .vlogo{{width:14px;height:14px;margin-right:.35em}}
.sec.tracks{{display:grid;gap:14px}}
.track{{display:grid;grid-template-columns:120px 1fr;gap:16px;align-items:start}}
.lname{{padding-top:2px;font-size:13px;display:flex;flex-wrap:wrap;align-items:center}}
.lname b{{font-weight:600}}
.lname .lst{{display:block;width:100%;margin-top:1px;font-size:11px}}
.rail{{display:grid;grid-template-columns:repeat(6,1fr);position:relative}}
.rail::before{{content:"";position:absolute;top:11px;left:8px;right:0;border-top:2px solid #c9cad1}}
.rail.hd::before{{display:none}}
.stop{{position:relative;text-align:left;min-height:30px}}
.stop .dot{{position:absolute;top:7px;left:8px;width:8px;height:8px;border-radius:50%;background:#fff;border:2px solid #dcdce2}}
.stop.hd{{min-height:0}}
.stop.hd .dot{{display:none}}
.stop.hd label{{display:block;font-size:10.5px;color:#70717b;letter-spacing:.05em;text-transform:uppercase}}
.tkts{{display:flex;flex-wrap:wrap;gap:8px;align-items:center;min-height:24px}}
.tkts .pill{{position:relative;z-index:1}}
.pill.cur{{box-shadow:0 0 0 3px #6d74f622;font-weight:600}}
.pill.held{{border-style:dashed}}
.stc{{display:flex;flex-direction:column;gap:2px;min-width:0;line-height:1.2}}
.stn{{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}
.stvd{{display:flex;gap:3px;align-items:center}}.stvd .vdot,.stvd .vlogo{{margin:0}}
@media (max-width:900px){{.ocards,.cols{{grid-template-columns:1fr}}.col{{border-right:0;border-bottom:1px solid #e6e6ea}}}}
</style></head><body>
<main>
<section class="card"><div class="sec" id="freshness" data-rendered="{rendered_at}" data-notes="{notes_at}" data-board="{board_at}" role="status"></div></section>
{you_card}
{pool}
<section class="card"><div class="ch"><h2>Orders</h2><span class="m">Page generated: {now}; automatic reload: 30 seconds</span></div>
{kpis(counts([x for o_, ms_, *_ in orders for x in ms_.values()]), extra=f'<div class="sep"></div><div class="kpi"><b>{len(orders)}</b><span>orders</span></div><div class="kpi"><b>{len(run.get("lanes", run["running"]))}</b><span>vendor lanes</span></div>')}
<div class="ocards">{cards}</div></section>
{"".join(details)}
<section class="card"><div class="cols">
<div class="col"><div class="sh"><b>Just built</b><span class="m">last {min(6,len(run["built"]))}</span></div>{bl}</div>
<div class="col"><div class="sh"><b>Reported lane state</b><span class="m">{len(run["running"])} tickets</span></div>{rn}</div>
<div class="col w"><div class="sh"><b>Coordination and gates</b><span class="m">{len(waiting)}</span></div>{wt}</div>
</div></section>
</main>
<script>
const freshness=document.getElementById('freshness');
function updateFreshness(){{
 const now=Date.now()/1000, age=key=>Math.max(0,Math.floor(now-Number(freshness.dataset[key])));
 const stopped=age('rendered')>150, oldNotes=age('notes')>300, oldBoard=age('board')>2100;
 freshness.style.background=stopped?'#ffe5e5':oldNotes||oldBoard?'#fff7ed':'#f0f8f2';
 freshness.textContent=(stopped?'STALE: automatic generation has stopped or failed. ':'')+
 'Generated: '+age('rendered')+'s ago — Notes file saved: '+age('notes')+'s ago'+(oldNotes?' (narrative may be stale)':'')+
 ' — Board snapshot: '+age('board')+'s ago'+(oldBoard?' (stale)':'')+'. A new render does not re-verify the notes.';
}}
updateFreshness();setInterval(updateFreshness,1000);
function selectOrder(id){{document.querySelectorAll('.ocard').forEach(x=>x.classList.toggle('on',x.dataset.o===id));document.querySelectorAll('.detail').forEach(d=>d.hidden=d.dataset.d!==id)}}
try{{const saved=sessionStorage.getItem('scutoons-progress-order');if(saved&&Array.from(document.querySelectorAll('.ocard')).some(c=>c.dataset.o===saved))selectOrder(saved)}}catch(e){{}}
document.querySelectorAll('.ocard').forEach(c=>c.onclick=()=>{{selectOrder(c.dataset.o);try{{sessionStorage.setItem('scutoons-progress-order',c.dataset.o)}}catch(e){{}}}});
document.querySelectorAll('.st[data-st]').forEach(b=>b.onclick=()=>{{const k=b.dataset.st,on=!b.classList.contains('sel'),sec=b.closest('.detail');
sec.querySelectorAll('.st').forEach(x=>x.classList.remove('sel'));if(on)b.classList.add('sel');
sec.querySelectorAll('.tl[data-st]').forEach(r=>r.hidden=on&&r.dataset.st!==k);
try{{sessionStorage.setItem('scutoons-progress-stage:'+sec.dataset.d,on?k:'')}}catch(e){{}}}});
document.querySelectorAll('.detail').forEach(sec=>{{try{{const k=sessionStorage.getItem('scutoons-progress-stage:'+sec.dataset.d),b=Array.from(sec.querySelectorAll('.st[data-st]')).find(x=>x.dataset.st===k);if(b)b.click()}}catch(e){{}}}});
try{{const y=sessionStorage.getItem('scutoons-progress-scroll');if(y)window.scrollTo(0,Number(y))}}catch(e){{}}
window.addEventListener('beforeunload',()=>{{try{{sessionStorage.setItem('scutoons-progress-scroll',String(window.scrollY))}}catch(e){{}}}});
</script></body></html>"""
with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=OUT, prefix=".progress-", suffix=".tmp", delete=False) as output:
    temporary = output.name
    output.write(page)
try:
    os.replace(temporary, os.path.join(OUT, "progress.html"))
finally:
    if os.path.exists(temporary):
        os.unlink(temporary)
print("ok", now, src, [(o["title"], b, r, t) for o, ms, b, r, t in orders], flush=True)
