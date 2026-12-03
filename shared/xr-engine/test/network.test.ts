import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { editXrInspectorFace, editXrWire, projectXr, xrInspectorSpore } from '../src/network.ts';
import { doc, readerSource as source, readerFace as face } from './network-fixture.ts';
import { loadGameConfiguration } from '../osct/engine/src/content/game-config';

test('the experience level: its scenes, the goto between them, the plugin, in the contract', () => {
	const view = projectXr(doc, 'experience:demo');
	assert.equal(view.scope, 'xr');
	assert.equal(view.context, 'experience:demo');
	assert.deepEqual(view.levels, [{ address: 'experience:demo', label: 'Demo' }]);
	const scenes = view.spores.filter((n) => n.address.startsWith('experience:demo/scene:'));
	assert.deepEqual(scenes.map((n) => n.enter).sort(), ['experience:demo/scene:back', 'experience:demo/scene:poster']);
	assert.ok(view.spores.every((n) => n.driver === 'xr'));
	assert.ok(view.spores.some((n) => n.address === 'experience:demo/plugin:spin'));
	const signals = new Set(view.threads.map((e) => e.signal));
	assert.ok(![...signals].some((s) => s === ('value' as never) || s === ('node' as never) || s === ('media' as never)), 'OSCT signals mapped to the deck table');
});

test('the scene level: the node rule, its home as a JSON pointer into the shared entity, stubs to the other scene', () => {
	const view = projectXr(doc, 'experience:demo/scene:poster');
	assert.equal(view.context, 'experience:demo/scene:poster');
	assert.deepEqual(view.levels.map((l) => l.address), ['experience:demo', 'experience:demo/scene:poster']);
	const homes = view.threads.flatMap((e) => (e.home ? [e.home.path] : []));
	assert.ok(homes.some((p) => p.startsWith('/configuration/entities/overlay/children/0/components/0/rules/0')), JSON.stringify(homes));
	assert.ok(homes.some((p) => p.startsWith('/configuration/scenes/0/logic/rules/0')), JSON.stringify(homes));
	assert.ok(view.threads.every((e) => !e.home || e.home.doc === 'experience:demo'));
	for (const stub of view.stubs) {
		const edge = view.threads.find((e) => e.id === stub.thread);
		assert.ok(edge, `the stub's edge ${stub.thread} is drawn`);
		const far = view.spores.find((n) => n.id === (stub.side === 'out' ? edge.to.spore : edge.from.spore));
		assert.equal(far?.family, 'far');
		assert.equal(far?.address, stub.far);
	}
	assert.ok(view.stubs.some((s) => s.far === 'experience:demo/scene:back'), JSON.stringify(view.stubs));
});

test('an experience, scene and target form a navigable breadcrumb trail', () => {
	const root = projectXr(doc, 'experience:demo');
	const scene = root.spores.find((spore) => spore.enter === 'experience:demo/scene:poster');
	assert.ok(scene?.enter);
	const poster = projectXr(doc, scene.enter);
	const node = poster.spores.find((spore) => spore.enter?.includes('/target:cat'));
	assert.ok(node?.enter);
	const target = projectXr(doc, node.enter);
	assert.deepEqual(target.levels.map((level) => level.address), [root.context, poster.context, target.context]);
});

test('every thread joins spores and ports of the weave; an unknown address falls back to the experience', () => {
	for (const at of ['experience:demo', 'experience:demo/scene:poster', 'experience:demo/scene:back', 'experience:demo/scene:poster/target:cat']) {
		const view = projectXr(doc, at);
		const ports = new Map(view.spores.map((n) => [n.id, new Set(n.ports.map((p) => p.id))]));
		for (const e of view.threads) {
			assert.ok(ports.get(e.from.spore)?.has(e.from.port), `${at}: ${e.id} from ${e.from.spore}.${e.from.port}`);
			assert.ok(ports.get(e.to.spore)?.has(e.to.port), `${at}: ${e.id} to ${e.to.spore}.${e.to.port}`);
		}
	}
	assert.equal(projectXr(doc, 'chapter:sandbox/1/2').context, 'experience:demo');
});

test('the xr vector in the contract’s shared vectors is what the projector gives', () => {
	const vectors = JSON.parse(readFileSync(new URL('../../../server/schema/api/spore-network.vectors.json', import.meta.url), 'utf8')) as { weaves: { scope: string; context: string }[] };
	const xr = vectors.weaves.find((v) => v.scope === 'xr');
	assert.ok(xr, 'an xr view in the vectors');
	assert.deepEqual(projectXr(doc, xr.context), xr);
});

test('the experience level: its groups frame their scenes on the canvas, no spore keeps a group itself', () => {
	const grouped = structuredClone(doc) as typeof doc & { configuration: { groups?: unknown[] } };
	grouped.configuration.groups = [{ id: 'act1', label: 'Act one' }];
	(grouped.configuration.scenes[0] as { group?: string }).group = 'act1';
	const weave = projectXr(grouped, 'experience:demo');
	const group = weave.canvas?.groups?.[0];
	assert.equal(group?.id, 'act1');
	assert.equal(group?.label, 'Act one');
	assert.ok(group && group.spores.length > 0 && group.spores.every((s) => weave.spores.some((n) => n.id === s)));
	assert.ok(weave.spores.every((s) => !('group' in s)));
	assert.equal(projectXr(doc, 'experience:demo').canvas, undefined);
});

