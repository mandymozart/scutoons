# Handoff – where the SCUTOONS shepherd left off

A new shepherd or orchestrator starts here. This file lists no state: the run lives in the agents tool
(agents.porschuetz.de). What is built, running, open or waiting is printed by the commands below, never copied here
(the shepherd card's [handoff reference](C:/Development/agents/skills/coding/with-project-management/shepherd/references/handoff.md)).
The file's history before the cut to the shared shepherd (#1240, 2026-12-13) is in git: `git show pre-net-cut:agents/HANDOFF.md`.

## Starting a session (in this order)
1. Read `CLAUDE.md`, `agents/RULES.md`, `agents/HANDOVER.md`, the auto-memory index, `agents/ORCHESTRATION.md`, then this file.
2. Follow the [shepherd card](C:/Development/agents/skills/coding/with-project-management/shepherd/SKILL.md), section 1. `S` below is
   `python C:/Development/agents/lanes/shepherd.py scutoons`:
   - `S take --order <the order file named in agents/shepherd.json>` claims the run (one holder; a refusal names it).
   - `S start` shows the order from the tool, each lane with its watcher, the returns not merged, free disk, the build lock.
   - `S next` says what can start; `S report` what merged and what waits for the owner.
3. `git status` (other sessions' uncommitted work is not yours) and `git log --oneline -8`. The main checkout stays on the
   order's branch (`merge_target` in `agents/shepherd.json`).
4. Where the last session stopped: `S start` shows its `S save` message.

## Rules that bite (details in RULES / ORCHESTRATION / decisions)
- **Pushes:** the shepherd pushes the order's branch after each merge (`S merge` does it), never forced. `main` moves and is
  pushed only on the owner's word; a push to `main` deploys (RULES B3, B4, D3).
- **The pre-push hook** (`npm run hooks`) runs the deck CI only for a push to `main`; GitHub's workflows start only on `main`.
- **Builds:** one per machine, under `node scripts/heavy-lock.mjs run`; the order's build runs per epic (ORCHESTRATION).
- **Phones test over the LAN, not by pushing:** `npm run dev:lan` serves https://<LAN-IP>:4100 with the API and the local relay
  proxied. SCUTOONS ports: 7000–7099, 4100–4199, 9500–9599.
- **No Claude attribution** in commits or PRs.
- **The push of main runs more than the lanes do** (2026-12-14, the close of deck-unification): the pre-push deck CI ran clippy
  with a newer lint (`cloned_ref_to_slice_refs`) and the core-only budgets, and the deploy ran PHPStan over the server and
  its tests; three pushes and one deploy failed on code the lanes had passed. Before asking the owner for the push of main,
  run `npm run deck:ci -- --quick` and `php server/vendor/bin/phpstan analyse` (from server/) once. A running `relay.exe`
  or `deck.exe` from `deck/target/debug` blocks the build (Access is denied): stop your own first.
- **The deck on the X1:** `npm run deck:update -- --no-serve`, serve `deck/target/release/deck-update.exe serve deck/os/out/update`
  (port 7790), then `ssh root@192.168.1.166 'deck-update now'`; stop the server afterwards. Killing cage on the X1 needs the
  owner's OK each time.
- **Usage:** `S book` books the workers; the shepherd's own report is `python C:\Development\agents\costs\report_usage.py
  --role orchestrator --issues <N> --note "billing_mode=..."` (workspace CLAUDE.md "Reporting usage").

## Tools outside the repository
- `.claude/launch.json` (gitignored): `viewer-lan`, `viewer` (8000, local API), `api`, `cdn`, `viewer-prodapi` (4101: the viewer
  over plain http against the production API; after `npm run dev:launch-json` add it again).
- The workspace rules: `C:\Development\agents\ORCHESTRATION.md`; the model per kind of task: `C:\Development\agents\models.json`.
