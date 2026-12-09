Status: draft 2, awaiting the owner, #1221 (2026-12-09). A rethink of draft 1 (80752a2a1) from the ground up, on the owner's word ("rethink with fable. these big decisions are fable work"). Nothing is built. Drawn in `draft.html` beside this file, screens D1 to D12, night and day. Decisions below are the agent's proposals until the owner answers; five questions are left for him (section 9).

# The default scene and its looks

The owner, 2026-12-09: *"there is a weird rig being put in, which was a proof of concept for wiring up instruments, but it is not a useful starter for a scene."* *"also the scene has no scenery and no light, so obvioulsy you see nothing there."* *"do the draft for it and also a draft for how this scene would look like in each look. from script, image, block, 3d, and a customed inked scene from a module look render pass as spore canvas with simple characters, and with a mdoularized character. like we have in our prototype scene."* *"we need to be very thorough on this one."* Then: *"there ink i was asking not just for a image but also a moving image output, a video."* *"for a scene composed for more advanced character stuff we can use the 3d models we already got for some characters."* *"i noticed the 3d editor stage is not running full screen in the background, this is a mistake"*. And on the labels: *"it always says something like gen ai labelled. but that is irrelevant for the ui ... its library picking and in the library we can choose to choose from existing content, upload or create from a spore canvas."*

## 1. What changed from the first draft, and why

| First draft | Now | Why |
|---|---|---|
| The fault is what a new scene holds | The fault is three fallback rules in the core; the starter comes second | The picture of #1183 was not a new scene. It was a scene a canvas made, and it was black because of how the core draws a figure without a model and a place without a set. A better starter alone would not have changed that picture |
| "A figure without a rig is silent, the default voice is added by hand" | Dropped. The rig stays; only what the figure looks like changes | The default voice already plays only on a trigger (owner 2026-11-23, decisions/deck.md:27), and a character without a rig gets the default rig by his word (2026-11-22, deck.md:38). What sounds and what stands there are two things |
| "A mannequin exists in the core" (character_art.rs) | It does not. The core only stores the body preset. The fallback itself lives in TypeScript | `shared/content/src/characters.ts:602-618` picks the mannequin; `deck/space/src/space/mod.rs:845` knows only model or being. A decided rule (2026-10-14) with its only copy outside the core |
| Starter with a doorway wall, a tree, hills, a dusk sky | Floor, backdrop, block. No sky | A tree and a sky are choices of a story. A starter holds what every scene needs before any choice is made. The stage keeps its own ground (RULES H11) |
| The Inspector lists Set, Sky, Light, Figures, Sound | Gone. The light is an object in the tree and on the stage | Owner 2026-12-07: a light in an Inspector field is "legacy specialisation"; scene things are scene objects |
| The scene sits in a box between panels | The stage fills the window on every screen, panels float over it | The owner's correction; RULES H5 |
| "gen-AI" badges on seven places | None. One Library pick, drawn once (D11) | The owner's correction: the Library offers what exists, an upload, or a Spores canvas; a generator is a spore on such a canvas |
| The inked look as a "look slot" drawn inside the Render spore; a still only | A look is a small canvas of its own that ends in one picture; the stage, Frame and Render all use it; still and video | One implementation for the live stage, the still and the clip (RULES A6). The owner's words: "a module look render pass as spore canvas", "our own prepasses with rust modules and spores" |
| The modular character as a flat list of five parts | One rig whose parts are rigs with bodies of their own, hung at spots of a carrier | That is what the reference picture shows and what the core already has (`deck/space/src/rig/body.rs`); section 7 |
| "Camera format 9:16 or 5:8?" | Not a question | A scene camera stores no frame shape (`scene_camera.rs` has none). The shape comes from the slot that frames it |
| Ten questions | Five | The rest are answered by recorded decisions or by the code |

Kept from the first draft: the findings on the old inked storyboards and on other tools (section 3), two open holders, one key light as a scene object, the starter as Library content, the wiring rig as a demo in the sandbox toon.

## 2. Today, and where the weird rig really comes from

