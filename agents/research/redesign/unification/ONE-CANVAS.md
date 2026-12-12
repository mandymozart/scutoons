Status: accepted by the owner 2026-12-08 with the answers in section 7; units filed as #1202 to #1215 under #1156. Written by a Fable worker, main claims spot-checked. Nothing built. Ticket #1201.

# ONE CANVAS: the plan for #1201

Read at main bf599c6c3, 2026-12-08, read-only. "V" = verified in the code at the line named. "I" = inferred, not proven. Nothing was built or run.

## 1. In five lines

1. What it takes: one stored description (the weave), one add list, one set of event and loop rules, one host. A canvas is opened with a startup context and nothing after that asks what kind it is.
2. How big: 12 units, 4 large, 5 medium, 3 small. The large ones are the show's row (two units; it is the only canvas that does not use the weave at all), the one add and the one host.
3. Already shared, so not work: drawing, zoom, selection, grouping, the add menu's rows, and the wire type check for rig and slot. The plan removes redundancies, it does not rebuild the canvas.
4. What changes for you: the same right-click list on every canvas, with what fits the place first and the rest under "show all". A show's row can take any spore. A refusal only ever says: wrong type, no rights, or a paid spore without clearance.
5. What does not change: live sound. The engine's per-window event run stays as it is. Shared are the rules checked at build time and the tests, nothing is added to the audio path.

## 2. Every feature family against every canvas, today

