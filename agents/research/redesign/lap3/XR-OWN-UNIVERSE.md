<!-- status: decided 2026-11-26 (the own format, the four recommendations in "Open") – nothing built; laps R1–R4 on their own epic #976 after #929. Lap 3 notes 57–61. -->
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
6. **Decoupled from OSCT.** No shared code, format or sync; a concept proven in OSCT may be copied, rebuilt in SCUTOONS' terms. The MCP import goes once the stored experiences are migrated (owner: "Drop it then"); experiences are made in SCUTOONS only.

## The refactor in laps – proposed
Each lap is proven on its own; tickets of about an hour, cut by Codex, reviewed by the lap loop.
- **R1 · Own the code.** The copy moves into SCUTOONS' source (one mechanical move, the history kept); the "unchanged copy" rule and README go; SCUTOONS' own guard for today's document replaces OSCT's in the load path. **Proof:** the reader and the stage open the test experience and one with a face; the MCP import still works; `npm run check` and deck:ci green.
- **R2 · Own the document.** Experience schema 1.0 in SCUTOONS' terms (scenes, targets, nodes, rules as threads with addresses, faces, groups, variables); one loader turns it into the runtime's model; a migration rewrites the stored experiences; then the OSCT import goes – the MCP tool `import_xr_experience`, its tests, the creator's texts that point at it (`experiences_empty`) and the "OSCT source" row (`experiences_source*`). **Proof:** every stored experience migrated and opening the same as before (a capture before and after); a schema vector; the server validates it.
- **R3 · Own the wiring.** XR rules edited by ops on the new document and evaluated by SCUTOONS' runtime; OSCT's logic package deleted; the Interface of an XR spore from SCUTOONS' module table. **Proof:** a rule made in the creator's Spores view fires in the reader; undo/redo; reload.
- **R4 · Own the sound.** XR sound through the deck's engine in the reader. Replaces SPORES-FACES' lap 3. **Proof:** a sound module in an experience plays in the reader with its Interface knobs.

**Order:** Spores lap 2 passes first (its findings 1–15). R1 can start right after; R2 needs R1; R3 needs R2; R4 needs R3 and the deck's engine in the reader.

## What it replaces, once agreed
decisions/xr.md 2026-11-11 (shape A: OSCT's configuration kept as it is) · 2026-11-20 (OSCT's surface model is the source) · 2026-11-21 (unchanged copy at OSCT 8525607b; follow OSCT's editor; logic package as the projector) · 2026-11-22 (the logic package keeps `hears`, translated at its edge) · 2026-11-23 (the copy moves to OSCT 6.x) · decisions/deck.md 2026-11-10 (take OSCT's data and table structure; a shared core later) · `research/XR.md` §4.1, §4.3, §5.1, §9.1, §10.5 · `research/XR-SHARED-CORE.md` §5 · `shared/xr-engine/README.md` · `CATALOG.md` (the kind `experience`) · SPORES-FACES.md point 8 and lap 3 · CODEX-HANDOFF.md's "never edit `osct/`" · the XR session's `redesign/xr/PLAN.md` steps A (catch up with OSCT 6.20.1) and E (replace from OSCT) – that plan belongs to the XR session (worktree `482-xr-experiences`), it is not edited from here.

## The other way – keep OSCT's format, let the editors part (asked 2026-11-26, note 59)
The owner: *"Since I also introduced faces in OSCT – can we go the other way and try to keep OSCT format? But the editor would really start to divert."* Read in `C:\Development\osct\osct` (branch `feature/373-sound-lap2`, app 6.28.0, content schema **6.10**; OSCT's `develop` is at 6.4; SCUTOONS' copy is 6.0 at 6.3.2 – 202 commits behind, 49 of them about sound, faces, interfaces):

