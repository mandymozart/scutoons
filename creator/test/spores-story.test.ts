// The story's projector for the Spores tab (lib/spores/story.ts): a flow level as a weave of the spore contract.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { FlowEdge, FlowNode } from '@scutoons/content';
import { installCore, uninstallCore, type ContentCoreExports } from '@scutoons/content';
import { parseStoryChapter, storyEditorHref, storyWeave } from '../src/lib/spores/story.ts';
import { seasonChapterNumbers, seasonStatusOf, STATUSES } from '../src/lib/editor/visibility.ts';
import { load } from '../src/routes/(app)/+layout.ts';
import { registerHooks } from 'node:module';
import { readFile } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import type { ContentDoc } from '../src/lib/editor/doc.svelte.ts';

// the story level addresses are the core's (deck-story `level` through space-web, #1126): installed here directly so
// the bootstrap test below still owns its own install; it uninstalls again to watch the real bootstrap do it
const spaceWeb = (await import(new URL('../../shared/live-deck/wasm/space_web.js?spores-story', import.meta.url).href)) as {
	default: (input: { module_or_path: unknown }) => Promise<unknown>;
} & ContentCoreExports;
await spaceWeb.default({ module_or_path: readFileSync(new URL('../../shared/live-deck/wasm/space_web_bg.wasm', import.meta.url)) });
installCore(spaceWeb);

const nodes: FlowNode[] = [
	{ id: 'g0', kind: 'group', status: 'reachable', name: 'Arrival', count: 3 },
	{ id: 'c0', kind: 'choices', status: 'reachable', count: 2 },
	{ id: 'g1', kind: 'group', status: 'never', name: 'Wait' },
	{ id: 'x0', kind: 'exit', status: 'reachable', target: { type: 'xr', value: 'dune-ar' } as FlowNode['target'] }
];
const edges: FlowEdge[] = [
	{ id: 'e0', from: 'g0', to: 'c0', kind: 'then', status: 'reachable' },
	{ id: 'e1', from: 'c0', to: 'g1', kind: 'choice', label: 'wait', status: 'reachable' },
	{ id: 'e2', from: 'c0', to: 'x0', kind: 'jump', status: 'reachable' }
];
const at = { context: 'chapter:sandbox/2', levels: [{ address: 'network', label: 'SCUTOONS' }, { address: 'chapter:sandbox/2', label: '2' }] };

test('every box is a spore and every way a thread between existing ports', () => {
	const w = storyWeave({ nodes, edges }, at);
	assert.deepEqual(w.spores.map((s) => [s.id, s.family]), [['g0', 'container'], ['c0', 'rule'], ['g1', 'container']]);
	assert.deepEqual(w.spores.filter((s) => s.canOpenEditor).map((s) => s.id), ['g0', 'g1']);
	for (const t of w.threads) {
		const from = w.spores.find((s) => s.id === t.from.spore)?.ports.find((p) => p.id === t.from.port && p.dir === 'out');
		const to = w.spores.find((s) => s.id === t.to.spore)?.ports.find((p) => p.id === t.to.port && p.dir === 'in');
		assert.ok(from && to, t.id);
	}
});

test('a choice carries its text and a jump outside is a stub from the local port', () => {
	const w = storyWeave({ nodes, edges }, at);
	assert.equal(w.threads.find((t) => t.id === 'e1')?.label, 'wait');
	assert.ok(!w.threads.some((t) => t.id === 'e2'));
	assert.deepEqual(w.stubs, [{
		thread: 'e2', side: 'out', signal: 'scene', local: { spore: 'c0', port: 'scene' },
		far: 'xr:dune-ar', label: 'xr:dune-ar', crosses: 'navigation'
	}]);
});

test('a box that can never be reached is a problem at it', () => {
	const w = storyWeave({ nodes, edges }, at);
	assert.deepEqual(w.problems, [{ at: 'g1', severity: 'warning', text: 'never' }]);
	assert.equal(w.levels.at(-1)?.address, w.context);
});

test('toon, season, chapter and group containers expose their inside address', () => {
	const container = (kind: 'toon' | 'season' | 'chapter' | 'group', fields = {}) => ({ id: kind, kind, status: 'reachable' as const, ...fields });
	const graph = { nodes: [
		container('toon', { toon: 'sandbox' }), container('season', { season: 1 }),
		container('chapter', { season: 1, chapter: 2 }), container('group', { group: 4 })
	], edges: [] };
	const weave = storyWeave(graph, {
		context: 'chapter:sandbox/1/2',
		levels: [{ address: 'network', label: 'SCUTOONS' }, { address: 'toon:sandbox', label: 'sandbox' }, { address: 'chapter:sandbox/1/2', label: '2' }]
	});
	assert.deepEqual(weave.spores.map((spore) => spore.enter), ['toon:sandbox', 'season:sandbox/1', undefined, 'chapter:sandbox/1/2/g4']);
	assert.deepEqual(weave.spores.filter((spore) => spore.canOpenEditor).map((spore) => spore.address),
		['toon:sandbox', 'season:sandbox/1', 'chapter:sandbox/1/2', 'chapter:sandbox/1/2/g4']);
});


