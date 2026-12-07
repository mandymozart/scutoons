"""Design draft: ticket flow into a lane — a per-lane metro-line visualization.
Reads run.json, writes allocation-draft.html. Real data, draft markup."""
import html, json, os, re, datetime

HERE = os.path.dirname(os.path.abspath(__file__))
run = json.load(open(os.path.join(HERE, "run.json"), encoding="utf-8"))
esc = html.escape

GATES = {1104: "E3 contract + #1103 accepted", 1146: "#1144 accepted",
         1109: "#1168 cut 2 accepted", 1107: "typed shot-variant field (owner)",
         1108: "audit — next dispatch due", 1102: None}
def gate_of(item):
    note = item.get("note", "")
    m = re.search(r"#(\d+)", note)
    if m: return f"#{m.group(1)}"
    return GATES.get(item["n"]) or (note[:40] if note else "")

STOPS = ["dispatch", "ack", "working", "returned", "review", "built"]
STOP_LABEL = {"dispatch": "mailbox tail", "ack": "watcher · ACK",
              "working": "working", "returned": "returned", "review": "review", "built": "built"}

def lane_stop(state):
    return {"working": "working", "reviewing": "review", "planning": "working",
            "assigned": "dispatch", "waiting": "dispatch", "blocked": "working",
            "parked": None, "returned": "returned", "unverified": "working",
            "idle": None}.get(state, "dispatch")

LOGO = {"claude": "anthropic.svg", "mistral": "mistralai.svg", "codex": "openaigym.svg", "devin": "devin.ico"}
def vdot(col, title="", vendor=""):
    src = LOGO.get((vendor or "").lower())
    if src:
        return f'<img class="vlogo" src="{src}" alt="{esc(vendor)}" title="{esc(title or vendor)}">'
    return f'<i class="vdot" style="background:{col}" title="{esc(title)}"></i>'

def lpill(n, col, cls="", tip="", vendor=""):
    return f'<span class="pill {cls}" style="border-color:{col}" title="{esc(tip)}">{vdot(col, "", vendor)}#{n}</span>'

tracks = []
for lane in run.get("lanes", []):
    col = lane.get("color", "#999")
    vend = esc(lane.get("vendor", lane["id"]))
    lid = esc(lane["id"].split("-")[-1].upper())
    st = lane.get("state", "idle")
    cur_stop = lane_stop(st)
    cur = lane.get("current")

    stops_html = []
    for s in STOPS:
        tkts = ""
        if s == "dispatch":
            stack = []
            for q in lane.get("queue", []):
                if q.get("state") == "held":
                    stack.append(lpill(q["n"], col, "held", f'held — {gate_of(q)} — {q.get("note","")}', vend))
                else:
                    stack.append(lpill(q["n"], col, "", q.get("note", ""), vend))
            tkts = "".join(stack)
        elif s == cur_stop and cur:
            tkts = lpill(cur, col, "cur", lane.get("task", ""), vend)
        stops_html.append(f'<div class="stop"><i class="dot" style="border-color:{col}"></i><div class="tkts">{tkts}</div></div>')

    tracks.append(f'<div class="track"><div class="lname">{vdot(col, "", vend)}<b>{vend} {lid}</b><span class="m st">{esc(st)}</span></div>'
                  f'<div class="rail">{"".join(stops_html)}</div></div>')

header = ('<div class="track"><div class="lname"></div><div class="rail hd">'
          + "".join(f'<div class="stop hd"><label>{STOP_LABEL[s]}</label></div>' for s in STOPS)
          + '</div></div>')

now = datetime.datetime.now().strftime("%H:%M")
out = f"""<!doctype html><meta charset="utf-8"><title>Lane flow draft</title>
<style>
body{{margin:0;background:#f1f1f3;color:#202128;font:14px/1.45 system-ui,"Segoe UI",sans-serif}}
main{{max-width:1160px;margin:16px auto;padding:0 16px;display:grid;gap:14px}}
.card{{background:#fff;border:1px solid #dcdce2;border-radius:10px}}
.ch{{display:flex;justify-content:space-between;align-items:center;padding:14px 18px;border-bottom:1px solid #e6e6ea}}
h2{{margin:0;font-size:19px;font-weight:600}}.m{{color:#70717b;font-size:12.5px}}
.sec{{padding:16px 18px;display:grid;gap:14px}}
.vdot{{display:inline-block;width:.75em;height:.75em;border-radius:50%;margin-right:.3em}}
.vlogo{{width:12px;height:12px;display:inline-block;margin-right:.3em;vertical-align:-2px}}
.lname .vlogo{{width:14px;height:14px;margin-right:.35em}}
.pill{{border:1px solid;border-radius:99px;padding:1px 8px;font-size:12px;background:#fff;display:inline-flex;align-items:center;white-space:nowrap}}
.pill.cur{{background:#eef0ff;box-shadow:0 0 0 3px #6d74f622;font-weight:600}}
.pill.held{{border-style:dashed!important;color:#8a5a1c;background:#fff7ed}}
.gate{{font-size:10.5px;color:#8a5a1c;max-width:150px;line-height:1.15;margin-top:12px;align-self:flex-start}}
.track{{display:grid;grid-template-columns:120px 1fr;gap:16px;align-items:start}}
.lname{{padding-top:2px;font-size:13px;display:flex;flex-wrap:wrap;align-items:center;gap:0}}
.lname b{{font-weight:600}}
.lname .st{{display:block;width:100%;margin-top:1px;font-size:11px}}
.rail{{display:grid;grid-template-columns:repeat(6,1fr);position:relative}}
.rail::before{{content:"";position:absolute;top:11px;left:8px;right:0;border-top:2px solid #c9cad1}}
.rail.hd::before{{display:none}}
.stop{{position:relative;text-align:left;min-height:30px}}
.stop .dot{{position:absolute;top:7px;left:8px;width:8px;height:8px;border-radius:50%;background:#fff;border:2px solid #dcdce2}}
.stop.hd{{min-height:0}}
.stop.hd::before,.stop.hd .dot{{display:none}}
.stop.hd label{{display:block;font-size:10.5px;color:#70717b;letter-spacing:.05em;text-transform:uppercase}}
.tkts{{display:flex;flex-wrap:wrap;gap:8px;align-items:center;min-height:24px}}
.tkts .pill{{position:relative;z-index:1}}
</style>
<main>
<section class="card"><div class="ch"><h2>Lane flow — how a ticket enters a lane</h2><span class="m">generated {now} from real run.json</span></div>
<div class="sec">{header}{''.join(tracks)}</div>
</section>
</main>"""
open(os.path.join(HERE, "allocation-draft.html"), "w", encoding="utf-8").write(out)
print("wrote allocation-draft.html")