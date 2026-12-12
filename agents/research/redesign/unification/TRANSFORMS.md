Status: answered 2026-12-03 by the owner in three rounds (#1121, epic #1069, stage H, H3): the paper's five questions, then the prototype's 22, then the canvas itself (any spore, typed pores, the start event as a spore, versions on the canvas). His words are in section 1, on #1121 and in the [generators] lines of decisions/creator.md. Nothing built. Replaces RENDERED-VIDEO.md (its capture and lane sections still hold). A point marked *(my reading)* is the agent's proposal; section 6a (instance and clone) and the two fields of section 4 are recommendations still to be confirmed. Pictures: `draft.html?s=U10` to `U15` with U11, U11b, U11c. To click through: `transforms-prototype.html`. Still open: section 10. 2026-12-07 (#1175): sections 2, 6 and 6a changed as MASTERS.md §6 lists — in section 2, wildcard spores, optional inputs and a run for one part are added; in section 6, canvases in the Library are grouped by bundle and a new slot starts with its bundle's master; in 6a, "Clone it first" is gone, an instance's own gains its values and overwrites, and "clone" reads "copy" on screen.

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
10. On the prototype's questions 1 to 22 (the words by number are on #1121; applied in sections 4 to 7, listed in section 9).
11. On the start event: *"the event start is a node just as any other.... look at osct again how events are added to the canvas. and add is a right click context. as in osct. there it works beuatolful"*
12. On pores: *"the spores can define their pores as modules and rigs can define their ports. is the same thing. only those of the same type can be connected. please review oscts our our canvases. its is the same thing. just used a a different context. all canvases have access to the same thins across the universe and network."*
13. On versions and runs: *"the generated versions appear on the canvas, and can also be moved anywhere. and can also be grouped. when we designed this we already made that assumption. run commands stay in the event spores. so i can click a play button in what ever event spore there is."*

Words 2 and 4 read together: a rendered and a generated video **mean** something different (what made them), but they are **the same thing** (a video file, one kind, one lane). The decision line of 2026-12-03 in decisions/creator.md says so now.

## 2. The one logic

A story scene has representations (MODEL.md 2.2). **Any representation can be made from another one of the same story scene, and the only way to make one is a spore canvas** (a spore generator, AI-HOOKS §0): a weave that starts from the source, ends in the required output spore, and yields versions.

- **A renderer is a spore**, as Blender offers Eevee or Cycles as the render engine of the same scene. Three sorts sit on the same place in a canvas:
  - **the built-in Render spore** (shipped, because we need it): a scene in a look, through the shots' cameras, a stretch, to an MP4;
  - **another renderer written as a Rust module** (the owner's module slot for looks: own prepasses, later a real-time generator), a spore like the built-in one;
  - **a gen-AI chain**: prompt, skills and reference spores into an image, video or 3D spore, with condition spores.
- **The default canvas** for a slot that a renderer can fill is the built-in one: the source, one Render spore, one output. Between them sit the pick spore and a "by hand" event spore wired to Render's start. Its output is **picked automatically** (the pick spore's default, the latest) and **versioned**: each run is a version on the canvas, exactly as a generator's runs and takes are (AI-HOOKS §0: runs stay on the canvas until deleted). A gen-AI canvas yields several takes per run, and the pick spore says which.
- **Running any spore re-renders the slot's media**: a run of the canvas (from any spore in it) gives a new version on the canvas, and the slot holds whichever one the pick spore points at.
- **A run starts at an event spore, and nowhere else.** A start event is a spore on the canvas like any other, wired to the start pore of what it starts; its address comes from anywhere (section 7). Every event spore carries a play button; "by hand" is an event spore with nothing but the play. No run button on the bar, on a renderer or on the output.
- **The pick is a spore of its own**, before the output: by default it takes the latest; it can be swapped for a judge spore or a condition, or be driven by any event wired into it (owner: *"again here we want the modular logic to allow us various options"*).
- **A condition is a spore** *(#1199, built)*: a spore of the kind `condition` with an event inlet and an event outlet, and one expression over the names a prompt reads on that slot (`view == "belief"`, `go == "yes"`). The expression is read by the core's own engine (`deck/story/src/expr`), no second language. An event goes on through it when the expression holds and stops when it does not; the end it kept the event from carries the stop sentence ("stopped, when does not hold: ..."), and a whole run holds only when it holds for every shot. A wrong expression is refused with the problem's own sentence, on the card and in the run. Today a story canvas's run reads it; a rig and a show's row list it as "not running here" (#1208). The loop spore (#1198) takes one for when to stop, the pick spore can take one in the same way; the last outcome and the round are read once #1198 lands.
- **Versions are items on the canvas.** Every version and take lands on the canvas near the spore that made it, as an item like any node: it can be moved anywhere and grouped with others (a named group). The pick spore points at one of them. Of all of them only the picked one shows in the Library.
- **What comes out is an ordinary representation of its kind**: a video is a video, a scene is a scene. Where it came from is told by its `based`: on what, which version, made by which canvas, which run and version. The canvas **stays in place** as the slot's stand-in, so the result is made again when its base moves on. No "rendered video" type, no "generated video" type, no second lane, no generate panel.

- **Wildcard spores** *(MASTERS.md §6, 2026-12-07, #1175; rule 5)*: a spore can stand for something relative to where the canvas is used — this slot, this shot, this scene's canon, its sketches. A master holds wildcards; each instance resolves them from its own slot, and a wildcard can only point at what the slot's context has (the shot, its story scene, the chapter, the toon). A master opened from the Library has no slot, so its wildcards stand for nothing and it cannot run there.
- **Inputs that may stay empty** *(same; rule 9)*: an input can be optional (a hand-drawn sketch); the canvas runs without it.
- **A run for one part** *(same; rule 11)*: where the output has parts (a blocked scene's shots), a run can be for one part: it writes only that part and takes the rest from the picked version, and names in the output stay the same from run to run, so picks, keys and what is based on it hold. Only an output made of parts can run one part alone, and only with a driver that can write one part; a file (a video, a picture, a song) is always made whole.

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
         made_by: { canvas: "generator:story-25-render", version: 1, run: 7, from: 4 },
         follow: { ... } }

based: { on: "story-25-still", seen: 2,
         made_by: { canvas: "generator:cat-pope-walk", version: 3, run: 3, take: 2, from: 2 },
         follow: { ... } }
```

- `on`: the representation the canvas starts from, the source the slot wove in. Other inputs of the canvas (a character's sheet, a skills text) are recorded on its run, not followed.
- **Two versions of the base, not one** *(recommendation, on the owner's "i need a good recommendation")*: `made_by.from` is the base's version when the run started; it is a fact of the run and never changes ("Made from v4"). `seen` is the version the result was last accepted against ("Reviewed up to v6"); a new pick sets it to `from`, and Keep moves it up. The mark shows when the base is past `seen`. With one field, Keep would overwrite what the result was really made from.
- `made_by`: the canvas (its `generator:` address and its own version, since the weave is versioned), the **run**, and the **take** where a run yields several. A single-output canvas has no take: run and version are one.
- The renderer spore's settings (look, stretch, size, fps, cameras) live on the canvas, versioned with it, not on `based`.
- Not on `based`: cost, model, licence ([ai-license], RULES G3: noted, never blocking), the prompt as sent. They stay on the generation record with its `from` (AI-HOOKS §3), stored once.
- No `made_by`: drawn, written or uploaded by a person, or a scene based on a scene (2.4).
- A scene made by a canvas carries `made_by` in its row's `based` (#1083), where a scene's "based on" lives (MODEL.md section 8, answer 4).

## 5. When the base moves on

Two ways, the same result: a new version on the canvas.

- **Wired**: an event spore on the canvas listens to the base's *changed* (or any address: a show row's GO, a publish, a night run) and is wired to the start pore of the spore it starts. The base moves, the canvas runs, the pick spore takes the new version, the slot holds it. Nothing to review; `seen` moves with the pick.
- **Not wired** (the default): the result is marked on its lane and in the Inspector, "the blocking is at v6, this is reviewed up to v4", with **Run again** and **Keep** (`seen` moves up, `made_by.from` stays). *Run again* on the slot presses play on the canvas's "by hand" event spore from there; a canvas without one offers "Open the canvas" instead *(my reading of "run commands stay in the event spores")*.
- **A wired canvas simply runs when its start event fires**, whatever spores it holds. There is no budget setting for now (owner: *"we do not need to set a budget at this point. keep it simple."*). A canvas that holds a paid spore **asks once** when a start event from an address is wired to it: "may run by itself and costs money". Budget control is its own, later topic (#1147, a proposal); nothing of it is built here. Cost and licence are still noted on the generation record (section 4).
- **A run asked for while one is running cancels it and starts again** (owner).
- **Wired, but the pick spore is by hand**: the slot keeps its result and shows a mark that a new version waits for review (owner).
- **Downstream of another slot**: a result made from another slot's result is orphaned when that slot is emptied or takes something else; it keeps what it has, and the canvas can be run again (owner).
- **A wire that closes a loop is refused for now**, with a warning that says which canvases it would close over (owner: *"i am certain some loops maybe important but we need to really watch out for this"*).

So `follow: take` on a made result reads as "an event spore on the base's *changed*", drawn on the canvas, not a hidden setting (answer 2).

## 6. A slot: Upload and Library, and Weave inside the Library

Every slot (H6: preview = button, empty = dashed slot): a representation's slot in the Inspector, a lane's empty stretch, a shot's picture, a show row's scene, a slice. It keeps the two ways in it has (lap 3 L3, decided 2026-11-24), and gets no third button (owner; U11):

- **Upload**: a file from the machine.
- **Library**: the Library's asset selection we already have ("Pick for" and the slot; lap 2 C12c), reused as it is. New in it:
  - **A new slot starts with its bundle's master** *(MASTERS.md §6, 2026-12-07, #1175; rule 4, decision 5)*: the slot takes an **instance** of the master its bundle names for that kind of slot — the nearest level's bundle (universe, toon, chapter; a lower level inherits its parent's and can add one or leave one out) — with the slot's source woven in and the **required output spore** placed and locked to what the slot takes (AI-HOOKS §0), the pick spore before it and a "by hand" event spore. **Weave** stays, next to Upload on the same level, for a canvas from nothing: it makes a new empty spore canvas for the slot, named after the slot. Where a built-in spore makes that output from that source, the master's canvas starts as the default (U11b).
  - **All spore canvases are in the Library**, like modules and rigs: among the assets, a tile kind of their own, **grouped by bundle** *(MASTERS.md §6, 2026-12-07, #1175; rule 4: a bundle is a named set of masters kept across the universe, defined once)*. Of a canvas's versions **only the picked one** shows in the Library, as a file (owner: *"otherwise we swamp our library"*).
  - **What fits is shown; a switch shows all** *(the coordinator's answer to 17, unless the owner objects)*: the selection lists what fits the slot; "show all" shows the rest dimmed, each with the sentence why it does not fit (its output spore's type against the slot's).
  - **Orphans**: a canvas whose slot let go of it stays in the Library. The Library has a filter for orphans, and archives (preferred) or deletes on demand (owner).
- **An example ships**: "Scene to video", the built-in Render canvas (a scene's blocking to a video, its output picked and versioned). A collaborator can open it, run it from its event spore, and pick it for a slot. Its rights follow the admin permissions (owner).

### 6a. Instance and copy *(recommendation, on the owner's answers 5, 6, 7 and 10; MASTERS.md §6, 2026-12-07, #1175: "clone" reads "copy" on screen)*

A canvas is a **weave**: its spores, wires and settings, with a version. A slot never owns a copy by default; it **uses** a canvas.

1. **What a pick gives.** Picking a canvas for a slot gives an **instance**, the default; the selection's "a canvas comes as: an instance / a copy" switches it. An instance **shares** the weave and inherits from its master everywhere else. **Its own** are: the source (this slot's), its **values** (the master's own variables such as `{extra}`, set on each use without becoming a copy; where the output has parts, one line for each part), its **overwrites**, the runs, the versions and takes on the canvas, the pick, and which start events from outside are switched on (point 5). A **parameter change** — a prompt's text, a driver's setting, a look — is an **overwrite** on the instance, not a new canvas: the "Clone it first" prompt is gone *(MASTERS.md §6, 2026-12-07, #1175; rule 7: a changed parameter is not a new class, and taking the overwrite back gives the parent's again)*. Only a change of the master's own **weave** — taking out or rewiring its spores — makes a **copy**: that canvas is its own from there on. A **copy** is a canvas of its own, free to deviate, made without the original's runs, takes and versions; when an instance is copied in place, the runs it made in this slot stay with the slot. No branching and no merging back (owner).
2. **Home.** A canvas woven for a slot has its home there, and that slot may change the weave; so may the Library (by rights). A change reaches every instance.
3. **Names.** An instance has no name of its own: it shows the canvas's name with the mark "instance" (on the tab, in the slot, in the Inspector: "Instance of Cat Pope walk v3"). The Library lists a canvas once, with "in 3 slots". A copy is named after its slot and carries "copy of Cat Pope walk v3"; if that name is taken it gets a number. **Picking a slot's own former canvas again takes the same canvas back**, with the runs it had there: no second copy, no second name. That settles the equal names of question 7.
4. **Deleting the original.** Every slot that uses it, at home or as an instance, keeps its picked result as a plain file (owner); a slot without a result is empty. Copies are untouched: "copy of" is a **note** of the name and version it came from, not a link, so nothing dangles however deep the chain of copies goes. Archive is the Library's first offer: an archived canvas leaves the selection and keeps serving the slots that use it.
5. **Start events.** The hand's press and an address are two different event spores (section 7), so they are told apart by what they are. On a pick, to an instance or a copy: a "by hand" event spore and events from **here** (my source changed, this canvas's own events) come along live, the first resolving to the new slot's own source. Event spores that listen **outside** (the toon, the universe, the network) come along **switched off**, and are switched on by hand: per slot for an instance, on the spore for a copy. A fresh pick therefore never runs by itself on someone else's event.
6. **A weave that cannot take the new source** (a Render spore, a still as source): a warning with **Cancel** or **Wire it broken** (owner); the broken wire is drawn as one and the canvas refuses to run until it is mended.

## 7. One Spores canvas: pores, events, and what is the same in OSCT

The owner (2026-12-03): *"it can also take any other spore or nodes we got and get events from anywhere in the universe and network"*, and *"the spores can define their pores as modules and rigs can define their ports. is the same thing. only those of the same type can be connected … its is the same thing. just used a a different context. all canvases have access to the same thins across the universe and network."* So:

- **One mechanism.** A spore declares its pores exactly as a module or a rig declares its ports: an Interface of typed items (lap 3 SPORES-FACES: a name, a signal, a direction, a range and default, how many wires it accepts). There is no rule of its own for a "transform" canvas.
- **Only ends of the same type connect** (this answers question 18). While a wire is dragged only the matching ends light up; a wire between different types is not offered, and is refused with a sentence if tried. A type is the signal and, for media, what it carries (a scene, a video, a still). A wire that stops matching later (a copy on another source) is a broken wire, drawn as one.
- **Any spore.** The add menu offers every kind of spore and node we have: renderers and gen-AI spores, modules, rig and sound spores, story spores (a chapter, a choice), listen spores, show rows, XR rules, conditions, Library sources, skills and reference spores, events. The list is open. A condition (#1199) is one of them: the same kind on every canvas, offered where versions are made.
- **Adding is the right click**, as on OSCT's Logic canvas: on the empty canvas a menu with a filter on top and the families under their headers, each row its name and its type; on a spore, a wire or a version its own actions; a wire let go on the empty canvas offers what can be made and wired to that pore. No add button.
- **A start event is an event spore**, added like any other and wired to the start pore of what it starts. Its own setting is its address, browsed by scope (here, this chapter, this toon, the universe, the decks on the network): another scene, another chapter or toon, a show's row, a far deck over the relay, a MIDI or DMX input, a found XR target, a generator's run elsewhere, a story event. Every end of an event wire is an address, and a far end is dashed (SPORES-FACES point 6). **This replaces lap 2 SPORES-VIEW's "one inlet, one picker"**: the ⚡ slot hanging on a listener with a picker of its own goes; what stays of it is the list of addresses and its scope pills, now the event spore's setting, and its rule that one connection has one truth (the wire).
- **Run lives in the event spores.** Each carries a play button; pressing it fires that event by hand and runs what it is wired to. "By hand" is the event spore with no address behind it. This is also how a GUI event is told from a network or universe event: they are different spores, wired the same way.
- **The same outward.** A canvas's own events (run started, succeeded, failed, refused, a version picked) are addresses others can listen to. A run that is refused before it starts (a broken wire, an empty source) fires "refused", not "failed" (owner).
- **Across the network**: a sound never crosses the relay ("Audio goes up, not across"); what crosses is the event that starts it, or its level as a control. A far start event that fires while the relay is down is **lost**, and the event spore shows that its far source cannot be reached (owner). Listening to another toon's events needs rights on both toons, by the admin permissions, and that toon sees its listeners in its "Sends" (owner).
- **Every canvas reaches the same things.** The add menu and the event spore's address browser are not narrowed by what the canvas was opened on. Only the slot's required output is fixed.

### 7a. OSCT's canvas and ours, side by side

Read: OSCT origin/main c73ebacd, `editor/src/lib/panels/LogicCanvas.svelte`, `LogicMenu.svelte`, `LogicBox.svelte`, `logic/palette.ts`, `logic/fire.ts`, `logic/signals.ts`; ours: deck/spores, lap 2 SPORES-VIEW, lap 3 SPORES-FACES.

| | OSCT's Logic canvas | Our Spores canvas | |
|---|---|---|---|
| A node declares typed ends | a box's ports with a signal, a type and a kind (`types.ts`, `spec-ports.ts`) | a spore's pores, a module's and a rig's ports: the Interface (SPORES-FACES) | the same |
| One signal table | `signals.ts` draws from the deck's own table (`deck-kit base/signal.rs`): pin shape, wire weight, colour | the deck's table | the same table already |
| Which ends connect | the strict connect: a rule's `on` takes an event, its `when` a condition, its `+` an action; anything else is refused | only ends of the same type | the same rule |
| Adding | a right click on the empty canvas (also the panel's + and a drop from the Library): `LogicMenu` with a filter on top, families under headers (Events, Conditions, Actions), the type on the right with its pin, a grey line where something cannot be added and why; typing `emit name` offers a new one | the right-click menu, by family, the type on the right | taken over |
| A wire let go on empty canvas | `wireChoices`: only what can be made and wired to that port | the same, by the pore's type | taken over |
| An event | a box of its own with an outlet, wired to a rule's `on`; a far one is the "Elsewhere" box | an event spore, wired to a start pore; a far end dashed | the same |
| Firing by hand | a play on an event box's head ("Fire … on the stage, by hand"), the right click for a payload; a rule box has "Run this rule" (`fire.ts`) | a play on every event spore; "by hand" is an event spore with nothing behind it | taken over |
| What it reaches | the experience's events, variables and nodes | every address in the universe and across the network | ours reaches further (SPORES-FACES) |

What differs is only the **context**: what the canvas is opened on, and which output it must end in.

| Opened on | It must end in |
|---|---|
| a slot of a representation (this paper) | the required output spore, locked to what the slot takes |
| a rig, an instrument | the rig's own outlets (its bus, its exposed items) |
| a show's row | the row's fire and its cells |
| a scene's listen spore, an XR rule | what the scene or the rule does |
| OSCT: a node, a scene, the experience | the rule's actions |

Nothing else changes with the context: the same spores to add, the same addresses to listen to and to send to, the same pores and wires.

The look's module slot (owner's thought, LOOKS §8, recorded only) stays as it was: a look later takes a Rust module with its own prepasses, wired on this same canvas; the Render spore draws in whatever look it is set to.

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

- **H1 #1114, the one slot and the one spore canvas.** No "one button" on the slot: Upload and Library, and Weave next to Upload in the Library's selection. The Library gets a tile kind for spore canvases, lists picked results only, shows what fits with a "show all" switch, and has the orphan filter with archive and delete. A pick gives an instance or a copy (section 6a; "copy" is the screen word where this paper said "clone", MASTERS.md §6, #1175). Every kind of piece takes a canvas as its stand-in. The canvas is the one Spores canvas: typed pores, the right-click menu, event spores with a play, the pick spore, versions as items that move and group (sections 2 and 7). No budget setting. Its example and its prototype are in the ticket's "Done when".
- **H2 #1115, no generate panel beside the canvas.** Unchanged in aim, wider in what goes: besides the creator's Generate panel, any separate "new generator" entry on a slot, any run button outside an event spore, and any ⚡ inlet with a picker of its own. No cut-down canvas for generation.
- **H3 #1121** is recut from "a rendered video from previs work" to "the built-in Render spore and the video slot's default canvas": the Render spore in the core (RENDERED-VIDEO §3: offscreen, fixed rate, deterministic, the encoder adapter), then Frame (answer 1); the default canvas (source, Render, the pick spore, output, a "by hand" event spore; versioned); `made_by` with `from`; an event spore on the base's *changed*, and without one the mark with Run again and Keep. One kind of video, one lane. It ships the example canvas "Scene to video" in the Library. Gen-AI chains on that canvas are #1114's, not a second path. Done when: a previs stretch of story scene 25 comes back as a video on its lane and plays with the playhead; and at least one working example spore canvas is in the Library, the built-in Render canvas, that a collaborator can open, run, and pick for a slot (owner: *"add an acceptance criteria that we need an example"*, *"working so we can click through and find the loop holes in the logic"*). Before the build, the clickable prototype (`transforms-prototype.html`) is walked through with the owner.
- **Budget control** is not in stage H: #1147, a proposal for later.

**RENDERED-VIDEO.md** kept: the capture in the core; the encoder adapter; one video lane per story scene, videos stacked by base; the video plays silent beside the song. Dropped: "generator = server adapter" (Runway and Luma are gen-AI spores inside a canvas), the split rendered against generated, "which generator first" (it is which spore a canvas uses), `seen` u64 against u32 (one type now).

**The drawn screens**
- U1: the lane is "Video", its clip "made from the blocking v4 by Render, run 7"; the empty stretch is a slot with Upload and Library, not "not rendered".
- U9: the box "Video, rendered" becomes "Video, made from the blocking on a canvas"; the arrow from the blocking to it is a canvas.
- New, all in the Story workspace: U10 the logic, U11 a slot with Upload and Library and the Library's selection (Weave next to Upload, the canvases as tiles, "a canvas comes as", "show all"), U11b the default render canvas that Weave makes (an event spore with its play, the pick spore, the version on the canvas), U11c the instance a slot gets when an earlier canvas is picked, U12 the same canvas with the renderer swapped (a Rust renderer, a gen-AI chain), U13 a start event wired from another address, U14 the result in Story with the mark, U15 a video to a scene for a show's row.
- Not drawn and gone: the creator storyboard's Generate step, Generate panel and pipeline row (decision of 2026-12-03); the module chip apart from a canvas.

## 9. The owner's answers (2026-12-03)

**To this paper's five questions**

1. **The built-in spores.** As recommended: Render first (scene to video, #1121), then Frame; Animatic, Scroll, Dialog and Sound when a slot needs them (RULES L1).
2. **Following the base.** As recommended, by a wire (now: an event spore), else the mark with Run again and Keep. **No budget setting for now.**
3. **`based.made_by`.** As recommended.
4. **Which slots take a canvas as stand-in.** Every kind of piece. A scene is made into a row and carries `made_by` there.
5. **Rendered and generated video.** One kind of video, one lane.

**To the prototype's 22 questions** (his words by number on #1121)

| | Question | Answer | In |
|---|---|---|---|
| 1 | automatic pick with several takes | the pick is a spore: the latest by default, or a judge spore, a condition, any event | 2 |
| 2 | a run asked for while one runs | cancel the running one, start again | 5 |
| 3 | a wire loop | refused for now, with a warning | 5 |
| 4 | deleting a version a slot holds | the slot keeps its canvas and has no result | 6a |
| 5 | deleting a canvas a slot holds | the slot keeps the result as a plain file | 6a.4 |
| 6 | the original changes after cloning | instance or clone; an instance cannot change its spores; no branching | 6a |
| 7 | one canvas, two slots, equal names | instances have no name of their own; the own former canvas comes back as itself | 6a.3 |
| 8 | Keep and `seen` | two fields: made from, reviewed up to *(recommended)* | 4 |
| 9 | a clone whose weave cannot take the source | a warning: Cancel or Wire it broken | 6a.6 |
| 10 | a clone's start wire | the hand and an address are different event spores; outside events come along switched off | 6a.5 |
| 11 | a canvas left in no slot | stays in the Library; an orphan filter; archive or delete on demand | 6 |
| 12 | the shipped example | its rights follow the admin permissions | 6 |
| 13 | wired, picked by hand | the slot keeps its result and shows "a new version waits for review" | 5 |
| 14 | a take that failed its condition | a hand may pick it | 2 |
| 15 | results as Library assets | only the picked one | 6 |
| 16 | a slot made from another slot | orphaned; the canvas can be run again | 5 |
| 17 | misfits in the selection | what fits, with a "show all" switch *(the coordinator's, unless he objects)* | 6 |
| 18 | a wire the receiving spore has no inlet for | only ends of the same type connect | 7 |
| 19 | a far start event while the relay is down | lost; the spore shows its far source cannot be reached | 7 |
| 20 | listening to another toon | rights on both toons (admin); that toon sees its listeners in "Sends" | 7 |
| 21 | a paid spore started from the network | asks once when a start event is wired; since 2026-12-08 a spore that creates costs needs special clearance; both it and budgets: #1147 | 5 |
| 22 | a canvas's own events | a refused run fires "refused", not "failed" | 7 |

*(#1175, 2026-12-07: where the answers above say "clone", the screen word is "copy", and a parameter change on an instance is an overwrite, not a clone — MASTERS.md §6; see 6a.)*

## 10. Still open: what the rework raised

The prototype shows each of these as an "open question" where it is met and decides nothing.

23. **The weave changes under an instance.** The canvas is edited at its home; an instance's results were made with the older weave. A mark with Run again and Keep (as for a base), a run by itself, or nothing?
24. **Who edits a canvas that has instances.** Here: its home slot and the Library, and every instance follows. Should such an edit say "used in 3 slots" first? When the home slot lets go of the canvas, is its home the Library?
25. **An event wired to one spore.** Does the canvas run from that spore on (what lies before is taken from the last run), or always the whole weave? The same for the hand's "run the selected spores". **Answered 2026-12-08:** the spore and the spores connected to it, as the weave goes (#1193). Reruns of a default behaviour are event spores too; far spores are visible (#1194).
26. **Picked results in the Library.** When the pick moves on, does the entry become the new result (one entry, its versions) or does a second entry appear? Does a slot that took the old one as a file hear of it? **Answered 2026-12-08:** it depends on master, instance or clone. *(My reading, to be confirmed: an instance's entry follows its own pick as a new version of the same entry; a clone has an entry of its own; a master holds no result.)*
27. **Loops the check cannot see.** The refusal sees the canvases on this deck. A loop through a far deck or another toon cannot be seen from here, nor one that closes when a canvas is picked into a slot later. Is a guard at run time enough (stop after one round, with a warning)? **Answered 2026-12-08:** an event carries the trail of what its chain already fired, and nothing on it fires again (#1196). Simulating the runs comes later, as a warning while wiring and picking (#1197). A loop on purpose goes through a loop spore, finite or infinite, either with a condition (#1198); conditions as spores, as in OSCT (#1199). Research: #1195.

Also seen while drawing: lap 3 L1 made Upload a quiet icon at the end of Find; U11 draws Upload and Weave as two buttons with words, so that Weave can be read. Icon or word is the owner's call.
