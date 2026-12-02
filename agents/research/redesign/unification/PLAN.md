Status 2026-12-02: plan, round 1, for the owner's review – epic "Deck Editor Unification" (#1069). Nothing built, no tickets (they follow his agreement). The model is the owner's of 2026-12-01 / -02 (`agents/decisions/creator.md`, `research/EDITOR-UNIFICATION.md` "Open" 7); the stages, their order and their cuts are the agent's proposal. Pictures: `draft.html?s=U1`, `U2`, `U3`.

# Deck Editor Unification – the plan

## The model the plan builds (decided)
- **One editor.** The deck editor is the editor; the creator shows it through wasm, as it shows the Spores canvas. The workspace is **Story**, the fourth beside Scene · Rigging · Show.
- **Levels:** toon › seasons › chapters › story scenes › shots › slices. The chapter is the story's root.
- **A story scene is a container:** its **canon** (script, blocking, sketch, still – what the story depends on; one plain scene with its cameras) and its **storyfronts** (webtoon, experience, show – what faces the audience). A shot is the story's item and points at a camera shot of the canon's scene.
- **A storyfront starts from the canon:** it uses canon pieces as they are (they follow) or assets made from them, places cameras how it likes, takes the canon's keys, overwrites single keys, adds entities with their own keys. A changed or deleted canon key under an overwrite leaves the storyfront's key, marked. What reaches a storyfront when the canon advances is a setting per kind of change. Published stays published until the next publish.
- **One timeline** for the whole chapter, opening inside it (scenes → shots → slices → keys); any entity of the scene tree, every Inspector field can be keyed; one curve type (Step · Linear · Bezier · Ease; Normalise, Reduce, Smooth, Retime). Time and beats on the ruler; a timing is carried down and the level nearer the storyfront wins.

## Stages
Each stage ends in something the owner can open. A stage's tickets are cut when the stage before it has passed.

| Stage | What is built | Ends in | Needs first |
|---|---|---|---|
| **A · The curve** | the core's one curve type (keys, handles, the four modes) and the five tools, with the DOP's moves and takes read through it (`deck/space/src/space/dop`: `moves.rs`, `take.rs`, `track.rs`) | tests; a recorded take reduced to a few keys in the DOP panel | – |
| **B · The timeline widget** | deck-kit's timeline: lanes, clips, a key row, the playhead, the ruler in time · beats · both on the core's tempo (`deck/core/src/tempo`), snapping; the curve editor opened from a lane. First use: the Media tab's trim line (`deck/editor/src/media_tab.rs`) | the Media tab on the kit's timeline; `/kit` page | A |
| **C · The data: story scene, canon, storyfront** | the one model in `shared/content`: a chapter's story scenes, each with its canon (shots, the canon's scene) and its storyfronts; today's chapter groups → the webtoon storyfront, today's storyboard document → the canon, by migration. Keys and overwrites as data (taken · overwritten · own · marked), the setting per kind | a migrated Cat Pope chapter 3 read back unchanged in today's reader and storyboard | – (parallel to A, B) |
| **D · Story, canon side** | the Story workspace in the deck editor: the Story panel (scenes, shots), the canon's scene on the stage with its cameras (the DOP), the Inspector (slot, canon steps), the timeline with scenes, shots and the canon's keys; an animatic plays | U1 running native, then in the creator through wasm | B, C |
| **E · Story, storyfront side** | the switch Canon · Webtoon · Experience · Show; a storyfront's keys over the canon's (U2), added entities, marks, the review of the canon's changes; the show's rows fire the show storyfront's scene | U2 running; a show row playing a story scene's show scene | D |
| **F · The creator's Storyboard goes** | variants and compare, handheld on the core's take (#662), output / export moved or dropped by decision; the Svelte storyboard, its three.js view and `@scutoons/ui` Timeline removed | one editor for the story | E |
| **G · The slice editor** | the webtoon storyfront's slices, lettering and the page on the same strip | the Svelte slice editor removed | F, the text engine #775 |
| **H · Generation** | the one slot and the one spore canvas at every slot of the canon and of a storyfront | no generate panel beside the canvas | #929's wiring; can start after D |

## What happens to work that is open
- **Lap 3, Stage G (#1052–#1057):** stays stopped (owner 2026-12-01). Its ideas live on in D: the strip, the states as the canon's steps. Proposal: close the six with a pointer to this plan.
- **#1028** (storyboard tools on the Svelte toolbar): stays as reviewed, no further Svelte storyboard work.
- **#1042, #670, #671:** superseded by stage C – proposal: close with a pointer once C's tickets exist.
- **Lap 3, Stages D, E, F, H, I and the Spores epic (#929):** untouched by this plan; #1046 / #1047 (the Section scope and the path) need a look once C names the story scene.
- **#764** (what stays web): answered for the storyboard and the slice editor; left to research: sign-in, publish, files, catalog and admin pages, the XR island.
- **#1016 (Epic: Scenes):** C's "canon's scene" and E's "show scene" are scenes of that epic – the two plans must name one scene type; not checked against #1016's text.

## Open before the stage that needs it
| Before | Open point |
|---|---|
| B | time and beats: both at once or a switch; who suggests a tempo where there is no song; is "timing" the tempo alone or also lengths |
| C | does the word "section" stay anywhere; "both be their own document for historical reasons" (2026-12-01) against one model; may a storyfront hold more than one scene per story scene; what the changed "state" of a place is and where it is kept; the unlock on the game state |
| D | how one goes inside above the chapter (toon, seasons); a slice without a shot on the timeline |
| E | how a mark is cleared; does the canon advance in named versions or change by change; the four kinds (pieces, keys, cameras, script) are the agent's list; may several shots point at one camera shot |
| F | which of variants, compare, handheld, output, rhythm, the Written lens move, and which go |
| later | a song as the canon's source (thought aloud 2026-12-02) |

## Not checked
The sizes of the stages; whether the deck editor's wasm build can host a full workspace in the creator today (the Spores canvas is the only precedent, `deck/spores-web`); #1016's text; the lap 3 tickets beyond their titles.

## The first build, if the plan is agreed
Stages **A** and **C** side by side – the curve in the core and the data model – because neither needs a picture decision and everything else stands on them. Then B.
