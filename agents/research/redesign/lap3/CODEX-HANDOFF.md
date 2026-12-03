<!-- status: hand-over package for Codex, 2026-11-26 – lap 1 of epic #929 (Spores: one wiring), prepared on the owner's word; not started. Written by the lap 3 session with the skill `codex-handoff`. Replace this line with the state when Codex has run. -->
# Spores lap 1 – hand-over to Codex

**Epic:** mandymozart/scutoons#929 · **tickets:** #930–#958 and #959 (30, label `agent:codex`, each about an hour) · part of lap 3 (#903).
**Checkout:** `C:\Development\scutoons-codex-929` · **branch:** `feature/929-spores-lap1`, cut from the lap 3 docs branch (it holds main as of 2026-11-26 and this folder). **Local only:** nothing merged, nothing pushed.

## The package
| Part | Where |
|---|---|
| The model | `SPORES-FACES.md` – "The model in SCUTOONS" (nine points) and "Audio goes up, not across" (seven) |
| The laps | `SPORES-FACES.md` – "The laps"; Codex builds lap 1 |
| The reference for look and behaviour | the pictures `shots/F1…F5`, `P1`, `P1b` (night and day); for how faces behave, OSCT's running prototype on this PC: `C:\Development\osct\osct\agents\design\claw-faces\` (its `HANDOFF.md` says how to start it). It is another project's – read, never changed |
| The tickets | #930–#958 on the epic, in build order; each with What · Files · Done when · Stop and say so, and its model |
| The prompt | `codex-lap1-prompt.txt` |
| The runner | `codex-lap1-run.ps1` – one `codex exec` per ticket on that ticket's model. **Probed 2026-11-26: in Codex's own sandbox it cannot work on this PC** – git refuses the checkout ("dubious ownership", the sandbox is another user) and `gh` is not signed in there. Its `-Sandbox` switch is the owner's to set |

## Starting it (the owner gave the go-ahead on 2026-11-26: "Yes, start is fine")
Not started by the lap 3 session, because the only unattended way it could start is without Codex's sandbox, and that is the owner's choice. Two ways:
1. **The Codex app** (how #923 and OSCT's sound lap ran): open `C:\Development\scutoons-codex-929`, model `gpt-6.2-astra`, effort high, paste `codex-lap1-prompt.txt`. One session builds the whole lap on the strongest model.
2. **The runner**, in your own terminal: `agents
esearch
edesign\lap3\codex-lap1-run.ps1 -Sandbox danger-full-access` – one run per ticket on that ticket's model, as you, unsandboxed. It waits while less than 8 GB of memory is free.
Before either: no other worker should be compiling on this PC (workspace ORCHESTRATION §2: workers one after another) – ask the deck orchestrator for a slot or start it when the night's run is idle.

## The tickets
| Step | Tickets | What |
|---|---|---|
| K · the contract | #930 #931 #959 #932 | a spore's Interface and its faces in the weave schema; an audio stub names its bus, not an address; their problems, once, in Rust |
| W · the widget, levels | #933 #934 #935 #936 #937 #938 | keeps levels, enter, stubs; the path; entering; the Interface as border cards with the far end's address; hidden ports |
| C · the spore face | #939 #940 #941 | controls on a card, their gestures, the kit page's sample |
| H · the browser's hand, the creator | #942 #943 #944 #945 | the new gestures across wasm; a lifted cable drawn and dropped; the scope takes enter, level and ops; the story weave can be entered |
| F · Flow is Spores | #946 #947 #948 | Flow and Generate show the Spores view; the Flow renderer and its two packages go |
| R · the rig | #949 #950 | a rig's wiring as a weave, read only; an instrument's Interface from `expose` |
| X · XR | #951 | XR's weave gets its levels and can be entered, read only |
| D · the deck's Scene | #952 #953 #954 #955 (#956 stretch) | a drop makes its slot, layer or video node |
| Z · close | #957 #958 | native ≡ wasm for one weave; the checks; the report |

**Models** (Codex's, as on this PC on 2026-11-26): `gpt-6.2-astra · high` for the nine tickets that set a contract or draw something new (#930 #931 #936 #937 #939 #943 #949 #953 #957); `gpt-6.2-sol · high` or `medium` for the rest. A ticket's line is the least it may be built on.

## Limits (the prompt has them in full)
Never push, never merge, no deploy, no production or staging writes · commits end `Refs #N`, no AI attribution · generated files only through `npm run generate` · `shared/xr-engine/osct/` is never edited · deck logic stays in Rust, no TS twin · `npm run check` and `npm run deck:ci` before the lap is called done · the creator only on a stack of its own, as `agent@scutoons.test`.

## What lap 1 leaves alone – decided or still open
- Rewiring: lap 1 builds none – the rig's weave is read only here. The rule behind it changed on 2026-11-26 (both apps weave; SPORES-FACES.md "Who weaves where"), so lap 2 weaves a rig in the creator too; lap 1 only must not close that door (the scope's `apply(op)` of #944 is the door).
- XR's rules are not edited; nothing under `osct/` changes. XR's own lap (the XR session's plan, X1–X6) is not part of this.
- No face is stored: a face comes from the scope's projector. Open with the owner (draft F1): a face per spore or per module. Decided 2026-11-26: both apps weave; the XR editor rewires the Inspector face; the body is the deck editor's alone.
- A bare 3D model dropped into a scene stays refused (draft F4's card).
- The owner has not seen F1–F4 when this was written. If he changes the model, the tickets it touches are rewritten before Codex starts.

## Others in the repo
The creator orchestrator and the deck orchestrator work in `C:\Development\scutoons` and its worktrees and merge into local main. Codex's checkout is its own; no other agent edits there while it runs (RULES B7). Files both sides may touch: `deck/editor/src/main.rs`, `deck/editor/src/scene_stage.rs`, `creator/src/lib/shell/panels.ts`, `presets.ts` – when the lap is taken back, main is merged into the branch first.

## How it runs and ends (owner, 2026-11-26)
*"Free to go. Review at the end by Claude."* · *"After self review. One branch for the epic. We only merge when it's done and reviewed."* · *"Communicate through GitHub epic."*
1. **One branch for the epic** – `feature/929-spores-lap1`; no branch per ticket (this replaces RULES B2's branch per issue for this epic).
2. **The channel is the epic #929**: Codex asks with "Question for lap 3:" on a ticket and leaves a line per ticket on the epic; answers start "Answer:", changes "Changed:".
3. **Codex reviews its own work** when the tickets are done, fixes what it finds, and ends its report with "Lap 1 ready for review".
4. **Claude reviews** – #960 – as below.
5. **Merged only when done and reviewed**, on the owner's word.

## Taking it back
Read Codex's report on #929, then the diff, not the report alone. Run each ticket's "Done when" yourself; `npm run check`, `npm run deck:ci`. Check the limits (nothing pushed or merged, no attribution lines, no file under `osct/`, lockfile with the dependency change). Write on #929 what works, what does not and what was cut – lap 2's tickets come from that. The owner decides the merge.
