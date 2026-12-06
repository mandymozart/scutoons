// The content-core bootstrap barrier (#1168 C2), run after `npm run build:wasm -w shared/live-deck`:
//   node --experimental-transform-types --no-warnings scripts/check-content-core.mjs
// Proves: core() fails loudly before install; corrupt wasm bytes reject (and never install); a retry inits fresh;
// concurrent callers share the one init; the installed getters then run cold.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { core } from '@scutoons/content';
import { loadContentCore } from '../src/content-core.ts';

const glue = new URL('../wasm/space_web.js', import.meta.url).href;
const bytes = readFileSync(new URL('../wasm/space_web_bg.wasm', import.meta.url));

// cold: a consumer before the bootstrap must throw, never silently compute
assert.throws(() => core(), /before install/);
console.log('core() before install throws.');

// corrupt wasm bytes: init rejects loudly, nothing installed, the slot frees for a retry
await assert.rejects(() => loadContentCore({ glue, bytes: bytes.subarray(0, 64) }));
assert.throws(() => core(), /before install/);
console.log('corrupt wasm rejected before install.');

// retry after failure runs a fresh init and succeeds
const good = await loadContentCore({ glue, bytes });

// concurrent callers share the one init (same promise, same module)
const [a, b] = await Promise.all([loadContentCore({ glue, bytes }), loadContentCore({ glue, bytes })]);
assert.equal(a, b);
assert.equal(a, good);
console.log('concurrent init deduplicated.');

// the installed getters run: undefined transport and the new isLocaleValue getter
assert.equal(core().neutral_is_locale_value(JSON.stringify({ de: 'x' })), false);
assert.equal(core().neutral_is_locale_value(JSON.stringify('x')), true);
assert.equal(core().neutral_resolve_text(JSON.stringify({}), ['en', 'de']), undefined);
assert.equal(core().neutral_resolve_text(JSON.stringify('legacy'), ['en']), 'legacy');
console.log('content-core barrier passed.');
