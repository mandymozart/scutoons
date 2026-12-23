#!/usr/bin/env node
// The item-only case (#1273): a group with NO `events` and NO `slice.events` — only `slice.items[].events`. The
// runtime mounts no VN box for it (hasVisualNovel), so the question is what the reader actually shows and does:
//   - do the showTextBox-referenced boxes render anyway (dialogHidden without a vn context)?
//   - does the tap fire anything: a VN overlay/message, a revealed box, scroll blocking (data-vn-blocking)?
//   node scripts/dev/item-only-check.mjs        (same isolated stack as item-events-check)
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
const NOTE = 'item-only-check (removed again)';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const t = (de, en = de) => ({ de, en });
const probeScene = {
	id: 'story-t1274',
	canon: 't1274',
	picks: [{ by: 'webtoon', rep: 't1274' }],
	representations: [
		{
			kind: 'webtoon',
			id: 't1274',
			renderer: { type: 'vertical' },
			slices: [
				{
					image: '../catpope/s1/c2/s1c2-slice-9.webp',
					width: 390,
					height: 625,
					dialog: [
						{ id: 't1274-box-a', rect: { x: 10, y: 10, width: 60, height: 20 }, text: t('LEAK-A'), variant: 'caption', size: 4 },
						{ id: 't1274-box-b', rect: { x: 10, y: 40, width: 60, height: 20 }, text: t('LEAK-B'), variant: 'caption', size: 4 },
						{ id: 't1274-box-c', rect: { x: 10, y: 70, width: 60, height: 20 }, text: t('VISIBLE-C'), variant: 'caption', size: 4 }
					],
					items: [
						{
							id: 't1274-item-a',
							item: 'camera',
							rect: { x: 5, y: 60, width: 25 },
							action: 'events',
							events: [{ id: 't1274-a1', type: 'showTextBox', params: { dialog: 't1274-box-a' } }]
						},
						{
							id: 't1274-item-b',
							item: 'camera',
							rect: { x: 60, y: 60, width: 25 },
							action: 'events',
							events: [{ id: 't1274-b1', type: 'showTextBox', params: { dialog: 't1274-box-b' } }]
						}
					]
					// no slice.events, no group events: hasVisualNovel is false for this group
				}
			]
		}
	]
};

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
	check(after.json.version.id === before.json.version.id && JSON.stringify(after.json.content) === JSON.stringify(before.json.content), `restored ${KEY}`);
	created.length = 0;
}
const content = structuredClone(before.json.content);
if (!content.scenes.some((s) => s.id === probeScene.id)) content.scenes.push(probeScene);
const saved = await api('PUT', `/entities/${KEY}`, { content, base: before.json.version.id, message: NOTE });
check(saved.status === 200, 'the item-only draft saved (validation accepts items on a group with no script)', JSON.stringify(saved.json?.problems ?? saved.json).slice(0, 400));
if (saved.status !== 200) process.exit(1);
created.push(saved.json.version.id);