Y = can be added on the canvas. P = partly. N = not. Two columns are short for a reason:
**Story** (the creator's Spores tab) is a read-only projection of the story flow with no add menu (V `creator/src/lib/spores/story.ts:137-192`, the only weave the creator offers), so every family is N there; it only shows story spores.
**XR**: this repo holds no XR canvas, only OSCT's vendored types (V `shared/xr-engine/osct/shared/types/logic.ts:24-40`). OSCT's Logic canvas lives in OSCT's repo: not checked.
**Instrument** is the rig's code one level down: the add list is empty unless the level is a track (V `deck/space/src/rig/weave.rs:236-239, 256-258`), so "rig" below means the rig's root and "instr." a track or instrument level.

| Family | Rig | Instr. | Slot | Show row | Evidence |
|---|---|---|---|---|---|
| Modules (sound nodes) | N | Y | N | N | V `rig/weave.rs:255-281`, `rig/edit.rs:642`; slot list has none V `deck/spores/src/builtin.rs:164-222`; a show has no add list, a cell plays a piece V `deck/show/src/document.rs:488-490` |
| Rigs and instruments | N | N | N | P | no track or instrument can be added from the canvas V `rig/weave.rs:437-439`; show: a Library piece dropped on a cell V `deck/show/src/drops.rs:11`; that a piece may be a rig is I (NETWORK.md 2) |
| Characters | P | P | N | P | the core knows a far source `character:<id>/...` V `deck/space/src/world.rs:12-17`, but the add has no branch for it V `rig/weave.rs:437-478`; show as above, I |
| Scenes | N | N | P | Y | slot: only its own base as source spore V `builtin.rs:122-137`, and wildcards V `builtin.rs:219-220`; show V `drops.rs:11` |
| Story (events, choices) | N | N | P | Y | rig: "carrier bag, VN state are later tickets" V `world.rs:5`; slot: only other canvases' events of the same chapter V `deck/editor/src/story/canvas.rs:470`, `results/story.rs:469`; show: story events through Find, not as spores V `deck/show/src/inlet.rs:96-104` |
| Shows (a row's fire) | N | N | N | Y | within the same show V `inlet.rs:105-110`; another show's rows: not checked |
| Library assets | N | N | P | P | slot: wildcards for this slot's things V `deck/spores/src/wildcard.rs:24`; a source from another toon: N; show: the dropped piece |
| Generators (Render, Prompt, Pick, gen-AI) | N | N | Y | N | V `builtin.rs:191-218`; the rig core's "generator" source is a note pattern, another thing V `world.rs:10` |
| XR targets (found, lost, tap) | N | N | Y | N | this chapter's scenes only V `results/story.rs:545`, `story/canvas.rs:483` |
| MIDI | N | Y | N | P | in: V `rig/weave.rs:263-264`; show: out through a device outlet V `document.rs:357`, in is greyed "later" V `inlet.rs:121` |
| DMX | N | N | N | P | show: a Look cell sends DMX V `document.rs:271, 521`; DMX in greyed V `inlet.rs:121` |
| Sensors (camera, position, motion) | N | P | P | P | a camera spore (one per sensor, `camera:face` and `camera:motion`) is offered on a rig track, a slot and a row, and only a deck runs it V `registry.rs:122`, `runs_candidate` `:89`; a document's world node accepts `source = "camera"` and takes its blink V `world.rs:173`, `:126`, but the editor's source list still stops at far V `deck/catalog/src/builtin.rs:576`; what fills it is #1215's helper / worker, not this canvas V `deck/spores/src/builtin.rs:212-228`; position and motion still have no spore |
| Events, here | N | Y | Y | Y | V `rig/weave.rs:263-267`, `builtin.rs:183-190`, `inlet.rs:128` |
| Events, chapter | N | N | Y | P | slot V `deck/spores/src/menu.rs:66-70, 92-93`; show takes story events by toon |
| Events, toon and universe | N | N | N | Y | rig refuses in the core V `rig/weave.rs:443-445`; slot shows a refused line V `menu.rs:73-74`; show V `inlet.rs:104, 120` |
| Events, network and far decks | P | P | N | P | rig: far source in the core and drawn V `world.rs:12-17`, `rig/weave.rs:134-142`, not addable; the Network page lists only far spores already there, all "unreachable" V `menu.rs:78-87`; show draws a piece's far nodes V `deck/show/src/nodes.rs:72-79` |
| Variables and conditions | N | P | P | P | instr.: control wires and mul, add, smooth V `deck/space/src/graph.rs:186-190`; slot: prompt variables V `builtin.rs:218-228`; show: filters on rows and cells, not spores V `deck/editor/src/show/condition.rs:1-8`. No condition spore anywhere (#1199) |

Read as a whole: no family is reachable on all canvases, and the three lists barely overlap (only "By hand" is in all).

## 3. What is separate today, and its one home

### The startup context

The smallest set of facts a canvas is opened with:
- **on**: the address it is opened on (a slot, a rig level, a show's row, later a scene's listen spore or an XR rule).
- **requires**: its in and out spores, each a typed Interface item with "locked" (a slot's source and output; a rig's outlets; a row's fire and its cells).
- **home**: the document and path that store the weave (`Home` exists: V `deck/protocol/src/spore_network.rs:420`), and whether this use is the home or an instance.
- **who**: the member's rights, for the rights and clearance checks.

Who runs a spore is not part of the context: each spore already names its driver (reader, xr, conductor, deck, server, editor: V `spore_network.rs:89`). That is the one justified place where kinds differ, per spore and not per canvas.

Places that ask today what kind the canvas is, past opening (all V):
- `deck/spores/src/input.rs:99-101` and `deck/spores/src/weave.rs:174`: "is this a rig" for an unfolded group. Not justified: becomes "is the inside's home editable here".
- `deck/spores-web/src/lib.rs:119, 137, 314` and `creator/src/lib/spores/view.ts:98, 129, 131`: a rig-only wire provider, pictures only for story. Not justified: one provider for any canvas; pictures where a spore has one.
- `deck/spores/src/menu.rs:62-87, 97-113`: fixed Toon and Universe refusals, sound canvas special cases. Not justified: rights are checked in one place, the rest is relevance.
- `deck/spores/src/results/rig.rs:16`: results only for a rig scope. Not justified: the store is the context's home.
- `deck/space/src/rig/weave.rs:437-478`: adding by matching the kind string, only on a track. Half justified: a sound node must be compiled into the rig, but that is the deck driver's part of one add, not a list of its own.
- `deck/spores/src/builtin.rs:108-137` and `authoring.rs:432`: the slot's source and output injected by name. Justified in substance: it becomes `requires`.
- The show's row: its whole path is its own (below).
- `deck/events/src/graph.rs`: the live run. Justified, see "two ways of running".

### The redundancies: what exists more than once, which stays, which goes

| # | What | Where it exists | Stays | Goes |
|---|---|---|---|---|
| R1 | A canvas's description | (a) the weave, stored as a canvas document for slots V `deck/spores/src/authoring.rs:47`; (b) the rig document projected to a weave V `rig/weave.rs:87`; (c) the show's row projected to a kit graph, never a weave V `deck/show/src/nodes.rs:23`, with its own wire type V `deck/show/src/wiring.rs:13` | the weave and the canvas document; a rig's sound nodes stay rig nodes, projected | the show's own graph projection and `CellWire` as a stored type — gone: the row projects and stores one weave (#1206 u3/u5, #1207 u1) |
| R2 | Layout, groups, notes, folds | the contract's `Canvas` V `spore_network.rs:529`; the show's `Canvas`, `Group`, `Note`, `Edit` V `deck/show/src/canvas.rs:15-73` and a converter V `deck/editor/src/show/nodes.rs:50`; the rig's `spore_groups` V `rig/mod.rs:172`; OSCT's `LogicCanvas` (theirs) | the contract's `Canvas` | the show's copy and the converter — gone: the row's weave holds the contract's `Canvas` (#1206 u4/u5, #1207 u1); the rig's groups only if they prove to be layout (not checked in depth: a folded group has outlets of its own, `rig/weave.rs:324-371`) |
| R3 | The add list | slot V `builtin.rs:164`; rig V `rig/weave.rs:241-281`; show: Find's lines V `inlet.rs:96` plus the Library drop V `drops.rs:11`; gathered in three hosts V `story/canvas.rs:465`, `deck/editor/src/rig_spores.rs:618`, `deck/space-web/src/lib.rs:259` | one registry in the core, filled by a provider per family; the menu's rows are already one V `menu.rs:33` | the three lists and the three gatherings |
| R4 | Adding a spore | rig: string match V `rig/weave.rs:437-478`; slot: V `builtin.rs:276` and the canvas document's command; show: the row edits | one add on the canvas document; the driver takes its part (the deck compiles a sound node) | the per-canvas adds |
| R5 | Which ends connect | the shared check, used by rig, slot and the audio graph V `deck/protocol/src/spore_checks.rs:139`, `rig/weave.rs:287-312`, `authoring/edit.rs:314`, `graph.rs:536` (already one); the show's own V `wiring.rs:97`, `wire_ops.rs`, with a second rule `feeds` V `deck/kit/src/base/signal.rs:87` | the shared check | the show's check, its wire ops and `feeds` |
| R6 | The signal table | deck-kit's V `kit/src/base/signal.rs:9` and the contract's V `spore_network.rs:11`, bridged both ways by hand V `deck/spores/src/weave.rs:12-43` | one enum (the generated one), colours and shapes stay in the kit (RULES H11) | the second enum and the bridge |
| R7 | Event and loop rules | live graph: delayed edge, 16 hops, loop refused at build V `deck/events/src/graph.rs:17, 117-136`; audio graph: cycle refused but through a feedback node V `graph.rs:693-714`; sound canvas loops V `graph.rs:569-599`; wire cycle V `spore_checks.rs:166-195`; slot delivery with its own 16 hops V `results/story.rs:383, 877-896`; the conductor's "once per pass" V `deck/show/src/conductor.rs:594-600` | one rules module: which ends an event reaches, the trail, the one reachability search, the loop spore | the slot's hop loop, the conductor's pass list, the two extra loop searches |
| R8 | A canvas's own event names | `CANVAS_EVENTS` V `results/story.rs:386`; `SOUND_LIFECYCLE` V `world.rs:89`; kind strings in `builtin.rs:186-190` and `rig/weave.rs:267, 446` | one list | the others |
| R9 | The address browser by scope | Here, Chapter, Toon, Universe, Network V `menu.rs:119`; This toon, Show, Universe V `inlet.rs:19` | the menu's, as the event spore's setting (TRANSFORMS 7) | the show's Find list and its panel V `deck/editor/src/show/events.rs` |
| R10 | The host around the widget | `StoryCanvas` V `story/canvas.rs:140`; `RigSpores` V `rig_spores.rs:58`; the show's node view V `deck/editor/src/show/nodes.rs, node_wire.rs, node_drop.rs, node_pick.rs`; the browser's V `deck/spores-web/src/lib.rs`. Each has its own add offer, wire drop and carry | one host in deck-spores, opened with the context; an app keeps only loading and saving its document | the three native hosts' canvas logic |
| R11 | TypeScript | the gesture union typed by hand beside Rust V `creator/src/lib/spores/view.ts:11-28`; the rig-only provider V `view.ts:98, 129` | generated types, one provider | the hand copy |

Not redundant, stays: the results document is already one for rig and slot (V `deck/spores/src/results/mod.rs`, `rig.rs`, `story.rs`); only where it is stored differs, which is the context's home. The creator's TypeScript story projector (`story.ts`) may be a twin of the core's flow: not checked.

### The two ways of running

- **Live, with the sound.** The engine asks every generator once per window, in a fixed order, with buffers reserved up front so a run never allocates (V `deck/events/src/graph.rs:90, 182`). The conductor fires rows in a pass.
- **Long runs.** A slot's run makes a version, takes seconds to minutes, and delivers its events through the chapter document (V `results/story.rs:877`). It reaches one chapter only today.

Shared from now on: which ends an event reaches (#1193), the trail and its sentence (#1196), the static rule "a loop must pass a loop spore, a delayed edge or a feedback node", the hop cap as a backstop, and one table of test cases run against both.
Stays apart: the execution. The live graph keeps its per-window run, its delayed edge and its hop counter in the event itself; the trail there is the hop count plus the build check, because a list per event would allocate on the audio thread. Long runs keep the trail as a list stored on the run.
Why live timing is not harmed: every shared rule runs when a graph is built or a wire is drawn, as the loop refusal does today. Nothing is added inside `run`. The unit that touches it carries a bench before and after (RULES A10).

## 4. Stored data

| Document | Change | Migration (RULES E2) |
|---|---|---|
| Chapter (`canvases`, `spore_results`) | none: it is the target shape | none |
| Master canvases and bundles (#1179, `2026-12-07-master-canvases`) | none | none |
| Show (server `Domain/Live/Shows.php`, also flashed to decks) | a row's `wires` and `nodes` become the row's weave; `fire`, `cells`, `addresses` stay as the row's in and out spores, read by the conductor as today | yes. First count the rows that have wires, groups or notes (dry run on the dev DB). A rewrite of JSON inside a column in SQL may not be possible; then the one allowed fallback, a code helper with creator feedback, never a silent conversion on load. The show's reader number goes up so an older deck refuses it (V `document.rs:41-61`) |
| Rig (catalog) | a canvas part for spores the audio engine does not run; `spore_groups` only if cut R2 proves them layout | additive; the groups' move needs its own analysis, and is the first thing I would cut |
| OSCT experience (`logic.canvas`) | none | none |

## 5. Units, in order

Lanes now (data from `.git/lines`, 05:45Z): #1179 u3, #1180 u3, #1182 u3, all in `deck/spores` (`authoring`, `results/story.rs`) and `deck/editor/src/story/canvas.rs`. "Beside" = touches none of those files. "Waits" = needs them merged.

| # | Unit | Removes | Files | Done when | Size | Needs | Lanes |
|---|---|---|---|---|---|---|---|
| 1 | The one registry: candidates come from providers by family, each with a relevance for the context, never a refusal. For: the three done-when adds | R3, R8 | new registry in `deck/protocol` (types) and `deck/spores`; `builtin.rs` and `rig/weave.rs` lose `candidates` | one call gives the same ids for a slot, a rig and a row context; the two old lists are gone | M | | core part beside; the host switch in `story/canvas.rs` waits for #1180 |
| 2 | The signal table once | R6 | `kit/src/base/signal.rs`, `deck/spores/src/weave.rs`, users in `deck/show` | one enum, no bridge | S | | beside |
| 3 | The startup context: `on`, `requires`, `home`, `who`; the slot's source and output become `requires` | the scope questions listed in part 3 | `deck/spores` (`builtin.rs`, `authoring.rs`, `input.rs`, `weave.rs`, `results/rig.rs`), `deck/spores-web/src/lib.rs` | a grep for the scope enum outside the projectors finds nothing | M | 1 | waits (#1179, #1180) |
| 4 | The menu: relevance first, "show all", rights checked in one place; the fixed Toon, Universe and sound-canvas lines go. A small picture first (RULES G1) | R9 (menu side), the refusals by place | `deck/spores/src/menu.rs`, `rig/weave.rs:443-445` | every registry entry is reachable on every canvas, at the latest under "show all"; a refusal names type, rights or clearance | M | 1, 3 | beside for `menu.rs` |
| 5 | #1193 built as the shared rule "which ends an event reaches", not inside the slot's file | first part of R7 | new rules module in the core; `results/story.rs` `run` and `wired` use it | #1193's tests, run through the shared module | M | | waits (#1182) |
| 6 | #1196, the trail, in the same module; the conductor's pass list and the two loop searches use it; one test table against both ways of running; bench on the live graph | rest of R7 | rules module, `results/story.rs:877`, `conductor.rs:594`, `graph.rs:569`, `spore_checks.rs:166` | #1196's tests; the same table green on both; bench unchanged | M | 5 | waits (#1182) for the slot part, the rest beside |
| 7 | The show's row drawn from a weave: a show projector, the row's fire and cells as `requires` | R1 (show), R2 (converter), R5 | `deck/show/src/nodes.rs, wiring.rs, wire_ops.rs`, `deck/editor/src/show/nodes.rs, node_wire.rs` | the row's node view is drawn from a weave; the show's wire check and the converter are gone | L | 2 | beside |
| 8 | The show's row stored as a weave, with the migration | R1, R2 (show's stored copy) | `deck/show/src/document.rs, canvas.rs, rows.rs`, server migration, `Shows.php` validation | a row saves and loads as a weave; the dry run's counts are in the ticket; `canvas.rs` types are gone | L | 7, owner question 1 | beside |
| 9 | One add on every canvas: an event, a module and a Library source from another toon can be added on a slot's, a rig's and a row's canvas. For: the ticket's done-when, no other family | R4 | `authoring/edit.rs`, `rig/weave.rs:424-478`, `deck/show/src/rows.rs` | the three adds pass on the three canvases in tests; the per-canvas adds are gone | L | 1, 3, 8, owner question 2 | waits (#1180) |
| 10 | One host: the add offer, wire drop and carry live in deck-spores; Find's list becomes the event spore's address browser | R10, R9 (show side) | `story/canvas.rs`, `rig_spores.rs`, `deck/editor/src/show/node_*.rs, events.rs`, `deck/show/src/inlet.rs`, `deck/spores-web/src/lib.rs` | the three native hosts hold no canvas logic; shots of the three canvases, night first | L | 3, 4, 7 | waits (#1180, #1181) |
| 11 | TypeScript: gesture types generated, one provider | R11 | `creator/src/lib/spores/view.ts, dispatch.ts`, the schema generator | no hand-typed gesture union | S | 3 | beside |
| 12 | Close: the grep checks of part 3 as a test, the redundancy table ticked in the ticket | what is left | | every row of the table reads "gone" or names why not | S | all | |

Where the neighbours fit:
- **#1193** is unit 5 and **#1196** is unit 6, built once in the shared module instead of in the slot's file. They need not wait for the registry.
- **#1194** (far spores): the visible half after units 4 and 10, the transport half after unit 6, as its body says.
- **#1199** then **#1198**: after units 1 and 6, each one registry entry and one rule, so they exist on every canvas from the start.
- **#1140**: its target events become a provider in unit 1; its delivery uses unit 5.
- **#1176, #1179, #1180, #1182 to #1186**: they build on the canvas document, which is the shape that stays. They conflict in files only, which the "waits" column covers. #1186 (MCP) gains: one document for any canvas.

Not built in #1201, because nothing needs it yet: DMX in, sensors, a provider per remaining family. A family enters the registry with the ticket that needs it.

## 6. Risks, cuts, questions

**Risks**
- "Can be added" is not "does something". A sound module on a slot's canvas has no engine there. Unit 9 only promises adding and wiring.
- The show is live software used on stage: units 7 and 8 change what the conductor loads. The row's fire and cells stay its own fields for that reason.
- The show allows two wires the shared check refuses (a vote into a control, a job into an event: V `signal.rs:87`). I would keep both by declaring them on the inlet, so the rule stays "the inlet says what it takes".
- Three lanes are in the same files tonight; units 3, 5, 9 and 10 started early would collide.
- Rights across toons: the code only has a sentence for it (V `rig/weave.rs:444`). Whether the server has such a grant: not checked.

**Cut first:** the rig's groups moving into the layout (R2), then unit 11, then the creator's story projector.

**Questions for the owner**
1. "A show's row is stored as a weave": do the row's fire and its cells stay fields of the row, as its in and out spores, with only wires, layout and added spores in the weave? Recommended: yes. The conductor keeps reading what it reads today.
2. May a spore be added where nothing runs it yet (a sound module on a slot's canvas), shown as "not running here"? Recommended: yes, and making it run is a ticket for each case that is wanted.
3. XR: is it enough for #1201 that XR targets and experience events are in the one list, while OSCT's Logic canvas stays OSCT's? Recommended: yes; opening XR rules on our canvas is its own epic.
4. "Show all": hidden, or only sorted lower? Recommended: on the empty canvas everything is listed, what fits first; only the menu of a wire let go hides what does not fit, behind "show all".

**Not checked:** OSCT's editor; anything on screen; production data (how many shows have wires or groups); the server's rights and grants; the lanes' unmerged branches; `rig/spore_group.rs` in depth; the MCP's canvas driver; `deck/events/src/adapters` (relay, story); whether a scene's listen spore has a canvas (no projector for the scene scope was found).

## 7. The owner's answers, 2026-12-08, and what they change

1. Show rows: yes. "those row fires are as you described. i consider a cell a slot which can hold amongst others a spore canvas." New unit: a cell is a slot (#1211).
2. A spore where nothing runs it yet: yes. "it can be interesting to see what some of these combinations in practise will bring about".
3. XR: "sounds okay, basic implementation now" (#1212).
4. The list: "sounds good, typehead for this list of course" (#1205).
5. Sensors and DMX input, against section 5's "not built": "we need to build that in now." (#1213 DMX input, #1214 motion and position, #1215 the camera). The concept is agents/research/INPUT.md.

Units to tickets: 1 #1202, 2 #1203, 3 #1204, 4 #1205, 5 #1193, 6 #1196, 7 #1206, 8 #1207, 9 #1208, 10 #1209, 11 #1210, 12 #1201 itself, 13 #1211, 14 #1212, 15 #1213, 16 #1214, 17 #1215.

## 8. The risks, looked at again (the orchestrator, 2026-12-08)

- **The show on stage: lower than section 6 says.** A row's wires are read by the editor, the validator and the drawing only; the conductor and the flash never read them (no use of `wires` in `deck/show/src/conductor.rs`, `flash.rs`, `flashed.rs`, `deck/native`). So units 7 and 8 change authoring data, not what plays. Production holds six shows: four demos, one empty, one test (`far-nodes`), which has no wires and no groups. What is left: the format step (an older deck must refuse a newer show), and that wires start to do something once the shared event rules read them, a change of behaviour that unit 7 has to decide in the open.
- **Added but not running: accepted** by the owner; the spore says so.
- **Lanes in the same files: real, and handled by order** (the blocked-by links). Units 1, 2, 7, 8 and 15 to 17 touch none of the lanes' files.
- **The live sound path:** only unit 6 comes near it, with a bench before and after.
- **The camera** is the largest unknown: a tracker, its licence, privacy, a helper process. Last in line.
- **Size and the dates is the main risk.** 17 units, 7 of them large, on top of an order that already holds production back ("no push until this order is through"): about 980 commits wait unpushed, and December's posters and February's dates (deck release 02-05, workshop 02-17, WEBTOON 02-28) come first in HANDOVER. Not decided here.
