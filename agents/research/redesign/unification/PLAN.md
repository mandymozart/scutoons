Status 2026-12-03: plan agreed; the model is in **round 2, accepted by the owner 2026-12-02** (representations, canon as a mark, a pick per storyfront – "The model, round 2" below, pictures `draft.html?s=U1` … `U9`, all redrawn on it). 50 tickets under #1069, recut 2026-12-03: #1073–#1116 and #1119–#1124; the check #1118 is dropped. Nothing built. Round 1's section and the stage table's words "canon" and "storyfront side" are kept as written and read through round 2.

# Deck Editor Unification – the plan

## The model the plan builds – round 1 (superseded by round 2 below, 2026-12-02)
- **One editor.** The deck editor is the editor; the creator shows it through wasm, as it shows the Spores canvas. The workspace is **Story**, the fourth beside Scene · Rigging · Show.
- **Levels:** toon › seasons › chapters › story scenes › shots › slices. The chapter is the story's root.
- **A story scene is a container:** its **canon** (script, blocking, sketch, still – what the story depends on; one plain scene with its cameras) and its **storyfronts** (webtoon, experience, show – what faces the audience). A shot is the story's item and points at a camera shot of the canon's scene.
- **A storyfront starts from the canon:** it uses canon pieces as they are (they follow) or assets made from them, places cameras how it likes, takes the canon's keys, overwrites single keys, adds entities with their own keys. A changed or deleted canon key under an overwrite leaves the storyfront's key, marked. What reaches a storyfront when the canon advances is a setting per kind of change. Published stays published until the next publish.
- **One timeline** for the whole chapter, opening inside it (scenes → shots → slices → keys); any entity of the scene tree, every Inspector field can be keyed; one curve type (Step · Linear · Bezier · Ease; Normalise, Reduce, Smooth, Retime). Time and beats on the ruler; a timing is carried down and the level nearer the storyfront wins.

## The model, round 2 – accepted 2026-12-02
The owner: *"we need to redraw all of the design and the one model i believe"*. Accepted the same day: *"all other lines i accept. redraw all that is nessecary"*, with line 5 corrected by him. The lines are the agent's wording of his words (U9, `draft.html?s=U9`).

