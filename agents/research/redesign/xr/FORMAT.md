Status 2026-12-04. Option 1 is decided. This is the step 1 format for owner reading on #1124, before the dependent work on #1136 and #1139.

# What goes in an XR scene

The Cat Pope poster needs one scene. The sheet of paper is a **surface**. The picture the phone recognises is a **target**. The figure, its light and its group stand on that target. Changing the print size changes where the picture fits. Moving the phone changes where the figure is drawn. Neither action makes another copy of the figure.

An experience scene is an ordinary `scene:<id>` whose resolved contents include a surface, a target or a geo location marker. Any one suffices, including an item inherited from a base scene. A disabled target still counts as authored content. The Scene workspace can determine this by reading the scene. The Story representation keeps `kind: "scene"` and the same scene address. A storyfront pick for `experience:<id>` belongs to the story scene and publishes with its chapter. [One model, sections 2.2, 2.6 and 8](../unification/MODEL.md)

## What the author saves

The following field names and examples are proposed for step 2. The current Rust document reads format 2, checks its fields and already places a holder in metres from a named spot. Extend that document with an optional ordered `item` list, empty when absent. Give every item a stable scene-local `id`, a `kind` and an optional display label. Resolve parents by id in the final scene. The order of siblings is their order in the list. A rename of a label or a reorder preserves references, event bindings and overwrites. [SceneDocument and Holder](../../../../deck/space/src/scene_document.rs) and [base resolution](../../../../deck/space/src/scene_based.rs)

| Item | Fields and meaning |
|---|---|
| Surface (`surface`) | `width` and `height` measure the finished sheet or wall in metres. Its centre is `at: [x,y,z]` in scene metres. Its `turn: [rx,ry,rz]` is in degrees, Euler XYZ. Both triples default to zero. A flat sheet faces up. Its right edge is towards +X and its top towards −Z. A turn of +90° about X stands it on a wall facing +Z. A paper preset fills the two dimensions. |
| Target (`target`) | `image` is the Library reference to the printed picture. `width` and `height` give its physical rectangle in metres. The editor can fill the height from the original image aspect ratio. On a sheet, `parent` names its surface and `corner: [right,down]` measures from that sheet's top left to the picture's top left, in metres. With no sheet, the target can stand alone at the scene's `at` and `turn`, with the same centre and axes as a surface. `enabled` defaults to true. |
| Geo location marker (`geo`) | A floor anchor has named `latitude` and `longitude` in WGS 84 degrees. Its `at` is the corresponding ground point in the local scene, in metres. For a known marker mounted above that point, the proposed survey fields are `height` in metres above the floor and `facing` in degrees clockwise from true north. Leave either absent when unknown. Zero height means on the floor. A surveyed printed target can be identified by its local target id in `target`. |

**Recognition.** OSCT's target carries the printed image, an optional prepared image with the source width and height in pixels, and a switch to use the original. Carry these as optional `recognition: { image, sourceWidthPx, sourceHeightPx }` and `recognitionOff` on the target. Use the prepared file when available and selected, otherwise use the printed picture. Changing the printed image invalidates its prepared data. Switching preparation off keeps the data for later. Switching the *target* off keeps its place and children and excludes it from tracking. The Inspector can show a measured strength when one exists. The illustrative score in XD2 is not author input. [OSCT surface and target definitions](https://github.com/mandymozart/osct/blob/a075781596e84bc798b16596d46027c4aa692653/shared/types/game-config.ts#L258-L425) and [SCUTOONS reader copy](../../../../shared/xr-engine/osct/shared/types/game-config.ts)

**Position outdoors or in a venue.** GPS narrows the search to a site. A surveyed image or a new content QR code refines the position. A later floor tracker can hold it between sightings. The stored marker is enough to identify and place a ground point in the editor. #714 owns accuracy, how an author surveys a site, the QR parameters and what happens if a printed marker moves. Existing printed links keep their meaning. [Geo-anchor decision and open questions](https://github.com/mandymozart/scutoons/issues/714)

## One poster, at its printed size

The example uses the A3 dimensions and names from XD1 and XD2. File references and the offset are illustrative. This is a proposed scene document. The `group` and `model` rows show where step 3's ordinary parts fit.

```json
{
  "format": 2,
  "id": "poster-wall",
  "node": [{"id": "space", "kind": "space"}],
  "item": [
    {"id": "sheet", "kind": "surface", "label": "Cat Pope poster, A3", "width": 0.297, "height": 0.420, "turn": [90, 0, 0]},
    {"id": "catpope", "kind": "target", "parent": "sheet", "corner": [0, 0], "width": 0.297, "height": 0.420, "image": "image:poster/catpope.png"},
    {"id": "figure", "kind": "group", "parent": "catpope", "at": [0, 0.012, 0]},
    {"id": "robe", "kind": "model", "parent": "figure", "ref": "model:poster/robe.glb"}
  ]
}
```