const CHROME = process.env.CHROME || ['C:/Program Files/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', '/usr/bin/google-chrome'].find((p) => existsSync(p));
const port = 9800 + Math.floor(Math.random() * 150);
const profile = mkdtempSync(join(tmpdir(), 'item-only-'));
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
ws.addEventListener('message', (e) => {
	const m = JSON.parse(e.data);
	if (m.id && pending.has(m.id)) return pending.get(m.id)(m), pending.delete(m.id);
	if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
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
const STATE = `(() => {
	const g = document.querySelector('[data-group-id="t1274"]');
	const msg = document.querySelector('.vn-message.visible');
	return {
		dialogs: g ? [...g.querySelectorAll('.dialog')].map((d) => ({ text: d.textContent.trim(), visible: !d.closest('[hidden]') && getComputedStyle(d).visibility !== 'hidden' })) : [],
		items: g ? [...g.querySelectorAll('.slice-item.tappable')].map((i) => i.dataset.index) : [],
		// a visible message can belong to another group's script on the same page: attribute it
		message: msg ? { text: msg.querySelector('.text')?.innerText.trim() ?? null, group: msg.closest('[data-group-id]')?.dataset.groupId ?? 'page' } : null,
		choices: [...document.querySelectorAll('.vn-choice')].map((b) => ({ label: b.innerText.trim(), group: b.closest('[data-group-id]')?.dataset.groupId ?? 'page' })),
		blocking: document.documentElement.dataset.vnBlocking ?? null
	};
})()`;
const state = () => js(STATE);

try {
	await send('Runtime.enable');
	await send('Page.enable');
	await send('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 2, mobile: true });
	await send('Page.navigate', { url: `${VIEWER}/` });
	await until('document.readyState === "complete"');
	await js(`localStorage.setItem('scutoons_session', ${JSON.stringify(token)})`);
	await js(`localStorage.setItem('scutoons.draft-preview', '1')`);
	await send('Page.navigate', { url: `${VIEWER}/sandbox/chapter/8?label=t1274` });
	let s = await until(`(${STATE}).items.length === 2 ? (${STATE}) : null`, 30000);
	check(s && s.items.length === 2, 'the item-only group renders its placed item (tappable)', JSON.stringify(s));
	check(s && !s.dialogs.some((d) => d.text === 'LEAK-A' || d.text === 'LEAK-B') && s.dialogs.find((d) => d.text === 'VISIBLE-C')?.visible === true, 'hidden contract holds WITHOUT a group script: both referenced boxes are absent, the unreferenced one shows', JSON.stringify(s?.dialogs));
	const before0 = s;
	console.log(`   message overlay before the tap: ${JSON.stringify(s?.message)} — belongs to another group’s script, not this group (none mounted)`);
	// scroll blocking is the freeze marker, not motion: the item-only group never sets it (nothing of its own runs)
	check(s && !s.blocking, 'no scroll blocking around the item-only group (html[data-vn-blocking] never set by it)', JSON.stringify(s?.blocking));
	await js(`document.querySelector('[data-group-id="t1274"] .slice-item.tappable[data-index="0"]')?.click(), true`);
	await sleep(2500); // give any (hypothetical) run time to fire
	s = await state();
	check(s && s.dialogs.filter((d) => d.text === 'LEAK-A' && d.visible).length === 1 && !s.dialogs.some((d) => d.text === 'LEAK-B'), 'the item-only tap FIRES through the shared page-level vn context: showTextBox reveals box-a', JSON.stringify(s?.dialogs));
	check(s && !s.blocking && !(s.choices || []).some((c) => c.group === 't1274') && !(s.message && s.message.group === 't1274'), 'the tap mounts NO vn overlay of its own: no message/choices/blocking attributed to the item-only group', JSON.stringify({ message: s?.message, choices: s?.choices, blocking: s?.blocking }));
	await js(`document.querySelector('[data-group-id="t1274"] .slice-item.tappable[data-index="0"]')?.click()`, true);
	await sleep(250);
	s = await state();
	check(s.dialogs.filter((d) => d.text === 'LEAK-A' && d.visible).length === 1 && !s.dialogs.some((d) => d.text === 'LEAK-B'), 'repeated A tap retains exactly its own box', JSON.stringify(s?.dialogs));
	await send('Page.navigate', { url: `${VIEWER}/sandbox/chapter/8?label=t1274` });
	s = await until(`(${STATE}).items.length === 2 ? (${STATE}) : null`, 30000);
	check(s && !s.dialogs.some((d) => d.text === 'LEAK-A' || d.text === 'LEAK-B'), 'both referenced boxes are hidden on a fresh visit', JSON.stringify(s?.dialogs));
	await js(`document.querySelector('[data-group-id="t1274"] .slice-item.tappable[data-index="1"]')?.click()`, true);
	s = await until(`(${STATE}).dialogs.some((d) => d.text === 'LEAK-B' && d.visible) ? (${STATE}) : null`, 8000);
	check(s && s.dialogs.filter((d) => d.text === 'LEAK-B' && d.visible).length === 1 && !s.dialogs.some((d) => d.text === 'LEAK-A'), 'fresh B tap reveals only its own box', JSON.stringify(s?.dialogs));
	await js(`document.querySelector('[data-group-id="t1274"] .slice-item.tappable[data-index="1"]')?.click()`, true);
	await sleep(250);
	s = await state();
	check(s.dialogs.filter((d) => d.text === 'LEAK-B' && d.visible).length === 1 && !s.dialogs.some((d) => d.text === 'LEAK-A') && !s.blocking, 'repeated B tap retains its own box without blocking reading', JSON.stringify(s));
	check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
} catch (error) {
	check(false, 'the run', String(error?.stack ?? error));
} finally {
	await restore().catch((error) => check(false, 'restore', String(error)));
	cleanup();
}
const bad = results.filter((r) => !r).length;
console.log(bad ? `item-only-check: ${bad} failed` : `item-only-check: all ${results.length} passed`);
process.exit(bad || process.exitCode ? 1 : 0);
