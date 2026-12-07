Status: first draft, 2026-12-07, written on the owner's word ("okay, write down the plan. this can be enough for the first draft"). Ticket #1173, epic #1069, stage H. Builds on TRANSFORMS.md and changes it in five places (section 6). Drawn in draft.html U16 to U19 and playable in canvas-flow-prototype.html. Nothing is built. Round 2 the same day: the owner answered six of the decisions and gave the direction for the seventh (section 7). None is open. The thirteen units are filed as #1175 to #1187, sub-issues of #1069; the annotations epic is #1174.

# MASTERS: master canvases, instances and own values

## 1. The owner's words (2026-12-07, in order)

1. On a prompt field in the shot's Inspector: *"prompt in the inspector is wrong. prompts are part of the spore canvas. a scene output with a canon input and a prompt spore on it."*
2. *"one mechanism for all. not a second layer of generation."*
3. *"so we can prepare a spore canvas preset. for new shots. we just need to figure out the exact flow that matches our slots canvas idea."*
4. *"the canvas will be somethig we can of course have generated from mcp but also manually assemble with adding spores with character references, canonical and additional prompts that feed in to a driver or just a set of instructions for a deisgner, and than outputs a pick. laso scenes can just be uploaded as well."*
5. *"think this through with canonical input optional hand drawn sketch uploaded and output a 3d blocked scene."*
6. *"i assume a canvas each with a pre configured canvas we can built upon. i assume once we change something on the canvas it needs ot become a copy,before it is just an instance of a bunch of "master" canvases we keep across the univers, in a bundle."*
7. *"ehat id the compare picture for? keep it simple"*
8. *"can there be a spore that is a placeholder for exmaple the slot it is for? so relative to the context?"*
9. On the Inspector beside a canvas: *"here the ui is not convincing. please make it more conclusive and less techy. and no duplicates."*
10. *"wildcard spores! or variables for the text prompts. we got a system already for text boxes and such. for i think thats what these master canvases need."*
11. *"we need a mechanism to turn a canvas not just to an instance a clone but also a new master."*
12. *"do we have multiple output spores? rethink the spores canvas when it creates for example and we should wire this up for the proof of this stage, a scene consisting of n many shots, the shots are a set off look blocked, and created by an llm driver for example fable or astra or uploaded...so i assume we would need variation of a spore canvas and in each shot slot we can run a slightly diffferent prompt but need to keep persistency to the others."*
13. *"bundles have to be definable. so we can organize them over time."*
14. *"think one last time, that this type of canvas behavior is universal."*
15. On whether a change makes a copy: *"depends of the change. of course we are following classical object oriented inheritance. so a parameter change may not be complete new class, right?"*
16. On the driver for the proof: *"mcp is fine at this point."*
17. On the view: *"not sure, need a bit of context to decide"*
18. On the shot's light: *"well, it really depends. its a element like any other. so instances or shots can overwrite the parent"*
19. On bundles: *"bundles are universal, but we have no concept yet how to scope bundles. maybe some bundles are only useful in certain workspaces or for a specific toon. how do we keep granularity"*
20. On a master changing under its instances: *"i believe if we use a similar behavior as with the presets we could be fine?"*
21. *"perhapse we need a similar accept changes dialog like for the other cases where cloneing and instancing is an issue across the app"*
22. On the view: *"the view. for now we do this. makes sense."*
23. On the light drawn in the shot's Inspector: *"but light in the inspector is kind of weird, since a light is a scene object and not part of the scene or shot itself to be displayed there. this is legacy specialisation. we do use the regular scene editors capacities."*
24. On the shot's review and note: *"review and note... i believe we also leave this out at this point. for me i think it is better we file a whole new epic which we put in the next order. annotations which we already started in the spores canvas, but might think about extending across the app. this will be a good way to communicate across the team, and have dicussions and also have drafts reviewed. and accpeted or rejected. so a universal system across all workspaces and the browser app makes somewhat sense to me."*
25. *"afterwards file the 13 units as tickets and add the epic to the current order. let devin handle delegation to the lanes. so i can just pass an update prompt from here manually"*

