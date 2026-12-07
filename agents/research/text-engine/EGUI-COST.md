Status: measured native and browser on 2026-12-04; corrected spores-drag harness and scoped validation are green.

# EGUI-COST — per-frame interface CPU, native and browser

Ticket: `#1134`; parent research thread: `#1069` / `LINE2`.

## Question

How much of a 16.7 ms frame is consumed by egui and the text stack in SCUTOONS? The pass/fail line is the line-2 budget: the interface should stay within about **4 ms CPU per frame**. The interesting comparison is `pass_ms + tessellate_ms` on the frames egui actually paints, amortized over all frames. `pass_ms` is deliberately narrow: it is the paint/interact/tessellation input phase inside `egui`, not the whole frame and not the whole interface callback. Browser measurements additionally expose the interface build callback as `build_ms` where the harness can measure it.

## Short answer

- **The cost problem is real.** In ordinary native editor scenes, `pass+tessellate` is already **5.9–6.5 ms/frame**, before the rest of the UI callback is counted. The measured all-in UI slice (`ui_ms`) is about **10.4–11.0 ms/frame**. The 60 fps frame cap hides most of this today, but there is little or no interface headroom.
- **The object tree is the catastrophic case.** With 2,000 rows and scrolling, native `pass+tessellate` is **120.6 ms/frame**, `ui_ms` **167.4 ms**, and the editor falls to **5.9 fps**. The tree is not virtualized: invisible rows still participate in layout and painting.
- **Browser spores interaction also exceeds the interface budget.** Dragging one spore among 300 costs about **6.65 ms/interface frame** across build+pass+tessellate; pass+tessellate alone is **4.89 ms**. CDP script time agrees with the harness total.
- **The 50-box Korean text scene stays under budget in this harness.** The egui baseline costs **0.76 ms** pass+tessellate per browser frame. Adding a cached parley layout/glyph-run walk costs **0.82 ms**, only ~0.06 ms more. Forcing a fresh parley layout every frame costs **2.51 ms**. These absolute parley numbers include the egui raster baseline, but the fresh-versus-cached delta shows why persistent layout caching is non-negotiable.
- There is **no meaningful margin** in the real editor or spores scenes. A single optimization will not solve line 2; the biggest wins are tree virtualization, repainting only what changes, and persistent text/glyph/layout caches.

## Machine and software

Native measurements:

