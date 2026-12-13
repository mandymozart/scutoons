# SCUTOONS – orchestration specifics (limit 100 lines)

The workspace rules are `C:\Development\agents\ORCHESTRATION.md` (roles, resources, slots, brief, merging, usage §10–§11; the old path
`C:\Development\ORCHESTRATION.md` only redirects). This file holds only where SCUTOONS differs or adds; where the two disagree this file wins
for SCUTOONS, the owner's words win over both. The law is RULES.md (B = sessions, A7 = the core guard); this file is the how.

## Where SCUTOONS differs
- **Work runs as an order** by the shared [order](C:/Development/agents/skills/coding/with-project-management/order/SKILL.md) and [shepherd](C:/Development/agents/skills/coding/with-project-management/shepherd/SKILL.md) cards
  (`python C:/Development/agents/lanes/shepherd.py scutoons <command>`). The order's branch `order/<name>`, made from `main`, is the merge
  target (`merge_target` in `agents/shepherd.json`); the main checkout `C:\Development\scutoons` stays on it while the order runs. The shepherd
  merges each return and pushes the order's branch after the merge, never forced; `main` moves only on the owner's word (RULES B3, B4, D3;
  2026-12-13 [order-branch]). The build runs per epic: when an epic's last ticket is merged and at the order's end, `node scripts/deck-ci.mjs
  --no-release` and `npm run check` under the heavy lock; a worker runs only its ticket's checks at the end of its unit (2026-12-13 [ci-push]).
- **Lane workers** push their lane branch `<lane>/<ticket>` and never merge (RULES B2). As many as lanes, at most 3 per vendor account, one build
  or CI run per machine (RULES B1, 2026-12-13 [lane-workers]). Never the database `scutoons`, the container `scutoons-mariadb-1`, the API on
  :9000, the owner's phones or 8th Wall's binary (owner 2026-12-08).
- **One git operator** per checkout at a time: while a worker commits in the shared checkout, the orchestrator commits nothing there.
- **Stop for the owner** only for data loss, production moves, public API changes, unbooked costs, graphics (RULES L7); grep decisions/ first.

## Starting a worker (model and effort)
Who starts a worker is `starters` in `agents/shepherd.json`: Claude workers are the shepherd's own subagents (Agent tool, description starts with
`#N`), Codex workers the shepherd starts with the `codex exec` line `dispatch` prints plus `--dangerously-bypass-approvals-and-sandbox` ([codex-sandbox]), Devin and DeepSeek workers their watcher session (the owner
says "you are the <vendor> lane watcher for scutoons"). Every worker's prompt is one line, `python C:/Development/agents/lanes/lane.py brief
scutoons <marker>`; SCUTOONS's own part is `agents/LANE-BRIEF.md`. The model per vendor and tier is `agents/lanes.json`: Devin on SWE 2.1 only and
DeepSeek on V4.1 Flash high only, both free; Claude only for new shared contracts, joins that clash in meaning and proofs (owner 2026-12-08
[models]). Mistral (out of credits) and Qwen (slow and wrong on a one-file test) are parked (owner 2026-12-11). Outside an order a worker is still
`Agent(model: opus, effort: high, isolation: worktree, run_in_background: true, prompt: <the brief>)` (owner 2026-11-04).
**Changeover** at 200,000 tokens of context, by the owner's click, and the booking per round: `grep -n '\[changeover\]' agents/decisions/law.md`.

## Brief template (copy, fill, send – ≤ 25 lines; rules go BY POINTER, never pasted)
```
#N <what> — session title starts with #N
Issue: #N (`gh issue view N --comments`). Use `npm run backlog -- set N "In progress"` for standalone work or pass the parent epic number for epic work. Report individual child progress on GitHub.
Background: 3–5 lines. Owner decisions that bind this: keys [a] [b] in agents/decisions/<topic>.md (the worker greps them), not pasted text.
Read, nothing more: CLAUDE.md → agents/RULES.md (whole) → agents/HANDOVER.md → <topic doc §x>.
Branch: <kind>/N-<title> from main <sha>, own worktree, own `npm install`. No merge, no push, no attribution line (RULES B2, B4).
Scope: <checklist>. Other workers touch: <files> — stay out.
Acceptance: <the issue's done-when>. ALWAYS, for deck / shared / viewer / creator-deck work: "no logic/scene/rule/default/text in
  TS/Svelte that the core has or should have" — `npm run check:core-only` green, baseline not grown, `npm run deck:ci`; say "twins
  introduced: none". Anything you keep outside the core is a ticket first (AUDIT.md §7).
Checks (named, one at a time, each once): <list>.
Background jobs: one job, one watcher – a wait that times out keeps waiting on the same task or reads its output, never starts
  another loop; stop every watcher and `tail -f` you started before reporting (2026-11-19: 25 idle loops on 3 jobs).
Model · effort · caps: <e.g. Sonnet 5.5 medium · 100 turns / $15 | Opus 5.5 high> (agents/models.json; complexity:S/M/L on the issue).
Report ≤ 15 lines: branch + tip SHA · done per checklist item · checks and results · left out and why · twins/"for now": none or listed ·
  servers stopped · turns / cost. Comment it on the issue. Last: `python C:\Development\agents\costs\report_usage.py --issues N`.
