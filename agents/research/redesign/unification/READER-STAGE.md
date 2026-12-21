Status: #1266 · 2026-12-21 · Astra and Claude Fable 5.2 independent reviews and reciprocal critique. Proposed experiment, not an accepted model, an order change or a parity claim.

# What would let Deck take over a chapter?

**Build one reader entry with Deck in charge of the encounter. Keep the browser in charge of being a browser.** A webtoon preset supplies a fixed-facing reading camera, native scrolling, an initial page width and a default path. No slice tools, mandatory rigs, forced timeline, second saved track, or author-maintained “light version”. A flat composition need not instantiate a 3D world. If the reader needs a second set of rules to run the scene, this design failed.

Open [the drawings](reader-stage.html) directly in a desktop browser. Composition → change the attachment of Whisper, switch DE/EN or solo Screen. Sound → move the nave boundary, choose Score to set the fade. **Audition** fetches two public chapter 2 loops only on request. Reader → tap Cat Pope, then scroll backwards. Ownership and Playback are the proposed schemas. The bottom review bar is not product UI. The actor is a still; the adaptive mix is a Web Audio demonstration with invented target gains, no spatial sound, persistence, real rig or native playback. [Earlier alternatives and camera experiment](one-scene.html) · [prior tradeoffs](ONE-SCENE.md).

## What changed in reciprocal review

- **Astra → Fable.** Adopt the simpler strip as the first proof. Reject one `evaluate(position)` for everything: the same position can mean a preview scrub, a fresh visit, a backwards scroll or a restore. Geometry can be shared; a music bed, a point source and an enter event aren't one gain rule.
- **Fable → Astra.** Adopt the persistent Deck player for new encounters rather than a permanent DOM-only interpretation. Reject a permanent old/new reader split, screen text laid out independently twice and multiple sound editors. Require a real published chapter as the retirement test, not just a synthetic 3D demo.
- **Resolution.** Stage the risks rather than decide on a renderer by preference. Prove the same authored screen on native and browser Deck first, in an isolated reader route with its normal headers. Keep existing reading routes serving old content during testing. Thin platform playback is an implementation option, not a second decision maker. A single old chapter is an early gate, **not sufficient** to remove features used by other titles. Do not start a parallel production editor. No deletion until coverage and rollback have been demonstrated.

## Inventory: assets are not the contract

