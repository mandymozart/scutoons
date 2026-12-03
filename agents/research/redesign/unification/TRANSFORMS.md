Status 2026-12-03: on paper for the owner (#1121, epic #1069, stage H, H3). Nothing built, nothing decided beyond the owner's words quoted below. Replaces RENDERED-VIDEO.md (its capture and lane sections still hold and are taken in here). Read from main at 952606ad6. Every point marked *(my reading)* is the agent's proposal. Pictures: `draft.html?s=U10` to `U15` (the Story workspace), U1 and U9 redrawn. Questions at the end.

# TRANSFORMS: every representation can be made from another one, on a spore canvas

## 1. The owner's words (2026-12-03, in order)

1. *"i hope understand that generators are spores of wired together steps"*
2. *"rendered video and generated video mean something else"*
3. *"the asset for any slot anywhere just gets a button like upload or select from library. we did draw that before. behind the button is not the upload button, but a spore canvas is created. there you can wire together a workflow select the driver spores, prompt spores, etc. all types of spores we got and than also collect the assets generated on the canvas. one gets selected either automatically or manually. that one will be the asset used in our slot."*
4. *"for me both are just video files the origin should be clear by based and since a generator stays in place as wells as the rendered video of a 3d scene, there is no split. i would consider it this way, that whatever content there is the rendering step to video or a transformation process from any type of source story scene can become also a 3d scene for the rows or slices. it really again also here is a modular approach. i can inject a module or a spore canvas with rules.. lets draw this logic and refine it one final time"*
5. *"i see it like in blender, the eve renderer or a spore canvas or another one that is written with a module in rust ... we can have a built in default that renders a 3d into a video because we will need this., so in my phantasy that renderer can just be a spore itself in the canvas, with a single output that gets selected automatically and versioned, so just like a canvas designed for a generator there is version sitting on the canvas which one has to select. running any spore can rerender the slots media. spores also can take their start events from other addresses. we did establish that already."*
6. Recorded earlier the same day: *"i would love to add a module slot later for looks so we can create our own prepasses with rust modules and spores ... eventually this is were a modular real time generator can go to render scenes just like the 3d is doing now."* (decisions/creator.md, [graphics])

Words 2 and 4 read together: a rendered and a generated video **mean** something different (what made them), but they are **the same thing** (a video file, one kind, one lane). The decision line of 2026-12-03 in decisions/creator.md ("two different things") needs that half sentence added; this paper does not write decisions.

## 2. The one logic

A story scene has representations (MODEL.md 2.2). **Any representation can be made from another one of the same story scene, and the only way to make one is a spore canvas** (a spore generator, AI-HOOKS §0): a weave that starts from the source, ends in the required output spore, and yields versions.

- **A renderer is a spore**, as Blender offers Eevee or Cycles as the render engine of the same scene. Three sorts sit on the same place in a canvas:
  - **the built-in Render spore** (shipped, because we need it): a scene in a look, through the shots' cameras, a stretch, to an MP4;
  - **another renderer written as a Rust module** (the owner's module slot for looks: own prepasses, later a real-time generator), a spore like the built-in one;
  - **a gen-AI chain**: prompt, skills and reference spores into an image, video or 3D spore, with condition spores.
- **The default canvas** for a slot that a renderer can fill is the built-in one: the source, one Render spore, one output. Its output is **picked automatically** and **versioned**: each run is a version on the canvas, exactly as a generator's runs and takes are (AI-HOOKS §0: runs stay on the canvas until deleted). A gen-AI canvas yields several takes per run, and one is picked by hand or by its rules.
- **Running any spore re-renders the slot's media**: a run of the canvas (from any spore in it) gives a new version at the output, and the slot takes it (auto-accept) or holds it as a candidate.
- **A canvas's start event comes from any address** through the ⚡ inlet and its picker (lap2/SPORES-VIEW: the same inlet on a show's row, a listen spore, a generator's run, an XR rule; SPORES-FACES point 6: every end of an event wire is an address). The base's *changed*, a show row, a publish, a night run: each can start it.
- **What comes out is an ordinary representation of its kind**: a video is a video, a scene is a scene. Where it came from is told by its `based`: on what, which version, made by which canvas, which run and version. The canvas **stays in place** as the slot's stand-in, so the result is made again when its base moves on. No "rendered video" type, no "generated video" type, no second lane, no generate panel.

The direction is free: a scene becomes a video, a still becomes a video, a video becomes a scene for a show's rows, a scene becomes a webtoon scene's slices, a script becomes a blocking. Whatever is made can serve any storyfront through a pick (MODEL.md 2.6).

## 3. The kinds and the canvases that make them

The kinds as built in deck/space/src/story.rs (`Representation`): script, song, sketch, still, video, scene, webtoon. **Blocking, previs and detail are not kinds**: they are the three looks of a scene (LOOKS.md), a setting of the renderer spore. A "3D scene for the rows" is a scene (kind `scene`), picked by a show with a look. *(my reading of the brief's list against the types)*

| Made | from | the default canvas (built-in spores, output picked automatically) | other canvases (examples) |
|---|---|---|---|
| **video** | a scene | **Render**: the scene in a look, a stretch, the shots' cameras, frame by frame, to MP4 (RENDERED-VIDEO §3) | Render, then a video-to-video spore (Runway `aleph2`, Luma `video_edit`, Wan VACE on own GPU) with a prompt; or a Rust renderer spore in place of Render |
| | a still, a sketch | **Animatic**: the pictures held for their shots' lengths | an image-to-video spore (`gen4_turbo`, ray) with a prompt spore |
| | a webtoon scene | **Scroll**: the slices as the reader scrolls them | the same, restyled |
| **scene** | a video | | pose and camera solve spores: figures' keys and the camera's move from the frames, into a scene for a show's row (U14) |
| | a script | | a text spore reading the script scene, placing holders, a set, cameras (a blocking) |
| | a still | | image-to-3D for a set or an item (AI-HOOKS's GLB example) |
| | another scene | not a canvas: **based on** (MODEL.md 2.4, #1083), overwrites over the base, nothing is made | |
| **still**, **sketch** | a scene | **Frame**: one frame through a shot's camera in a look | Frame, then image-to-image with reference spores (Qwen-Image-Edit local, Luma) |
| | a video | **Frame** at a time | |
| **webtoon** (slices) | a scene | **Slices**: a frame per slice through its camera (#1111's `from: { rep, camera }`) | Slices, then image-to-image per slice |
| **script** | a webtoon scene | **Dialog**: the slices' dialog boxes as text | a text spore describing a still or a video |
| **song** | a video | **Sound**: the video's audio | a music spore (prompt, tempo from the timing) |

The built-in spores are few and ours (Render, Frame, Animatic, Slices, Scroll, Dialog, Sound) *(my reading of which ones; Render is the one the owner names)*. A Rust module is one more spore of the same sort. The gen-AI spores are open (*"all types of spores we got"*).

## 4. What `based` records for a made result

`based` gains one field, `made_by` *(my reading; the shape is #1082's to fix)*:

```
based: { on: "story-25-blocking", seen: 4,
         made_by: { canvas: "generator:story-25-render", version: 1, run: 7 },
         follow: { ... } }

based: { on: "story-25-still", seen: 2,
         made_by: { canvas: "generator:cat-pope-walk", version: 3, run: 3, take: 2 },
         follow: { ... } }
```

- `on`: the representation the canvas starts from, the source the slot wove in. Other inputs of the canvas (a character's sheet, a skills text) are recorded on its run, not followed.
- `seen`: the base's version when the run started (a scene row's version, a piece's Library version; `Version`, u32, story.rs).
- `made_by`: the canvas (its `generator:` address and its own version, since the weave is versioned), the **run**, and the **take** where a run yields several. A single-output canvas has no take: run and version are one.
- The renderer spore's settings (look, stretch, size, fps, cameras) live on the canvas, versioned with it, not on `based`.
- Not on `based`: cost, model, licence ([ai-license], RULES G3: noted, never blocking), the prompt as sent. They stay on the generation record with its `from` (AI-HOOKS §3), stored once.
- No `made_by`: drawn, written or uploaded by a person, or a scene based on a scene (2.4).
- A scene made by a canvas carries `made_by` in its row's `based` (#1083), where a scene's "based on" lives (MODEL.md section 8, answer 4).

## 5. When the base moves on

Two ways, the same result: a new version at the canvas's output.

- **Wired**: the canvas's ⚡ inlet listens to the base's *changed* (or any address: a show row's GO, a publish, a night run). The base moves, the canvas runs, the output gets a new version, the slot takes it if it is auto-accept. Nothing to review; `seen` moves with the run.
- **Not wired** (the default): the result is marked on its lane and in the Inspector, "made from the blocking v4, it is at v6", with **Run again** (the canvas, same weave) and **Keep** (`seen` moves up). This is `follow` on ask. *never*: no mark.
- **A paid run never starts by itself** unless the owner says so: a canvas holding a paid gen-AI spore runs from a wired event only when its rules carry a budget the owner set. The built-in Render spore costs nothing but machine time and may run from a wired event freely *(my reading)*.
- **Auto-accept** (AI-HOOKS §0) is the slot's setting: a new version at the output goes straight in. For the default canvas it is on (the owner: *"a single output that gets selected automatically"*); for a gen-AI canvas the picked take goes in, by hand or by the canvas's pick rule.

So `follow: take` on a made result reads as "wired to the base's *changed*", and is drawn as that wire on the canvas, not as a hidden setting *(my reading; question 2)*.

## 6. A slot's one button

Every slot (H6: preview = button, empty = dashed slot): a representation's slot in the Inspector, a lane's empty stretch, a shot's picture, a show row's scene, a slice. It gets the buttons the owner names (U11):

- **Upload**: a file from the machine.
- **Library**: an asset or a spore generator fitting the slot's output (the core's `takes`; a misfit is greyed with its sentence, spores.html step 1). A generator picked is the stand-in until it yields.
- **New spore canvas** (the one button): a canvas is created and opens with the slot's source already woven in (the story scene's canon, or the representation next to the button) and the **required output spore** placed and locked to what the slot takes (MP4 for a video slot, a scene for a row). Where a built-in spore makes that output from that source, the canvas starts as the default: source, Render, output, run once, version 1 picked. The owner can swap the renderer (U12), weave further, or start from an empty weave.

## 7. Where the spores come from and where they sit

1. **In a slot's canvas**: every transformation, built-in, Rust module or gen-AI.
2. **The look's module slot** (owner's thought, LOOKS §8, recorded only): a look today is one plan per look; later a look takes a Rust module with its own prepasses, wired in the Spores canvas. The Render spore draws in whatever look it is set to, so a new look gives new videos, frames and slices without a new transformation. The real-time generator the owner names is such a renderer.
3. **The rules of a canvas**: its ⚡ inlet (what starts a run, from any address), condition spores (what passes), the pick (automatic for a single output, by hand or a judge spore for takes), the budget.

## 8. What changes

**MODEL.md**
- 2.2: "Pieces: … `video` (rendered)" reads "`video`"; a video is one kind whatever made it. Every piece's ref may be a `generator:<id>` stand-in.
- 2.4: `based` gains `made_by` (section 4); a made result follows its base by a wired start event or the mark (section 5).
- 2.6: unchanged; a pick may name any made result.

**deck/space/src/story.rs (#1082)** *(read only; for the ticket)*
- `Representation::Video`: "a rendered video on the timeline" becomes "a video on the timeline"; `ref` takes `video:<id>` and `generator:<id>`, as Sketch and Still do. Song and Script the same (question 4).
- `Based`: a new optional `made_by: Option<MadeBy>`, `struct MadeBy { canvas: String /* generator:<id> */, version: Version, run: u32, take: Option<u32> }`, `deny_unknown_fields`; the TypeScript type generated from it (RULES A6 [contract]). Refused: a `canvas` that is not a `generator:` address, a `run` or `take` of zero.
- Scene rows (#1083): the row's `based` takes the same `made_by`.

**#1121** is recut from "a rendered video from previs work" to "the built-in Render spore and the video slot's default canvas": the Render spore in the core (RENDERED-VIDEO §3: offscreen, fixed rate, deterministic, the encoder adapter), the default canvas (source, Render, output, auto-picked, versioned), `made_by`, the mark with Run again and Keep. Gen-AI chains on that canvas are #1114's, not a second path. Done when unchanged: a previs stretch of story scene 25 comes back as a video on its lane and plays with the playhead.

**RENDERED-VIDEO.md** kept: the capture in the core; the encoder adapter; one video lane per story scene, videos stacked by base; the video plays silent beside the song. Dropped: "generator = server adapter" (Runway and Luma are gen-AI spores inside a canvas), the split rendered against generated, "which generator first" (it is which spore a canvas uses), `seen` u64 against u32 (one type now).

**The drawn screens**
- U1: the lane is "Video", its clip "made from the blocking v4 by Render, run 7"; the empty stretch is a slot with its button, not "not rendered".
- U9: the box "Video, rendered" becomes "Video, made from the blocking on a canvas"; the arrow from the blocking to it is a canvas.
- New, all in the Story workspace: U10 the logic, U11 a slot's one button opening the default render canvas, U12 the same canvas with the renderer swapped (a Rust renderer, a gen-AI chain), U13 a start event wired from another address, U14 the result in Story with the mark, U15 a video to a scene for a show's row.
- Not drawn and gone: the creator storyboard's Generate step, Generate panel and pipeline row (decision of 2026-12-03); the module chip apart from a canvas.

## 9. Questions for the owner

1. **The built-in spores.** Recommended: Render first (scene to video, #1121), then Frame (scene to a still, slices through cameras); Animatic, Scroll, Dialog and Sound when a slot needs them (RULES L1). Other way: Render only, everything else a gen-AI chain.
2. **Following the base.** Recommended: a made result follows by a wire, the canvas's ⚡ on the base's *changed*, drawn on the canvas; unwired it gets the mark with Run again and Keep. The built-in Render may run from a wire freely; a canvas with a paid spore only with a budget you set on it. Other way: a `follow: take` setting that starts runs without a wire on the canvas.
3. **`based.made_by`** as canvas, version, run and take, the renderer's settings on the canvas, cost and licence on the generation record? Recommended: yes. Other way: no `made_by`, the origin only through the generation record's `from`.
4. **Which slots take a canvas as stand-in.** Recommended: every piece kind (sketch, still, video, song, script) takes `generator:<id>` until it yields; a scene does not, it is made into a row and carries `made_by` there. Other way: video only, as #1121 asked.
5. **Rendered and generated video.** Recommended: one kind and one lane; they differ only in the canvas that made them (the built-in Render, a Rust renderer, a gen-AI chain), shown on the clip and in the Inspector; the decision line of 2026-12-03 gets that half sentence. Other way: two kinds, two lanes, as the decision line reads now.
