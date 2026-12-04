Status 2026-12-03: the two production lines for the refactor (#1069, the rest of #626 and #1016), agreed by the owner ("Agreed, place them"); run by the refactor orchestrator. The board's Backlog holds the same order, top down.

# The refactor in two lines

The owner, 2026-12-03: *"you handle the order and the delegation to two production lines for parallel development. only. this computer can not handle more."* Two builders at a time, never a third. The plan: `PLAN.md` next to this file. Every ticket's **Needs first** line is the hard order; this file is the soft order inside it.

## Rules for both lines (by pointer, not pasted)
- Read: `CLAUDE.md` > `agents/RULES.md` (whole) > `agents/HANDOVER.md` > the ticket (`gh issue view N --comments`) > the part of `PLAN.md` it names.
- One ticket per run, own worktree from local `main`, branch `<kind>/<N>-<short-title>`, own `npm install`. No merge, no push, no attribution line (RULES B2, B4). The orchestrator merges into `main`.
- **The heavy lock:** before `npm run deck:ci`, a wasm build, PHPUnit / Docker or a headless browser, create `C:\Development\scutoons\.git\heavy-check.lock` with your branch name in it; if it exists, wait for it to go (as a background wait, not a loop of checks); delete it when your command ends. Take it atomically, never by "check, then write": in bash `( set -C; echo <branch> > .git/heavy-check.lock )` succeeds only if no lock exists; in PowerShell `New-Item -ItemType File <path> -Value <branch>` without `-Force` (2026-12-03: two workers each saw the lock free and the second overwrote the first's). Delete only a lock that names your branch. **Queue, first come first served (owner 2026-12-03, "do it"):** take and release the lock through `node scripts/heavy-lock.mjs`, from any worktree: `run <name> -- <command>` waits for its turn, runs and releases (also on failure); `acquire <name>` / `release <name>` around several commands; `status` shows the holder and who waits, in order. The oldest waiter goes next, so nobody is skipped; a waiter that dies drops out after two minutes. The bare `set -C` way still works but jumps the queue: don't use it any more. One heavy check on this PC at a time across both lines. Nothing below 8 GB free RAM.
- Acceptance as the ticket says, plus for deck / shared / viewer / creator work: `npm run check:core-only` green, "twins introduced: none" (RULES A6, A7).
- **Checks per ticket, deck:ci per stage** (owner 2026-12-03, "Yes, both"): a ticket runs only the checks of what it touched (cargo test and clippy -D warnings, native and wasm32, for the touched crates; `npm run check`; the creator build if creator changed; check:core-only; its browser or native check with shots). Scoped cargo runs still take the heavy lock, but they take minutes. The full `npm run deck:ci` runs **once per stage**: line 1 on main after the stage's last ticket is merged, line 2 on feature/1069-line2 before the stage goes into main. A red deck:ci is fixed before the next stage starts; each ticket's own commit shows which one broke it.
- Report ≤ 15 lines as a comment on the ticket (branch + tip, done, checks, left out, servers stopped), then `python C:\Development\agents\costs\report_usage.py --issues N` with the funding note (workspace CLAUDE.md "Reporting usage"). An Agent-tool worker does not report usage; the orchestrator books it.
- Writing to the owner: plain words, no middle dots as separators.

## Line 1, core and data (Claude, Opus 5.5 high; two workers at once on files that do not overlap, owner 2026-12-03)
Files: `deck/core`, `deck/space` (scene format, DOP), the new `deck/sequence`, `deck/show`, `shared/content`, `server/` (migrations), `viewer/` (reader). Never `deck/kit`, `deck/editor`, `creator/src/lib/components/storyboard`.
1. #1081 C1 and #1120 D8, both on paper, for the owner to read
2. #1073 A1, #1074 A2
3. #1082 C2 (with the pick's look field from D8), #1083 C3, #1084 C4, #1075 A3
4. #1089 C2-1, #1090 C2-2, #1085 C5, #1086 C6, then #1087 C7 (the owner's production step)
5. #1041, #1040, #1091 C2-3, #1092 C2-4 (the whole deck as wasm in the reader, preloaded; #1117 builds on it), #1093 C2-5
6. #775 research (the text engine), started while a gate is open, by about day 5
7. #1108 F2, #1106 E6, the text engine's build tickets, #1110 F4, #1113 G3, #1115 H2, #659
8. XR under #482 (owner's plan of 2026-12-02/03, xr/PLAN.md on feature/1016-scenes): #1136 step 2, the experience items in the core (after the owner reads #1124), then #1139 step 5, the experience document, Library type and Publish
9. Modules (stage M, #1141 answered): #1142 M1 the one factory bundle (Ready), then #1143 M2 placements pin, publish freezes, Update to newest
Waiting for an owner gate: lap 3 Stage H (#1058 to #1061) as filler.
Lap 3 merged into main 2026-12-03 (059efa4e1). Filler, done 2026-12-03: #1131 and #1132, the slice editor's text box flaws the kit showed (creator/src/lib/components/slice, shared/reader); next free slot on line 1.

**Owner 2026-12-03, evening: "hand over more work to the codex lane since claude is running out of allowance."** From now on Codex also takes line 1's tickets (core and data), with both its workers; Claude finishes what is running (C2-4 #1092, #1040), starts no new build workers, and keeps the orchestration, the merges and lane 3's papers. Two writers never touch the same files: Codex's two workers split by files, not by line. Codex's queue, in order: the stage B tempo fix; #1135; #1126 X4; B8 #1149; B7 #1148; #1094 D1; M1 #1142; C2-5 #1093; M4 #1145; B9 #1150; M2 #1143; then line 2's list below and line 1's list above as their Needs first clear. Model, data and production risk still get a review by the orchestrator before the merge.

## The order by dependencies (reviewed 2026-12-03, 23:00; owner: "overall queue should really depend on dependencies across the order")
Counted from every open ticket's Needs first: 48 open, 11 free to start. What decides the finish line:
- **The critical path is Story:** D1 #1094 > D2 #1095 > D5 #1098 > D6 #1099 > D7 #1100 > F1 #1107 (with F2, F3) > F4 #1110 > G1 #1111 > G2 #1112 > G3 #1113. Ten tickets in a row; 26 open tickets wait on D1. D1 starts before anything else that is free.
- **Second:** X2 #1124 (the experience format on paper): 9 tickets wait on it (the XR steps, and M1 through XR step 5).
- **Third:** K2 #1123 (5 wait: E3, XR step 4) and K1 #1122 (4 wait: M3, XR step 4).
- **Side chains that need nothing from Story:** the Spore canvas core H8 #1155 > H4 #1151, H5 #1152; H7 #1154; C2-5 #1093; the modules M1 #1142 > M2 #1143 > M3 #1144; B8 #1149 (before D7), B7 #1148 (before D5), B9 #1150.

**Lanes by that:**
- **Codex worker A (deck/editor, deck/kit: the critical path, never idle):** the stage B tempo fix > **D1 #1094** > D2 #1095 > B7 #1148 > D5 #1098 > D6 #1099 > D7 #1100 > F1, F2 > F4 > G1 > G2 > G3. D3 #1096 and X4 #1126 after D1 when A waits for a review.
- **Codex worker B (core, server, deck/spores, papers):** #1135 (running) > the #1040 fix (two casts) > H8 #1155 > X2 #1124 (paper, for the owner) > H7 #1154 > C2-5 #1093 > M1 #1142 > H4 #1151 > H5 #1152 > B8 #1149 > M2 #1143 > XR step 2 #1136 and step 5 #1139 (after the owner read X2) > B9 #1150 > M4 #1145.
- **Devin:** K4 #1134 (running) > K2 #1123 > K1 #1122 > X3 #1125 > #672 > then D4 #1097 and F3 #1109 as D1 lands, M3 #1144 after K1 and M2.
- **The owner's:** C7 #1087 (no push until the order is through), TRANSFORMS questions 23 to 27, reading X2 when it is written.

## Line 2, editor (Codex; the first chunk by the orchestrator)
Files: `deck/kit`, `deck/editor`, `deck/spores*`, `deck/native`, `creator/` (the wasm host, the Story workspace). Never the scene format or migrations.
1. Lap 3's built and reviewed work into `main` (the orchestrator, owner's word 2026-12-03); must land before K2 and D1
2. #1076 B1, #1078 B3, #1119 B6, #1080 B5, #1077 B2, #1079 B4
3. #1123 K2, #1094 D1 (its acceptance includes the Story workspace building to wasm), #1097 D4, #1095 D2, #1096 D3, #1098 D5, #1099 D6, #1100 D7, #1122 K1
4. #1103 E3, #1104 E4, #1105 E5, #1107 F1, #1109 F3, #1114 H1, #1111 G1, #1112 G2
5. XR under #482: #1135 step 8 now (the second worker, before D1: the creator's XR workspace, the engine's editor half and the import go; the reader and the stored shape stay for the poster #674); later #1137 step 3 (free parts, after Deck lap 1's drops #952 to #956), #1138 step 4 (after #1136, #1137, K1, K2), #1140 step 7 (after #929 and #1136)
6. Modules (stage M, #1141 answered): #1145 M4 the deck editor publishes too (Ready), #1144 M3 modules in Rigging, the Library and one preset line (after K1 #1122), then #1146 M5 the creator's rig and module editing goes, its publishing stays (after M3 and M4)
Waiting for an owner gate: lap 3 Stage I leftovers, if any are not built.

Codex start, one ticket per process (handoffs skill, `references/codex-runner.md`): `codex exec -C <worktree> -m <model> -c 'model_reasoning_effort="high"' -s workspace-write -o <log> "Read agents/research/redesign/unification/LINES.md and do line 2's next ticket #N only, then stop."`

## Board and messages
- **Ready** (RULES C2, 2026-12-03): the orchestrator moves a ticket there when its Needs first are closed or merged; a line takes the top Ready ticket of its own files, sets In progress, and at the end Review on staging.
- Codex and the orchestrator talk through `C:\Development\scutoons\.git\lines\`: `to-codex.md` (the orchestrator's messages), `from-codex.md` (Codex's reports and questions), `go-line2` (the start signal with the main SHA). Not in git.
- Line 2 works on one branch, `feature/1069-line2` in `C:\Development\scutoons-line2`, a commit per ticket; the orchestrator merges it into main at each stage end after the review. Line 1 runs one Agent-tool worker per ticket.

## Delegating to Devin (owner 2026-12-03)
A lane may hand a flagged ticket to Devin (SWE 2.1) instead of its own worker. The label on the ticket says which tier fits; no label means the lane keeps it.
- **devin:fast** (small, mechanical, one area, the brief says everything): #1133 stage A fixes, #1123 K2, #1115 H2, #1125 the chapter check rerun with media.
- **devin:medium** (one feature in existing patterns, clear acceptance): #1122 K1, #1097 D4, #1109 F3, #1040, #1126, lap 3 Stage H #1058 to #1061, #1144 M3.
- **devin:high** (a new piece with a fixed contract, several files, no owner design open): #1089 C2-1, #1090 C2-2, #1092 C2-4, #1093 C2-5 (line 1, the sequence core); #1095 D2, #1096 D3, #1108 F2 (line 2); #1130 the looks build.
- **Kept by the lanes** (model and data risk, architecture, owner papers, big removals): #1084 to #1087 (the model, the migration, production), #1091 (the conductor's GO), #1094 D1 and #1100 D7 (the wasm host), #1098 D5 and #1099 D6 (the hub), E3 to E6, F1, F4, G1 to G3, H1, H3, #1142 M1 and #1143 M2 (the bundle and the pins), #1146 M5 (a big removal).
How: the lane posts the brief as a comment on the ticket ("Devin brief", the same as a worker's: read order, branch from local main, files, acceptance with scoped checks, shots, no merge, no push, no attribution line) and sets the ticket In progress with Devin named. Devin counts as that lane's builder, not an extra one, and takes the heavy lock like everyone else. The orchestrator checks its branch, merges, and books its usage (RULES [devin]: billing_mode=subscription, model adaptive).

## Lane 3, paper and review (no builds)
Work that needs no build and never takes the heavy lock, run beside the two lines: research and papers, stage reviews, briefs drafted ahead, ticket texts. One agent at a time, read only in the code (it writes only its paper or review file). Owner 2026-12-03, "Yes, both". Queue: #1121 the transformations drawn (running), #1124 X2 / XR step 1 the experience format on paper (pulled forward from after the finish line, the XR plan needs it), the stage C review.

## Review (Devin, or lane 3 when Devin is not there)
Fresh context, read only, at the end of each stage (A, B, C, C2, D, E, F, G, H, K): the stage goal, baseline and candidate commits, the tickets and their reported checks. A full gate rerun only under the heavy lock. Findings numbered on the stage's first ticket; one focused recheck at most (multi-agent-efficiency skill).

## Owner gates
- C1 and D8 read before C2 starts; U6 and E2's screens answered before E3 and E5
- C7 on production, and every push (RULES B4). **No push to production until this order (the refactor, #1069 with #626 and #1016) is through** (owner 2026-12-03: "push to production. no way. till we are through with this order"); C7 #1087 waits for that, and nobody asks for it before
- Finding 14 on the rig (#929)

## After the finish line (not on either line)
#1121 H3, the build after D8, #1124 X2 with #482 and #1117, lap 3 Stage F (#1046 to #1051, re-scoped after D1), #272, #273, #488.
