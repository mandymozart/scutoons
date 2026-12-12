# Shepherd & board learnings — 2026-12-07 night shift

What the human-run shepherd loop actually had to learn the hard way while
running #1069's vendor lanes, merges and the progress board. Written for the
future "proper shepherd" (the shepherd epic): each item is a rule the
implementation must bake in, not a suggestion.

## Board semantics (owner, verbatim-ish, 2026-12-07)

- **"Done" on the GitHub Project board means really done.** Order work is
  *never* pushed before its epic ships, so an order ticket's terminal is
  **"Review on staging"** = done-for-review, not Done. Moving merged tickets
  to Done was wrong; they go to Review on staging.
- **"Deployed" on the progress page means actually deployed**: pushed main →
  origin AND CI ran a real deployment. Nothing else counts. Board "Done"
  displays as *built, not pushed*, never as deployed.
- Closing a GitHub issue does **not** move the project Status field. A ticket
  is only "off the board" when BOTH are true; every close must be paired with
  a status move, or the dashboard lies.

## The two-state trap (root cause of "nothing moves")

Work completes on feature branches → gets reviewed → but the ticket stays
OPEN and the board status stays "In progress". Done-counts never move, the
owner reads it as stalled, and it *is* stalled: unverified returns pile up.
The failure was never missing work — it was unprocessed returns. Rule:
**every return is verified and the next unit dispatched in the same cycle —
verify → dispatch → board, no idle gap.**

Board-vs-issue reconciliation that worked:
- `gh project item-list` (GraphQL) is rate-limited and shared by every agent —
  cache it ≥30 min, and note that status moves via item-edit also spend quota
  (~18 edits in one sweep tripped the limit; the page fell back to an old
  snapshot for hours).
- `gh issue list --state closed` is REST, different quota — a 5-min cache of
  closed numbers overlaid on the board snapshot keeps "built" truthful even
  when the board fetch fails (build.py `closed-cache.json`).
- Display rule (now in build.py): closed issue → "Review on staging" bucket
  unless board already says Deployed/Done; board Done/Deployed stays trusted.

## Lane mechanics that broke

- **Devin lanes are subagent-driven, not mailbox-watched.** Posting a dispatch
  to `.git/lines/to-devin.md` starts nothing; `run_subagent` starts it.
- **Vendor watchers die with their session.** The watcher is a session-side
  loop; when the chat ends polling ends — silent stall. Check for ACKs before
  assuming a lane is lazy. Re-posting an unchanged marker gets deduped —
  reissue under a *fresh marker id*.
- A dispatch marker IS authorization (watcher skill); workers must not wait
  for UI clicks or propose session cards.
- Worktree state lies politely: `git worktree list` + dirty count is real
  evidence; "worker claims" are not. Dirty files on another lane's worktree
  have revealed in-flight work nobody reported.
- Stash with untracked files fails on Windows 'nul' paths — a stray file named
  `nul` blocked `git stash -u`; merges then abort on uncommitted progress files.
  Keep orchestrator state files committed, not dirty.

## Verification patterns that caught real bugs

- Independent review per cut, verdict PASS / PASS-with-notes / FIX with
  numbered items; fixes batch into the *next* cut, blockers stop the chain.
- Canonical JSON vectors generated from the **real TS implementation**, run on
  both Rust and the TS adapter — TS quirks surface as test cases, not silent
  divergence (found: UTF-16 length vs bytes, `Number()` coercion, half-up vs
  half-away rounding, falsy-vs-absent, null=unknown vs known-empty).
- "ts* alias self-compare": after flag-day, a test importing both paths can
  compare the core adapter to itself and pass vacuously — name oracles
  honestly.
- Frozen oracles need *enforcement*, not comments: after twin deletion a
  vector generator's `expected` computes from the core under test — one rerun
  silently becomes self-agreement. Hard-exit the entry point.
- Distinguish EVIDENCED vs CLAIM-ONLY in every return: a "dop-scoped test"
  claim turned out to be a grep artifact (pipe exit code), never executed.

## Merge procedure that worked

- Sequential integration: each branch fast-forwarded or merged onto the new
  main tip in dependency order; conflicts resolved with union semantics
  (both sides' features must survive — watch use-blocks, struct literals,
  same-fn edits; never drop tests).