**OSCT already stores what lap 2 built – in its own shape:**
| | OSCT 6.10 (`shared/types/logic.ts`, `sound.ts`) | SCUTOONS lap 2 |
|---|---|---|
| Interface | `InterfaceItem { signal, direction, min, max, default, unit, integer, defaultFrom, accepts }` per module spec | `InterfaceItem` in the spore network – the same words (lap 3 took them from OSCT) |
| Faces | `logic.canvas.faces[box] = { node?: FacePatch, inspector?: FacePatch }` – a **patch over the default face** (`defaultFace(item)`), per box | `AuthoredFaces { spore, inspector, body }` – full lists, per spore; in XR written as `sporeFaces` into OSCT's canvas, which 6.0's guard rejects (finding 15) |
| Group with a face | `SoundCompound { members, interface: name → { at, item } }` in `logic.sound.compounds` | `spore_group`: members, Interface entries `{ id, member, item }`, a face – the same idea |
| Body | `SoundPore { item, meshes, point, normal, radius, gesture, … }` on a node's sound component | `Body.pores` on the rig |
| Controls | `FACE_CONTROLS` none · knob · scrub · button · pills · toggle · wave · scope · level · steps | the same set |
| Cables | `SoundLink { from, to, depth, range, curve }` | threads; no range or curve yet |

So "a face per spore, the default is the Interface" is what OSCT stores (a patch over the default), and "a group with a face" is OSCT's compound. **Keeping OSCT's format is possible for XR** – it means: share the format, not the editor.

**What it takes:** the copy catches up to OSCT 6.10 (the XR session's step A, now further: 6.0 → 6.10, and 6.10 is still on an OSCT feature branch, not on `develop`); lap 2's XR faces are written as OSCT's `canvas.faces` (spore face = OSCT's `node`), groups as OSCT's compounds; everything SCUTOONS-only lives beside `configuration` (shape A, as decided 2026-11-11); SCUTOONS' editor is its own (the Spores widget, the kit) and reads and writes OSCT's format at its edge.

**Where it hurts – the editors parting is not the problem, the format is:**
- OSCT's guard refuses every field it does not know (`canvasProblems`: "unknown field of a canvas"). Anything SCUTOONS needs *inside* the XR content – a rule whose end is an address in another scene, deck or toon; a module of the deck's engine; a rig – has to be in OSCT's schema first, or it lives beside it and the reader joins the two.
- OSCT moves fast (6.0 → 6.10 in three days, 202 commits); each catch-up is a copy and a check; between them SCUTOONS reads only the older version.
- Two names for one thing at the edge: OSCT's `node` face = SCUTOONS' spore face; OSCT's patches vs lap 2's full lists – one of the two is converted on every read and write.
- Rig faces in the deck stay SCUTOONS' own either way – OSCT's format is only XR's.

~~Recommended: keep OSCT's format for XR's content for now, own the editor.~~ **Withdrawn the same hour (note 60).** The owner: *"Because our SCUTOONS Inspector faces are something else. And then we would already have two types just in SCUTOONS."* It holds in the code: OSCT's face is a patch over a **sound module's** Interface (`canvas.faces[box].node/inspector`); SCUTOONS' Inspector face is a choice of **any node's** parameters – lap 2's XR Inspector face lists a light's kind, intensity and colour (`network.ts:280-345`), and the deck's rig faces are full lists per spore (`AuthoredFaces`). Kept in OSCT's format, XR's faces would be a second kind beside the rigs' – two face models in one universe, converted at every edge. **Recommended now: the own format (R1–R4) – one face model for rigs, XR nodes and story spores.** OSCT stays a source of ideas (its compounds, pores, mappings are worth reading when R2 designs the document).

