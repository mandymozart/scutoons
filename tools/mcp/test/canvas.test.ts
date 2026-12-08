// The canvas tools (#1186) against a mocked API and the real core (space-web's `story_canvas`, built by build:wasm or
// given by SCUTOONS_CORE_DIR): what a driver reads of a slot's canvas, what it writes as a new chapter draft, and the
// refusals the core says – a missing own value refuses the run, a run for one shot refuses on a file output. Unit 2: an
// instance's overwrites read back and taken back, a weave change makes a copy, a master edited and added to a bundle (a
// bundle that would hold a master twice refused), a run for one shot merged into the picked scene. The chapter, the
// master and the two scene runs are deck-spores' own test fixture (results/tests_driver.rs).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { chapterKey, registerCanvasTools, sceneWork, takesOf } from '../src/canvas.ts';
import { coreCanvas, coreDir } from '../src/core-history.ts';

const links = { creator: 'http://c', admin: 'http://a', embassy: 'http://e', viewer: 'http://v' };
const fixture = JSON.parse(readFileSync(new URL('./canvas-fixture.json', import.meta.url), 'utf8'));
const CHAPTER = 'chapter:catpope:3';
const MASTER = 'generator:script-to-scene';
const SLOT = { chapter: CHAPTER, scene: 'story-25', representation: 'blocking' };
const V1 = '00000000000000a1';
const V2 = '00000000000000a2';
const NOIR = 'canvas-bundle:noir';
const SCENE = 'blocking-25';
type Tool = { handler: (a: any) => Promise<{ content: { type: string; text: string }[]; isError?: boolean }> };

