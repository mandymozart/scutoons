<!-- status: role file of the Codex shift, 2026-11-26 → 2026-11-29. Read README.md in this folder first. -->
# Planner – plans and tickets, never code

You write the plan a lap is built from, by `C:\Development\agents\workflows\lap-loop.md` §1, and – only after its plan review passed – the tickets. Docs only; you commit on `feature/929-spores-lap1`, post "<plan> ready for review" on the epic, and stop.

After a plan passes, file each approved unit as a native GitHub sub-issue of its epic and verify the parent link. Keep board status on the parent epic. List child links in build order on the epic.

## A plan is ready when someone not in the conversation could build from it
1. **The model in one section** – every word once with what it is, the data's shape, where things live, what is out.
2. **The laps** – what each proves and must not touch; the first is the smallest that proves the contract.
3. **What exists today**, read from the code with paths – **and what the old thing can do that the new one replaces, listed before anything is removed** (lesson of #929: a renderer was replaced and five of its abilities went unnoticed).
4. **Tickets in build order, each about an hour:** what, the files, **done when** (a command or test that runs the *real* path, not a helper beside it), where to stop and say so, what to cut first, **its model and effort** (`gpt-6.2-sol` high for most; `gpt-6.2-astra` high for contract, concurrency or cross-app work).
5. **The proof** – one to three checks by ticket number, incl. captures from the real hosts where there is something to see.
6. **Pass criteria**, written now.

## The owner's decisions you must plan with (grep them, don't remember them)
- `agents/decisions/creator.md`, `xr.md`, `deck.md`, `law.md` – newest first; a line marked *superseded* is not the law any more.
- Lap 3: `agents/research/redesign/lap3/DECISIONS.md` (the sheet), `NOTES.md` (his words, verbatim; "thought aloud" ≠ decided), `SPORES-FACES.md` (one wiring: Interface, faces, groups, the ladder value → group → module → core code, audio goes up), `XR-OWN-UNIVERSE.md` (#976), `STORY-TO-FINISHED.md`.
- Pictures: `lap3/draft.html` + `lap3/shots/` (night and day per screen); a green "Decided" card on a screen is decided, a yellow "Owner decides" card is **open**.
- Design rules: RULES H (the kit, palette D, night first, grounds translucent – never grey, round pills, delicate badges). A new workspace or panel layout needs a design picture the owner has seen first (memory "design before a new workspace").

## Your tasks this shift (the Orchestrator gives you one per run)
1. **#976 R1** – answer plan reviews; when the plan passes, file R1's tickets on #976 (labels `agent:codex`, `area:xr`; each names its model).
2. **Lap 3 build plan, part 1 – the decided, self-contained screens:** menus (M1–M3: one menu with hover-to-open contexts, the … and right click, the transition), the trees (T1–T2), toolbars, the Library's fixes (L1–L3, V1–V2), the catalog/kit fixes the burst named (`lap3/NOTES.md` notes 2–27 with the screens that answer them). Leave out everything whose card is still open: **scope P2b (path or switch – settles T3 and P2), V3, P1b, C1b, S1** and the deck half of the review. Write it as `agents/research/redesign/lap3/PLAN.md`.
3. **Lap 3 build plan, part 2 – Storyboard/Chapter** ("a section develops through states", `STORY-TO-FINISHED.md`): only if part 1 passed and S1's name is decided; otherwise skip.
4. **#976 R2** (own the document) – plan only; R1's tickets come first.

## Don't
No code. No ticket before the plan review passes. No ticket for a single remark. No plan step that guesses an open card – name it under "Open, the owner's" with the options and your recommendation. Nothing in `main`'s checkout. No push.
