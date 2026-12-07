Status 2026-12-03: on paper for the owner (#1081, epic #1069, stage C). Nothing built. Counts from a local copy of the production seed (2026-11-23). Every point marked *(my reading)* is the agent's proposal, not the owner's decision. 2026-12-07 (#1175): the shot's items changed as MASTERS.md §6 lists — its action and its view; see the sketch in section 2 and 2.8.

# One model: how a chapter's story scenes are stored

What this answers: #1081's "What". The stored shape of round 2 (PLAN.md "The model, round 2", pictures `draft.html?s=U9`, `U3`, `U4`), the migration from today's chapter groups and storyboard documents, and a dry run on Cat Pope chapter 3 with real row counts. #1082 to #1086 build from it; the last section says what each one takes.

The owner's words this rests on:
- *"One model !"* (2026-12-02)
- *"how about a scene can also exists as the canon, wouldnt this make it even easier? so we got just a switcher of which role we use as storyfront"* (2026-12-02)
- *"a webtoon scene has slices renderers horizontal and vertical. that is a difference."* and *"Its own kind"* (2026-12-02)
- *"Exactly one"*, *"Yes, nothing moves"*, and *"origin, so only one. we can move it around. anytime."* (2026-12-03)
- *"Yes, both"* (the look: a switch on the stage, and saved with a pick, 2026-12-03)
- *"Single keys"*, *"Holds, with a mark"*, *"Stays, with the mark"* (2026-12-02)
- *"the further down towards the storyfront always wins in timing"* (2026-12-02)

## 1. Today, in two documents

- **The chapter** `chapter:<toon>:<n>` (what the reader reads): `groups`, each with an `id` (its address `chapter:<n>.<id>`, #706), a renderer (vertical or horizontal), slices, events, `continues`, `end`.
- **The storyboard** `storyboard:<toon>:<n>` (creator only): `scenes`, one per script scene, each with cast, locations, a light, notes and `groups` of shots. A storyboard group's `label` is the chapter group's `id`; that is the only link between the two. A slice can name its shot (`Slice.shot`), but none does in chapter 3.
- **Scenes** `scene:<id>` (the one scene format, format 2): rows of their own, platform wide, read by the deck.

## 2. The shape

One document per chapter stays the story's root: `chapter:<toon>:<n>`. `groups` goes; `scenes` (the story scenes, in reading order) takes its place. Scenes in the one scene format stay `scene:<id>` rows, as the deck reads them today, and the story scene points at them. Everything else lives inline. *(my reading: the owner decided one model, not where each part is stored)*

A sketch of the stored form (names are proposals; #1082 fixes them):

```
chapter:catpope:3
  title, number, release, ...            as today
  timing: { tempo }                      optional, carried down
  scenes: [                              story scenes, reading order
    {
      id: "story-25"                     address chapter:3.story-25
      title: { de: "Winterliches Bergdorf" }
      origin: "story-25-blocking"        exactly one, the id of one representation
      timing: { tempo }                  optional
      representations: [
        { id: "story-25-script",   kind: "script",  ref: "season-script:catpope:1", scene: 25 }
        { id: "story-25-blocking", kind: "scene",   ref: "scene:catpope-3-25-blocking" }
        { id: "scene-25",          kind: "webtoon", renderer: { type: "vertical" },
          slices: [...], events, continues, end,          today's group, unchanged
          based: { on: "story-25-blocking", seen: <version>,
                   follow: { pieces: "ask", keys: "ask", cameras: "ask", script: "ask", timing: "ask" } } }
        { id: "story-25-song",     kind: "song",    ref: "audio:...", at: 0 }
      ]
      picks: [
        { by: "webtoon", rep: "scene-25" }
        { by: "show:feilchen-live", rep: "story-25-blocking", look: "blocking" }
      ]
      shots: [ { id: "sb-25-1", action, view, length, camera: "sb-25-1", status, ... } ]
    }
  ]
```

### 2.1 The story scene
An id, a title, the origin, the list of representations, the picks, the shots, an optional timing. None of its representations has to exist before another; a story scene with one piece is valid.

### 2.2 Representations, one list
Each has an `id` and a `kind`:
- **Pieces** include `script`, `song`, `sketch`, `still` and `video`. A script can refer to its season script and scene number. Its optional `text` locale map holds chapter-local wording edited in Story's Inspector; absent locales read the referenced scene, and an empty string stays empty. Saving this wording saves the chapter draft, not the season script. Other files use Library addresses such as `image:`, `video:` and `audio:`. Any piece can use `generator:<id>` as its stand-in. Every video uses the same kind. A song and a video carry `at`, their place on the timeline.
- **Scenes of the one format**: `kind: "scene"`, `ref: "scene:<id>"`. A blocking, a deck scene and an experience scene are the same thing here; what tells them apart is what is placed in them and the look (round 2 line 5). An experience scene is a scene holding a target, a surface or a geo marker: a slot only, filled by #1124 after the refactor (owner 2026-12-03: *"you do option 1"*).
- **Webtoon scenes**: `kind: "webtoon"`, inline, today's group with its fields unchanged (renderer, slices, events, `continues`, `end`, accepted warnings). See 2.7.

Ids are unique per chapter across story scenes and representations, so `chapter:<n>.<id>` always names one thing. *(my reading)*

### 2.3 The origin
One field on the story scene, `origin`, holding the id of one representation. Exactly one by construction: there is no flag on a representation that could be set twice. Moving it is one change on the story scene and nothing else changes: "based on", overwrites and marks stay where they are (owner 2026-12-03). It says what new work starts from and whose changes are reviewed first. *(the field form is my reading)*

### 2.4 "Based on"
Any representation can carry `based` with `on` for its base, `seen` for the base's version it last took or reviewed, and `follow` for pieces, keys, cameras, script and timing, each **take**, **ask** or **never**. The core refuses loops of bases. A scene row stores its relation in `SceneDocument`. An inherited scene reads its base and applies its overwrites. A scene made by a canvas stores its own contents and records its source in the row's `based`.

A made result's `based.made_by` records the canvas's `generator:<id>` address, its `version`, the `run`, an optional `take` and `from`, the base version used at the start of the run. Picking the result sets `seen` to `from`. The base change mark appears when the base is past `seen`. **Keep** advances `seen` and preserves `from`. **Run again** plays the canvas's by-hand event. A wired event can start a new run, and a wired canvas with a manual pick marks the new version for review.

Deleting the picked version leaves the slot with its canvas and no result. Deleting the held canvas leaves the picked result as a plain file. When the source slot is emptied, its downstream result keeps its file and provenance and is marked orphaned.

Across story scenes: a later story scene that comes back to a place is based on an earlier one's representation (owner 2026-12-02, answered as recommended). *(my reading: "based on" may then point outside its own story scene; if not wanted, it stays inside)*

### 2.5 Keys and their four states
Keys live where their representation lives: in the scene row for a scene, in the curve type of #1073 (A1). This document needs only one thing from A1: every key has an id that stays the same inside its curve.
- **taken**: not stored in the follower. It is read through from the base.
- **overwritten**: stored in the follower as an overwrite: the base key's id, the new value, and `seen`, the base key as it was when overwritten. Single keys, not whole curves (owner 2026-12-02: *"Single keys"*).
- **own**: stored in the follower with an id of its own (added entities and their keys, owner 2026-12-02).
- **marked**: not stored; worked out on reading. An overwrite whose `seen` differs from the base key now is marked (*"Holds, with a mark"*). An overwrite whose base key is gone is marked and counts as own (*"Stays, with the mark"*). Clearing: "take the base's" deletes the overwrite; "keep mine" sets `seen` to the base key now, or, when the base key is gone, turns it into an own key. Where the follower still reads an older base (keys on ask or never), "take the base's" holds the base's key now as a key that is its own `seen`, so this one change is taken and the rest waits for the review. *(#1104, my reading)*

Why marks are worked out and not written: a change in the base then never writes into anything based on it, which is what "nothing moves" needs. *(my reading)*

### 2.6 Picks and the look
A pick: `by` (the storyfront: `webtoon` for the chapter's own reading, or a container's address, `show:<id>`, `experience:<id>`), `rep` (a representation's id) and `look`.
- **Which one plays** answers itself (owner 2026-12-03, #1088 closed): the webtoon reads its picks in order, a show's row names one, an experience plays the one whose target is found.
- **look**: `blocking`, `previs` or `detail`, on picks of a scene only (owner 2026-12-03: *"Yes, both"*). What each look draws is **#1120's answer: a named slot**. Until #1120 is answered the field holds the name and nothing reads more than the name.
- **Publishing stays with the pick** (round 2 line 4). The webtoon's picks are published with the chapter, as groups are today. Where a show's and an experience's picks live is open question 3.
- A pick of a representation that does not exist is refused (#1082).

### 2.7 The webtoon scene, a kind of its own
An ordered list of slices with its renderer, vertical or horizontal (*"Its own kind"*, 2026-12-02). Chapter 3 answers the open point "two renderers of the same slices or a choice per scene" with what is stored today: the renderer is chosen per group, and story scenes 28 and 32 each hold a horizontal group beside vertical ones. So: a choice per webtoon scene, and a story scene can hold several. *(my reading of the data; not asked)*
A slice keeps today's fields. The slot for a slice showing another representation (a scene through a camera, a still, a picture) is a later field `from: { rep, camera }` for #1111; nothing of it is migrated, because no slice names a shot today.

### 2.8 Shots, tempo, lengths
- **Shots** stay a level of the story scene: a shot's items are its **action** and its **view** — the view (real, belief, narration, memory) is story data on the shot, read by a canvas as the variable `{view}` (MASTERS.md §7 decision 3) — each pointing at a camera shot of a scene (`camera`). The **prompt goes**: no prompt and no other generation input is a field of a shot (MASTERS.md rule 1). **Dialog is the slices'**. The **light is an object of the scene**, edited with the scene editor, not a field of the shot or its Inspector. **Review and note are left out** and belong to the annotations epic (#1174). *(MASTERS.md §6 replaces this list, 2026-12-07, #1175)* Several shots may point at one camera shot (answered as recommended, 2026-12-02). Whether shots stay a level at all is still open in PLAN.md; this keeps them because the storyboard's work lives there. *(my reading)*
- **Timing** is the tempo and the shots' lengths (answered as recommended, 2026-12-02). A `timing` may sit on the chapter, the story scene, a shot and a representation; the lowest one set counts (owner 2026-12-02: *"the further down towards the storyfront always wins in timing"*). Without a song the tempo is set by hand.

### 2.9 What the reader gets
The storyboard is creator only today, and big: chapter 3's is 465 KB against the chapter's 79 KB. The reader must not get it. The API serves the reader the chapter with the webtoon's published picks only: story scenes, their webtoon scenes, no shots, no other representations, no creator fields (the server resolves, the client reads, RULES A6). Still one request per chapter (RULES E4). *(my reading)*

## 3. Addresses
- Every chapter group becomes a webtoon scene **with its id unchanged**. So `chapter:<n>.<id>`, every jump target, `?label=` link and the creator's `?group=` land where they land today, and nothing is rewritten. A saved reader position is counted over the webtoon scenes in reading order, which is today's group order.
- A story scene gets a new id, `story-<n>`, n being the script scene's number (or, without a storyboard, the number in its first group's id; `story-<group id>` where there is none: `story-keyvisual`).
- Why not "the story scene keeps the group's address" (PLAN.md stage C, written for round 1): in chapter 3 three groups form story scene 28 and two form story scene 32, so one story scene would have to take one of several addresses and the other groups' addresses would point inside it. *(my reading; open question 1)*

## 4. The migration (#1085 writes it)
One migration file, idempotent, every stored version moved (drafts, published, history), as `2026-11-12-scene-format-2` and `2026-11-21-group-ids` did. Dry run first on a worktree's own database, staging next, production on the owner's word (`[migrations]`, RULES E1, E2).

1. **Story scenes from groups.** In every chapter version, groups are gathered into story scenes: by the storyboard's script scene where a storyboard covers the group, else by the `scene-<n>` start of the id (`scene-10` and `scene-10-b` together), else one group alone. Only neighbours are gathered, so the reading order cannot change; a group whose partner is not next to it stays alone. *(the rule is my reading; open question 2)*
2. **Webtoon scenes.** Each group becomes a webtoon scene inside its story scene, its JSON as it is, id kept. The webtoon picks every one of them, in today's order.
3. **The blocking.** For a chapter with a storyboard, each storyboard scene becomes one `scene:<id>` row (format 2 plus #1083's fields), id `catpope-3-25-blocking`: the cast becomes holders (a cast entry without a character becomes a placeholder), the first location becomes the scene's location, each storyboard shot becomes a camera shot (from its stored camera, or from its size and angle), a handheld take becomes that camera shot's move. *(my reading)* The story scene lists it as `story-<n>-blocking`.
4. **The script.** One `script` piece per story scene with a storyboard, pointing at the season script and the scene number.
5. **Shots.** The storyboard's shots move into their story scene's `shots`, each pointing at its camera shot.
6. **The origin.** On the blocking where there is one (#1085's text); else on the first webtoon scene, the only representation.
7. **Based on.** Each webtoon scene of a story scene with a blocking is based on it, `seen` the blocking's first version, every kind on **ask**. Nothing changes until the blocking changes. *(my reading)*
8. **The storyboard rows** move to `entity_versions_legacy`, readable and no longer loaded, as the chapter groups' old `scene:<toon>:<chapter>:<name>` rows did on 2026-10-19 (owner 2026-12-02, answered as recommended: *"the old documents are migrated and stay readable as versions"*).
9. Nothing that is not a chapter, a storyboard or a new scene row is touched. No show and no experience refers to a chapter today, so no pick of theirs is made.

Old chapter versions: the storyboard's parts (3 to 6) go into every version whose story scene the storyboard covers, so restoring an old version keeps its blocking. *(my reading)*

## 5. The dry run on Cat Pope chapter 3
Own database `scutoons_c1` from the production seed of 2026-11-23, queries only, no migration file. Production may have moved since the seed.

Chapter 3 is in the seed: `chapter:catpope:3`, 25 versions (published version 755 of 2026-10-21 the newest), and `storyboard:catpope:3`, 3 versions (published version 769 the newest).

**The newest versions, what becomes what**

| Today | Count | Becomes |
|---|---|---|
| chapter groups | 13 (11 vertical, 2 horizontal: `scene-28-duel`, `scene-32-hall`) | 13 webtoon scenes, ids kept, 13 webtoon picks in today's order |
| slices | 109 (dialog boxes 127, 2 with items, 7 with events, 0 videos) | the same 109, same order, unchanged |
| storyboard scenes (script scenes 25 to 34) | 10 | 10 story scenes, `story-25` to `story-34`; 10 blocking `scene:` rows; 10 script pieces; 10 origins, all on the blocking |
| story scenes with more than one group | 2 (28 with three, 32 with two) | one story scene each, several webtoon scenes |
| storyboard shots | 62 | 62 shots in their story scenes, 62 camera shots in the blockings (6 with a stored camera, 56 from size and angle only) |
| handheld takes | 3 shots, 1 take each | 3 camera moves |
| cast entries | 17 (15 a registry character, 2 not yet) | 17 holders, 2 of them placeholders |
| locations | 16 (15 with a place, 7 places, all found as `place:` rows) | 10 scene locations; 6 more in 5 story scenes (25, 28, 31, 32, 34) have no place in a scene with one location |
| shots with a picture (`asset`) | 0 | no sketch or still pieces |
| shots made into a deck scene or an experience (`made`) | 0 | no deck scene links |
| slices naming their shot | 0 of 109 | nothing to link |
| webtoon scenes based on the blocking | | 13 |
| jump targets into chapter 3 | 1 (chapter 2's last group ends at chapter 3's start) | unchanged |

**Rows touched for chapter 3:** 25 chapter versions rewritten (2 early ones have one group `chapter-3` and become one story scene each; 23 become 10 each: 232 story scenes over all versions, 230 of them covered by the storyboard), 3 storyboard versions to legacy, 10 new scene rows.

**The whole seed, for #1085's plan** (production toons only; the `sandbox` toon is made locally and is not on production):

| | Versions | Groups, becoming webtoon scenes | Story scenes | Slices |
|---|---|---|---|---|
| Cat Pope 0 | 4 | 4 | 4 | 4 |
| Cat Pope 1 | 59 | 69 | 68 | 5,605 |
| Cat Pope 2 | 64 | 371 | 367 | 8,343 |
| Cat Pope 3 | 25 | 301 | 232 | 2,509 |
| Cat Pope 4 | 7 | 31 | 19 | 427 |
| Cat Pope 5 | 11 | 31 | 11 | 491 |
| Top Toy 1 | 4 | 31 | 31 | 102 |
| **All** | **174** | **838** | **732** | **17,481** |

Storyboards: 7 versions (chapter 3: 3, chapter 4: 2, chapter 5: 2) to legacy. New blocking rows from the newest storyboards: 14 (chapter 3: 10, chapter 4: 3, chapter 5: 1), with 134 shots (62, 43, 29). Newest versions: 13 + 5 + 3 groups for chapters 3 to 5 against 10 + 3 + 1 storyboard scenes, every group label found. Every stored group is an object with an id; none is malformed.

**Found on the way**
- The storyboard names its script `script:catpope:de`; no such row exists. The script is `season-script:catpope:1:de` and `:en`. The migration points at the season script.
- `location:` rows do not exist; the storyboard's places are `place:` rows. The scene format's `location` expects `location:<id>` (SCENES.md §8.4, #512). Until that lookup exists, the blocking's location is a placeholder carrying the place. *(my reading)*
- U3 draws story scene 24 inside chapter 3; it is chapter 2's last group. The drawing is made up there, as its card says.

## 6. What #1082 to #1086 take from this
- **#1082 C2, types:** section 2 as types in `shared/content` and the core; the refusals: a second origin is not possible by shape, an origin or a pick naming a missing representation, a loop of bases, a `look` on a pick that is not a scene.
- **#1083 C3, the scene format:** `based on` another scene row and its overwrites (2.4, 2.5); today's 12 scenes (23 stored versions) load unchanged.
- **#1084 C4, keys:** 2.5 and 2.8: the four states, `seen`, the two ways to clear, `follow` per kind with take, ask, never, timing carried down.
- **#1085 C5, the migration:** section 4, checked against section 5's counts.
- **#1086 C6, the readers:** 2.9 and section 3; chapter 3 compared slice by slice (109 slices, 13 webtoon scenes, same order).

## 7. Open questions, each with a recommendation
1. **The story scene's address.** Recommended: webtoon scenes keep every group's address, story scenes get new ids (`story-25`). Other way: a story scene takes its first group's address and that group gets a new one.
2. **What makes one story scene.** Recommended: one per script scene (chapter 3: 10, the storyboard's scenes), gathered by the `scene-<n>` id where there is no storyboard. Other way: one story scene per group (chapter 3: 13), simpler, but scene 28's blocking would be cut in three.
3. **Where a show's and an experience's picks are stored.** Recommended: on the story scene, published with the chapter, so one place shows who represents it (U9). Other way: in the show or experience document, published with it.
4. **"Based on" stored once or twice.** Recommended: in the scene row for scenes (the deck reads it there), mirrored in the chapter's list; for pieces and webtoon scenes only in the list.
5. **A story scene's representations based on another story scene's** (a place visited again). Recommended: allowed, by address.
6. **The migrated follow setting.** Recommended: every kind on ask, so nothing changes by itself. Other way: never, until someone sets it.
7. **The blocking's extra locations** (6 in chapter 3). Recommended: the first is the scene's location, the others go into the story scene's notes for a person to place. Other way: one blocking per location.
8. **Screen word: origin or canon.** Still open in PLAN.md; the stored word here is `origin`. Recommended: `origin` in storage whatever the screen says.

Left out: the curve's own key shape (#1073), what each look draws (#1120), the experience items (#1124), a slice showing another representation (#1111), the sequence core (C2).

## 8. The owner's answers (2026-12-03)
- **8, origin or canon:** *"Canon"*. The screen says Canon, and the stored field is `canon` too (one word, as PLAN.md and the drawings name it); `origin` in sections 2.3 and 6 reads `canon` from now on.
- **4, mirroring:** asked *"IS THE MIRRORING needed?"* – No. The mirror only saved the editor one read and is a second copy that can drift (RULES A6). "Based on" is stored once: in the scene row for scenes, in the chapter's list for pieces and webtoon scenes; the list shows a scene's base by reading its row.
- **1 to 3, 5 to 7:** *"models not mentionedquestions i agree with recommendation"*: as recommended. Webtoon scenes keep their groups' addresses, story scenes get new ids (`story-25`); one story scene per script scene; picks stored on the story scene, published with the chapter; "based on" across story scenes allowed, by address; the migrated follow setting is **ask** for every kind; the blocking's first extra location is the scene's, the others go into the story scene's notes.
