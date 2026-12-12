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
- Builds only at the end of a stage (owner 2026-12-11), one check script per unit; put it in every brief.
- Never push: a push to main deploys. Owner: "pushing is not really neccesarry unless you need db migrations"; only then ask. Merges into local main need no asking.
- Cheap first. Devin on SWE 2.1 only and DeepSeek on V4.1 Flash high only (free), Mistral for small units, inventories and reviews. At most THREE (owner 2026-12-11)
  Claude worker at a time, only for new shared contracts, joins that clash in meaning, and the proof on scene 25. Codex is empty until the 10th.
- 2 to 3 lanes per vendor, one item per lane, one worktree per lane, on C:, removed after the merge. A lane KEEPS its build while C: has over
  80 GB free (`S merge` does both).
- Claude workers are the shepherd's own subagents (Agent tool, description starts with `#N`, brief `.git/lines/claude-lane-brief.md`), never
  posted to `to-claude.md`.
- Annotations (#1174) are not part of this order. Never the database `scutoons`, the API on :9000, the owner's phones, 8th Wall's binary.
- Stop for the owner only for data loss, production moves, public API changes, unbooked costs, graphics rules (RULES L7). Look at the newest lines
  of `agents/decisions/` before asking. Plain words, no middle dots. Learnings go to `shepherd-learnings.md`, one line each.

## Order of the work
The board and each ticket's own unit cut are the source (the progress page reads the board). No second list here. Before every
dispatch: `gh issue view N --json state` is OPEN, and the unit is not in `git log main --grep "#N"`. This section holds only what
the board cannot say: file collisions, the tiers and what waits on the owner. Rewrite it whenever a unit lands.
- Tiers: Devin and DeepSeek watchers run the cheap tier and take only titles with `(S)` or `READ-ONLY`. Codex runs heavy. A
  dispatch without the mark to a cheap lane is never taken (lost a night, 2026-12-11).
- deck/editor/src/show/ is one file area, one lane at a time: #1208 U5 and U6 (running), then #1212 U1 and U3, #1209 U5 rest,
  #1211 U4 to U6. deck/space rig/weave.rs and world.rs: #1212 U2 (running), then #1212 U4.
- Next after the running units: #1211 U4 (conductor fires generator:<id>), #1212 U3, U4, U6, #1208 U8 (matrix and shots),
  #680 unit 2, #669 (Map tree and Inspector tabs, then import, brush and layers as panels) after #1049, #1140's later units,
  #1194 far-uses list in the add menu, #1198 loop card on the rig canvas, #1201 unit 12 (close-out, ticks ONE-CANVAS.md),
  last the Fable audit #1200.
- Waits on the owner: #1209 U7 (event spore address setting), #1208 U7 (a Library source on a rig: track node or stored canvas
  part) and U9 (two-toon grant), #1192 u4 (picture first), #1198 the spore's name, #1226 U11 ring body, #273 which wipe,
  #272 parked, #488 behind #1083, #1114 and #1121 (real render backend, #1147 clearance), #774 publish drafts v870 to v875.
- Owner's hardware or sign-in: #1215 camera run, #1214 and #1108 phone runs, #848 phones, #1225 u12 signed-in editor, #1020 F9 on the X1.
- Before the next push: PHPUnit ShowsApiTest, MasterCanvasesTest and the DB-backed suites of #1179 U7 never ran (no MariaDB on the lanes).

## Booking
- Each round: `python C:/Development/agents/costs/report_usage.py allowance --provider Claude --window Weekly --time <UTC> --used <pct>
  --next 2026-12-13T03:00:00Z --source "Claude desktop app get_usage, plan Ultra, SCUTOONS shepherd session"`; only when the number changed.
- At changeover: `python C:/Development/agents/costs/report_usage.py --role orchestrator --issues 1069 --note "billing_mode=subscription — Claude
  desktop app on the claude.ai login — get_usage at <time>: plan limits apply, extra usage on, overage unknown"`.
