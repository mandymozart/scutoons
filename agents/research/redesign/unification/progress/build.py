"""Run: python build.py (writes progress.html next to it, or into $PROGRESS_OUT). Update run.json first.
progress.html in the agents tool's Orchestration design (trial): orders, a selected order with its stages graph,
just built, running now, waiting for you. Data: the board (or its last read) + run.json (the orchestrator's notes)."""
import json, os, re, subprocess, html, datetime

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.environ.get("PROGRESS_OUT", HERE)
REPO = r"C:\Development\scutoons"
esc = html.escape
run = json.load(open(os.path.join(HERE, "run.json"), encoding="utf-8"))

CACHE = os.path.join(HERE, "board-cache.json")
src = "board"
MAX_AGE = int(os.environ.get("BOARD_MAX_AGE_MIN", "30")) * 60  # GitHub's GraphQL limit is shared: read the board at most every 30 minutes
import time
try:
    if os.path.exists(CACHE) and time.time() - os.path.getmtime(CACHE) < MAX_AGE:
        raise RuntimeError("cache is fresh")
    out = subprocess.run(["gh", "project", "item-list", "3", "--owner", "mandymozart", "--format", "json", "--limit", "1000"],
                         capture_output=True, text=True, encoding="utf-8", cwd=REPO, check=True).stdout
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
BUILT = {"Review on staging", "Deployed", "Done"}
over = {n: k for k, ns in run["status"].items() for n in ns}
def _git_common():
    try: return os.path.abspath(os.path.join(REPO, subprocess.run(["git", "rev-parse", "--git-common-dir"], capture_output=True, text=True, cwd=REPO).stdout.strip()))
    except Exception: return os.path.join(REPO, ".git")
GC = _git_common()
branch_of = {e.get("branch"): e["n"] for e in run["running"] if e.get("branch")}
def _nums(name):
    name = name.replace("_", "/")
    hit = [n for b, n in branch_of.items() if b and b.replace("_", "/") == name]
    return hit or [int(x) for x in re.findall(r"(?<!\d)(1\d{3})(?!\d)", name) if int(x) != 1069]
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
    if n in over: return over[n]
    s = board.get(n, {}).get("status", "")
    return "built" if s in BUILT else "running" if s == "In progress" else "todo"

def title(n):
    return run["titles"].get(str(n)) or board.get(n, {}).get("title") or f"#{n}"

COL = {"deployed": "#2f8a57", "built": "#202128", "run": "#6d74f6", "lock": "#e08a2c", "prog": "#b9bdf9", "you": "#a0521c", "todo": "#ececf0"}
ORDER = ["deployed", "built", "run", "lock", "prog", "you", "todo"]
NAME = {"deployed": "deployed", "built": "built, not pushed", "run": "running", "lock": "waiting for the lock", "prog": "in progress", "you": "waiting for you", "todo": "to do"}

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

owner_set = set(run["status"].get("owner", []))
worked = {e["n"] for e in run["running"]}

def state(n, k):
    if board.get(n, {}).get("status") in ("Deployed", "Done") or n in set(run["status"].get("deployed", [])): return "deployed"
    if k == "built": return "built"
    if n in owner_set: return "you"
    if k == "running":
        if n in waiting_set: return "lock"
        return "run" if n in worked else "prog"
    return "todo"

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

def kpis(c, extra=""):
    cells = "".join(f'<div class="kpi{" warn" if k == "you" else ""}"><b>{c[k]}</b>{f"<small> of {sum(c.values())}</small>" if k == "built" else ""}<span><i class="d" style="background:{COL[k]}"></i>{NAME[k]}</span></div>' for k in ORDER if c[k] or k in ("deployed", "built", "run", "todo"))
    return f'<div class="kpis">{ring(c)}{cells}{extra}</div>'

cards = "".join(
    f'<button class="ocard{" on" if i == 0 else ""}" data-o="{o["id"]}"><div class="oh"><b>{esc(o["title"])}</b><span class="tag">ORDER</span></div>'
    f'<div class="orow">{ring(counts(ms.values()),64,9)}<div><div class="big">{b}<small> of {b+r+t} tickets built</small></div>'
    f'<div class="m">{counts(ms.values())["run"]} running, {counts(ms.values())["lock"]} waiting for the lock, {counts(ms.values())["you"]} waiting for you</div></div></div><div class="chips"><span class="chip">epic #{o["epic"]}</span>'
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
                     f'<span class="sr">{ring(counts(ms[n] for n in ns),22,4,False)}<small>{b}/{len(ns)}</small></span>{esc(s["name"])}</div>')
    nost = [n for n in ms if not stage_of_in(o, n)]
    nb = sum(1 for n in nost if ms[n] in ("built", "deployed")); nr = sum(1 for n in nost if ms[n] == "run")
    return (f'<div class="graph" style="width:{w}px;height:{h}px"><svg width="{w}" height="{h}"><defs><marker id="ar-{o["id"]}" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L8 4L0 8z" fill="#b9bac3"/></marker></defs>{"".join(lines)}</svg>{"".join(boxes)}</div>' +
            (f'<p class="m">In no stage: <span class="chip">{nb} of {len(nost)} single tickets built, {nr} running</span></p>' if nost else "")), \
           sum(1 for s in o["stages"] if [n for n in ms if stage_of_in(o, n) == s["key"]] and all(ms[n] in ("built", "deployed") for n in ms if stage_of_in(o, n) == s["key"])), len(o["stages"])

