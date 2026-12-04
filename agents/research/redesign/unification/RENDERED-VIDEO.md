Status 2026-12-03: superseded by TRANSFORMS.md (the owner's words of 2026-12-03: one video kind, origin told by `based`, a spore canvas makes it, a renderer is a spore); its capture and lane sections are taken in there. Was: on paper for the owner (#1121, epic #1069, stage H, H3). Nothing built, nothing decided. Read from the code at da96676e7 and feature/1069-line2 at 13b757311. Every point marked *(my reading)* is the agent's proposal. Questions at the end.

# RENDERED VIDEO: previs work captured, sent to a generator, kept as a representation

The owner, 2026-12-02: *"i am missing a rendered video lane, because that is ultimately also a goal like an audio file, we can capture any previs work to a generator and get a video sequence from any of the other canonical media"* (decisions/creator.md:34). #1121 names three things to settle before code: which generator, what the capture hands it, and one video lane per story scene or per storyfront. This page adds a fourth: where external gen-AI tools hook in.

## 1. What exists today

**The video representation is stored already.** `Representation::Video` in deck/space/src/story.rs:95-106: an id, `ref` (a Library address, the comment says `video:<id>` only), `at` (its place on the timeline in seconds) and `based` (`on`, `seen`, `follow`, story.rs:126-165). Sketch and still also take `generator:<id>` as their ref (story.rs:78-93); the video does not. A pick can name a video like any representation; `look` is only for scenes (story.rs:171-191).

**The lane is drawn** on line 2 (#1119, feature/1069-line2): `Media::Video { aspect, frames }` and `MediaLane` with `frame_at(playhead)` in deck/kit/src/editor/timeline/media.rs:15-65, a dashed "Not rendered" gap (media.rs:4, 242-250), fed in the creator by deck-media's own player from a HAP fixture (deck/spores-web/src/timeline_media.rs). U1 draws one Video lane under the shots: "previs render, take 2, from the blocking, by a generator" and a "not rendered" gap (screens.js:91); U9 lists "Video (rendered), previs render, by a generator" among the representations (screens.js:497).

**Generators built, on the server** (keys server-side, decisions/story.md:28; the registry server/src/Domain/Storyboard/Generators/GeneratorRegistry.php:41-48):
- `runway` (Runway.php): `gen4_turbo` and `gen4.5` image to video, 2 to 10 s from one still (Runway.php:45-48); `aleph2` video to video: a control video up to 30 s restyled by the prompt, a still as keyframe at 0 (Runway.php:9-11, 49, 98). 28 credits a second, at least 56 (GENERATORS.md:137).
- `luma-image` (LumaImage.php:46-52): images only, uni-1.
- `gemini-image`: listed, not startable.
- The budget gate (GenerationBudget.php: one admin amount in euro, a hard cut), the ledger `storyboard_generations` with `kind` image or video, one row per generation of a **shot** (Generations.php:12-25).

**Generators on the member's own machine:** `generate_local` through the MCP, ComfyUI with Qwen-Image-Edit, **stills only** (tools/mcp/src/comfy-local.ts:1-6, 33-35). ComfyUI on RunPod is a stub (STUDIO-IN-CREATOR.md:108).

**Researched, not built** (GENERATORS.md §5, 2026-10-19): Luma ray-3.2 `video_edit`, a source up to 18 s with depth, normals, pose and trajectory controls (GENERATORS.md:139; the key `LUMA_AGENTS_API_KEY` in .env.example:102-104); open video models with control by construction on our own GPU, Wan VACE or Fun-Control and LTX through ComfyUI on RunPod (GENERATORS.md:144). The owner's earlier wish for RunPod self-hosting: #347.

**A capture today is a TypeScript twin:** the creator renders a handheld take to WebM in real time with the browser's MediaRecorder through the three.js Sin City pass (creator/src/lib/storyboard/render-take.ts:1-6) and books it as a video generation, `generator: 'handheld-render'`, `mode: 'beauty'` (creator/src/lib/editor/storyboard-takes.ts:8, 84-100). The ledger already knows the passes grey, beauty, depth, normals (shared/content/src/storyboard/generations.ts:12). This goes with stage F.

**The core can draw a stage without a window, one frame at a time:**
- deck-space's `Stage::frame` takes the time from a `Tick`, not a wall clock (deck/space/src/stage.rs:80, 761);
- deck-space's example ui-frames draws offscreen through wgpu, one PNG a frame (deck/space/examples/ui-frames.rs:1-4, 108-124);
- deck-native saves the last frame of a `--frames N` run (deck/native/src/render.rs:186-232, main.rs:103);
- the deck editor reads a still of its stage back (deck/editor/src/stage.rs:948-956, 963-985).

**What it cannot do yet:**
- The headless host has no GPU ("No GPU, no loader", deck/headless/src/stage.rs:1-4).
- The core decodes but does not encode video: deck/media is demux, AV1 by rav1d and HAP (deck/media/src/lib.rs:1-8).
- In the browser the software backend plays HAP only (lib.rs:6-8, #326).
- Derivatives come with the asset manifest and the server's media job, #325, open (deck/media/src/choose.rs:1-4).

## 2. Question one: which generator

Three ways, all usable under [ai-license] (RULES G3: note the licence on the record, don't block on it):

| | takes a captured video | built | cost | control |
|---|---|---|---|---|
| Runway `aleph2` | yes, up to 30 s, a still as keyframe at 0 | yes, server | 1.40 USD per 5 s | the frames only |
| Luma ray-3.2 `video_edit` | yes, up to 18 s | no (an adapter, GENERATORS §6 step 4) | 1.08 per 5 s at 720p, 0.54 at 360p | depth, normals, pose, trajectory, strength |
| Own GPU: ComfyUI with Wan VACE / Fun-Control or LTX | yes, any length the GPU holds | no (local is stills only; RunPod a stub) | GPU seconds; free on a local card | depth and pose videos by construction, own LoRAs |

The image-to-video models (gen4_turbo, ray-3.2 `video`) take a still, not a capture: they ignore the previs motion. They fit a story scene whose only representation is a still, not this ticket.

*(my reading)* Runway `aleph2` first, because it is the one generator that is built and takes a capture; it reaches #1121's "done when" without a new adapter. Second the own GPU on RunPod (the owner's "own GPU first", AI-HOOKS.md:163, and the open models carry no service's limits), when the depth pass exists (section 3). Luma `video_edit` third, as a second opinion on the same capture. The owner's RTX 2070 takes about 10 minutes for one still (GENERATORS.md §5); a local video model is not realistic on it, so "own GPU" means RunPod here.

## 3. Question two: what the capture hands the generator

**What a capture is** *(my reading)*: a stretch (from, to) of one scene representation, drawn in a look (blocking, previs or detail, LOOKS.md), through the cameras its shots name, frame by frame at a fixed rate. It is not recorded in real time: the core steps the clock by 1 / fps and draws each frame offscreen. A slow machine takes longer but gets the same frames, so the same stretch always gives the same video (golden-testable, RULES A4).

| What | Sent | Why |
|---|---|---|
| The frames in the look (beauty) | yes, as the control video | every capture-taking generator reads it |
| A still as keyframe at 0 (an accepted still of the story scene, or the first frame) | yes, ticked | aleph2 takes it; it sets the look the generator aims for |
| The prompt: the script scene's text, the shots' action and prompt fields, Kanon texts as skills spores | yes, ticked by the person | nothing leaves that isn't ticked (AI-HOOKS.md §4) |
| Character references | where the model takes them | aleph2 does not; Wan / Luma do |
| Depth, normals, object id | not now | the prepass is not built: the owner chose grey clay for blocking and dropped the ink pass (LOOKS.md §8). Built when the own-GPU path needs it (RULES L1, L5) |
| The camera's keys | no, recorded | no service takes camera keys as data; the frames carry the move. Kept on the record for "render again" |
| The song | no, recorded | none of the three takes audio. The video comes back silent and plays beside the song lane, so sound and picture stay together on the timeline (RULES A10 [audiovisual]) |
| The time range, fps, size, look, the scene's version | no, recorded | provenance, and what "based on" checks (section 4) |

**Where a capture is made** *(my reading)*: one function in deck-space, the core (RULES A1), that takes a scene, a look, the cameras over time (from the shots and the DOP's moves, deck/space/src/space/dop) and the stretch, and gives frames. Its hosts:
- the native deck editor first: offscreen wgpu as in ui-frames;
- the creator's wasm editor later;
- the headless host as a scenario step for tests only, with a software adapter, which it lacks today.

The time comes from the sequence core's cursor (C2, #1089), so a capture of a stretch reads the same timeline the animatic plays (#1099).

**Encoding and storage** *(my reading)*: the generators want an MP4. The core has no encoder. An encoder adapter on the capturing machine (a platform crate, as deck/media/hw is for decoding) writes an H.264 MP4. It is stored as the generators' files are today: on the member's machine or in the shared work storage (Generations.php:14-16), booked as a generation of kind video, generator `deck-capture`, mode the look. It replaces `handheld-render` (render-take.ts), a twin to retire (RULES A6).

**Generator limits cut the stretch:** aleph2 takes 30 s, Luma 18 s. *(my reading)* A capture is cut at the camera cuts, one generation per shot, because a generator restyles one camera move better than a cut. Each returned clip lies on the lane at its shot's time.

## 4. Question three: one lane or one per storyfront, and the video as a representation

**One video lane per story scene** *(my reading)*. A rendered video is a representation of the story scene (round 2, line 1), not of a storyfront. A storyfront picks it like any other: a show's row can pick the video, the webtoon can't use it yet (a slice showing another representation is #1111's later `from` field, MODEL.md 2.7). A video made from a show's detail scene is still the story scene's video, based on that scene; a second lane per storyfront would be a second place for the same thing. Where two accepted videos cover the same time (one from the blocking, one from the show's scene), they stack as rows of the one lane, each labelled by its base, as the kit's lane already draws two rows (media.rs:5).

**The returned video, stored** *(my reading)*:

```
{ id: "story-25-video-1", kind: "video", ref: "video:<id>", at: 12.0,
  based: { on: "story-25-blocking", seen: 7, follow: { ... every kind "ask" } } }
```

- `ref`: the accepted run as a Library `video:` asset, a new version of the slot (AI-HOOKS.md §3). Before a run is accepted the slot may hold `generator:<id>` as a stand-in, as sketch and still may (decisions/creator.md:141-143); the video's ref then needs the same allowance as story.rs:80-92.
- `at`: the shot's start on the timeline.
- `based.on`: the scene representation that was captured. `seen`: that scene row's version at the capture (scene versions, deck/space/src/scene_based.rs:26). Note that `seen` is `u64` in story.rs:134 and `u32` in scene_based.rs:26.
- The look, the stretch, the cameras, the keyframe, the prompt, the generator, model, cost and licence: on the generation record, with `from` (AI-HOOKS.md §3). Not on the representation, so it is stored once.

**Following the base:**
- When the scene moves past `seen`, the video is marked on its lane: "captured at v7, the blocking is at v9". The person picks Render again (the canvas opens with the same chain and the same stretch) or Keep (`seen` moves up).
- *(my reading)* For a video, `follow` is only ask or never. Take would mean a paid render starting by itself. A slot marked auto-accept (decisions/creator.md:142) takes a finished run in, but nothing starts a run but a person or a driver they set.

**Playing it:** the lane plays the clip with the playhead through deck-media's player (timeline_media.rs, RULES A5 [own-video]). A generator's MP4 is H.264. The native editor decodes it in hardware (deck/media/hw). The creator's wasm player takes HAP only until #326. So the creator needs a HAP or AV1 derivative from the server's media job, #325.

## 5. Where external gen-AI tools hook in (for the conference)

A hook sits where something is missing, never in an "AI" menu (AI-HOOKS.md §2). On the Story workspace:

1. **The lane's "Not rendered" gap** (U1): pressing it opens the Spores canvas of #1114, with a capture spore (the picked scene, its look, the stretch) and the required output spore, an MP4 video, already woven in. The external generator is a spore between them: Runway, Luma, ComfyUI local or on RunPod.
2. **A video representation's slot** in the Inspector: an asset, an upload, or a generator from the Library as a stand-in until it yields (decisions/creator.md:121).
3. **The mark of a stale video:** Render again reopens the same chain.
4. **The member's own Claude through the MCP** (RULES G2 [mcp-byo-ai]): `list_generators`, `start_generation`, `record_generation` exist for the storyboard (agents/MCP.md:267-275); a `capture` tool would let it start a capture and a render, and it saves a draft the member accepts.
5. **Later, inside the core:** the owner's thought of a module slot for looks with own prepasses, "where a modular real time generator can go" (decisions/creator.md:9, LOOKS.md §8). A generator that renders the scene in real time would make the capture and the round trip unnecessary. Recorded only.

Every design drawn for #1121 marks these five places.

## 6. Questions for the owner

1. **The first generator.** Recommended: Runway `aleph2`, built and taking a capture; then the own GPU on RunPod (Wan / LTX through ComfyUI); Luma `video_edit` as a second opinion. Other way: own GPU first, free and open, but nothing of it is built.
2. **Where a capture is made.** Recommended: one function in the core, offscreen at a fixed frame rate, hosted first by the native deck editor, the creator's wasm later, the headless host for tests. Other way: real-time recording in the creator as render-take.ts does, a TypeScript twin (RULES A6).
3. **What is sent.** Recommended: the frames in the pick's look (previs by default), a still as keyframe at 0, a prompt from the script and the shots, each ticked. The camera keys, the song and the stretch are recorded, not sent. No depth pass until the own-GPU path needs it. Other way: build the depth and normal passes now, for Luma's and Wan's controls.
4. **Encoding.** Recommended: an encoder adapter on the capturing machine writes the MP4; the server only stores it and makes derivatives (#325). Other way: the capture uploads frames and the server's media job encodes them, so no encoder on decks but heavy uploads.
5. **Length.** Recommended: a capture is cut at camera cuts, one generation per shot, each clip at its shot's time. Other way: one capture per stretch, refused above the generator's limit.
6. **The lane.** Recommended: one video lane per story scene; storyfronts pick videos like any representation; overlapping videos stack as rows labelled by their base. Other way: a video lane per storyfront.
7. **A video following its base.** Recommended: `based` on the captured scene with `seen` its version; when the scene moves on, a mark with Render again or Keep; `follow` only ask or never, so no paid render starts by itself. Other way: take allowed, a render starts on a change, behind the budget.
8. **A generator as a stand-in on the video.** Recommended: the video's `ref` also takes `generator:<id>`, as sketch and still do (a one-line change to #1082's type). Other way: the video exists only once a run is accepted.
9. **The video's own sound.** Recommended: ignored, the video plays silent and the song lane is the sound. Other way: keep it as a second audio lane.

## 7. How #1121 is cut once answered (sketch)

Needs first stay #1114, #1099, #1119; add #325 (derivatives) for playing in the creator. Each ticket names its line (LINES.md).

- **H3-1, the capture in the core** (line 1, M): deck-space's capture function (scene, look, cameras over time from the sequence cursor, stretch, fps, size) giving frames; a headless scenario with a software adapter (frame count, the times, the first frame against a golden); the native editor as the first host. Acceptance as RULES A7, twins introduced: none.
- **H3-2, the encoder and the record** (line 1, M): the encoder adapter to MP4; the capture booked as a generation (`deck-capture`, mode the look, the stretch, the scene's version); the ledger widened from a shot to a representation (AI-HOOKS.md §3); `handheld-render` marked for removal with stage F.
- **H3-3, the generator spore** (line 2 with a small server part, M): Runway `aleph2` as a spore on #1114's canvas, the capture spore in, the MP4 output spore out, behind the budget gate; the "Not rendered" gap opens it.
- **H3-4, the video as a representation** (line 1 types, line 2 lane, M): the accepted run into the Library as `video:`, a video representation with `at` and `based` / `seen`; the stale mark with Render again and Keep; the lane plays it with the playhead. Done when: a previs stretch of story scene 25 comes back and plays.
- **Later, own tickets:** the own-GPU spore (ComfyUI with Wan or LTX on RunPod) with the depth pass; Luma `video_edit`; the creator's wasm capture; the MCP's capture tool.
