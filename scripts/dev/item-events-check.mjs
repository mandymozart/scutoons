#!/usr/bin/env node
// A placed item's tap events on the local dev stack (#1273): what the draft reader actually plays. One probe group
// appended to sandbox chapter 8's draft (swept afterwards): two items on a slice, two text boxes they reveal, and a
// choice question with a hidden option. Headless Chrome (phone size) reads the draft preview.
//   - a box referenced by an item's showTextBox is hidden until the tap, and only THAT box appears
//   - addChoice / showChoices in the item's own events: the visible choices, each outcome from a fresh page, a
//     condition-hidden option, a repeat tap, and event ids the validator accepts
//   - an invalid jump target is refused at save time (stuck:missing-label) – recorded, not played
//   node scripts/dev/item-events-check.mjs        (viewer :8000, API :9000, cdn :8001, MariaDB container)
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { local } from './ports.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const VIEWER = (process.env.SCUTOONS_VIEWER ?? local('viewer')).replace(/\/$/, '');
const API = (process.env.SCUTOONS_API ?? local('api', '/api')).replace(/\/$/, '');
const DB = process.env.SCUTOONS_DB_NAME ?? 'scutoons';
const CONTAINER = process.env.SCUTOONS_DB_CONTAINER ?? 'scutoons-mariadb-1';
const { token } = JSON.parse(readFileSync(resolve(ROOT, 'logs/dev/test-user.json'), 'utf8'));
const KEY = 'chapter:sandbox:8';
const NOTE = 'item-events-check (removed again)';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ── the probe content ──────────────────────────────────────────────────────────────────────────────────────────
const t = (de, en = de) => ({ de, en });
const slice = {
	image: '../catpope/s1/c2/s1c2-slice-9.webp',
	width: 390,
	height: 625,
	dialog: [
		{ id: 't1273-box-a', rect: { x: 10, y: 10, width: 60, height: 20 }, text: t('REVEAL-A'), variant: 'caption', size: 4 },
		{ id: 't1273-box-b', rect: { x: 10, y: 40, width: 60, height: 20 }, text: t('REVEAL-B'), variant: 'caption', size: 4 }
	],
	items: [
		{
			id: 't1273-item-a',
			item: 'camera',
			rect: { x: 5, y: 60, width: 25 },
			action: 'events',
			events: [{ id: 't1273-a1', type: 'showTextBox', params: { dialog: 't1273-box-a' } }]
		},
		{
			id: 't1273-item-b',
			item: 'camera',
			rect: { x: 60, y: 60, width: 25 },
			action: 'events',
			// one divert = the group's script from that point (runTrigger); the question's outcomes live there
			events: [{ id: 't1273-b0', type: 'divert', params: { to: 'p-ask' } }]
		}
	]
};
// the group's script: the arrival run plays e0 then diverts past the trigger sections to p-done; the item's tap
// enters at p-ask. Labels after the arrival divert are reachable only through the item (or another divert).
const probeScene = {
	id: 'story-t1273',
	canon: 't1273',
	picks: [{ by: 'webtoon', rep: 't1273' }],
	representations: [
		{
			kind: 'webtoon',
			id: 't1273',
			renderer: { type: 'vertical' },
			slices: [slice],
			events: [
				{ id: 't1273-e0', type: 'showMessage', params: { text: t('PROBE-READY'), wait: false } },
				{ id: 't1273-e1', type: 'divert', params: { to: 'p-done' } },
				{ id: 't1273-e2', type: 'label', params: { name: 'p-ask' } },
				{ id: 't1273-e3', type: 'addChoice', params: { label: t('stay'), onSelect: { divert: { to: 'p-stay' } } } },
				{ id: 't1273-e4', type: 'addChoice', params: { label: t('go'), onSelect: { divert: { to: 'p-go' } } } },
				// hidden by its condition: never joins the question
				{ id: 't1273-e5', type: 'addChoice', params: { label: t('hidden'), onSelect: { divert: { to: 'p-go' } } }, if: { variable: 't1273_never', op: 'set' } },
				{ id: 't1273-e6', type: 'showChoices', params: {} },
				{ id: 't1273-e7', type: 'label', params: { name: 'p-stay' } },
				{ id: 't1273-e8', type: 'showTextBox', params: { dialog: 't1273-box-b' } },
				{ id: 't1273-e9', type: 'showMessage', params: { text: t('STAYED'), wait: true } },
				{ id: 't1273-e10', type: 'divert', params: { to: 'p-done' } },
				{ id: 't1273-e11', type: 'label', params: { name: 'p-go' } },
				{ id: 't1273-e12', type: 'showMessage', params: { text: t('WENT'), wait: true } },
				{ id: 't1273-e13', type: 'label', params: { name: 'p-done' } }
			]
		}
	]
};

