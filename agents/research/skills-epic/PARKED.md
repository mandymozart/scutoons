Status 2026-11-29: PARKED by the owner (#924, Epic: Skills) – *"park it in the repo. collect all work that was done. and let me decide when to continue this work"*. Nothing here is to be built or merged until the owner says so. This file is the entry point when it resumes.

# Epic: Skills – the parked state

## What exists (all on `feature/924-shared-ai-library`, pushed to GitHub as a backup 2026-11-29, not in main)

| What | Where | State |
|---|---|---|
| The concept | `agents/research/SHARED-AI-LIBRARY.md` | round 1 + a second review; 5 of 9 questions answered |
| The owner's decisions of 2026-11-26 | `agents/decisions/creator.md` (drivers for LLMs and APIs · every creator publishes skills · no LLM in shows yet, the deck prepared), `agents/decisions/law.md` (`[plan-integrate]`, `[mcp-byo-ai]` ×2) | recorded; **not in force on main** |
| RULES G2 rewritten ("no in-app AI" dropped; AI's place is the spores) | `agents/RULES.md` | on this branch only – main and #929 still read the old G2 |
| The cycle as a skill | `.agents/skills/feature-plan-and-integration/SKILL.md` | superseded in part by the shared `handoffs` and `lap-loop` skills (C:\Development\agents\skills) – reconcile, do not keep both |
| Lap 1's hand-over to Codex | `agents/research/skills-epic/HANDOVER-LAP1.md` | as sent 2026-11-26 |
| Codex's own report of lap 1 | `agents/research/skills-epic/CODEX-LAP1-REPORT.md` | as left 2026-11-26 03:14 |
| Skills 1 (#925): the kinds skill, prompt, model, decision | commit `f0f188d36` – 26 files: `server/schema/content/ai-library.schema.json`, `EntityKey.php`, `UniverseIndex.php`, `ExtendedLibrary.php`, `deck/protocol/src/ai_library.rs`, `shared/api/src/ai-library.ts`, tests | built by Codex, committed by Claude **unreviewed**; only Codex's own focused checks |
| Skills 2–4 (#926, #927, #928) | – | not started |

## Assessment, 2026-11-29

**Skills 1 against its ticket (read, not run):** creator-only id kinds ✓ · one schema → TS and Rust ✓ · skill files pinned by asset and version ✓ · out of the reader's snapshot ✓. Deviations: the Library lists the kinds only with `ai=1` (the ticket: listed); a description may be 1,536 characters – the open standard says 1,024 (the ticket's number was wrong); a prompt's slots claim "the existing inline variable syntax" – not checked against EXPRESSIONS.md. No lap 2 review happened.

**Codex's three questions, unanswered:** #926 how to keep older show and scene versions whose published history was overwritten · #927 may a run name draft skills, prompts and models (the concept §3a says yes, with the purge guard) · #928 the description limit (→ 1,024).

**Against the Spores epic (#929, Codex 2026-11-26…28; neither epic knew of the other):**
- *Built there that this concept waited for:* the creator's Generate stub is gone – Generate is drawn by the deck's Spores widget (`69b817533`), read-only, nothing stored; generator spores have typed inputs and an output; the weave contract has an Interface and faces.
- *Not built there:* a `generator:<id>` document, pins or versions on spores, runs, LLM drivers, Library types or pickers for skills, a slot that picks a generator. The storage this concept describes is still entirely open.
- **Name clashes to settle before anything resumes:**
  - **"driver" is taken.** In the weave contract a driver is a runtime: `reader | xr | conductor | deck | server | editor`. This concept (and the owner's answer of 2026-11-26) uses it for a provider or LLM adapter. One of the two needs another word.
  - **"generator" has three meanings:** the provider adapters (`generator:<id>` in `UniverseIndex.php`), the spore types of Generate (`generator:image`, `generator:voice` …, `creator/src/lib/spores/generate.ts`), and this concept's stored workflow document. `generator:canvas` is the Generate level's address.
  - **"a weave is never stored (only its canvas)"** is the contract's first line. This concept's generator document stores a `weave`. Either the generator is the one stored weave, said so in the contract, or its content gets another name.
- *To absorb:* faces and groups are stored inside the document that owns them (`spore_faces`, `spore_groups`); a group is local to its canvas, a module crosses canvases (the owner's ladder value → group → module → core); creator edits are saved as drafts of the owning document; #929's RULES (epic branch D3, sub-issues C8, Codex shifts B11) repeat this branch's `[plan-integrate]`.

**Merging:** code merges cleanly with main and with `feature/929-spores-lap1`; `agents/decisions/creator.md` and `law.md` conflict textually (both sides added lines at the top – keep both). This branch is cut from an older main (99ca65565).

## When it resumes – in this order
1. The owner's word, and his answers: the cut-off line *"also how we can handle."*; the first real case; the three name clashes above.
2. Rebase the concept on the Spores epic as it then stands; redraft §2 (names), §3a (the stored weave) and §9 (gaps).
3. Lap 2 of Skills 1: Claude reviews `f0f188d36`, runs the checks, Codex refactors.
4. Then #926 → #927 → #928, by the `handoffs` and `lap-loop` skills; designs before any UI.
