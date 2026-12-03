Status: answered 2026-12-03 by the owner (#1121, epic #1069, stage H, H3); his answers are section 9 and the [generators] line "#1121 answered" in decisions/creator.md. Nothing built. Replaces RENDERED-VIDEO.md (its capture and lane sections still hold and are taken in here). Read from main at 952606ad6. A point marked *(my reading)* is the agent's proposal that the answers left standing. Pictures: `draft.html?s=U10` to `U15` with U11, U11b and U11c (the Story workspace), U1 and U9 redrawn. A prototype to click through: `transforms-prototype.html`; the open questions it surfaced are section 10.

# TRANSFORMS: every representation can be made from another one, on a spore canvas

## 1. The owner's words (2026-12-03, in order)

1. *"i hope understand that generators are spores of wired together steps"*
2. *"rendered video and generated video mean something else"*
3. *"the asset for any slot anywhere just gets a button like upload or select from library. we did draw that before. behind the button is not the upload button, but a spore canvas is created. there you can wire together a workflow select the driver spores, prompt spores, etc. all types of spores we got and than also collect the assets generated on the canvas. one gets selected either automatically or manually. that one will be the asset used in our slot."*
4. *"for me both are just video files the origin should be clear by based and since a generator stays in place as wells as the rendered video of a 3d scene, there is no split. i would consider it this way, that whatever content there is the rendering step to video or a transformation process from any type of source story scene can become also a 3d scene for the rows or slices. it really again also here is a modular approach. i can inject a module or a spore canvas with rules.. lets draw this logic and refine it one final time"*
5. *"i see it like in blender, the eve renderer or a spore canvas or another one that is written with a module in rust ... we can have a built in default that renders a 3d into a video because we will need this., so in my phantasy that renderer can just be a spore itself in the canvas, with a single output that gets selected automatically and versioned, so just like a canvas designed for a generator there is version sitting on the canvas which one has to select. running any spore can rerender the slots media. spores also can take their start events from other addresses. we did establish that already."*
6. Recorded earlier the same day: *"i would love to add a module slot later for looks so we can create our own prepasses with rust modules and spores ... eventually this is were a modular real time generator can go to render scenes just like the 3d is doing now."* (decisions/creator.md, [graphics])
7. The answers to this paper's questions, the same day (section 9): *"we do not need to set a budget at this point. keep it simple."* and *"the add spore canvas from my point of view is added from within the library hierachical the same level as upload select... so can reuse the library asset selection we already got. no need to reinvent the wheel. just add weave next to the upload. select works as is. if someone selects a spore canvas that has been created earlier, it will create a clone with the name of the slot and some indication for now and it will be without the data of the canvas it was cloned from. all canvases appear in the library like modules do and rigs etc."*
8. On what ships: *"add an acceptance criteria that we need an example"*, *"working so we can click through and find the loop holes in the logic"*.
9. On the prototype, the same day: *"it can also take any other spore or nodes we got and get events from anywhere in the universe and network. i hope that is clear."* (section 7)

Words 2 and 4 read together: a rendered and a generated video **mean** something different (what made them), but they are **the same thing** (a video file, one kind, one lane). The decision line of 2026-12-03 in decisions/creator.md says so now.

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
- **A wired canvas simply runs when its start event fires**, whatever spores it holds. There is no budget setting for now (owner, 2026-12-03: *"we do not need to set a budget at this point. keep it simple."*). Cost and licence are still noted on the generation record (section 4).
- **Auto-accept** (AI-HOOKS §0) is the slot's setting: a new version at the output goes straight in. For the default canvas it is on (the owner: *"a single output that gets selected automatically"*); for a gen-AI canvas the picked take goes in, by hand or by the canvas's pick rule.

So `follow: take` on a made result reads as "wired to the base's *changed*", and is drawn as that wire on the canvas, not as a hidden setting (answer 2).

## 6. A slot: Upload and Library, and Weave inside the Library

Every slot (H6: preview = button, empty = dashed slot): a representation's slot in the Inspector, a lane's empty stretch, a shot's picture, a show row's scene, a slice. It keeps the two ways in it has (lap 3 L3, decided 2026-11-24), and gets no third button (owner, 2026-12-03; U11):

- **Upload**: a file from the machine.
- **Library**: the Library's asset selection we already have ("Pick for" and the slot, only what fits; lap 2 C12c). It is reused as it is, and selecting works as it does today. Two things are new in it:
  - **Weave** sits next to Upload, on the same level. It makes a new spore canvas for the slot: named after the slot, with the slot's source woven in (the story scene's canon, or the representation the slot is made from) and the **required output spore** placed and locked to what the slot takes (AI-HOOKS §0: MP4 for a video slot, a scene for a row). Where a built-in spore makes that output from that source, the canvas starts as the default: source, Render, output, run once, version 1 picked (U11b). The owner can swap the renderer (U12), weave further, or start from an empty weave.
  - **All spore canvases are in the Library**, like modules and rigs: among the assets, a tile kind of their own (the weave as the picture, the output spore's format in the corner; old spores.html step 9). The selection lists those whose output spore fits the slot (the core's `takes`).
