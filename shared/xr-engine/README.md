# @scutoons/xr-engine

The reader's XR engine and its content contract (#482): three.js, image tracking with the 8th Wall engine, the
experience's configuration (scenes, surfaces, entries, targets, entities), its guards and the plugin runtime.

**`osct/` is SCUTOONS' code.** It was taken from OSCT (the owner's repository, branch `develop`, commit `e7852303` of
2026-11-23: app 6.3.2, content schema 6.0, plugin API 4.0) and is edited here since (owner 2026-12-07,
`grep -n '\[xr\]' agents/decisions/xr.md`). OSCT is a source of ideas, not of updates: take only what the reader needs,
and only concepts that fit SCUTOONS' architecture. XR is edited in the deck, not in a browser editor, and sound is the
deck core's engine (#1117 replaces this engine's rendering with the deck). The folder keeps its name and layout until
then, so its history stays readable.

The engine is checked against SCUTOONS's three.js 0.186.1. OSCT's own tests (vitest) did not come along.

## Using it
- **An app imports `@scutoons/xr-engine/reader`** (`src/reader.ts`, the package's one entry): `openXr(container,
  configuration, plugins, scene, options)` reads a configuration and builds one scene. Its types come from `src/reader-api.ts`,
  which imports none of the engine's files: an app's own TypeScript settings (the viewer's NodeNext) refuse them, so they
  are only checked here. `reader.ts` must fit those declarations; `npm run check` says when it does not.
- `src/load.ts` reads the configuration and loads the experience's plugin code for the reader.
- The engine's files import each other through `@shared/*`. The viewer maps it to `shared/xr-engine/osct/shared` in
  SvelteKit's `kit.alias`.
- The tracker loads the 8th Wall engine's files (`xr.js`, `xr-tracking.js`, npm `@8thwall/engine` 0.1.0, MIT) from
  the app's own origin; the app serves them with their LICENSE.

## Expressions
A rule's condition and a set action's value are expressions of the core's XR dialect (`deck/story/src/expr/xr.rs`, `XR`
in `expr/mod.rs`): plain variables, no functions, no dotted names. The engine reaches it through
`@scutoons/content/xr-expressions`, so the content core must be installed first (the viewer's root layout does). The
dialect's acceptance vectors, `server/schema/tables/xr-expr.vectors.json`, are frozen: they are what OSCT e7852303's
`shared/text/expressions.ts` answered, generated before that file was deleted (#1170), with the four places where the
core answers otherwise listed under `knownDifferences`.

## Sound
`osct/engine/src/scene/media.ts` (a video's or audio file's sound through the HTML media element, muted until a tap) and
the subtitles are what the deck core's audio engine replaces; OSCT's later sound work is not taken over.
