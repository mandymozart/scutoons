<!-- status: concept for the owner (2026-11-30, lap 3, epic #903) – the strip as the one section renderer, staged as a view; how Chapter and the former Storyboard share it, and how it grows into a timeline whose events survive rendering. Answered context: S1 (one Chapter workspace, Storyboard its Blocked lens) and P1b. Nothing decided, no tickets. Written by 626.b on the owner's prompt: "i use slices in chapter editor … a film strip can go both ways, perhaps the editor can also … a timeline of some sort with attached events. a final rendered film can also still keep the events we place and then fire off related content." Correction same day: "strip vs the stage both have different responsibilities." -->
# The strip: one renderer for sections, the stage stays the host

## The owner's idea

Slices in the chapter editor and shots in the former Storyboard are the same thing drawn by two renderers — a vertical strip (webtoon) and a horizontal filmstrip (storyboard). If the strip is one renderer that goes both ways, and a section with a length is a clip, the same component becomes a timeline; and if the events we place on sections ride along into the rendered film, the film itself can fire related content while it plays.

## What exists today

- **Two strips already, two directions.** `creator/src/lib/components/slice/strip-canvas.svelte` draws the chapter's slices vertically in reading order (testids `strip-*`, the scrolled canvas of the chapter editor). The storyboard's filmstrip draws its shots horizontally. Both are "every section in order, one after another."
- **Direction already lives on the group, not the medium.** `shared/content/src/storyboard/types.ts`: `StoryboardGroup.renderer.type: 'vertical' | 'horizontal'`, `params.endless` for loop360 — the data already says a run of sections has a direction and can loop.
- **Events already attach to sections.** `VNSliceEvent` on slices (`shared/content/src/content.ts`), `SbEvent` on storyboard shots and groups (`types.ts`), `SliceItem` actions `none · pickup · events`. Slice items already run VN events on tap.
- **The stage is a cell host, not a renderer.** `shared/ui/src/editor/stage.ts` (`VIEW_STATES`, cells, slot rects), `stage-zones.svelte`, `stage-toolbar.*` (lap 3 Stage C): the stage owns which views are open where; a view inside a cell is the workspace's business. `filmstrip` is already a stageable view in the chapter preset.
- **Playing is already event-driven.** Spores wake things by events (`deck/protocol/src/spore_network.rs` threads/stubs; STORY-TO-FINISHED §9 "spores wake clips by events"). A played medium firing events is the mechanism the platform already runs on.
- **Lenses are decided** (S1): a lens draws every section in one state — Written, Blocked, Sketched, Made, Placed, Out. The strip is the natural stage view each lens draws on.

## The model

1. **The strip is a view; the stage is its host.** The stage keeps its responsibilities — cells, staged/panel/folded states, the stage toolbar, drag between zones. The strip keeps its own — order, direction, cell size, scroll. A workspace stages a strip view the way it stages a tree or an inspector. Nothing about the stage changes for the strip to go sideways.

2. **Direction is a property of the strip view, of the group it draws — never of the workspace.**
   - A strip reads its group's `renderer.type` (`vertical | horizontal`) as today; the view can also *display* a vertical group horizontally (the filmstrip already draws the same sections sideways). Display direction is a view toggle; authored direction stays data.
   - Vertical = reading order (webtoon scroll). Horizontal = playing order (filmstrip, animatic, timeline). Same cells, same order, same furthest-state draw.

3. **A section's cell renders its furthest state (S1) — the strip doesn't know states.** The strip asks each section for its cell; the section's own render picks text card, blocking schematic, sketch, made art or placed slice. One cell component serves the script lens (all Written), the Storyboard/Blocked lens, and the mixed "how far is it" strip.

4. **Time is a property of the cell, not of the strip.** A section gains a length only when a medium gives it one (a clip's in/out, a take's length, a slice's reading-time estimate). A horizontal strip that knows lengths draws its cells *by* length — and that is a timeline: the same component, its x-axis now seconds instead of count.

5. **Lanes are parallel strips locked to one scroll origin.** Picture, sound, events, camera are strips of different cell kinds sharing the same time axis — each lane a strip filtered by kind, scrolled together. This is not a new component; it is the strip with a ruler and a kind filter, stacked.

6. **Events are on the section, and they outlive the render.** Section-start/-end are implicit events; `VNSliceEvent`/`SbEvent` are explicit ones. Rendering a film (export/Generate) emits both the pictures **and an event manifest** — a time-coded list of the section's events — so whatever plays the film (the reader, the deck, a show) fires them at their times: sound, flashes, outlets, votes, the related content. The film is literally a weave of timed events; P1b's Levels map could show it as one.

7. **Editing stays on the picked section, whatever the direction.** The slice editor's tools (text, item, piece, sample, event on the stage toolbar) act on the picked cell; turning the strip sideways doesn't re-home them. The timeline's extra tools (split, trim, lane pick) join the same toolbar as tools of the *view*, shown when a timeline strip is staged.

## What it replaces — and what it doesn't

- Replaces: the storyboard's own filmstrip as a separate renderer (it becomes the strip staged horizontally under the Blocked lens); the idea that "timeline" is a new workspace.
- Doesn't replace: the stage (`stage-zones`, `VIEW_STATES`, toolbars) — the strip is a guest in it; the section document model (still to be decided how far sections replace shots/slices, STORY-TO-FINISHED §7 open points); the deck's playback machinery — the manifest feeds it, it doesn't rebuild it.

## Drawn for the owner

- **ST1** – one strip, two directions: the same chapter's sections in the V strip (reading) and the H strip (playing), one section picked in both.
- **ST2** – the strip becomes a timeline: H strip, lengths, a ruler, three lanes (picture · sound · events).
- **ST3** – the film keeps its events: a rendered film playing, its manifest firing a sound and an outlet at their times.
- **ST4** – question card: where the length lives (on the section vs. on the clip-in-the-medium), and whether the manifest is a document (kept, editable, versioned like a subtitle track) or a by-product of export.

## Open points

1. **Where a length lives.** On the section itself (one truth, but a section in two media would share it) or on the section-in-a-medium (a clip's own in/out)? Leaning: on the medium — STORY-TO-FINISHED §7 "a medium is an order, not a copy" already puts order on the medium.
2. **The event manifest's form.** A document beside the film (editable, a track members can fix after render) or computed at play? Leaning: a document — it is content, and "fire related content" wants editing.
3. **Lanes for shows and XR.** A show's row already fires scenes on events — is a show a strip where every section is a scene? Probably yes conceptually, but the show's ordering is by trigger, not sequence — a lane model, not a strip. Park it.
4. **How far in lap 3.** Stage G (S1) builds the shared Chapter workspace with today's two renderers; the one-strip merge is a follow-on — draw now, build the strip-merge ticket only if the owner takes the picture.
