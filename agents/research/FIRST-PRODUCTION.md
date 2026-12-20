Status: research and planning brief for #1266, 2026-12-19, baseline `3918dd7aa`. Owner chose the comic first and a cross-media proof before MVP completion. No dispatch.

# First Production

What is the shortest path to the owner independently making a small, real, interactive SCUTOONS work, revising it and experiencing the result outside the editor? What should still work unchanged when a second output is added?

**After independent review:** [Compare the two proposals and review the order cut](FIRST-PRODUCTION-REVIEW.md). The [cross-media acceptance test](FIRST-PRODUCTION-REVIEW.md#cross-media-acceptance-test) is a requirement added after the independent proposals, not part of the original prompt below.

## What the owner settled

- One editor, one Rust core. Different creative and performance interfaces, not separate implementations of the same behaviour. An artist can work without opening a graph. A weaver can expose, connect and reuse the same elements. Not every property needs a running node.
- Production drives development. Add spores modularly when content needs them. Preserve flexibility for years; do not build speculative targets. The February performances use whatever works, not the other way round. The seven figures, room-only participation and a simple fade are possible content, not release gates.
- A slice is interactive: lettering, placed items, events and visual-novel (VN) features matter. The old editor is evidence of workflows, not a second editor to resurrect or a mandate for blanket parity. Bulk imports use scripts/MCP, not a new GUI. WEBTOON export is separate, scheduled back from publication, outside this MVP.
- The Mac already built locally. Getting that package onto a tester's machine is valuable independently. #1230 still records Dec 25 and VideoToolbox; no cancellation or change of that commitment was given. Treat tester delivery separately from authoring dependencies.
- Research three ambitions independently: 10× less code, 10× faster runtime and 10× faster editing. Use comparable workloads and preserved behaviour. Do not equate moving code with deleting it, fewer operations with wall-clock gains, or a smaller binary with fewer maintained lines.

The [previous draft](NEXT-ORDER-DRAFT.md) and the [February proposal](https://github.com/mandymozart/scutoons/issues/1266#issuecomment-7870386978) are inventory, not the current priorities. Owner decisions here supersede their scheduling assumptions.

## Evidence to test, not a prescribed architecture

| Question | Starting evidence and risk |
|---|---|
| What does an edit actually change? | [Network §0](redesign/NETWORK.md#0--in-short), `deck/protocol/src/spore_network.rs` (`Home`, `Thread`, `Weave`), `deck/spores/src/authoring.rs` (`CanvasDoc`) and `results/rig.rs` distinguish stored authoring from a projected weave. A projected edit must have one home. Do not accidentally create two editable copies. |
| Will a reference still point to the same thing? | `deck/ui/src/story_editor/canvas.rs` uses `slices/{index}/image`; `deck/story/src/story.rs` keys `spore_results` and `own_values` by path. `deck/ui/src/story_editor/page.rs` inserts, removes and swaps slices. Verify a populated slot, references and untouched data after reorder, save, reopen and undo on a disposable copy. Risk, not a confirmed loss or a decision to migrate. |
| Can Story author what the reader plays? | Compare `git show de05c3ee5^:creator/src/lib/components/slice/slice-inspector.svelte` and the old chapter editor with current `creator/src/lib/components/chapter/chapter-editor.svelte` and `deck/ui/src/story_editor/{page,inspector,edits}.rs`. Static review found slice structure editing and lettering rendering, not reachable lettering, item, layer, per-slice audio or VN authoring. Chapter audio remains. Check a real workflow before rebuilding. See [text-engine decision](../decisions/creator.md) #775. |
| What should cross outputs? | `deck/story/src/{vn,flow,reach}.rs` and validation already model script order, choices and reachability. `deck/show/src/story.rs` can refer to story events by ID. `deck/spores/src/registry.rs` limits drivers per place; visible does not mean executable. Compare a lossless editable projection to replacing storage. Explain unsupported combinations, event order, cycles, per-instance state and edits from MCP. |
| What is the smallest reusable change? | Verify Library pick/drop and instance overrides before #1245. Check #1252 and #1158 before inventing new infrastructure. #1263 is authored vs built-in rig playback; #1239 is missing modules on a clean Mac. Investigate overlap, don't assume one fix. #1259–62 concern running jobs, not automatically a dependency of reading a chapter. |

Candidate proof, open to challenge: on a copy of an existing chapter place an item, change lettering, make a tap lead to a choice with two observable outcomes, reorder the slice and reopen. Check both reader paths and the saved diff, including unrelated media, translations, audio and events. Show what a second interface can reuse without duplicating the behaviour. A test of preservation can precede a test of creation. Never experiment on production.

## Performance and size evidence

- Source inventory: 18 crates listed in `scripts/deck-deps.json` under `crates`, about 177k nonblank, non-`//` Rust lines under their `src` trees; roughly 130k excluding obvious tests, replays and generated code. Includes UI and headless logic, not the entire product. `deck-core` itself is only a subset. Approximate, not a release-size measurement. Motion merge `69c55362c` changed 34 files including tests and platform work, not the cost of a pure mapper.
- Editor: [historical Windows measurements](text-engine/EGUI-COST.md) reported 167.4 ms UI time for 2,000 scrolling rows. `deck/kit/src/editor/controls.rs` draws supplied rows before clipping. `page.rs::refresh_lettering` fingerprints slices and rebuilds all lettering on change; `deck/editor/src/ui.rs::set_thumbs` repacks pictures. `server/tests/fixtures/content/catpope/_/chapter1.json` has 95 slices, 70 boxes at 390 × 625; full-slice RGBA for all boxes is 65.1 MiB vs 0.93 MiB for one. Not a timing. Measure real edit latency, not just redraw counts.
- Runtime: `deck/events/src/graph.rs::run` scans all edges per node. Test pre-indexing without changing order, delayed edges, limits or allocation behaviour. `deck/engine/src/{lib,control}.rs` already prepare batches. [PC module measurements](../../deck/module-bench/results/wiring/pc.md) show that merging modules alone barely helped a heavy chain. Check actual stage CPU, GPU and audio separately; compare equal content, quality, device, build and warm-up. Existing handles: `deck/headless/src/bench.rs`, `deck/engine/tests/bench.rs`, `deck/events/tests/no_alloc.rs`, `deck/editor/src/{main,latency}.rs`. No fresh performance claim.
- Useful precedents, not dependencies: [Blender evaluated data](https://developer.blender.org/docs/features/core/depsgraph/), [Faust rates](https://faustdoc.grame.fr/manual/optimizing/), [Unity baking](https://docs.unity3d.com/Packages/com.unity.entities@7.1/manual/baking-overview.html), [Rust incremental queries](https://rustc-dev-guide.rust-lang.org/queries/incremental-compilation.html).

## Independent proposal requested from each planner

1. Pick a first real production, name its creator, the shortest usable demonstration and the point at which development can stop. Say what would disprove your approach.
2. Show the data and edit path, execution, failure behaviour and what a second interface/output costs. Identify one risky assumption to test before authoring valuable content. Separate irreversible choices from deferrable implementation.
3. Propose outcome epics and a dependency graph of stages. For the first usable increment give candidate tickets: outcome, existing issue or proposal label, S/M/L, needs, lane and files, real-path checks, stop condition and first cut. Mark later unknown branches uncut. No invented GitHub numbers.
4. Distinguish day-one, parallel, conditional and excluded work. Respect `agents/ORCHESTRATION.md`, owner design/data/release gates, shared-file contention, one heavy check per machine and integration checks. No live order, board changes or implementation.
5. Give a falsifiable measurement for each 10× ambition, confidence and a stop rule. State unresolved owner decisions only. Avoid invented dates, costs and passing results.

Compare first by time and dependencies to a usable creative result, then existing-content safety, reuse across outputs, measurable cost reduction and practical integration. A plan that loses content or silently changes behaviour fails regardless of speed.

## Reviewer's checks after handing off the brief

- The [existing reorder test](../../deck/ui/src/story_editor/tests.rs#L718) checks pictures and focus, not the ownership of a populated canvas. Run Story tests with `cargo test -p deck-ui --features editor story_editor` from `deck/` (the feature is required); check that the named cases actually ran. A fixture save is not an API round trip. [History routing](../../deck/editor/src/history_panel.rs#L198) does not list Story. Verify undo separately, and never retry a [conflict](../../deck/ui/src/story_editor/edits.rs#L297) as a transient write failure.
- [The reader already dispatches item taps](../../viewer/src/lib/components/toon/slice.svelte#L196) to [an event processor](../../viewer/src/lib/visual-novel/slice-items.ts#L128). The Rust [flow](../../deck/story/src/flow.rs#L414) and [validation](../../deck/story/src/validate/group.rs#L1891) paths know item events. This is a reason to reuse the existing format, not evidence that arbitrary graph edits can round-trip or that all execution is in Rust.
- `npm run check:creator-chapter` checks Meta, Audio and redirects. `npm run check:story-reader` constructs its own draft. `npm run check:chain-vn` exercises a scripted chain. All are useful regressions; none proves a person authored the data. Use a disposable local stack and feed the acceptance reader the actual saved Story version, without replacing it with a scripted draft.