test('SCUTOONS listens to events: no weave says hear (OSCT 6.0 listens itself)', () => {
	for (const context of ['experience:demo', 'experience:demo/scene:poster', 'experience:demo/scene:back']) {
		const weave = projectXr(doc, context);
		assert.doesNotMatch(JSON.stringify(weave), /\bhear/i, context);
	}
	const plugin = projectXr(doc, 'experience:demo/scene:poster').spores.find((s) => s.kind === 'plugin');
	assert.ok(plugin?.ports.some((p) => p.id === 'listens' && p.label === 'listens'));
});

test('a Spores cut changes the owning XR rule and reprojects without mutating the original', () => {
	const context = 'experience:demo/scene:poster';
	const before = projectXr(doc, context);
	const stubIds = new Set(before.stubs.map((stub) => stub.thread));
	const edge = before.threads.find((thread) => thread.home?.path.endsWith('/do/1') && !stubIds.has(thread.id));
	assert.ok(edge);
	const cut = editXrWire(doc, context, { kind: 'cut', thread: edge.id });
	assert.ok(cut.ok, cut.ok ? undefined : cut.reason);
	assert.deepEqual(cut.targets, ['cat']);
	assert.ok(!projectXr({ ...doc, configuration: cut.configuration }, context).threads.some((thread) => thread.id === edge.id));
	assert.deepEqual(projectXr(doc, context), before);
	assert.equal(editXrWire(doc, 'experience:other', { kind: 'cut', thread: edge.id }).ok, false);
});

test('the XR Inspector saves one spore face and preserves its sibling and Interface', () => {
	const before = xrInspectorSpore(doc, 'poster', 'cat', [0]);
	assert.ok(before?.interface?.items.length);
	const item = before.interface.items[0];
	const face = { inspector: [{ item: item.id, port: false }], body: [] };
	const changed = editXrInspectorFace(doc, 'poster', 'cat', [0], face);
	assert.ok(changed.ok, changed.ok ? undefined : changed.reason);
	const restored = JSON.parse(JSON.stringify({ ...doc, configuration: changed.configuration, sporeFaces: changed.sporeFaces }));
	const after = xrInspectorSpore(restored, 'poster', 'cat', [0]);
	assert.deepEqual(after?.faces, face);
	assert.deepEqual(after?.interface, before.interface);
	assert.equal(after?.faces?.spore, undefined);
	const child = restored.configuration.entities.overlay.children[0];
	child.type = 'light';
	const expanded = xrInspectorSpore(restored, 'poster', 'cat', [0]);
	assert.ok(expanded?.interface?.items.some((item) => item.id === 'p:intensity'));
	assert.ok(!before.interface.items.some((item) => item.id === 'p:intensity'));
	assert.equal(expanded?.faces?.spore, undefined);
	assert.deepEqual(expanded?.faces?.inspector, face.inspector);
	assert.equal(xrInspectorSpore(restored, 'poster', 'cat', [])?.faces, undefined);
	assert.equal(xrInspectorSpore(doc, 'poster', 'cat', [0])?.faces, undefined);
	const children = restored.configuration.entities.overlay.children;
	children.unshift({ type: 'model', name: 'another child', assets: [] });
	assert.equal(xrInspectorSpore(restored, 'poster', 'cat', [0])?.faces, undefined);
	assert.deepEqual(xrInspectorSpore(restored, 'poster', 'cat', [1])?.faces, face);
});

test('an XR Inspector parameter can be edited from its schema default', () => {
	const light = { type: 'light', name: 'key', assets: [] };
	const source = structuredClone(doc);
	source.configuration.entities.overlay.children.push({ ...light, components: [] });
	const before = xrInspectorSpore(source, 'poster', 'cat', [1]);
	assert.deepEqual(before?.parameterFields['p:intensity'], { at: ['light', 'intensity'], kind: 'number', value: 0.25 });
	Object.assign(source.configuration.entities.overlay.children[1], { light: { intensity: 0.75 } });
	const after = xrInspectorSpore(source, 'poster', 'cat', [1]);
	assert.equal(after?.parameterFields['p:intensity'].value, 0.75);
});

test('XR text face parameters use the node’s authored text and color fields', () => {
	const source = structuredClone(doc);
	const text = { type: 'text', name: 'Caption', assets: [], components: [], text: 'A line', color: '#804020' };
	source.configuration.entities.overlay.children.push(text);
	const fields = xrInspectorSpore(source, 'poster', 'cat', [1])?.parameterFields;
	assert.deepEqual(fields?.['p:text'], { at: ['text'], kind: 'text', value: 'A line' });
	assert.deepEqual(fields?.['p:color'], { at: ['color'], kind: 'color', value: '#804020' });
});

test('a saved SCUTOONS Inspector face survives a reload through the XR reader', async () => {
	const result = editXrInspectorFace(source, 'poster', 'lamp', [], face);
	assert.ok(result.ok);
	const saved = JSON.parse(JSON.stringify({ ...source, configuration: result.configuration, sporeFaces: result.sporeFaces }));
	const vector = JSON.parse(readFileSync(new URL('./xr-face-document.vector.json', import.meta.url), 'utf8'));
	assert.deepEqual(saved, vector);
	assert.equal(await loadGameConfiguration({ bundled: async () => vector.configuration }), null);
	assert.deepEqual(xrInspectorSpore(saved, 'poster', 'lamp', [])?.faces, face);
	const reset = editXrInspectorFace(saved, 'poster', 'lamp', [], null);
	assert.ok(reset.ok);
	assert.deepEqual(reset.sporeFaces, {});
});
