Status 2026-12-03: lane 3 review of stage B (#1076 to #1080, #1119), read only, no gate rerun. Verdict FIX: 3 important, 6 minor, 12 notes. #1075 can close.

# Stage B review: the timeline widget

Candidate feature/1069-line2 at 22a0acf83 (worktree scutoons-line2). The stage's own commits: bd0e29ca2 (B1), b25077210 (B3), 13b757311 (B6), f68f75d4b (B5), 98f463688 (B2), e48ab335f (B4), and the merges of main 0d3124947 and 22a0acf83. Line numbers are the candidate's. Read against RULES A and H, PLAN.md stage B, LINES.md "Review", the six tickets with their comments, and the shots in Temp/scutoons-shots. The reported checks (deck:ci on 22a0acf83, npm check, the creator build, the wasm Clippy and build) were not rerun.

## Verdict: FIX

Finding 1 before the stage goes into main (small). Findings 2 and 3 need a ticket each before stage D starts. The rest can ride with them or go to housekeeping.

What holds: one clock (the widget has no transport, the sample has no AudioContext or timer, the Media tab's playhead is the host's playback through `sync_trim`, media_draw.rs:65); the ruler, the tap and the snapping are on `deck_core::tempo` (ruler.rs:2, :66-98); keys, modes, handles and the four tools go through `deck_core::curve` and `curve::tools` with stable ids (keys.rs:266-274, graph.rs:42-54), the graph is drawn by sampling `way_at` (graph.rs:252-263), the handle limit stays the core's `set_handles`; #1133's Reduce is the one the button and the tool call. Twins introduced: none (the waveform peaks moved from deck/editor/src/media.rs into the kit, not copied). Grounds are the kit's see-through tokens only (`panel()`, `surface_head`, `control`), no literal colour, sizes in rem; the names are the designs' (Time, Beats, Both; Normalise, Reduce, Smooth, Retime; Step, Linear, Bezier, Ease). Both merge resolutions are right: the kit page keeps both the Stage and the Timeline tab and both header buttons; the second merge keeps lap 3's Spores on B1's `CanvasSurface`, lap 3's widget methods are all in wasm.ts, and its `set_clear` is covered by `paint`'s ground (surface.rs:197-208, lib.rs:369).

## Findings

1. **important**, deck/editor/src/media_draw.rs:59 with deck/kit/src/editor/timeline/ruler.rs:19-28 and timeline.rs:85-90. The Media tab's timeline opens on Both and draws its beats row at the widget's own default tempo (`Config::default()`, 120). Nothing in deck/editor ever calls `set_bpm` or `set_ruler_mode` on it, so at any other tempo the bars are wrong, right above a trim readout that reads beats at the clock's tempo (`Reading::tempo`, media_draw.rs:13-16). A second tempo number (A4, A6). Fix: in `draw`, set the line's tempo and meter from `reading.tempo` each frame (the widget needs a meter setter, `per_bar` is fixed today), and show Time only when the tempo is not known.
2. **important**, creator/src/lib/components/page/kit-timeline.svelte:152-161 and timeline-curve-controls.svelte (whole). The ruler switch, the BPM field, Tap tempo, the mode pills, the four tools and their parameters exist only as Svelte controls on the /kit sample. deck-kit's widget draws none of them, so the native editor (the Media tab now, the Story workspace in D) has no ruler switch, no tempo entry and no curve tools. The web would hold controls the deck lacks, the reverse of H8 and H12. Fix: a ticket before #1098 D5 that draws this bar in deck-kit (the widget's own head row) and removes the Svelte copies from the sample.
3. **important**, deck/spores-web/Cargo.toml:20, src/lib.rs:7-9, src/timeline_media.rs:10-11. The /kit sample (`TimelineSample`), deck-media with its software video decoder and two fixture files are compiled into spores_web, the wasm the creator loads in production for the Spores canvas (9.3 MB as built in the worktree; the size before was not measured). L3: no code compiled in that is not run. Fix: put the sample behind a cargo feature or in a crate of its own that only the kit page loads, and note the size before and after on #1119.
4. **minor**, deck/editor/src/media_draw.rs:160 (the old `timeline` function, removed in f68f75d4b). Two things the old trim line drew are gone and not reported as left out: the whole file with the shown stretch marked, and the asset's span under a use's trim (a use cuts only inside it). #1080 says "as before". Fix: give the trim form a second, muted span (the asset's) in the widget, or record both as cut on #1080.
5. **minor**, deck/kit/src/editor/timeline/keys.rs:266-280. A dragged key that would pass a key that is not picked freezes where the last accepted move left it: `retime` refuses, the arm returns without clamping, and in the graph the value stops following too. Fix: clamp the offset to the neighbours' times before `retime`, and apply the value delta in every case.
6. **minor**, deck/kit/src/editor/timeline/keys/graph.rs:158-165. A Bezier key with flat handles shows grips a quarter of the way out, but the curve reads handles of no length. The first pixel of a drag writes the shown grip and the shape jumps. Fix: draw a flat handle on its key, or write the grip's default when the mode is set to Bezier (graph.rs:43-48).
7. **minor**, #1079 and deck/editor/src/dop.rs:973-980. B4 has no closeout comment on its ticket (LINES "Report"), and the DOP panel's Reduce was not replayed on the desktop: the shots show only /kit, and the test (dop.rs:1293-1311) checks that the button is offered, not what a press does. Fix: the closeout comment, and one hand check of Reduce on a recorded take with a shot.
8. **minor**, creator/src/lib/components/page/timeline-curve-controls.svelte:20-25, :71, :78. The tools' starting values (0.05, 1.5, 0.8) and the unit "s" are typed in TS; `edit_curve` takes the curve's own time unit (graph.rs:27), so "s" is wrong for a curve in beats. Fix: goes with finding 2; until then read the unit from the widget.
9. **minor**, deck/kit/src/editor/timeline/input.rs:256. Zoom stops at 16 times the whole span. On a chapter of some minutes that is far from a frame. Fix: limit by a shortest visible span (about ten frames) instead of a factor.
10. **note**, timeline.rs:27-43, :47, keys.rs:98-104. The widget owns a copy of its data: lanes are a flat list by index, clips have no id, there is no setter that keeps zoom, scroll and what is open, and `input` returns only "taken". A host learns of an edit by comparing (`clips()`, `key_row().curve()`); the Media tab already polls `trim_drag` (media_tab.rs:118-139). See "For stage D".
11. **note**, timeline.rs:31-33. One curve per lane, one key row open at a time, one graph. U2's tracks are the scene tree with every Inspector field.
12. **note**, ruler.rs:25, :44-55. One constant tempo with beat zero at time zero; no tempo changes, no offset (stage A's finding 13 again). keys.rs:115-123 converts key times with that one factor.
13. **note**, keys.rs:115-123. `key_scale` ends in `expect`. Safe while the time bases are seconds, beats and bars; a base that needs another reference would panic in the draw. Fix at the next touch: return an Option.
14. **note**, keys.rs:281-286, graph.rs:136-142. A value dragged in the graph has no range; the widget does not know the field's. Opacity can leave 0 to 1.
15. **note**, input.rs:3-16. Events carry no modifier keys: no add to a selection, no snapping held off.
16. **note**, input.rs:197-210. A clip may be dragged to any lane that has room. Lanes have no kind.
17. **note**, media.rs:94-124, :239-252. "Not rendered" is also drawn before and after a sound. Right for a rendered video; for a song it is silence. Hearing a sound while scrubbing is reported as left out on #1119.
18. **note**, graph.rs:82-84 and keys/draw.rs:25-33. The Curve and Keys toggle is a one-tab pill row used as a button, labelled with the other state, and the whole header row takes the press, not only the pill. Fix with finding 2: the kit's button.
19. **note**, U2 draws the base's curve dashed under a representation's. The graph draws one curve. Stage E.
20. **note**, the Svelte storyboard timeline (creator/src/lib/components/storyboard/storyboard-timeline.svelte, `@scutoons/ui` Timeline) stays a second timeline until stage F, as planned.
21. **note**, kit-timeline.svelte:169. The canvas's hover text is a paragraph of instructions. Fine for a sample (H14: on request), not a pattern for D.

## Against the tickets

- #1076 B1: met (night and day shots; move, trim, scrub, zoom, scroll; a clip stops at its neighbour).
- #1077 B2: met (hollow, filled, picked, marked; box, move, add, delete; the value changes). See 5.
- #1078 B3: met on /kit (bars every 2 s at 120, snapping by the ruler shown, BPM entry and tap on the core's tempo). The controls are Svelte (2).
- #1079 B4: met on /kit (handles, the mode per key, the four tools on picked ids). No closeout comment (7). See 6.
- #1080 B5: met for trim and scrub (hand checked by the owner). See 1 and 4.
- #1119 B6: met (wave, frame strip, lengths, "Not rendered", scrub moves the preview through the widget's playhead). See 3.
- #1075 A3, what it waited for: the Reduce button is in the DOP panel (dop.rs:641-645, :973-980), offered only for a take, calling `SceneEdit::reduce_take` with the core's `TAKE_EYE_TOL`. **#1075 can close** once stage B is in main; the hand check of finding 7 belongs to it.

## For stage D

- The widget needs a host API before the Story workspace builds on it: ids for lanes and clips, setters that keep the view, and edits handed back as events the host turns into scene edits and undo steps (10).
- Lanes as a tree with several curves per track, more than one row open (11).
- The tempo and meter come from the scene's clock every frame, never from the widget (1, 12); a tempo with changes needs the core's tempo map in the ruler.
- The ruler and curve controls in deck-kit before D5 (2), and the wasm host for D7 is a real widget class, not `TimelineSample`, with the sample out of the production wasm (3).
- Playback: the widget is driven by `set_playhead` only. D6's animatic must drive it from the sequence core's cursor (C2), not from a timer in the host.
- Value ranges and units per field from the catalogue (14), modifier keys (15), lane kinds (16), a deeper zoom (9).
- Media lanes take ready peaks and a frame list in the screen's pictures; D needs thumbnails made on demand for real files, and the sound heard while scrubbing through the core's preview transport (17).