## 2. The rules

1. **One mechanism.** Whatever is made comes from a spore canvas, or is uploaded into its slot. No prompt and no other generation input is a field of a shot, a scene or a panel.
2. **One output for a canvas.** A canvas ends in one output spore, and that is its slot. There are no canvases with several outputs. Count what comes out: one blocked scene is one output however many shots it has; five shot pictures are five outputs, so five canvases.
3. **Masters and instances.** A master is a canvas kept for reuse. A slot's canvas starts as an instance of a master: it shares the master's weave (spores, wires, fixed settings). Its own are its source, its values (rule 6), its overwrites (rule 7), its runs, its versions and its pick. As a rig's preset is used (MODULES.md, the user contract of M3): an instance is pinned to the version of the master it took. When the master moves on, the instance stays as it is and shows that it is pinned to an older version; taking the newer one is a deliberate pick, which keeps its own values by their names and says which no longer apply. Results are not made again by themselves. A shipped master is read only, marked as such, and is changed through a copy. Taking a newer version goes through the one accept-changes review the app has for a variant and its base (U8, #1105): what the master changed is listed, and each change is taken or left, with take, ask or never as the setting.
4. **Bundles.** Masters are kept across the universe in bundles. A bundle is a named set of masters that the owner makes, names and fills, and that says which master a new slot of each kind starts with. A bundle is defined once, for the universe. Its scope is in section 7, decision 5.
5. **Wildcard spores.** A spore can stand for something relative to where the canvas is used: this slot, this shot, this scene's canon, its sketches. A master holds wildcards; each instance resolves them from its own slot. A wildcard can only point at what the slot's context has (the shot, its story scene, the chapter, the toon).
6. **Variables and own values.** A prompt takes variables in braces, read by the core's one text engine, the same as text boxes. Some come from the context (`{action}` is the shot's action). Others are the master's own (`{extra}`), and each use sets its values without becoming a copy. Where the output has parts, a value is set for each part: one line for each shot.
7. **Inheritance, as in classes.** A master is the class and an instance inherits from it. A child can overwrite what its parent gives it and stays what it is: an instance that changes a parameter (a prompt's text, a driver's setting, a look) holds an overwrite over its master and still follows it everywhere else. The same holds down the line for whatever is based on something else. A changed parameter is not a new class. A spore added to an instance lies over the master as an added entity lies over a base, and the instance still inherits. A new class is a change to the master's own weave (taking out or rewiring its spores): that canvas becomes a copy, its own from there on, or a new master (rule 8). Taking an overwrite back gives the parent's again.
8. **A new master.** Any canvas can be made a master in a bundle. The canvas it was made from becomes its first instance.
9. **Inputs that may stay empty.** An input can be optional (a hand-drawn sketch). The canvas runs without it.
10. **Driver, instructions or upload.** What makes the output is a driver spore (gen-AI or built-in), or instructions for a designer whose upload lands on the canvas as a version, or a file uploaded into the slot with no canvas. All three give the same kind of result.
11. **A run never overwrites.** Each run is a version on the canvas and the pick points at the one the slot holds (TRANSFORMS.md 2). For an output made of parts, a run can be for one part: it writes only that part and takes the rest from the picked version. Names in the output stay the same from run to run (figures by character, cameras by shot), so picks, keys and what is based on it hold.
12. **The Inspector beside a canvas** shows what is selected and repeats nothing the canvas or the tab says. On a spore: the values set here. On a version: the result and how it came about.

## 3. Is it universal?

Checked against every kind TRANSFORMS.md 3 lists. The rules hold for all of them, with two qualifiers.