- Windows, AMD Ryzen 5 3600X, NVIDIA GeForce RTX 2070 SUPER
- Vulkan backend through wgpu; NVIDIA driver `591.74`; `RGBA8Unorm` surface
- `rustc 1.99.1`; wasm measurements use `wasm-bindgen 0.2.129`
- Chrome `158.0.0.0` for browser measurements; both text and spores pages selected the **webgpu** backend
- Native editor binary: `cargo build --release -p deck-editor --features ui-timing`
- Browser packages: release wasm32 builds through `cargo build` plus `wasm-bindgen` (the spores build uses the project's `wasm-web` profile)

The numbers are machine- and driver-specific. They are suitable for the budget decision and for comparing scenarios on this machine, not as universal constants.

## Harness and definitions

Harness files live in `agents/research/text-engine/egui-cost/`:

- `build-measure.sh` — one heavy-locked build+measurement entry point.
- `run-native.sh` — starts the release editor for one scene and extracts the structured summary.
- `drive.mjs` — localhost static server plus CDP automation.
- `spores.html`, `text.html` — browser scenes; URLs are generated with random ports by the driver.
- `check-clippy.sh` — browser rebuild/measurement rerun plus the scoped native/wasm clippy matrix and the ticket's `check:core-only` / `npm run check` validation, used after the review corrections.
- Generated raw output: `native-results/*.log`, `results.json`, `check-results/*.log`. Package output, fonts, local browser profiles and temporary files remain ignored.

Native instrumentation is behind `deck-editor` feature `ui-timing` and logs one line per second:

```text
deck-editor: frame_ms avg=<ms> p99=<ms> ui_ms avg=<ms> p99=<ms> pass_ms avg=<ms> p99=<ms> tessellate_ms avg=<ms> p99=<ms> stage_ms avg=<ms> p99=<ms> ui_painted=<n> measured_frames=<n> painted_per_s=<n>
```

Browser instrumentation is compiled into `spores-web` with `--features ui-timing` and into the standalone text prototype with the same feature name. The spores feature also exposes `bench_drag`, a measurement-only hook that offsets one card and recomputes its wires before painting; it is not production drag support. The driver dumps the counters through CDP and writes `results.json`.

Definitions:

- `frame_ms`: request-animation-frame or winit frame interval. At 60 fps it is dominated by the compositor/vsync cap, so it cannot expose sub-16.7 ms CPU headroom by itself.
- `ui_ms`: native interface slice around input handling, UI construction, egui run/paint/tessellation and conversion into screen geometry. It is broader than `pass+tessellate`.
- `pass_ms`: egui paint/interact phase measured around `Context::run` output processing, before tessellation. In the browser text prototype this includes generation of the measured text shapes; in `parley-fresh` it includes the deliberately fresh parley layout pass.
- `tessellate_ms`: conversion of egui clipped shapes into triangles.
- `build_ms`: browser spores time spent constructing module/UI geometry before the egui pass. Native does not split this out of `ui_ms`.
- `render_ms`: browser wgpu encode/submit slice. It is reported for context but is not counted as interface CPU for the 4 ms comparison.
- `ui_painted`: frames for which egui produced a non-empty paint output. `pass+tessellate` should be amortized as `(pass+tessellate) * ui_painted / ui_frames`; in these runs `ui_painted == ui_frames`, so amortization does not change the values.

Important measurement caveat: in the text prototype the egui galley is painted in every mode, including the parley modes. Parley is measured as an additional layout/glyph-run walk because parley itself does not rasterize and the future parley-to-atlas renderer is outside this measurement ticket. Thus absolute `pass_ms` overstates a production implementation that would replace egui text layout rather than add parley beside it. The **difference between modes** is the useful result: cached parley layout is nearly free to revisit, while fresh parley layout adds roughly 1.8 ms per frame in this scene.

## Native editor results

Release binary, `ui-timing` feature, scenes automated with `--frames 720 --bench-warmup 120` and scripted input. After the 120-frame warmup each run measured 600 frames.

| scene | frame avg / p99 ms | ui avg / p99 ms | pass avg / p99 ms | tess avg / p99 ms | pass+tess avg ms | stage avg ms | painted fps |
|---|---:|---:|---:|---:|---:|---:|---:|
| idle, far-nodes demo | 16.69 / 20.55 | 11.04 / 14.40 | 4.80 / 6.41 | 1.72 / 2.85 | **6.52** | 0.40 | 59.9 |
| playback B1→B6, inspector open | 16.67 / 18.88 | 10.37 / 13.53 | 4.31 / 5.61 | 1.61 / 2.56 | **5.92** | 0.36 | 60.0 |
| tree with 2,000 rows, scripted wheel-scroll | 170.33 / 201.13 | 167.44 / 198.43 | 102.88 / 127.32 | 17.75 / 25.24 | **120.63** | 0.36 | 5.9 |

Raw logs: `agents/research/text-engine/egui-cost/native-results/`.

Interpretation:

1. **Idle is not idle.** The idle run opens the static far-nodes demo and receives no input or playback command, yet egui still paints 59.9 times/s. That directly fails the desired idle behavior of zero painted frames when nothing moves.
2. **Normal scenes already fail a strict 4 ms pass+tessellate budget.** Even before counting UI construction and conversion, the editor spends roughly 6 ms in egui painting/tessellation on every frame. `ui_ms` shows the wider interface cost is closer to 10–11 ms.
3. **Stage rendering is not the bottleneck in these scenes.** It averages 0.36–0.40 ms while the interface slice dominates.
4. **The tree is qualitatively different.** At 2,000 rows the editor does not merely lose margin; it becomes a 5.9 fps application. The tree code currently creates row UI for every node. Scrolling does not reduce layout/paint work because there is no virtualization or retained row cache.
5. The 16.7 ms frame average in normal scenes is a cap artifact. It must not be read as "there are 10 ms free". The measured CPU slices already consume most of the frame, and the compositor/waiting time fills the rest.

## Browser spores result

Scene: `spores-300-drag`, 300 released spores, one pressed at its real hit position and dragged through a scripted pointer path. The press fired the real `takeSpore` gesture. Because deck-spores deliberately leaves carrying a spore to its host (and the current TypeScript dispatcher does not implement that carry), the wasm build has a `ui-timing`-only hook that applies the same canvas-unit delta to the taken card before painting. It moves the card and its wires inside the real 300-card scene without adding host-side document serialization to the interface measurement. The hit-test rectangles are serialized once before the measuring reset rather than on every measured frame. All 240 measured frames were painted; the page stayed at about 60 rAF fps on this machine.

| metric | avg ms/frame | p99 ms |
|---|---:|---:|
| rAF interval | 16.667 | 16.900 |
| total `renderFrame` callback | 8.355 | — |
| interface build (`build_ms`) | 1.763 | 3.100 |
| egui pass (`pass_ms`) | 2.480 | 3.900 |
| tessellation (`tessellate_ms`) | 2.405 | 3.800 |
| build+pass+tessellate | **6.648** | — |
| pass+tessellate | **4.885** | — |
| wgpu encode/submit (`render_ms`) | 1.554 | — |

CDP cross-check, converted from ms/s to ms/frame at 16.666 ms: `ScriptDuration` **8.42 ms/frame**, `TaskDuration` **8.89 ms/frame**. This closely matches the instrumented callback average of 8.35 ms, so the WASM timers and browser task accounting tell the same story.

Interpretation: a single drag interaction in a moderate scene uses about 1.7× the interface budget when UI construction is counted, and still exceeds it when only egui pass+tessellate is counted. The browser remains at 60 fps here because there is enough total frame slack and because some GPU work is asynchronous; that does not mean the interface itself is within the line-2 budget.

## Browser text/parley results

Scene: 50 small text boxes in a 5×10 card grid, each with the same Korean/mixed-script sentence at 16 px in a 204 px wrap column. All runs used webgpu and painted every measured frame. In the parley modes, parley performs the layout and glyph-run walk while the same egui galley remains the drawn/rasterized text baseline; parley 0.14 is a layout/shaping engine, not a rasterizer, and this harness does not implement the future parley-to-kit-atlas renderer. Therefore the mode differences measure parley layout cost, while the absolute numbers include the egui text-raster baseline and must not be read as a complete parley rendering-pipeline comparison.

| mode | pass avg / p99 ms | tess avg / p99 ms | pass+tess avg ms | render avg ms | callback avg ms | script ms/frame, CDP |
|---|---:|---:|---:|---:|---:|---:|
| egui text | 0.278 / 0.800 | 0.478 / 0.900 | **0.756** | 0.565 | 1.400 | 1.44 |
| parley, persistent cached layout | 0.341 / 0.800 | 0.475 / 0.800 | **0.816** | 0.552 | 1.450 | 1.51 |
| parley, fresh layout every frame | 2.101 / 2.800 | 0.410 / 0.700 | **2.512** | 0.508 | 3.088 | 3.15 |

Derived differences in pass cost:

- cached parley minus egui: about **+0.063 ms/frame**
- fresh parley minus cached parley: about **+1.760 ms/frame**
- fresh parley minus egui: about **+1.823 ms/frame**

Interpretation:

1. **Persistent parley layout is inexpensive to revisit.** Once the `parley::Layout` is retained, walking the laid-out glyph runs adds only about 0.06 ms over the egui-only baseline for all 50 boxes in this harness.
2. **Fresh layout is the danger.** Rebuilding parley layout every frame adds ~1.8 ms for these 50 small boxes. Multiple larger text nodes, inspector labels or a node graph would leave the budget quickly. The absolute parley-mode numbers still contain the egui raster baseline; they are not a complete measure of a future parley renderer.
3. This measurement does **not** isolate font selection/fallback from shaping and line breaking. A dedicated parley probe is still needed if the next question is which part of fresh layout dominates.
4. Chrome's `LayoutDuration` and `RecalcStyleDuration` are zero in these pages because rendering does not use DOM text layout; this is canvas/WebGPU work, not browser text layout.

## What the numbers mean for line 2

The measurements support the line-2 concern: egui cost is not negligible, and the interface is not a small fixed tax. The immediate conclusions are:

1. **Do not use frame rate alone as the interface-cost metric.** At a 60 fps cap, costly work can hide inside apparently stable frame intervals. Use the counters added here and compare them to the 4 ms budget.
2. **The object tree is the first correctness/performance bug to fix.** It scales linearly with all rows rather than visible rows. No text or glyph optimization can compensate for 100 ms of layout/paint work.
3. **Text must be retained.** Revisiting a cached parley layout is cheap in this harness; fresh layout per frame is not a design we can afford. Production needs stable cache keys that include text, style, width, zoom and font-resolution inputs, plus eviction that does not invalidate every frame.
4. **Repaint reduction matters as much as micro-optimizing paint.** Current editor/spores scenes repaint essentially every frame. Separating static controls from animated overlays and invalidating only dirty panels would reduce both egui work and downstream tessellation/raster work.
5. **There is no meaningful margin.** Ordinary editor scenes already exceed 4 ms in pass+tessellate, and spores interaction exceeds it even before render submission. The right response is a small program of structural fixes, not a claim that one cache will solve it.

## Cheapest high-value fixes, in order

1. **Virtualize the tree/inspector rows.** Use egui's virtual row support where row heights are uniform, or a custom visible-range path where they are not. This is the largest measured win by far: 120.6 ms pass+tessellate for the 2,000-row tree.
2. **Split always-animated content from static chrome.** The stage/flow animation should not force every inspector, toolbar and tree row through full layout and paint every frame. Dirty-region or per-layer invalidation is the useful direction; simply skipping rendering while input continues would be a correctness bug.
3. **Retain text layout and glyph data.** Build on the parley-cache result: persistent layouts keyed by content/style/width/zoom, and stable glyph/cache generation. Measure cache hit rate, not just frame time.
4. **Reduce duplicate layout work in the editor.** Labels and rows should not be recalculated because their parents repaint. Once virtualization exists, measure whether row count or text shaping dominates the remaining pass cost.
5. **Only then tune low-level rendering.** Texture atlas behavior, batching, clipping and shader/pipeline costs matter, but the present CPU evidence says structural UI invalidation and tree scaling are the first-order problems.

## Follow-up measurements worth tickets

- Parley microprobe separating font matching/fallback, shaping, line breaking and glyph rasterization, plus a real parley-to-atlas rendering prototype so rendering cost is not inferred from the egui baseline.
- Cache-hit-rate instrumentation for text layout/glyph caches once retained text lands.
- A native/browser comparison after tree virtualization, using the same 2,000-row scripted scroll.
- Dirty-panel invalidation measurements for playback: which layers repaint every frame and which only repaint on state/input changes.
- Production spore carrying. The current TypeScript dispatcher ignores `takeSpore`, so an end-to-end creator drag does not exist yet; once it does, rerun this scenario without the measurement-only offset hook.
- WebGL browser comparison. The current browser runs selected webgpu; this ticket does not show whether webgl changes tessellation/render overlap or frame pacing.

## Reproduction commands

From the worktree root, under the project heavy lock (never bypassed):

```bash
# full original build + native/browser measurement run
node C:/Development/scutoons/scripts/heavy-lock.mjs run research/1134-egui-cost -- \
  bash agents/research/text-engine/egui-cost/build-measure.sh

# browser measurement rerun plus scoped clippy/check matrix
node C:/Development/scutoons/scripts/heavy-lock.mjs run research/1134-egui-cost -- \
  bash agents/research/text-engine/egui-cost/check-clippy.sh
```

The full script copies Windows' Malgun Gothic to the ignored `local/korean.ttf` when needed (the font is not redistributable), builds the native release editor and browser WASM packages, starts a localhost static server, drives Chrome through CDP, writes browser output to `results.json`, writes native summaries to `native-results/`, and runs the scoped validation into `check-results/` (clippy, `check:core-only` and `npm run check`).

## Validation checklist status

- [x] Native idle scene measured.
- [x] Native playback/inspector scene measured.
- [x] Native 2,000-row tree drag-scroll measured.
- [x] Browser 300-spore drag measured with a real `takeSpore` interaction plus feature-flagged card motion.
- [x] Browser egui text, cached parley and fresh parley measured.
- [x] WebGPU backend confirmed in browser output.
- [x] CDP timing cross-check included.
- [x] Tree virtualization question answered: the tree is not virtualized.
- [x] Costs compared against the 4 ms interface budget with interpretation.
- [x] Scoped native/wasm clippy matrix green after the `unused_assignments` lint fix.
- [x] `npm run check:core-only` green.
- [x] Full `npm run check` green.