**A new scene is empty.** `SceneDocument::new` (`deck/space/src/scene_document.rs:608-630`): one `space` node, no location, no holders, no parts. `new_scene_tab` (`deck/editor/src/tab_view.rs:856-859`) opens it with "new: drag its cast in from the library". Nothing puts a rig into it.

**The rig is how the core draws a member it has no model for.** Four pieces of evidence, by strength:
1. **Seen.** The enlarged picture of #1183 (`Temp/scutoons-shots/1183-realpass/proof-live-night.png`) shows a dome on a stalk with hoops and coloured buttons among the cameras. That is the being: "a deck's running graph as a floating body", node points, hoses, buttons (`deck/space/src/space/being.rs:1-9`, #188).
2. **Proven by a run that is in CI.** Headless scenario `deck/headless/scenarios/32-cast-in-2d.toml:19` expects, on a 3D stage: `character = "catpope", form = "look", drawing = "being"`. The test in `deck/space/src/push.rs:1154` says the same in words: "pictures only: its being".
3. **The rule in the code.** `cast::drawing(form, model)` (`deck/space/src/cast.rs:138-144`): a member in its 3D look is its model when one is loaded, else its being. `Space::drawing` (`space/mod.rs:845`) asks only whether the figure is ready. There is no third way.
4. **Why scene 25 had no model.** Its shots aim at PLF. No model of PLF exists: none in `media/characters/`, none named in `server/db/prod-seed.sql`. So PLF had to stand as a being. Cat Pope has one (`characters/catpope/catpope-regular.glb`, named nine times in the seed); a fetch that fails "leaves the member its being" (`push.rs:240`). Whether his was fetched on the lane's stack I could not see.

**Which rig it is.** A character without a rig of its own plays `character.default` (`scene_resolve.rs:119-121`, `deck/native/rigs/default.toml`); Cat Pope plays `character.catpope`, "the phone deck's test patch as data" (`deck/native/rigs/catpope.toml:1`). The being is that patch as a body. This is the proof of concept for wiring instruments.

**Why nothing else was to see.** A location that names no set plays the neutral staging: "no set, no sound" (`deck/native/scenes/staging.toml`, `scene_resolve.rs:439-451`). Detail draws only what the scene has. The scene had cameras and holders, no parts.

Not proven by a run of mine: I was not allowed to build or start anything. Points 1 and 2 are a real picture and a real test; 3 and 4 are read.

## 3. Findings kept from the first draft

**The old inked storyboard scenes** (`storyboards/style/*.png`, `storyboards/catpope/s1c3/scene-28.json`): a place and a time; one hard key written as words (`key: top-left, height: low, shadow: long`); a white ground with its far part in dots under a black sky; something big behind, the figure in the middle, one thing in front; one to three figures; a camera for each shot.

**What other tools start with** (their own documentation, 2026-12-09):

| Tool | A new scene holds |
|---|---|
| Blender | a cube, a light, a camera |
| Unity | Basic: a camera and a light. Empty: nothing. A project can save its own templates |
| Unreal 5 | Basic: floor, light, atmosphere. Empty Level beside it. The Third Person template adds a mannequin on grey blocks |
| Godot 4 | nothing; the editor lends a sun that is not in the scene, one press makes it real |
| Cinema 4D, Maya | nothing; a lent light until a real one exists |
| Storyboarder | the view of one camera, then plain figures |

The pattern: a camera and one light so the first picture is never black; where the scene is empty the tool lends a light; Empty and a starter are two choices; scale comes from a plain figure and grey blocks, not from finished art.

## 4. Three rules in the core, for every scene

These hold for old scenes, new scenes and scenes a canvas makes. They live in the core, once, the same on every deck and in the creator (RULES A1, A6), and each gets a headless vector.

**Rule 1. What stands for a member** (D10):

| The holder holds | It stands as | Today |
|---|---|---|
| nobody (an open holder) | the blocking figure: the two legs mannequin | nothing |
| a character with pictures, no model | the blocking figure of its persona's body: two legs, more legs, wings | the being of its rig |
| a character with neither model nor picture | Mellow Mantis, as decided (2026-11-21, deck.md:39) | the same |
| a character with a model | its model | the same |
| a placed rig with a body | its body | the same |
| a rig without a body, or a holder set to Being | the being | the being |

