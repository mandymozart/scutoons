Status 2026-12-03: answered 2026-12-03, tickets cut (#1142 M1 to #1146 M5, epic #1069). Paper for #1141, lane 3, read only in code. Not built.

# Modules in the deck editor, as OSCT does it

## The owner's words
> "there shouldnt be any rig and module editing in creator. so of course it is only in the deck. the editor has to be able to handle modules as well. see osct how it is handled there. works perfectly by now. also with verisoning and how they are built in and factory presets work in bundles" (2026-12-03, on #1141, answering #1116's question on #667)

Read in OSCT at `origin/main` **c73ebacd** (Dec 1 2026, "release 6.33.2 to production"), the newest released commit. develop is one release ahead (0b90778a, 6.34.0, the default experience) with nothing new on modules. Paths below are in `C:\Development\osct\osct` at that commit.

## How OSCT does it
**Made.** A module is a plugin's `api.registerSoundModule(type, spec, factory)` (plugin API 4.5, `docs/plugins.md` line 16). The spec carries the **Interface**: items with signal (control, audio, event), range, default, unit. Built-in types sit in one table, `engine/src/audio/modules.ts` `builtins` (macro, stick, lfo, sampler, osc, env, video, follower, vca, bus, master, haptic). An **instrument** is a document, not code: a graph of modules, one compound with its Interface (`{ at, item }` per public item), its `controls` (label, spec), `output`, `triggerTargets` (`server/api/src/factory/osct/instruments/sama-instrument.json`). The model and its words: `agents/research/2026-11-25-sound-design.md` §15.

**Built in, as one bundle.** The factory is one package, `server/api/src/factory/osct/manifest.json`: id `osct`, **semver `1.4.0`**, author, provenance (the samarecordings donor commit). It lists plugins (each with `sourceSha256`, `codeSha256` and its spec), instruments and presets (each with `revision`, `sha256`, the document's bytes, `requires`, a preset's `target`). The bundle is **installed per experience**: `FactoryInstaller.php` writes `factory_installs` (experience, bundle, version); an update is an explicit `{ "update": true }` to a newer version; the transaction refuses a package that changed under the same version (409 `factory-version-conflict`), an update that changes an item's identity or a provider still in use (409 `factory-plugin-in-use`), and originals that differ from their receipt. `factory-history/` keeps old receipts so a pinned item still resolves. Validation: `editor/tools/factory/README.md`, `validate.ts`.

**Versioned in three layers.** The bundle's semver; each item's `revision` + `sha256`; a project instrument or preset is a Library asset whose saves are versions (`replaceInstrument(…, version, file)`, `editor/src/lib/library.svelte.ts:118`). A **placement pins**: `SoundInstrumentBinding` (`shared/types/sound.ts:167`) holds `ref`, `revision`, `sha256`, the controls and the placement's own `values`, and the instrument's modules are materialized into the graph. A preset is pinned as `{ ref, version }` (`shared/types/sound-presets.ts`). **Publish freezes** exactly the instruments and presets the placements, slots and rules reach; a missing one refuses the publish with its path; earlier editions keep theirs (CHANGELOG #432, #459). I found no path that moves a placement to a newer revision by itself.

**Factory presets.** A preset is `{ name, instrument, values }`, sparse values by public control id (`presets/sama-*.json`, eight of them). Picked per placement in the Inspector (`editor/src/lib/panels/InstrumentPresets.svelte`): "Own values", then the presets of that instrument, a factory one marked "Factory", a no longer listed one "pinned version". Picking writes the pin and materializes the values (`shared/types/resolve-sound-preset.ts` `selectSoundPreset`); an obsolete or out-of-range value falls back to the default with a diagnostic. **Changed**: the hand edits the placement's own values. **Saved**: "Save as preset" makes a new project preset from the current values (`preset-edit.ts` `capturePreset`, `preset-library.svelte.ts` `save`); a factory one is never written. **Reset**: pick the preset again. **Switched live**: `presetChoices` (slot 0 is own values) behind the `@preset` inlet, from a control wire or a rule `{ "@preset": { at, preset } }` (content schema 6.13 to 6.14).

**Changed beyond presets.** A factory original is read-only; the Library offers **clone**: a factory plugin into editable project code (`cloneFactoryPlugin`), a factory instrument into a project instrument that keeps the factory providers it uses (`POST …/factory/osct/documents/{instrument}/clone`, `LibraryPanel.svelte:167`).

**Placed and wired.** Placed from the Library (Library > Nodes) or the Logic menu onto a node or a scene; a module with a model is a component on that node, one without lives on the scene, the Master on the experience (§15 "Where a module lives"). Wired in Logic: links `{ from: { at, item }, to: { at, item }, depth }`, Assign routes, entered compounds (`docs/sound.md` "Assign routes", `docs/editor.md` "The deck's canvas").

## What the deck has
- **Made.** A module is Rust compiled to wasm, `module:<id>` in the catalog (`agents/CATALOG.md` "Modules"); `modreg.rs` `ModuleDef` registers its ports, defaults, ranges, domain, targets, moods, groups, pages, asset slots; a rebuilt module is a new kind, `lookup` finds the newest. An instrument (`rig/instrument.rs`) is a patch of nodes and links with one audio out and `expose`; a rig (`rig/face.rs` `RigFace`) lists tracks, inputs, policy, personas, moods. Three partial Interfaces, as SPORES-FACES.md says.
- **The deck editor makes modules** in its Module workspace (`deck/editor/src/module/mod.rs`): a local working copy, code in the external editor, built by deck/build, heard alone, autosaved as a draft. A factory module saves as a derived one (`origin`).
- **Rigs** open in Build from the catalog with the instruments, presets and modules they name (`deck/editor/src/rigs.rs`), are wired in Spores (`rig_spores.rs`, #929 lap 2) and on the being, and autosave as a draft version. **Rig presets** (`rig/rig_preset.rs`, `deck/editor/src/rig_presets.rs`): the PRESET line loads, shows dirty, "Save", and "Save (derives)" for a factory one.
- **Built in.** Factory = a `factory: true` flag per catalog row, seeded by migrations (`server/migrations/mysql/2026-11-05-factory-modules.mysql.sql`: walk, analog, fixture; `2026-11-01-rigs_core`), read-only on the API (403 `factory_module`), derived with `origin`. The wasm comes from one Compile in the creator's Sound workspace. Device presets ship compiled into every deck (`device_preset.rs`, `presets/device-presets.toml`); deck.toml pins one by `audio_preset_version`.
- **Versions.** Every catalog document has drafts, a published version and history (entity_versions); decks fetch published `{ id, version }` (scene-content). A holder names a rig id (`scene_document.rs`), not a version: a placement follows the newest published.
- **Publishing** rigs, modules and presets is the browser's (`rigs.rs` and `module/mod.rs` headers: "publishing is the browser's").

## What the deck editor takes over 1:1
1. **Read-only factory, change by a copy of your own.** Already the deck's rule (`origin`); OSCT's clone is the same. Keep the words "Factory" on the item and "Edit a copy" on the action.
2. **The preset picker**: "Own values", the item's presets, factory ones marked, a pinned one no longer listed shown as such; "Save as preset" makes a new one; picking again resets. The deck's PRESET line has most of it.
3. **Sparse presets by public control id, with defaults for what is missing or out of range and a diagnostic.** The deck's presets hold only what they change (`preset.rs`); add the diagnostic line.
4. **Preset slots behind `@preset`**, slot 0 own values. The deck has `@preset` by index into `choices` (`rig/template.rs`); same thing.
5. **One bundle with a version and a receipt**, each item with revision and hash, an update that refuses to change what is in use. This is what "how they are built in" and "factory presets work in bundles" point at.
6. **A placement pins the version it was made with; publish freezes what it reaches; an update is a deliberate step.** This is "with versioning".

## What differs, and why
- **No materialized copy.** OSCT copies an instrument's modules into the graph; the deck flattens a rig at resolve (`rig/flatten.rs`) from documents. With a pin (1:1 point 6) the reference gives the same safety without a second copy to keep in step.
- **Code modules are Rust, not plugin TypeScript**: the bundle carries the source and the wasm hash the build service wrote, not a `codeSha256` of transpiled code. The catalog already loads modules by hash (decisions/deck.md 2026-11-22, single source of truth).
- **No install per toon.** OSCT installs per experience because experiences live on separate instances and databases. SCUTOONS has one factory bundle for the whole platform, seen by every toon; the bundle version is recorded on each pin instead (answer 2).
- **Two preset kinds stay, on one preset line** (answer 5): instrument presets (`preset:<id>`, lineage) and rig presets (every knob of one rig). OSCT has only the first; the rig preset is the deck's mood-like snapshot of a whole rig.
- **Placing and wiring stay the Spores canvas and the being** (SPORES-FACES.md), with addresses as link ends where OSCT has `{ at, item }`. Nothing to take over there.
- **No Module workspace; modules open in Rigging** (answer 4). The Rigging view is the place for modules, not only for characters. What today's Module workspace does (working copy, build, problems, heard alone, autosave) moves there, and `Workspace::Module` goes. No code view for now, unlike OSCT's Code tab: code comes in through the MCP, and people open it in their own IDE.
- **Two places publish** (answer 3). The deck editor publishes too, and the browser keeps publishing.

## What goes from the creator (#667 is closed)
Only the editing goes; the creator's publishing stays (answer 3). The Sound design workspace and its views (`creator/src/lib/components/sound/`: sound-workspace, module-view, knobs-strip, signal-strip, sound-monitor, sound-views, rig-gate, rig-empty-state, rig-spores-offer, mood-chip), the rig panes (`components/rigs/`: assignment-pane, policy-bar, rig-body-slot), their stores (`lib/editor/rig-session.svelte.ts`, `module-store.ts`, `module-catalog.ts`, `rig-assign.ts`, `sound-readout.svelte.ts`), the character's Rig tab and the factory Compile button. What stays: publishing in the browser, and the Library lists rigs, modules and presets read-only with Publish and "Open in deck" (`components/shell/open-in-deck.svelte`), and the rig as a name on a character.

## Build tickets (cut 2026-12-03 under #1069; the tickets are the source, these are the sketches they came from)
**M1 #1142 One factory bundle for the platform, with a version (line 1, after XR step 5 #1139).**
> "also with verisoning and how they are built in and factory presets work in bundles" (owner, 2026-12-03)

**What:** One factory bundle for the whole platform, in the repository (`deck/factory/manifest.toml` or similar): id, semver, author, the items (modules with source and wasm hash, instruments, instrument presets, rigs, rig presets), each with revision and sha256. A migration replaces the per-row seeding; the API refuses a bundle changed under the same version and an update that retires or changes an item a published document pins. The build service compiles its modules on install, not by a button in the creator.

**Done when:** the bundle installs on a fresh local database and on staging with row counts in the dry run; a second install changes nothing; a changed item under the same version is refused; core and server tests green.

**Needs first:** nothing (answered).

**Estimate:** L, about $14 to 20 list.

**Docs:** this paper; agents/CATALOG.md "Instruments, presets, rigs"; OSCT `FactoryInstaller.php`, `editor/tools/factory/README.md`.

**M2 #1143 Placements pin, publish freezes, Update to newest (line 1, after M1).**
> "also with verisoning" (owner, 2026-12-03)

**What:** A holder's rig, a track's instrument and preset, a module node pin `{ id, version }` (and the bundle version for a factory item); scene-content serves the pinned versions; publishing a scene or show refuses a missing pin with its path; "Update to newest" in the deck editor is a deliberate edit with the differences listed (answer 1); nothing moves a pin by itself.

**Done when:** a scene published on rig version 3 still plays version 3 after the rig is published as 4; the editor offers the update; core tests with vectors.

**Needs first:** M1.

**Estimate:** M, about $8 to 16 list.

**Docs:** this paper; deck/space/src/scene_document.rs; device_preset.rs (`audio_preset_version` as the precedent).

**M3 #1144 Modules in Rigging, factory and own in the Library, one preset line (line 2, after K1 #1122).**
> "the editor has to be able to handle modules as well" (owner, 2026-12-03)

**What:** Modules open in the Rigging view (answer 4): the Module workspace's working copy, build, problems, solo listening and autosave move there, `Workspace::Module` goes, code opens in the person's own IDE or comes in through the MCP, no code view. The Library shows factory and own modules, instruments, presets and rigs together, a factory one marked "Factory" with its bundle version; "Edit a copy" derives (`origin`). One PRESET line in the Inspector for instrument presets and rig presets alike (answer 5): "Own values", the presets, factory marked, a pinned old one shown as pinned; "Save as preset"; picking again resets; a diagnostic line for dropped values. Screen: the Inspector's PRESET line gains a dropdown in the kit's reduced style and one "Save as preset" pill; the Library card gains a small "Factory" badge.

**Done when:** a module opened from the Library in Rigging, built and heard alone; a factory preset picked, changed, saved as one's own and reset in the native editor, reloaded; no Module workspace tab left; night and day shots.

**Needs first:** K1 #1122; M2 for the pinned line, the rest can start before.

**Estimate:** M to L, about $10 to 20 list.

**Docs:** this paper; deck/editor/src/module/mod.rs, rig_presets.rs, inspector.rs, library.rs; OSCT `InstrumentPresets.svelte`.

**M4 #1145 The deck editor publishes too (line 2, after M3).**
> "there shouldnt be any rig and module editing in creator. so of course it is only in the deck." (owner, 2026-12-03)

**What:** Publish rigs, modules, instruments and presets from the deck editor too (the same API the browser calls, review rules included); a module of one's own is compiled by the build service on publish. The browser's publishing stays (answer 3). It does not wait for the wasm host (D7 #1100).

**Done when:** a rig and a module published from the native editor on staging, the creator not used; the same items still publish from the browser.

**Needs first:** nothing; before M5. Publish sits on the open item's header, in the Module workspace until M3 lands, in Rigging after.

**Estimate:** M, about $8 to 16 list.

**Docs:** this paper; deck/editor/src/rigs.rs, module/mod.rs.

**M5 #1146 The creator's rig and module editing goes, its publishing stays (line 2, after M4).**
> "there shouldnt be any rig and module editing in creator" (owner, 2026-12-03)

**What:** Remove the editing listed in "What goes from the creator"; publishing in the browser stays; the Library and the character keep "Open in deck".

**Done when:** creator build and check green; no route opens a rig or a module for editing; a rig still publishes from the browser; "twins introduced: none".

**Needs first:** M3 and M4.

**Estimate:** M, about $8 to 16 list.

**Docs:** this paper; PLAN.md "Stages" F (the same kind of removal).

## The owner's answers (2026-12-03, on #1141; decisions/creator.md [modules])
1. **Pin or follow?** Pin, with "Update to newest" in the deck editor (M2). *"recommeded works"*
2. **Install per toon, or one platform bundle?** One factory bundle for the whole platform, its version recorded on each pin; no install per toon (M1). *"one per platform"*
3. **Publish from the deck editor?** Yes, the deck editor publishes (M4), and the browser keeps publishing too; M5 removes only the creator's editing. *"yes, keep the browser for publishing"*
4. **Keep the Module workspace for making code modules?** No. The Rigging view is the place for modules, not only for characters (M3). A code view stays out for now: code comes in through the MCP, and people open it in their own IDE. *"we got the rigging view which is supposed to be for this exact purpose. it it not exclusively for characters."*
5. **Rig presets beside instrument presets?** Yes, both on one preset line (M3). *"sounds good"*