- **Picking a canvas that was made earlier gives the slot a clone**, never the canvas itself (U11c). The clone is named after the slot, carries a mark that it is a clone (*"some indication for now"*: a small chip on its tab, in the Inspector and on its Library tile, with the canvas it was cloned from), and comes **without the data** of the original: the weave, its wires and settings are copied; runs, takes and versions are not. The clone's output spore is the slot's. The original keeps its runs and its own slot.
- **An example ships**: the Library holds at least one working spore canvas from the start, "Scene to video", the built-in Render canvas (a scene's blocking to a video, its output picked and versioned). A collaborator can open it, run it, and pick it for a slot, which clones it.

## 7. Where the spores come from and where they sit

The owner (2026-12-03): *"it can also take any other spore or nodes we got and get events from anywhere in the universe and network. i hope that is clear."* So:

- **Any spore.** A slot's canvas is the one Spores canvas, not a special transform canvas with a short list. Its add menu offers every kind of spore and node we have (lap 3 SPORES-FACES, lap 2 SPORES-VIEW, deck/spores): renderers and gen-AI spores, and as well modules, rig and sound spores, story spores (a chapter, a choice), listen spores, show rows, XR rules, conditions, Library sources, skills and reference spores. The list is open. The only fixed thing on the canvas is the required output spore.
- **Events from anywhere.** The ⚡ takes its start from any address in the universe and across the network: another scene, another chapter or toon, a show's row, a far deck over the relay, a MIDI or DMX input, a found XR target, a generator's run elsewhere, a story event. It is the existing inlet and its one picker (SPORES-VIEW: one inlet, one picker, the scope pills widen it); every end of an event or control wire is an address, and a far end is drawn dashed (SPORES-FACES point 6). A sound never crosses the relay ("Audio goes up, not across"): what crosses is the event that starts it, or its level as a control.
- **The same outward.** A canvas's own events (run started, succeeded, failed, a version picked) are addresses others can listen to: a show's row, another canvas, a scene's listen spore.

Within that:

1. **In a slot's canvas**: every transformation, built-in, Rust module or gen-AI.
2. **The look's module slot** (owner's thought, LOOKS §8, recorded only): a look today is one plan per look; later a look takes a Rust module with its own prepasses, wired in the Spores canvas. The Render spore draws in whatever look it is set to, so a new look gives new videos, frames and slices without a new transformation. The real-time generator the owner names is such a renderer.
3. **The rules of a canvas**: its ⚡ inlet (what starts a run, from any address), condition spores (what passes), the pick (automatic for a single output, by hand or a judge spore for takes). No budget (answer 2).

## 8. What changes

**MODEL.md**
- 2.2: "Pieces: … `video` (rendered)" reads "`video`"; a video is one kind whatever made it. Every piece's ref may be a `generator:<id>` stand-in.
- 2.4: `based` gains `made_by` (section 4); a made result follows its base by a wired start event or the mark (section 5).
- 2.6: unchanged; a pick may name any made result.