- After each merge: `cargo check` + `cargo test` affected crates +
  `check:core-only` + `check:deck-deps` on the merged tip.
- `Refs #N` trailer in every commit; verify scope via `git show --stat`
  yourself — workers' file lists were occasionally wrong (staged foreign
  deletions got swept into a commit once).

## Booking

- Agent-tool subagents cannot report usage — the orchestrator books them per
  ticket/session (report_usage.py refuses on their side). Track which agent
  ids belong to which ticket.
- Allowance stays Unknown unless provider data exists; never infer cost from
  activity.

## Owner decisions — the standing order (posted to all lanes 2026-12-07)

- Auto-accept reviewer suggestions/numbered fixes in the next cut; document
  in RETURN. No owner stops except: data loss, production moves, public API
  surface, unbooked costs.
- Reasonable defaults are decided by the worker per existing conventions
  (rights/schema/naming) and reported — not asked.
- Model for new Claude sessions: `google-vertex/claude-opus-5-5` written into
  the worker's brief (the watcher can't switch its own model mid-session).

## One state machine, not three (the real fix, 2026-12-07)

The "still shown as active" bug was NOT a caching bug — it was three
independent stale claims competing: board status, `run.json`'s `status`
buckets/`running` list, and lane `current` fields. Fixing them one at a time
just moved the lie. The rule the shepherd must enforce: **one `ticket_state()`
resolver** with a fixed evidence priority, and every claim type feeds in as
evidence, never as a parallel truth:

    deployed — board Deployed lane (or explicit deployed list); nothing else
    built    — issue CLOSED (merged = done for review) or board Done/Review-on-staging
    you      — waiting-for-owner set
    lock     — queued on the shared heavy-check FIFO
    run      — a lane/mailbox *observed* working on it (fresh ACK/RETURN)
    prog     — claimed in progress but unobserved
    todo     — anything else

Every fix in this session collapsed into that ordering: closed beats a manual
"running" claim, board Done/Deployed stays trusted, a lane's `current`
pointing at a closed ticket reads idle, and "observed run" beats "claimed
running". Verification = recompute the resolver from artifacts (issue state,
board JSON, mailbox tails, worktree HEADs), never trust stored narrative.

## Dashboard gaps to fix in a real shepherd

- Lane state should be *derived* from mailbox tails (ACK/RETURN/dispatch
  markers parse cleanly — `marker: list-…-<lane>-<tag>`), not hand-written in
  run.json; the manual edits were the "missing" data (a shepherd ticket showed
  active only in stages, an owner-sign-off ticket was invisible).
- "Waiting for owner" items must be first-class: tickets on Review on staging
  + questions in returns should auto-appear on the waiting card.
- Watch-session liveness should be displayed: last-ACK age per vendor watcher
  would have surfaced the dead Claude watcher hours earlier.
- Stale-vs-real: show *observed* git evidence next to *claimed* lane state —
  the pairing is what caught unreported returns twice.

## Tickets closed in this sweep (evidence the loop works when it runs)

#1169, #1168, #1165, #1167, #1095, #1094, #1096, #1098, #1099, #1077, #1078,
#1119, #1084, #1100, #1097, #1164, #1107 — most were "already done in the
unification branch, never closed". A periodic done-when-vs-code sweep
(read-only audit: issue body → file/test evidence) recovered ~10 of them.


## Mailbox dispatch format is part of the contract (2026-12-07)

Vendor watchers discover work by parsing `## list-<id>-<lane>-<short>` HEADINGS in the to-<vendor>.md tail. Bare `marker:` lines are silently missed — Mistral sat idle on two dispatches posted the wrong way; a heading repost got ACKs. Also: Claude A had ALREADY returned bug-2+bug-3 commits while the marker waited — check from-<vendor>.md for unclaimed RETURNs, not just missing ACKs.

Shepherd must therefore:
- Dispatch ONLY as `## ` heading sections in the mailbox file; a one-line marker anywhere else is dead code.
- After posting, poll for ACK within one watcher cycle; no ACK = check heading format first, watcher liveness second.
- Read the RETURN tail before calling a lane idle — returns can outrun the ack bookkeeping.

