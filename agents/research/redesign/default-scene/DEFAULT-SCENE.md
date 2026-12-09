Status: draft, awaiting the owner, #1221 (2026-12-09). Nothing is built. Drawn in `draft.html` beside this file, screens D1 to D7, night and day. Every point marked *(my reading)* is the agent's proposal, not a decision.

# The default scene: a useful starter, shown in every look

The owner, 2026-12-09: *"there is a weird rig being put in, which was a proof of concept for wiring up instruments, but it is not a useful starter for a scene."* *"also the scene has no scenery and no light, so obvioulsy you see nothing there."* *"do the draft for it and also a draft for how this scene would look like in each look. from script, image, block, 3d, and a customed inked scene from a module look render pass as spore canvas with simple characters, and with a mdoularized character. like we have in our prototype scene."* *"in terms of a regular scene, try to look either at the old story board inked scenes or other 3d engines what their default starter scenes are"*

## 1. Today

**A new scene is empty.** `deck/editor/src/tab_view.rs:856-859` (`new_scene_tab`) calls `SceneDocument::new` and opens it with the note "new: drag its cast in from the library". `deck/space/src/scene_document.rs:608-625` (`SceneDocument::new`) gives it: an id, the stage's name, the toons, one `space` node on the staging's centre spot, the stage's default settings. No location, no holders, no parts, so no set, no light, no camera, no figure. The compose sheet (`deck/editor/src/show/new_scene.rs:209-229`) adds only a cast picked from the toon's rigs.

**The room it stands in is the neutral staging:** `deck/native/scenes/staging.toml:1-25`, "no set, no sound, the being's look", one number for light on the space node (`light = 0.85`), which lights a set once there is one. With no set there is nothing to light. So the stage is black with one small thing in the middle.