The Inspector reads **297 × 420 mm** for both rectangles. It divides authored millimetres by 1,000 on input and multiplies scene lengths by 1,000 for display. A part stands at the centre of its parent by default, with unit scale and zero turn. On the flat target, +Y points out of the print. Here the figure stands 12 mm in front of the upright poster. Its robe follows the group. Holders can use the same parent and their existing `at` offset where they would otherwise use a set's `spot`. Each placement has one parent frame. A group, model, image, video or light can also stand freely in any scene. [Scene editor plan and XD1/XD2](https://github.com/mandymozart/scutoons/blob/e616e02fc774c0ce0b113a6149e0a48df5b4cf06/agents/research/redesign/xr/PLAN.md)

To find a target centre on a flat sheet of size W × H, take its corner (u,v) and its size w × h. Its centre in sheet coordinates is `[u + w/2 − W/2, 0, v + h/2 − H/2]`. Apply the sheet's pose once. A phone sighting supplies the target frame directly. Match its image centre, face normal and right edge to the authored target, then apply the children's local transforms. The existing reader measures offsets in full image widths. At its tracker boundary a 0.012 m offset for this 0.297 m picture is 0.012 / 0.297 image widths. Prepared-frame padding is already accounted for by the tracker's width factor. Screen pixels, tracker updates and camera poses never enter the saved scene. [Reader anchor calculation](../../../../shared/xr-engine/osct/engine/src/scene/xr8.ts) and [reader research, section 2](../../XR-DECK-RENDERER.md)

## What the target sends

Each event identifies the scene, the target's stable id and one event word. For the example a listener can select scene `poster-wall`, target `catpope` and `found`. Two scenes can each have a target named `catpope`. The core keeps tracking state per target in the running scene.

| Input to the running scene | What its listeners hear |
|---|---|
| First sighting of an enabled target, or sighting after loss | One `found`. Further poses update placement silently. |
| A tap that hits the tracked target or a part standing on it | One `tap` from that target. A miss produces no target event. |
| Loss of a tracked target | One `lost`. Repeated losses produce no event. A disabled target ignores new sightings and taps. |

The editor's manual found/lost control and the phone adapter feed the same core transitions. Spores can wire `found` to play the overlay, `tap` to a sound, or `lost` to hide it. Those actions belong to the scene's wiring. The existing story listener handles cast actions such as join and leave. #1136 adds target events a listener can hear, and #1140 supplies the authoring and looks when a scene needs them. OSCT's entries, book index, unlock list and executable plugin text have no fields in this format. [Core step](https://github.com/mandymozart/scutoons/issues/1136) and [owner's decisions](https://github.com/mandymozart/scutoons/issues/482#issuecomment-7387218401)

## What an experience owns

An experience opens as the tree level above its ordered scenes in the deck editor's Scene workspace. Its catalog address is `experience:<id>`. The document keeps the localized title, existing experience type, toon ids and an ordered list of scene addresses. Reordering the list changes the tree order. A target found in a scene selects the matching representation for the experience storyfront. A standalone poster can be authored without a chapter. [Catalog fields and types](../../../../shared/content/src/xr.ts) and [Library and Publish step](https://github.com/mandymozart/scutoons/issues/1139)

```json
{
  "id": "catpope-posters",
  "title": {"en": "Cat Pope posters"},
  "type": "poster",
  "toons": ["catpope"],
  "scenes": ["scene:poster-wall", "scene:foyer"]
}
```

Each listed address resolves to its own scene document. Editing or publishing a scene uses the ordinary scene path. The experience supplies membership and order. The toon supplies the public pages. The January poster continues to use the imported shape and existing reader. The owner dropped the OSCT import and conversion step. #1117 owns future reader playback. [Recorded sequence](https://github.com/mandymozart/scutoons/issues/1124#issuecomment-7387440820) and [reader epic](https://github.com/mandymozart/scutoons/issues/1117)

## How to check the format after the owner reads it

1. **Scene round trip, #1136.** Read an existing format 2 scene with no items. Read and save an A3 sheet and target, then read them again. Compare ids, parents and metre values. Also classify a scene containing just a disabled target, a surface or a geo marker. Resolve a derived scene with an inherited target and an overwritten width by item id.
2. **Bad placements, #1136.** Report the item and field for a duplicate id, a missing or cyclic parent, a target corner without a surface, both a corner and a free pose, a holder with both parent and spot, non-finite coordinates, a non-positive rectangle, or latitude/longitude outside ±90°/±180°. Report dangling or wrong-kind image and survey references when their catalog or scene is resolved.
3. **Headless events, #1136.** Feed found, pose update, tap, lost, lost, tap, found. Expect exactly `found, tap, lost, found` from the named target. A listener for another target hears none. A disabled target produces none on the same input.
4. **Experience round trip, #1139.** Create the two-scene example from the Library. Open the second scene, move it first, publish and reopen. Check both scene addresses and the new order. Report an unresolved scene address before Publish. The experience row stores each scene by reference.
