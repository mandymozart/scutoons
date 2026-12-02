Status 2026-12-03: the route is decided by the owner – the deck renders, 8th Wall only tracks, the deck draws the camera (way B, §2); nothing built, nothing tried on a phone, epic #1117, the check #1118. Read from the code at 09417a825, the pinned wgpu 30.0.1 sources, `@8thwall/engine` 0.1.0 as installed, and the web (sources linked in §2). The plan in §7 waits for the owner's word.

# XR-DECK-RENDERER – the deck as the XR reader's renderer, 8th Wall's tracking in JS

Owner 2026-12-02 (#1117): *"explore quickly if we can run the deck as the renderer and the 8thwall tracking as the tracking in js. since i think this is our only dependency why we shouldnt run the deck as renderer for the experiences in the reader."*

## 0 · The answer in short

**Yes, it can work, and nothing found speaks against it; two things must be measured on a phone before it is built.**
- The deck already runs in a phone browser: `space-web` (wgpu, WebGPU or WebGL2; the S22 runs it on WebGL2).
- 8th Wall keeps the camera: it reads it, tracks it and draws it on its own WebGL canvas, as it does in today's reader. The deck draws on a
  **transparent canvas on top** – possible on WebGPU and on WebGL2 in wgpu 30; the gap is the deck itself, which forces every frame opaque (§2).
- 8th Wall hands its tracking out as plain numbers (camera pose, a 4×4 projection, each target's pose and found / lost events) – fit to forward into
  the wasm core each frame, the way the handheld take already passes poses (§2).
- What the copied OSCT engine does and the deck lacks is the epic's work, not a wall; OSCT's JS plugins cannot come along as JS (A3) (§3).
- Download: about 2 MB more than today (space-web ≈ 2–3 MB compressed beside 8th Wall's ≈ 1.6 MB); the owner takes the whole deck, preloaded – no slim reader build (§4).
- To measure first: the frame rate of tracking + deck together on the S22 and an iPhone (both on the main thread), and whether the two canvases stay
  in step (§5, §6).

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

So way A works without touching 8th Wall: the engine keeps reading the camera and drawing it on its own canvas as today; the deck only gets numbers
(pose, intrinsics, anchors) and draws on a transparent canvas on top. Way B stays the fallback if the two canvases fall out of step.

**Way B in detail (the owner 2026-12-03: "i dont mind rendering the camera video in the deck").** 8th Wall needs the camera *frames*, not the
picture on screen: it uploads each frame into its own WebGL context for tracking (`onProcessGpu`'s `cameraTexture`), and drawing it for the eye is
the optional `GlTextureRenderer`. Left out, 8th Wall still tracks; its canvas only has to exist for the context (whether hidden or 1×1 is fine: to try).
- **The load:** one more GPU copy of the camera frame per camera frame (≈ 30 / s, 720p–1080p; `copy_external_image_to_texture` from a video or
  `VideoFrame` stays on the GPU in Chrome) and one full-screen textured draw in the deck – the draw 8th Wall does today, moved. Small against the
  scene itself; it also removes a second GPU canvas from the page's compositing.
- **Sync:** the newest video frame can be one camera frame newer than the pose (≈ 33 ms swim while moving). Fix: 8th Wall gives the processed
  frame's `videoTime`; the deck keeps the last 2–3 frames (`VideoFrame`s from the stream `onCameraStatusChange` hands over – Chrome:
  `MediaStreamTrackProcessor`; Safari: `new VideoFrame(video)` in `requestVideoFrameCallback`) and draws the one that matches. Never `readPixels`
  out of 8th Wall's context (a GPU stall). Untested: that `videoTime` and the frames' timestamps share a clock.
- **What it gains:** one opaque canvas, so no alpha work at all; the post effects (bloom, grade) run over camera and scene together, so the
  owner's "none at first or a warning" is not needed on this way; the camera's grade is a deck shader (L6).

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
target – microseconds. Today `tracker.ts` holds decisions that RULES A1 puts in the core: the anchor matrix, found / lost bookkeeping, "a prepared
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
| tracker, xr8, recognition mode, prepared / grown targets | – | stays JS (the tracker is a device adapter, A5); the target set per scene stays the page's |
| ar-scene, view (the stage, the camera fit) | stage, camera, quality governor | the tracked camera + anchor root (§2) |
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
- **The shared XR core with OSCT** (XR-SHARED-CORE.md, osct#255): the reader would no longer share OSCT's engine. The owner's 2026-12-02 words already
  move the model away from OSCT's (no entries, no book index); the tracker adapter and target preparation can still be shared.
- **8th Wall's engine is pre-release** (0.1.x, "API may change before 1.0"): pin the version, keep the adapter small.
- **Dates:** the poster (#674, printed in December, out in January) runs on what exists; the deck route is not on its path unless the owner says so.

## 6 · Open

- Frame rate of space-web on the S22 (WebGL2) and on an iPhone, alone and with 8th Wall tracking beside it – the first thing to measure.
- Way A or B (§2), decided by the measurement of frame sync and of transparency on WebGL2.
- Whether a WebGPU canvas over 8th Wall's WebGL canvas lands in the same composited frame on Android Chrome and iOS Safari.
- 8th Wall under cross-origin isolation – only if the deck ever needs threads (SharedArrayBuffer); not needed today.
- Whether the poster (#674) waits for the deck route or ships on the OSCT copy first – the owner's call.

## 7 · The epic's steps (proposal, for the owner)

Each step is an issue under #1117; RULES L1: only what the first experience scene needs.

1. **The spike (#1118), on a branch, not merged:** the core's see-through stage (clear alpha 0, post off; later the core warns when a scene with
   XR nodes has post effects), space-web asks for a premultiplied canvas,
   a TS adapter that forwards 8th Wall's `reality` and the found / lost events, the deck's `frame()` from `onRender`. A test scene on the poster
   target, on the S22 and an iPhone: fps, frame sync of the two canvases, memory. **Done when:** the numbers are on #1118 and the owner has seen it.
   This answers way A or B.
2. **The tracked camera in the core:** a held view (full rotation) and a projection handed in; a target's anchor as the scene's root; found / lost as
   scene events (`target:<id>`) – headless scenario first (A7).
3. **Experience items in the scene format** (#1118's idea): target, surface, geo marker as items; a scene with one is an XR scene.
4. ~~A reader build of the deck~~ – dropped (owner 2026-12-03): the whole deck, preloaded from the chapter that links the XR page.
5. **The reader route** (`/xr/<value>`, the jump type exists): Svelte UI over the canvas (A2), the adapter from step 1, prefetch from the chapter.
6. **What the first scenes need from §3,** one gap per issue (a grade, chroma key, an unlock effect by the spores logic).
7. **The OSCT stage leaves the reader** once the poster's scene runs on the deck.

Nothing of this is built before the owner confirms.
