<!-- status: research, 2026-11-26 – nothing built; the refactor's laps wait for the owner's answers in "Open". Lap 3 notes 57–58. -->
# XR in SCUTOONS' own universe – what it takes to stop keeping OSCT's format

## The owner's words (2026-11-26)
*"Why do we need to keep OSCT format? We won't be able to keep up compatibility, I am pretty certain of it. Let's just research what we need to be closer to the SCUTOONS own universe … and refactor."*
Said on the lap 2 review's finding 15: lap 2 stored spore faces inside OSCT's `logic.canvas`, a key OSCT's format does not have.

## Why the format was kept – and why that ends
Every reason on record is about OSCT, none about readers:
- a cheaper merge later ("the closer the stored shape is to OSCT's, the smaller that function and the cheaper the later merge" – `research/XR-SHARED-CORE.md` §5);
- a shared core later (decisions/deck.md 2026-11-10: "a shared core is a good idea", generalised "with the next XR project");
- OSCT moves fast and its editor is ahead, so the copy follows OSCT's newer commits (decisions/xr.md 2026-11-21, 2026-11-23);
- fixes go into OSCT, not the copy (`shared/xr-engine/README.md`: "`osct/` is an unchanged copy. Never edit a file in it").

The owner's word ends all four. **The first collision is already here:** OSCT's guard (`osct/shared/types/logic.ts:103` – a canvas has only `groups, notes, folds, exposed, positions`) runs in the reader's `loadGameConfiguration` and throws on lap 2's `sporeFaces` – read in the code, not run: an experience with one authored face does not open for a reader. That is bounced to Codex as finding 15 on its own (below), whatever the refactor decides.

## What is OSCT's today (read on `feature/929-spores-lap1`)
| Part | Where | Size |
|---|---|---|
| **The copy** | `shared/xr-engine/osct/` – engine (scene, content, tracker), shared (types, guards, text), editor (stage, gizmo, logic, tree, values) + static desk and textures | 133 files, ≈ 27k lines (engine 10.9k · shared 5.8k · editor 10.2k); copied by hand at OSCT 6.3.2, content schema 6.0 |
| **The stored document** | catalog kind `experience` (`catalog_experiences`; `shared/content/src/xr.ts`, `server/schema/content/catalog.schema.json`) | SCUTOONS' own fields: id, type, title, toons, assets, plugins. OSCT's: `configuration` = OSCT's `GameConfiguration` verbatim (experience, scenes, surfaces, targets, entries, the node tree, logic, variables, passes, appearance…) and `source.osct` |
| **Validation** | OSCT's guard inside `loadGameConfiguration`; the server checks only the outer shape (`CatalogValidator.php:139-185`) | – |
| **Wiring** | `shared/xr-engine/src/network.ts` projects OSCT's logic into the spore network and applies edits through OSCT's logic package (`apply`, `registry`, `spec-ports`…) | – |
| **Runtime (the reader)** | `viewer` `/xr/[experience]` → `reader.ts` → OSCT's `ArScene` (three.js), 8th Wall image tracking, OSCT's behaviour and plugin runtime, sound as HTML audio | all OSCT code; SCUTOONS' own part is the wrapper and the page |
| **The editor's stage** | `src/stage.ts` on OSCT's simulated desk, gizmo, pick | OSCT code |
| **Coming in** | MCP `import_xr_experience`: a published OSCT build → a SCUTOONS draft (`tools/mcp/src/xr*.ts`) | nothing goes back to OSCT |

Nobody outside `shared/xr-engine/src` imports the copy; the apps (creator, viewer) use only its wrapper entries. `server/` and `deck/` do not touch it. That makes the move small at the edges and large inside.

## What SCUTOONS already has in its own terms
- **The spore network** (`server/schema/api/spore-network.schema.json` → Rust and TS): scope `xr`, spores, threads with a `home`, the Interface, faces, groups, levels, stubs. XR is projected into it already.
- **Addresses** (`deck/space/src/rig/address.rs`): `network.ts` already names XR's levels in that grammar (`experience:<id>/scene:…/target:…/node:a.b`), apart from OSCT's own `scene:`/`target:` addresses.
- **Module, Interface, faces, groups** for rigs in `deck/space/src/rig/` (`spore_face.rs`, `spore_group.rs`, `AuthoredFaces`) – the model the owner decided for everything (SPORES-FACES.md point 10, the ladder value → group → module → core code).
- **The catalog document** with drafts and versions (EntityStore), the creator's `ContentDoc` with undo, the kit, the message catalogs.
- **Sound**: the deck's engine (modules, instruments, rigs, buses up to the room) – XR plays HTML audio today.

