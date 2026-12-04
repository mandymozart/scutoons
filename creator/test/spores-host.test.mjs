import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { applyRigSporeEdit } from '../src/lib/spores/rig-edits.ts';
import { faceEdit } from '../src/lib/spores/dispatch.ts';

let server;
before(async () => {
	const root = fileURLToPath(new URL('../', import.meta.url));
	server = await createServer({
		root, configFile: false, plugins: [svelte({ configFile: false })],
		resolve: { alias: { '$lib': fileURLToPath(new URL('../src/lib', import.meta.url)) } },
		server: { middlewareMode: true, watch: null }, appType: 'custom'
	});
});
after(async () => { await server?.close(); });

test('Creator saves a rig face and an instrument cable through their own versioned paths; stale and unwritable drafts survive', async () => {
	const edge = { id: 'one', from: { spore: 'source', port: 'out' }, to: { spore: 'sink', port: 'in' } };
	const weave = { threads: [edge] };
	const drafts = new Map([['instrument:drone', { id: 'drone', link: [edge] }], ['rig:character.catpope', { track: [] }]]);
	const original = structuredClone(drafts.get('instrument:drone'));
	let loadedRig, pending, loadedInstrument = structuredClone(original), denied = false;
	const host = {
		session: { subject: 'character.catpope', lists: { instrumentDocs: [original], presetDocs: [] },
			change(next) { pending = next; },
			async flush() { drafts.set('rig:character.catpope', structuredClone(pending)); return { ok: true }; },
			async reload() {
				loadedRig = structuredClone(drafts.get('rig:character.catpope'));
				loadedInstrument = structuredClone(drafts.get('instrument:drone'));
			} },
		currentBundle: () => 'bundle',
		async getDraft(key) { return { content: structuredClone(drafts.get(key)), version: { id: 1 } }; },
		async putDraft(key, content, version) {
			assert.equal(version, 1);
			if (denied) throw Error('unwritable');
			drafts.set(key, structuredClone(content));
			return { version: { id: 2 }, unchanged: false };
		},
		editor: { edit(_bundle, _context, payload) {
			const op = JSON.parse(payload);
			if (op.kind === 'face') return JSON.stringify({ key: 'rig:character.catpope', content: { track: [], face: op.face } });
			assert.deepEqual(op.expected, edge);
			return JSON.stringify({ key: 'instrument:drone', content: { id: 'drone', link: [] } });
		} },
		staleMessage: 'stale'
	};
	const apply = (op) => applyRigSporeEdit('bundle', 'drone', weave, op, host);
	const face = { inspector: [], body: [] };
	await apply(faceEdit('source', face));
	await host.session.reload();
	assert.deepEqual(loadedRig.face, face);
	denied = true;
	await assert.rejects(apply({ kind: 'cut', thread: 'one' }), /unwritable/);
	assert.deepEqual(drafts.get('instrument:drone'), original);
	denied = false;
	await apply({ kind: 'cut', thread: 'one' });
	assert.deepEqual(loadedInstrument.link, []);
	await assert.rejects(apply({ kind: 'cut', thread: 'one' }), /stale/);
	assert.deepEqual(drafts.get('instrument:drone').link, []);
});

test('a wire-to-blank addition saves one instrument version and Undo restores both changes', async () => {
	const key = 'instrument:drone';
	const initial = { id: 'drone', node: [{ id: 'fifth' }], link: [] };
	const from = { spore: 'fifth', port: 'out' };
	const next = { ...initial, node: [...initial.node, { id: 'mixer2' }], link: [{ from: 'fifth.out', to: 'mixer2.in1' }] };
	const operation = { kind: 'add_spore', spore_kind: 'mixer', wire: { from, inlet: 'in1' } };
	let draft = initial;
	let version = 9;
	const writes = [];
	const host = {
		session: { subject: 'character.catpope', lists: { instrumentDocs: [initial], presetDocs: [] }, async reload() {} },
		currentBundle: () => 'bundle',
		async getDraft(doc) { assert.equal(doc, key); return { content: structuredClone(draft), version: { id: version } }; },
		async putDraft(doc, content, base) {
			assert.equal(doc, key);
			assert.equal(base, version);
			writes.push(content);
			draft = structuredClone(content);
			return { version: { id: ++version }, unchanged: false };
		},
		editor: { edit(_bundle, context, payload) {
			assert.equal(context, 'drone');
			assert.deepEqual(JSON.parse(payload), operation);
			return JSON.stringify({ key, content: next });
		} },
		staleMessage: 'stale'
	};
	const add = () => applyRigSporeEdit('bundle', 'drone', { threads: [] }, operation, host);
	const undo = await add();
	assert.deepEqual(writes, [next]);
	await undo();
	assert.deepEqual(writes, [next, initial]);

	const staleUndo = await add();
	version++;
	await assert.rejects(staleUndo(), /stale/);
	assert.deepEqual(writes, [next, initial, next]);
});
