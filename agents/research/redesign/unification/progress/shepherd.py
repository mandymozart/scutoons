"""The shepherd's mechanical work without a model (#1069, owner 2026-12-08: "orchestration is too expensive").

  take                                 takes the run over between two rounds of the old shepherd; run it in the background
  start                                what a new shepherd needs to know, one screen
  wait                                 sleeps until a lane needs a decision, then prints it; run it in the background
  diff LANE                            size and files of a returned branch
  merge LANE "subject"                 merges the lane's branch into local main, clears its worktree, frees the lane
  free LANE [TASK]                     frees a lane that returned no branch; with TASK the return stays held with that word
  dispatch LANE N TAG "title" < brief  posts a task and records it (Claude lanes: records only, the Agent tool starts them)
  save "message"                       rebuilds the page and the handoff state, commits those files

Nothing here pushes. A lane's return counts as open until merge, free or dispatch settles it, so no session has to remember it.
One session holds the run (`.git/lines/shepherd-holder`); every command that changes something refuses any other.
"""
import datetime, json, os, re, shutil, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", "..", "..", ".."))
LINES = os.path.join(ROOT, ".git", "lines")
LANES = os.path.abspath(os.path.join(ROOT, "..", "scutoons-lanes"))
RUN = os.path.join(HERE, "run.json")
CODE = ["deck", "tools", "shared", "server", "viewer", "creator", "scripts", "package.json", "package-lock.json"]
KEEP_GB, STOP_GB, BATCH_MIN, STUCK_MIN = 80, 25, 10, 55
HOLDER, NEXT = os.path.join(LINES, "shepherd-holder"), os.path.join(LINES, "shepherd-next")
ME = os.environ.get("CLAUDE_CODE_SESSION_ID") or os.environ.get("SHEPHERD_ID") or ""
GONE_MIN = 60
sys.stdout.reconfigure(encoding="utf-8")


def word(path):
    try:
        with open(path, encoding="utf-8") as f:
            return f.read().strip()
    except OSError:
        return ""


def write(path, text):
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        f.write(text)
    os.replace(path + ".tmp", path)


def hold():
    """Only the holder goes on; each call is its sign of life."""
    if not ME or word(HOLDER) != ME:
        sys.exit("RELIEVED: another shepherd holds the run. Change nothing more, say so in one line and end.")
    os.utime(HOLDER)


def take():
    if not ME:
        sys.exit("no session id: set SHEPHERD_ID")
    if word(HOLDER) != ME:
        write(NEXT, ME)
    while word(HOLDER) != ME:
        if word(NEXT) != ME:
            sys.exit("a newer shepherd asked for the run: end here")
        if not word(HOLDER) or time.time() - os.path.getmtime(HOLDER) > GONE_MIN * 60:
            write(HOLDER, ME)
            os.remove(NEXT)
            break
        time.sleep(5)
    print("The run is yours.")


def git(*args, cwd=ROOT, check=False):
    r = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if check and r.returncode:
        sys.exit(f"git {' '.join(args)}\n{r.stdout}{r.stderr}")
    return r


def load():
    with open(RUN, encoding="utf-8") as f:
        return json.load(f)


def store(run):
    with open(RUN + ".tmp", "w", encoding="utf-8", newline="\n") as f:
        json.dump(run, f, ensure_ascii=False, indent=1)
    os.replace(RUN + ".tmp", RUN)


def lane_of(run, name):
    return next((l for l in run["lanes"] if l["id"] == name), None) or sys.exit(f"no lane {name}")


def outcome(lane):
    """The last RETURN or BLOCKED line of the lane's present dispatch."""
    path, marker = os.path.join(LINES, lane.get("mailbox") or "-"), lane.get("dispatch_id")
    if not marker or not os.path.exists(path):
        return None
    with open(path, encoding="utf-8", errors="replace") as f:
        hits = [l.strip() for l in f if re.match(rf"(\S+ )?(ACK|PROGRESS|RETURN|BLOCKED) {re.escape(marker)}(\s|$)", l)]
    return hits[-1] if hits and re.match(r"(\S+ )?(RETURN|BLOCKED) ", hits[-1]) else None