/** a content API holding the chapter and the master: every PUT is the next draft version */
function harness(write = true) {
	const store: Record<string, { id: number; content: unknown }[]> = {
		[CHAPTER]: [{ id: 7, content: structuredClone(fixture.chapter) }],
		[MASTER]: [{ id: 2, content: structuredClone(fixture.master) }],
		'generator:other': [{ id: 3, content: { ...structuredClone(fixture.master), id: 'generator:other', name: 'Other' } }],
		[NOIR]: [{ id: 4, content: { id: 'noir', name: 'Noir', masters: [] } }],
		'canvas-bundle:day': [{ id: 5, content: { id: 'day', name: 'Day', masters: ['generator:other'] } }]
	};
	/** the deck scene's versions, each stamped (`version`) as the server does */
	const scenes: { id: number; content: any }[] = [{ id: 20, content: { ...structuredClone(fixture.scenes.picked), version: 2 } }];
	/** the masters' newest published versions, as scene-content's `placements` answers them */
	const published: Record<string, any> = { [MASTER]: { id: 'script-to-scene', version: V1, data: structuredClone(fixture.master) } };
	const puts: { key: string; body: any }[] = [];
	const meta = (id: number) => ({ id, status: 'draft', created_at: '2026-12-07T10:00:00Z', author: 'u', message: null, size: 1 });
	const fake = (async (url: string, init: RequestInit) => {
		const u = new URL(String(url));
		const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
		if (u.pathname === '/api/entities') return json({ status: 'success', entities: Object.keys(store).map((key) => ({ key, kind: key.split(':')[0], toon: null, locale: null, latest: 1, published: null, versions: 1 })) });
		if (u.pathname === `/api/scenes/${SCENE}`) {
			const newest = scenes[scenes.length - 1];
			if (init.method === 'PUT') {
				const body = JSON.parse(String(init.body));
				puts.push({ key: `scene:${SCENE}`, body });
				if (body.base !== newest.id) return json({ status: 'error', error: 'conflict', message: 'saved since' }, 409);
				scenes.push({ id: newest.id + 1, content: { ...body.content, version: newest.content.version + 1 } });
				return json({ status: 'success', unchanged: false, version: meta(newest.id + 1) });
			}
			const stamp = u.searchParams.get('v');
			if (stamp) {
				const at = scenes.find((v) => v.content.version === Number(stamp));
				return at ? json({ status: 'success', scene: at.content }) : json({ status: 'error', error: 'not_found', message: 'no such stamp' }, 404);
			}
			return json({ status: 'success', version: meta(newest.id), content: newest.content, published: null });
		}
		if (u.pathname === '/api/library/scene-content') {
			const asked = u.searchParams.get('placements') ?? '';
			const found = published[asked];
			return json({ status: 'success', placements: found ? { [asked]: found } : {} });
		}
		const key = decodeURIComponent(u.pathname.replace(/^\/api\/entities\//, ''));
		if (!store[key] && init.method === 'PUT' && JSON.parse(String(init.body)).base === null) {
			const body = JSON.parse(String(init.body));
			puts.push({ key, body });
			store[key] = [{ id: 100 + puts.length, content: body.content }];
			return json({ status: 'success', unchanged: false, version: meta(100 + puts.length) });
		}
		const versions = store[key];
		if (!versions) return json({ status: 'error', error: 'not_found', message: 'nothing stored' }, 404);
		const newest = versions[versions.length - 1];
		if (init.method === 'GET') return json({ status: 'success', version: meta(newest.id), content: newest.content, published: null });
		if (init.method === 'PUT') {
			const body = JSON.parse(String(init.body));
			puts.push({ key, body });
			if (body.base !== newest.id) return json({ status: 'error', error: 'conflict', message: 'saved since' }, 409);
			versions.push({ id: newest.id + 1, content: body.content });
			return json({ status: 'success', unchanged: false, version: meta(newest.id + 1) });
		}
		return json({ status: 'error' }, 404);
	}) as unknown as typeof fetch;
	const tools: Record<string, Tool> = {};
	const server = { registerTool: (name: string, _def: unknown, handler: Tool['handler']) => (tools[name] = { handler }) };
	registerCanvasTools(server as never, { api: 'http://api.test/api', token: 'sct_abc', tokenSource: 'env', local: false }, { write, links, core: coreCanvas(), fetch: fake });
	const run = async (name: string, args: unknown) => {
		const r = await tools[name].handler(args);
		const body = r.content[0].text;
		return { error: !!r.isError, text: body, json: (() => { try { return JSON.parse(body); } catch { return null; } })() };
	};
	const newest = (key = CHAPTER) => store[key][store[key].length - 1];
	return { tools, run, puts, newest, scenes, published, store };
}

/** whether the core on this machine carries the driver's seam (an older build has no `story_canvas`) */
async function driverCore(): Promise<boolean> {
	if (coreDir() === null) return false;
	try {
		(await coreCanvas()()).ask({}, CHAPTER, { op: 'slots' });
		return true;
	} catch {
		return false;
	}
}
const skip = !(await driverCore()) && 'core wasm with story_canvas not built (build:wasm, or SCUTOONS_CORE_DIR)';

test('the tools by role: a reader reads, a writer also writes – never a publish', () => {
	assert.deepEqual(Object.keys(harness(false).tools).sort(), ['list_canvas_slots', 'read_bundle', 'read_canvas', 'read_master', 'read_run']);
	assert.deepEqual(Object.keys(harness().tools).sort(), [
		'bundle_master',
		'clear_own_value',
		'clone_canvas',
		'edit_canvas',
		'edit_master',
		'list_canvas_slots',
		'new_bundle',
		'new_master',
		'pick_version',
		'read_bundle',
		'read_canvas',
		'read_master',
		'read_run',
		'run_by_hand',
		'run_canvas',
		'set_own_value',
		'take_back',
		'use_master',
		'weave_canvas'
	]);
});

test('a chapter key, and the results as the core takes them', () => {
	assert.equal(chapterKey('chapter:catpope:3'), 'chapter:catpope:3');
	assert.equal(chapterKey('chapter:catpope:3:de'), null);
	assert.equal(chapterKey('scene:nave'), null);
	assert.deepEqual(sceneWork('scene:blocking-25@2'), { id: 'blocking-25', stamp: 2 });
	assert.deepEqual(sceneWork('scene:blocking-25'), { id: 'blocking-25', stamp: null });
	assert.equal(sceneWork('video:x.mp4'), null);
	assert.deepEqual(takesOf([{ work: 'scene:a@2' }, { work: 'x', preview: 'p', rejected: true }, { failed: 'no light' }]), [
		{ passed: { work: 'scene:a@2', preview: null } },
		{ rejected: { work: 'x', preview: 'p' } },
		{ failed: 'no light' }
	]);
});

test('a master is read and taken as the slot\'s instance: a new chapter draft, read back with its prompts per shot', { skip }, async () => {
	const h = harness();
	const master = await h.run('read_master', { master: MASTER });
	assert.equal(master.json.content.id, MASTER);
	const taken = await h.run('use_master', { ...SLOT, master: MASTER });
	assert.equal(taken.error, false, taken.text);
	assert.equal(taken.json.version, 8);
	assert.equal(taken.json.status, 'draft');
	assert.equal(taken.json.open, 'http://c/catpope/chapter/3');
	assert.equal(h.puts[0].body.base, 7);
	const view = await h.run('read_canvas', SLOT);
	assert.equal(view.json.canvas, MASTER);
	assert.equal(view.json.use, 'instance');
	assert.equal(view.json.output, 'scene');
	assert.deepEqual(view.json.declared, ['extra']);
	assert.deepEqual(view.json.problems.map((p: any) => [p.part, p.code]), [['25-1', 'missing-value'], ['25-2', 'missing-value']]);
	const slots = await h.run('list_canvas_slots', { chapter: CHAPTER });
	assert.ok(slots.json.slots.some((s: any) => s.representation === 'blocking' && s.canvas === MASTER));
});

test('the instance is pinned to the published version; a newer one is taken by a new use_master only; a draft has no pin', { skip }, async () => {
	const h = harness();
	const taken = await h.run('use_master', { ...SLOT, master: MASTER });
	assert.equal(taken.json.pin?.version, V1, taken.text);
	await h.run('set_own_value', { ...SLOT, name: 'extra', text: 'wide' });
	h.published[MASTER] = { ...h.published[MASTER], version: V2, data: { ...structuredClone(fixture.master), name: 'Renamed', version: fixture.master.version + 1 } };
	const before = (await h.run('read_canvas', SLOT)).json;
	assert.deepEqual([before.pin.version, before.document.name], [V1, fixture.master.name]);
	await h.run('use_master', { ...SLOT, master: MASTER });
	const after = (await h.run('read_canvas', SLOT)).json;
	assert.deepEqual([after.pin.version, after.document.name, after.own], [V2, 'Renamed', before.own]);
	const none = await h.run('use_master', { ...SLOT, master: 'generator:other' });
	assert.equal(none.error, true);
	assert.match(none.text, /no published version/);
	const draft = await h.run('use_master', { ...SLOT, master: 'generator:other', source: 'draft' });
	assert.equal(draft.error, false, draft.text);
	assert.equal((await h.run('read_canvas', SLOT)).json.pin, null);
});

test('a newer version that changed something is reviewed first: nothing saved until each change is answered', { skip }, async () => {
	const h = harness();
	await h.run('use_master', { ...SLOT, master: MASTER });
	const data: any = { ...structuredClone(fixture.master), version: fixture.master.version + 1, variables: ['extra', 'mood'] };
	h.published[MASTER] = { ...h.published[MASTER], version: V2, data };
	const asked = await h.run('use_master', { ...SLOT, master: MASTER });
	assert.equal(asked.json.saved, false, asked.text);
	assert.deepEqual(asked.json.review.changes.map((c: any) => [c.label, c.now, c.fate]), [['Names', ['extra', 'mood'], 'waiting']]);
	assert.equal(h.puts.length, 1);
	const left = await h.run('use_master', { ...SLOT, master: MASTER, answers: [{ at: asked.json.review.changes[0].at, take: false }] });
	assert.equal(left.json.pin?.version, V2, left.text);
	assert.deepEqual((await h.run('read_canvas', SLOT)).json.declared, ['extra']);
	assert.equal((await h.run('use_master', { ...SLOT, master: MASTER, rest: 'take' })).json.unchanged, true);
});

test('a missing own value refuses the run: the core\'s sentence, nothing saved', { skip }, async () => {
	const h = harness();
	await h.run('use_master', { ...SLOT, master: MASTER });
	const inputs = await h.run('read_run', SLOT);
	assert.equal(inputs.json.refusals.length, 2);
	assert.deepEqual(inputs.json.shots.map((s: any) => [s.shot, s.ready]), [['25-1', false], ['25-2', false]]);
	const refused = await h.run('run_by_hand', { ...SLOT, results: [{ work: 'scene:blocking-25@2' }] });
	assert.equal(refused.error, true);
	assert.match(refused.text, /shot 25-1/);
	assert.equal(h.puts.length, 1, 'only the instance was saved');
});

test('a run by hand lands as a version and the pick follows; one shot alone keeps the rest; the pick by hand', { skip }, async () => {
	const h = harness();
	await h.run('use_master', { ...SLOT, master: MASTER });
	const set = await h.run('set_own_value', { ...SLOT, name: 'extra', text: 'wide' });
	assert.equal(set.json.saved, true);
	const inputs = await h.run('read_run', SLOT);
	assert.deepEqual(inputs.json.refusals, []);
	assert.deepEqual(inputs.json.prompts.map((p: any) => p.text), ['PLF walks in. wide', 'The cat looks up. wide']);
	const ran = await h.run('run_by_hand', { ...SLOT, results: [{ work: 'scene:blocking-25@2' }] });
	assert.equal(ran.error, false, ran.text);
	assert.deepEqual(ran.json.run.versions, ['result.1']);
	assert.equal(ran.json.run.picked, 'result.1');
	const one = await h.run('read_run', { ...SLOT, shot: '25-2' });
	assert.deepEqual(one.json.shots.map((s: any) => [s.shot, s.ready]), [['25-1', true], ['25-2', true]]);
	assert.equal(one.json.rest, 'result.1');
	assert.equal(one.json.rest_result.work, 'scene:blocking-25@2');
	const shot = await h.run('run_by_hand', { ...SLOT, shot: '25-2', results: [{ work: 'scene:blocking-25@3' }] });
	assert.equal(shot.error, false, shot.text);
	const view = await h.run('read_canvas', SLOT);
	assert.equal(view.json.versions[1].part.shot, '25-2');
	assert.equal(view.json.picked, 'result.2');
	const pick = await h.run('pick_version', { ...SLOT, run: 1 });
	assert.equal(pick.json.saved, true);
	assert.equal((await h.run('read_canvas', SLOT)).json.picked, 'result.1');
	assert.equal((await h.run('pick_version', { ...SLOT, run: 9 })).error, true);
	const cleared = await h.run('clear_own_value', { ...SLOT, name: 'extra' });
	assert.equal(cleared.json.saved, true);
});

test('a run for one shot refuses on a file output', { skip }, async () => {
	const h = harness();
	const render = { ...SLOT, representation: 'render' };
	const inputs = await h.run('read_run', { ...render, shot: '25-2' });
	assert.ok(inputs.json.refusals.some((r: string) => /video is a file/.test(r)), inputs.text);
	const refused = await h.run('run_by_hand', { ...render, shot: '25-2', results: [{ work: 'video:x.mp4' }] });
	assert.equal(refused.error, true);
	assert.match(refused.text, /always made whole/);
	assert.equal(h.puts.length, 0);
});

test('a weave change on an instance makes it a copy; a stale base is a 409', { skip }, async () => {
	const h = harness();
	await h.run('use_master', { ...SLOT, master: MASTER });
	const edited = await h.run('edit_canvas', { ...SLOT, command: { op: 'remove', ids: ['prompt'] } });
	assert.equal(edited.error, false, edited.text);
	assert.equal(edited.json.saved, true);
	assert.ok(edited.json.copy && edited.json.copy !== MASTER, edited.text);
	const view = await h.run('read_canvas', SLOT);
	assert.equal(view.json.canvas, edited.json.copy);
	assert.equal(view.json.use, 'home');
	assert.match(view.json.label, /^copy of Script to scene v\d+$/);
	assert.ok(!view.json.document.spores.some((s: any) => s.id === 'prompt'));
	const stale = await h.run('set_own_value', { ...SLOT, name: 'extra', text: 'x', base: 7 });
	assert.equal(stale.error, true);
	assert.match(stale.text, /409 conflict/);
});

test("an instance's overwrite is read back with read_canvas and taken back", { skip }, async () => {
	const h = harness();
	await h.run('use_master', { ...SLOT, master: MASTER });
	await h.run('set_own_value', { ...SLOT, name: 'extra', text: 'wide' });
	const set = await h.run('edit_canvas', { ...SLOT, command: { op: 'set_text', spore: 'prompt', text: '{action}, slowly. {extra}' } });
	assert.equal(set.json.saved, true, set.text);
	assert.equal(set.json.copy, undefined, 'an overwrite makes no copy');
	const view = await h.run('read_canvas', SLOT);
	assert.equal(view.json.use, 'instance');
	assert.equal(view.json.overwrites.length, 1, view.text);
	const [o] = view.json.overwrites;
	assert.equal(o.spore, 'prompt');
	assert.equal(o.value, '{action}, slowly. {extra}');
	assert.equal(o.seen, '{action}. {extra}');
	assert.equal(o.mark, null);
	assert.equal(view.json.prompts[0].text, 'PLF walks in, slowly. wide');
	assert.equal(view.json.document.version, fixture.master.version, 'the master stays');
	assert.equal((await h.run('take_back', { ...SLOT })).error, true, 'at or spore');
	const back = await h.run('take_back', { ...SLOT, at: o.at });
	assert.equal(back.json.saved, true, back.text);
	assert.deepEqual((await h.run('read_canvas', SLOT)).json.overwrites, []);
});

test("an instance's added spore and wire are read back with read_canvas and taken back", { skip }, async () => {
	const h = harness();
	await h.run('use_master', { ...SLOT, master: MASTER });
	const prompt = fixture.master.spores.find((s: any) => s.id === 'prompt');
	const cue = fixture.master.spores.find((s: any) => s.id === 'by-hand');
	for (const command of [
		{ op: 'add', spore: { ...prompt, id: 'prompt-2', address: `${MASTER}/prompt-2` }, at: { x: 1, y: 1 }, join: null },
		{ op: 'add', spore: { ...cue, id: 'cue', address: `${MASTER}/cue` }, at: { x: 2, y: 1 }, join: null },
		{ op: 'connect', from: { spore: 'cue', port: 'events' }, to: { spore: 'render', port: 'start' } }
	]) {
		const added = await h.run('edit_canvas', { ...SLOT, command });
		assert.equal(added.json.saved, true, added.text);
		assert.equal(added.json.copy, undefined, 'an addition makes no copy');
	}
	const view = await h.run('read_canvas', SLOT);
	assert.equal(view.json.use, 'instance');
	assert.deepEqual(view.json.overwrites, []);
	assert.deepEqual(view.json.additions.map((a: any) => [a.spore, a.mark]), [['prompt-2', null], ['cue', null], [null, null]]);
	const thread = view.json.additions[2].thread;
	assert.equal(view.json.additions[2].value.to.spore, 'render');
	assert.equal((await h.run('take_back', { ...SLOT, spore: 'cue', thread })).error, true, 'one of at, spore, thread');
	assert.equal((await h.run('take_back', { ...SLOT, thread })).json.saved, true);
	assert.equal((await h.run('take_back', { ...SLOT, spore: 'cue' })).json.saved, true);
	assert.deepEqual((await h.run('read_canvas', SLOT)).json.additions.map((a: any) => a.spore), ['prompt-2']);
});

test("a Library master is edited at its home: a new draft of the master, its version bumped", { skip }, async () => {
	const h = harness();
	const edited = await h.run('edit_master', { master: MASTER, command: { op: 'set_text', spore: 'prompt', text: '{action}! {extra}' }, base: 2 });
	assert.equal(edited.error, false, edited.text);
	assert.equal(edited.json.saved, true);
	assert.equal(edited.json.version, 3);
	const saved = h.newest(MASTER).content as any;
	assert.equal(saved.version, fixture.master.version + 1);
	assert.equal(saved.home, 'library');
	assert.equal(h.puts[0].key, MASTER);
	assert.equal(h.puts[0].body.base, 2);
	const stale = await h.run('edit_master', { master: MASTER, command: { op: 'remove', ids: ['prompt'] }, base: 2 });
	assert.match(stale.text, /409 conflict/);
	assert.equal(h.puts.length, 1);
});

test('a master is added to a bundle and taken out; a bundle that would hold a master twice is refused', { skip }, async () => {
	const h = harness();
	const added = await h.run('bundle_master', { bundle: NOIR, master: MASTER });
	assert.equal(added.error, false, added.text);
	assert.deepEqual((h.newest(NOIR).content as any).masters, [MASTER]);
	const read = await h.run('read_bundle', { bundle: NOIR });
	assert.deepEqual(read.json.content.masters, [MASTER]);
	const twice = await h.run('bundle_master', { bundle: NOIR, master: MASTER });
	assert.equal(twice.error, true);
	assert.match(twice.text, /a bundle holds a master once/);
	const elsewhere = await h.run('bundle_master', { bundle: NOIR, master: 'generator:other' });
	assert.equal(elsewhere.error, true);
	assert.match(elsewhere.text, /a master is in one bundle/);
	const none = await h.run('bundle_master', { bundle: NOIR, master: 'generator:nothing' });
	assert.match(none.text, /is no master/);
	assert.equal(h.puts.length, 1, 'only the first add was saved');
	const out = await h.run('bundle_master', { bundle: NOIR, master: MASTER, remove: true });
	assert.equal(out.json.saved, true, out.text);
	assert.deepEqual((h.newest(NOIR).content as any).masters ?? [], [], "an empty bundle stores no masters");
});

test('a run for one shot of a blocked scene merges into the picked version: the other shots byte for byte', { skip }, async () => {
	const h = harness();
	await h.run('use_master', { ...SLOT, master: MASTER });
	await h.run('set_own_value', { ...SLOT, name: 'extra', text: 'wide' });
	await h.run('run_by_hand', { ...SLOT, results: [{ work: `scene:${SCENE}@2` }] });
	const before = h.puts.length;
	const ran = await h.run('run_by_hand', { ...SLOT, shot: '25-2', results: [{ scene: fixture.scenes.run }] });
	assert.equal(ran.error, false, ran.text);
	assert.equal(h.puts.length, before + 2, 'the merged scene, then the chapter');
	assert.equal(h.scenes.length, 2);
	const [picked, merged] = h.scenes.map((v) => v.content);
	assert.equal(merged.version, 3);
	assert.equal(JSON.stringify(merged.camera.shot[0]), JSON.stringify(picked.camera.shot[0]), 'shot 25-1 is the picked one, byte for byte');
	assert.equal(JSON.stringify(merged.camera.move[0]), JSON.stringify(picked.camera.move[0]), 'and its move');
	assert.equal(JSON.stringify(merged.camera.shot[1]), JSON.stringify(fixture.scenes.run.camera.shot[1]), "shot 25-2 is the run's");
	const view = await h.run('read_canvas', SLOT);
	assert.equal(view.json.versions[1].result.passed.work, `scene:${SCENE}@3`);
	assert.equal(view.json.versions[1].part.shot, '25-2');
	// a scene needs a shot, and nothing is saved for a refused run
	const whole = await h.run('run_by_hand', { ...SLOT, results: [{ scene: fixture.scenes.run }] });
	assert.equal(whole.error, true);
	const missing = await h.run('run_by_hand', { ...SLOT, shot: '25-9', results: [{ scene: fixture.scenes.run }] });
	assert.equal(missing.error, true, missing.text);
	assert.equal(h.scenes.length, 2);
});

test('a slot is woven, kept as a new master in a new bundle: the master, the bundle and the chapter saved as drafts', { skip }, async () => {
	const h = harness();
	const made = await h.run('new_bundle', { name: 'Cat Pope day' });
	assert.equal(made.error, false, made.text);
	assert.equal(made.json.key, 'canvas-bundle:cat-pope-day');
	assert.deepEqual(h.newest('canvas-bundle:cat-pope-day').content, { id: 'cat-pope-day', name: 'Cat Pope day' });
	const taken = await h.run('new_bundle', { name: 'noir' });
	assert.equal(taken.error, true, 'names are unique regardless of case');
	const woven = await h.run('weave_canvas', SLOT);
	assert.equal(woven.error, false, woven.text);
	const slot = SLOT;
	const view = await h.run('read_canvas', slot);
	assert.equal(view.json.output, 'scene', 'a scene slot weaves a canvas that makes a scene');
	const kept = await h.run('new_master', { ...slot, id: 'staging-scene', name: 'Staging', bundle: 'canvas-bundle:cat-pope-day' });
	assert.equal(kept.error, false, kept.text);
	assert.equal((h.newest('generator:staging-scene').content as any).home, 'library');
	assert.deepEqual((h.newest('canvas-bundle:cat-pope-day').content as any).masters, ['generator:staging-scene']);
	const instance = await h.run('read_canvas', slot);
	assert.equal(instance.json.canvas, 'generator:staging-scene');
	assert.equal(instance.json.use, 'instance', 'the slot is its first instance');
	const again = await h.run('new_master', { ...slot, id: 'staging-scene', name: 'Staging', bundle: 'canvas-bundle:cat-pope-day' });
	assert.equal(again.error, true, 'a taken id');
});

/** a spore as the core's add list makes it (deck-spores `builtin::candidate_spore`): its Interface items and their ports */
function spore(id: string, kind: string, family: string, address: string, items: any[]) {
	const ports = items.map(({ id, label, signal, dir }) => ({ id, label, signal, dir }));
	return { id, kind, family, label: id, address, driver: 'deck', ports, interface: { items } };
}

test('Frame alone to the pick makes a shot\'s picture in the app with no driver; an unblocked shot refuses', { skip }, async () => {
	const h = harness();
	const picture = { chapter: CHAPTER, scene: 'story-25', representation: 'shots/25-2/asset' };
	const woven = await h.run('weave_canvas', picture);
	assert.equal(woven.error, false, woven.text);
	const canvas = woven.json.canvas;
	const shot = spore('shot', 'wildcard:shot', 'entity', 'this:shot', [{ id: 'out', label: 'This shot', signal: 'scene', dir: 'out', kinds: ['scene'], accepts: 'one' }]);
	const frame = spore('frame', 'frame', 'action', `${canvas}/frame`, [
		{ id: 'start', label: 'Start', signal: 'event', dir: 'in', accepts: 'many' },
		{ id: 'scene', label: 'Scene', signal: 'scene', dir: 'in', kinds: ['scene'], accepts: 'one' },
		{ id: 'out', label: 'Still', signal: 'picture', dir: 'out', kinds: ['still'], accepts: 'one' }
	]);
	for (const command of [
		{ op: 'add', spore: shot, at: { x: 0, y: 0 }, join: null },
		{ op: 'add', spore: frame, at: { x: 10, y: 0 }, join: null },
		{ op: 'connect', from: { spore: 'by-hand', port: 'events' }, to: { spore: 'frame', port: 'start' } },
		{ op: 'connect', from: { spore: 'shot', port: 'out' }, to: { spore: 'frame', port: 'scene' } },
		{ op: 'connect', from: { spore: 'frame', port: 'out' }, to: { spore: 'pick', port: 'takes' } }
	]) {
		const edited = await h.run('edit_canvas', { ...picture, command });
		assert.equal(edited.json?.saved, true, edited.text);
	}
	// the fixture's blocking names a scene: the shot is blocked, the run gets its frame
	const inputs = await h.run('read_run', picture);
	assert.deepEqual(inputs.json.refusals, [], inputs.text);
	assert.deepEqual(inputs.json.fed, [{ item: 'scene', optional: false, from: [{ spore: 'shot', label: 'shot', address: 'scene:blocking-25 > shot:25-2' }] }]);
	const by = await h.run('run_by_hand', { ...picture, results: [{ work: 'image:x.webp' }] });
	assert.equal(by.error, true, 'a driver hands nothing for the Frame');
	const ran = await h.run('run_canvas', picture);
	assert.equal(ran.error, false, ran.text);
	assert.deepEqual([ran.json.refusals, ran.json.picked, ran.json.shown], [[], 'result.1', 'scene:blocking-25 > shot:25-2']);
	assert.equal(ran.json.saved, true);
	// without a blocking the same canvas refuses with the sentence why, and nothing is picked
	const draft = structuredClone(h.newest().content) as any;
	draft.scenes[0].representations = draft.scenes[0].representations.filter((r: any) => r.kind !== 'scene');
	h.store[CHAPTER].push({ id: h.newest().id + 1, content: draft });
	const refused = await h.run('run_canvas', picture);
	assert.deepEqual(refused.json.refusals, ['shot: Nothing to frame yet: shot 25-2 is not blocked. Make the Blocking first.'], refused.text);
	assert.equal(refused.json.picked, 'result.1', 'the picture made while it was blocked stays picked');
});
