"""Refresh the STATE block of agents/HANDOFF.md from run.json and git (the shepherd's per-cycle handover, #1069)."""
import datetime, json, os, re, subprocess
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", "..", "..", ".."))
run = json.load(open(os.path.join(HERE, "run.json"), encoding="utf-8"))
git = lambda *a: subprocess.run(["git", "-C", ROOT, *a], capture_output=True, text=True, encoding="utf-8").stdout.strip()
lines = [f"STATE {datetime.datetime.now().astimezone().isoformat(timespec='minutes')} — main {git('rev-parse', '--short', 'main')}, not pushed",
         "Lanes (state, ticket, task, dispatch → next in queue):"]
for l in run["lanes"]:
    q = ", ".join(f"#{x['n']} {x.get('note', '')}".strip() for x in l.get("queue", []))
    lines.append(f"- {l['name']}: {l.get('state')} #{l.get('current')} — {l.get('task', '')} [{l.get('dispatch_id') or '-'}]" + (f" → {q}" if q else ""))
lines.append("Waiting on the owner:")
lines += [f"- {w['title']}: {w['holds']}" for w in run.get("waiting", [])]
lines.append("Last merges on main:")
lines += ["- " + x for x in git("log", "--merges", "--format=%h %s", "-8", "main").splitlines()]
lock = subprocess.run(["node", os.path.join(ROOT, "scripts", "heavy-lock.mjs"), "status"], capture_output=True, text=True).stdout.strip().replace("\n", " · ")
lines.append(f"Heavy lock: {lock}")
p = os.path.join(ROOT, "agents", "HANDOFF.md")
s = open(p, encoding="utf-8").read()
s = re.sub(r"<!-- STATE BEGIN -->.*?<!-- STATE END -->", "<!-- STATE BEGIN -->\n" + "\n".join(lines) + "\n<!-- STATE END -->", s, flags=re.S)
open(p, "w", encoding="utf-8", newline="").write(s)
print("handover state refreshed:", lines[0])