def open_returns(run):
    return [(l, o) for l in run["lanes"] if l.get("state") in ("working", "dispatched") and (o := outcome(l))]


def free_gb():
    return shutil.disk_usage(ROOT).free // 2**30


def branch_of(lane):
    path = os.path.join(LANES, lane["id"])
    return git("branch", "--show-current", cwd=path).stdout.strip() if os.path.isdir(path) else ""


def facts(lane):
    branch = branch_of(lane)
    if not branch:
        return "no worktree"
    base = git("merge-base", "main", branch).stdout.strip()
    moved = git("diff", "--name-only", base, "main", "--", *CODE).stdout.split()
    tree = git("merge-tree", "--write-tree", "--name-only", "main", branch)
    dirty = git("status", "--short", cwd=os.path.join(LANES, lane["id"])).stdout.strip()
    size = git("diff", "--shortstat", base, branch).stdout.strip() or "no commits"
    areas = sorted({"/".join(m.split("/")[:2]) for m in moved})
    return (f"{branch}: {size}; {'CONFLICTS' if tree.returncode else 'merges'}; {'DIRTY' if dirty else 'clean'}; "
            + (f"main moved in {', '.join(areas[:8])}" if moved else "main's code did not move, the lane's checks stand"))


def tell(returns, width=700):
    for lane, line in returns:
        print(f"[{lane['id']} #{lane.get('current')}] {line[:width]}\n   {facts(lane)}")


def stuck():
    lock = os.path.join(ROOT, ".git", "heavy-check.lock")
    try:
        age = (time.time() - os.path.getmtime(lock)) / 60
    except OSError:
        return None
    return f"BUILD held for {age:.0f} minutes" if age > STUCK_MIN else None


def lock_status():
    return subprocess.run(["node", os.path.join(ROOT, "scripts", "heavy-lock.mjs"), "status"], capture_output=True, text=True, encoding="utf-8").stdout.strip()


def wait():
    first = None
    while True:
        hold()
        if word(NEXT) not in ("", ME):  # the next one finds open returns by itself
            write(HOLDER, word(NEXT))
            os.remove(NEXT)
            hold()
        returns, alarm = open_returns(load()), stuck()
        if free_gb() < STOP_GB:
            alarm = f"DISK {free_gb()} GB free"
        first = (first or time.time()) if returns else None
        blocked = any(re.match(r"(\S+ )?BLOCKED ", line) for _, line in returns)
        if alarm or blocked or (first and time.time() - first >= BATCH_MIN * 60):
            if alarm:
                print(alarm + "\n" + lock_status())
            return tell(returns)
        time.sleep(30)


def start():
    run = load()
    print(f"main {git('log', '-1', '--format=%h %s', 'main').stdout.strip()}; "
          f"{git('rev-list', '--count', 'origin/main..main').stdout.strip()} commits not pushed; C: {free_gb()} GB free")
    for l in run["lanes"]:
        if l.get("state") != "parked":
            queue = "; next " + ", ".join(f"#{q['n']} {q.get('note', '')}".strip() for q in l["queue"]) if l.get("queue") else ""
            print(f"- {l['id']}: {l.get('state')} #{l.get('current')} {l.get('task', '')}{queue}")
    print("Owner's answers awaited:", "; ".join(w["title"] for w in run.get("waiting", [])) or "none")
    print("Builds:", lock_status())
    print("Open returns:")
    tell(open_returns(run), 300)


def settle(lane, state="idle", task=""):
    lane.update(state=state, task=task, recorded_at=datetime.datetime.now().astimezone().isoformat(timespec="seconds"))
    if state == "idle":
        lane.update(current=None, dispatch_id="")