```
An orchestrator that pastes rule text into a brief is doing it wrong: if a rule is missing from RULES, fix RULES; if the worker did not
follow a pointer, that is a finding, not a reason to paste. Grep the area's decisions file before filing an issue or writing a brief (RULES B6).

## Checks (one at a time)
- `deck/` (Rust workspace): `cargo test` and `cargo clippy` in the crate touched; the `pipewire` feature builds only on Linux. This machine's clippy
  may be newer than a worker's: `npm run deck:ci` here before every merge.
- deck:ci's changed tier (#604, the default since 2026-11-16): `npm run deck:ci` runs only what changed since the last green run. That is the touched
  crates and their users (tests, clippy, the guards); a hub crate (core, space, engine, kit, show, module, relay, the wasm crates), the workspace files
  or shared/live* run the whole default tier. The whole default tier is `--all`, and the pre-push hook runs that one before every push to `main` (2026-12-13 [ci-push]).
- deck:ci's green stamps (#524): a step green on the same clean tree – in any worktree – is skipped and named, so the rerun before a merge and the
  pre-push hook take seconds after the worker's green run; a dirty watched path runs everything, `--fresh` forces.
- Deck builds (#526): a worktree builds into `<git common dir>/deck-target/<id>` (sccache shares the registry crates) – set up by its `npm install` and by deck:ci,
  nothing for a worker to do; a worker never sets one `CARGO_TARGET_DIR` for several worktrees and never deletes another's build. Sizes and clearing:
  `npm run deck:target` (`-- --clear` the stale ones; the main checkout's `deck/target` only with `--main`).
- **Lane runs: one build root, one workspace per lane** (owner 2026-12-07: *"keep the build targets in one folder you can
  purge when hard disk gets low"*; the shared [vendor-lane-watcher](C:/Development/agents/skills/coding/with-project-management/vendor-lane-watcher/SKILL.md)
  contract). Merge target: the order's branch (`merge_target` in `agents/shepherd.json`), checked out in `C:\Development\scutoons`.
  Lane workspace: `C:\Development\scutoons-lanes\<vendor>-<letter>`, made by the worker from `lane.py brief`, removed by
  `shepherd.py merge`. Its setup: `npm run deck:target -- --ensure` (the `.cargo/config.toml` into the root;
  no `npm install` needed for it) and, for npm checks, junctions to the main checkout's `node_modules` (no installs).
  **All build output lives in `<git common dir>/deck-target/`** (`C:\Development\scutoons\.git\deck-target\<lane id>`
  plus sccache): a lane's fixed path keeps one warm build across tickets. Logs and temp files go to
  `.git/deck-target/<lane id>/scratch/`. **No brief sets `CARGO_TARGET_DIR`, `TEMP` or a log folder on D: or anywhere
  else** (the 2026-12-07 sweep found ~30 such folders on a full D:). Disk low (< 30 GB free on C:): when
  `heavy-lock.mjs status` shows nobody holding or waiting, `npm run deck:target -- --clear --all`; otherwise
  `--clear` (gone worktrees only).
- **One heavy job at a time, any number of agents** (owner 2026-12-07: *"two build at a time are not good. the computer is
  overloaded. but running agents in parallel refactoring and writing code is fine. since they query against an external
  api."*). Every cargo, wasm, `npm run check`, test suite and server goes through `scripts/heavy-lock.mjs run`; never two.
- **After every merge: free the merged build** (owner 2026-11-14: "yes. do that." – the drive runs full): `shepherd.py merge` removes the lane's
  workspace and branch, then `npm run deck:target -- --clear`. Never `--all` while a worker builds.
- In the main checkout never `git commit -a` / `git add -A`: the owner's uncommitted files ride along (2026-11-14, 84cf4f2d). Name the files.
- The full tier `npm run deck:ci -- --full` (the fat-LTO release build instead of the release check) runs at the end of every shift and before a deck release.
- Web apps: `npm run check` and the area's `check:*` script; no dev server unless the task needs a look.
- Server: `npm run dev:db test` (MariaDB, ~15 min, 487 tests on 2026-10-29). Heavy, one at a time (the heavy lock): this, the deck ISO
  (`npm run deck:iso`, archiso in Docker), the local MariaDB, the dev servers and any headless browser.
- Never chain the merge commit behind a piped check (`npm run deck:ci | tail && git commit`): the pipe's exit code is `tail`'s, so a failed CI
  still commits (2026-11-01, PR #227). Run the check, read its own exit code, then commit.
- **Before every merge of deck work: the diff check** (AUDIT.md §3.4): `git diff main...<branch> -- shared/ viewer/ creator/` for new scene /
  patch / rule / default / range / text literals or branching on catalog kinds in TS / Svelte; a twin of Rust logic is a defect (RULES A6) –
  fix or ticket it before merging; say in the merge note that it was checked. Do not merge on the worker's report alone (P6, 2026-11-03).
- **Rerun the audit often** (AUDIT.md §2; owner 2026-11-03 [audit]): after every leg, at the end of every night shift, after every ~5 merged
  deck / shared / viewer tickets; write "merged since last audit: N" in HANDOFF. `npm run audit:bridge` is its counter (deltas since the last
  `bridge-audit-N` tag – tag the commit of a finished pass). A move ticket (#359 #360 #364–#376) merges only with its headless `expected_fail` scenario green.

## Hardware – only the owner
- Writing a stick needs an elevated PowerShell on the owner's desk (UAC cannot be clicked over Remote Control); never the LaCie (owner data);
  back a stick up before overwriting it.
- Tests on the X1 / any deck are morning work for the owner: the worker lists exactly what to look at.

## Gallery and morning
- No gallery (workspace "Publishing"): screenshots go into the chat with the summary; deck work that is code-only says so and names what the
  owner checks on the X1. The morning summary replaces HANDOVER "Last run"; every issue gets its own comment (RULES C5).