## wasm32 check is a merge gate (2026-12-07)

The #1120 merge resolved cleanly and all native tests passed — but main was wasm32-broken for hours (an ungated `self.view_look` read vs a `#[cfg(not(wasm))]` field). No gate caught it until a worker's spores-web wasm check. Every merge resolution must run `cargo check -p deck-ui --target wasm32-unknown-unknown` (and spores-web where touched), not just native checks. Deck cfg-splits mean a green native suite proves nothing about wasm.

## Watcher liveness needs a heartbeat (learned 2026-12-07)

Workers ACK dispatches into `from-<vendor>.md`, but the watcher loop itself
leaves no trace — a dead watcher and a quiet idle one look identical from the
outside (this hid Mistral's dead watcher twice). Fix in the watcher skill:
`WATCHER <ISO> alive — <vendor> watcher` appended on start and at most once
per ~10 min. The shepherd treats "no heartbeat in >15 min AND unacked markers"
as dead, and "recent heartbeat, no new markers" as honestly idle.

## 2026-12-07 — Mistral is a lane, not a fallback
Mistral returned every audit within minutes once its watcher was alive, yet sat idle twice because the shepherd only refilled lanes it was polling. Rule: each shepherd cycle reads ALL vendor outboxes (devin, claude, mistral, codex) and refills every lane whose last record is RETURN or WATCHER-idle. Mistral's lane takes read-only audits and doc-only work (papers, inventories, concept options) in its own worktree.

## Epics need stages as parallel tracks with explicit gates (owner question, 2026-12-07)
Asked about #1016 Scenes and #626 Web backend redesign: "it looks pretty linear … not sure the dependencies are thought through".
Finding: neither epic is linear. #1016 is six independent tracks (format hygiene, deck playback bugs, transitions,
XR, VR research, concept/demo); #626, after #1069 took most of it, is mostly independent audits. They *looked*
linear because:
- **Gates live in prose** ("Needs first: …" in issue bodies), never as GitHub blocked-by links. The board and the
  shepherd cannot compute eligibility, so work runs in reading order. Rule: every gate becomes a blocked-by link.
- **Stale gates**: #665 (needs #1094) and #668 (needs #1097) were gated on tickets closed hours earlier. Rule: on
  every closure, re-scan open tickets naming it in "Needs first" and mark them eligible.
- **Cross-epic edges hide**: #1040/#1041 (in #1016) must land *before* #1091 (in #1069), written only in #1016's
  header. Rule: an edge across epics is linked on both tickets and drawn on both orders.
- **Hidden long poles**: #669 and #666 wait on lap 3 Stage F (#1046–#1051) and Stage H (#1058–#1061), all open and
  not linked from #626. The epic's real length was invisible. Rule: a gate on an unlinked backlog is surfaced to
  the owner as a scheduling decision.
- **Superseded leftovers**: #667 was closed by #1146 today; parts of #659 went with #1110/#1113. Rule: a ticket in
  an epic that another epic has overtaken is audited first, never built from its old text.

