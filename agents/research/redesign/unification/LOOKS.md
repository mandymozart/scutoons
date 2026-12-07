Status: owner answered 2026-12-03 (§8). The Story stage now switches shared renderer modes and edits stored pick looks (§9, #1120). Sections 1–7 retain the original investigation at aa2d6f9e8; their proposals are superseded by §8. Full D9 acceptance remains #1130.

# LOOKS: one scene drawn as blocking, as previs or in detail

The owner, 2026-12-02: *"depending on the rendering goal of the blocking, the pre vis animations or a detail storyfront 3d, we can switch."* Decided 2026-12-03 (*"Yes, both"*): the look is a switch on the stage and is also saved with a pick (MODEL.md 2.6). Drawn on `draft.html?s=U1`: the pills Blocking, Previs, Detail on the stage, and the Inspector row "Rendering: blocking".

## 1. What exists today

**Nothing in the deck is called blocking, previs or detail.** A grep of `deck/` finds the words only for threads and sockets. The word "look" is taken five times already:
- `deck/editor/src/tools.rs:33` `tools::Look`: the camera switcher (free view, the primary camera, a shot).
- `deck/editor/src/tokens.rs:12` `tokens::Look`: the editor's UI theme and size.
- `deck/space/src/cast.rs:67` `Form::Look`: a cast member standing as its 3D form instead of a card.
- `deck/space/src/shaders/space.wgsl:11` `frame.look`: time, the room's light, the glow, the hue.
- `creator/src/lib/storyboard/render/sin-pass.ts:8` `LookParams`: the storyboard's black and white pass.

**Today's blocking view is the creator's storyboard 3D view**, three.js in TypeScript (`creator/src/lib/storyboard/render/`):
- One hard light, never diffuse, the Sin City look the owner chose 2026-10-09 (`scene.ts:1-4`). The lights: a hemisphere fill only as much as the shot's softness, a point or directional key, a rim (`scene.ts:255-278`). Every material is plain white Lambert (`scene.ts:147`).
- Figures are posable figurines without textures (`figures.ts:1-5`), or the character's own model posed by the same pose table (`human-gltf.ts`, `models.ts`).
- Sets are a few simple shapes per place plus props picked from the action text (`sets.ts:1-4`).
- The look itself: lit, normals and an object id mask, thresholded to pure black and white, ink only where one thing ends (`sin-pass.ts:1-4`, normals at 99, the id mask at 150).
- The light is stored per shot: key, height, source, shadow, azimuth, elevation, softness, accent, rim (`shot-inspector.svelte:70-89`, checked in `shared/content/src/storyboard/validate.ts:82`).
- It makes the still handed to a generator (`render-shot.ts:1-4`).

**The deck's stage already draws close to a previs**, in the core (`deck/space`):
- The set's glb unlit, its texture times the baked vertex light (`glb.rs:1-7`, `space.wgsl:85`).
- Each member as a card, its model or its being (`cast.rs:120-142`, the rule at 106-115); a model skinned and posed by its idle or first clip (`figure.rs:1-3`); modules' instances as placeholder shapes (`drawn.rs:1-4`).
- A soft key light on figures (`space.wgsl:137`), the beings' glow as up to 16 point lights (`space.wgsl:16-17`, 57-60), fog (`space.wgsl:12`).
- The post stack: bloom, curves, pixelate, fxaa, as the scene lists them (`post.rs:1-8`).
- The scene document has no light list (`scene_document.rs:49-85`); its light is one number on the space node (`space/mod.rs:299`). Cameras, shots and moves are in it (`scene_document.rs:83`).

**Quality and tiers today:** four run-time presets low to ultra (`quality.rs:71-79`), each a render size, fxaa, bloom, how many beings light the room and a frame cap (`quality.rs:321-333`). The tiers lean, full and showpiece exist only as module sets so far (RENDER-TIERS.md "Gaps").

So the blocking lives in TypeScript and the previs in the core. Once a blocking is a scene on the deck's stage (MODEL.md section 4, step 3), its drawing belongs to the core (RULES A1, A2), and the three.js renderer is a twin to retire (A6).

## 2. The three looks *(my reading)*

One rule for all three, the same as RENDER-TIERS' rule for tiers: **a look changes how the scene is drawn, never what happens** – the same places, times, cameras, keys and sound. Switching never moves a figure or a cut.

| | Blocking | Previs | Detail |
|---|---|---|---|
| For | who stands where, what the camera sees; the generator's still | timing and camera; the capture for a generator's video (#1121) | what the audience gets |
| Figures | the model in plain white, else the card as a silhouette; items as cards | the model with its textures, else the card | as previs |
| Motion | keys and camera moves play; figures hold their pose, clips do not play | everything plays: takes, moves, clips, the song | as previs |
| Set | its geometry in plain white, no textures, no baked light | its textures and baked light (today's `fs_room`) | as previs |
| Light | one hard key and a rim from the shot's light, a fill by its softness | today's: baked light and the soft key | everything the scene has, the beings' glow included |
| Look | black and white at a threshold, ink where one thing ends (the storyboard's) | plain colour, fog | the scene's post stack, shader nodes, spores effects, toon edges once built (L5) |
| Cost | cheapest; every tier, phones too | cheap; every tier | the deck's tier decides |

Blocking's ink needs the prepass RULES L5 already names for toon edges: depth, normal, object id. So blocking and the later toon edges share one pass, built once.

## 3. Looks, tiers and quality

Three separate things, read in this order *(my reading)*:
1. **The look:** what the author asks for. Saved with a pick, switched on the stage.
2. **The tier:** what the build carries (lean, full, showpiece; RULES L2, L3).
3. **The quality level:** what the governor allows this second (`quality.rs`).

The picture is the look, capped by the tier, then by the quality. Blocking and previs draw the same on every tier, so a pick saved as blocking plays alike on a Pi and an RTX, and blocking is the natural base golden (A4; goldens per tier are still #921's question). Detail on a lean deck is detail with its lean fallbacks; an effect marked required is refused by its name (L3). The look never lifts a deck above its tier, and the tier never changes the look.

## 4. A switch on the stage, saved with a pick

- **On the stage:** the pills Blocking, Previs, Detail (U1), a view setting of the editor like the camera switcher, not stored in the scene. *(my reading)* It never writes the pick.
- **With a pick:** the pick's look is set in the pick's Inspector; opening a pick turns the stage to its look. *(my reading)*
- **What plays:** a deck playing a show row draws the row's pick in its look; an experience the same. The webtoon's picks have no look: a webtoon scene is a kind of its own with its own renderer (PLAN round 2, line 5).

## 5. The look field the pick needs (for C2, #1082)

Stored on the story scene, in each pick (MODEL.md 2.6):

```
picks: [
  { by: "show:feilchen-live", rep: "story-25-blocking", look: "previs" }
]
```

- `look`: a string, exactly one of `"blocking"`, `"previs"`, `"detail"`. Lowercase, no other value.
- Present only when `rep` names a representation of kind `scene`; required there. On any other pick it is refused (MODEL.md section 6, #1082's refusals).
- One type for both sides by the contract (RULES A6, [contract]): the Rust enum in the core, serde lowercase, the TypeScript type generated from it. Because "Look" is taken five times (section 1), the type is named `SceneLook` in code; the stored word stays `look`. *(my reading)*
- Until the build ticket, nothing reads more than the name (MODEL.md 2.6).

## 6. Questions for the owner

1. **Is blocking the storyboard's look** (black and white, one hard light, ink where a thing ends)? Recommended: yes, ported to the core. Other way: a neutral grey clay look.
2. **Do animation clips play in blocking?** Recommended: no; keys and camera moves play, figures hold their pose. Other way: clips play in all three.
3. **Previs as in section 2** (textures, baked light, clips, fog; no post, glow or effects)? Recommended: yes.
4. **Detail is everything the scene has, capped by the deck's tier and quality?** Recommended: yes. Other way: detail as its own fixed set of passes.
5. **The prepass on lean decks too**, so blocking looks the same everywhere (touches #921, RULES L7)? Recommended: yes, at a low size. Other way: blocking on lean without ink.
6. **The shot's light** (key, height, source, shadow, angles, softness, accent, rim): recommended, the migration (#1083, #1089) carries it into the blocking's camera shot, and blocking and previs light by it. Other way: it stays storyboard data and blocking uses one fixed key.
7. **Does the stage switch write the pick?** Recommended: no; the pick's look is set in its Inspector, the stage switch is a view only. Other way: the switch writes the open pick.
8. **The stored shape** of section 5 (`look` on scene picks only, required, three values; `SceneLook` in code)? Recommended: yes.
9. **A new pick's look:** recommended, the stage's look at the moment the pick is made. Other way: always detail.

## 7. The build ticket that follows (sketch)

**"Story: one scene drawn as blocking, previs or detail on the deck's stage"**, area deck, complexity L, line 1 (the core) with a small line 2 part (the pills). Needs first: #1082 C2 (the field), #1094 D1 (a scene on the Story stage), the owner's answers above.
- `deck/space`: `SceneLook` and one pure plan per look (which passes, materials, lights run), reported by the headless host as it reports forms today (`cast.rs:20`).
- Blocking: white material for set and figures, the shot's key and rim, the prepass (depth, normal, id) and an ink pass in WGSL under `shaders/post` (sin-pass.ts ported); no post, fog or glow.
- Previs: today's stage without post, glow and shader nodes. Detail: today's stage whole.
- A pick plays in its look on a deck (through the sequence core, C2-x).
- Line 2: the pills on the editor's stage, the look in the pick's Inspector.
- Acceptance: headless vectors per look (which passes run); the blocking golden equal on lean and full; `deck:ci`, `check:core-only`, twins introduced: none.
- Then, its own ticket: the creator's three.js storyboard renderer goes (A6).
- Left out (RULES L1, filled when a scene needs it): toon edges on detail, showpiece effects, clustered lights.

## 8. The owner's answers (2026-12-03)
- **1, blocking:** *"for the looks we can go for grey for blocked now. super simple."* Blocking is a plain grey clay look: grey material on set and figures, the shot's light, no ink, no storyboard black and white. So the ink pass and its prepass are not built now, and question 5 (the prepass on lean decks) falls away.
- **2 to 4, 6 to 9:** *"the rest is fine"*, as recommended: clips hold in blocking; previs = textures, baked light, clips, fog, no post or effects; detail = everything, capped by tier and quality; the migration carries the shot's light into the blocking's camera shot; the stage switch is a view only; `look` on scene picks only, required, three values (`SceneLook` in code); a new pick takes the stage's look.
- **Thought aloud, not to build yet:** *"i would love to add a module slot later for looks so we can create our own prepasses with rust modules and spores ... eventually this is were a modular real time generator can go to render scenes just like the 3d is doing now."* A look may one day be a slot that takes a Rust module (wired in the Spores canvas) with its own prepasses, the place for a modular real-time generator. Recorded only; the build ticket keeps the three looks fixed and leaves room for it (one plan per look, not hard-wired passes).

The build ticket (section 7) changes accordingly: blocking draws grey clay lit by the shot's key and rim, no ink pass in WGSL, no prepass; the rest as sketched.

## 9. Current incremental implementation

The native and browser Story stages share the Blocking / Previs / Detail pills. A storyfront button reads that named pick's look; the stage pills override only the current scene/representation/storyfront view. The Inspector's Rendering pills edit that pick through the chapter draft/save mechanism, independently of the stage override.

`Space::scene_look` defaults to detail, preserving existing callers. Blocking draws room, models, module shapes and solid beings as grey clay, cards as grey silhouettes, holds model clips at time zero, and disables fog, post, emitted point lights and ghost shells. Previs keeps textures/baked light, clips and fog, without the post chain, emitted point lights, ghost shells or animated figure/card/head/tube glow. Detail retains the existing quality-limited renderer. Camera and scene-key clocks are unchanged.

This increment uses the renderer's existing soft camera key for clay, not shot key/rim data. It does not introduce hardware tiers, change the scene graph's shader-node execution, replace image/video layer materials, propagate picks through show/experience playback, create picks, or retire the old TypeScript storyboard renderer. These remain within the existing build scope in #1130; they are not new aesthetic decisions. The owner's grey-clay/previs/detail definitions are answered; #921 still owns the independent tier/capability architecture.