| Made | Outputs | Parts | Notes |
|---|---|---|---|
| a scene (blocking) from a script | one for a story scene | shots: a camera and the moves in its stretch | the proof case (section 5). One line for each shot |
| a scene for a show's row from a video | one | none | a whole run |
| a webtoon scene from a scene | one | slices | as the blocking: one line for each slice, a slice runs alone |
| a slice's picture | one for each slice | none | n instances of one master |
| a shot's picture (still, sketch) | one for each shot | none | n instances of one master; refuses to run before the shot is blocked |
| a video from a scene, a still or a webtoon scene | one | none | built-in spores (Render, Animatic, Scroll) run whole |
| a script from a webtoon scene, a song from a video | one | none | variables such as the tempo come from the context |
| an experience scene | one | its items | a scene like any other |

- **Qualifier 1, running a part.** Only an output made of parts can run one part alone, and only with a driver that can write one part. A file (a video, a picture, a song) is always made whole. The built-in spores make files, so nothing changes for them.
- **Qualifier 2, a wildcard needs a slot.** A master opened from the Library has no slot, so its wildcards stand for nothing and it cannot run there. TRANSFORMS.md 6 says a collaborator can open the shipped example and run it; that holds only for a canvas with no wildcards. Proposed: from the Library a master is edited, and to run it you pick a slot to try it on.

Where it is the same idea under another name: a rig's preset with own values (#1144). A master with own values is the canvas's form of that. The two should use the same words on screen.

What does not fit and is left out on purpose: a canvas with several outputs, a prompt stored on a shot, and a compare step between a run and the picked version.

## 4. What exists and what this changes

