# @scutoons/xr-engine

OSCT's XR engine and its content contract, for the reader's XR mode (#482): three.js, image tracking with the 8th Wall
engine, the experience's configuration (scenes, surfaces, entries, targets, entities), its guards and the plugin runtime.

**`osct/` is an unchanged copy. Never edit a file in it.** A change belongs in OSCT; here it arrives with the next copy.

| | |
|---|---|
| source | the OSCT repository (the owner's), branch `develop` |
| commit | `e7852303` (2026-11-23): app 6.3.2, content schema 6.0, plugin API 4.0 – OSCT 6.0 says listen instead of hear itself; no stored experience needed a migration (the test copy's poster was imported again at 6.0, #790) |
| copied | `engine/src` without its tests (58 files) and the files of `shared/` it imports, followed through (25 files) |
| tests | OSCT's own (`engine/src/**/__tests__`, vitest) stay there; `npm run check` here is the type check against SCUTOONS's three.js |

The copy is checked against SCUTOONS’s three.js 0.186.1.

Once OSCT publishes the engine and the contract as packages with a tag, this copy is replaced by that pin.

## Using it
- **An app imports `@scutoons/xr-engine/reader`** (`src/reader.ts`, SCUTOONS's own): `openXr(container, configuration,
  scene, options)` reads a configuration and builds one scene. Its types come from `src/reader-api.ts`, which imports
  none of OSCT's files: an app's own TypeScript settings (the viewer's NodeNext) refuse them, so they are only checked
  here. `reader.ts` must fit those declarations; `npm run check` says when it does not.
- `src/load.ts` reads the configuration and loads the experience's plugin code for the reader.
- The copied files import each other through `@shared/*`. The viewer maps it to
  `shared/xr-engine/osct/shared` in SvelteKit's `kit.alias`.
- `@scutoons/xr-engine/scene` is the scene (`ArScene`), `…/tracker` the 8th Wall image tracker (kept apart so only
  the page that scans loads it), `…/content` the configuration loader, `…/contract` the configuration's types.
- The tracker loads the 8th Wall engine's files (`xr.js`, `xr-tracking.js`, npm `@8thwall/engine` 0.1.0, MIT) from
  the app's own origin; the app serves them with their LICENSE.

## Expressions
The copy's `osct/shared/text/expressions.ts` is an older form of SCUTOONS's expression language. The core has the same
dialect (`deck/story/src/expr/xr.rs`, `XR` in `expr/mod.rs`), reached through `@scutoons/content/xr-expressions` under the
same names. `server/schema/tables/xr-expr.vectors.json` holds both to the same answers, and lists where they differ.
The copied files still import their own: it goes when they do, or when OSCT takes the functions from outside.

## Taking a newer OSCT
Export `engine` and `shared` at the new commit (`git archive <commit> engine shared`). Copy
`engine/src` without `__tests__` and the files it imports from `shared`, write the commit into the
table above, and run `npm run check -w @scutoons/xr-engine`. Run
`node --experimental-transform-types --no-warnings scripts/gen-xr-expr-vectors.ts --check` too: a change in OSCT's
expressions belongs in the core's XR dialect in the same step. A content schema MAJOR needs the
stored experiences migrated first.
