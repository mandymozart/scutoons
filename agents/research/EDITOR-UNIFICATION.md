Status 2026-12-01: concept, round 1, for the owner – the epic "Deck Editor Unification" (#1069). Nothing built, no tickets (plan first). "Today" is read from the code and the lap 2 / lap 3 drafts on main @ 1b97d13a6; everything under "The concept" and "Stages" is a proposal; what was not checked is marked.

# Deck Editor Unification – one editor, the storyboard first

## The owner's words (2026-12-01)
- *"i got a major conceptional issue. i dont want to maintain two editors"*
- *"the deck editor and rig editor is amazing it is also super easy to integrate the storyboard and previs animation and camera directing ... timelines and bezier curves will be needed for this and a few tools for curve interpolation and normalisation."*
- *"so story board workspace migrates into deck editor."* · *"generation spores and canvas integration needs to be consistent."*
- *"important is that storyboard and slice editor are also using the same timeline scenes thing we already got."*

Before it: 2026-11-21 (#764, thought aloud) *"we might have to rethink how long we can keep the creator separate from the deck editor"* and *"on the long run … we will also move the slice editor to the deck"*; 2026-11-24 (lap 3, S2) *"Perhaps storyboard is one we can move to deck editor sooner than later"*; 2026-11-26 *"all wiring … in the deck spore widget, to not duplicate the logic."*

## Today – two editors
| | The deck editor (Rust: native, and wasm in a canvas) | The creator (SvelteKit, TypeScript) |
|---|---|---|
| Size | `deck/editor` ≈ 25.7k lines + deck-kit, deck-space, deck-show, deck-spores | storyboard ≈ 9k (components 4.9k, three.js render, `shared/content/storyboard`), chapter 2.9k, slice 3.5k, collage 1.5k |
| Workspaces | Scene · Rigging · Show; a Media tab per file | Chapter, Storyboard, Character, Map, Catalog, XR, … on the workspace host |
| 3D view | the engine's own | two in the browser on three.js (the storyboard's schematic view, the XR stage) |
| Camera | the DOP (`deck/space/src/space/dop`): shots, moves on the tempo clock with easing, a trolley track as a cubic Bezier path with timed knots (`track.rs` `bezier`, `warp`), recorded takes as keys (`take.rs`); the DOP panel (`editor/src/dop.rs`) | the shot's framing fields; the handheld page `/h/<code>` records its takes in TS (#662 moves it onto the core's take) |
| Timeline | none in deck-kit; the Media tab draws its own trim line (`media_tab.rs`, `media_draw.rs`); a show's rows fire scenes and pick a camera shot on the show clock | `@scutoons/ui` Timeline (≈ 1.1k lines): one lane, the picked shots back to back, trim |
| Curves | Bezier and easing live inside the camera code; a general curve type was not found (grep by word only, not read in depth) | none |
| Wiring, generation | deck-spores, the one widget | the same widget through `spores-web` (wasm); the Generate panel is a stub (lap 3 P1: it goes) |

What is already one: the Spores canvas (decided 2026-11-26, running in both), the kit's look (H11, H12), the Library's open table (`deck-catalog`), addresses.

What runs against this epic right now: lap 3's PLAN-2 Stage G (#1052–#1057) folds the Storyboard into the creator's Chapter workspace **in Svelte**; #1028 (storyboard tools on the Svelte stage toolbar) passed review on `feature/903-stage-tools`; #670 / #671 carry the same contract. Built as planned, they grow the second editor.