Built (#1114 closed parts, #1153, #1154): the slot with Upload and Library, Weave, canvases as Library tiles, instance and clone, the shipped "Scene to video" canvas, Keep and Run again. `deck/editor/src/story/canvas.rs` refuses a change on an instance with "Clone it first". The core's text engine reads braces (`deck/story/src/expr`, `evaluate_text`).

Not there: masters as such, bundles, wildcard spores, variables in a prompt spore, own values, optional inputs, a run for one part, the Inspector's values beside a canvas, a driver that writes a scene.

## 5. The proof of this stage

Story scene 25 with its five shots. Its Blocking slot takes the master "Script to scene" as an instance. One run blocks all five shots into one scene with five cameras. Then one shot gets its own extra line and runs alone; the other four are untouched. Then a shot's picture is made from that blocking on an instance of "Shot picture". Uploading a scene instead works beside it. The prototype plays exactly this.

## 6. What changes in the papers

- **MODEL.md line 100:** a shot's items are its action and its view. The prompt goes; dialog is the slices'; the light is an object of the scene; review and note are left out and belong to the annotations epic (#1174).
- **TRANSFORMS.md 6a.1:** "Clone it first" goes. A parameter change is an overwrite on the instance; only a change of the weave makes a copy (rule 7).
- **TRANSFORMS.md 6a:** an instance's own gains its values. "Clone" is "copy" on screen.
- **TRANSFORMS.md 6:** canvases in the Library are grouped by bundle; a new slot starts with its bundle's master instead of an empty Weave. Weave stays for a canvas from nothing.
- **TRANSFORMS.md 2:** wildcard spores, optional inputs and a run for one part are added.

## 7. Decisions

**Answered by the owner, 2026-12-07**

1. **A change and a copy:** it depends on the change, by classical inheritance. A parameter change is an overwrite on the instance, not a new class (rule 7).
2. **The driver for the proof:** your own Claude through the MCP, as RULES G2 has it. No model is called by the app at this point.
6. **A master changes under its instances:** as with presets (rule 3): the instance is pinned to its version, shows that a newer one exists, and takes it only on a deliberate pick.
4. **The light:** a light is an object in the scene, like any other, edited with the scene editor. It is not a field of a shot or a scene, and the shot's Inspector does not show it (the owner corrected the draft: a light there is "legacy specialisation"). Where a variant or a shot needs another light, it overwrites that object as it overwrites any other. The light the stage reads from a shot today (#1130) is the old storyboard's and is carried into a light object.

5. **The scope of a bundle** (the owner: "Yes, that scope"), with the same inheritance as everything else:
   - **Defined once.** A bundle exists for the universe, so any toon can use it.
   - **Used by a level.** The universe, a toon and a chapter each name the bundles they use. A lower level inherits its parent's and can add one or leave one out. A new slot starts with the nearest level's master for its kind.
   - **Workspaces need no rule of their own.** A slot lists only the masters whose output fits it (built: "what fits is shown"), so a show's row never offers a shot's picture master. What a workspace sees follows from its slots.

3. **The view** (real, belief, narration, memory): story data on the shot, read by a canvas as the variable `{view}` (the owner, after the context: "for now we do this. makes sense."). It says whose perspective a shot is (workflows/scenes/storyboard.md, "Personas, looks and perspective", owner 2026-10-09): real is what happens, seen from outside; belief is what the character sees (PLF sees a tiger); narration is Cat Pope from the future speaking to the reader; memory is the past. It decides in which persona a character appears in the shot, so it is read by the blocking and by a picture alike.

**Taken as the direction**


7. **One review for all** (the owner: "perhapse we need a similar accept changes dialog like for the other cases"; taken as the direction, not yet a firm yes): wherever one thing follows another, the same accept-changes review is used. A variant and its base have it (U8, #1105). An instance and its master get it (rule 3). An added spore still inherits; only a change to the master's own spores or wires makes a copy (rule 7).

## 8. The plan

In this order. Each unit is one ticket, filed 2026-12-07 as a sub-issue of #1069.

| Unit | Ticket | What | Needs |
|---|---|---|---|
| 1 | #1175 | Papers: MODEL.md and TRANSFORMS.md changed as in section 6 |  |
| 2 | #1176 | Core: wildcard spores, resolved from the canvas's slot |  |
| 3 | #1177 | Core: variables in a prompt spore through the one text engine; own values on the instance, for each part where there are parts | #1176 |
| 4 | #1178 | Core: optional inputs |  |
| 5 | #1179 | Core and Library: masters with versions, an instance pinned to one; bundles, and which a level uses; a new slot starts as an instance of the nearest master for its kind |  |
| 6 | #1180 | Canvas: an instance's overwrites and added spores over its master, marked and taken back; the review when the master has a newer version, the one of #1105; a change to the master's own weave makes a copy; new master; the tab's menu | #1179 |
| 7 | #1181 | Inspector beside a canvas: the selected spore's values, a line for each part; a version's result | #1177 |
| 8 | #1182 | A run for one part: the picked shot or all, only that part written, names kept | #1177 |
| 9 | #1183 | The master "Script to scene", its driver through the MCP; the proof on story scene 25 | #1176, #1177, #1178, #1179, #1180, #1181, #1182, #1186 |
| 10 | #1184 | Story: the shot's Inspector (action, view, its picture slot) and the Action lane (U16) |  |
| 11 | #1185 | The master "Shot picture": Frame, a driver, the chain from the blocking | #1183 |
| 12 | #1186 | MCP: read and write a canvas, so one can be made from the MCP | #1179 |
| 13 | #1187 | The light a shot stores becomes a light object in its scene (the light part of #1137, closed), edited with the scene editor; the stage stops reading it from the shot |  |

Units 1, 2, 4, 5, 10 and 13 need nothing first. Devin delegates them to the lanes (the owner, 2026-12-07).

A rule for all of it, from the owner's correction on the light: no special fields for what the scene editor already edits. What is in a scene is a scene object, and Story shows only the story's own.

Left out on the owner's word and filed as its own epic, #1174: a shot's review and note. They are a case of annotations across the app (notes, discussion, the review of drafts, accepted or rejected), not fields of a shot.
