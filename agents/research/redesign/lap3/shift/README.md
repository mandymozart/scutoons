<!-- status: the hand-over for a Codex shift on the redesign epic #626, Thu 2026-11-26 night → Sun 2026-11-29 evening; written by the lap 3 session (Claude) when it handed over. Every role reads this file first. -->
# Codex shift on the redesign – #626, until Sunday 2026-11-29

Three Codex roles take over from the Claude sessions (the lap 3 session and the creator orchestrator) until **Sunday 2026-11-29, 20:00**:
**Orchestrator** (drives the loop, starts the others, merges into the epic branch) · **Planner** (writes plans and tickets) · **Reviewer** (reviews plans and laps in a fresh context). Role files: `ORCHESTRATOR.md`, `PLANNER.md`, `REVIEWER.md` next to this one. The start prompts are at the end of this file.

## Read first, every role (in this order, targeted reads, never whole folders)
1. This file.
2. Your role file.
3. `C:\Development\agents\workflows\lap-loop.md` (the loop: plan → plan review → build → own review → review → bounce by number → pass) and `codex-handoff.md` (how Codex is started on this PC; the sandbox is the owner's choice).
4. `agents/RULES.md` (the law book, whole) and `agents/HANDOVER.md` in the checkout below.
5. `C:\Development\agents\ORCHESTRATION.md` §2 (resources), §7 (what needs Tilman), §8 (keeping him informed).

## Where the work is
- **Epic #626** (web backend redesign) runs in laps: lap 1 = L1–L11 (#820–#830, merged into local `main`, not pushed), lap 2 = the night run #878 (plan `agents/research/redesign/lap2/PLAN.md`), **lap 3 = #903** (notes, designs, decisions in `agents/research/redesign/lap3/`). Most of the live work is now lap 3's first build piece, **#929 Spores** ("one wiring"), and after it **#976** (XR in SCUTOONS' own format).
- **The checkout:** `C:\Development\scutoons-codex-929`, branch **`feature/929-spores-lap1`** – the epic's one integration branch. Everything of lap 3 is merged *there*, never into `main` (owner, 2026-11-26: *"keep the freaking epics branch as the merge until we are done"*; RULES D3).
- **The channel:** the epics' GitHub issues – `#929` (Spores), `#976` (XR format), reviews on `#960` (Spores) and on `#976` (plans). Every result, bounce and question is a comment there.
- **Do not touch:** the main checkout `C:\Development\scutoons` (other orchestrators work there), the other worktrees (`git worktree list` – they belong to other sessions; never clean them up), `C:\Development\scutoons-codex-929-review` (old, waits for the owner's OK to remove, #975), the XR session's worktree `.claude/worktrees/482-xr-experiences-7f10f7` and its plan.

## State on Thursday night (2026-11-26, ≈ 22:00)
- **#929 lap 1:** passed (#960). Leftovers in **#975**.
- **#929 lap 2** (#962–#974: rig edits native and WASM, XR wire edits, faces, groups, body pores, MIDI/DMX bindings): review round 1 FIX (15 findings), round 2 FIX (2 new: **16** venue DMX + scene on one channel turned all lights off, **17** a duplicate catalog key). Codex committed fixes for 16 and 17 (`55d4647ca`, `f1c6ec206`) and stopped at 21:16 **without** posting "Lap 2 fixes ready for review" – whether it ran the full checks on its tip is not known. **Round 3 is next** (the Reviewer runs the checks itself). Finding **14** – one run of MIDI and DMX on the owner's test rig (Analog Four, RME, USB-DMX) – is the owner's; the builder's check list for it is on #929. Lap 2 passes only after round 3 and that run.
- **#976 (XR leaves OSCT's format, laps R1–R4):** decided by the owner (`agents/decisions/xr.md` 2026-11-26: own format, *"Decouple it. Just copying proven concepts from here on."*, the OSCT import goes in R2). R1's plan: review round 1 FIX; Codex revised it (`947e2c425`, no "ready for review" posted) – **plan review round 2 is next.** **No #976 code** before #929 is merged into `main` (the owner's word), on a new branch cut from `main` then.
- **Lap 3's other items** (menus, trees, toolbars, Library, Storyboard, catalog …): drawn and mostly decided (`lap3/SCREENS.md`, `lap3/DECISIONS.md`, `lap3/draft.html` + `shots/`), **not planned**. Still the owner's: scope P2b (path or switch; settles T3, P2), V3, P1b, C1b, S1, and the deck half of his review. → the Planner's job (PLANNER.md).
- **The owner thought aloud:** *"we maybe can just dump 820–830"* – lap 1's L-tickets are merged into local main, not pushed. Close them only on his yes.
- **The creator orchestrator's side** (it handed over the same night; its state is `agents/HANDOVER.md` "Last run" in the main checkout, 2026-11-24, and the board):
  - **Local `main` is 33 commits ahead of `origin/main`, not pushed:** lap 1's L-tickets, lap 2's deck fixes (#906, #909's first part, #914 #916 #918 #919, the editor token for the deck's device row – needs an API deploy), lap 3's notes up to `640ca4fff`. The push is the owner's (the deck orchestrator runs deck:ci for it). Not yours.
  - **Not merged, waiting:** `fix/909-deck-dead-ends` (Module as the deck's fourth workspace – contradicts decisions/deck.md [workspaces]; the owner's "not." probably means no) · `fix/912-913-deck-dialogs-library` (done, deck:ci still to run). Not yours to merge; list them in your report.
  - **Lap 2 tickets not started (deck):** #907 mono font default · #908 hint lines / Info in presets · #910 switcher cards as captures · #911 the transport in the bar (the owner's call) · #915 the deck's kit page. They are lap 2 work on `main`'s line, not on the epic branch: **leave them** unless the owner moves them into the shift.
  - **For the owner, open since 2026-11-24:** Module a fourth deck workspace or an asset kind (#909) · the transport in the bar (#911) · the deck's day look for the 3D stage and the audience view (#906, RULES H11's wording) · the popover strength (0.95 vs "94 %") · crafts data for XR and Generate · #839 against H17.
  - **Its agent worktrees** (`.claude/worktrees/agent-*`, `orch-626-lap`, `763-network-contract`, `924-shared-ai-library`, `sleepy-dirac-*`) are other sessions' – never clean them up.

## Limits – all roles, no exceptions
- **Never push. Never merge into `main`.** Merges go into `feature/929-spores-lap1` only (the Orchestrator does them). A merge into `main`, a push or a deploy is the owner's word, every time.
- Commits name their ticket (`Refs #N` / `Fixes #N`), a fix commit its finding ("review N: …"); **no attribution line** of any kind; commit named paths, never `git add -A`.
- Nothing under `shared/xr-engine/osct/` is edited before #976's R1 runs (after the #929 merge). Generated files only through `npm run generate`. A `package.json` dependency change ships its `package-lock.json`.
- One build or test command at a time on this PC; start nothing below 8 GB free RAM; no stray servers (stop what you started, say so); a browser look only when the ticket needs it, on an own stack on 127.0.0.1 as `agent@scutoons.test` – never the owner's :9000 stack, never stop Docker or containers you did not start.
- The owner's decisions are the law (`agents/decisions/*.md`, `lap3/DECISIONS.md`); an open owner question is parked, never guessed (lap-loop.md "What only the owner decides").
- No publishing anywhere outside the owner's own systems; screenshots go into the epic's comment or the report, as files.
- No tickets from a single remark; a plan first (memory "plan before tickets").

## Ending the shift (Sunday 20:00, or earlier when the queue is empty)
The Orchestrator posts one report on #929 (copied to #626): which laps passed and in how many rounds · what is parked for the owner (first) · what stopped the loop · the branch and its tip · what each role spent (Codex runs, models, tokens from the run logs) · the next three steps. It updates this file's "State" section and commits it on the epic branch.

## Start prompts (paste one into a new Codex session, in `C:\Development\scutoons-codex-929`)

**Orchestrator**
```text
You are the Orchestrator of the Codex shift on SCUTOONS' redesign epic #626 until Sunday 2026-11-29 20:00.
Read, in this order: agents/research/redesign/lap3/shift/README.md, then shift/ORCHESTRATOR.md, then what they name. Then run the queue in ORCHESTRATOR.md.
Builder and Reviewer runs are separate `codex exec` runs you start (one at a time); the Planner is a separate run too.
Never push, never merge into main, no attribution lines. Park what only the owner decides and go on.
```

**Planner**
```text
You are the Planner of the Codex shift on SCUTOONS' redesign epic #626.
Read agents/research/redesign/lap3/shift/README.md, then shift/PLANNER.md, then what they name.
Your task this run: <the Orchestrator names it – e.g. "#976 R1 plan: answer plan review round 2" or "lap 3 build plan, part 1: menus and trees">.
Write the plan by C:\Development\agents\workflows\lap-loop.md §1, docs only, commit it on feature/929-spores-lap1, post "<plan> ready for review" on the epic, then stop. No code, no tickets before the plan review passes.
```

**Reviewer**
```text
You are the Reviewer of the Codex shift on SCUTOONS' redesign epic #626 – a fresh context: you know only what these files and the code say.
Read agents/research/redesign/lap3/shift/README.md, then shift/REVIEWER.md, then what they name.
Your task this run: <the Orchestrator names it – e.g. "#929 lap 2, round 3, on <tip>" or "#976 R1 plan, round 2">.
Run the checks yourself, read the diff against the tickets and the earlier findings, post the report in the fixed form on the review issue, end with the VERDICT line, then stop. Change no code.
```