// ── API + DB ──────────────────────────────────────────────────────────────────────────────────────────────────
async function api(method, path, body) {
	const res = await fetch(`${API}${path}`, { method, headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' }, body: body ? JSON.stringify(body) : undefined });
	const json = await res.json().catch(() => null);
	return { status: res.status, json };
}
function sql(query) {
	return execFileSync('docker', ['exec', CONTAINER, 'sh', '-c', `mariadb -uroot -p"$MARIADB_ROOT_PASSWORD" -N ${DB} -e "${query}"`]).toString().trim();
}
const results = [];
const check = (ok, what, detail = '') => (results.push(!!ok), console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${!ok && detail ? `  — ${detail}` : ''}`));

sql(`DELETE FROM entity_versions WHERE entity_key = '${KEY}' AND status = 'draft' AND message = '${NOTE}'`);
const before = await api('GET', `/entities/${KEY}?draft=1&wrap=1`);
const created = [];
async function restore() {
	if (!created.length) return;
	sql(`DELETE FROM entity_versions WHERE entity_key = '${KEY}' AND id IN (${created.join(',')})`);
	const after = await api('GET', `/entities/${KEY}?draft=1&wrap=1`);
	const same = after.json.version.id === before.json.version.id && JSON.stringify(after.json.content) === JSON.stringify(before.json.content);
	check(same, `restored ${KEY} (newest version ${after.json.version.id}, was ${before.json.version.id})`);
	created.length = 0;
}

// the probe draft (the scene appended once)
const content = structuredClone(before.json.content);
if (!content.scenes.some((s) => s.id === probeScene.id)) content.scenes.push(probeScene);
const saved = await api('PUT', `/entities/${KEY}`, { content, base: before.json.version.id, message: NOTE });
check(saved.status === 200, `the probe draft saved (events, items and boxes accepted by validation)`, JSON.stringify(saved.json?.problems ?? saved.json).slice(0, 400));
if (saved.status !== 200) {
	console.log(JSON.stringify(saved.json, null, 1));
	process.exit(1);
}
created.push(saved.json.version.id);
const persisted = await api('GET', `/entities/${KEY}?draft=1&wrap=1`);
const persistedRep = persisted.json?.content?.scenes?.find((scene) => scene.id === probeScene.id)?.representations[0];
const authoredRep = probeScene.representations[0];
const eventIds = (events) => events?.map((event) => event.id).join(',');
check(persisted.status === 200 && eventIds(persistedRep?.events) === eventIds(authoredRep.events) && eventIds(persistedRep?.slices[0].items[0].events) === eventIds(authoredRep.slices[0].items[0].events) && eventIds(persistedRep?.slices[0].items[1].events) === eventIds(authoredRep.slices[0].items[1].events), 'validated draft retains the authored event IDs in order');

// an invalid jump target in an item's events must not save (the validator's contract for "invalid target")
const badDraft = structuredClone(content);
badDraft.scenes.find((s) => s.id === probeScene.id).representations[0].events.splice(4, 0, {
	id: 't1273-bad',
	type: 'addChoice',
	params: { label: t('broken'), onSelect: { jumpTo: { target: { type: 'chapter', value: '8', label: 'no-such-group' } } } }
});
const refused = await api('PUT', `/entities/${KEY}`, { content: badDraft, base: saved.json.version.id, message: NOTE });
check(refused.status === 422 && /missing-label/.test(JSON.stringify(refused.json)), 'an item event jumping into nothing is refused at save time (stuck:missing-label)', `status ${refused.status}: ${JSON.stringify(refused.json?.problems ?? '').slice(0, 200)}`);

// ── headless Chrome ─────────────────────────────────────────────────────────────────────────────────────────────
const CHROME = process.env.CHROME || ['C:/Program Files/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', '/usr/bin/google-chrome'].find((p) => existsSync(p));
if (!CHROME) throw new Error('no Chrome/Edge found (set CHROME)');
const port = 9800 + Math.floor(Math.random() * 150);
const profile = mkdtempSync(join(tmpdir(), 'item-events-'));
const chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, '--no-first-run', '--disable-extensions', '--window-size=375,812', 'about:blank'], { stdio: 'ignore' });
const cleanup = () => {
	try { chrome.kill(); } catch {}
	try { rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); } catch {}
};
let wsUrl;
for (let i = 0; i < 50 && !wsUrl; i++) {
	try { wsUrl = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((x) => x.type === 'page')?.webSocketDebuggerUrl; } catch {}
	if (!wsUrl) await sleep(200);
}
const ws = new WebSocket(wsUrl);
await new Promise((r) => ws.addEventListener('open', r));
let seq = 0;
const pending = new Map();
const errors = [];
const warns = [];
ws.addEventListener('message', (e) => {
	const m = JSON.parse(e.data);
	if (m.id && pending.has(m.id)) return pending.get(m.id)(m), pending.delete(m.id);
	if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
	if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'warning') warns.push(String(m.params.args?.[0]?.value ?? '').slice(0, 200));
});
const send = (method, params = {}) => new Promise((r) => { const i = ++seq; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
async function js(expression) {
	const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
	if (r.result?.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description);
	return r.result?.result?.value;
}
async function until(expression, ms = 10000) {
	const end = Date.now() + ms;
	while (Date.now() < end) {
		const v = await js(expression).catch(() => null);
		if (v) return v;
		await sleep(150);
	}
	return null;
}

/** the probe group's visible lettering, items, choices and message */
const STATE = `(() => {
	const g = document.querySelector('[data-group-id="t1273"]');
	const dialogs = g ? [...g.querySelectorAll('.dialog')].map((d) => d.textContent.trim()) : [];
	return {
		dialogs,
		items: g ? [...g.querySelectorAll('.slice-item.tappable')].map((i) => i.dataset.index) : [],
		choices: [...document.querySelectorAll('.vn-choice')].map((b) => b.innerText.trim()),
		text: document.querySelector('.vn-message.visible .text')?.innerText.trim() ?? null,
		url: location.href
	};
})()`;
const state = () => js(STATE);
/** a fresh page on the probe group */
async function fresh() {
	await send('Page.navigate', { url: `${VIEWER}/sandbox/chapter/8?label=t1273` });
	const result = await until(`(${STATE}).items.length === 2 ? (${STATE}) : null`, 30000);
	await js(`import('/src/lib/reader-story.ts').then(({ listenSession }) => { window.probeEventIds = []; listenSession({ fired: (event) => window.probeEventIds.push(event.id), closed: () => {} }); })`);
	return result;
}
const tapItem = (index) => js(`document.querySelector('[data-group-id="t1273"] .slice-item.tappable[data-index="${index}"]')?.click(), true`);
const trace = () => js('window.probeEventIds.filter((id) => typeof id === "string" && id.startsWith("t1273-"))');
const pickIndex = (index) => js(`import('/src/lib/reader-story.ts').then(({ pickChoice }) => pickChoice(${index}))`);
const pick = (label) => js(`[...document.querySelectorAll('.vn-choice')].find((b) => b.innerText.trim() === ${JSON.stringify(label)})?.click() ?? false, true`);

try {
	await send('Runtime.enable');
	await send('Page.enable');
	await send('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 2, mobile: true });
	await send('Page.navigate', { url: `${VIEWER}/` });
	await until('document.readyState === "complete"');
	await js(`localStorage.setItem('scutoons_session', ${JSON.stringify(token)})`);
	await js(`localStorage.setItem('scutoons.draft-preview', '1')`);

	// 1 – reveal: before the tap nothing is revealed; the tap reveals only its own box
	let s = await fresh();
	check(s && s.items.length === 2, 'the probe group renders both placed items (tappable)', JSON.stringify(s));
	check(s && s.dialogs.length === 0, 'both text boxes are hidden before any tap (referenced by item events only)', JSON.stringify(s));
	await tapItem(0);
	s = await until(`(${STATE}).dialogs.includes('REVEAL-A') ? (${STATE}) : null`, 8000);
	check(s?.dialogs.includes('REVEAL-A'), 'item tap → showTextBox: the item’s own box is revealed', JSON.stringify(await state()));
	check(s && !s.dialogs.includes('REVEAL-B'), 'no cross-instance firing: the other box stays hidden', JSON.stringify(s));
	await tapItem(0);
	await sleep(250);
	s = await state();
	check(s.dialogs.filter((d) => d === 'REVEAL-A').length === 1 && !s.dialogs.includes('REVEAL-B'), 'repeated item tap leaves exactly one own box visible', JSON.stringify(s));

	// 2 – the question: two visible choices (the conditioned one never arrives); 'stay' reveals box-b + STAYED
	s = await fresh();
	await tapItem(1);
	s = await until(`(${STATE}).choices.length >= 2 ? (${STATE}) : null`, 8000);
	check(s && s.choices.length === 2 && s.choices[0] === 'stay' && s.choices[1] === 'go', 'the question offers exactly the two unconditional choices, in script order', JSON.stringify(s));
	check(s && !s.choices.includes('hidden'), 'the conditioned option is hidden (its event never fires)', JSON.stringify(s));
	const hiddenPicked = await pickIndex(2);
	await sleep(250);
	s = await state();
	check(hiddenPicked === false && s.choices.join(',') === 'stay,go' && !s.dialogs.includes('REVEAL-B'), 'attempting the hidden answer leaves the question open', JSON.stringify(s));
	await pick('stay');
	s = await until(`(${STATE}).text === 'STAYED' ? (${STATE}) : null`, 8000);
	check(s?.text === 'STAYED' && s.dialogs.includes('REVEAL-B'), 'fresh state, "stay" → p-stay: its box reveals and the story message follows', JSON.stringify(s));
	const stayTrace = await trace();
	check(stayTrace.slice(-7).join(',') === 't1273-e2,t1273-e3,t1273-e4,t1273-e6,t1273-e7,t1273-e8,t1273-e9', 'stay fires the validated choices and destination events in order', JSON.stringify(stayTrace));
	const repeatedPicked = await pickIndex(0);
	await sleep(250);
	s = await state();
	check(repeatedPicked === false && s.text === 'STAYED' && s.dialogs.filter((d) => d === 'REVEAL-B').length === 1 && s.choices.length === 0, 'repeating the selected answer leaves the destination unchanged', JSON.stringify(s));
	// a repeat tap on the same visit: events run again (the placement's default repeat)
	await js('document.querySelector(".vn-message.visible .continue-overlay")?.click(), true').catch(() => {});
	await tapItem(1);
	s = await until(`(${STATE}).choices.length >= 2 ? (${STATE}) : null`, 8000);
	check(s && s.choices.length === 2, 'a repeat tap runs the item’s events again (default repeat = every tap)', JSON.stringify(s));
	await pick('go');
	s = await until(`(${STATE}).text === 'WENT' ? (${STATE}) : null`, 8000);
	check(s?.text === 'WENT', 'the repeat run’s "go" also reaches p-go', JSON.stringify(s));

	// 3 – fresh state, the other outcome: 'go' → p-go, and box-b is NOT revealed (the outcome really differs)
	s = await fresh();
	await tapItem(1);
	await until(`(${STATE}).choices.length >= 2 ? (${STATE}) : null`, 8000);
	await pick('go');
	s = await until(`(${STATE}).text === 'WENT' ? (${STATE}) : null`, 8000);
	check(s?.text === 'WENT' && !s.dialogs.includes('REVEAL-B'), 'fresh state, "go" → p-go: WENT, the other branch’s box stays hidden', JSON.stringify(s));
	const goTrace = await trace();
	check(goTrace.slice(-6).join(',') === 't1273-e2,t1273-e3,t1273-e4,t1273-e6,t1273-e11,t1273-e12', 'go fires the validated choices and destination events in order', JSON.stringify(goTrace));

	check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
	console.log(`console warnings during the run: ${warns.length ? warns.slice(0, 5).join(' | ') : 'none'}`);
} catch (error) {
	check(false, 'the run', String(error?.stack ?? error));
} finally {
	await restore().catch((error) => check(false, 'restore', String(error)));
	cleanup();
}
const bad = results.filter((r) => !r).length;
console.log(bad ? `item-events-check: ${bad} failed` : `item-events-check: all ${results.length} passed`);
process.exit(bad || process.exitCode ? 1 : 0);
