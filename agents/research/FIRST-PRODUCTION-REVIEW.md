Status: #1266 · 2026-12-22 · [First Production](first-production.order.json) staged behind Agents [Delta vs GitHub](https://github.com/mandymozart/agents/issues/400) and [Model Assignment UI](https://github.com/mandymozart/agents/issues/441). No dispatch or release.

# First Production: make one encounter, then another

**Acceptance checklist** — Use the [native walkthrough and reader comparison](FIRST-PRODUCTION-RECUT.md). The optional media work is not required.

- [ ] 1. On a disposable draft, recover an edit without losing translations or event targets. Verify an item-only tap in the existing browser (#1272–73).
- [ ] 2. Owner approves selecting, typing, linking and returning from preview on the native desktop page (#1274). The browser studies do not count.
- [ ] 3. A tap reveals the intended translated box across two images. Compare the first page and loading with the original reader on the same device (#1295).
- [ ] 4. Owner places the same asset twice, links only one copy, saves and reads the exact revision on a phone. Change the words and repeat without assistance (#1275–77).
- [ ] 5. Retarget that link in Spores and change it back in Story. Both edit one saved event (#1278, #1280).
- [ ] 6. Owner creates another encounter and plays both choices before and after revision (#1279, #1281).
- [ ] 7. On the combined build, each live answer takes the reader to the same destination as a tap and fires its own cue once (#1282–83).

**Owner decision:** first make a short interactive Cat Pope comic independently. Then perform the same authored encounter live. The first useful result is a tappable item that reveals a line. The MVP also requires an independently authored second encounter, a connection editable in two views and one real stage response to an existing story choice. Work on a disposable local copy with existing art. February is not a gate.

## What the two planners would do

Both received the same [research brief](FIRST-PRODUCTION.md) in fresh sessions. Both found that position-based slice references are the first risk, not proof that a migration is required.

| Decision | Fable 5.2 | GPT-6.3 Astra | Recommendation |
|---|---|---|---|
| Earliest result | Make an 8–12 slice encounter with MCP, play both routes on a phone; build UI as repeated needs emerge. | Place an item and reveal a line in Story; branch later. | Astra. A script can prove reader support, not independent creation. No slice quota. |
| Safe editing | Two probes: ownership and a diff tool; decide stable IDs vs re-keying before UI work. | Probe populated slots, fix or visibly refuse unsafe edits; gate only an unavoidable migration. | Fable's evidence, Astra's gate. Reuse `deck/core/src/history.rs::changes` for diagnosis, compare expected documents in tests. No separate diff product. |
| Universal weaving | Prove the existing data path first. Defer the graph. | Edit the original fields through one Rust operation; project connections back to their home. | Exercise **one** editable thread, not an entire graph engine. A second view must revise the same behaviour, not just draw it. |
| Completion | Owner repeats the demo twice, but item/event UI could remain optional. | Owner makes a second encounter without assistance. | Require a different encounter on another slice and a revision after reopening. Add the owner's cross-media proof below. MCP is optional for setup only. |

Fable's MCP path would be the faster answer to “can the reader play this?” It cannot answer “can the owner make this?” Astra also distinguishes the reader's [current script runner](../../viewer/src/lib/visual-novel/script-runner.ts#L249) from Rust analysis. The [deck event adapter](../../deck/events/src/adapters/story.rs#L12) explicitly leaves choices and jumps to the story. Do not write another interpreter or require a full runtime port for the first reveal.

## Order cut

[Epic 1](https://github.com/mandymozart/scutoons/issues/1270) has seven native sub-issues and [Epic 2](https://github.com/mandymozart/scutoons/issues/1271) has six. The order separates the UI demonstration and reader proof from production editing. #1111–13 remain closed: rendering and navigation are different from independent authoring.

| Epic | Stage | Needs | What the owner can verify |
|---|---|---|---|
| **Make a reader interaction in Story** | A · Existing work survives | None | Structural edits keep ownership, or unsafe operations refuse without a write. Unrelated content survives a real save. |
| | B · Reader understands the interaction | None | A known input shows exactly the expected text box on tap. Record whether the proposed choice sequence works independently. |
| | UI · Desktop rehearsal | A | Show the native gesture and return to the same selection and position. |
| | R · Flat reader proof | B + approved UI | One shared link works across two images without delaying reading. |
| | C · Compose directly | R accepted | Place two instances, move one, add and edit a localised text box, save and reopen. |
| | D · First usable encounter | B reveal + C | Link a tap to a box, play in the actual draft reader, revise and replay. Stop here for owner feedback. |
| **Reuse and perform a branching story** | E · Same action in two views | D + owner review of weave gesture | Rewire an existing reveal to another box in Spores. Story and reader reflect it. Change it back in Story. No duplicate script. |
| | F · Two real outcomes | D + B choice evidence + owner review of choice UI | Author one question with two answers leading to different existing destinations. Keep distinct, stable question and option IDs across revision. Reopen, play both with fresh state, then make a different encounter alone. |
| | G · Perform the same encounter | F for setup; E + setup for final proof | One linked reader, one conductor, one existing stage outlet. Trigger the same outcomes live and observe their stage cues. No second script. |

E and F need not depend on one another. Serialize writes to shared Story files; G1 can use the live lane after F without waiting for E. G2 checks the combined result. If a second view or output needs a second stored behaviour, stop and revisit the contract rather than copying it.

### First epic: tickets and checks

The checks below are not run. Run Cargo commands from `deck/` and npm commands from the repo root. Each ticket owns its acceptance evidence.

- A: [#1272 preservation](https://github.com/mandymozart/scutoons/issues/1272). B: [#1273 reader contract](https://github.com/mandymozart/scutoons/issues/1273). UI: [#1274 design draft](https://github.com/mandymozart/scutoons/issues/1274). R: [#1295 reader comparison](https://github.com/mandymozart/scutoons/issues/1295).
- C: [#1275 placement](https://github.com/mandymozart/scutoons/issues/1275) and [#1276 lettering](https://github.com/mandymozart/scutoons/issues/1276). D: [#1277 first encounter](https://github.com/mandymozart/scutoons/issues/1277).

| Label · size · lane | Outcome and likely files | Deciding check and boundary |
|---|---|---|
| A1 · M · Story | **Keep each slice's work attached.** Extend `deck/ui/src/story_editor/tests.rs` and a test fixture. Trace `page.rs`, `canvas.rs`, `edits.rs` and `deck/spores/src/results/story.rs`. | `cargo test -p deck-ui --features editor story_editor`. Two slots with distinct results, own values, references and translations: swap, insert, remove, recover, reopen. Compare the expected document, not only image order. On a copied local draft verify a real save and stale-base rejection. A reproduced defect blocks A; do not land a failing test alone. |
| UI · S · Story | **Show the editing gesture.** [Creator interaction study and native replay notes](redesign/unification/FIRST-PRODUCTION-INTERACTION.md). Draft on the actual desktop Story page with existing kit controls and disposable data. | Demonstrate selection, placement, lettering, targeting and preview return. Label simulations; stop at a reviewable draft. Owner approval gates R. |
| B1 · M · Reader | **Verify the story the editor must write.** `deck/story/src/validate/group.rs`, `viewer/test/vn-safety.test.ts`, `viewer/src/lib/visual-novel/{slice-items,script-runner}.ts`. Use test fixtures, not a new runner. | `npm run test -w viewer`, `npm run check:chain-vn` plus a placed-item tap in a local reader. `action: events` → `showTextBox` by ID, hidden before tap, correct instance afterwards. Probe two `addChoice` events then `showChoices`; record both destinations and an invalid target. A choice failure holds F only. |
| R · M · Reader | **Verify a translated reveal across images.** Reuse `deck/sequence/`, `deck/sequence-web/` and the existing viewer. | [Compare both traces](FIRST-PRODUCTION-RECUT.md#r--one-flat-encounter-through-the-existing-reader). Stop on a second evaluator, new schema or reader rewrite. |
| C1 · M · Story · after R | **Place and revise an item.** Story Page, Inspector and `deck/editor/src/library.rs`. Reuse an existing catalog item. | Pick twice, move one, save, cold reopen and verify both positions and IDs. Neither the other instance nor the Library source changes. Cut new imports, catalog management and Library redesign. |
| C2 · M · Story · after R | **Write on the page.** `deck/ui/src/story_editor/{page,inspector}.rs`, existing kit text field and `deck/story/src/{lettering,text_box}.rs`. | Add a box, type in place, reposition, edit one locale, save and cold reopen. Reader and editor agree; other locales survive. Test text entry and draft conflict. Cut extra styling, not the shared text engine. C1 and C2 share a writer, not a data dependency. |
| D1 · M · Story · after B reveal, C1 and C2 | **Tap to reveal; revise outside the test harness.** One Rust edit with an explicit target and event ID, the existing draft path, Story controls and a reader check of that version. | Owner creates the link, saves, closes, reopens and reads on a phone; edits it and repeats. Confirm the reader used the saved revision. Preserve prior ordered events or refuse an unsupported edit. No agent, JSON or injected replacement draft. Stop on any unexplained diff. |

**Smallest start after authorisation:** #1272 and #1273 can run independently. #1274 shares the Story writer with #1272. A local safety repair is part of #1272; otherwise visibly refuse unsafe edits before mutation. Test collisions, pending saves and real recovery. Escalate a required migration or wider repair rather than assuming it.

### Second epic: one interaction across views and outputs

| Step | Needs | Acceptance boundary |
|---|---|---|
| [#1278](https://github.com/mandymozart/scutoons/issues/1278) · E1 · M | D, encounter and weave approval | Show the saved item-to-box connection and its single editable home in Spores. Opening it makes no writes. Reuse the widget, not a new graph editor. |
| [#1280](https://github.com/mandymozart/scutoons/issues/1280) · E2 · L | E1 | Retarget the reveal in Spores, cold reopen, change it back in Story and check the reader. Refuse ambiguous edits without mutation. No second stored script. |
| [#1279](https://github.com/mandymozart/scutoons/issues/1279) · F1 · M | B, D, encounter and choice approval | Author two destinations, keep question and option IDs across revision. Use the answer actions proven in B. Stop on a reader/validator mismatch. |
| [#1281](https://github.com/mandymozart/scutoons/issues/1281) · F2 · M | F1 | The owner makes a different encounter unaided. Record version, IDs and both fresh-state traces, not just a fixture replay. |
| [#1282](https://github.com/mandymozart/scutoons/issues/1282) · G1 · M | F2, live approval | Connect the indexed question to two cues. Reuse the path below; check #543 and #707 before adding code. Keep the integrated revision and local setup available for the owner's demonstration. |
| [#1283](https://github.com/mandymozart/scutoons/issues/1283) · G2 · M | E2 + G1, green combined build, paired owner evidence | Read-only review of the owner's real run below. Record proof or the exact failed handoff in the issue. No build, branch or product edits in the review. |

G2 has no merge to trigger a build. The integrator must verify the epic checks on the combined revision before the owner demonstration. Do not rely on a read-only return or `state --built` to run them. Renew evidence if the candidate changes.

### Manual work and Fleet handoff

The owner asked for a cheap shepherd **after both Agents orders**. Check [fleet-workspace](https://agents.porschuetz.de/workspaces/progress?order=agents/fleet-workspace) and then [model-preferences](https://agents.porschuetz.de/workspaces/progress?order=agents/model-preferences) for finished runs and released resources. Record both references on #1266. A quiet lane is not completion. Fleet’s gates are manual, not cross-project triggers. Only the signed-in owner selects Start on [First Production](https://agents.porschuetz.de/workspaces/progress?order=scutoons/first-production). Do not take a run early.

Use the cheapest eligible included route without paid overage. Verify the generated worker instructions match [Agents #440](https://github.com/mandymozart/agents/issues/440) before dispatch. Agree the expected observation before changing code. Run the smallest relevant case on the base where possible, then on the candidate. Name any missing baseline or later replay. For design, agree what the capture must show. Report passed, failed or unverified against the same numbered checks; a green suite does not substitute for the owner.

Proposed managed lanes: `codex-a` for Story, `devin-a` for reader evidence, `codex-b` for live. These are configured lane IDs, not reservations or a way to attach a Delta conversation. Confirm local vendor, device, model, memory and build eligibility before dispatch. One writer per lane. E and F may be interleaved but cannot write Story concurrently.

The [Fleet rollout](https://github.com/mandymozart/agents/issues/362) requires [release proof](https://github.com/mandymozart/agents/issues/371), deployment and an approved canary before the managed SCUTOONS run. Preparing tickets is not a start. Independent pre-work requires owner authorisation, isolated local worktrees and a common agreed base. No simultaneous manual and managed assignment of a ticket. Record the base, branch, exact tip, checks, remaining gaps and ownership on its GitHub issue. Keep work off `main`.

Before lifting the start gate, stop independent writers and reconcile each ticket against the actual integration branch. A branch, closed issue or passing test alone is not integrated work. Only for reviewed, integrated work completed and closed outside the run may the holder use `state --built <ticket> "<commit and evidence>"`. Recheck required builds separately. For partial work, preserve the branch and evidence for the next authorised worker; do not mark it built. For an existing managed run, `save` and `release` hand off to a new holder via the printed `take --handover` command. Reconcile existing markers before using `next`; no second queue.

### Capacity forecast

**22 December 2026, before start.** Earlier work on #1272 (5,756 active seconds, 167,474 new tokens) and #1273 (0 seconds recorded, 36,729 new tokens) predates the order. Zero recorded seconds does not prove zero effort. Preserve this history separately. Budget the remaining checks on the two existing branches, not another implementation. Re-estimate if either repair needs replacing.

The original planning snapshot was 427 worker minutes and 12.2M new tokens (1,122 and 28.0M at the slower settings). It used default model and size groups, including unrelated reviews from Agents. In Progress, the project-only medium benchmark was 32 minutes (33 timed tickets) and 761,222 new tokens (67 tickets). There was no measured SCUTOONS read-only sample for #1283. Neither estimate measures completion.

**Revised basis:** [named comparisons](first-production.order.json) from `GET /api/ticket-records?project=scutoons&order=deck-unification`, verified against the Agents #504 calculation. Each row uses four or five merged, individually booked tickets with positive, complete time and new-token counts. The similarities are judgments about the remaining task, not matches on model or routing size. #1283 uses short inventory and planning reports as a weak proxy for reviewing evidence, **not** the live demonstration itself. Compare again at start. Agents versions before #504 ignore `estimate_peers`.

| Ticket | Remaining work / comparison | Earlier SCUTOONS tickets | Active min | New tokens (k) |
|---|---|---|---:|---:|
| #1272 | Recovery, competing saves and validation | 706, 789, 815, 1085 | 36 / 54 | 474 / 821 |
| #1273 | Replay reader probes and check failures | 789, 815, 1041, 1091 | 19 / 28 | 569 / 1,103 |
| #1274 | Native controls, text entry and replay | 655, 656, 796, 1131, 1132 | 23 / 26 | 436 / 560 |
| #1295 | Reader integration and WASM first-page comparison | 515, 1086, 1090, 1092 | 87 / 150 | 471 / 2,691 |
| #1275 | Placement controls and saved identity | 656, 796, 1082, 1083, 1085 | 28 / 40 | 598 / 821 |
| #1276 | Text input, anchors and locale preservation | 656, 706, 1085, 1131, 1132 | 23 / 45 | 508 / 560 |
| #1277 | Author-to-reader round trip | 515, 706, 1086, 1091 | 54 / 150 | 651 / 2,691 |
| #1278 | Project the saved link into the canvas | 1082, 1197, 1202, 1205 | 49 / 78 | 610 / 819 |
| #1280 | Edit the same link from both views | 1084, 1197, 1199, 1205 | 74 / 347 | 1,341 / 1,962 |
| #1279 | Stable choice data and conditional routes | 706, 1082, 1084, 1090, 1199 | 42 / 54 | 508 / 1,863 |
| #1281 | Regression and saved-encounter checks | 789, 793, 815, 1041 | 25 / 31 | 380 / 1,103 |
| #1282 | Sequence, reader and show integration | 515, 686, 1041, 1090, 1091 | 31 / 33 | 698 / 960 |
| #1283 | Review paired evidence only | 654, 703, 1081, 1116 | 11 / 14 | 177 / 516 |

Pairs are median / nearest-rank P80 per metric. With four observations the latter is the maximum: #1199 drives the 347-minute case for #1280. Sums of ticket percentiles are scenarios, **not** percentiles of the order. Before display rounding: 502 / 1,050 worker minutes, 7,419,566 / 16,471,742 new tokens and $119.21 / $218.42 historical list-price equivalents. These are not bills, subscription allocations or allowance readings.

A and B can overlap. Reach UI review at 59 / 80 minutes, the reader comparison at 146 / 230, and the first phone handoff at 251 / 465. Dependencies alone take at least 385 / 904 minutes through A → UI → R → C → D → E1 → E2 → G2. E and F both edit `deck/ui/src/story_editor/`, `deck/editor/src/story/` and `deck/story/src/flow.rs`. In file order they serialize, yielding 483 / 1,022 minutes with two workers. When both gestures are approved, prefer F1/F2 first: G1 can then overlap E1/E2, saving 31 / 33 minutes. The table uses that overlap.

| Offered lanes | Peak busy | Worker utilization (median / slower) | Elapsed minutes (median / slower) |
|---|---|---|---|
| 1 | 1 | 100% / 100% | 502 / 1,050 |
| 2 | 2 | 56% / 53% | 452 / 989 |
| 3 | 2 | 37% / 35% | 452 / 989 |
| 6 | 2 | 19% / 18% | 452 / 989 |
| 9 | 2 | 12% / 12% | 452 / 989 |

Recommend two concurrent slots, not three reservations. Story occupies 354/825 minutes, Reader 106/178 and Live 42/47 on successive assignments. The overlap assumes eligible watchers and independent device locks; verify Furby, Airbender and Video Station at start. Extra capacities are hypothetical. A shared lock or unavailable watcher can serialize work. Add integration, per-epic builds, final verification and owner review and demonstration waits separately; durations are unknown. No calendar ETA follows from these numbers.

## Cross-media acceptance test

The requirement is reuse, not a particular controller. Proposed smallest proof: the performer uses the existing **Perform → Vote → Override** control in place of tapping a choice. The show owns only the live cue mapping. Story still owns the question, answers, branching and consequences.

1. **Establish the reference.** In an isolated local chapter, take each answer manually from fresh state. Record the saved version, question and option IDs, next story event and destination. Use that exact revision as a local published-version fixture for both clients. The [question index](../../server/src/Domain/Content/FlowIndex.php#L190) includes placed-item events but reads the published version, not a draft. Never publish to production or hand-copy options into the show.
2. **Perform it.** Pick the question through the [existing show picker](../../deck/show/src/story.rs#L238). Connect one consenting driving reader to the local relay. When the question is open, choose an answer from Perform without touching the reader. The [linked reader](../../deck/space/src/linked.rs#L176) must select the matching option by ID and reach the reference outcome. The [result event](../../deck/show/src/subtree.rs#L224) must fire exactly one corresponding cue, e.g. one of two existing images on the stage. Repeat for the other answer. Record the reader and stage together.
3. **Prove it is shared.** Revise the question in Story, retain IDs, refresh the local version and reselect the changed snapshot. No script edits in the show. Verify the revised labels and both cue mappings. A hidden option or a reader at another question must not advance that reader. A stale snapshot warning requires review before the run; do not assume the wire checks the version.
4. **Know when to stop.** A mock relay, screenshot, second editor view, typed copy of the question or two unrelated demos cannot pass G. If the existing path breaks, isolate the failed handoff and review that gap before widening scope. No new controller protocol, rig engine, venue setup, hosted relay or 70-client test is required.

Evidence to reuse, not completed acceptance: #539, #550, #552 and #548. From `deck/` run `cargo test -p deck-show --test vote_row` and `cargo test -p deck-space a_vote_s_result_is_the_reader_s_choice_only_where_it_stands`. Check the [real-relay test](../../viewer/test/reader-session.test.ts#L312) actually ran: its [prerequisite check](../../viewer/test/reader-session.test.ts#L22) looks for `relay.exe` and WASM, so a green suite on a Mac may skip it. The simulated vote-row test and the linked-reader test cover separate halves. The owner-operated local run above is the deciding check.

## What should remain true in the next production

- The chapter owns placements, text and VN event order. Each editable connection resolves to one home in the current revision. Writes use the same Rust edit and validation path; a derived connection with no unambiguous home is read-only. Canvas positions do not own the story. Keep `CanvasDoc` for authored canvases. No silent conversions.
- Reject stale writes, preserve the unsaved proposal and show the conflict. Test deletion, two instances, repeats, invalid targets, hidden choices and bounded loops. Compare initial and revised reader behaviour, not just JSON shape. New runtime decisions belong in Rust, not a TypeScript twin.
- A second **view** proves editing reuse. A second **output** must produce an observable performance from the same choice. A versioned show snapshot is a reference for performance, not another editable decision tree.
- **Independent:** #1230 remains a separate tester commitment. Exercise the existing Mac bundle on a clean machine with owner permission; #1239 concerns clean-install module availability, not #1263's authored rig selection. Keep the VideoToolbox proof separate from an install smoke test. Do not wait on testers to start A or B.
- **Conditional:** inspect #1252/#1158 when the first real connection needs more capabilities, #1245 for a demonstrated pick/drop gap, #1259–62 only for running jobs, #1263 for actual rig playback. No speculative spore catalogue, blanket legacy parity, full Library redesign, AI integration, bulk-import UI, WEBTOON export or February production checklist in this cut. Preserve existing audio and collage data even if their tools come later.

## Measure without turning research into three more epics

| Ambition | Baseline and comparison | Stop rule |
|---|---|---|
| 10× less maintained code | Freeze the brief's crate scope and counting method. Report changed adapters and displaced code too. Compare a like-for-like extension separately; track binary size separately from lines. | No credit for relocating code, deleting tests or losing behaviour. A small extension does not prove a global reduction. |
| 10× faster runtime | On fixed content and hardware, profile frame time and audio deadline misses. If event routing dominates, compare ordered edge indexing on actual event graphs with `cargo test -p deck-events --test no_alloc` and identical traces. | Stop if total workload time does not improve or order, delayed edges, limits or audio regress. The stereo bench alone does not measure event routing. |
| 10× faster editing | Record the first working path before optimisation. Measure keystroke/drag to visible update p95 on the 95-slice fixture plus save/reopen time. `DECK_LATENCY` currently tracks panel drags, not typing. Compare one-box invalidation and atlas reuse only if profiling warrants it. | Stop when the bottleneck lies elsewhere or performance meets the agreed interaction budget. Check identical rendered output. |

Only claim 10× when the same metric is at most one tenth of baseline under comparable conditions, with repeated warm runs, equal quality and preserved results. No estimate from operation counts.

**Before dispatch:** recheck the order format, graph, GitHub holds and estimate after the tool changes. Verify the checkout uses `order/first-production` and its matching `agents/shepherd.json`. Keep the single order branch; no automatic merge to `main`. Use isolated local data, the memory guard and one heavy check per machine. Require touched-crate tests/clippy, applicable viewer/Creator tests, `npm run check:core-only`, `npm run check:deck-deps`, diff review and deck CI per project policy; per epic and at completion use `node scripts/deck-ci.mjs --no-release` and `npm run check`. Release, spending, migration and `main` remain owner decisions.
