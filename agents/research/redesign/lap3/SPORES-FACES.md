<!-- status: concept, round 1 (2026-11-26, lap 3, epic #903) – one wiring for the deck, the creator and XR in the deck's Spores widget, with OSCT's model of a module (Interface · Inside · three faces). Decided by the owner: one widget for all wiring, Flow and the other graph views gone, Module no workspace of its own (NOTES.md notes 36, 37). Everything under "The model in SCUTOONS" and "The laps" is the proposal the tickets are cut from. Read for it: OSCT feature/373-sound-lap1 (f32e398f), SCUTOONS main 99ca65565, the XR session's drafts (wip/482-xr-experiences-7f10f7). Screens: draft.html F1–F4. -->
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
| **Node face** | the module's card on the canvas, with its own choice of the Interface's items as ports and controls | plain cards with every port, no controls |
| **Inspector face** | its section in the Inspector | rows of numbers for every item |
| **Body face** | what is on the 3D model; a port there is a **pore** | pores as press zones (a pore wins over the node's tap); no controls, not placeable in the editor |
| Port and control | two switches per item and face: where a wire plugs in · where a hand sets the value | drawn |
| A link | `{from: {at, item}, to: {at, item}, depth}` – inside one experience | yes |
| Create face from selection, macros, the mapping tool | | drawn only |

The prototype (`agents/design/claw-faces/`) shows all four views of one network working: the inside, the node face, the Inspector face, the body face with cables as hoses. It is the reference for behaviour.

## What SCUTOONS already has for each word
| OSCT's word | In SCUTOONS today | The gap |
|---|---|---|
| Module | module → instrument → rig, layers of one mechanism (law.md) | none |
| Interface | three partial ones: an instrument's `expose` (path, label, range – `deck/space/src/rig/instrument.rs`), a module's registered ports with ranges and defaults (`modreg.rs` `ModuleDef`), and `RigFace` / `Addressable` – "what a rig lists to the editor" (`rig/face.rs`) | one named thing with items for inlets, outlets and events; "how many wires" (the engine has the rule: a control inlet one, audio and events many) |
| Inside | decided 2026-11-09: "an instrument is entered, like a lower level of a tree … from outside only the outlets"; the core has the levels (`rig/wiring.rs` `wire_view`: Rig · Track · Node) and the contract has them (`Weave.levels`, `Spore.enter`, `stubs`) | the widget drops all three when it draws (`deck/spores/src/weave.rs`) |
| Node face | a spore's card: pins with a read-only value | controls on the card; the choice of items (the contract's `Port.hidden` exists and is dropped) |
| Inspector face | the deck's Inspector with a track's knobs | the choice and order of items |
| Body face, pore | the Rigging workspace wires **on the being in 3D** already (ports on the model, cables as hoses – `deck/editor/src/wires.rs`); the contract knows a pore (`Matter::Organic`); a rig has a `Body` and `Attached` parts | placing a pore by a click; controls on the body |
| A link's end | an **address** – `/deck:left/scene:nave/character:catpope/analog:synth.volume` (one parser, `deck/space/src/rig/address.rs`); a far end is a world node | none – this is where SCUTOONS reaches further: OSCT's `{at, item}` is the relative address |
| Where a module lives | a holder's Modules slot, a scene's `modules`, a rig placed in a scene | dragging one in (below) |

So the model is not new to SCUTOONS – it names what the deck has in three places and adds two things the deck lacks: **faces as a choice of the Interface**, and **the Inside shown with the Interface at its borders**.

## The model in SCUTOONS
1. **One widget draws every wiring**: the deck's Spores widget (`deck/spores`), native in the deck and through wasm in the creator. Flow, the Generate stub, the Sound design's Nodes tab and OSCT's own Logic canvas (never shown in SCUTOONS) are not drawn any more.
2. **One contract, a projector and ops per scope** (as `spore_network` says today): each scope turns its own documents into a weave and takes edits back as ops – story (the creator), XR (OSCT's logic package), rig and show (the Rust core). The widget never knows a document.
3. **A spore has an Interface.** The weave carries it: items with id, label, signal, direction, range, default, unit and `accepts`. For a rig it is read from `expose` and the module's ports; for XR from OSCT's module table; for a story spore it is its ports.
4. **Three faces, each a choice of the Interface.** A face entry = an item, whether it has a port, and a control from one fixed set (scrub · pills · toggle · button · knob, and displays: wave · scope · level · steps), plus its place (a slot on the card · section and order in the Inspector · an anchor on the model). The node face and the Inspector face are the editor's; the body face is content.
5. **The Inside is one more level.** Entering a spore (double press, Enter) shows what is wired in it; its Interface stands at the level's borders – inlets left, outlets right. A cable that leaves the level ends there, named by the address of its other end. This is P1b's edge port: one thing, not two.
6. **Every end of an event or a control wire is an address** (audio is different – see "Audio goes up, not across"). A wire is stored in the listener's own document as today; what a border port shows is the far end's address, shortened to what differs from here. A far end (another scene, deck, toon) is dashed.
7. **Port and pore.** A port connects to something cybernetic, a pore to something organic (decided 2026-11-22); on a body both sit on the model, the pore where a reader or a performer touches.
8. **XR is a scope like the others.** Its levels are the experience, a scene, a target's node – entered the same way; a found target is a spore's outlet; its sound modules (when the engine copy reaches OSCT's sound) are spores with the same Interface. Nothing of XR's rules moves into Rust: the projector stays OSCT's logic package.
9. **Module gets no workspace.** A module is made and wired where it is used: dropped from the Library onto a holder, a camera or the stage, entered in Spores.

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
Read from the code: a slot is added only through the Inspector's Add pill (a typeahead: slot · character | persona | look | item, video · kind), and only while nothing plays. A drop from the Library fills a slot that already exists and never makes one; with no fitting slot it refuses ("no empty slot on this stage takes …"). A dropped image needs an empty layer first. Model, video and audio entries are refused on a scene.

Proposed, and drawn on F4: **a drop makes what it needs.** A character or an item dropped on the stage makes its slot at that spot and fills it; an image makes its layer; a video its video node; a module attaches to the member it is dropped on, or to the scene when dropped on the empty stage. Open: what a bare 3D model becomes in a scene (an item without a catalog entry, or a new holder kind).

## The laps
**Lap 1 – the widget learns levels and the Interface; Flow is Spores. Local only.**
- The contract gains `interface` and `faces`; the widget keeps levels, `enter` and stubs, draws the path and the border ports, and a control on a card.
- The wasm host gets its hand (a lifted cable is drawn) and sends the new gestures; the creator's Spores tab passes them to the scope in front.
- The Flow workspace and tab show the Spores view of the story; the Flow renderer and the Generate stub are removed.
- The rig's wiring reaches the widget as a weave (read only), with its Interface from `expose`.
- XR's weave gets its levels and `enter`.
- The deck's Scene: a drop makes its slot, layer or video node.
- **Proof:** one weave fixture with two levels, border ports and a knob renders the same native and in wasm; in the local creator Flow opens Spores, a chapter is entered and left by the path; in the deck a character dropped on an empty stage stands there.

**Lap 2 – faces nailed in, editing.** Rewiring a rig in the Spores view; XR's rules edited in it (ops into OSCT's logic package); the Inspector face's choice and order; "Create face from selection"; pores placed by a click on the model; the mapping of MIDI and DMX on the hardware layer (P3).

**Lap 3 – roll-out.** XR's engine copy at OSCT's sound; sound modules in XR; the reader.

## Not in this
- OSCT's audio engine: SCUTOONS' sound runs in the deck's engine; only the words and the Interface are shared.
- Moving XR's rule logic into Rust.
- The relay: nothing new crosses the network in lap 1.

## Open
0. Audio between decks as a stream – not planned; today only events and levels cross. Say if it should be researched.
1. What a bare 3D model dropped into a scene becomes.
2. Whether the Inspector face is stored per spore (as OSCT plans, a derivative of the module's default) or only per module.
3. Whether a story spore (a chapter, a choice) gets controls at all, or only ports.