## The model in SCUTOONS' terms – proposed
1. **The copy becomes SCUTOONS' code.** `shared/xr-engine/osct/` moves into `shared/xr-engine/` as SCUTOONS' own source, edited like any other. "Never edit", "follow OSCT's newer commits" and the hand copy end. OSCT's words are renamed once to SCUTOONS' (`hears` → `listens`, …). What stays as it is because it works: three.js, the 8th Wall tracker, the AR scene, the stage and gizmo.
2. **The experience document is SCUTOONS' own**, with its own schema and version (experience 1.0): scenes, targets and the node tree in SCUTOONS' names; **rules stored as threads whose ends are addresses** – the same shape as the rest of the universe; faces and groups as everywhere else (per spore, on the group); variables as Interface items. No `configuration` blob, no `source.osct` needed.
3. **One guard, SCUTOONS'.** The document is checked by its schema on the server (like every catalog kind) and on load in the reader; OSCT's guard goes.
4. **Wiring is the spore network.** XR edits are ops on that document, the same ops shape as rig edits; OSCT's logic package goes. The rules' evaluation in the reader is SCUTOONS' runtime (Open 1: TypeScript as today, or the Rust core through WASM like the creator's rig edits).
5. **Sound is the deck's.** XR sound modules are the deck's modules (through WASM), not HTML audio – SPORES-FACES' lap 3 ("XR's engine copy at OSCT's sound") changes to this.
6. **OSCT is a source, one way.** The MCP import becomes a converter: a published OSCT build → a SCUTOONS experience document. Kept while it is useful (Open 3); nothing is written back.

## The refactor in laps – proposed
Each lap is proven on its own; tickets of about an hour, cut by Codex, reviewed by the lap loop.
- **R1 · Own the code.** The copy moves into SCUTOONS' source (one mechanical move, the history kept); the "unchanged copy" rule and README go; SCUTOONS' own guard for today's document replaces OSCT's in the load path. **Proof:** the reader and the stage open the test experience and one with a face; the MCP import still works; `npm run check` and deck:ci green.
- **R2 · Own the document.** Experience schema 1.0 in SCUTOONS' terms (scenes, targets, nodes, rules as threads with addresses, faces, groups, variables); one loader turns it into the runtime's model; a migration rewrites the stored experiences; the MCP import writes the new shape. **Proof:** every stored experience migrated and opening the same as before (a capture before and after); a schema vector; the server validates it.
- **R3 · Own the wiring.** XR rules edited by ops on the new document and evaluated by SCUTOONS' runtime; OSCT's logic package deleted; the Interface of an XR spore from SCUTOONS' module table. **Proof:** a rule made in the creator's Spores view fires in the reader; undo/redo; reload.
- **R4 · Own the sound.** XR sound through the deck's engine in the reader. Replaces SPORES-FACES' lap 3. **Proof:** a sound module in an experience plays in the reader with its Interface knobs.

**Order:** Spores lap 2 passes first (its findings 1–15). R1 can start right after; R2 needs R1; R3 needs R2; R4 needs R3 and the deck's engine in the reader.

## What it replaces, once agreed
decisions/xr.md 2026-11-11 (shape A: OSCT's configuration kept as it is) · 2026-11-20 (OSCT's surface model is the source) · 2026-11-21 (unchanged copy at OSCT 8525607b; follow OSCT's editor; logic package as the projector) · 2026-11-22 (the logic package keeps `hears`, translated at its edge) · 2026-11-23 (the copy moves to OSCT 6.x) · decisions/deck.md 2026-11-10 (take OSCT's data and table structure; a shared core later) · `research/XR.md` §4.1, §4.3, §5.1, §9.1, §10.5 · `research/XR-SHARED-CORE.md` §5 · `shared/xr-engine/README.md` · `CATALOG.md` (the kind `experience`) · SPORES-FACES.md point 8 and lap 3 · CODEX-HANDOFF.md's "never edit `osct/`" · the XR session's `redesign/xr/PLAN.md` steps A (catch up with OSCT 6.20.1) and E (replace from OSCT) – that plan belongs to the XR session (worktree `482-xr-experiences`), it is not edited from here.

## Open – the owner's
1. **Where XR's rules run:** TypeScript in `shared/xr-engine` (as today, rewritten in SCUTOONS' terms) or the Rust core through WASM (one evaluator for the deck and XR; the creator already runs rig edits that way). Recommended: rules **edited** through the same ops as rigs from R3; **evaluation** stays TypeScript until the deck's engine runs in the reader (R4), then decided again.
2. **Its own epic, or on #929?** Recommended: its own epic, on its own branch from main after #929 is merged – #929 is the Spores epic, and this touches the reader, the server and stored documents.
3. **The OSCT import:** kept as a one-way converter, or dropped once the test experiences are migrated. Recommended: kept as a converter until SCUTOONS' own XR editor makes a whole experience; then dropped.
4. **OSCT's newer editor ideas** (decisions/xr.md 2026-11-21 "follow OSCT's editor closely"): taken as ideas from now on, not as code – recommended.