- The blocking figure is the fallback the owner decided on 2026-10-14 (decisions/story.md:57-58) and named again on 2026-12-09 ("or actually use a blocking character"). The three files exist: `media/scutoons/3d/mannequin.glb` (67 joints, clips agree, headShake, idle, run, sad_pose, sneak_pose, walk), `mannequin-more-legs.glb` (the fox, clips Survey, Walk, Run), `mannequin-wings.glb`.
- The table `MANNEQUINS` in `shared/content/src/characters.ts` is then a twin and goes (A6).
- The being stops being a fallback. It is what a rig looks like where someone asks to see the rig: in Rigging, on the staging, and where a holder says so. The holder's "Stands as" gets a third word beside 3D and Card. Scenes that want beings (cathedral, conductor) say it on their holders, by a migration (RULES E2).
- The rig is untouched. PLF as a blocking figure still plays the default rig and sings when her text line triggers it.

**Rule 2. A place without a set shows the working floor.** A disc with metre lines, drawn by the editor's stage in every look. It is the editor's mark, like the camera and the light symbols: never in a frame that goes out, never on a deck in a show. A blank may be on purpose (RULES H17).

**Rule 3. A scene without a light is lit by the core's own key.** The renderer already has one: "a soft key light on figures" (`space.wgsl:137`), and the clay look uses it. The rule says so and extends it to parts and unbaked sets, in every look and on every host, so a frame is the same everywhere (A4). The first real light object switches it off. This is Cinema 4D's rule, and it needs no setting.

## 5. The starter: what a new scene holds

A starter holds what every scene needs before the author has decided anything, and each thing is a regular scene object that one press removes (D1).