## Drawn, decided, not integrated (lap 2 and lap 3)
| Draft | What it says | State |
|---|---|---|
| S1 (lap 3) · STORY-TO-FINISHED.md | the unit is a **section**; Chapter and Storyboard are one strip, every section in its furthest state (written · blocked · sketched · made · placed), a lens per state, states as layers | decided 2026-11-24, not built; Stage G would build it in Svelte |
| S2 | the blocking editor is the engine's own 3D view – one view for blocking, a character, an XR scene, a deck scene | decided, not built |
| S3 | one timeline component of the kit for all timed work (the cut, trimming, a take, recording clips), lanes | decided, not built; the deck has no timeline widget |
| S4 | one thing that plays – a clip – and three ways to say when: an event (spores), launched (a grid), a place in time (a timeline) | decided as the model, not built |
| C3 (lap 2) · STORYBOARD.md | the left panel is a filmstrip of shots; picking drives stage, timeline and variants | built in the creator (#868) |
| C3c / C3d | a shot's slot is an asset slot: a file, an upload, or a spore generator from the Library; the generator's canvas with faces, free items and takes to pick from | slot built in the creator; the canvas there is a stub |
| AI-HOOKS.md · spores.html | spore canvases where generators hook in | concept; epics #929, #995, #924 |
| Still only in the creator, no deck drawing | Variants board and Compare, Handheld pairing, Output / Export, Rhythm, the Written lens (script text), lettering and text boxes on slices | built in Svelte; six open points in STORYBOARD.md, eight in STORY-TO-FINISHED.md |

## The concept (proposal)
1. **One editor.** The deck editor is the editor; the creator shows it in the browser the way it shows the Spores canvas today. Nothing that edits a scene, a camera, a section or a timeline is written a second time in Svelte (RULES A6 applied to editing). What the web page keeps – sign-in, publish, files, the catalog and admin pages, the XR island on three.js – is #764's research and stays open here.
2. **The storyboard is a workspace of the deck editor.** A blocked section is a scene with a camera in a plain look (S2); building the real scene is the same scene worked further. The filmstrip, the slot, variants, the handheld take and the DOP panel sit on the deck editor's panels.
3. **One timeline, the one the scenes already run on.** "The same timeline scenes thing" (confirmed by the owner 2026-12-01): the storyboard's cut and the slice editor's strip order sections on the model the deck already plays – scenes, a show's rows, the core's clock (beats, bars, seconds) – and no second timing model is made for them. The kit gets one timeline widget (S3). What it shows (owner 2026-12-01: *"the shots previews, depending on the state of production and the second layer of animation keyframes"*): a first layer of the shots as previews, each drawn in the furthest state it has (words, blocking, sketch, made), and under it a second layer with the animation's keyframes – the keys of point 4's curves, opened into the curve editor from there. Sound and events as further lanes are a proposal. The Media tab's trim line and `@scutoons/ui` Timeline become uses of it and the TS one goes.
4. **One curve type in the core.** Keys with Bezier handles; step, linear, Bezier and the eased presets. It carries the automation of any object in scene space – each entity of the scene tree, every field its Inspector shows (owner 2026-12-01): camera moves, recorded takes, a figure's place and pose, a light. The tools the owner names: **interpolate** (between keys, the mode per segment), **normalise** (fit a curve to a range or a length), plus reduce (a take's hundreds of keys to a few knots), smooth and retime (`track.rs` `warp` is the start). One curve editor in the kit, opened from a lane.
5. **Previs is the timeline's camera lane.** Shots, moves and takes exist; what is missing is laying them on time beside the picture and the sound, and playing the result as an animatic.
6. **The slice editor is the same strip with another target.** Reading order instead of time; it adds lettering and the page. It needs the text engine (#775) – it comes after the storyboard, not with it.
7. **Generation looks and works the same everywhere.** One slot (lap 3 L3), one spore canvas, a spore's result as its face, takes to pick from – in a shot's slot, a character's model slot, a scene. No generate panel beside the canvas.

## Pictures (round 1, 2026-12-01)
`redesign/unification/draft.html` (`?s=U1`, `U2` · `&theme=day`), PNGs in `redesign/unification/shots/`. **U1** the Storyboard workspace in the deck editor: the blocking stage, the Shots filmstrip, the Inspector with the slot and the states, the timeline with its two layers. **U2** the timeline taken full: the keyframe layer as curves, the modes and the tools, a take reduced – with the question what the keyframe layer holds first. Figures, keys, values and curves are made up; the shots and their lengths are sb-25's. **U3** (asked for by the owner, 2026-12-01) a schema, not a screen: story → sections → shots → slices, the scene with its tree and camera shots, a show's rows; and what a pick lays on the timeline (a section, several shots, a group of slices, a show). Redrawn 2026-12-02 on the owner's "It is a scene": the scene drawn once, between the story and the show, holding its shots and their slices; the card asked whether the storyboard's shot and the scene's camera shot are one thing – answered "No, two things": the scene now shows its camera shots beside its shots, a shot points at one, a show's row picks one; the card asks about a story that comes back to a place.

## Stages (proposal – no tickets before the plan)
| Stage | What | Needs first |
|---|---|---|
| 0 | the decisions below; design pictures of the Storyboard workspace in the deck editor (night look, the kit) | the owner |
| 1 | the curve type and its tools in the core; the kit's timeline widget with the Media tab's trim as its first use | 0 |
| 2 | the blocking view: a storyboard's shot opens as a scene with its camera; the DOP on the camera lane | 1 |
| 3 | the Storyboard workspace in the deck editor (filmstrip, slot, variants, handheld on the core's take #662), shown in the creator through wasm; the Svelte storyboard and its three.js view go | 2 |
| 4 | generation: the one canvas at every slot | #929's wiring |
| 5 | the slice editor on the same strip | #775 |

## Open – the owner's
1. **Answered 2026-12-01: "Yes, stop Stage G".** #1052–#1057 are on hold and not built; #1028 stays as reviewed. What of S1 (the strip, the lenses, the states as layers) carries over into the deck editor is the plan's.
2. **Answered 2026-12-01: "Yes, draw it now. the redesign is kind of broken because of the dogma change"** – this epic does not wait behind #626. Open in its place: which of lap 3's remaining tickets still hold under the one-editor dogma.
3. **Answered 2026-12-01: "Yes, that reading"** – scenes + a show's rows + the core's clock.
4. **Answered 2026-12-01: "one section model goes into this epic."** (first "Yes, view first", reversed minutes later.) *"we need this so section is like a group sort of so it makes sense to have both be their own document for historical reasons"* – a section is like a group. Open, the agent's reading not confirmed: "both" = the chapter and the storyboard keep their own documents and histories, and the section groups what belongs together across them – which differs from STORY-TO-FINISHED.md's "one section, one address" stored as one thing.
5. **Answered 2026-12-01: "any object in scene space" · "just look at the scene tree. each entity can get automation."** – the keyframe layer's tracks are the scene tree (cameras, figures, lights, the place); first answered "Camera and figures", widened the same day. Which values of an entity can be keyed, answered 2026-12-01: **"Every Inspector field"** – what the Inspector edits, the keyframe layer can automate. Not checked: which Inspector fields are not numbers (a file, a choice, a text) and how those key – as steps is the plan's assumption.
7. **The name and the unit.** Thought aloud 2026-12-01: *"Story is perhapse the better name. not story board"* – the workspace as "Story" (lap 3's S1 left the one workspace's name open). Not decided; U1 / U2 still say Storyboard. The unit, answered 2026-12-02 on U3's card: **"It is a scene"** – a story's section is a scene, one thing with two parents (a story holds scenes in reading order, a show's rows fire them); a scene holds several shots, a shot several slices (2026-12-01). The levels (2026-12-02): toon › seasons › chapters › scenes › shots › slices; the story's root is the chapter; in the webtoon the scene is the chapter's group. The timeline holds the whole chapter at once and opens inside it (scene → shots → slices, keys under them) – a pick says what is open, it does not swap the timeline. Thought aloud: beyond the chapter another representation, perhaps a "go inside" as for the spores – not designed. The shot, answered 2026-12-02: **"No, two things"** – the storyboard's shot is the story's own item in the scene and points at a camera shot of the scene's DOP; it is not the camera shot. The agent's reading, not confirmed: a show's row keeps picking a camera shot (as built). Open from it: may several shots point at one camera shot, can a shot do without one, can a show's row pick a story's shot; a story that comes back to a place (a second scene sharing the place, or the same scene twice); does the word "section" stay; how this sits with point 4's "both be their own document".
6. **Is #764 (the research plan) answered by this** for the storyboard and the slice editor, with only "what stays web" left to research?

Related: #764, #775, #662, #126, #670, #671, #1028, #1052–#1057, #903, #626, #929, #995, #924, #1016, #621, #606, #590, #273.
