// The canvas tools (#1186) against a mocked API and the real core (space-web's `story_canvas`, built by build:wasm or
// given by SCUTOONS_CORE_DIR): what a driver reads of a slot's canvas, what it writes as a new chapter draft, and the
// refusals the core says – a missing own value refuses the run, a run for one shot refuses on a file output. The chapter
// and the master are deck-spores' own test fixture (results/tests_driver.rs).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { chapterKey, registerCanvasTools, takesOf } from '../src/canvas.ts';
import { coreCanvas, coreDir } from '../src/core-history.ts';

const links = { creator: 'http://c', admin: 'http://a', embassy: 'http://e', viewer: 'http://v' };
const fixture = JSON.parse(readFileSync(new URL('./canvas-fixture.json', import.meta.url), 'utf8'));
const CHAPTER = 'chapter:catpope:3';
const MASTER = 'generator:script-to-scene';
const SLOT = { chapter: CHAPTER, scene: 'story-25', representation: 'blocking' };
type Tool = { handler: (a: any) => Promise<{ content: { type: string; text: string }[]; isError?: boolean }> };

/** a content API holding the chapter and the master: every PUT is the next draft version */
function harness(write = true) {
	const store: Record<string, { id: number; content: unknown }[]> = {
		[CHAPTER]: [{ id: 7, content: structuredClone(fixture.chapter) }],
		[MASTER]: [{ id: 2, content: structuredClone(fixture.master) }]
	};
	const puts: { key: string; body: any }[] = [];
	const fake = (async (url: string, init: RequestInit) => {
		const u = new URL(String(url));
		const key = decodeURIComponent(u.pathname.replace(/^\/api\/entities\//, ''));
		const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
		const versions = store[key];
		if (!versions) return json({ status: 'error', error: 'not_found', message: 'nothing stored' }, 404);
		const newest = versions[versions.length - 1];
		const meta = (id: number) => ({ id, status: 'draft', created_at: '2026-12-07T10:00:00Z', author: 'u', message: null, size: 1 });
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
	const newest = () => store[CHAPTER][store[CHAPTER].length - 1];
	return { tools, run, puts, newest };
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
	assert.deepEqual(Object.keys(harness(false).tools).sort(), ['list_canvas_slots', 'read_canvas', 'read_master', 'read_run']);
	assert.deepEqual(Object.keys(harness().tools).sort(), ['clear_own_value', 'clone_canvas', 'edit_canvas', 'list_canvas_slots', 'pick_version', 'read_canvas', 'read_master', 'read_run', 'run_by_hand', 'set_own_value', 'use_master']);
});

test('a chapter key, and the results as the core takes them', () => {
	assert.equal(chapterKey('chapter:catpope:3'), 'chapter:catpope:3');
	assert.equal(chapterKey('chapter:catpope:3:de'), null);
	assert.equal(chapterKey('scene:nave'), null);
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

test('an instance refuses a weave change until cloned; a stale base is a 409', { skip }, async () => {
	const h = harness();
	await h.run('use_master', { ...SLOT, master: MASTER });
	const cut = { ...SLOT, command: { op: 'remove', ids: ['prompt'] } };
	const locked = await h.run('edit_canvas', cut);
	assert.equal(locked.error, true);
	assert.match(locked.text, /Clone it first/);
	const clone = await h.run('clone_canvas', SLOT);
	assert.notEqual(clone.json.canvas, MASTER);
	const edited = await h.run('edit_canvas', cut);
	assert.equal(edited.json.saved, true, edited.text);
	assert.equal((await h.run('read_canvas', SLOT)).json.use, 'home');
	const stale = await h.run('set_own_value', { ...SLOT, name: 'extra', text: 'x', base: 7 });
	assert.equal(stale.error, true);
	assert.match(stale.text, /409 conflict/);
});