| It holds | As | Why |
|---|---|---|
| Floor | a surface, 12 m | something to stand on and to catch shadows |
| Backdrop | a surface, 4 by 3 m, behind | "something big behind": catches the figures' shadows and gives the camera depth |
| Block | a model at seat height, in front | "one thing in front"; a second scale beside the figure |
| Key light | a light object (`PartContent::Light`, #1187): from the top left, low, hard, warm white, every shot | the storyboards' default key; an object like any other |
| Camera 1, shot 1 | 35 mm, eye height, wide on both | "Through the camera" shows a picture at once. No frame shape of its own |
| A and B | two open holders at the left and right spot | two figures give a relation and an eye line; a use fills them by a Library pick |

Not in it: sky, hills, a tree (choices of a story; the stage's ground stays, H11); sound, a song, a rig (an open holder has no rig, so nothing sounds; the tempo is the show's); materials.

**Content, not code.** The Starter is a scene in the Library, shipped in the Factory bundle, read only, changed through a copy (MODULES.md, the user contract). RULES A4 and E3 rule out a scene as a constant in the core. Which scene New starts from is named by the nearest level's bundle, as masters are (MASTERS.md rule 4, decision 5), so a universe or a toon can name its own. A new scene is a **copy** with the note "started as Starter v1", not an instance: a starter that moves on must not move scenes that grew out of it. "Empty scene" is the second line of the New menu (D12).

**Where a canvas meets it.** The master "Script to scene" takes the Starter as the scene its driver blocks into, so a made blocking has a floor and a light from the first run. Rules 1 to 3 cover what it leaves open.

**The instrument wiring** becomes a rig in a bundle "Demos" in the sandbox toon (SANDBOX.md's rule), beside the combined rig. It is reached from the Library and never put into a scene by default.

## 6. The one pick (D11)

Every place that takes content is a Library pick: a holder, a part's model, a picture slot, the song, a look, a rig part's body. The Library has three ways, on one level: **take what exists** (the tiles), **Upload**, **Weave** (a Spores canvas that makes it; TRANSFORMS.md 6). Canvases are tiles among the rest, grouped by bundle; "fits" filters by what the place takes; a canvas comes as an instance or a copy. A generator is a spore on such a canvas. No screen carries a label for it, and no other way in exists (MASTERS.md rule 1). On every screen an empty place is the dashed slot with the Library's icon, a filled one shows what it holds.

## 7. The same scene in each look

| The owner's word | Screen | What it is |
|---|---|---|
| script | D2a, D2b | the piece Script, the story scene's canon: place, figures, what they do; for the rig its parts and its sound cues |
| image | D3a, D3b | the piece Sketch: a picture in a slot, standing on the stage |
| block | D4a, D4b | a scene in the look Blocking: grey clay, the key light, the working floor's metre lines, clips held (LOOKS.md 8, 9) |
| 3D | D5a, D5b | the same scene in the look Detail: everything it has |
| inked, a still | D6a, D6b | the piece Still, made on its canvas by Frame in the look Ink |
| inked, a video | D7 | the piece Video, made on its canvas by Render in the look Ink |

a is the simple cast: two blocking figures. b is the advanced cast: Cat Pope's own model and the combined rig.

### The look Ink (D8)

**A look is a small canvas of its own that ends in one picture.** The core hands it the scene's passes: lit, depth, normal, object id. A picture module turns them into the frame. Ink is the first: line where one thing ends or a surface turns, black where the key does not reach, dots on the far floor.

How it fits what is written:
- **LOOKS.md.** Blocking, Previs and Detail stay the three built-in looks, fixed plans in the core. The owner's thought of 2026-12-03 ("a module slot later for looks so we can create our own prepasses with rust modules and spores") is this canvas. On the stage a Library look is a pill after the three. A pick's stored `look` takes the three words or a look's Library address; the type stays one type, generated (A6 [contract]).
- **The slot model** (MODULE-EXTENSIONS.md 3, decided 2026-11-16): a scene has a picture slot, "a WGSL fragment on the render thread". Ink is a picture module on it. Declared, not built; this is its first use.
- **RULES L5.** "Toon edges on a screen come from a prepass (depth, normal, object id) and an edge pass over it." The same prepass, built once, in the core. Ink is the edge pass with a threshold. A laser gets nothing from it; a laser draws geometry.
- **RULES L6.** The module is Library content in WGSL. Sound reaches it as values: its Line and Hold are ports like any module's, so the song's level can thicken the line and the show clock sets the hold (A10, audiovisual).
- **RULES A1, A6.** One implementation in the core, native and wasm. The pill on the stage, the Frame spore and the Render spore use the same canvas. The creator's `sin-pass.ts` is the twin that goes.
- **RULES L1.** The prepass is a listed gap ("depth + normal + id, an edge pass; full first", RENDER-TIERS.md). This ticket is the scene that needs it.
- **RULES L7.** Not decided here, and question 3 asks: what a lean deck does with Ink. Until #921 and #922 are answered the proposal builds on the full tier inside the one wgpu renderer and a lean deck refuses the look by its name (L3). No second pipeline, no second GPU layer.
- **TRANSFORMS.md 2 and 7, MASTERS.md.** Frame and Render are the built-in spores; "the Render spore draws in whatever look it is set to". The look is a value of the spore, so setting it on an instance is an overwrite, not a copy (MASTERS rule 7 names "a look"). "Inked still" and "Inked video" are two masters in the Factory bundle, one output each (rule 2).

### Still and video, and why the video holds still

- **The still is one frame of the video.** Frame at a time and Render at that time give the same pixels: both step the show clock and draw in the core, never in real time (RENDERED-VIDEO.md 3). One golden covers both (A4).
- **Nothing in the look is random or tied to the glass.** Line comes from depth, normal and object id, which move only when things move. Tone (the dots) lies on the thing it shades, anchored by its object id, so it does not swim under a moving figure or a moving camera. The other way, dots fixed to the frame like print, is question 4.
- **A held line is a value, not noise.** "On twos" holds line and tone for two frames from the show clock while the figures still move at the clip's rate. The same stretch gives the same clip.
- **Lines thinner than a pixel flicker.** The prepass and the edge pass run above the clip's size and are brought down once.
- **A generator must not redraw frame by frame.** On the canvas a redrawing spore takes the whole clip together with its depth and line passes, which Render gives as outputs (D7, the dashed spore). The same passes serve toon edges on Detail and the control videos RENDERED-VIDEO.md waited for.

**What is a stub today.** A run on a slot's canvas ends as "the failed, honestly marked version": `deck/spores/src/results/story.rs:887-896` ("the render backend is still a stub"). Render needs #1121's capture in the core and its encoder adapter. So the order is: the prepass and Ink on the live stage (visible at once, needs no backend), then Frame, then Render.

## 8. The combined rig: how the modularized character is composed (D9)

**What the reference picture shows** (`reference-combined-rig.jpg`). A thing that hangs: a hook and a bead; a ring of porcelain arcs joined by metal collars, two of them glowing red, two of them blue glass orbs; in the ring a split cup with a sleeping sphynx head; under it a blue lens on four cross arms; left a chalice, right a sphere with two red eyes, each with a small bell; from the orbs two bells on bead strings; below everything the great bell with relief faces and a clapper. It is the being's own idea as a made object: node points are porcelain bodies, links are arcs and strings, parameters are beads and lenses, the head sits in its cradle.

**What it is in the core.** One rig, placed at a spot in the air. All of this exists:
- A rig has a **body**: a model, a height, and **pores**, controls that sit on triangles of the body (`deck/space/src/rig/body.rs:12-36`).
- A rig carries **other rigs at named spots** of its body, so a part rides where its spot is (`body.rs:7-8`).
- "Body parts are module rigs, the building stones of our scutoons" (owner 2026-11-23, deck.md:26); rigs nest "so i can attach ever more audio visual modules to create the logic for body parts of creatures" (2026-11-09, deck.md:348).
- A rig can stand in a scene by itself (`deck/headless/scenarios/46-placed-rig.toml`).

| Part | Body (its own model) | Hangs at | Modules | Signals |
|---|---|---|---|---|
| Ring | the arcs, collars, orbs | the scene's spot | a light on the red joints | control in |
| Head | the sleeping head in its cradle | ring, cradle | a voice (`cathedral_voice`, from Cat Pope's rig) | audio out, its mouth by control |
| Lens | the lens and its arms | ring, centre | a camera | picture out, to a shot or a screen |
| Chalice | cup and stem | ring, left | a voice with a small bell | audio out |
| Censer | sphere with two red eyes | ring, right | a walk that leads the bells | control out |
| Small bells, 2 | bell | under chalice and censer | voices | audio out |
| Outer bells, 2 | bell on a bead string | ring, the orbs | voices, struck by an arp | event in, audio out |
| Great bell | bell with reliefs | ring, bottom | a drone (`drone`, from Cat Pope's rig) | audio out |
| Clapper | ball under the rim | great bell | strikes on a text line or the clock | event out |

Inside, on its Spores canvas: the show clock into an arp, the arp into the bells; a text line of the character into the head's voice; all sound into an ear, the ear's level into the ring's red joints and the head's mouth; all sound into the rig's bus; the lens's picture out. The tree, the stage and the canvas show one network (MODULES.md: one network, not three).

The being and the combined rig are the same thing at two states of finish: the being is the body a rig has while its parts have none of their own.

In each look: the script names its parts and its cues (D2b); the sketch draws it (D3b); Blocking shows every part as a clay volume (D4b); Detail shows porcelain, glass, metal and the joints lit by its own sound (D5b); Ink draws it like everything else, because the passes know depth, normal and object id, not what a thing is (D6b, D7).

**Which existing models serve the advanced cast.** Files in the local `media/` (a dev copy; production is the source):
- `media/characters/catpope/catpope-regular.glb`: Cat Pope, skinned, 19 joints with the robe bone, the storyboard's joint names, no clips. The same bytes as `deck/space/tests/fixtures/catpope.glb`. His idle is `characters/animations/catpope-idle.glb` in the seed (test copy `deck/space/tests/fixtures/catpope-idle.glb`). **Used in the b screens.**
- `media/characters/catpope/catpope-human.scan.glb` and `catpope-silikon.scan.glb`: one file twice (same hash), a scan, 40,000 triangles, 25 joints.
- `media/characters/catpope/catpope-mountaintiger.glb`: the stand-in tiger, 742 triangles, no skeleton.
- `media/characters/yellowmouse/yellowmouse-regular.glb`, `media/characters/toptoy/toptoy-regular.glb`: skinned, 18 joints, no clips.
- The seed names more that are not in the local copy: `characters/mellowmantis/mellowmantis-regular.glb`, `crow-fox`, `crow-wolf`, `crow-lizard`, `giantpopstar`, `passerby`, `pinkperv`, `yellowbeatl`, `billthefrog`, the `.v2` files of Cat Pope, and `characters/takeyari-drum/takeyari-drum-regular.glb`, the one body part that exists as a model.
- For the combined rig: the head can be cut from Cat Pope's model. The ring, the lens, the chalice, the censer and the bells have no model. Each is a Library pick (section 6): an upload from an artist, or a canvas that makes a model from the reference picture.

## 9. Questions for the owner

1. **A character with pictures but no model stands in 3D as the blocking figure, and the being shows only where a holder asks for it?** Recommended: yes. It joins your two decisions (the mannequin of 2026-10-14, Mellow Mantis of 2026-11-21) without a third rule. The other way: keep the being as the fallback, and scene 25's picture stays as it was.
2. **The starter's scenery: floor, backdrop and block?** Recommended: these three, plain, no sky. The other ways: floor only (barest), or a set from a story (then it is a demo, not a starter).
3. **Build the look Ink now, on the full tier, and let a lean deck refuse it by its name until #921 and #922 are answered?** Recommended: yes, in this order: the prepass and Ink on the stage, Frame, Render. It is the first use of the prepass RULES L5 names. The other way: wait for #921, and the inked look stays a drawing.
4. **Where the dots lie: on the thing, or on the glass like print?** Recommended: on the thing, so the video holds still. Print dots are a second value of the same module for stills.
5. **Which scene is "our prototype scene"?** I read it as the three crows rave, whose drum machine wears the Takeyari node as its body (#794, `deck/native/scenes/sandbox/crows-rave.toml`). If you meant another one, the combined rig's first part should be built from that.

## 10. The screens

| Screen | Shows |
|---|---|
| D1 | the starter in the Scene workspace, the key light selected as an object |
| D2a, D2b | as its script |
| D3a, D3b | as an image, a sketch |
| D4a, D4b | as blocking |
| D5a, D5b | in 3D, Detail |
| D6a, D6b | inked, a still: the stage live in the look Ink, the Still slot's canvas |
| D7 | inked, a video: the Video slot's canvas, the clip on its lane |
| D8 | the look Ink, inside: the scene's passes, the module, its ports |
| D9 | the combined rig in Rigging: tree, body and canvas of one network |
| D10 | what stands for a member: five holders by rule 1 |
| D11 | the one pick: the Library with its three ways |
| D12 | where the starter and the demos live: the New menu, the bundles |

Open `draft.html?s=D4b`, `&theme=day` for day; arrow keys step, T switches day and night. Pictures, each looked at: `C:/Users/Nutzer/AppData/Local/Temp/scutoons-shots/1221-default-scene/` (34 files).

Shapes the kit lacks (RULES H13), marked as new: the look pill for a Library look after the three built-in ones; the third word "Being" in a holder's "Stands as"; a spore whose outputs carry small pictures ("Scene passes", D8). Everything else is kit: panels, pills, chips, tiles, the spore boxes of U17 and U18.

The pictures are drawn by code in the draft, to show the composition and the looks. They are not renders: the porcelain, the mannequin and Cat Pope are stand-ins for the models named above.

## 11. Not found, not proven

- A run of mine that shows the being on scene 25. I was not allowed to build or start anything; section 2 says what is seen, what a CI run proves and what is read.
- Whether Cat Pope's model was fetched in #1183's real pass.
- A scene named "prototype scene" (question 5).
- Whether production holds a model for PLF that the seed of this checkout does not.
- A cost for the prepass on the X1. RENDER-AUDIO-BUDGET.md is the place; it has to be measured before the build ticket is cut.
