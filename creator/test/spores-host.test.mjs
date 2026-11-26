import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { applyRigSporeEdit } from '../src/lib/spores/rig-edits.ts';
import { faceEdit } from '../src/lib/spores/dispatch.ts';
import { saveXrSporeEdit } from '../src/lib/spores/xr-edits.ts';
import '../../shared/xr-engine/test/register.mjs';
import { doc as experience } from '../../shared/xr-engine/test/network-fixture.ts';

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

test('Creator checkpoints a cut and a face independently; both survive redo and reload', async () => {
	const { ContentDoc } = await server.ssrLoadModule('/src/lib/editor/doc.svelte.ts');
	const { editXrWire, editXrInspectorFace, projectXr, xrInspectorSpore } = await import('../../shared/xr-engine/src/network.ts');
	const doc = new ContentDoc('experience:demo', ['_'], '_');
	doc.data._ = structuredClone(experience);
	const context = 'experience:demo/scene:poster';
	const weave = projectXr(doc.data._, context);
	const edge = weave.threads.find((thread) => thread.home?.path.endsWith('/do/1') && !weave.stubs.some((s) => s.thread === thread.id));
	assert.ok(edge);
	const cut = editXrWire(doc.data._, context, { kind: 'cut', thread: edge.id });
	assert.ok(cut.ok);
	saveXrSporeEdit(doc, cut);
	const hasCable = () => projectXr(doc.data._, context).threads.some((t) => t.id === edge.id);
	const faceAt = () => xrInspectorSpore(doc.data._, 'poster', 'cat', [0]);
	const face = { inspector: [{ item: faceAt().interface.items[0].id, port: false }], body: [] };
	const edit = editXrInspectorFace(doc.data._, 'poster', 'cat', [0], face);
	assert.ok(edit.ok);
	saveXrSporeEdit(doc, edit);
	doc.undo();
	assert.equal(faceAt().faces, undefined);
	assert.equal(hasCable(), false);
	doc.undo();
	assert.equal(hasCable(), true);
	doc.redo();
	doc.redo();
	doc.data._ = JSON.parse(JSON.stringify(doc.data._));
	assert.equal(hasCable(), false);
	assert.deepEqual(faceAt().faces, face);
});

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
