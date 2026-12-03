#!/usr/bin/env node
// Creator reachability labels in headless Chromium as the local test user. The check installs a temporary
// draft of sandbox chapter 8 and restores the previous version afterwards.
//   - A always jumps to C, leaving B and the event after the jump unreachable. An unset variable test is
//     "never true", and a divert with no way out is an "endless loop".
//   - the Spores widget shows the unreachable card diagnostic and its group editor action opens the group
//   - entering a group before the season lookup resolves keeps that group open when its season arrives
//   - a failed Spores season lookup appears in the Creator Log and the chapter still navigates
//
//   node scripts/dev/creator-reach-check.mjs        (creator :10000, API :9000, MariaDB container)
//   For an isolated run, seed sandbox chapter 8 with server/tests/fixtures/creator-reach.sql and sign in as
//   agent@scutoons.test. Set SCUTOONS_CREATOR, SCUTOONS_API, SCUTOONS_DB_CONTAINER and REACH_SESSION_FILE
//   to the isolated Creator, API, MariaDB container and test-user session JSON ({ token }).
//   REACH_SHOT=<file.png>: a screenshot with the Spores panel open
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { local } from './ports.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const CREATOR = (process.env.SCUTOONS_CREATOR ?? local('creator')).replace(/\/$/, '');
const API = (process.env.SCUTOONS_API ?? local('api', '/api')).replace(/\/$/, '');
const DB = process.env.SCUTOONS_DB_NAME ?? 'scutoons';
const CONTAINER = process.env.SCUTOONS_DB_CONTAINER ?? 'scutoons-mariadb-1';
for (const url of [API, CREATOR]) {
	if (!['localhost', '127.0.0.1'].includes(new URL(url).hostname)) {
		console.error(`creator-reach-check: refusing ${url} – local dev stack only`);
		process.exit(2);
	}
}
const { token } = JSON.parse(readFileSync(process.env.REACH_SESSION_FILE ?? resolve(ROOT, 'logs/dev/test-user.json'), 'utf8'));
const KEY = 'chapter:sandbox:8';
const flowIndexUrl = `${API}/creator/flow-index`;
const failedLookup = 'Reach fixture: flow index unavailable';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const t = (de, en = de) => ({ de, en });
const slice = (n) => ({ image: `../catpope/s1/c2/s1c2-slice-${n}.webp`, width: 390, height: 625 });
const msg = (text, extra = {}) => ({ type: 'showMessage', params: { text: t(text), wait: true }, ...extra });
// A jumps to C (so C is reachable)
const jump = { type: 'jumpTo', params: { target: { type: 'chapter', value: '8', label: 'reach-c' } } };
const content = (base) => ({
	...base,
	groups: [
		{
			id: 'reach-a',
			continues: true,
			renderer: { type: 'vertical' },
			slices: [slice(9)],
			events: [msg('A1', { if: { variable: 'reach_check_set_nowhere', op: 'set' } }), jump, msg('after the jump')]
		},
		{ id: 'reach-b', renderer: { type: 'vertical' }, slices: [slice(10)] },
		{
			id: 'reach-c',
			renderer: { type: 'vertical' },
			slices: [slice(11)],
			events: [{ type: 'label', params: { name: 'round' } }, msg('C1'), { type: 'divert', params: { to: 'round' } }]
		}
	]
});