## Stages on the order use ONE format (owner, 2026-12-07: "use the same format as in the other two epics")
`progress/run.json` → `orders[]`. The staged format (as #1156 "c" uses, and #1069 "u" by title prefix):
`{"id","title","epic","lanes", "stages":[{"key","name","col","row","tickets":[…]}], "edges":[["A","B"],…]}`.
`col`/`row` place the stage in the graph; `edges` are the gates between stages; tickets outside every stage show
as "In no stage". The flat `"tickets":{"built","running","todo"}` form (#1016 "s", #626 "w") has no stages and
no edges — it is the legacy form, migrate it, don't add new ones. Built/running state is derived by build.py
from the board, never hand-listed (one resolver, see above).

## Audit-first is the default dispatch (2026-12-07)
Of eight tickets dispatched this afternoon, five were already built and merged (#1131, #1132, #1133 fully; #1136,
#1137 ~90 %). Every brief starts "audit against main first, implement only the gaps"; a worker that finds the work
done returns the evidence and the shepherd closes the ticket — that is a full, cheap round, not a wasted one.
The open-but-merged state comes from merges without a close step: closing belongs to the merge routine.

## Cross-session state goes stale fast (2026-12-07)
The Claude session's handover listed #1172 as "filed, not fixed" while it was already merged and closed on main.
Rule: before acting on another session's status, check it with one git/gh read (`merge-base --is-ancestor`,
`gh issue view --json state`), and correct the record in the reply.

## Merge conflicts that repeat: the creator's test list (2026-12-07)
`creator/package.json`'s `test` script names every test file, so two removal branches (#1113, #1146) always
conflict there. Resolution: take one side, drop files that no longer exist, add the other side's new tests, then
verify every listed path exists. A glob in the script would end this class of conflict (worth a ticket).
Local-env failures are not merge failures: svelte-check red on `modern-screenshot` was an uninstalled dep (#842
code, lockfile has it) — run the test suite directly and name the env gap in the close comment.

## Lane workspaces and the merge target (owner, 2026-12-07)
"create only a single workspace per lane on demand, do clear them out when finished with the worker and merge changes
to your epic or feature or order run, the merge target for all work is to be determined on initalisation."
Found: 56 worktrees under C:/Development and ~30 build/log/tmp folders on D: (D: at 4.5 GB free, C: at 27 GB) — every
brief named its own worktree and its own CARGO_TARGET_DIR/TEMP. Rule now in vendor-lane-watcher + worker skills:
the run's merge target is fixed at initialisation (run.json `merge_target`, `base:` in every dispatch); one workspace
per lane at `<repo>-lanes/<vendor>-<lane>`, made on demand, cleared by the orchestrator right after the merge; all
build output under the project's one root (SCUTOONS: `.git/deck-target/`, purge via `npm run deck:target -- --clear`).

## The swim lanes went stale for 12 hours (owner, 2026-12-07: "the swim lanes in progress are not updated")
`run.json` `lanes` still showed the 08:20 state at 20:30 (Mistral "dead", Devin on #1168), while 30+ dispatches and
returns happened. Mailbox writes and run.json were two separate steps, and only the first one was done. Rule: posting a
dispatch, reading a RETURN and merging are each one step that includes the lane row (`state`, `current`, `task`,
`dispatch_id`, `recorded_at`) and `build.py`. The real shepherd derives lanes from the outboxes' last
ACK/RETURN/WATCHER line per marker instead of keeping them by hand.

## Lanes need queues, not one item each (owner, 2026-12-07: "you are not delegating enough work to the lanes")
What happened: every lane got exactly one dispatch. Mistral's read-only audits finish in 3–5 minutes, so Mistral sat idle
most of the evening between my polls. The Claude lanes looked idle to the owner while their single item ran. The
shepherd was the bottleneck, not the vendors.
- **Size the load to how long the work takes.** Read-only and doc-only work (audits, prep inventories, research
  notes, merge reviews) needs no workspace and no heavy lock, so a watcher can run several at once: post 3 items per
  Mistral lane at a time. Code lanes keep one dispatch at a time (one workspace per lane).
- **Every code lane has a visible queue** (`run.json` lane `queue`: `[{"n": 1178, "note": "…"}]`, objects, not
  strings — `build.py` reads `q["n"]`). On a RETURN the next queue item is dispatched in the same cycle.
- **Prep goes ahead of the code.** Mistral's read-only prep for the next code ticket (#1178, #1180, #1181/#1182,
  #1183's critical path) is posted while the code lane still works on the previous one, so the code brief starts from
  an inventory instead of a fresh audit.
- **Don't duplicate the vendor's own checks.** The Claude lane re-ran #1184 unit 1's checks under the lock while my
  gate for the same merge queued behind it. Before queuing a merge gate, look at the heavy-lock queue and the vendor's
  outbox; if the lane runs the checks, read its result instead.
- **Watcher heartbeats work.** Both watchers now write `WATCHER … alive` lines (Claude every ten minutes), so "idle"
  vs "dead" vs "busy" can be told from the outbox alone.

## Lane count is a decision to report, not to make silently (2026-12-07)
I added a third Devin lane (Devin C) at 17:35 without telling the owner, reading AGENTS.md's "2–3 workers" as room.
The owner accepted it afterwards ("that is fine then"), with one heavy lock kept. Rules: a new lane is announced when it
opens and drawn in run.json at once; the shared FIFO lock means extra code lanes add editing time, not build time.

## One build at a time, many agents at a time (owner, 2026-12-07)
"two build at a time are not good. the computer is overloaded. but running agents in parallel refactoring and writing
code is fine. since they query against an external api." So: the heavy-lock FIFO stays at one (cargo, wasm, npm
check, servers); the number of lanes is limited by useful work and the lock queue, not by the machine. More lanes are
fine as long as their builds queue; prep and review lanes never touch the lock.

## "Observation stale" had three causes, two of them bugs (2026-12-07)
The page marks a working lane stale when its newest evidence is older than 20 minutes. Found:
1. **ACK was not evidence.** build.py read only START/RETURN/BLOCKED/DONE/COMPLETE from the outbox, but every worker
   posts ACK. A working lane's only proof was the hand-written `recorded_at`, so it went stale 20 minutes after the
   orchestrator last touched run.json. Fixed: ACK counts as START.
2. **One cp1252 byte blinded a whole vendor.** A Devin worker appended an em dash from PowerShell as 0x97; reading
   from-devin.md as UTF-8 threw, and every Devin lane fell back to "dispatch record only". Fixed: the reader replaces
   bad bytes. Rule for workers: append to outboxes in UTF-8 (PowerShell: `Add-Content -Encoding utf8`), and the
   outbox is never rewritten to repair it (append-only).
3. **No evidence between ACK and RETURN.** A worker that is busy for an hour leaves nothing. Now also read: the lane
   holds the heavy lock, or its lane workspace's git index/HEAD moved. A lane with neither is honestly unobserved;
   the vendor's WATCHER heartbeat proves the watcher, not the worker.

## A closed issue with a stale card undercounts the order (2026-12-07 night)
The Scenes order showed 22 built while 33 of its tickets were done: 19 issues across the orders were CLOSED/completed
but their cards still said In progress or Ready (older sessions closed them without moving the card; I closed #510
after moving it to Ready). The page counts cards, so the order looked like it went backwards. Rules: closing and
moving the card are one step (`close()` in the night loop does both); a sweep after each batch moves every
closed-completed issue whose card is not Review on staging/Deployed/Done. Superseded ("not planned") issues are not
moved: they are not built.

## Check for a park before dispatching (2026-12-07 night)
I put #272 in the Scenes track and on Devin C although the owner had parked it on 12-02 ("Park until a show needs
it", on the issue and in decisions/deck.md [scenes]); the worker found the park after building unit 1. Its branch
stays unmerged and parked; the lane was cleared. Rule: before a dispatch, read the issue's comments for a park or an
open owner question, and grep the area's decisions file — a staged track is not a go.

## A state commit swallowed an open merge (2026-12-07 23:42)
The #1179 u2 merge was staged (story.rs union resolved) while its gate queued. Something ran `checkout main` in the
main checkout (reflog `checkout: moving from main to main` — not the shepherd's commands; a worker or another
session in the merge-target checkout), which dropped MERGE_HEAD but kept the index. My next `git add run.json
HANDOFF.md && git commit` then committed the whole merge as a one-parent state commit (8830544ac), ungated. Repaired
without rewriting history: `git merge -s ours a7f64e747` records the parent (tree unchanged, verified). Rules:
- State commits name their paths: `git commit -m … -- <files>`. Git refuses a partial commit during a merge, so a
  state commit can never take an open merge again.
- Check `.git/MERGE_HEAD` before any commit in the merge-target checkout; an open merge is committed only by its gate.
- Nobody but the shepherd runs git commands that move HEAD or the index in the merge-target checkout; workers read it
  only (`git -C <checkout> worktree add` is the one exception).

## The watcher's 15-line tail drops a big batch (2026-12-07 night)
I posted seven backlog markers at once; the watcher reads only the inbox's last ~15 lines, so the first three
(2 lines each plus blank lines) were never seen — no ACK, no RETURN. Rule: post at most 4–5 markers per round and
check for their ACKs on the next poll; a marker without an ACK after one watcher cycle is re-posted at the tail.
(A watcher that reads back to its last acted marker instead of a fixed tail would not drop them — a candidate for
the skill.)

## Parallel units on one crate meet only on main (2026-12-08 03:10)
#1178 (a required input refuses), #1182's follow-up (a new driver test) and #1186 (the driver) were each green on
their own base, and each merge was gated, but the follow-up branched off #1186 before #1178 landed: its new test's
fixture had no Render source wire, which #1178 now refuses. The combined gate (after #1188) caught it plus 3 clippy
lints from code newer than #1188's base. Fixed forward as #1191 on a free lane. Rules: when several lanes work in one
crate (tonight deck-spores results/), gate every merge on main with the whole crate's tests, not the worker's
subset; a worker's "all green" is on its base, not on main.

## Takeover by the next vendor, Devin to Claude (2026-12-08 06:20)
- **A vendor that runs out stops mid-edit, without a RETURN.** Two of three Devin lanes were dirty with uncommitted work, one
  with a debug line in it, and the outbox showed only their ACKs. A takeover starts with `git status` in every lane workspace: commit
  what is there on its branch with "not proven", move the ticket to another lane, then clear the workspace.
- **An allowance nobody can read ends without warning.** Nothing was lost only because HANDOFF was refreshed every cycle.
  The shepherd needs each vendor's remaining allowance as a number, and a threshold at which lanes stop taking new work.
- **Returned is not merged.** Four returned branches were waiting. Each was fine alone; together they did not compile: #1180 u2
  renamed a stored field #1186 u2 read. A text merge without conflicts proves nothing.
- **Integrate in a workspace, not on main.** The returned branches were merged and gated on one integration branch in a lane with a
  warm build; main moves only when it is green. Main had been red for three hours by merging first and gating after.
- **A worker's failed check can be the workspace's fault.** #1190 looked broken because `server/vendor` was a link into the main
  checkout, so PHP ran main's code. Dependencies that resolve their own path (composer) are copied; only node_modules may be linked.

## Lanes and disk (owner, 2026-12-08)
- "with the lanes, each vendor can run 2-3 lanes. not 2-3 item per lane": more lanes with one item each, no stacks. This replaces
  the "3 items per Mistral lane" rule of 2026-12-07.
- "make sure to run one work tree per lane only. and purge that data after the runs and the merge": purging is part of the merge
  step. Builds under `.git/deck-target` took 227 GB with 30 GB free; clearing five finished lanes and a stale build gave 85 GB back.
  About 25 older worktrees still hold over 100 GB. No step of the loop ever owned them: the shepherd tool needs an owner and an
  end date per worktree.
- A worker made its own folder beside the lanes (`scutoons-lanes/run-1190`): the brief has to name the one scratch folder.
- "drive d is slow. use c development preferrably."
- "run all wokers as sub agents": the shepherd hears a finish at once, with no polling. Two starters for one inbox (the shepherd and
  a watcher) would start a worker twice, so a vendor has exactly one starter per run.

## Two sessions answered to the owner at once (2026-12-08)
The shepherd asked about #1187, #1060, #1061 and queued #1195 while another session was getting the owner's answers to the same
tickets. Rules: read the decisions files' newest lines and the issue state right before asking the owner or starting a queued
ticket; one list of open owner questions, and whoever gets an answer takes it off.

## Audits without a closer (2026-12-08)
Nine tickets had two "close" verdicts and stayed open, because read-only lanes may not close and no step of the loop did. The
shepherd closes in the same cycle it reads a verdict, after checking that the named merge is in main.

## Old worktrees (2026-12-08)
21 merged and clean worktrees cleared with `.git/lines/clear-merged-worktrees.py`: it checks merged and clean again, unlinks every
link without following it (one tree held 330), then removes the tree. Merged means HEAD is an ancestor of main; a branch whose
work came in another way stays and needs a look.

## Builds are the bottleneck, not workers (2026-12-08, 07:50)
Three Claude lanes had their code written within 12 minutes, then waited up to an hour: a lane starting with a purged build needs
20 to 30 minutes for its checks, and only one may build at a time. Purging after every merge saves 15 to 25 GB per lane and
costs that warm build. With disk free again, the trade is the owner's: keep the build of a lane that gets its next ticket at once.
- A web worker queued the same failing check four times. A brief has to say: one queued job per lane, read the log before a rerun.
- node_modules linked to a main checkout whose install is behind the lockfile fails every web build. The shepherd checks
  `npm ls --depth=0` for missing packages before it hands out web tickets.
- A watch piped through `cut` delivered nothing: every stage of a watch pipe has to flush per line.
- A detached Mistral worker died after its edits without BLOCKED. No outbox line and no file change for 30 minutes: look at its
  workspace and finish or re-post the work.

## Joining lanes before the checks (2026-12-08, 08:45)
- Three lanes in the same files returned within the hour. One worker joined all three branches and ran one script, instead of three
  gates of 25 minutes. The next unit starts on the joined branch while its checks run.
- A stopped `heavy-lock.mjs run` leaves its ticket for two minutes, then it is dropped; a killed holder leaves the lock itself until
  someone runs `heavy-lock.mjs release <name>`.
- The linked node_modules makes TypeScript and the content tests read main's packages, as the linked vendor folder did for PHP.

## A hanging job held the only build slot for 35 minutes (2026-12-08, 09:40)
A browser test waited on a `curl` without a time limit for a page that never answered; four lanes queued behind it, and the page
showed the lane as busy. Rules: every network wait and browser run inside a locked job has a time limit, and so has the job
(`timeout 45m bash <script>`); the lock needs a longest hold time and the last log line of its holder on the page. A shepherd that
sees a hold over 20 minutes looks for a running compiler before calling it a long build.

## A known trap has to be in the brief (2026-12-08, 10:15)
Three workers hit the same sccache limit on web-sys (os error 206; cure: an empty `RUSTC_WRAPPER` for wasm32). It stood in older outbox
lines only. A trap seen twice goes into the common brief the same cycle, for every vendor.

## Cheap workers first (owner, 2026-12-08)
- "i want to save allowance": free models (Devin on SWE 2.1, DeepSeek V4.1 Flash high) and Mistral build prepared one-hour units; Claude
  takes new shared contracts, joins that clash in meaning, and end-to-end proofs. This works because an inventory with file and line and a
  done-when per unit exists before the code dispatch; a cheap model gets no open design question.
- A dispatch names the one allowed model, and a missing model is a BLOCKED, so a free lane never turns into a paid one.
- A new outside vendor gets a data line in its brief: public code only, no database, seed, keys or logs.
- The shepherd's own context costs too: every wake reads it again. Returns come batched every 15 minutes; blocks at once.
- A worker posted a comment as `@file` text; results posted elsewhere are read back once.

- 2026-12-08, cost: an empty session is about 76k tokens, a shepherd after a compaction 133k, and it compacts by itself only at 970k; every wake rereads all of it. Watches that expire every 30 minutes, interim subagent notices and outbox tails were wakes without a decision. Answer: `shepherd.py wait` sleeps without a model and returns a digest, a lane's return stays open in the files and not in a session's memory, one start page, a fresh session above 200k.
- 2026-12-08, builds: one at a time is the bottleneck; a lane keeps its build between tickets while C: has over 80 GB free (owner's yes).
- A codegen template that holds logic is a hand twin: check new .tpl files for math before merging (#1214 u2).
- 2026-12-09: a Devin worker uploaded its pictures to the GitHub ticket (#1227); rule is chat only, no uploads. Say it in the brief.
- 2026-12-09: Mistral is out of allowance (owner). Mistral lanes get no new dispatch; their work moves to Devin or DeepSeek lanes; Codex fills from the 10th.
- 2026-12-09 shepherd 4: Mistral's work checked, all saved in main: #1222 u3 (8ed2136fc, merged as 160055aa8), #659 (626fdb00b is patch-equal to 292426942, merged in ede78af74, mistral-c worktree clean), #1199 u3 never started. mistral-a folder is non-git residue, no work in it.
- 2026-12-10: #1222 u6 left the open-holder row (rule 1, format-2 holder with fill and no ref stands as the two-legs mannequin) unbuilt: needs a cast member without an address, changes the story casting contract. Owner decides: a U7, or editor-only. #1222 stays open; D10 night pictures not taken.