## Open – the owner's · answered 2026-11-26: "Yes, own format" – all four as recommended; then "Decouple it. Just copying proven concepts from here on."
1. **Where XR's rules run:** TypeScript in `shared/xr-engine` (as today, rewritten in SCUTOONS' terms) or the Rust core through WASM (one evaluator for the deck and XR; the creator already runs rig edits that way). Recommended: rules **edited** through the same ops as rigs from R3; **evaluation** stays TypeScript until the deck's engine runs in the reader (R4), then decided again.
2. **Its own epic, or on #929?** Recommended: its own epic, on its own branch from main after #929 is merged – #929 is the Spores epic, and this touches the reader, the server and stored documents.
3. **The OSCT import:** ~~kept as a one-way converter until SCUTOONS' own XR editor makes a whole experience~~ – **answered: "Drop it then."** It goes in R2, right after the stored experiences are migrated.
4. **OSCT's newer editor ideas** (decisions/xr.md 2026-11-21 "follow OSCT's editor closely"): taken as ideas from now on, not as code – recommended.

## R1 plan

**Review draft for #976.** Build on one new #976 epic branch cut from `main` after #929 is merged. This section is the plan review input. The ticket labels below are local to the plan. File the tickets after the plan passes review.

### Model and scope

The **experience document** remains the versioned SCUTOONS catalog entity with `id`, `type`, `title`, `toons`, `assets`, optional `source`, `configuration`, `plugins` and optional `sporeFaces`. The **configuration** is the current scene, surface, target, entity-tree and rule data consumed by the runtime. Authored faces remain beside `configuration`, keyed by XR node address. The **guard** is SCUTOONS' validation of the configuration after the existing compatibility preparation, before it becomes runtime state. The Creator stage and the reader use this same load path. Preserve their public package entry points.

R1 establishes source ownership and validation for existing documents. R2 owns and migrates the document format and then removes the MCP import. R3 replaces XR rule authoring and its logic package. R4 moves sound to Deck. R1 leaves catalog storage, published content, the import, rule semantics, and existing sound playback in service. Work and verification are local, with no deployment or shared-data writes.

### Current paths and behavior to preserve

- `shared/xr-engine/osct/` contains 133 tracked files in the reviewed baseline. Move the 58 `engine/` files, 29 `shared/` files and 46 `editor/` files as complete subtrees to `shared/xr-engine/engine/`, `shared/xr-engine/shared/` and `shared/xr-engine/editor/`. Keep relative structure, assets, licenses and provenance. Verify the inventory again at the actual starting commit.
- Viewer `viewer/src/lib/xr/xr-engine.ts` calls `openXr` in `shared/xr-engine/src/reader.ts`. Preserve Three.js rendering, 8th Wall tracking, scene and target selection, reveal and page progress, event and rule execution, text and assets, plugin loading and the current audio path. No fresh physical tracking validation is implied by a desktop fixture.
- Creator `creator/src/lib/components/experiences/experience-stage.svelte` calls `openStage` in `shared/xr-engine/src/stage.ts`. Preserve the simulated desk and textures, picking, gizmo and placement, scene changes, tree operations, ordinary Inspector controls and authored faces, Spores projection and wire edits, undo/redo and draft reload. `creator/vite/xr-stage-files.ts` publishes the existing stage asset URLs.
- Both hosts call `shared/xr-engine/src/load.ts`. Current `osct/engine/src/content/game-config.ts` reads the JSON, checks schema compatibility, prepares readable content with `skipUnknownFeatures`, calls `assertGameConfiguration` from `osct/shared/guards/game-config.ts`, and applies the checked value. Refused inputs clear the previous configuration and return structured errors. Preserve schema-major refusal, unknown-feature handling, asset URL resolution, switches for target and component handling, and the order of validation relative to state and plugin loading. Check the actual diagnostics from fixtures before changing ownership.
- `shared/xr-engine/src/network.ts` and `tree.ts` depend on the moved implementation. `shared/content/src/xr.ts`, `server/schema/content/catalog.schema.json` and `server/src/Domain/Catalog/CatalogValidator.php` describe or validate catalog storage. `tools/mcp/src/xr.ts` and `xr-import.ts` handle the current incoming format. Their contracts stay in use through R1.

### Ticket drafts in build order

Each ticket is about an hour. If its stop condition holds, record the failing path and fixture on #976 and leave dependent work pending.