Read-only sample of the published German [chapter 1](https://api.scutoons.com/api/library/toons/catpope/chapters/1?locale=de) and [chapter 2](https://api.scutoons.com/api/library/toons/catpope/chapters/2?locale=de) on 2026-12-21. These are counts of the served representations, not an audit of every title.

| Cat Pope | Groups V/H | Pictures | Text boxes / tails | Video | Mix changes | Samples | Placed items |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | 11 / 0 | 95 | 127 / 31 | 1 | 6 | 5 | 2 pickups |
| 2 | 9 / 4 | 131 | 81 / 12 | 1 | 26 | 1 | 7 pickups + 1 scripted |

Chapter 2 contains 44 pictures in horizontal groups. One item joins a character, shows a message and leaves. The three 96 kb/s stereo files `calm`, `tension`, `moving` are 1,524,807 bytes combined. `afinfo` estimates 64.68, 26.712 and 35.592 seconds at 48 kHz: roughly **46.5 MiB** as stereo float PCM, before copies. They are **not** three equal loops. The 480p opener is AVC (`avc1`) with audio. All chapter 2 picture rectangles at 1× RGBA would be about **126.5 MiB**; 3× both axes costs nine times that. These are arithmetic estimates, not measured working sets. Each chapter forms one continued chain: [chain lookahead](../../../../deck/sequence/src/lib.rs#L128) alone cannot bound decoded media **within** it.

| Capability | Reuse | Missing or unproven | Relative risk |
|---|---|---|---|
| Flat travel | [Path by length](../../../../deck/space/src/space/dop/track.rs#L158), [camera and holder keys](../../../../deck/space/src/space/scene_curves.rs#L86) | Bind absolute scroll position; pin framing, preserve touch inertia and reading location across resize, stream a visible media window. A timed [Fly](../../../../deck/space/src/space/dop/moves.rs#L95) turns the view; don't use it unchanged. | Medium |
| Screen and text | [Kit screen layers](../../../../deck/space/src/stage/ui.rs#L1), [Rust lettering in WASM](../../../../deck/sequence-web/src/lib.rs#L50), [outlet composition](../../../../deck/outlet/src/compose.rs#L1) | Authored 2D stack, hit order, safe areas, accessible focus and translated runs. [Current text raster](../../../../deck/story/src/text_box.rs#L113) allocates and clips to the slice; [atlas](../../../../deck/kit/src/base/screen.rs#L106) skips wide items. | High |
| 3D, video and FX | [Stage parts](../../../../deck/space/src/space/parts.rs#L81), [scene loader](../../../../deck/space-web/src/scene.rs#L362), [movie slots](../../../../deck/space/src/space/portrait.rs#L227) | [Browser portrait fetch](../../../../shared/live-deck/src/stage-assets.ts#L82) decodes images. Graph video support is not proof of movie textures on parts. Test an actual plane, rig, FX, device loss and memory. | High |
| Audio | [Music block](../../../../deck/engine/src/blocks.rs#L399), [routing](../../../../deck/catalog/src/builtin.rs#L495), [panners](../../../../deck/engine/src/pan.rs#L209), [worker](../../../../shared/live-core/src/index.ts#L1) | Silent [SceneView](../../../../deck/space-web/src/scene.rs#L1) has its own [tempo](../../../../deck/space-web/src/scene.rs#L1015); browser engine [rejects chapter_music](../../../../deck/live-core/src/core_tests.rs#L240). Music delivery starts at zero. Need a clocked media feed and one cue policy, not more mixer controls. | High |
| Publishing and story | [Stable sequence steps](../../../../deck/sequence/src/lib.rs#L29), [existing reader runner](../../../../viewer/src/lib/visual-novel/script-runner.ts#L5) | [Deck chapter node](../../../../deck/space/src/chapter.rs#L47) reads a subset. [Story picks](../../../../deck/story/src/story.rs#L917), [validator](../../../../deck/story/src/validate/chapter.rs#L180) and [server](../../../../server/src/Domain/Content/StoryScenes.php#L71) assume webtoon groups. [Event bridge](../../../../deck/events/src/adapters/story.rs#L12) leaves control flow to the runner. Need revision resolution, progress, choice, reveal and grant parity. | High |

## One editable scene, four coordinate choices

The Tree groups related content for discovery. These groups are not separate documents. Select in the Tree **or** on stage. Inspector exposes attachment, order, localization, timing and action. The existing Timeline displays binding ranges; Spores edits the same binding on demand. A marker or event mark jumps to its owner. No second stored event list.

| Where | Moves with | Example | Drawing and input |
|---|---|---|---|
| Document | The illustration under the reading camera | Lettering, painted object, tap area | Flat, clipped at composition bounds, independent of file edges |
| World | Local parent transform and camera | Rig, set, screen in the set | Perspective/ortho and depth |
| Screen, following | Projected world or document point | A translated bubble over a head | 2D size/offset; hide when anchor is offscreen by default |
| Screen, fixed | Device safe frame | Counter, subtitle, choices | No scene depth, unaffected by camera shake, bloom or render scale |

Screen is an authored pass **after the world and before system UI** ([stage order](../../../../deck/space/src/stage.rs#L782)). It isn't a parallax plane, diagnostic [HUD](../../../../deck/space/src/hud.rs#L1) or the fixed-position [overlay shader](../../../../deck/space/src/shaders/stage/overlay.wgsl#L1). Deck-kit can present a [screen without the full stage](../../../../deck/space/src/stage/light.rs#L1); this is evidence for reuse, not a general-purpose authoring layer today.

Resolve locale once, including fallback and expressions. Draw one visible copy. Generate semantics and hit rectangles from the same layout; preserve an accessible reading order independent of Z. Only interactive screen regions intercept a tap; decorative content passes through. Distinguish a tap from dragging to scroll. Cache tight glyph/box geometry; never allocate a chapter-sized surface. Make clipping, missing font and overflow failures visible during authoring. Pinning a box must not copy its text or sever its action.

### Example ownership schema (illustrative, not wire format)

```text
Story occurrence   cathedral.visit_1 → scene:cathedral@8, presentation:portrait
  action           actor.tap → reveal(line:whisper) · once this visit
Presentation       scrollY → travel → camera:reading.path · fit width, fixed aim
Scene
  holder           actor → character:catpope · follows aisle
  line             whisper → localized text, screen anchor project(actor, head)
  screen           bag → safe top right, reads inventory; no grants
  region           nave → document bounds, observes camera centre
  score            two stereo loops · common session transport, own loop points
  binding          inside(nave) → score targets, fade 3 seconds
  binding          enter(nave) → bell.play · once per visit
  emitter          bell → mono, tower position, listener = camera
Resume             revision, occurrence, marker, optional offset; history separate
```

An unbounded illustration uses a sliding window of file tiles. The stable address for an action or a placement is **never** a tile index. A reusable scene doesn't own the reader's inventory. Avoid silently overwriting a shared scene when editing one use; show whether the edit is to the source or the occurrence.

## Music, sound and locomotion

One Inspector pattern: **source → observes → response → output**. A region can observe the viewport centre, a character, a listener or a pointer. Name which one. A screen tap region should not turn into a speaker. A branch can change the mix while the reader stands still.

| Case | What is sampled | What happens once |
|---|---|---|
| Adaptive score | Travel, scene state or region weight → gain per stem; authored default outside | Start a transport on unlock; align a late stem to elapsed media time modulo its own loop span |
| Spatial bell | Listener-relative direction → stereo pan; independent distance curve → level | Enter event starts the sound subject to repeat/gate |
| Fixed UI sound | User volume and mute, no world attenuation | A confirmed tap can trigger it |

[DBAP normalizes total speaker power](../../../../deck/engine/src/pan.rs#L317); it does **not** implement quieter sound at greater listener distance. Do not pan stereo music as a mono emitter. For v1 one mix authority per bus; refuse conflicting bindings until precedence is designed. Keep synchronized playback independent of score targets: on reversal compute the new target and ramp from the current gain, don't restart the track. Preserve [delayed loading](../../../../viewer/src/lib/audio/AdaptiveMusicPlayer.ts#L344). The current chapter route lacked COOP/COEP on inspection, while `/live/deck` had both; the [transfer transport](../../../../shared/live-core/src/index.ts#L13) exists without isolation. Measure it on the real reading route before requiring headers.

Separate two Rust operations: sample the current presentation from travel, media time and explicit state; advance between positions using an intent (play, preview, jump, restore). Compare identical inputs **including state and time**, not arbitrary histories at the same coordinate. Reconstruct pose/mix on seek. On fast forward process ordered required crossings and stop at a blocking choice; coalesce obsolete ambient targets. No one-shot, grant or story write on preview/restore. A gesture unlocking audio must not replay all skipped sounds. Retain the game's grant authority and stable event keys.

## Build gates, not a rewrite commitment

1. **Baseline and instrument.** Capture the existing reader on the same mid-range phone and iPhone with identical assets, cache state and network. Measure first readable content, scroll frame times, memory across repeated passes, audio unlock/dropouts and resume. Include native scroll, resize, long translations and a cold start. Agree budgets before comparing.
2. **Flat proof first.** On isolated drafts project one existing Scene 19 strip into Deck screen space, native and browser. Fit width, bounded textures, two languages, one fixed HUD, one attached line, tap-to-reveal, named resume. Compare slow/reverse/fling/resize/restore traces, hit bounds, language, reading order, no duplicated effects. If interaction isn't ready, show a noninteractive first frame without consuming cues; reconcile the actual position on readiness.
3. **Prove the two expensive risks before broad editor investment.** In parallel experiments (one build at a time), run the actual chapter loops, delayed join and bell through the browser sound path; separately run a real video plane + Cat Pope rig + one FX. Combine under load. Fail on missing media, silent unlock, accumulating drift, duplicate cues, unreadable text, loss of scrolling or sustained device cost outside budget. Sampled video on scroll is not required. Do not commission a bake/export pipeline as a prerequisite.
4. **Only then finish authoring.** Author one occurrence using native Tree, stage and Inspector, cold reopen, revise DE without touching EN, replay the exact draft on a phone. Prove changing scroll to GO reuses the work. Edit one binding in Spores and back. This revises the purpose of #1274–77; no silent expansion of the current S/M tickets. Preserve #1272 safeguards, #1273 traces and #1278–83's independent encounter and stage tests.
5. **Replace by evidence.** One versioned reader entry and one evaluator per occurrence. Feed an explicit projection of legacy data to the same core in a test harness; no write on open. Compare one intact chapter early, then both chapters and fixtures for every release-critical feature. Check offline/stale drafts, content filtering, existing links and checkpoint upgrades. For each covered behavior, switch consumers and retire its TS decision path together. If full legacy coverage fails, keep the old release live and narrow the pilot. Any stored migration needs its own inventory, approval, dry run and rollback.

## What may wait

| First new pilot must have | Can wait **for that pilot**, not grounds to drop from a published title |
|---|---|
| Vertical native scroll, camera sampling, readable localised text, screen layer and accessible tap targets | Horizontal turns, endless wrap, elaborate typography, tails, animated masks, collage tools |
| One deterministic reveal, checkpoint, reverse and resume | Full VN language, random jumps, all conditions, complicated branches, account-linked rewards |
| Two stereo loops, fade, mute/unlock, gated one-shot | Head tracking, binaural simulation, room acoustics, surround authoring, procedural instruments |
| One still scene first; one real 3D/video/FX stress test before architectural commitment | Free camera, multiple active 3D scenes, scroll-seeking video, arbitrary custom shader chains, XR tracking |
| Measured device fallback and an honest unsupported-content gate | General export, automated recutting, bulk conversion, advanced offline editing, arbitrary live controllers |

The production reader continues to serve existing purchases, progress, inventory, offline downloads, VN, horizontal groups, translations and sensitive-content choices. Authentication, navigation, browser accessibility and platform services stay with the host; they aren't a second creative editor.
