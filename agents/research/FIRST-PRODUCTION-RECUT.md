Status: #1266 · 2026-12-22 · Staging the reviewed order. Native UI approval, implementation and the optional media epic are separate decisions.

# First Production: author once, read in the existing browser

**First useful result:** on an isolated Cat Pope draft, place the same Library item twice, link just one instance to a translated line, reopen, read on a phone, revise and read again. The owner does this without an agent or JSON. **MVP completion** still requires the second encounter, two editing views of one link and one real live response in [#1271](https://github.com/mandymozart/scutoons/issues/1271).

Keep the browser's page flow, native gestures, first screen, lookahead, adaptive loading, caching, offline support, accessible presentation, language and account services. Deck supplies the editor and shared creative rules. A flat comic must not start a GPU scene, a rig engine or an audio worker to show its first picture. Prepare heavier capabilities only for content that uses them. Do not remove working behavior to pass a pilot.

This changes the **sequence** proposed in [the renderer review](redesign/unification/READER-STAGE.md#build-gates-not-a-rewrite-commitment). Prove the lightweight path before production controls. Prove the expensive paths before committing to their rollout, **not** before the owner can make a comic. Don't replace the reader or build a second page editor.

## UI review: what #1274 must settle

The [native Tree and Inspector](../../deck/ui/src/story_editor/draw.rs#L8) stay visible by default. Keep the existing workspace host. The drawings below describe states, not three workspaces. The group is a real reading and scripting boundary; the cuts between image files are not creative objects.

```text
COMPOSE       Cat Pope / 02 / Cathedral                    DE     Preview
Story                    Page · continuous art              Inspector
▾ Cathedral              ┌────────────────────────┐        Sunglasses · left
  ▾ Artwork              │                        │        Source    Library ↗
      Sunglasses · left ⚡│   ◉ left      ◉ right  │        Position  x   y
      Sunglasses · right │                        │        On tap    Reveal
      “Kein Laut.”     T │     “Kein Laut.”       │        Target    Kein Laut.
  ▸ Screen               │                        │        Pick on page / New box
  ▸ Sound              ♪ └────────────────────────┘        Spores ↗
  +               Filter                                    Saved revision A

PICK TARGET   Same source and scroll position. Eligible boxes light up.
              Click the actual words. Esc restores the old link and focus.

PREVIEW       Existing reader · revision A        Return to editing
              Right tap: no reveal. Left tap: reveal the German line.
              Return to the same selection, zoom, locale and scroll position.
```

| Study evidence | Review decision | Native replay to show |
|---|---|---|
| [Continuous camera](redesign/unification/one-scene.html?camera) vs [padded Page cells](../../deck/ui/src/story_editor/page.rs#L356) | Default to connected artwork, not cards. The fitted artwork rectangle, not its cell, owns hit coordinates. Cuts are optional guides. | Zoom and scroll, select across a seam, then drag. Text, target and pointer must agree. Changing zoom never changes a link. |
| [Tree marks](redesign/unification/scene-19.html#treeRows) currently count only slice scripts and filter by child matches | Roll up scripts owned by group, area **and item**. Separate audio, item and lettering marks. Use the existing footer filter, not an Events editor. | A group-only script remains discoverable without a matching child. An item-only tap is discoverable without a dummy group event. Clearing the filter restores context. |
| [First study](redesign/unification/first-production.html#tapControls) lets the artist pick or create a target; [latest drawing](redesign/unification/reader-stage.html#inspector) hard-codes the actor tap | Carry the first gesture forward. Show the words, store the box ID. Two instances share the asset, not the action. | Pick an existing line, cancel retargeting, then create a linked line and type in place. Esc cancels the whole new-box operation. Duplicate wording must not select the wrong box. |
| The [latest drawing](redesign/unification/reader-stage.html#timeline) always shows Travel and Mix; its `show('edit')` resets the selection to `line` | Show controls for the selected thing. Travel is an optional Timeline view. Mix appears for sound, Spores on demand. The comparison footer and architecture diagrams are **not** product navigation. | Preview from the second placement, return to that placement. Show the selected revision, pending save or conflict. Never silently preview an older revision. |
| [Screen study](redesign/unification/reader-stage.html#hud) demonstrates following vs fixed, not actual placement | Separate **where drawn** (document, world, screen) from **attached to** (none, object). A screen label can follow a world point without becoming world geometry. Hide unsupported controls. | Show document lettering first. Later, scroll past a fixed title and a following line. Decorative HUD never eats a scroll or tap. |

Use the real Story Page, Inspector, kit text entry and a disposable fixture for the desktop replay. Show normal desktop and 744-pixel width. Mark simulated gestures; a browser drawing is not native acceptance. Get explicit approval of selection, typing, linking and preview return **before C**. Approval of this plan does not approve those gestures.

## Order and issue disposition

The [order](first-production.order.json) holds #1270 and #1271. R is [#1295](https://github.com/mandymozart/scutoons/issues/1295): the #1273 fixtures cover a single image, not the two-image comparison. M1–M5 remain proposals outside the order.

| Phase | Epic / issue | Needs | Done when / stop |
|---|---|---|---|
| 0 · Reconcile | #1270 · A #1272, B #1273 | Start gate | Check the actual integrated base and manual tips. Finish outstanding live recovery and reader evidence; don't reassign already verified work. |
| 1 · Review UI | #1270 · UI #1274 | Same writer after #1272; B may run separately | Native replay above. No production controls. Record approval or requested changes. |
| 2 · Prove the boundary | #1270 · R #1295 | UI, B and design approval | One flat strip, one reveal, one shared decision, existing browser loading. Decide whether the current format suffices before widening any ticket. |
| 3 · Compose | #1270 · C #1275 and #1276 | R accepted | Save and reopen independent placements and localized lettering. Serialize both through the Story lane. No new Library, HUD engine or migration. |
| 4 · First useful result | #1270 · D #1277, retain | B + C | Owner performs both revisions on a phone using the exact saved draft. Stop for review. |
| 5 · Reuse | #1271 · E1 #1278 → E2 #1280; F1 #1279 → F2 #1281 | D + encounter review; separate weave and choice approvals | Same link edited from either view. Two real outcomes, then a different unaided encounter. No copied script. |
| 6 · Perform | #1271 · G1 #1282 → G2 #1283 | G1 after F2 + live approval; G2 after E2 + G1 + combined build and paired evidence | Keep the [actual linked-reader test](FIRST-PRODUCTION-REVIEW.md#cross-media-acceptance-test). No substitute demo or public release. |
| Optional after D | **New epic proposal:** Bring a scene to life on demand | Separate approval after D | A selected encounter gains motion and sound without making flat chapters pay for them. Not a prerequisite for E, F or G. |

### Phase 0: evidence, not assumed completion

| Ticket | Reported branch / tip, to recheck | Before crediting it |
|---|---|---|
| [#1272](https://github.com/mandymozart/scutoons/issues/1272) | `fix/1272-slice-ownership` · `2440f11abc9003f02f412e39d9071063a2b6ce7e` | Verify inclusion and diff. Fixtures and injected conflict are not actual editor undo or competing saves. Save a disposable draft, cold reopen, recover and reject a stale write without losing the proposal. |
| [#1273](https://github.com/mandymozart/scutoons/issues/1273) | `test/1273-reader-contract` · `5896c47cca6501e73e08afd48a7e465f36f99463` | Review both scripts and corrected chain checks, not just the first commit. Verify item-only hidden/reveal, no unintended blocking, repeat and choice evidence on the chosen base. |

### R · One flat encounter through the existing reader

Child #1295 of #1270 · `chore` · `area:deck` · `complexity:M` (bounded proof, not a runtime port). Owner: “already got read good flow and loading logics etc in the browser reader.”

- **Input:** a disposable copy of one vertical group with two unequal-height images; one tap on one placement reveals one box across their seam. Keep the current chapter format and use stable placement, event and box IDs. No authored slice numbers in links.
- **Prove:** use a shared Rust operation to resolve the one link for Story and the browser. Trace the existing [group-wide reader references](../../viewer/src/lib/components/toon/slice.svelte#L213) and [validator](../../deck/story/src/validate/group.rs#L2561) first. Exercise that same operation in native and WASM; no second reveal evaluator or legacy double fire. No forced conversion of older content.
- **Compare:** with the same device, asset revision, cache/network conditions and actual reading route, capture baseline and candidate first readable frame, loaded bundles, request window, frame times and memory. Verify normal scroll, keyboard, backtrack, resize, language switch, offline reopen and a slow/failed core load. Keep the [first-screen/idle boundary](../../viewer/src/lib/sequence-core.ts#L139); no blank first page, uncontrolled grant or dropped required interaction. No extra 3D engine, music worker or entire-chapter preload on the flat path.
- **Deliver:** a pair of traces and saved diff, agreed device budgets and a pass/fail recommendation. Run `cargo test -p deck-story`, `cargo test -p sequence-web` in `deck/` and `npm run test -w viewer` at root. A scripted fixture is appropriate here, not for D.
- **Stop:** if this needs a new published schema, independent player or rewriting the VN runner, isolate that decision and re-estimate. Do not tuck it into #1275. If existing coverage already proves the exact contract, reuse the evidence rather than filing a duplicate.

### Scope changes to existing tickets (retain their original checks)

- **#1275:** attach existing Library assets at the pointer; move one of two instances and inspect both IDs. Use one placement command from Tree, stage and Inspector. The current storage anchor is an adapter detail. If a move would change identity, hit order or ownership unexpectedly, explain and refuse before writing.
- **#1276:** type in place with the shared kit field, including IME, cancel and one-locale edits. Move a linked box across one vertical seam in its group, preserving ID, scale, tail and selection. Check undo, conflicts, stacking, translations, 95-image typing latency and the stored diff. No recutting or cross-group move.
- **#1277:** use the two-instance proof from the wireframe. Link the intended instance, save, reopen, verify the other doesn't reveal the line, revise and repeat in the real reader. No injected draft, no JSON edits. Evidence includes exact revisions, DE/EN, identifiers and untouched unrelated content.
- **#1278–83:** retain the existing graph. E/F can be planned independently but share one Story writer. G2 is read-only and does not trigger a build. No new dependency on the optional epic.

### Optional epic: Bring a scene to life on demand

Owner: “i want to also just use our 3d characeters and place them in scenes or in front of images or videos and put some text boxes. apply some cool fx. and go with it.” These are candidate cuts, not an instruction to file all five today. Require the relevant UI replay and explicit approval first. Check earlier work (#515, #775, #1122, #1245, #1263) before creating anything.

| Key / proposed title | Needs | Scope and acceptance | Cut or stop |
|---|---|---|---|
| M1 · Bind travel to authored markers | D | Map absolute browser scroll to a fixed-facing camera or a placement. Restore by occurrence and marker, not file index. Compare forward, reverse, fling, resize and restore; re-cut the artwork without changing the saved place. | No global progress reset; stop for explicit persistence/upgrade review. |
| M2 · Pin or attach translated text | M1 | One DE/EN line uses a fixed screen point or projected placement, with shared hit bounds, reading order and safe frame. Test over moving artwork and at two widths. | No second layout engine or interactive HUD builder. |
| M3 · Mix a score inside a region | M1 | Two unequal loops, one region, one gated sample. Enter/leave, late join, mute/unlock, background/return. Reverse changes gains, not the media clock. Test actual reading-route headers. | No mandatory sound startup, surround, binaural or acoustic simulation. |
| M4 · Load one mixed-media scene when near | M1 | Use browser lookahead to prepare one video plane, real 3D holder and one FX on demand. Show a fast first picture, release resources on exit, and measure repeated visits. | A standalone video node isn't plane playback. Stop on unsupported essential media or device budget failure. |
| M5 · Reuse one saved encounter across targets | M2 + M3 + M4 | Save, cold reopen, change language, move the path off the sound region, re-read and drive the same bindings with GO. Compare traces and combined device cost against R. | No second author-maintained version; keep the existing release if critical behavior or accessibility regresses. |

M1–M5 require fresh estimates and file scopes, including the validation/API work for any new representation. They are **not** part of the current lane allowlists. No general renderer replacement, automatic migration or bulk export in this cut.

## Handoff

Follow the [start conditions and manual reconciliation](FIRST-PRODUCTION-REVIEW.md#manual-work-and-fleet-handoff). Use the [order](first-production.order.json) for stages, gates and writable paths. The reader lane owns both probes and the shared native/WASM proof. Stop for review if that proof needs another writer or a broader interface. Do not start optional media work.