test('a picture and a slice keep their separate media and navigation addresses', () => {
	const image = { kind: 'slice', path: 's2/c8/intro.webp', group: 0, slice: 1 } as const;
	const node: FlowNode = { id: 'g0s1', kind: 'slice', status: 'reachable', group: 0, slice: 1, image };
	const level = 'chapter:sandbox/2/8/g0';
	const weave = storyWeave({ nodes: [node], edges: [] }, {
		context: level,
		levels: [{ address: 'chapter:sandbox/2/8', label: '8' }, { address: level, label: 'Arrival' }],
		picture: (image) => image.kind === 'slice' ? image.path : undefined
	});
	assert.equal(weave.spores[0].picture, image.path);
	assert.equal(weave.spores[0].enter, `${level}/s1`);
	const slice = storyWeave({ nodes: [node], edges: [] }, {
		context: level + '/s1',
		levels: [...weave.levels, { address: level + '/s1', label: '2' }]
	});
	assert.equal(slice.spores[0].enter, undefined);
	assert.equal(slice.spores[0].address, level + '/s1');
	assert.equal(weave.spores[0].canOpenEditor, true);
	assert.equal(slice.spores[0].canOpenEditor, true);
});


test('a breadcrumb address opens the existing editor route with the authored group id', () => {
	const address = 'chapter:sandbox/2/8/g0/s1';
	assert.deepEqual(parseStoryChapter(address), { toon: 'sandbox', season: 2, chapter: 8, group: 0, slice: 1 });
	assert.equal(storyEditorHref(address, 'intro & arrival'), '/sandbox/chapter/8?group=intro+%26+arrival&slice=2');
	assert.equal(storyEditorHref('toon:sandbox'), '/sandbox');
	assert.equal(storyEditorHref('season:sandbox/2'), '/sandbox/season/2');
	assert.equal(storyEditorHref('chapter:sandbox/2/8'), '/sandbox/chapter/8');
});

test('creator bootstrap rejects missing wasm, waits for the real core and enables visibility', async (t) => {
	const season = (status: unknown) => ({
		primary: 'en', textSource: 'en', textLanguages: ['en', 'de'], loading: false,
		data: { en: { sequence: [{ number: 2, status }] } }
	}) as unknown as ContentDoc;
	assert.ok(STATUSES.includes('published' as typeof STATUSES[number]));
	uninstallCore(); // the bootstrap under test does the install; this test watches it happen
	assert.throws(() => seasonStatusOf(season({ en: 'draft' }), 'en', 2), /before|initialized|installed|bootstrap/i);

	const glue = new URL('../../shared/live-deck/wasm/space_web.js', import.meta.url).href;
	const hooks = registerHooks({
		resolve(specifier, context, nextResolve) {
			return nextResolve(specifier === '/live/space_web.js' ? glue : specifier, context);
		}
	});
	t.after(() => hooks.deregister());
	const missing = new Error('wasm unavailable offline');
	const fetchMock = t.mock.method(globalThis, 'fetch', async () => { throw missing; });
	await assert.rejects(load(), (error) => error === missing);

	const bytes = await readFile(new URL('../../shared/live-deck/wasm/space_web_bg.wasm', import.meta.url));
	let release!: (response: Response) => void;
	fetchMock.mock.mockImplementation(async (input) => {
		assert.equal(input, '/live/space_web_bg.wasm');
		return new Promise<Response>((resolve) => { release = resolve; });
	});
	let ready = false;
	const boot = load().then(() => { ready = true; });
	await new Promise<void>((resolve) => setImmediate(resolve));
	assert.equal(ready, false);
	release(new Response(bytes, { headers: { 'Content-Type': 'application/wasm' } }));
	await boot;
	assert.equal(ready, true);
	assert.equal(seasonStatusOf(season({ en: 'draft', de: 'published' }), 'de', 2), 'published');
	assert.equal(seasonStatusOf(season({ en: 'draft' }), 'fr', 2), 'draft');
	assert.equal(seasonStatusOf(season({}), 'de', 2), null);
	assert.equal(seasonStatusOf(season('coming-soon'), 'de', 2), 'coming-soon');
	assert.equal(seasonStatusOf(season({ en: 'draft' }), 'en', 99), null);
	assert.equal(seasonStatusOf(undefined, 'en', 2), undefined);
});

test('the season editor lists chapters in the authored sequence, including a prologue away from the start', () => {
	const sequence = (...numbers: number[]) => numbers.map((number) => ({ number }));
	assert.deepEqual(seasonChapterNumbers({
		present: ['en', 'de'],
		data: { en: { sequence: sequence(8, 0, 3) }, de: { sequence: sequence(3, 6, 8) } }
	}), [8, 0, 3, 6]);
});
