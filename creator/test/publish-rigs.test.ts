// The browser keeps publishing rigs, modules and presets after the creator stopped editing them (#1146): the bar's one
// collector, the server's dependency plan, the exact versions listed, partial publish, reviews and Not published,
// against a stubbed server (test/fixtures/publish).
import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer, type ViteDevServer } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import type { PublishServer } from './fixtures/publish/api.ts';

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
let vite: ViteDevServer;
type Tree = typeof import('../src/lib/editor/publish-tree.ts');
type Unpublished = typeof import('../src/lib/editor/not-published.svelte.ts');
let tree: Tree;
let unpublished: Unpublished;
let reviewed: Set<string>;

before(async () => {
	vite = await createServer({
		root: here('../'),
		configFile: false,
		logLevel: 'silent',
		plugins: [svelte({ configFile: false })],
		resolve: {
			alias: [
				{ find: /^\$lib\/api\.ts$/, replacement: here('./fixtures/publish/api.ts') },
				{ find: /^\$lib\/toasts\.ts$/, replacement: here('./fixtures/publish/toasts.ts') },
				{ find: /^\$lib\/editor\/reviews\.svelte\.ts$/, replacement: here('./fixtures/publish/reviews.ts') },
				{ find: '$lib', replacement: here('../src/lib') }
			]
		},
		server: { middlewareMode: true, watch: null },
		appType: 'custom'
	});
	tree = (await vite.ssrLoadModule('/src/lib/editor/publish-tree.ts')) as Tree;
	unpublished = (await vite.ssrLoadModule('/src/lib/editor/not-published.svelte.ts')) as Unpublished;
	reviewed = ((await vite.ssrLoadModule(here('./fixtures/publish/reviews.ts'))) as { reviewed: Set<string> }).reviewed;
});
after(async () => {
	await vite?.close();
});

const row = (key: string, latest: number, published: number | null, more: Record<string, unknown> = {}) => ({ key, kind: key.split(':')[0], toon: null, latest, published, latest_at: `2026-12-0${latest}T10:00:00Z`, ...more });

function serve(): PublishServer {
	const s: PublishServer = {
		index: {
			'': [
				row('rig:character.catpope', 5, 3),
				row('module:walk', 2, null),
				row('module:arp', 1, null, { read_only: true }),
				row('preset:soft', 4, 4),
				row('preset:warm', 2, 1),
				row('item:camera', 2, 1)
			],
			catpope: [row('chapter:catpope:1', 3, 2, { toon: 'catpope' })]
		},
		plan: { entities: [{ ...row('instrument:drone', 3, 2), needed_by: 'rig:character.catpope' }], refused: [{ key: 'preset:warm', reason: 'a preset of no instrument' }] },
		partial: { published: [], refused: [], review: [] },
		asked: { plan: [], partial: [], review: [] }
	};
	(globalThis as unknown as { publishServer: PublishServer }).publishServer = s;
	return s;
}

const everything = { kind: 'all' as const, toons: [{ id: 'catpope', name: 'Catpope' }] };

test('the one collector lists the rig, module and preset drafts with what the server plans they need; a factory module never', async () => {
	const s = serve();
	const { files, neededBy, refused } = await tree.collectPublishable(everything);
	assert.deepEqual(files.map((f) => f.key), ['chapter:catpope:1', 'module:walk', 'instrument:drone', 'preset:warm', 'rig:character.catpope', 'item:camera'], 'the server publishes in this order');
	assert.deepEqual(s.asked.plan, [[
		{ key: 'chapter:catpope:1', version: 3 },
		{ key: 'module:walk', version: 2 },
		{ key: 'preset:warm', version: 2 },
		{ key: 'rig:character.catpope', version: 5 },
		{ key: 'item:camera', version: 2 }
	]], 'the plan is asked for the exact versions listed');
	assert.equal(neededBy.get('instrument:drone'), 'rig:character.catpope', 'a dependency names what needs it');
	assert.equal(refused.get('preset:warm'), 'a preset of no instrument', 'the server refuses, no rule here');
});

test('a partial publish sends only the ticked files at the versions listed; what the server sends to review goes with the note', async () => {
	const s = serve();
	const { files } = await tree.collectPublishable(everything);
	s.partial = { published: [{ key: 'module:walk' }, { key: 'instrument:drone' }], refused: [{ key: 'rig:character.catpope', reason: 'needs preset:warm' }], review: ['item:camera'] };
	const chosen = new Set(['module:walk', 'instrument:drone', 'rig:character.catpope', 'item:camera']);
	const result = await tree.publishChosen(files, chosen, async () => 'for the shop');
	assert.deepEqual(s.asked.partial, [[
		{ key: 'module:walk', version: 2 },
		{ key: 'instrument:drone', version: 3 },
		{ key: 'rig:character.catpope', version: 5 },
		{ key: 'item:camera', version: 2 }
	]]);
	assert.deepEqual(result.published, ['module:walk', 'instrument:drone']);
	assert.deepEqual(result.refused, [{ key: 'rig:character.catpope', reason: 'needs preset:warm' }]);
	assert.deepEqual(s.asked.review, [{ items: [{ key: 'item:camera', version: 2 }], note: 'for the shop' }]);
});

test("a toon whose rules ask for a review submits its files instead; a rig's chosen version is the one published", async () => {
	const s = serve();
	reviewed.add('catpope');
	try {
		const { files } = await tree.collectPublishable(everything);
		await tree.publishChosen(files, new Set(['chapter:catpope:1']), async () => 'look');
		assert.deepEqual(s.asked.partial, [], 'nothing goes live unreviewed');
		assert.deepEqual(s.asked.review, [{ items: [{ key: 'chapter:catpope:1', version: 3 }], note: 'look' }]);
	} finally {
		reviewed.delete('catpope');
	}
	const version = await tree.pendingFiles({ kind: 'version', toon: '', key: 'rig:character.catpope', version: 4 });
	assert.deepEqual(version.map((f) => [f.key, f.latest]), [['rig:character.catpope', 4]]);
	await tree.publishChosen(version, new Set(['rig:character.catpope']), async () => null);
	assert.deepEqual(s.asked.partial, [[{ key: 'rig:character.catpope', version: 4 }]]);
});

test('Not published finds the rig, module and preset drafts in every toon, newest first', async () => {
	serve();
	await unpublished.notPublished.load(everything.toons, true);
	assert.deepEqual(unpublished.notPublished.list.map((f) => f.key), ['rig:character.catpope', 'chapter:catpope:1', 'module:walk', 'preset:warm', 'item:camera']);
});
