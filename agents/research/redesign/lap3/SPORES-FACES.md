<!-- status: lap 1 implemented locally on feature/929-spores-lap1 (#929). The model below includes subsequent proposals. -->
# One wiring – spores with faces

## The owner's words (2026-11-26)
- *"The face, Inspector face and body concept perfectly fits into our XR, but most importantly into our deck wiring logic. We can build the same implementation for both at the same time."*
- *"Since we will run all wiring in the deck spore widget, to not duplicate the logic."* · *"Flow etc. is gone and now spores."*
- *"Module doesn't get its own workspace. We just need to make the deck editor have more drag and drop features … slots to spawn characters and other things, and to place videos, images, and 3D, and custom modules."*
- On adopting it: *"don't forget … we do have the address system – works much further across the universe and network."*

## OSCT's model, as settled there (sound-design.md §15) and as built
| Word | What it is | Built in OSCT (lap 1, a local branch) |
|---|---|---|
| **Module** | a unit of logic (a sampler, an LFO, a follower) | seven built-in types, one table (`shared/types/sound.ts`) |
| **Interface** | what a module offers: items with a name, a signal (control · audio · event), a direction, a range and default, and how many wires it accepts | yes – but only from the built-in table, never stored |
| **Inside** | what is wired within a module made of modules; entered as one more level, the Interface standing as two cards at the level's borders | drawn and in the prototype; not in code |
| **Node face** (in SCUTOONS: the **spore face**) | the module's card on the canvas, with its own choice of the Interface's items as ports and controls | plain cards with every port, no controls |
| **Inspector face** | its section in the Inspector | rows of numbers for every item |
| **Body face** (in SCUTOONS: the **body**) | what is on the 3D model; a port there is a **pore** | pores as press zones (a pore wins over the node's tap); no controls, not placeable in the editor |
| Port and control | two switches per item and face: where a wire plugs in · where a hand sets the value | drawn |
| A link | `{from: {at, item}, to: {at, item}, depth}` – inside one experience | yes |
| Create face from selection, macros, the mapping tool | | drawn only |

The prototype (`agents/design/claw-faces/`) shows all four views of one network working: the inside, the node face, the Inspector face, the body face with cables as hoses. It is the reference for behaviour.

## What SCUTOONS already has for each word
| OSCT's word | In SCUTOONS today | The gap |
|---|---|---|
| Module | module → instrument → rig, layers of one mechanism (law.md) | none |
| Interface | three partial ones: an instrument's `expose` (path, label, range – `deck/space/src/rig/instrument.rs`), a module's registered ports with ranges and defaults (`modreg.rs` `ModuleDef`), and `RigFace` / `Addressable` – "what a rig lists to the editor" (`rig/face.rs`) | one named thing with items for inlets, outlets and events; "how many wires" (the engine has the rule: a control inlet one, audio and events many) |
| Inside | decided 2026-11-09: "an instrument is entered, like a lower level of a tree … from outside only the outlets"; the core has the levels (`rig/wiring.rs` `wire_view`: Rig · Track · Node) and the contract has them (`Weave.levels`, `Spore.enter`, `stubs`) | Spores draws the trail and border cards and exposes entry through its host |
| Spore face | a spore's card: pins with a read-only value | Spores draws face controls and holds unused hidden ports behind a per-card reveal |
| Inspector face | the deck's Inspector with a track's knobs | the choice and order of items |
| Body, pore | the Rigging workspace wires **on the being in 3D** already (ports on the model, cables as hoses – `deck/editor/src/wires.rs`); the contract knows a pore (`Matter::Organic`); a rig has a `Body` and `Attached` parts | placing a pore by a click; controls on the body |
| A link's end | an **address** – `/deck:left/scene:nave/character:catpope/analog:synth.volume` (one parser, `deck/space/src/rig/address.rs`); a far end is a world node | none – this is where SCUTOONS reaches further: OSCT's `{at, item}` is the relative address |
| Where a module lives | a holder's Modules slot, a scene's `modules`, a rig placed in a scene | dragging one in (below) |

So the model is not new to SCUTOONS – it names what the deck has in three places and adds two things the deck lacks: **faces as a choice of the Interface**, and **the Inside shown with the Interface at its borders**.

## The model in SCUTOONS
**One module, three faces: the spore face, the Inspector face, the body – and the body has pores** (owner, 2026-11-26). OSCT says node face and body face; SCUTOONS says spore face and body. What connects on a body is a pore.
1. **One widget draws every wiring**: the deck's Spores widget (`deck/spores`), native in the deck and through wasm in the creator. Flow, the Generate stub, the Sound design's Nodes tab and OSCT's own Logic canvas (never shown in SCUTOONS) are not drawn any more.
2. **One contract, a projector and ops per scope** (as `spore_network` says today): each scope turns its own documents into a weave and takes edits back as ops – story (the creator), XR (OSCT's logic package), rig and show (the Rust core). The widget never knows a document.
3. **A spore has an Interface.** The weave carries it: items with id, label, signal, direction, range, default, unit and `accepts`. For a rig it is read from `expose` and the module's ports; for XR from OSCT's module table; for a story spore it is its ports.
4. **Three faces, each a choice of the Interface.** A face entry = an item, whether it has a port, and a control from one fixed set (scrub · pills · toggle · button · knob, and displays: wave · scope · level · steps), plus its place (a slot on the card · section and order in the Inspector · an anchor on the model). The spore face and the Inspector face are the editor's; the body is content.
5. **The Inside is one more level.** Entering a spore (double press, Enter) shows what is wired in it; its Interface stands at the level's borders – inlets left, outlets right. A cable that leaves the level ends there, named by the address of its other end. This is P1b's edge port: one thing, not two.
6. **Every end of an event or a control wire is an address** (audio is different – see "Audio goes up, not across"). A wire is stored in the listener's own document as today; what a border port shows is the far end's address, shortened to what differs from here. A far end (another scene, deck, toon) is dashed.
7. **The body has pores.** On the spore face and in the Inspector an item connects through a port; on the body it connects through a pore – for a cable and for a hand alike (owner, 2026-11-26: "the body has pores"; before it, 2026-11-22: a pore where it connects to organic matter).
8. **XR is a scope like the others.** Its levels are the experience, a scene, a target's node – entered the same way; a found target is a spore's outlet; its sound modules (when the engine copy reaches OSCT's sound) are spores with the same Interface. Nothing of XR's rules moves into Rust: the projector stays OSCT's logic package.
9. **Module gets no workspace.** A module is made and wired where it is used: dropped from the Library onto a holder, a camera or the stage, entered in Spores.
10. **A face is per spore; the default is the Interface; a group gets a face** (owner, 2026-11-26: *"Face per spore. A module has a default, which is the Interface, if it is used without a face in a canvas. If a few modules get selected together one can create a face for them … it's sort of a group. Rigs kind of work the same but have a more advanced internal routing than just a group of modules. To the outside they appear the same."*).
    - A face belongs to one spore on one canvas. A spore nobody gave a face shows its module's whole Interface – as the rig's weave does today, and as `expose` reads ("empty = every control input").
    - Several spores selected together can get one face: a **group** – this canvas's, not a Library item (owner: *"this canvas first – it's a low level"*). What is picked for it is the group's Interface – the items of its members that the outside may reach; folded, the group is one card with that face; entered, it is its members with the Interface at the borders (point 5).
    - A rig is the same thing from outside – an Interface, faces, an Inside – with more routing inside (tracks, sends, the mixer, the buses up) than a group has. Module → group → instrument → rig is one mechanism at four sizes.
    - Kept apart: the **Interface** is what a thing lets the outside reach and travels with it; a **face** is what one spore shows of it.
    - **The ladder of contracts** (owner, 2026-11-26: *"Very low level is value, then group as a low-level contract in the universe between two modules. Modules are for longer-lived contracts across canvases and workspaces. Finally we got core code, which is the strongest. I read it like that."*): a **value** (one wire, the lowest) → a **group** (a contract between a few modules on one canvas) → a **module** (longer-lived, across canvases and workspaces) → **core code** (the strongest). The Interface has one shape on every rung; the rung says where it is stored and how far a change reaches (this canvas · this canvas · every canvas that uses the module · a release).

## Who weaves where (decided 2026-11-26)
*"Creator and deck editor render the same spore weave, so both can weave. And the XR editor has an Inspector where the Inspector face can be rewired too. But I would not let the XR editor wire the body. Body wiring is for now the deck editor’s responsibility, since it is our long-term editing goal."*
| | Deck editor | Creator | XR editor (in the creator) |
|---|---|---|---|
| The weave: cables, a spore's inside, its Interface | weaves | weaves – the same widget, the same ops into the core | weaves XR's rules (lap 2) |
| The spore face | sets | sets | sets |
| The Inspector face | sets | sets | **rewired in the XR editor's Inspector** |
| The body – ports, pores and controls on the 3D model | **here only**, for now | – | – (a pore made in the deck or brought by the model is played, not placed) |

This replaces "rig rewiring stays native only" (2026-11-22) and the reading "an instrument's knobs are set only in the deck" (P3). What stays the deck's alone is the body.

## Audio goes up, not across
The owner, on F2: *"Far end for audio behaves not like the addresses. There needs to be some audio concept too."*

An event or a control value is a message: it can be sent to any address, across scenes, decks and the relay, and the newest one wins. A sound is a stream inside **one audio context** – one deck's engine, or one reader's browser in XR. It has no address and never crosses the relay. So an audio end behaves by other rules, all of them decided on 2026-11-02 and built in the engine; the Spores view only has to show them:
1. **An audio outlet enters the bus of the level above.** A module's `out` → its instrument → the track (a bus: fader, pan, mute and solo, sends) → the rig's bus → the scene's bus → the master. Leaving a level, audio goes *up*, never sideways to a named far thing.
2. **At the border an audio item shows its bus, not an address**: the bus's name, how many channels the cable carries, a level meter – and the sends that leave the bus (to a named bus of the same scene: an echo, a room).
3. **Several cables into one audio inlet are summed**; a control inlet takes one. A cable carries n channels (n → n unless a down-mix is asked for).
4. **At the top the master feeds logical outlets** (main, sub, a stage group). Which device channels an outlet is, is the room's and the deck's: the stage environment and the deck's configuration – the same hardware layer as MIDI and DMX on P3.
5. **Sound crosses to another deck only as what makes that deck play**: the event that starts it, or a level turned into a control (a follower: audio in → control out) sent to an address. Every deck renders its own sound. A dashed far end is never drawn on an audio item.
6. **The Mix view shows the same buses as strips** (#683) – another face of them, not a second truth.
7. **XR is the same in small**: a module on a model → the page's bus (held when the target is lost, resumed when found) → the experience's master → the reader's phone.

In the contract: a stub that carries audio names its bus and its channel count instead of a far address (ticket K4).

## Dragging into a scene (the deck's Scene workspace)
In lap 1, a character or item drop can create and fill a slot in one scene document edit. The drop places the
new member at the pointer's floor intersection when the ray reaches the floor and uses the first staging spot
otherwise. An image fills a free layer or creates its layer, adding the default stack on a bare stage. A video
creates a file player with its source set. Model and Audio remain refused on a scene. Module drops address the
existing camera and holder slots.

## The laps
**Lap 1 – the widget learns levels and the Interface; Flow is Spores. Local only.**
- The contract gains `interface` and `faces`; the widget keeps levels, `enter` and stubs, draws the path and the border ports, and a control on a card.
- The wasm host gets its hand (a lifted cable is drawn) and sends the new gestures; the creator's Spores tab passes them to the scope in front.
- The Flow workspace and tab show the Spores view of the story; the Flow renderer and the Generate stub are removed.
- The rig's wiring reaches the widget as a weave (read only), with its Interface from `expose`.
- XR's weave gets its levels and `enter`.
- The deck's Scene: a drop makes its slot, layer or video node.
- **Proof:** one weave fixture with two levels, border ports and a knob renders the same native and in wasm; in the local creator a chapter is entered from `/spores` and left by its breadcrumb; in the deck a character dropped on an empty stage stands there.

**Lap 2 – faces nailed in, editing.** Weaving a rig in the Spores view **in both apps** (the core's ops through wasm in the creator); XR's rules edited in it (ops into OSCT's logic package) and the Inspector face rewired in the XR editor's Inspector; the Inspector face's choice and order; "Create face from selection"; **in the deck editor only:** the body – pores placed by a click on the model, controls on the body; the mapping of MIDI and DMX on the hardware layer (P3).

**Lap 3 – roll-out.** XR's engine copy at OSCT's sound; sound modules in XR; the reader.

## Lap 2 build order and answers

Lap 1 passed on `5856e28a4` (#960). Continue on the same local epic branch. #961 tracks the first rig slice. The owner approved the split and asked to continue through the end of Lap 2. Implementation runs in order on the epic branch.

1. **Project the source edge (#962).** Map the existing rig wiring `Home` into `Thread.home` using the owning document address and a JSON pointer to the authored edge. The current projection drops this information. Test an authored route, an instrument link and the corresponding border representation. Generated and bound links have no authored home. A preset link can have a home and still be read-only under the current core rules. Never infer permission from the presence of a home.
2. **Share the wire intent (#963).** Define connect, cut by ID, and reconnect by ID plus new endpoint in `deck/spores`. Native Deck and WASM consume the same intent. Lift selects the actual cable, including the second of two feeding one input. Test that selection and cancellation in the shared hand and compile the WASM consumer.
3. **Apply connect and exact cut in the core (#964).** Use `Bundle::connected` and `Bundle::cut`, resolve from the current projection and validate before accepting a changed bundle. Prove a cut removes only the selected edge and a rejected operation changes nothing.
4. **Apply reconnect atomically (#965).** Require the selected thread and its expected source edge to match the current document revision. Stage the cut and new connection in one candidate bundle. Prove success, refusal of stale or incompatible input, and preservation of the old edge on failure. Leave cross-document reconnect unavailable where the save path cannot commit it atomically.
5. **Prove gesture to projection (#966).** Run a headless fixture through the real hand, rig edit and re-projection, including Escape. This step needs no running editor or server.

Then build the native Deck rig host and its save/undo path. Follow with Creator's WASM rig host and versioned drafts. Save inter-track routes to the rig and intra-track links to the instrument. Persist preset changes only through a writable preset draft. Refuse writes to missing, read-only or stale owners, and retain the previous native editor until the shared path has parity. Verify reload in each host.

Next edit XR rules through the existing OSCT logic operations. Use one undo step per accepted edit in the experience session, preserve rules whose authoritative document cannot be edited from this host, and keep the vendored package untouched.

Then build the spore and Inspector face editors, including choice, order and Create face from selection. Persist explicit face choices on each spore. With no such choice, render its full Interface. Reset removes the custom face and restores that default. Verify per-spore edits leave siblings alone and that XR Inspector rewiring saves and undoes through the existing session.

### Create face from selection

The owner settled per-spore ownership, the full-Interface default, and the group/rig contract. The owner approved the four build choices below on 2026-11-26.

- **a · Storage.** Store the group's authored Interface in the owning canvas document, on the group record keyed by a stable group ID. Each exposed item keeps a stable group-local ID and a reference to the member spore and Interface item. Store the group's face separately on that same record. Project the same IDs on the folded card and the Inside border. A missing member item leaves a visible broken reference, so a rename or removal cannot silently redirect a wire. Legacy frame-only groups still load.
- **b · Reuse.** Keep the group local to its canvas in Lap 2. Defer promotion to a reusable module or instrument. This preserves ordinary event and control groups without introducing a silent audio outlet or changing the instrument contract.
- **c · Rig Interface.** Project one Interface from existing explicitly exposed items and declared public ports. Keep track membership, persona and mood selection, and policy internals in their existing views. Include a mood or policy value only when the core already exposes it as a stable, typed, addressable item. Render an exposed finite choice with pills. Preserve the current RigFace behavior while moving eligible entries to the common projection.
- **d · Long defaults.** Reuse the hidden-port affordance to cap the default card's visible rows. A single expansion reveals the full Interface in stable order. This is presentation state. It leaves the full Interface addressable, keeps the Inside border complete, and leaves authored face choices untouched.

In Deck only, split body picking and anchor persistence from the device mapping. Verify a pore and its control after reload. The hardware mapping belongs to the venue/deck stage environment. Verify MIDI and DMX independently and prove that two venues using one rig keep separate assignments.

**Cut from Lap 2:** story controls, any default behavior for bare model drops, inter-deck audio streaming, and reader/XR sound rollout. Story stays on the shared Spores view. Lap 1 review notes are separate from the cable slice. Keep the reviewed commits and both worktrees as they stand during this work.

**Pass criteria:** native and WASM rig edits exercise the same Rust operations and reload successfully, XR rule edits save and undo/redo through the existing experience session, and face and body changes round-trip under the approved storage and presentation rules. Verify a group's exposed IDs and outside cables survive fold, enter and reload, a missing member stays diagnosable, and expanding a long default reveals all items without changing the authored Interface. Include real host evidence, `npm run check` and fresh full default-tier `npm run deck:ci` in independent review.

## Not in this
- OSCT's audio engine: SCUTOONS' sound runs in the deck's engine; only the words and the Interface are shared.
- Moving XR's rule logic into Rust.
- The relay: nothing new crosses the network in lap 1.

## Open
0. Audio between decks as a stream – not planned; today only events and levels cross. Say if it should be researched.
1. What a bare 3D model dropped into a scene becomes.
2. (answered 2026-11-26: a face per spore, the default is the Interface – model point 10.) What that leaves: **(a, b) answered 2026-11-26: "this canvas first – it's a low level"** – a group with a face is this canvas's; its Interface is stored on the group (the contract's `Group` is only a frame today – id, label, colour, spores, folded – and gains it) and its face shows when the group is folded. Later, not now: "keep as a module" (the group used again; in a rig that is an instrument, which must have a sound outlet today, so a group without sound could not be one yet). **(c, d) answered 2026-11-26** in "Create face from selection" (approved by the owner in Codex's session): a rig's Interface from explicitly exposed items and declared public ports, tracks · moods · personas · policy stay in their views; a long default card capped by the hidden-port affordance.
3. Whether a story spore (a chapter, a choice) gets controls at all, or only ports.