def merge(name, subject):
    run = load()
    lane = lane_of(run, name)
    branch = branch_of(lane) or sys.exit(f"{name} has no worktree")
    if git("branch", "--show-current").stdout.strip() != "main" or os.path.exists(os.path.join(ROOT, ".git", "MERGE_HEAD")):
        sys.exit("the main checkout is not on main, or a merge is open")
    if git("status", "--porcelain", cwd=os.path.join(LANES, name)).stdout.strip():
        sys.exit(f"{name} is not clean")
    if git("merge-base", "--is-ancestor", branch, "main").returncode:
        if git("merge-tree", "--write-tree", "main", branch).returncode:
            sys.exit(f"{branch} conflicts with main")
        git("merge", "--no-ff", "-q", branch, "-m", subject, check=True)
    print(git("log", "-1", "--format=%h %s").stdout.strip())
    print(subprocess.run([sys.executable, os.path.join(LINES, "clear-merged-worktrees.py"), name], capture_output=True, text=True).stdout.strip())
    if not os.path.exists(os.path.join(LANES, name)):
        git("branch", "-d", branch)
    if free_gb() < KEEP_GB:  # owner, 2026-12-08: a lane keeps its build while C: has over 80 GB free
        subprocess.run("npm run -s deck:target -- --clear", cwd=ROOT, shell=True)
    n = lane.get("current")
    run["running"] = [e for e in run["running"] if e["n"] != n]
    settle(lane)
    store(run)
    print(f"{name} is free; C: {free_gb()} GB free")


def free(name, task=""):
    run = load()
    settle(lane_of(run, name), "returned" if task else "idle", task)
    store(run)


def dispatch(name, n, tag, title):
    run = load()
    lane = lane_of(run, name)
    brief = sys.stdin.read().strip()
    marker = f"list-{datetime.date.today():%Y%m%d}-{name}-{tag}"
    if lane.get("state") in ("working", "dispatched"):
        sys.exit(f"{name} still has {lane['dispatch_id']}")
    if lane["vendor"] != "Claude":  # a Claude watcher polls to-claude.md and would start the task twice
        box = os.path.join(LINES, f"to-{lane['vendor'].lower()}.md")
        with open(box, encoding="utf-8") as f:
            if marker in f.read():
                sys.exit(f"{marker} was posted before")
        with open(box, "a", encoding="utf-8", newline="\n") as f:
            f.write(f"\n\n## {marker} — #{n} — {lane['name']}: {title}\nCommon brief: C:/Development/scutoons/.git/lines/cheap-lane-brief.md. Lane {name}. {brief} Refs #{n}.\n")
    settle(lane, "dispatched", f"#{n} {title}")
    lane.update(current=int(n), dispatch_id=marker)
    run["running"] = [e for e in run["running"] if e["n"] != int(n)] + [{"n": int(n), "state": "running", "title": title, "agent": lane["name"], "note": ""}]
    store(run)
    print(marker)


def save(message):
    for script in ("build.py", "handover_state.py"):
        r = subprocess.run([sys.executable, os.path.join(HERE, script)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")
        if r.returncode:
            sys.exit(script + "\n" + r.stderr[-800:])
    rel = os.path.relpath(HERE, ROOT).replace(os.sep, "/")
    git("commit", "-q", "-m", message, "--", "agents/HANDOFF.md", f"{rel}/run.json", f"{rel}/closed-cache.json", check=True)
    print(git("log", "-1", "--format=%h %s").stdout.strip())


if __name__ == "__main__":
    commands = {"take": take, "start": start, "wait": wait, "merge": merge, "free": free, "dispatch": dispatch, "save": save,
                "diff": lambda name: print(git("diff", "--stat", f"main...{branch_of(lane_of(load(), name))}").stdout)}
    if len(sys.argv) < 2 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    if sys.argv[1] in ("merge", "free", "dispatch", "save"):
        hold()
    commands[sys.argv[1]](*sys.argv[2:])