1. **R1-A · Capture the contract and baseline** · GPT-6.2 Astra, high. Use `shared/xr-engine/test/network.test.ts`, `tree.test.ts`, `xr-face-document.vector.json` and `tools/mcp/test/xr-import.test.ts`. Add only the fixtures needed to cover the real shared loader and record a local Creator stage and reader baseline for the same experience. Include an authored-face document, malformed nested input, and supported and unsupported schema cases. **Done when** `npm run test -w shared/xr-engine` and `npm run test -w tools/mcp` pass against the existing implementation and the host baseline records title, scene, target and visible result. **Stop** if a representative stored-shape fixture cannot open on the existing path. Cut extra visual variants first.
2. **R1-B · Move the source and retarget its consumers** · GPT-6.2 Sol, high. After R1-A, move the three subtrees in one mechanical commit, then adjust `shared/xr-engine/package.json`, `tsconfig.json`, wrapper imports and declarations in `src/`, resolver hooks and imports in `test/`, `creator/svelte.config.js`, `viewer/svelte.config.js` and `creator/vite/xr-stage-files.ts`. Keep the package export names and public stage asset URLs. Update `shared/xr-engine/README.md` to document ownership and retired copy instructions. **Done when** the move inventory accounts for all files, a search finds no live imports or asset routes into `shared/xr-engine/osct/`, package checks and tests pass, and `npm run build -w creator` and `npm run build -w viewer` resolve the real entry points and assets. **Stop** on unmatched inventory, missing provenance, or a required change to a public export. Cut cosmetic terminology cleanup first.
3. **R1-C · Put the SCUTOONS guard on the shared load path** · GPT-6.2 Astra, high. After R1-B, own the guard under `shared/xr-engine/shared/guards/` and call it from `shared/xr-engine/engine/src/content/game-config.ts`. Use the now-owned validation logic and primitives to keep today's acceptance policy. Route the existing SCUTOONS `loadExperience` path through that single gate. Preserve the ordering of version check, normalization, validation, state apply and plugin load. Include real-path regressions in `shared/xr-engine/test/`. **Done when** `npm run test -w shared/xr-engine` proves that a normal and a face-bearing document open through the loader, an invalid nested value and unsupported major are refused with diagnostics, and a refusal after success cannot leave the previous scene loaded. **Stop** if a current valid experience would need migration, the runtime would require relaxed validation, or a second live guard would be necessary. Cut validator refactoring unrelated to ownership first.
4. **R1-D · Verify the actual hosts and import** · GPT-6.2 Sol, high. After R1-C, use the R1-A fixture via Creator's stage and Viewer's reader on the local stack. Compare the before and after host result. Check at least one scene change and one authored face reopen in Creator, reader scene and target behavior and diagnostics, and current rule and audio playback on the fixture. Record the commands, observable results and any unavailable device coverage on #976. **Done when** both hosts open the normal and face-bearing cases, the malformed case reports its error, an MCP integration test invokes the registered import tool in `tools/mcp/src/xr.ts` with fixture fetch responses and observes the validated draft write at the API boundary, alongside the existing conversion tests, and `npm run check` and `npm run deck:ci -- --all --fresh` pass on the source tip. **Stop** if a required host action cannot be observed or a fixture requires staging or production access. Cut additional device or image variants first.

### Proof and pass criteria

1. **R1-A and R1-B:** the actual host baseline and moved source inventory match. Both app builds and the package tests pass after the move.
2. **R1-C:** valid legacy and face-bearing documents open through the shared loader. Invalid data is refused with a useful error. The guard prevents rejected data and stale scene state from reaching either host.
3. **R1-D:** Creator and reader preserve the baseline behavior, the MCP import suite stays green, and the reviewer runs both full repository checks fresh on the reviewed tip.

Pass requires all three proofs and review of the source move, ownership and validation before R2. The reviewer checks for changes to catalog schema and saves, public entry points, import behavior, asset URLs and runtime behavior. Any required change to the stored shape, rule model, sound path or hardware behavior goes back to the relevant later lap or to the owner.
