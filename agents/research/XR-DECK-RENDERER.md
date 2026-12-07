Status 2026-12-07: research refresh for #1117 at 4e3b80e3c4b7abc1f752a6b8abd1870932bb1d8a. Owner chose way B (deck renders camera + scene; 8th Wall only tracks). Core target tracking now exists (#1138); the real phone adapter does not. No phone fps, latency or start-time measurement in this research. #1118 was dropped, not passed. Implementation remains gated on owner approval; refreshed findings and measurement proposal in §8. Earlier size measurements are historical, not this revision's artifact.

# XR-DECK-RENDERER – the deck as the XR reader's renderer, 8th Wall's tracking in JS

Owner 2026-12-02 (#1117): *"explore quickly if we can run the deck as the renderer and the 8thwall tracking as the tracking in js. since i think this is our only dependency why we shouldnt run the deck as renderer for the experiences in the reader."*

## 0 · The answer in short

**Conditional go for an owner-approved measurement prototype; no-go for replacing the reader yet.** A usable combined phone frame rate is still unknown, not demonstrated by wasm compilation.
- `space-web` already supplies the deck renderer in wasm on WebGPU or WebGL2; the recorded S22 path is WebGL2.
- **Chosen route: way B.** 8th Wall owns camera capture and tracking; the deck draws the camera image and the scene on one visible canvas. Transparent overlay way A below is an alternative studied earlier, not the current build proposal.
- Numeric pose transfer is straightforward, but the current core `Tracking` API is target state, not a tracked camera API or a wasm export. Coordinate/scale conversion and a full tracked view + projection remain (§8).
- The critical unproved seam is obtaining a camera image that matches the tracked pose, including 8th Wall's crop/orientation. No evidence supports a promise of zero additional latency.
- The owner accepts the whole deck, preloaded; historical compressed sizes in §4 are not a current payload/startup measurement.
- Today's reader still runs the copied OSCT stage, plugins and logic. Core target tracking has advanced since the original survey, but it does not make that reader a thin adapter yet (§8).

## 1 · The renderer in a phone browser (question 1)

**It exists already.** `deck/space-web` is deck-space compiled to wasm: the stage, sets, beings, video (deck-media on WebCodecs), the engine's control
domain, outlets, show and link, drawn with wgpu into a canvas – **WebGPU where the browser has an adapter, else WebGL2** (`space-web/src/lib.rs`
`open_canvas`). The browser deck `/live/deck` and the creator's Sound design run it. Recorded: the S22 runs it on **WebGL2** (Chrome shows `navigator.gpu`
but its Exynos adapter is null; decisions/deck.md 2026-10-31 [engine], research/DECK-STARTERS.md).

- **Frame rate: not measured.** Nothing in the docs gives fps of space-web on the S22 or on any iPhone; no iPhone run of space-web is recorded at all.
  The deck's own quality governor runs in the browser too (`SpaceView::govern`, `set_quality`, `pixel_ratio`), so a phone can drop the render scale.
  DECK-STARTERS.md ranks the S22's GPU (Xclipse 920) as "flagship" for the browser deck; budget Mali phones need a lower render scale.
- **WebGL2 is the floor:** no compute shaders (SHADOWS.md, CLOTH.md plan for it already). Everything an experience draws today (models, images, video,
  bloom, a grade) is fragment work and fits WebGL2.
- **Threads:** space-web is single-threaded (no SharedArrayBuffer, no COOP/COEP needed). Tracking runs in 8th Wall's own code beside it.
- **Audio:** the browser deck's sound is the live-core / AudioWorklet path, separate from space-web; an experience's sound would take that path or plain
  media. Not a blocker, a choice (§4).

## 2 · The seam: pose and camera picture into the wasm renderer (question 2)