async function api(method, path, body) {
	const res = await fetch(`${API}${path}`, { method, headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' }, body: body ? JSON.stringify(body) : undefined });
	const json = await res.json().catch(() => null);
	if (!res.ok) throw new Error(`${method} ${path}: ${res.status} ${JSON.stringify(json)}`);
	return json;
}
const sql = (query) => execFileSync('docker', ['exec', CONTAINER, 'sh', '-c', `mariadb -uroot -p"$MARIADB_ROOT_PASSWORD" -N ${DB} -e "${query}"`]).toString().trim();
const { user } = await api('GET', '/auth/session/');
if (user?.email !== 'agent@scutoons.test') throw new Error('Sign in as agent@scutoons.test on the reach check API.');
const before = await api('GET', `/entities/${KEY}?draft=1&wrap=1`);
const created = [];
const saved = await api('PUT', `/entities/${KEY}`, { content: content(before.content), base: before.version.id, message: 'creator-reach-check (removed again)' });
created.push(saved.version.id);

const results = [];
const check = (ok, what, detail = '') => (results.push(!!ok), console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${!ok && detail ? `  — ${detail}` : ''}`));

const CHROME = process.env.CHROME || ['C:/Program Files/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', '/usr/bin/google-chrome'].find((p) => existsSync(p));
const profile = mkdtempSync(join(tmpdir(), 'creator-reach-'));
let chrome, ws;
let seq = 0;
const pending = new Map();
const errors = [];
let flowIndexLoaded = false;
let flowIndexMode = 'hold';
const heldFlowIndex = new Set();
let failedLookups = 0;
const onMessage = (e) => {
	const m = JSON.parse(e.data);
	if (m.id && pending.has(m.id)) return pending.get(m.id)(m), pending.delete(m.id);
	if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
	if (m.method === 'Network.responseReceived' && m.params.response.url === flowIndexUrl && m.params.response.status === 200) {
		flowIndexLoaded = true;
	}
	if (m.method === 'Fetch.requestPaused') void interceptFlowIndex(m.params);
};
const send = (method, params = {}) => new Promise((r) => { const i = ++seq; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
async function interceptFlowIndex({ requestId, request }) {
	if (request.method !== 'GET' || flowIndexMode === 'allow') {
		await send('Fetch.continueRequest', { requestId });
		return;
	}
	if (flowIndexMode === 'hold') {
		heldFlowIndex.add(requestId);
		return;
	}
	const response = await send('Fetch.fulfillRequest', {
		requestId,
		responseCode: 503,
		responseHeaders: [
			{ name: 'Access-Control-Allow-Origin', value: new URL(CREATOR).origin },
			{ name: 'Access-Control-Allow-Credentials', value: 'true' },
			{ name: 'Content-Type', value: 'application/json' },
			{ name: 'Cache-Control', value: 'no-store' }
		],
		body: Buffer.from(JSON.stringify({ error: 'flow_index_unavailable', message: failedLookup })).toString('base64')
	});
	if (!response.error) failedLookups++;
}
async function js(expression) {
	const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
	if (r.result?.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description);
	return r.result?.result?.value;
}
async function until(expression, ms = 15000) {
	const end = Date.now() + ms;
	while (Date.now() < end) {
		const v = await js(expression).catch(() => null);
		if (v) return v;
		await sleep(200);
	}
	return null;
}
const q = (id) => `document.querySelector('[data-testid="${id}"]')`;
const canvasSelector = `document.querySelector('[data-testid="spores"] canvas:not(.hidden)')`;

try {
	chrome = spawn(CHROME, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--no-first-run', '--disable-extensions', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', 'about:blank'], { stdio: 'ignore' });
	let wsUrl;
	for (let i = 0; i < 50 && !wsUrl; i++) {
		try {
			const port = readFileSync(join(profile, 'DevToolsActivePort'), 'utf8').split('\n')[0].trim();
			wsUrl = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((x) => x.type === 'page')?.webSocketDebuggerUrl;
		} catch {}
		if (!wsUrl) await sleep(200);
	}
	ws = new WebSocket(wsUrl);
	await new Promise((open, reject) => {
		ws.addEventListener('open', open, { once: true });
		ws.addEventListener('error', reject, { once: true });
	});
	ws.addEventListener('message', onMessage);
	await send('Runtime.enable');
	await send('Page.enable');
	await send('Network.enable');
	await send('Emulation.setDeviceMetricsOverride', { width: 1600, height: 1100, deviceScaleFactor: 1, mobile: false });
	await send('Page.addScriptToEvaluateOnNewDocument', {
		source: `if (location.origin === ${JSON.stringify(new URL(CREATOR).origin)}) localStorage.setItem('scutoons_session', ${JSON.stringify(token)});`
	});
	await send('Page.navigate', { url: `${CREATOR}/sandbox/chapter/8?group=reach-a` });
	await until('!!' + q('vn-events'), 30000);
	if (!(await js('!!' + q('chapter-tree')))) {
		await js(q('menu-button') + '?.click(), true');
		await js(q('menu-views') + '?.click(), true');
		await js(q('views-tab-tree') + '?.click(), true');
	}
	check(await until(`!!${q('chapter-tree')} && !!${q('vn-events')}`, 30000), 'the chapter editor opens group reach-a (its script)');
	// the toon's documents load in the background: the "never true" label needs them
	const chips = await until(`(() => { const t = (s) => [...document.querySelectorAll(s)].map((x) => x.innerText.trim()); const c = { tree1: t('[data-testid="group-1"] .sc-chip'), tree2: t('[data-testid="group-2"] .sc-chip'), events: [0, 1, 2].map((i) => t('[data-testid="event-' + i + '"] .sc-chip')) }; return c.events[0].length ? c : null; })()`, 20000);
	check(chips?.tree1.some((x) => /unreachable|unerreichbar/i.test(x)) && !chips?.tree2.length, 'tree: group 2 (after A, which always jumps) is labelled unreachable, C (A jumps there) is not', JSON.stringify(chips));
	check(chips?.events[0].some((x) => /never true|nie wahr/i.test(x)), 'event 1: its test of a variable set nowhere is "never true"', JSON.stringify(chips?.events));
	check(chips?.events[1].length === 0, 'event 2 (the jump) has no label');
	check(chips?.events[2].some((x) => /unreachable|unerreichbar/i.test(x)), 'event 3 (after the jump) is "unreachable"', JSON.stringify(chips?.events));
	// group C: the loop
	await js(`${q('group-2')}.click(), true`);
	const loop = await until(`(() => { const c = [...document.querySelectorAll('[data-testid="event-2"] .sc-chip')].map((x) => x.innerText.trim()); return c.length ? c : null; })()`, 8000);
	check(loop?.some((x) => /endless loop|endlosschleife/i.test(x)), 'group C: the divert back with no way out is "endless loop"', JSON.stringify(loop));
	await js(`${q('group-0')}.click(), true`);
	const chapter = '/sandbox/chapter/8';
	const editing = (id, row) => `location.pathname === '${chapter}'
		&& new URLSearchParams(location.search).get('group') === '${id}'
		&& !new URLSearchParams(location.search).has('slice')
		&& ${q(`group-${row}`)}?.getAttribute('aria-expanded') === 'true'`;
	const startsAtA = await until(editing('reach-a', 0));
	check(startsAtA, 'the chapter editor is on group A before the Spores gesture');
	// The chapter's projection is drawn by the same Spores widget as the universe.
	await js(`${q('menu-button')}.click(), true`);
	await js(`${q('menu-views')}.click(), true`);
	await js(`${q('views-stage-weave')}.click(), true`);
	await js(`${q('menu-button')}.click(), true`);
	const host = q('spores');
	await until(`!!${host}`);
	await js(`Object.assign(${host}.style, { width: '1440px', height: '960px' }), true`);
	const canvas = await until(`(() => {
		const c = ${canvasSelector};
		if (c?.width !== 1440 || c.height !== 960) return null;
		const { left, top } = c.getBoundingClientRect();
		return { left, top };
	})()`, 20000);
	check(canvas, 'the chapter opens its weave in Spores');
	const problems = await until("document.querySelector('[data-testid=spores-diagnostics]')?.textContent || null", 20000);
	check(/unreachable|unerreichbar/i.test(problems ?? ''), 'Spores exposes the unreachable card diagnostic', problems ?? '');
	if (canvas) await js('new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))');
	if (process.env.REACH_SHOT) writeFileSync(process.env.REACH_SHOT, Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).result.data, 'base64'));
	if (canvas && startsAtA) {
		// Group C's editor mark in the fixed chapter fixture at the canvas size above.
		const x = canvas.left + 735;
		const y = canvas.top + 440;
		if (!(await js(`document.elementFromPoint(${x}, ${y}) === ${canvasSelector}`))) throw new Error('Spores canvas is covered at the editor action.');
		await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
		await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
	}
	const opened = canvas && startsAtA && await until(editing('reach-c', 2), 5000);
	check(opened, 'Spores: group C’s editor action opens its group editor', await js('location.pathname + location.search'));
	check(flowIndexLoaded, 'the real flow index responds successfully');

	// Read the breadcrumb passed to the actual WASM widget while still drawing it normally.
	const probe = await send('Page.addScriptToEvaluateOnNewDocument', {
		source: `window.reachStoryPaths = [];
		import('/live/spores_web.js').then(({ Spores }) => {
			const setWeave = Spores.prototype.set_weave;
			Spores.prototype.set_weave = function (json) {
				const weave = JSON.parse(json);
				if (weave.scope === 'story') {
					window.reachStory = { widget: this, cards: weave.spores.length };
					window.reachStoryPaths.push(weave.levels.map(level => level.address));
				}
				return setWeave.call(this, json);
			};
		});`
	});
	await send('Fetch.enable', { patterns: [{ urlPattern: flowIndexUrl }] });
	await send('Page.navigate', { url: `${CREATOR}${chapter}?group=reach-a` });
	const paths = 'window.reachStoryPaths';
	const currentPath = `${paths}.at(-1)`;
	const chapterBefore = ['network', 'toon:sandbox', 'chapter:sandbox/8'];
	const groupBefore = [...chapterBefore, 'chapter:sandbox/8/g2'];
	const groupAfter = ['network', 'toon:sandbox', 'season:sandbox/2', 'chapter:sandbox/2/8', 'chapter:sandbox/2/8/g2'];
	const pathIs = (expected) => `JSON.stringify(${currentPath}) === ${JSON.stringify(JSON.stringify(expected))}`;
	const chapterPending = await until(pathIs(chapterBefore), 20000);
	check(heldFlowIndex.size && chapterPending, 'Spores opens the chapter with its season lookup held', JSON.stringify(await js(currentPath)));
	const entered = chapterPending && await until(`(() => {
		if (${pathIs(groupBefore)} && ${editing('reach-a', 0)}) return true;
		if (!(${pathIs(chapterBefore)})) return false;
		const { widget, cards } = window.reachStory;
		for (let i = 0; i < cards; i++) {
			if (!widget.key('Tab', true, false, false)) break;
			if (JSON.parse(widget.selection())[0] === 'g2') {
				widget.key('Enter', true, false, false);
				break;
			}
		}
		return false;
	})()`, 10000);
	check(entered, 'Spores enters group C while the season lookup is pending', JSON.stringify(await js(currentPath)));
	const beforeRelease = await js(`${paths}.length`);
	flowIndexMode = 'allow';
	for (const requestId of heldFlowIndex) await send('Fetch.continueRequest', { requestId });
	const resolved = await until(`${currentPath}?.includes('season:sandbox/2')`, 5000);
	const afterRelease = await js(`${paths}.slice(${beforeRelease})`);
	check(entered && resolved && await js(`${pathIs(groupAfter)} && ${paths}.slice(${beforeRelease}).every(path => path.at(-1).endsWith('/g2'))`),
		'Spores stays in group C and adds season 2 to its breadcrumb', JSON.stringify(afterRelease));
	await send('Page.removeScriptToEvaluateOnNewDocument', { identifier: probe.result.identifier });

	flowIndexMode = 'fail';
	await send('Page.navigate', { url: `${CREATOR}${chapter}?group=reach-a` });
	check(await until(editing('reach-a', 0), 20000), 'the chapter editor opens after the season request fails');
	await js(`${q('status-message')}.click(), true`);
	const scopeButton = (scope) => `${q('log-scope-' + scope)}?.querySelector('button')`;
	const pressed = (button) => `${button}?.getAttribute('aria-pressed') === 'true'`;
	const technical = q('log-type-technical');
	await until(`!!${technical}`, 5000);
	await js(`${technical}?.click()`);
	check(await until(pressed(technical), 5000), 'the Technical event filter is selected');
	check(await until(`${scopeButton('season')}?.disabled === false`, 5000), 'the Log knows the chapter’s season');
	const technicalWarnings = `[...document.querySelectorAll('[data-testid="log-event"].warn')].filter(
		(row) => row.textContent.includes(${JSON.stringify(failedLookup)}))`;
	check(failedLookups > 0, 'return HTTP 503 for the flow-index request');
	for (const scope of ['item', 'all']) {
		const button = scopeButton(scope);
		await js(`${button}?.click()`);
		check(await until(pressed(button), 5000), `the ${scope} scope button is selected`);
		const warning = await until(`${technicalWarnings}[0]?.textContent?.trim()`, 5000);
		check(warning?.includes('Spores') && warning.includes('sandbox') && /(?:chapter|kapitel) 8/i.test(warning),
			`the ${scope} scope shows the season lookup warning with the chapter and the API error`,
			warning ?? await js(`${q('log-panel')}?.innerText`));
	}
	await js(`${q('group-2')}.click(), true`);
	check(await until(editing('reach-c', 2), 5000), 'the chapter editor still navigates to group C after the failure');
	check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
} catch (error) {
	check(false, 'the run', String(error?.stack ?? error));
} finally {
	ws?.close();
	chrome?.kill();
	try { rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); } catch {}
	sql(`DELETE FROM entity_versions WHERE entity_key = '${KEY}' AND id IN (${created.join(',')})`);
	const after = await api('GET', `/entities/${KEY}?draft=1&wrap=1`);
	check(after.version.id === before.version.id && JSON.stringify(after.content) === JSON.stringify(before.content), `restored ${KEY} (newest version ${after.version.id}, was ${before.version.id})`);
}
const bad = results.filter((r) => !r).length;
console.log(bad ? `creator-reach-check: ${bad} failed` : `creator-reach-check: all ${results.length} passed`);
process.exit(bad ? 1 : 0);
