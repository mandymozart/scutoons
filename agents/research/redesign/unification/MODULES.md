Status: paper for #1141, refreshed against local main e96081ce9 including #1164. Owner's five answers and existing M1–M5 tickets retained; source comparison, not a new implementation or acceptance gate.

# Modules in the deck editor, as OSCT does it

## Scope and evidence

> "there shouldnt be any rig and module editing in creator. so of course it is only in the deck. the editor has to be able to handle modules as well. see osct how it is handled there. works perfectly by now. also with verisoning and how they are built in and factory presets work in bundles" (owner, 2026-12-03, #1141)

This refresh starts from **local** SCUTOONS `main` e96081ce9, not origin/main. The original paper (7444392e5), answered revision (d05e53b03), and ticket split already exist. Do not create a second M1–M5 backlog. Issue state is not proof of deployment: #1142, #1143, #1145 and #1146 are open; #1144 and its Core-report prerequisite #1164 are closed at inspection.

OSCT evidence is the released tree **c73ebacd1ad8da6b16569c1184ba9bb404b2ec03** (`origin/main`, 6.33.2). Paths below are relative to `C:/Development/osct/osct`. That checkout's HEAD is a0757815 and its working tree has unrelated changes, including sound docs; read the release objects, not those local edits. No OSCT files were changed.

Read #1141's complete body and all comments, `agents/AUDIT.md`, OSCT's `agents/research/2026-11-25-sound-design.md` §15 (lines 489–558), released `docs/sound.md`, and SCUTOONS `agents/research/redesign/lap3/SPORES-FACES.md`. The latter records an earlier lap: its old OSCT built-status table and creator rig-editing permission are not today's implementation or a reversal of the later #1141 decision.

**Reference correction:** `mandymozart/scutoons#481` is **Rejecting a flash on the deck**, not a factory-bundle ticket. Its body/comments concern flash permissions. This paper uses the actual OSCT manifest/installer and SCUTOONS M1 sources for bundle evidence; it does not guess a replacement issue number.

## How OSCT does it, as built

| Step | Released implementation and contract |
|---|---|
| Make code | Plugin API `registerSoundModule(type, spec, factory)` (`docs/plugins.md`); its Interface declares signal, direction, range, default and unit. Engine built-ins have one table in `engine/src/audio/modules.ts`; plugin providers extend it. Code implementation and an instrument document are different things. |
| Make a reusable instrument | `server/api/src/factory/osct/instruments/sama-instrument.json`: graph modules/links, compound root, public Interface aliases `{at,item}`, controls, output and triggerTargets. Logic can also create a face from a selection and enter the compound's Inside (`docs/sound.md:69`). A face selects from an Interface; it is not another implementation of the module. |
| Ship factory | `server/api/src/factory/osct/manifest.json`: bundle `osct`, semver **1.4.0**, author/provenance; plugins have source and compiled-code hashes/spec; instruments and presets have revision, sha256, document bytes, requires and preset target. `editor/tools/factory/README.md` and `validate.ts` describe/validate packaging. |
| Install/update | `FactoryInstaller.php:50–109`: source/digest checks, dependency preflight, transactional receipts; installation is per experience. An expected receipt detects package changes; same bundle version with different bytes refuses; an existing install requires explicit update to a newer version. Further checks protect originals/provider identities and providers still in use. `FactoryDocuments.php` verifies document updates; retained receipts/history resolve old references. This is not a blanket prohibition on all new factory revisions. |
| Version/use | Bundle semver, item revision/hash, project Library asset versions are separate identities. `shared/types/sound.ts` `SoundInstrumentBinding` pins ref/revision/sha256 plus control defaults and own values; placement materializes the instrument's modules into the graph. `shared/types/sound-presets.ts` pins a preset ref/version. Publishing freezes the reachable instrument/preset documents; missing dependencies refuse instead of silently resolving latest. |
| Pick/change/reset | `editor/src/lib/panels/InstrumentPresets.svelte`: Own values, presets for this instrument, Factory marking, retained pinned-version display, Save as preset. `shared/types/resolve-sound-preset.ts:16–64` resolves from pinned defaults on every selection, diagnoses obsolete controls and invalid values, then commits pin and materialized values together. Invalid values use the pinned default. Hand edits change the placement, not the factory original; picking again resets. |
| Save/derive | `editor/src/lib/logic/preset-edit.ts` `capturePreset` and `preset-library.svelte.ts` save a project Library preset from current public controls. Factory plugins/instruments are cloned to editable project items (`cloneFactoryPlugin`, factory document clone route), never overwritten. |
| Switch live | `presetChoices` gives stable `@preset` slots; slot 0 is own values. A wire or rule selects a slot. A saved Library preset and a runtime selection are not the same operation. |
| Place/wire | Module with model: component on that node; no model: scene; Master: experience (sound-design §15, lines 514–520). Library/Logic places it. Links use `{from:{at,item},to:{at,item},depth}`; entered compounds expose Interface borders. Assign routes retain their own identity. Node, Inspector and body faces show one network, not three networks. |

## The deck today: comparison at e96081ce9

| Concern | Current source evidence | Consequence |
|---|---|---|
| Module definition | `deck/space/src/modreg.rs` `ModuleDef`, `deck/module`, catalog module documents and descriptor hashes | Rust modules/wasm, not imported OSCT TypeScript. Registered ports, ranges and defaults are authoritative. A runtime built-in node kind is distinct from a read-only factory catalog original. |
| Composition/Interface | `rig/instrument.rs` nodes, links, expose; `rig/face.rs` RigFace; `rig/wiring.rs` projection; `rig/flatten.rs` | Module → group → instrument → rig presents the same Interface/Inside idea at different scales. Keep public identity separate from a chosen face and from flattened node prefixes. |
| Factory bundle | `server/factory/manifest.json:1–17` is already `scutoons` **1.0.0**, including module source/document sha256 and wasmSha256. `server/src/Domain/Modules/FactoryInstaller.php:28–83,91–119` plans, compiles changed modules outside the final transaction, rechecks under lock, records release/item receipts, validates and publishes | The old claim "only factory flags and SQL seeds; no bundle" is obsolete. Install code exists; this paper does not assert a staging install or close M1. Device presets (`deck/presets/device-presets.toml`) remain hardware configuration, not this content bundle. |
| Pins/freeze | `rig/mod.rs:186–194` track instrument/preset pins; `Library` exact maps and lookup at 240–256; `server/src/Domain/Library/PlacementVersions.php:326–373` scene freeze; `scene_resolve.rs:285–289` passes holder version to rig lookup | The old claim "a holder always follows newest; no pins" is obsolete. Preserve exact versions and bundle provenance; missing pins fail with their path. M2 owns remaining verification/update UX, not a second version system. |
| Module authoring | `deck/editor/src/show/mod.rs:66–85` has Stage/Show/Story/Media/Home, no Workspace::Module; modules are asset tabs in Rigging. `deck/editor/src/module/` retains working copy/build/audition/autosave services | A module tab or internal `Set::Module` does not mean a separate Module workspace. Keep services, external IDE/MCP source entry, no embedded code view. Some comments still say Module workspace; they are not the current workspace enum. |
| Preset UI | `deck/editor/src/rig_presets.rs:157–260` one Inspector PRESET route for rig/track/member, typeahead choices, repick, undo, load_report; scene member rows come from resolved Core reports | M3 machinery is already present. Do not rebuild it from the original sketch. Inspect actual selection context when displaying a report; two members of the same rig are not interchangeable. |
| Preset application | #1164: `rig/mod.rs:308–366,550–679`, `rig/flatten.rs:77–86`, `scene_resolve.rs:275–314,465+`, `deck.rs` retained MemberLayers; editor `scene.rs:45,97,146,163` keeps resolved reports | There is a Core application/report path for real scene members and replay, not only module ABI PresetReport. UI consumes it; no TS/egui validator or guessed fallback. Details below. |
| Publishing/removal | Existing M4 #1145 and M5 #1146 remain open | Deck publishing and creator editing removal still require their own evidence. Browser publishing stays by owner decision. A source comparison is not a native build, screenshot or production proof. |

### #1164 changes the preset proposal

A member's **rig-preset values, then holder numbers** are passed as `MemberLayers` into actual play/flatten, not written into a Bundle before it plays. Preset choice is chosen `@preset` > variant preset pick > track preset. Variant values overlay that selection; member rig-preset values overlay variants; holder numbers overlay member rig-preset values. Preloading `RigPreset::load_report` into the Bundle is not equivalent: a chosen preset could then override the member snapshot. Keep authoring load and runtime member application distinct.

`ApplyEntry` identifies track, control path, request, reason (`PolicyOwned`, `OutOfRange`, `Missing`), optional bounds and actual used scalar or policy-output source. Member reports add holder/filler/place identity. Policy-owned member values are dropped/reported; lost/linked/non-control member targets report Missing, whereas a holder number naming no node remains a refusal. Rig-preset lost controls report rather than inventing a zero.

**Important difference from OSCT:** OSCT's preset selector replaces an incompatible control value with its pinned default. The deck's report records what its existing Core actually does: built-in values remain raw at this boundary, module controls use canonical `deck_module::params::accept`; runtime safety still applies. OutOfRange must not be relabelled "default used" or clamped in UI. Variant values are inserted after the earlier preset-policy drop; do not claim this paper changes that policy stage. #1164 is a reporting/application foundation, not permission to silently change every preset's semantics.

## What is taken over 1:1, and what is deliberately different

**Take over the user contract:** read-only Factory originals; Edit a copy with origin; one preset line; own values; Factory/pinned identification; Save as preset; deliberate repick/reset; sparse values keyed by public control identity; explicit live preset slots; immutable version receipts; pinned placements; publish freezes reachable dependencies; explicit Update to newest. Most of the infrastructure now exists. Adoption means use it, not implement a twin.

**Keep these deck differences:**
- Rust universal Core owns resolution, validity, flattening, reports and playback, native and wasm alike (RULES A1–A7). OSCT's TS is evidence of behaviour, not code to transplant. Browser/egui controls only submit authoring edits and present Core results.
- One platform bundle, not installation per toon. Version records and content remain API/DB-owned; the checked-in factory package is a controlled install artifact, not a second runtime catalog or per-scene file seed.
- Resolve pinned instrument/rig documents and flatten once, rather than OSCT's editable materialized graph copy. Never substitute newest when an exact pin is absent.
- Instrument and rig presets remain distinct documents on the same PRESET line. Rig presets snapshot a whole rig; a track's instrument preset does not.
- Rigging handles modules of any subject, not just characters. Code enters through MCP/IDE. A module's Interface comes from its definition; the per-canvas face is presentation, not a fork of ports/defaults/ranges.
- Spores is the only wiring widget. Keep the address parser and Core ops; don't recreate OSCT Logic in egui or Svelte. Enter the Inside, show border Interface items, wire the same controls from spore/Inspector/body faces. Event/control far ends are addresses; audio stays in the local engine/bus hierarchy, never an arbitrary far relay cable (SPORES-FACES lines 39–80).
- Library drop uses the existing host's valid holder/camera/scene destinations. A drop that is not supported must refuse, not silently create a different kind. Body pore placement stays deck-only. #1141's later decision removes creator rig/module editing but not generic Spores or XR scope editing.
- Report actual Core acceptance/fallback, not OSCT's default fallback transplanted as a second rule. Both native and browser publishing stay; only creator editing goes.

## Screen contract (no new layout in this refresh)

Use the existing Story/deck host, Library, Rigging, Spores and Inspector; no new workspace or code pane. M3 is closed and its actual preset implementation is the reference. This paper changes no screen and makes no screenshot claim. Any remaining visible work belongs to its implementation ticket, using deck-kit, night/day evidence and the same transparent panels, pills and typeahead as the current editor.

The journey is **Library item → Rigging asset tab → placement/Inside in Spores → Inspector PRESET → Save as preset**. A factory item is identified as Factory and offers a derived copy. For a track the line lists that instrument's presets; for the rig/member it lists rig presets. The chosen label may say pinned; availability of a newer version offers Reload/Update to newest deliberately, never an automatic repick. Core diagnostics name the affected control and the actual result, not an explanatory hint block. Publish uses the shared bar/overlay publishing pattern (RULES H18), not an extra publish button on every panel.

## Build tickets: reuse the existing split under #1069

These are responsibilities and deciding checks, not a new dispatch order or claims that open work is absent. The live ticket/epic owns scheduling. Forecast and financial cap for this refresh are unknown; earlier dollar sketches were not evidenced caps.

| Ticket | Scope and dependencies | Deciding acceptance evidence |
|---|---|---|
| **M1 #1142: One factory bundle for the platform, with a version** | Reuse `server/factory` manifest and installer; source/wasm digests, semver/item receipts, protected originals, idempotent install and safe explicit update. No duplicate deck/factory package. | Fresh DB + staging dry-run/apply counts, second install no-op, same-version changed bytes refused, in-use changes refused, compile hash failure leaves catalog/receipts unchanged. Source exists; open ticket retains outstanding gates. |
| **M2 #1143: Placements pin their version, publish freezes, Update to newest** | After M1. Complete/verify existing Pin/exact maps and PlacementVersions across holder rigs, instruments, presets and module nodes; deliberate diff/update. | Publish scene on rig v3, publish v4, old scene still resolves v3 including transitive preset/module bytes. Missing dependency refuses with path. Updating creates a deliberate draft change, cancel leaves old pin; no scene silently follows latest. |
| **M3 #1144: Modules in Rigging, factory and own in Library, one preset line** | Existing closed ticket, not proposed anew. Uses K1 #1122 and M2 for pinned choices. #1164 is its completed Core report prerequisite. | Module opens/builds/auditions/autosaves in Rigging; factory derive; instrument/rig/member selection, repick, own-save and reload; Core report identity and actual used values visible, native night/day proof. Reopen only for a separately evidenced regression. |
| **M4 #1145: The deck editor publishes too** | Same API/review rules as browser; build service compiles member source. Independent of D7 wasm host #1100 and can proceed without waiting for M3. | Native rig/module publish on staging; browser still publishes same items; refusal leaves draft intact; shared publish dialog reports result. Avoid the old sketch's contradictory "after M3" heading. |
| **M5 #1146: Creator rig/module editing goes, publishing stays** | After M3 and M4. Remove sound-design/rig editing routes, stores and factory Compile entry. Preserve Library read-only records, character rig identity, Open in deck, browser Publish, and unrelated XR/story Spores scopes. | No creator entry can edit rig/module; Open in deck works; browser still publishes; creator checks/build pass; no replacement TS rule/validator and no duplicate editing store. |

Every code handoff carries AUDIT §3: no logic/scene/rule/default/range/status twin in TS/Svelte or a platform crate, no baseline growth, Core production-path tests and headless scenarios, core-only/deck-deps/diff checks; `deck:ci` before integration as required. This docs-only refresh runs no cargo and does not certify those gates.

## Owner answers already settled (#1141 comments, 2026-12-03)

1. **Pin or follow?** Pin, with Update to newest. "recommeded works"
2. **Per toon or platform?** One bundle per platform. "one per platform"
3. **Deck publishing?** Yes; browser publishing stays too. "yes, keep the browser for publishing"
4. **Module workspace?** No. Rigging is for modules, not exclusively characters; source via MCP/own IDE, no code view now.
5. **Rig and instrument presets?** Keep both on one preset line. "sounds good"

**Open questions for owner: none added.** No re-approval of those five answers is needed. The wrong #481 pointer is documented above; a corrected historical reference is welcome but not a design/build blocker. Owner reading of this refreshed paper and any independent workflow acceptance remain external gates; standing auto-accept authorizes proceeding, not fabricating their evidence.