**What the reader does today** (`shared/xr-engine/osct/engine/src/scene/tracker.ts`, `xr8.ts`): 8th Wall owns the camera. `XR8.run({ canvas })` gets
**its own canvas**, under the scene (`z-index: -2`), and its `GlTextureRenderer` pipeline module draws the camera picture there with WebGL (a grade
shader can replace its fragment shader). three.js draws **on a second, transparent canvas on top**. A pipeline module's `onUpdate` gives
`reality.position / rotation / intrinsics` (the camera's pose and its projection), and the events `reality.imagefound / imageupdated / imagelost`
give each target's position, rotation and scale; `tracker.ts` turns them into an anchor matrix per target (`onUpdate(targetId, matrix)`) and sets
three's projection from the intrinsics (`fit`).

So **the seam is already two canvases**. The deck route replaces the top canvas: three.js's canvas → space-web's canvas. Two ways to lay it out:

| | A · two canvases (as today) | B · the deck draws the camera too |
|---|---|---|
| camera picture | 8th Wall's `GlTextureRenderer` on its canvas | the deck uploads the camera picture each frame (`copy_external_image_to_texture` from the video, as `space-web/src/webcodecs.rs` already does for `VideoFrame`s) and draws it as the stage's background |
| deck canvas | transparent over the camera canvas | opaque, one canvas |
| grade on the camera | 8th Wall's shader hook (as today) | a deck shader (Library content, RULES L6) – one look for camera and scene |
| needs | the deck canvas with alpha (see below) | the picture that matches the pose (see "Latency") |

**Transparency (way A) – possible on both backends; the blocker is in the deck, not in wgpu** (read from wgpu 30.0.1's sources, not tried on a phone):
- **WebGPU:** wgpu configures the canvas with `alphaMode: "premultiplied"` when the surface is configured with `CompositeAlphaMode::PreMultiplied`
  (`wgpu/src/backend/webgpu.rs`), although its capability list reports only `Opaque`. space-web takes `caps.alpha_modes[0]` today – it must ask for
  PreMultiplied itself.
- **WebGL2** (the S22's path): wgpu-hal lists only `Opaque` (`gles/adapter.rs`, marked `//TODO`), but the canvas context is created with the browser's
  defaults (`alpha: true`, `premultipliedAlpha: true`; wgpu sets only `antialias: false`, `gles/web.rs`), and present copies the frame's alpha as it is –
  a blit, or the sRGB present shader, which keeps `linear.a` with blending off. So **a frame rendered with alpha 0 is transparent on the page**.
  One flaw: the sRGB conversion runs after premultiplying, so soft edges (antialiasing, glow) darken a little. A linear (non-sRGB) surface format or
  converting in the deck's last pass avoids it.
- **The deck forces alpha 1 everywhere:** the space pass clears with `a: 1.0` (`space/gpu.rs` ~824), the stage and the post chain clear to opaque
  black (`stage.rs` ~963, `space/post_gpu.rs` ~232), and the post shaders return alpha 1 (`bloom.wgsl`, `curves.wgsl`, `fxaa.wgsl`). So a **see-through
  stage** is a core change: clear to alpha 0 where the scene has no backdrop, and a post chain that carries alpha (or AR without post at first).
  A small to medium change, in the core (A1), behind the scene's backdrop setting. **The owner (2026-12-03):** no post effects on an XR stage at
  first, or a warning that they do not work in a scene with XR nodes – the core's check (A6), shown in the editor; a post chain that carries alpha
  comes only when a scene needs it (L1).

Way A was the original alternative: keep the camera renderer and layer a transparent deck canvas above it. It has not been device-tested here. The owner subsequently chose way B; way A is not the implementation plan.

**Way B in detail (the owner 2026-12-03: "i dont mind rendering the camera video in the deck").** 8th Wall needs the camera *frames*, not the
picture on screen: it uploads each frame into its own WebGL context for tracking (`onProcessGpu`'s `cameraTexture`), and drawing it for the eye is
the optional `GlTextureRenderer`. Left out, 8th Wall still tracks; its canvas only has to exist for the context (whether hidden or 1×1 is fine: to try).
- **The load:** one more GPU copy of the camera frame per camera frame (≈ 30 / s, 720p–1080p; `copy_external_image_to_texture` from a video or
  `VideoFrame` stays on the GPU in Chrome) and one full-screen textured draw in the deck – the draw 8th Wall does today, moved. Small against the
  scene itself; it also removes a second GPU canvas from the page's compositing.
- **Sync:** an independently sampled newest video frame can be newer than the tracked pose (one 30 Hz camera interval is about 33 ms; this is an illustration, not a measured bound). A bounded frame ring keyed to the tracking frame's time is a hypothesis to test, not an implemented fix. The current local `XrReality` type exposes neither timestamp nor processed image (§8). Browser frame timestamps, 8th Wall processing time, camera crop and orientation must be correlated on both phones before claiming alignment. Avoid `readPixels` from 8th Wall's context as the planned path; it introduces a GPU readback/stall.
- **What it gains:** one visible opaque canvas, avoiding the transparency requirement. Post effects could then affect camera and scene together, but that is not permission to enable them: keep them off initially as directed. A camera grade would be a deck shader (L6).

**Latency.** 8th Wall runs one loop at display rate: per frame `onProcessGpu` → `onProcessCpu` → `onUpdate` → `onRender`
([docs](https://8thwall.org/docs/api/engine/camerapipelinemodule)); tracking runs at camera rate (`repeatFrame` = the camera has no new picture).
Its `GlTextureRenderer` draws `reality.realityTexture` – the camera frame the pose was computed for, not the newest one – so picture and pose are
kept in step (read from the engine's code, not documented). If the deck draws in the same `onRender`, both canvases are drawn in one browser
tick from one pose. **Not verified:** whether the browser composites a WebGPU canvas and a WebGL canvas of the same tick in the same frame (it should;
same-tick canvases present together, but it is to be watched on a phone). Way B avoids the question but needs the camera's pixels out of 8th Wall's
WebGL context (its `cameraTexture` / `realityTexture` are WebGL textures; no documented accessor for its `<video>`).

**Sources (8th Wall, 2026-12-02):** the MIT engine [github.com/8thwall/8thwall](https://github.com/8thwall/8thwall) (`packages/engine`, `@8thwall/engine`
0.1.0, pre-release); `XR8.run` creates its own WebGL2 context on the canvas it gets ([run](https://8thwall.org/docs/api/engine/xr8/run),
[onStart](https://8thwall.org/docs/api/engine/camerapipelinemodule/onstart)); `reality.intrinsics` is "a 16 dimensional column-major 4x4 projection
matrix" ([XrController](https://8thwall.org/docs/api/engine/xrcontroller/pipelinemodule)); `GlTextureRenderer` is an optional module
([docs](https://8thwall.org/docs/api/engine/gltexturerenderer)); separate canvases for the camera and the objects are a documented case
([setForegroundCanvas](https://8thwall.org/docs/api/engine/canvasscreenshot/setforegroundcanvas)). No three.js dependency (`XR8.Threejs` is an
optional module). No public example of 8th Wall with WebGPU was found. SLAM (world tracking) exists only in the separate binary (`@8thwall/engine-binary`,
an `xr-slam.js` chunk ≈ 1.86 MB gz with the same `XrController` API); its licence is the owner's matter and settled (decisions/xr.md 2026-12-02).

**Forwarding the tracking and the triggers to the core – suitable as it is.** What 8th Wall hands a pipeline module is plain data, no three.js:
`onUpdate` per frame → `processCpuResult.reality` = camera position (3), rotation (quaternion, 4), `intrinsics` (a 4×4 projection matrix, principal point
in the centre – `tracker.ts` reads fov, aspect, near, far out of it); the listeners `reality.imagefound / imageupdated / imagelost` → target name,
position, rotation, scale, scaled width / height; `reality.imagescanning` → which targets are ready; `onCameraStatusChange`, `onException` → for the UI.
That crosses into wasm the way the handheld take already does (`TakeFollow::pose(t, &[f64], &[f64])`): about 25 numbers per frame plus a few per found
target – a small numeric payload, not benchmarked here. Today `tracker.ts` holds decisions that RULES A1 puts in the core: the anchor matrix, found / lost bookkeeping, "a prepared
scene's target held in view for `SCENE_SEEN_MS` → switch scenes". On the deck route the TS module shrinks to an adapter (A5) that forwards raw
numbers and the found / lost names; the core turns a found / lost target into a scene event (an address like `target:<id>`), and the spores logic and
scene listeners act on it. The page can call the deck's `frame()` from the same module's `onRender`, so the deck draws in the very tick 8th Wall draws
its camera picture.

**The camera in the core.** deck-space's `Camera` takes an override (`over`: eye, target, fov) and builds `look_at_rh(eye, aim, Y)` with a symmetric
`perspective_rh` (`space/camera.rs`). A tracked phone needs more: **the full rotation** (a phone rolls; look-at with a fixed up loses roll) and
**the projection from the tracker's intrinsics** (the camera's lens and principal point, off-axis). Both are small: a "held" view (a pose as position
+ quaternion – the handheld take already passes exactly that, `relay-web/src/take.rs` `TakeFollow`) and a projection matrix handed in. The target's
anchor becomes the scene's root transform (1 unit = the target's width, as `tracker.ts` makes it). This is core work (A1), the page only moves numbers.

## 3 · What today's XR reader does that the deck does not yet (question 3)

The copied OSCT engine is ~7,200 lines in `shared/xr-engine/osct/engine/src/scene/` plus `look-around/` and `post/`. By part:

| OSCT engine part | in the deck today | gap |
|---|---|---|
| tracker, xr8, recognition mode, prepared / grown targets | `Tracking`, target events and target frames in core (#1138) | 8th Wall capture/SDK calls stay JS; target selection, anchor conversion and scene-switch policy belong in core, not the page |
| ar-scene, view (the stage, the camera fit) | stage, orbit camera, quality governor, tracked target frames | full tracked camera + projection and camera background (§8) |
| entities, assets, textures, model-textures, materials, media, media-levels | sets / figures from .glb, images, video on its own playback, materials | an "entity on a target" as a holder / item placement; media levels as the deck's quality |
| chroma key (utils) | – | a shader (L6) |
| plugins, plugin-runtime (OSCT's JS plugins) | – | **cannot come across as JS** (A3: no JS / TS modules): each plugin a scene needs becomes a deck module, or goes |
| behaviour, feedback, celebration, card-flight (the unlock effects) | scene events, spores, effects | rebuilt by the spores logic where a scene needs it (the owner, decisions/creator.md 2026-12-02 [creator]: entries not needed, "use the spores logic") |
| post (bloom, grade, vignette) | post with bloom (`shaders/post/`) | grade, vignette: shaders |
| look-around (the sky, orientation, surface anchor) | – | later; device orientation as an adapter |
| subtitles, ui | – | Svelte over the canvas (A2), as today |

Nothing here is a wall; it is the work of the epic, and by RULES L1 only what the poster's test scene needs comes first.

## 4 · Download size and start time (question 4)

Measured from the files (gzip -9; brotli -q 11 where given):

| | raw | gzip | brotli |
|---|---|---|---|
| `space_web_bg.wasm` (the full browser deck, build of 2026-11-22) | 8.96 MB | 3.01 MB | 2.05 MB |
| 8th Wall `xr.js` | 1.01 MB | 0.34 MB | – |
| 8th Wall `xr-tracking.js` (the tracking chunk) | 3.89 MB | 1.23 MB | – |
| (8th Wall `xr-face.js`, not loaded) | 7.67 MB | 2.41 MB | – |

- **Today's reader:** 8th Wall ≈ 1.57 MB gz + three.js + the OSCT engine copy. **The deck route:** 8th Wall ≈ 1.57 MB + space-web ≈ 2.0–3.0 MB →
  roughly **3.6–4.6 MB** compressed before any scene media, about 2 MB more than today.
- space-web carries the whole browser deck (outlet, show, link, ui, library, rig authoring functions for the creator). **No slim reader build
  (owner 2026-12-03):** *"no worries for a slim reader deck. we can preload because we offer a proper tool. with synth inside and access to our entire
  univers"* – the reader loads the whole deck and preloads it.
- **Start time: not measured.** wasm streams and compiles while it downloads (`instantiateStreaming`); the camera permission and 8th Wall's target
  feature extraction run at the same time, so the deck's load can hide behind them. Both files can be prefetched in idle time from the chapter
  that links the XR page (as `prefetchXr8` does today).

## 5 · What else speaks for or against it (question 5)

**For it:**
- One renderer for decks, the deck editor (where XR experiences are edited, #482) and the reader: a scene looks the same everywhere, the editor's
  preview is the reader's picture, and the copied OSCT stage (three.js 0.174 vs the creator's 0.186) goes from the reader.
- The rules point there: rendering and every runtime rule are the core's (A1, A2, A4); a device is an adapter (A5) – the tracker is one.
- An experience scene can be a plain scene with experience items (target, surface, geo marker; #1118) – one scene format.
- World tracking later (SLAM chunk, #682, #848) plugs into the same `XrController` API: the deck gets the same numbers, only more of them.

**Against it, or to watch (no hard no found):**
- **Two heavy things on one main thread.** The tracking's wasm runs on the main thread (no worker in `xr-tracking.js`, by a grep of the bundle);
  space-web does too. Today three.js shares the thread the same way, so it is not new, but the deck's frame is heavier. If it is too much, the deck
  can draw from a worker (`OffscreenCanvas`, which wgpu supports) – a later step, only if measured.
- **Two GPU contexts** (8th Wall's WebGL2 + the deck's WebGPU or WebGL2) on a phone: memory and context limits. Measure.
- **The S22 has no WebGPU:** Chromium blocks Samsung's Xclipse GPUs on Android ([blocklist](https://chromium.googlesource.com/chromium/src.git/+/main/gpu/config/webgpu_blocklist_impl.cc)),
  so the Exynos S22 stays on WebGL2 (no compute). Snapdragon phones have WebGPU in Chrome 121+ ([web.dev](https://web.dev/blog/webgpu-supported-major-browsers)).
  **iOS:** WebGPU ships since Safari 26 ([WebKit](https://webkit.org/blog/17333/webkit-features-in-safari-26-0/)); space-web has never been run on an iPhone.
- **The download** is about 2 MB more than today; accepted by the owner, preloaded (§4).
- **OSCT's plugins** (JS) do not come along; each that a scene needs becomes a deck module (A3). The owner's view (decisions/creator.md 2026-12-02)
  makes most of them unneeded: the spores logic does what entries and effects did.
- **OSCT relationship:** XR-SHARED-CORE.md/osct#255 describe earlier shared-core work, not a current compatibility obligation. The owner has since made the needed copy SCUTOONS code; take only concepts/parts that fit its core, with no second editor or audio engine (`decisions/xr.md:10,17`).
- **8th Wall's engine is pre-release** (0.1.x, "API may change before 1.0"): pin the version, keep the adapter small.
- **Dates:** the poster (#674, printed in December, out in January) runs on what exists; the deck route is not on its path unless the owner says so.

## 6 · Open

- Frame rate of space-web on the S22 (WebGL2) and on an iPhone, alone and with 8th Wall tracking beside it – the first thing to measure.
- Way B's matched camera-frame access, crop/orientation and timestamp mapping on Android Chrome and iOS Safari. Way B is owner-decided, not an open A/B choice.
- Combined renderer + tracker main-thread/GPU cost, memory pressure and camera-to-presentation latency.
- 8th Wall under cross-origin isolation – only if the deck ever needs threads (SharedArrayBuffer); not needed today.
- Whether the poster (#674) waits for the deck route or ships on the OSCT copy first – the owner's call.

## 7 · The epic's steps (proposal, for the owner)

Each step is an issue under #1117; RULES L1: only what the first experience scene needs.

1. **Replacement measurement proposal, only if approved:** #1118 was closed at the owner's request (2026-12-03, "drop it"), with nothing tried. Do not reopen or treat it as successful evidence. Propose the bounded way-B experiment in §8 to the owner before creating implementation work; no transparency work is required by the chosen route.
2. **Tracked camera and wasm seam:** reuse existing core target state/events, add full camera pose + calibrated projection and matched camera-background input, with headless convention tests (A7). Do not rebuild target bookkeeping in TS.
3. **Experience items:** target/surface/geo and target tracking now exist in core; #1138 also added editor controls and manual found/lost. Remaining work is connecting the real phone and the experience document/reader, not inventing those items again.
4. ~~A reader build of the deck~~ – dropped (owner 2026-12-03): the whole deck, preloaded from the chapter that links the XR page.
5. **The reader route** (`/xr/<value>`, the jump type exists): Svelte UI over the canvas (A2), the adapter from step 1, prefetch from the chapter.
6. **What the first scenes need from §3,** one gap per issue (a grade, chroma key, an unlock effect by the spores logic).
7. **The OSCT stage leaves the reader** once the poster's scene runs on the deck.

Nothing of this is built before the owner confirms.

## 8 · Current-source check (2026-12-07, Devin lane B, #1117)

Research only at `4e3b80e3c4b7abc1f752a6b8abd1870932bb1d8a`; no production changes, builds, installs or phone runs. Issue #1117's full discussion and #1118/#1138/#848 were read. The original survey above used an older revision; this section distinguishes current evidence from proposed work.

### 8.1 · Phone feasibility, threads, audio and startup

- **Build/runtime surface, not a benchmark:** `deck/space-web/Cargo.toml:22–53` compiles deck-space GPU/media, the control engine, spores and wgpu's webgpu/webgl backends into wasm. `src/lib.rs:641–676` detects the backend, requests no optional GPU features and uses WebGL2 downlevel limits. This supports a credible WebGL2-first prototype, not a claim that every scene/effect fits or that tracking + rendering reaches usable fps.
- **Single-threaded:** `deck/space-web/src/webcodecs.rs:97–102` explicitly relies on wasm without threads. No new SharedArrayBuffer/COOP/COEP requirement is implied by the pose seam. Worker rendering is a later measured contingency, not a prerequisite or a free performance fix.
- **Audio is separate:** the scene renderer's control graph is not the browser audio output. The reader needs the existing core audio/AudioWorklet host, a user-gesture resume path, interruption handling and a combined tracking/render/synth test. Do not retain OSCT audio or implement experience audio decisions in JS. This investigation did not run an audio session.
- **No current size measurement:** no `space_web_bg.wasm` artifact was found by the repository file-name scan; no build was run to make one. §4's November artifact (2.05 MB brotli / 3.01 MB gzip) and earlier 8th Wall file sizes are historical orientation only. Current whole-tool payload, transient GPU memory, cold compile and warm startup remain unknown. Preloading moves download time earlier; it does not remove compilation, GPU setup, camera permission or target preparation.
- **Question 1 verdict:** plausible wasm renderer on S22 WebGL2 and iPhone WebGPU/WebGL2, but usable combined frame rate remains unverified. An iPhone model, OS/browser version and actual backend must be recorded; the existence of Safari WebGPU is not a device test.

### 8.2 · What #1138 supplies, and what it does not

| Evidence at this revision | Consequence for the seam |
|---|---|
| `deck/space/src/scene_targets.rs:11–27,69–130`: Found / Pose / Lost / Tap; validates enabled target and finite unit-scale pose, suppresses repeat-found events, ignores pose before found | Reuse this state machine. It is target tracking, not a camera feed or a tracking SDK. |
| `deck/space/src/scene_parts.rs:1–36`: metres, XYZ Euler degrees; `frames_with_tracking:268–291` uses the sighting as a complete scene frame, replacing the authored target ancestry | Cannot pass the raw 8th Wall quaternion/scale as `PartTransform`, nor multiply the surface parent a second time. Convert coordinate conventions once in Rust and test them. |
| `deck/space/src/scene_play.rs:78–103`: `Playing::target`, subscribers, `target_pose`, `item_frames` | Found/lost/tap delivery and anchored child frames exist publicly in Rust. This is not proof that the page can call them through wasm. |
| `deck/space-web/src/scene.rs`: exported scene/load/media/frame surface; targeted search found no `Tracking`/`TargetInput` forwarding | A thin wasm binding connecting real observations to the playing scene is still needed. No second JS target-state machine. |
| `deck/space/src/space/camera.rs:512–525`: fixed-up look-at and generated perspective/orthographic projection | Still lacks full tracked roll and an externally calibrated projection. Manual “Through the phone” is not a tracked-camera implementation. |

8th Wall's local types (`shared/xr-engine/osct/engine/src/scene/xr8.ts:14–48`) provide camera position/quaternion/intrinsics and target position/quaternion/scale. The current reader uses camera-relative anchors (`tracker.ts:539–549`) rather than moving a world camera. Choose one consistent convention in core: preferably a full camera pose plus target scene/world frames, without applying camera inversion twice. Account for printed dimensions versus tracking-image crop/normalization, metres versus normalized image scale, portrait/landscape UVs and handedness. Convert the projection's clip-depth convention to the deck's 0..1 convention (`space/camera.rs:1–2`); copying sixteen floats blindly is not sufficient. Test roll, a known printed size, target reacquisition and a target nested under a surface before trusting the picture.

### 8.3 · Camera pixels and latency: the actual unresolved dependency

The numeric crossing is small (camera 3+4+16 floats, then target observations). A single latest-state batch per SDK tick can avoid adding a second requestAnimationFrame queue. There is no measured JS→wasm crossing cost here; “microseconds” in the earlier survey is an expectation, not a benchmark.

Today's SDK module (`tracker.ts:190–196`) installs `GlTextureRenderer` and `XrController` and runs them on its own canvas. The wrapper's `onUpdate` receives `processCpuResult.reality` (`624–625`); `onCameraStatusChange` exposes a stream (`614–618`). But `XrReality` has no frame ID/time/pixels, and `XrPipelineModule` currently declares no `onRender` (`xr8.ts:36–50`). Those adapter types would need extending for a same-tick integration; that hook is not wired today.

A WebGL texture from 8th Wall is not a wgpu texture and cannot simply be passed as a wasm pointer or shared with the deck's independent WebGL/WebGPU context. The existing deck-media WebCodecs path copies a browser `VideoFrame` into a GPU texture (`deck/space-web/src/webcodecs.rs:97–124`); this proves an upload primitive, not access to 8th Wall's exact processed frame. Capturing another view of the same stream might work, but timestamps, processing delay, crop, rotation and mirroring must agree. A bounded matched-frame ring is a candidate, not a guaranteed fix or a zero-copy promise. Any unmatched image should be dropped rather than letting a backlog grow.

**Question 2 verdict:** same-tick pose submission + draw need not add an application frame of latency. Zero additional camera-image latency is not established. Way B still uses two GPU contexts even with only one visible canvas. Removing `GlTextureRenderer`, hiding/resizing its context canvas and matching the displayed background to the tracked pose all require SDK/device verification. Camera background should render without writing scene depth, with post effects off initially as directed; whether effects over camera + scene are acceptable is not silently decided by this research.

### 8.4 · Today's reader versus the deck

- Viewer `viewer/src/lib/xr/xr-engine.ts:19–29` dynamically imports `@scutoons/xr-engine/reader`; `shared/xr-engine/src/reader.ts:7–43` loads configuration/plugins, creates copied `ArScene` + `ImageTracker`, runs found/lost, progress/unlock celebration, subtitles, start/stop/dispose. It does not instantiate the deck renderer.
- `shared/xr-engine/src/load.ts:14–19` and `reader-api.ts:37–51` still support experience ES-module plugin code. Such runtime logic cannot be carried forward as JS modules under A1–A3. Inventory the first real scene's required plugin behavior; replace only that with core modules/spores or explicitly reject unsupported content.
- Copied `ar-scene.ts:489–509,590–600` still owns orientation/look-around, anchor updates and scene/experience logic application. The core's spores dependency alone does not establish parity for its trigger/event/progress semantics. The first-scene conformance test must cover found/lost/tap, media/audio timing, rule effects and disposal.
- Core surfaces/target/geo items and printed-size hierarchy now exist (§8.2), but a drawn/authored surface is not a physical floor hit test. Surface placement and geo alignment require world-tracking/device inputs, not a new renderer.
- #848 remains an open SLAM sandbox request: absolute scale, floor hit test, image + SLAM coexistence, walking stability and network log. `agents/research/scenes/PLAN.md:35–44` records D6 and the separate closed binary. No #848 results were found in its issue. Image-only tracking currently sets `disableWorldTracking: true` (`tracker.ts:190`); loading the MIT `xr-tracking.js` under chunk name `slam` (`xr8.ts:129–131`) does not make it world tracking. Keep D6 attribution/unmodified/no-reverse-engineering terms and revocation risk in the dependency inventory.
- Owner 2026-12-07 (`agents/decisions/xr.md:10`) permits taking needed OSCT engine parts as SCUTOONS code, not ongoing editor/format compatibility or a second audio engine. OSCT compatibility is not a reason to keep a second renderer. Legacy UI/status/permissions remain browser periphery; content/runtime rules belong in core.

### 8.5 · Recommendation and approval boundary

**Go:** the chosen one-core architecture and a small, separately approved way-B measurement prototype. **No-go:** claiming mobile performance/zero-latency readiness, replacing the current reader, or treating the closed #1118 as a passed spike. No hard architectural impossibility was found, but matched camera-image access is a real technical gate beyond merely sending pose numbers.

**Build first only after the owner confirms:** a disposable one-target/one-primitive scene with post off. First prove camera frame provenance/crop/time plus tracked view/projection; reuse `Tracking` for found/pose/lost. Then measure the exact same scene in deck-only, tracking-only and combined modes on the owner's S22 and a named iPhone. No plugin port, geo system or wholesale reader migration before this result. The owner, not a worker, drives the phones (#848).

Proposed evidence (acceptance thresholds to be confirmed by the owner): a sustained five-minute run at at least 30 presented fps, p95 frame interval at most 33.3 ms, target motion without visible background/geometry swim, and no crash/context loss; 60 fps is a stretch target, not assumed. Report interval distributions and stalls, not only an average. Capture SDK/camera/render timestamps and high-speed motion evidence to separate relative image/pose skew from end-to-end camera latency. Record browser/backend, canvas/camera resolution, render scale, thermal drift, memory where observable, audio glitches, context recovery and tab suspension/resume. Measure actual compressed transfers and cold/warm time to first matched camera+scene, first target-ready and first audio; preserve the network trace for #848/D6 review. If frame identity cannot be established without readback or sustained cost fails, return to the owner with evidence before changing the chosen route or planning a worker renderer.

After a passing owner-reviewed prototype: (1) harden core camera/observation/background contracts and conformance tests; (2) connect the first published experience to the existing reader route, with core spores/audio and minimal Svelte periphery; (3) close only demonstrated scene gaps; (4) remove the copied stage when parity is demonstrated. Surface/geo/SLAM work follows the existing #682/#714/#848 gates. This is a proposed sequence, not authorization, a new backlog in docs, or a board move.

## 9 · The one-target way-B measurement prototype (plan for the owner's yes — 2026-12-07, Mistral lane A, #1117)

Doc-only plan; nothing here is built. It bounds §8.5's "build first only after the owner confirms" into one disposable experiment on the already chosen way B (deck draws camera + scene; 8th Wall only tracks). #1118 stays closed: this is not a reopening of it, it is the bounded measurement §8 proposed. The owner drives the phones.

### 9.1 · The one target

- **One poster target** — the printed poster of #674, one image target, prepared with `osct targets prepare` as today — and **one primitive** in the scene: a single textured quad (or the simplest deck item) anchored to that target, so the scene cost is minimal and every measured frame is attributable.
- Post effects **off** (owner 2026-12-03), no backdrop, no grade, no audio in the measured run unless listed below, no plugins, no spores logic beyond found/lost. The camera background is drawn as the stage's background without writing scene depth.
- The scene reuses the core's existing target state machine (`deck/space/src/scene_targets.rs` Found/Pose/Lost/Tap, #1138); no second target bookkeeping in TS.

### 9.2 · What is measured

On the owner's **S22** (recorded path: WebGL2, Chromium blocks Xclipse from WebGPU) and on **one named iPhone** (model, iOS and Safari version recorded; backend actually used recorded — WebGPU since Safari 26 or WebGL2):

1. **Frame rate, three modes of the exact same scene:** deck-only (no 8th Wall), tracking-only (8th Wall, no deck draw), combined (way B). A sustained five-minute combined run per phone, reporting the interval distribution and stalls, not only an average.
2. **Frame-match latency of camera pixels vs pose:** SDK/camera/render timestamps captured per frame, plus high-speed target motion evidence, to separate (a) relative image/pose skew (the drawn camera frame is not the frame the pose was computed for — swim) from (b) end-to-end camera-to-presentation latency. The candidate mechanism is a bounded frame ring keyed to the tracking frame's time; unmatched images are dropped, never queued. `readPixels` from 8th Wall's WebGL context is not the planned path (GPU readback/stall).
3. **Context/memory/startup:** two GPU contexts on one phone, context loss/recovery, tab suspend/resume, thermal drift, observable memory, audio glitches under combined load, and cold vs warm time to first matched camera+scene, first target-ready, and first audio, with actual compressed transfer sizes and the network trace preserved (#848/D6 review).

### 9.3 · The JS↔wasm seam to build (the only new code)

- **TS adapter — `shared/xr-engine/osct/engine/src/scene/xr8.ts` (+ `tracker.ts` shrink to adapter, A5):** extend the local types so a pipeline module can forward, per SDK tick, one latest-state batch: camera position (3) + quaternion (4) + intrinsics (16) from `processCpuResult.reality`, and found/pose/lost per target; add the missing `onRender` hook and a frame timestamp/ID on `XrReality` so the deck can be drawn in the same tick and frames can be matched. Decisions (anchor, scene switch) stay out of TS.
- **Wasm surface — `deck/space-web` (`src/scene.rs` wasm_bindgen exports):** a thin binding that feeds those numbers into the playing scene: target observations into the existing `Tracking`/`Playing` path, and a new held-camera entry taking full pose (position + quaternion, incl. roll) plus a calibrated projection converted to the deck's 0..1 clip-depth convention (`space/camera.rs`). Coordinate/scale conversion (metres, XYZ-degree Euler, normalized image scale, printed size vs crop) happens once in Rust with headless convention tests (A7).
- **Camera pixels:** upload the matched camera frame into a wgpu texture via the existing `copy_external_image_to_texture` primitive (`deck/space-web/src/webcodecs.rs`, WebCodecs `VideoFrame` path) and draw it as the stage background. Proving that the frame obtained this way is the frame the pose belongs to (timestamp, crop, orientation, mirroring) is part of the experiment, not a precondition.

### 9.4 · Pass/fail thresholds (proposed; the owner confirms or amends)

- **Pass:** sustained 5 min combined at **≥ 30 presented fps** with **p95 frame interval ≤ 33.3 ms** on both phones; camera pixels and pose frame-matched with **no visible background/geometry swim** under target motion (skew quantified from timestamps, not eyeballed); **no crash, no context loss**, audio clean; frame identity established without readback.
- **Stretch, not assumed:** 60 fps.
- **Fail / return to owner with evidence:** frame identity cannot be established without readback, p95 > 33.3 ms or sustained fps < 30 on either phone, visible swim that a bounded ring cannot remove, or context loss. On fail, no route change and no worker-renderer plan without the owner's decision.

### 9.5 · What is NOT built

- No see-through/transparent canvas work (way A is not the route), no post chain carrying alpha, no grade/vignette on the camera.
- No plugin port, no OSCT behaviour/celebration/subtitle port, no geo/surface/SLAM (#682/#714/#848 keep their own gates), no reader migration or `/xr` route change, the copied OSCT stage stays in the reader.
- No slim reader build (owner: whole deck, preloaded), no worker/OffscreenCanvas rendering, no SharedArrayBuffer/COOP/COEP, no audio engine work beyond the measured glitch check.
- No change to the poster #674's current path; no board moves, no new issues beyond this plan's approval.

**Status:** plan only, awaiting the owner's yes. Lane workspace `C:/Development/scutoons-lanes/mistral-a`, branch `docs/1117-prototype-plan`, base main @ b13280ebf; doc-only commit "Refs #1117".
