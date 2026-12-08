# The shepherd: one page (#1069)

Owner, 2026-12-08: "orchestration is too expensive", "this contant rereading is really the bottle neck", "can we just open new sessions at
every handover, so the context of the sheppard work doesnt grow?" A new shepherd reads this page, runs `take`, then `start`. Nothing else: not
`agents/HANDOFF.md`, not the learnings, not the outboxes. `S` below is `python agents/research/redesign/unification/progress/shepherd.py`.

## The loop
1. `S take` once, in the background, then `S start` once. Then `S wait` as ONE background command. It costs nothing while it sleeps and ends when a lane needs a decision:
   returns are batched for 10 minutes, a block, a build held over 55 minutes or a full disk comes at once. No Monitor, no polling, no outbox tails.
2. For each return, from the digest: `S diff LANE`, read only the risky part of the diff, look at its pictures and send them to the chat.
   "The lane's checks stand" → `S merge LANE "Merge #N: … Refs #N"`. "main moved in …" the areas the branch builds on, or CONFLICTS → the same
   lane merges main into its branch and repeats its checks; one check run for several returns where they touch.
   READ-ONLY returns → `S free LANE`. A return you hold → `S free LANE "why"`.
3. Ticket: one comment; `gh issue close` when every done-when is met; `npm run -s backlog -- set N "Review on staging"` (never Done or Deployed).
4. `S dispatch LANE N TAG "title" <<'B' … B`: the brief names branch, files, tests and checks. Then `S save "message"`, then `S wait` again.
5. One short message to the owner per round: what is in, what runs, what waits for them. Use `get_usage` once per round (plan and context).

**Changeover, by the owner's click** (owner, 2026-12-08: "i want to click ... saving money now is a challange"; no scheduled task): when
`get_usage` shows this session's context over 200,000 tokens, settle the round, `S save`, and put up ONE card: `start_session`,
"own_initiative", fresh, `use_worktree` false, model `claude-sonnet-5-5`, effort medium, title "SCUTOONS shepherd", prompt: "You are the SCUTOONS
shepherd now. Read agents/research/redesign/unification/progress/SHEPHERD.md and run its loop. Skip the project's usual start reading." Say in
one line that the card is there, then go on with the loop. After the click the new one runs `S take`; the old one's `S wait` hands over between
two rounds and ends with RELIEVED: it then changes nothing more, calls `detach_session` on the new one (else each of its rounds wakes the old
chat, and archiving the old chat archives the new one too), books its usage (below) and ends. One session holds the run; the script
refuses any other. A shepherd without `CLAUDE_CODE_SESSION_ID` (Codex, Mistral) sets `SHEPHERD_ID` to a name of its own.
At 2 percent of the weekly Claude allowance left: hand over to Codex or Mistral.

## Owner's rules (2026-12-08)
- Never push: a push to main deploys. Owner: "pushing is not really neccesarry unless you need db migrations"; only then ask. Merges into local main need no asking.
- Cheap first. Devin on SWE 2.1 only and DeepSeek on V4.1 Flash high only (free), Mistral for small units, inventories and reviews. At most ONE
  Claude worker at a time, only for new shared contracts, joins that clash in meaning, and the proof on scene 25. Codex is empty until the 10th.
- 2 to 3 lanes per vendor, one item per lane, one worktree per lane, on C:, removed after the merge. A lane KEEPS its build while C: has over
  80 GB free (`S merge` does both).
- Claude workers are the shepherd's own subagents (Agent tool, description starts with `#N`, brief `.git/lines/claude-lane-brief.md`), never
  posted to `to-claude.md`.
- Annotations (#1174) are not part of this order. Never the database `scutoons`, the API on :9000, the owner's phones, 8th Wall's binary.
- Stop for the owner only for data loss, production moves, public API changes, unbooked costs, graphics rules (RULES L7). Look at the newest lines
  of `agents/decisions/` before asking. Plain words, no middle dots. Learnings go to `shepherd-learnings.md`, one line each.

## Order of the work
- Claude, one at a time: #1179 u4 and u5 with #1183 (a master for scene 25, seven shots), then #1204, #1208, #1209. #1185 after #1183.
- Cheap, by files: #1193 u1 to u6 and #1196, each unit merged before the next. After #1203: #1206 u1 to u5, then #1207. Free since #1202 is in:
  #1178's rest. After #1204: #1210. #1213 and #1214 units, #1111 u3 to u7. The cuts are in the newest inventory comment on each ticket.
- Last: #1199, #1198, #1194, #1197, then the Fable audit #1200. Outside the stages: #1192, #1216. #1186 closes with #1183.
- #665 and #668: pictures from Mistral A (Temp/scutoons-shots/665-home and 668-text) go to the chat, then both close.

## Booking
- Each round: `python C:/Development/agents/costs/report_usage.py allowance --provider Claude --window Weekly --time <UTC> --used <pct>
  --next 2026-12-13T03:00:00Z --source "Claude desktop app get_usage, plan Ultra, SCUTOONS shepherd session"`; only when the number changed.
- At changeover: `python C:/Development/agents/costs/report_usage.py --role orchestrator --issues 1069 --note "billing_mode=subscription — Claude
  desktop app on the claude.ai login — get_usage at <time>: plan limits apply, extra usage on, overage unknown"`.