**deck/space/src/story.rs (#1082)** *(read only; for the ticket)*
- `Representation::Video`: "a rendered video on the timeline" becomes "a video on the timeline"; `ref` takes `video:<id>` and `generator:<id>`, as Sketch and Still do. Song and Script the same (question 4).
- `Based`: a new optional `made_by: Option<MadeBy>`, `struct MadeBy { canvas: String /* generator:<id> */, version: Version, run: u32, take: Option<u32> }`, `deny_unknown_fields`; the TypeScript type generated from it (RULES A6 [contract]). Refused: a `canvas` that is not a `generator:` address, a `run` or `take` of zero.
- Scene rows (#1083): the row's `based` takes the same `made_by`.

**The tickets of stage H** (what the answers change)

- **H1 #1114, the one slot and the one spore canvas.** No "one button" on the slot: the slot keeps Upload and Library, and the way to a canvas is Weave in the Library's asset selection, next to Upload. The Library gets a tile kind for spore canvases and lists every canvas, filtered by the output spore against the slot's `takes`. Picking an existing canvas clones it for the slot (the name of the slot, the clone mark, no runs, takes or versions). Every kind of piece (sketch, still, video, song, script) takes a canvas as its stand-in (`generator:<id>`). No budget setting. Its example and its prototype are in the ticket's "Done when".
- **H2 #1115, no generate panel beside the canvas.** Unchanged in aim, wider in what goes: besides the creator's Generate panel, any separate "new generator" entry on a slot has no place; Weave in the Library is the only way to a new canvas. The canvas is the one Spores canvas with its whole add menu and the one ⚡ picker (section 7), no cut-down copy for generation.
- **H3 #1121** is recut from "a rendered video from previs work" to "the built-in Render spore and the video slot's default canvas": the Render spore in the core (RENDERED-VIDEO §3: offscreen, fixed rate, deterministic, the encoder adapter), then Frame (answer 1); the default canvas (source, Render, output, auto-picked, versioned); `made_by`; the wire on the base's *changed*, and without one the mark with Run again and Keep. One kind of video, one lane. It ships the example canvas "Scene to video" in the Library. Gen-AI chains on that canvas are #1114's, not a second path. Done when: a previs stretch of story scene 25 comes back as a video on its lane and plays with the playhead; and at least one working example spore canvas is in the Library, the built-in Render canvas (a scene's blocking to a video, its output picked and versioned), that a collaborator can open, run, and pick or clone for a slot (owner, 2026-12-03: *"add an acceptance criteria that we need an example"*, *"working so we can click through and find the loop holes in the logic"*). Before the build, the clickable prototype (`transforms-prototype.html`) is walked through with the owner.

**RENDERED-VIDEO.md** kept: the capture in the core; the encoder adapter; one video lane per story scene, videos stacked by base; the video plays silent beside the song. Dropped: "generator = server adapter" (Runway and Luma are gen-AI spores inside a canvas), the split rendered against generated, "which generator first" (it is which spore a canvas uses), `seen` u64 against u32 (one type now).

**The drawn screens**
- U1: the lane is "Video", its clip "made from the blocking v4 by Render, run 7"; the empty stretch is a slot with Upload and Library, not "not rendered".
- U9: the box "Video, rendered" becomes "Video, made from the blocking on a canvas"; the arrow from the blocking to it is a canvas.
- New, all in the Story workspace: U10 the logic, U11 a slot with Upload and Library and the Library's selection with Weave next to Upload and the canvases as tiles, U11b the default render canvas that Weave makes, U11c the clone a slot gets when an earlier canvas is picked, U12 the same canvas with the renderer swapped (a Rust renderer, a gen-AI chain), U13 a start event wired from another address, U14 the result in Story with the mark, U15 a video to a scene for a show's row.
- Not drawn and gone: the creator storyboard's Generate step, Generate panel and pipeline row (decision of 2026-12-03); the module chip apart from a canvas.

## 9. The owner's answers (2026-12-03)

1. **The built-in spores.** As recommended: Render first (scene to video, #1121), then Frame (scene to a still, slices through cameras); Animatic, Scroll, Dialog and Sound when a slot needs them (RULES L1).
2. **Following the base.** As recommended: a made result follows by a wire, the canvas's ⚡ on the base's *changed*, drawn on the canvas; unwired it gets the mark with Run again and Keep. Changed: **no budget setting for now** (*"keep it simple"*). A wired canvas simply runs when its start event fires.
3. **`based.made_by`.** As recommended: canvas, version, run and take; the renderer's settings on the canvas; cost and licence on the generation record.
4. **Which slots take a canvas as stand-in.** Every kind of piece (sketch, still, video, song, script) takes `generator:<id>` until it yields. A scene is made into a row and carries `made_by` there.
5. **Rendered and generated video.** One kind of video, one lane; they differ only in the canvas that made them.

Beyond the five: no third button on the slot, Weave next to Upload inside the Library's selection, all canvases in the Library, a clone for a canvas picked again (section 6); an example ships (sections 6 and 8).

## 10. Open questions the prototype surfaced

`transforms-prototype.html` holds the logic of sections 2 to 6 as state in the page, to click through. Where the paper has no answer, the prototype shows an "open question" note at that point and decides nothing. The list:

1. **Automatic pick with several takes.** The output picks automatically and a run yields several takes. Which one: the first that passes the condition, the latest, none until a hand picks, or a judge spore?
2. **A run asked for while one is running** (by hand or by a start event; a MIDI note or a clock can ask many times a second). Drop it, queue one, or cancel and start again?
3. **A wire loop.** Canvas A's result starts canvas B, and B's starts A (or a canvas listens to its own "run succeeded"). Refuse the wire that closes the loop, run each canvas once per chain, or let it run?
4. **Deleting a version a slot holds.** Refuse, fall to the newest that remains, or leave the slot with its canvas and no result?
5. **Deleting a canvas a slot holds.** Refuse while held, keep the picked result as a plain file (its `made_by` then names a canvas that is gone), or empty the slot? Its clones' "clone of" then points at nothing.
6. **The original changes after cloning.** Does the clone hear of it (a mark, as for a base), or are the two apart for good?
7. **One canvas, two slots.** A pick always clones, so no canvas is in two slots. Then picking a slot's own former canvas clones it once more, and two canvases carry the same name. Take it back instead? How are equal names told apart?
8. **Keep and `seen`.** Keep moves `seen` up. After that `based` no longer says which version the result was really made from. One field or two (made from, reviewed up to)?
9. **A clone's source.** The prototype points the clone's source spore at the new slot's source. Fit is checked by the output spore only: when the weave cannot take that source (a Render spore, a still as source), is the pick refused like a misfit, or cloned with a broken wire to mend?
10. **A clone's start wire.** Does a clone keep the original's ⚡? It is part of the weave, but it lets a fresh clone run by itself on the next event.
11. **A canvas left in no slot** when its slot is emptied or takes something else. Kept in the Library, deleted with the change, or offered for deletion?
12. **The shipped example.** What does it run on while it is in no slot (a sample scene of its own, or one the collaborator names)? Can a collaborator edit or delete it, or only run and clone it?
13. **Wired, but picked by hand.** The event runs the canvas, nothing is picked, the slot keeps the old result. Does it show the base's mark, a mark that newer results wait, or nothing?
14. **A take that failed its condition.** Can it still be picked by hand?
15. **Results as assets.** Are a canvas's versions and takes Library assets that another slot can pick as files, or do they live only on their canvas?
16. **A slot made from another slot** (row 04's scene from the video slot's result). When the slot upstream is emptied or takes an uploaded file, is the result downstream stale, orphaned or untouched, and what is the source's version then?
17. **Misfits in the selection.** The drawn selection lists only what fits (lap 2 C12c), so a misfit is never seen and never refused with a sentence. Hidden, or shown dimmed with the sentence?
18. **Any spore on the canvas.** What does a wire mean that the receiving spore has no inlet for (a module's sound into Render, a rig's pose into a prompt)? Refused at the port by the Interface, or carried and ignored?
19. **A far start event while the relay is down.** Lost, or delivered when the relay is back (every one, or only the latest)? And the canvas then runs on a base that may have moved on.
20. **Listening to another toon.** Who may wire a canvas to another toon's events: any member, or only where that toon offers the event? Does the other toon see who listens?
21. **A paid spore started from the network.** With no budget, an event from a far deck, another toon or an XR reader starts a paid gen-AI run as often as it fires. Fine without a cap, or does a start from outside need a confirmation or a limit?
22. **A canvas's own events.** Does a run refused before it starts (a broken weave, an empty source) fire "failed"? "A version picked" and the slot's "changed" are two addresses for one moment: both, or one?

Also seen while drawing: lap 3 L1 made Upload a quiet icon at the end of Find; U11 draws Upload and Weave as two buttons with words, so that Weave can be read. Icon or word is the owner's call.