1. **A story scene holds representations**, one list, in any medium: a script, a song, a sketch, a still, a rendered video, and scenes (a blocking, a webtoon scene, a deck scene, an experience scene). None has to exist before another; a creative starts in any medium and a gap is filled when it is needed.
2. **Canon is a mark**, not a layer: it sits on what the others start from, and it can sit on a scene. When the mark moves to another representation nothing else moves: "based on" stays where it is, and the mark only says what new work starts from and whose changes are reviewed first (the owner, 2026-12-03: *"Yes, nothing moves"*). **Exactly one mark per story scene** (the owner, 2026-12-03: *"Exactly one"*; the agent had drawn two and recommended several). His word for it the same day: the **origin** – *"origin, so only one. we can move it around. anytime. so it just means, the others can be altered or have to follow at some point or may."*
3. **"Based on"** runs from any representation to any other: take, overwrite single keys, add; an overwritten key under a changed base holds with a mark; the setting per kind and the review of changes run along "based on".
4. **A storyfront picks**: per storyfront – webtoon, show, experience – a list of the representations that stand for the story scene there. Publishing stays with the pick; published stays published.
5. **A scene is a scene – except the webtoon's.** The owner, 2026-12-02, on this line: *"a webtoon scene has slices renderers horizontal and vertical. that is a difference."* So a webtoon scene is not only a scene with another rendering goal: it has slices, and they are rendered horizontally or vertically. Decided the same day (*"Its own kind"*): a webtoon scene is a kind of its own – an ordered list of slices with its renderer; a slice can show another scene through a camera, a still or a picture (that last part is the agent's wording). Open: whether horizontal and vertical are two renderers of the same slices or a choice per scene. For the others: a deck scene, a blocking and an experience scene are one scene format; what differs is what is placed in it and how it is rendered – the **rendering goal** (blocking, previs animation, detailed 3D). An experience scene is a scene with an experience item – a target, a surface or a geo location marker (the owner's hope; needs #1118 and reaches into #482).
6. **Lanes for what plays in time:** the song and the rendered video lie on the timeline beside shots and keys.

**What round 2 changed (done 2026-12-03):** U1–U8 are redrawn, the texts of #1081–#1088 and #1094–#1106 carry a round 2 line (#1081 rewritten). In the drawings (the Story panel's switch becomes a filter of one list, perhaps with "All"; the Inspector's "Canon" and "Storyfronts" sections become one list with marks and picks; U5–U7 become one screen per kind of scene rather than per storyfront; U8 follows "based on"). A, B and C2 are untouched: the curve, the timeline widget and the sequence core do not depend on it.

**Settled 2026-12-03, #1088 closed** (*"Yes, close it"*): which of a storyfront's several picks plays answers itself – the webtoon reads its picks in order, a show's row names one, an experience plays the one whose target is found. **Open in round 2:** whether the screen says origin or canon. **Settled 2026-12-03:** the choice between blocking, previs and detail is kept in both places, as a switch on the stage and saved with a pick (*"Yes, both"*). **Settled 2026-12-03:** the filter is a dropdown, visually reduced (*"make it dropdown a reduced in visual in your faceness"*) and universal: one filter icon in the tree's actions footer, in every tree, filled from the types the context holds (*"we need a unviversal place like some filter icon in the actions footer … so this is not just for the story workspace"*) – a kit matter, no ticket yet; and no "+ add" rows in any tree: the footer's plus adds by the level that is picked (*"this + add something we wont need anywhere"*); the 8th Wall check #1118 is dropped (*"drop it"*). Further open: what "capture" hands a generator for a video; whether today's shots stay a level between story scene and representation.

## Stages
Each stage ends in something the owner can open. The tickets of all stages were cut on 2026-12-02 (the owner: *"All stages"*); the far ones (G, H) are coarse and get cut finer when their stage is next.

| Stage | What is built | Ends in | Needs first |
|---|---|---|---|
| **A · The curve** | the core's one curve type (keys, handles, the four modes) and the five tools, with the DOP's moves and takes read through it (`deck/space/src/space/dop`: `moves.rs`, `take.rs`, `track.rs`) | tests; a recorded take reduced to a few keys in the DOP panel | – |
| **B · The timeline widget** | deck-kit's timeline: lanes, clips, a key row, the playhead, the ruler in time · beats · both on the core's tempo (`deck/core/src/tempo`), snapping; the curve editor opened from a lane. First use: the Media tab's trim line (`deck/editor/src/media_tab.rs`) | the Media tab on the kit's timeline; `/kit` page | A |
| **C · The data: story scene, canon, storyfront** | **one model** (owner 2026-12-02: *"One model !"*), in `shared/content` and the core: a chapter's story scenes, each with its canon (shots, the canon's scene) and its storyfronts; today's chapter groups become the webtoon part and today's storyboard document the canon, **by migration** (dry run and row counts first, staging, production on the owner's word – `[migrations]`). The story scene keeps the chapter group's address (`chapter:<n>.<id>`, #706). New in the scene format: a scene **based on** another with overwrites, keys as data (taken · overwritten · own · marked), the setting per kind – this epic owns that part (the owner, 2026-12-02: *"#1069"*). The reader and the published chapters must read the same after it | Cat Pope chapter 3 migrated on staging and read back unchanged in the reader; scene 25 opens as one story scene | – (parallel to A, B) |
| **C2 · The sequence core** (proposal after U4, 2026-12-02 – the owner: *"the sequence core is still very much present"*; *"Wasm in the reader"*; read as wanting it built, the agent's reading, not confirmed) | in the Rust core: sequence, step, cursor, `next()`, `window()` over C's model (scenes/CONCEPT.md §3 and §5 of 2026-11-20, never built); adapters for the chapter, a show, an experience; the conductor's GO-next and a deck's fetch use it; the editor's playhead is a driver; **the reader runs the same core as wasm** (decided 2026-12-02), its `nextStep()` and lookahead in TypeScript go | core tests with vectors: a chain, an authored end, the next chapter, GO, a fired row, a found target; every show test still green; the reader walks a chapter on the wasm core, its first load measured before and after | C |
| **D · Story, canon side** | the Story workspace in the deck editor: the Story panel (scenes, shots), the canon's scene on the stage with its cameras (the DOP), the Inspector (slot, canon steps), the timeline with scenes, shots and the canon's keys; an animatic plays | U1 running native, then in the creator through wasm | B, C |
| **E · Story, storyfront side** | the switch Canon · Webtoon · Experience · Show; a storyfront's keys over the canon's (U2), added entities, marks, the review of the canon's changes; the show's rows fire the show storyfront's scene | U2 running; a show row playing a story scene's show scene | D |
| **F · The creator's Storyboard goes** | variants and compare, handheld on the core's take (#662), output / export moved or dropped by decision; the Svelte storyboard, its three.js view and `@scutoons/ui` Timeline removed | one editor for the story | E |
| **G · The slice editor** | the webtoon storyfront's slices, lettering and the page on the same strip | the Svelte slice editor removed | F, the text engine #775 |
| **H · Generation** | the one slot and the one spore canvas at every slot of the canon and of a storyfront | no generate panel beside the canvas | #929's wiring; can start after D |

## Tickets (cut 2026-12-02, recut 2026-12-03)
Recut on the owner's word of 2026-12-03 (*"i think we need to recut and recheck the tickets we cut before because we had quote some updates to the model and the ui and ux"*): all 44 bodies and titles rewritten from one list against round 2 and the UI rules of 2026-12-03, six tickets added, none closed. 50 tickets: 38 M, 6 S, 6 L. Sized from the agents tool's measured list cost per closed scutoons ticket (`GET /api/usage?project=scutoons`, 2026-12-02): S median $4.77 (n 65), M $11.47 (n 94), L $16.49 (n 40).

| Stage | Tickets | |
|---|---|---|
| A, the curve | #1073 to #1075 | type, tools, the DOP on it. Unchanged by round 2 |
| B, the timeline widget | #1076 to #1080, #1119 | lanes and clips, key row, ruler, curve editor, Media tab; new: media lanes for song and video (#1119) |
| C, the one model | #1081 to #1088 | rewritten for round 2: on paper first (#1081), types, scene format, keys and the rule to a base, migration, the readers; #1087 is the owner's production step; #1088 was a `decide`, closed 2026-12-03 as answered |
| C2, the sequence core | #1089 to #1093 | the crate, the containers, conductor and fetch, wasm in the reader. Unchanged but for one wording |
| D, the Story workspace | #1094 to #1100, #1120 | rewritten: the tree down to representations, go inside and outside, a scene on the stage, the Inspector of a representation, the timeline with media lanes, animatic, in the creator; new: what the three looks are (#1120, `decide`) |
| E, picks, bases and the review | #1101 to #1106 | #1101 and #1102 are the screens, drawn and waiting for the owner's word; rewritten: a storyfront's picks, keys over a base's, the review, a show's row picking a representation |
| F, the creator's Storyboard goes | #1107 to #1110 | #1108 is now the handheld camera wired in the deck editor, not a port |
| G, the slice editor | #1111 to #1113 | #1111 carries the webtoon scene as its own kind, vertical and horizontal; sized L, cut finer when F has passed |
| H, generation | #1114 to #1115, #1121 | new: a rendered video from previs work (#1121, L) |
| kit, the tree | #1122, #1123 | new: the universal filter in the footer; no add rows, the plus adds by the picked level |
| housekeeping | #1116, #1124 | both `decide`: the #1016 and #626 texts; the experience scene as a plain scene with items, against #482 as built |

Order to run: A and C side by side (C starts with #1081 on paper), the kit's tree tickets any time, then B, C2, D; each ticket's **Needs first** line names what it waits for. Dropped: #1118 (the 8th Wall check, closed 2026-12-03).

## What happens to work that is open
- **Lap 3, Stage G (#1052–#1057):** stays stopped (owner 2026-12-01). Its ideas live on in D: the strip, the states as the canon's steps. Proposal: close the six with a pointer to this plan.
- **#1028** (storyboard tools on the Svelte toolbar): stays as reviewed, no further Svelte storyboard work.
- **#1042, #670, #671:** superseded by stage C – proposal: close with a pointer once C's tickets exist.
- **Lap 3, Stages D, E, F, H, I and the Spores epic (#929):** untouched by this plan; #1046 / #1047 (the Section scope and the path) need a look once C names the story scene.
- **#764** (what stays web): answered for the storyboard and the slice editor; left to research: sign-in, publish, files, catalog and admin pages, the XR island.
- **#1016 (Epic: Scenes) and #626:** reviewed 2026-12-02, see "Against #1016 and #626" below.

## Against #1016 (Epic: Scenes) and #626 – reviewed 2026-12-02
Asked for by the owner (*"review with 1016 and see what needs to be updated … a lot of decisions and tickets for 1016 that are now outdated … also for 626 if there is any work for design left on these spaces. we dont want to divert."*). Read: #1016 and its three comments, `research/scenes/PLAN.md` and `CONCEPT.md` §0–§2 on `feature/1016-scenes` (not in main), the 68 `[scenes]` lines of `decisions/deck.md` by headline, the open tickets' first paragraphs, #626 and #903 with their last comments. Not read: the tickets' full threads, SCENES.md, SHOW.md, XR.md.

### 1. One decision of 2026-11-20 stood against this plan – settled 2026-12-02: "One model !"
**Settled:** the owner chose the one model from the start. For storage this supersedes the 2026-11-20 line; stage C is back to one model with a migration. Still standing, because not asked: the visible names per medium and each medium's own rules of play. The three bullets below are the record of how it was put to him.

`decisions/deck.md` [scenes], 2026-11-20: *"everything renaming is not an option … the container is media specific"* – a chapter group, a show row, a deck scene and an XR scene keep their names, types and storage; the shared sequence core was dropped; only what travels between them is unified (assets, sets, events, addresses).
- **Where today's model agrees:** each storyfront keeps its own container and its own rules – the chapter with its groups, the experience with its XR scenes, the show with its rows and deck scenes. The story scene is a parent above them, not a fourth container type.
- **Where this plan's stage C went too far:** "one model in `shared/content` … today's chapter groups → the webtoon storyfront, by migration" changes storage and, in effect, names. **Stage C is rewritten below** to the smaller cut: nothing is renamed or moved; a story scene is a record that *names* its parts by address.
- **Still a real change, to confirm:** the canon → storyfront rule (start from, overwrite, follow) is a relation between containers that 2026-11-20 did not have. It does not unify the containers; it links them.

### 2. Three clashes of words
| Word | Taken by | Today's use | Proposal |
|---|---|---|---|
| **scene** | the deck scene: entity `scene:<id>`, address-book kind `scene`, format 2 (`SceneDocument`) – built | "story scene" | always say **story scene**; its address is the chapter group's, `chapter:<n>.<id>` (#706, built) – no new kind |
| **experience** | XR: the Experience is the top unit (Book, Concert reading, Exhibition, Poster) holding many scenes (#482) | a storyfront | a storyfront names a **container kind**: chapter, experience, show; inside it, one story scene has its part – a group, an XR scene, a deck scene with the rows that fire it |
| **outlet** | H11's outlet types, the deck's outlet map | (dropped today) | stays the device's – as decided |

### 3. What #1016 needs updated
| Item | State | Under this plan |
|---|---|---|
| The epic's **gate** ("starts after #626 is finished") | text of 2026-11-29 | outdated for what this plan needs of scenes: the owner 2026-12-01 put #1069 in front of #626's rest. To rewrite on #1016 |
| **Scene format 2** (`SceneDocument`: one AV graph, no "next", no parent) | built | needs an extension this epic never planned: a scene **based on** another (the canon's scene → a storyfront's scene) with overwrites, and **keys** on any Inspector field. Decided 2026-12-02: #1069 owns the extension (the owner: *"#1069"*), as part of stage C; #1016 gets the new text on its gate, on his word |
| **#273** directed transitions (intro / outro camera moves, "keyframes + easing on the space camera") | open, decide | must use stage A's one curve type, not its own keyframes – ticket text to update |
| **#488** scene combiner ("attached to a reader group or a show cell") | open, thought aloud | outdated wording: the combiner makes a story scene's canon scene or a storyfront's scene. "Attached to a reader group" was already dropped 2026-11-20 |
| **#1042** storyboard groups still say `label` | open | superseded by stage C (the storyboard's group *is* the story scene, addressed by the chapter group's id) |
| **#482** XR plan | open, decide | add: an XR scene can be a story scene's experience part and start from its canon; the Experience stays XR's container |
| **#680** target addressing | open, concept | holds; stage A needs its answer for keys on fields that name a target (a camera's focus) |
| **#707** (picker UI), **#510**, **#272**, **#1040**, **#1041**, **#714**, **#848**, **#682**, **#248**, **#774** | open | untouched by this plan |
| Decisions that **carry** this plan | `[scenes]` 2026-11-08: a place using a rig stays on its version unless pulled on confirmation · a package freezes versions at build · 2026-11-11: specialised scenes attached to groups or show cells · 2026-11-20: a story place stays relational, the storyboard names locations | the setting per kind, "published stays published" and the canon naming the place repeat them – no conflict |
| `feature/1016-scenes` | #510, #707's data half, D1–D6 and the scenes plan, not in main | untouched; nothing of this plan goes onto that branch |

### 4. What #626 has left on these spaces
| Item | State | Under this plan |
|---|---|---|
| **#671** the storyboard studio in the creator's Scene tab | open, "last" | superseded by stages D–F – no Svelte build. To close with a pointer |
| **#670** the chapter editor as a Scene tab (slices, strip, VN events; ~11k lines) | open | superseded by stage G for the slice editing; **what stays web is open** (VN events, the page, publish) – #764 |
| Lap 3 **Stage G** #1052–#1057 | stopped 2026-12-01 | as above: close with a pointer |
| Lap 3's **S1–S4** drawings (section strip, lenses, one 3D view, one timeline, one clip) | decided 2026-11-24 for the creator | S2 and S3 live on in D and B; S1's lenses and "placed" state are not in today's model – to say whether they go |
| **#669** (map builder as a Scene tab), **#625** (Build vs Module vs scene) | open | untouched; #625's "one entity editor" is the same dogma |
| **Design not drawn yet** | – | (a) the **Webtoon** side of Story: slices, lettering, the page (stage G); (b) the **Experience** side against the XR editor's drawing of 2026-11-21; (c) the **Show** side: how Story › Show sits beside the existing Show and Scene workspaces – one more switch, or a jump into them; (d) the review of the canon's changes ("the canon is 2 changes ahead"); (e) going inside above the chapter |

## Review: are canon and storyfront two layers (asked 2026-12-02, not decided)
The owner: *"each of the canoicals can also be a perfectly valid storyfront, so i wonder if we actually have the split layers in production. please review."* · *"even a text on screen can be absolute valid for a tiny showcase or demo."*

- **What the plan has:** two layers in a story scene – the canon (pieces, its scene) and, per storyfront, n scenes each *based on* the canon. To show the script as text in a show, a show scene would have to exist that takes the canon and changes nothing.
- **What the remark shows:** that empty scene is overhead. A canon piece shown as it is needs no scene of its own.
- **Proposal – a role, not a layer:** in storage there are the pieces and scenes of a story scene, and per storyfront a list of **entries**. An entry points at what it shows – a canon piece as it is (script, blocking, sketch, still, song, the canon's scene) or a scene of its own based on the canon – and names its **rendering goal** (see below). A scene of its own is made at the first overwrite or addition, not before. "Canon" is then the role of what others start from; "storyfront" the role of an entry that faces an audience. Both words stay on the screen. Publish (published stays published) and the setting per kind stay on the entry.
- **What it costs:** stage C's document changes shape before it is built (#1081 is on paper – the right time); C3 (#1083, based on + overwrites) is unchanged; U3–U7 show a storyfront as always holding scenes of its own and get redrawn; "n scenes" becomes "n entries".
- **The other way – no canon at all:** any scene based on any other, a canon only by convention. More general, but the one place the story depends on is gone. Not proposed.

**One step further – the owner, thought aloud the same day:** *"how about a scene can also exists as the canon, wouldnt this make it even easier? so we got just a switcher of which role we use as storyfront (who is representing this story scene. A Creative can start in any media, and we can fill the gap if we need any other on demand."* Read as (the agent's reading, not confirmed):
- a story scene holds **representations** in any medium – a script, a sketch, a still, a song, a scene (blocking, a webtoon scene, an XR scene, a deck scene); none has to exist before another;
- **canon** is a mark on what the others start from; it can sit on a scene. "Based on" runs from any representation to any other;
- each storyfront has a **pick**: which representations stand for the story scene there – the switcher. A gap is filled when a storyfront needs it (make a blocking from the webtoon scene, a still from the sketch).
- Simpler than the entry proposal above: one list instead of pieces + scenes + entries, and no fixed order canon → storyfront. Open with it: what overwrites and marks do when the canon mark moves; whether a pick is one representation or a list ("n many" says a list); whether the review of changes (U8) then runs along "based on" instead of "from the canon".

**Experience scenes – the owner's hope, 2026-12-02:** *"xr scenes are experience scenes"* · *"i hope they are actually just scenes with two special experience items. if one is placed it is becoming a xr scene. that would be the target and the surface"* · *"or a geo location marker"*. It fits the representations above: an experience scene is then one more plain scene, and the experience can pick any scene that holds such an item. **It is not how the code is today:** XR is OSCT's model taken over (#482, `creator/src/lib/editor/xr-nodes.ts`) – scenes with surfaces and entries, each entry a target with an entity tree – and [xr] 2026-11-10 decided to copy that data model. Making it scene format 2 plus three item kinds is work in #482 / #1016 that no ticket of #1069 holds. Not decided; to put to him with #1116. The check he first asked for (#1118, 8th Wall tracking driving the deck renderer) was dropped by him on 2026-12-03: *"drop it"*.

**More of 2026-12-02, recorded with the review:** a **rendered video** is one more representation and a lane beside the song – *"we can capture any previs work to a generator and get a video sequence from any of the other canonical media which as I realize now is every possible role of story scene"* (drawn on U1 and U9; belongs to stage H, #1114). The **tree's filter** (the switch Canon · Webtoon · Experience · Show) – *"not sure if we need it or if it needs a all aswell"*: with representations it filters one list; "All" in front is the agent's proposal, not drawn. **OSCT's entries and its book index are not needed here** – *"we can … use the spores logic to create any ui or things appear"*; against #482 as built, not asked further.

**Rendering goal** (the owner, 2026-12-02: *"depending on the rendering goal of the blocking, the pre vis animations or a detail storyfront 3d, we can switch"*): one scene, drawn as blocking, as previs animation or as a storyfront's detailed 3D. Nothing of it exists: the editor's `Look` is the camera switcher, RENDER-TIERS (#921) is by machine. Open: is the goal a setting of the view, of the entry, or both. The handheld camera is reused from the deck (deck-space's recorder, `deck/relay-web/src/take.rs`; the DOP's "Handheld" source is a placeholder) – #1108 is that wiring, not a port from the Svelte storyboard.

## Open before the stage that needs it
| Before | Open point |
|---|---|
| B | **answered 2026-12-02** ("as recommended"): the ruler's switch Time · Beats · Both, opening on Both, snapping follows it; without a song a tempo set by hand (number or tap); "timing" is the tempo and the shots' lengths, either overwritable in a storyfront |
| C | **answered 2026-12-02**: "section" goes from the screen; "One model !" replaces "both be their own document", old documents migrated and readable as versions; **a storyfront holds n scenes per story scene from the first build** (the owner: *"crucial for my architecture"*); a place's state lives in the story variables, a later story scene is based on the earlier one's canon; unlocks are conditions on the variables, after the first build; a song can be a piece of the canon. Still open: what orders or picks among a storyfront's n scenes |
| C2 | **answered 2026-12-02**: the core is built, after C; the reader gets it as wasm, the first page is drawn before it arrives; XR's prepared scenes come from it when #482 is built. Still open: how much the reader's first load grows (to measure) |
| D | **answered 2026-12-02**: levels above the chapter are the tree's (toon, seasons, chapters, story scenes) – no path widget; right-click "Go inside (Enter)" on a thing, right-click on empty timeline space "Go outside (Exit)" (the owner's words); a slice without a shot is allowed and shows as added on the webtoon lane. To build with it: a right-click menu in the deck editor (none found by a grep) |
| E | **answered 2026-12-02**: a mark is cleared by "take the canon's" or "keep mine"; the canon advances change by change, publishing is the named point; the kinds are pieces, keys, cameras, script, timing; several shots may point at one camera shot |
| F | **answered 2026-12-02** (the owner: *"17. agreed. rhythm was hypothetical"*): variants, compare, handheld move; the Written lens becomes the canon's Script step; output and rhythm go (not checked against the creator's code) |
| later | what a song gives the canon's other pieces (tempo, lengths, a draft of them) – the song as a piece is decided 2026-12-02, deriving from it is not |

## Not checked
The sizes of the stages; whether the deck editor's wasm build can host a full workspace in the creator today (the Spores canvas is the only precedent, `deck/spores-web`); the lap 3 tickets beyond their titles; #1016's and #626's tickets beyond their first paragraphs; SCENES.md, SHOW.md, XR.md.

## The first build, if the plan is agreed
Stages **A** and **C** side by side – the curve in the core and the one data model. C starts with its design on paper (the document's shape, the migration's dry run on Cat Pope chapter 3) ; the scene format's extension is this epic's (decided 2026-12-02). Then B.