def tick(n, ms):
    k = ms[n]; who = next((e["agent"] for e in run["running"] if e["n"] == n), "")
    tip = esc(title(n) + f" ({NAME[k]}{', ' + who if who else ''})")
    icon = "<i class=spin></i>" if k == "run" else "<i class=pause></i>" if k == "lock" else ""
    return f'<span class="pill s-{k}" title="{tip}">{icon}#{n}</span>'

def pills(ms):
    return '<div class="chips">' + "".join(tick(n, ms) for n in sorted(ms)) + "</div>"

details = []
for i, (o, ms, b, r, t) in enumerate(orders):
    if "stages" in o:
        g, sb, sn = stage_graph(o, ms)
        extra = f'<div class="sep"></div><div class="kpi"><b>{sb}</b><small> of {sn}</small><span>stages built</span></div><div class="kpi"><b>{o["lanes"]}</b><span>lanes and Devin</span></div>'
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

bl = "".join(f'<div class="ev"><div class="et"><b>{esc(e["title"])}</b><span class="ag">{esc(e["agent"])}</span></div><p>{esc(e["text"])}</p><span class="m">#{e["n"]}, today {e["time"]}</span></div>' for e in run["built"][:6])
rn = "".join(f'<div class="ev"><div class="et">{"<i class=pause></i>" if e["n"] in waiting_set else "<i class=spin></i>"}<b>{esc(e["title"])}</b><span class="ag">{esc(e["agent"])}</span>{"<span class=wchip>waiting for the lock</span>" if e["n"] in waiting_set else ""}</div><span class="m">#{e["n"]}, {esc(e["note"])}</span></div>' for e in run["running"])
wt = "".join(f'<div class="ev"><b>{esc(e["title"])}</b><p>{esc(e["holds"])}</p></div>' for e in waiting)
now = datetime.datetime.now().strftime("%H:%M")

page = f"""<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Orchestration</title><meta http-equiv="refresh" content="300">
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
@media (max-width:900px){{.ocards,.cols{{grid-template-columns:1fr}}.col{{border-right:0;border-bottom:1px solid #e6e6ea}}}}
</style></head><body>
<main>
<section class="card"><div class="ch"><h2>Orders</h2><span class="m">updated {now}, board: {src}; reloads every 5 minutes</span></div>
{kpis(counts([x for o_, ms_, *_ in orders for x in ms_.values()]), extra=f'<div class="sep"></div><div class="kpi"><b>{len(orders)}</b><span>orders</span></div><div class="kpi"><b>{len(run["running"])}</b><span>agents working</span></div>')}
<div class="ocards">{cards}</div></section>
{"".join(details)}
<section class="card"><div class="cols">
<div class="col"><div class="sh"><b>Just built</b><span class="m">last {min(6,len(run["built"]))}</span></div>{bl}</div>
<div class="col"><div class="sh"><b>Running now</b><span class="m">{len(run["running"])} tickets</span></div>{rn}</div>
<div class="col w"><div class="sh"><b>Waiting for you</b><span class="m">{len(waiting)}</span></div>{wt}</div>
</div></section>
</main>
<script>
document.querySelectorAll('.ocard').forEach(c=>c.onclick=()=>{{document.querySelectorAll('.ocard').forEach(x=>x.classList.toggle('on',x===c));
document.querySelectorAll('.detail').forEach(d=>d.hidden=d.dataset.d!==c.dataset.o)}});
document.querySelectorAll('.st[data-st]').forEach(b=>b.onclick=()=>{{const k=b.dataset.st,on=!b.classList.contains('sel'),sec=b.closest('.detail');
sec.querySelectorAll('.st').forEach(x=>x.classList.remove('sel'));if(on)b.classList.add('sel');
sec.querySelectorAll('.tl[data-st]').forEach(r=>r.hidden=on&&r.dataset.st!==k)}});
</script></body></html>"""
open(os.path.join(OUT, "progress.html"), "w", encoding="utf-8").write(page)
print("ok", now, src, [(o["title"], b, r, t) for o, ms, b, r, t in orders])