**The weird rig is the being of a core rig.** *(my reading, from the code and the #1183 pictures)*
- A member in its 3D look is drawn as its model when one is loaded, else as "the being of its rig": `deck/space/src/cast.rs:117-145` (`Drawing::Being`). The being is the rig's graph as a body: node points with their parameters as 3D buttons, the links as hoses (`deck/native/scenes/sandbox/cathedral.toml:1-3`).
- The deck carries three core rigs: `deck/space/src/rig/bundle.rs:17-21` (`CORE`): `character.default`, `character.catpope`, `item.incense_burner`.
- `deck/native/rigs/catpope.toml:1-3` says what `character.catpope` is: "the phone deck's test patch as data", the cathedral voice and the drone. That is the proof of concept for wiring instruments.
- A character without a rig of its own plays the default character rig: `deck/space/src/scene_resolve.rs:118-121` (`core_rigs`, `Bundle::core_or_default`), `deck/native/rigs/default.toml:1-11` (a built-in singing voice wired to the being's mouth).
- So every figure that has no loaded model stands as a being of an instrument patch, and sings. In #1183's real pass (pictures in `Temp/scutoons-shots/1183-realpass/`) that is the small glowing thing among the cameras, on black.

**What exists to build the starter from, already in the core:**
- A light is a regular scene part: `deck/space/src/scene_parts.rs:43-56` (`PartContent::Light`: directional, colour, intensity, soft, the shots it lights; #1187). Parts also hold models, images, videos and groups (`scene_parts.rs:118`).
- Cameras, shots and moves are in the scene document (`scene_document.rs:83`, `scene_camera.rs`).
- Open holders that a use fills later (placeholders, format 2): `scene_document.rs:8-13`, `541`.
- A mannequin exists for a persona without a model, body preset `two-legs`: `deck/space/src/character_art.rs:2, 10, 25`.
- The looks Blocking, Previs, Detail are built on the Story stage (LOOKS.md section 9; blocking is grey clay by the owner's word of 2026-12-03).
- A set with spots for tests: the sandbox toon's `dunes` (agents/SANDBOX.md).

## 2. The project's words for each look, and where each is stored

| The owner's word | The project's name | Stored as |
|---|---|---|
| script | the piece **Script** | a representation of the story scene, `kind: "script"`, `ref: season-script:<toon>:<n>` plus the scene number, optional local `text` (MODEL.md section 2, lines 39 and 61) |
| image | the pieces **Sketch** and **Still** | representations `sketch` and `still`, each a picture in a slot (Upload, Library, or its Spores canvas; MASTERS.md, U16, U17) |
| block | **Blocking** | a representation `kind: "scene"`, `ref: scene:<id>-blocking`; the pick's `look: "blocking"`; drawn as grey clay (LOOKS.md section 8) |
| 3D | a **Scene** in the look **Previs** or **Detail** | the same `kind: "scene"`; the pick's `look` is `previs` or `detail` (`SceneLook`, MODEL.md line 91) |
| inked, by a module look render pass | not stored today | the old one is the creator's three.js pass `creator/src/lib/storyboard/render/sin-pass.ts` (lit, normals, object id, a threshold to black and white). The owner's thought of 2026-12-03, recorded only: a look as a module slot with its own prepasses, wired on the Spores canvas (LOOKS.md section 8, TRANSFORMS.md line 165). RULES L5 names the same prepass for toon edges. Drawn here as: **the Render spore with the look module Ink in its look slot**, its output a Still |

## 3. Findings

### 3.1 The old inked storyboard scenes

Looked at: `storyboards/style/Characters_sb-28-2_Storyboard_Frame_*.png` (the tiger in the clearing), `..._SB-30-2_Catpope_Entranced_Profile_Clean_Line_Art_*.png` (the library), `..._sb-33-1_Cat_Pope_Podcast_Livestream_*.png` (the streamer studio), and the stored scene `storyboards/catpope/s1c3/scene-28.json`.

What a regular scene holds there:
- **A place and a time**: `locations` with `place` and `time` (forest clearing, snow), a heading from the script (EXT. WALDLICHTUNG, TAG).
- **One light for the scene, written as words**: `light: { key: top-left, height: low, source: sun, shadow: long, note }`. Every shot can carry its own. In the pictures it is always one hard key: black sky or black room, white lit faces, a long black shadow.
- **A ground and a horizon**: the ground is white, the far part in halftone dots, the sky black.
- **Two or three set pieces that give depth**: something big behind (the tiger, the shelves, the chair), the figure in the middle, one thing in front (the desk, the ring light, the candles).
- **A cast of one to three**, each figure with framing, mood, pose, facing and a place in the frame (`figures: [{ cast, framing, mood, pose, facing, x, y, h }]`).
- **A camera per shot**: `format: vertical`, `aspect`, `shot: { size, angle }`, `move`.
- **Words**: `action`, `dialog`, notes.
- No sound in the storyboard itself.

### 3.2 What other tools start with

Checked in the tools' own documentation on 2026-12-09 unless marked *(memory)*.

| Tool | A new scene holds | Why, as far as stated | Source |
|---|---|---|---|
| Blender | a cube, a light, a camera | the manual gives no reason; the camera is "the point of view for rendering" | docs.blender.org/manual/en/latest/editors/3dview/startup_scene.html |
| Blender, 2D Animation template | a white world, the drawing plane to the front, line and fill layers ready | a starter per task | docs.blender.org/manual/en/dev/grease_pencil/introduction.html |
| Blender, Storyboarding template | an edit scene, one shot to duplicate, example shots | a starter per task | docs.blender.org/manual/en/dev/video_editing/storyboarding/app_template.html |
| Unity | Basic: a camera and a light. Empty: nothing. Standard (URP) adds a volume with post effects. A project can save its own scene templates | built-in templates cannot be edited, a project's own can | docs.unity3d.com/Manual/scene-templates-introduction.html, docs.unity3d.com/Manual/urp/scene-templates.html |
| Unreal 5 | Basic: "floor plane, lighting, atmosphere, and exponential fog". Empty Level: nothing. Open World and Empty Open World | four choices in the New Level dialog | dev.epicgames.com/documentation/unreal-engine/working-with-levels-in-unreal-engine |
| Unreal, Third Person template | a character with a camera on plain blockout geometry (the mannequin and grey prototype meshes, *memory*) | a figure and grey shapes give scale before art exists | dev.epicgames.com/documentation/unreal-engine/unreal-engine-templates-reference |
| Unreal, CubeGrid | blockout meshes on a grid | quick level prototypes | dev.epicgames.com/documentation/unreal-engine/cubegrid-tool-in-unreal-engine |
| Godot 4 | nothing but a root node. The editor shows a preview sun and sky that are not in the scene; one press adds them as real nodes | "to speed up project setup and prototyping" | docs.godotengine.org/en/stable/tutorials/3d/environment_and_post_processing.html |
| Cinema 4D | nothing; an auto light lights the view until a light exists | so the first view is never black | help.maxon.net/c4d/en-us/Content/html/OLIGHT.html |
| Maya | nothing; four view cameras; default lighting as a viewport aid | the same | help.autodesk.com (Maya Rendering, default lighting) |
| Storyboarder, Shot Generator | "start with the view from a single camera", then add characters and objects; faces left blank on purpose | the camera view leads; plain figures invite drawing | wonderunit.com/shot-generator |
| Previs Pro | asks for the camera and the aspect, then a location, inside or outside | the frame format first | nofilmschool.com/how-to-use-previs-pro-storyboarding (secondary) |
| set.a.light 3D | a studio room; own setups saved as start scenes | a room is a setting, not an object | elixxier.com/en/docs/build-your-set-up/the-studioarea/ |

The pattern:
1. Every general tool opens with a camera and one light, so the first picture is never black.
2. Where the scene itself is empty (Godot, Maya, Cinema 4D), the editor lends a light that is not saved, and Godot turns it into real content with one press.
3. "Empty" and "Basic" are two choices, and starters per task exist beside them.
4. Scale comes from a plain figure and grey blocks, not from finished art.
5. Storyboard tools lead with the camera's view and the frame format, and keep figures plain.

## 4. The proposal *(my reading)*

One scene, saved as a master in the Library (bundle "Starters"), so a universe can replace it with its own. A new scene is a copy of it. "Empty scene" stays as a second choice (D7).

| A new scene holds | Exactly | Why |
|---|---|---|
| **Ground** | a flat disc, 12 m across, metre lines in Blocking | something to stand on and to catch shadows; the metre lines give scale (Unreal's floor, the inked scenes' white ground) |
| **Horizon** | a low line of hills and a sky, one picture or a dome | the inked scenes always have a far line; without it a camera has no up and down. The sky is a setting of the scene, as in set.a.light and Previs Pro |
| **Set, three plain pieces** | a free standing wall with a doorway (back), a tree (back, tall), a block at seat height (front) | back, middle and front give depth in every look; a doorway, a tall thing and a seat are the three scales a figure is read against. Plain models, replaced one by one |
| **Key light** | one directional light as a regular scene part (`PartContent::Light`): from the top left, low, hard, warm white, lights every shot | the storyboard's default key (`top-left`, `low`, `long`); one light is what every tool starts with; as a scene object it is moved and deleted like the wall (the owner's rule of 2026-12-07, no special fields) |
| **A lent light** | when a scene has no light, the editor lights the stage with a plain light that is not saved, and Add light makes it real | Godot's preview sun; "you see nothing there" can then never happen again, also in old scenes |
| **Camera 1, shot 1** | 35 mm, eye height, 9:16, wide, on both figures | the storyboard leads with the camera; "Through the camera" shows a picture at once |
| **Two blocking figures, A and B** | two open holders (placeholders, any character) at the left and right spot, drawn as the mannequin; A raises a hand, B stands | two figures make a relation and an eye line, one figure makes none; open holders are filled by dragging a character on them; plain on purpose (Storyboarder) |
| **Sound** | none: no track, no rig, no click. The Song lane is an empty slot. Tempo from the show | a starter that sings is the fault of today's default. A figure gets a voice when a rig is given to it |

Two changes in the core follow from it:
1. A holder without a model stands as the **blocking figure**, not as the being of a rig. The being stays what a rig looks like in Rigging and where a scene asks for it.
2. A figure without a rig of its own is **silent**. The default voice (`character.default`) is added by hand, in Rigging.

### Where the instrument rig goes (D7)

- `character.catpope`'s core rig becomes the master **"Instrument wiring"** in a bundle **"Demos"**, in the toon `sandbox` (SANDBOX.md's rule: what a demo needs lives there, never as a special case in code).
- The sandbox scenes that show it stay: cathedral, conductor, stage duo, and the demo shows.
- It is reached from the Library and from New, Demo. It is never put into a new scene.
- The default voice becomes the master "Default voice" in the same bundle.

### The modularized character (variant b of D2 to D6)

Read from the reference picture `reference-combined-rig.jpg` and the owner's word of 2026-11-09 (*"i can attach ever more audio visual modules to create the logic for body parts of creatures"*, decisions/deck.md:348): one rig whose body parts are nested modules and 3D models.

| Part | In the picture | What it is |
|---|---|---|
| Head | the cat's head asleep in its cradle | a 3D model |
| Ring | the porcelain ring in three arcs with joints | a module, light (its glow follows a control) |
| Lens | the blue eye with four arms | a module, picture (a camera or a shader's source) |
| Bells, four | the small bells on bead strings | a module each, voice (audio) |
| Body bell | the one great bell with its clapper | a module, drone (audio) |

In each look: the script names its parts and its sound cues; the sketch draws it; Blocking shows each module as a clay shape; Detail shows the models with the modules' light; the inked pass draws it like everything else, because the prepass reads depth, normal and object id, not what a thing is. Figure B stays a blocking figure, for scale. It lives as the master "Modular character" in Demos, not in the starter.

### Where an external gen-AI tool hooks in

Marked on every screen with the small badge "gen-AI". No model is called by the app (RULES G2): a generator's result enters as a file or through the member's own Claude over the MCP.
- D1: the horizon's sky picture, the Song slot.
- D2: the script's words.
- D3: the sketch and the still, on the slot's Spores canvas.
- D4: the master "Script to scene" blocks the scene.
- D5: a model from a text or image to 3D generator, through the Library.
- D6: an optional Restyle spore after the Render spore.
- D7: the master "Script to scene" in the Library.

## 5. The screens

| Screen | Shows |
|---|---|
| D1 | the default scene in the Scene workspace: from above, through the camera, the key light selected as a scene object |
| D2a, D2b | as its script |
| D3a, D3b | as an image, a sketch |
| D4a, D4b | as blocking, grey clay |
| D5a, D5b | as a 3D scene, Detail |
| D6a, D6b | inked: the still with its Spores canvas (This scene, By hand, Render with the look module Ink, Pick, This slot, optional Restyle) |
| D7 | where the rig goes: the Library's bundles Starters and Demos, the New menu, the rig on its own stage |

a is with simple figures, b with the modular character. Open `draft.html?s=D4b`, `&theme=day` for day. Pictures: `C:/Users/Nutzer/AppData/Local/Temp/scutoons-shots/1221-default-scene/`.

New shapes the kit lacks (RULES H13): none. The spore boxes follow U17 and U18. The look slot inside the Render spore is new as a thing, drawn with kit parts.

## 6. Open questions for the owner

1. **Two blocking figures, or one?** Recommended: two, as open holders.
2. **The set: outside (wall with a doorway, tree, block, hills) or a room (floor, two walls, a window)?** Recommended: outside, because the key throws long shadows and the horizon is in the picture. A room can be a second starter later.
3. **Is the starter a master in the Library that a universe can replace, or fixed in the core?** Recommended: a master in a bundle "Starters".
4. **A figure without a model stands as the blocking figure, never as a being?** Recommended: yes. The being stays in Rigging and in the demos.
5. **A figure without a rig is silent, the default voice is added by hand?** Recommended: yes.
6. **The lent light: an editor light that is not saved when a scene has none?** Recommended: yes, with Add light to make it real.
7. **The wiring rig as the master "Instrument wiring" in a bundle "Demos" in the sandbox toon?** Recommended: yes.
8. **The camera's format in the starter: 9:16, or the webtoon slice 5:8?** Recommended: 9:16, as the old storyboard's vertical shots.
9. **The inked look: build the look's module slot now, with Ink as its first module?** Recommended: not in this ticket. It needs the prepass, which touches RULES L5 and L7. File it as its own decide ticket; the starter does not wait for it.
10. **Which scene is "our prototype scene"?** I found no scene by that name. Recommended: tell me which one, so the modular character's master is built from it and not from my reading of the picture.

## 7. What I could not find

- A scene called the prototype scene with a modularized character. Nearest in the repo: the cathedral's being with a portrait head (`deck/native/scenes/sandbox/cathedral.toml`, `conductor.toml`), `crows-rave.toml`, `stage-duo.toml`. None is built like the reference picture.
- A written reason for Blender's cube. The usual explanations are hearsay.
- The default contents of Storyboarder's Shot Generator, Previs Pro, Cine Tracer, ShotPro and FrameForge in their own documentation.
- Which code path drew the rig in #1183's picture, proven by a run. Section 1 is read from the code, nothing was started.
