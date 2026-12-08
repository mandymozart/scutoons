#!/usr/bin/env node
// Smoke check of the creator's chapter page as it is since #1113 removed its slice editor (the page is the chapter's
// Meta / Audio panels; its old ?group=…&slice=… addresses open the scene in the deck's Story). Headless Chrome (own
// throw-away profile, CDP, no dependencies, like creator-cast-check) signed in as the local test user
// (agent@scutoons.test, `npm run dev:test-user`) on the running LOCAL dev stack (creator :10000, API :9000). Refuses any
// API / creator that is not on localhost – never production.
//
//   npm run check:creator-chapter      (SCUTOONS_CHAPTER_TOON / SCUTOONS_CHAPTER: another toon / chapter)
//   (another local stack, e.g. a worktree's side ports: SCUTOONS_API=http://localhost:19420/api
//    SCUTOONS_CREATOR=http://localhost:20420, like dev:test-user's SCUTOONS_API)
//
// Checks (catpope chapter 1, desktop 1440 × 900):
//   meta:     the chapter page loads signed in with its Meta panel (chapter number, status)
//   audio:    the page's Audio action shows the Audio panel (?section=audio); Meta brings the Meta panel back
//   redirect: an old slice address (?group=1&slice=2) leaves the chapter page without the query (#1113: it opens the
//             scene in the deck's Story)
//   no page errors
// The slice editor's checks (tree, tabs, add, layers, snap, undo, keys, slices, reorder, save, pieces, VN) went with
// the editor (#1113, #1125); the collage pieces are check:creator-collage's and check:creator-stage-tools'.
// Afterwards every entity the run changed is restored (content as before, published again if it was), also on failure.
// Refuses to run while the chapter has an unpublished draft (someone's work in progress is never touched).
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { local } from './ports.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const API = (process.env.SCUTOONS_API ?? local('api', '/api')).replace(/\/$/, '');
const CREATOR = (process.env.SCUTOONS_CREATOR ?? local('creator')).replace(/\/$/, '');
const TOON = process.env.SCUTOONS_CHAPTER_TOON ?? 'catpope';
const CHAPTER = Number(process.env.SCUTOONS_CHAPTER ?? 1);
/** the chapter's one language-neutral document (agents/NEUTRAL.md) */
const CHAPTER_KEYS = [`chapter:${TOON}:${CHAPTER}`];

const LOCAL_HOSTS = new Set(['localhost', '127.0.0.1', '[::1]', '::1']);
for (const url of [API, CREATOR]) {
	let host = '';
	try {
		host = new URL(url).hostname;
	} catch {}
	if (!LOCAL_HOSTS.has(host)) {
		console.error(`creator-chapter-check: refusing ${url} – local dev stack only`);
		process.exit(2);
	}
}

const results = [];
const check = (ok, label, detail = '') => {
	results.push(ok);
	console.log(`${ok ? 'ok  ' : 'FAIL'} ${label}${ok || !detail ? '' : `  — ${detail}`}`);
	return ok;
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ── session of the test user ─────────────────────────────────────────────────────────────────────────────
execFileSync(process.execPath, [resolve(ROOT, 'scripts/dev/test-user.mjs')], { stdio: ['ignore', 'ignore', 'inherit'] });
const token = JSON.parse(readFileSync(resolve(ROOT, 'logs/dev/test-user.json'), 'utf8')).token;

async function api(method, path, body) {
	const res = await fetch(API + path, {
		method,
		headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
		body: body === undefined ? undefined : JSON.stringify(body)
	});
	const json = await res.json().catch(() => null);
	if (!res.ok) throw new Error(`${method} ${path} → ${res.status} ${JSON.stringify(json)?.slice(0, 200)}`);
	return json;
}

// ── baseline: every stored entity of the toon + the platform-wide ones; the chapter without pending drafts ──────
async function index() {
	const out = {};
	for (const toon of [TOON, '']) for (const e of (await api('GET', `/entities?toon=${toon}`)).entities) out[e.key] = e;
	return out;
}
const before = await index();
for (const key of CHAPTER_KEYS) {
	const e = before[key];
	if (!e || e.published !== e.latest) {
		console.error(`creator-chapter-check: ${key} has an unpublished draft or none published; not touching it. Publish or restore it first.`);
		process.exit(2);
	}
}

/** every entity whose newest version changed during the run gets its old content back (published again if it was) */
async function restore() {
	const after = await index();
	for (const [key, e] of Object.entries(after)) {
		const old = before[key];
		if (old && old.latest === e.latest) continue;
		if (!old) {
			check(false, `restore ${key}`, 'created during the run – remove it by hand');
			continue;
		}
		const was = await api('GET', `/entities/${key}?version=${old.latest}&wrap=1`);
		const now = await api('GET', `/entities/${key}?draft=1&wrap=1`);
		let version = now.version.id;
		if (JSON.stringify(now.content) !== JSON.stringify(was.content)) {
			version = (await api('PUT', `/entities/${key}`, { content: was.content, base: now.version.id, message: 'creator-chapter-check: restore' })).version.id;
		}
		if (old.published === old.latest && now.published?.id !== version) await api('POST', `/entities/${key}/publish`, { version });
		const done = await api('GET', `/entities/${key}?draft=1&wrap=1`);
		check(
			JSON.stringify(done.content) === JSON.stringify(was.content) && (old.published !== old.latest || done.published?.id === done.version.id),
			`restored ${key} (content as before${old.published === old.latest ? ', published, no pending draft' : ''})`
		);
	}
}

// ── headless Chrome over CDP ──────────────────────────────────────────────────────────────────────────────
const CHROME =
	process.env.CHROME ||
	[
		'C:/Program Files/Google/Chrome/Application/chrome.exe',
		'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe',
		'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
		'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
		'/usr/bin/google-chrome'
	].find((p) => existsSync(p));
if (!CHROME) {
	console.error('creator-chapter-check: no Chrome/Edge found (set CHROME)');
	process.exit(2);
}
const port = 9800 + Math.floor(Math.random() * 150);
const profile = mkdtempSync(join(tmpdir(), 'creator-chapter-'));
const chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, '--no-first-run', '--no-default-browser-check', '--disable-extensions', '--window-size=1440,900', 'about:blank'], { stdio: 'ignore' });
process.on('exit', () => {
	try {
		chrome.kill();
	} catch {}
	try {
		rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
	} catch {}
});

let wsUrl;
for (let i = 0; i < 50 && !wsUrl; i++) {
	try {
		wsUrl = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === 'page')?.webSocketDebuggerUrl;
	} catch {}
	if (!wsUrl) await sleep(200);
}
if (!wsUrl) throw new Error('chrome did not start');
const ws = new WebSocket(wsUrl);
await new Promise((r) => ws.addEventListener('open', r));
let seq = 0;
const pending = new Map();
const writes = []; // non-GET API requests: { method, url, status }
const errors = [];
ws.addEventListener('message', (e) => {
	const msg = JSON.parse(e.data);
	if (msg.id && pending.has(msg.id)) {
		pending.get(msg.id)(msg);
		pending.delete(msg.id);
		return;
	}
	const p = msg.params;
	if (msg.method === 'Page.javascriptDialogOpening') send('Page.handleJavaScriptDialog', { accept: true });
	else if (msg.method === 'Runtime.exceptionThrown') errors.push(p.exceptionDetails.exception?.description ?? p.exceptionDetails.text);
	else if (msg.method === 'Network.requestWillBeSent' && p.request.url.startsWith(API) && !['GET', 'OPTIONS'].includes(p.request.method))
		writes.push({ id: p.requestId, method: p.request.method, url: p.request.url.slice(API.length), status: null });
	else if (msg.method === 'Network.responseReceived') {
		const w = writes.find((x) => x.id === p.requestId);
		if (w) w.status = p.response.status;
	}
});
const send = (method, params = {}) =>
	new Promise((r) => {
		const i = ++seq;
		pending.set(i, r);
		ws.send(JSON.stringify({ id: i, method, params }));
	});
async function js(expression) {
	const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
	if (r.result?.exceptionDetails) throw new Error(`${expression.slice(0, 80)}: ${r.result.exceptionDetails.exception?.description}`);
	return r.result?.result?.value;
}
async function until(expression, ms = 15000) {
	const end = Date.now() + ms;
	while (Date.now() < end) {
		if (await js(expression).catch(() => false)) return true;
		await sleep(150);
	}
	return false;
}
const q = (testid) => `document.querySelector('[data-testid="${testid}"]')`;

await send('Runtime.enable');
await send('Network.enable');
await send('Page.enable');

const PAGE = `${CREATOR}/${TOON}/chapter/${CHAPTER}`;
let failed = false;
try {
	await send('Page.navigate', { url: `${CREATOR}/` });
	await until('document.readyState === "complete"');
	await js(`localStorage.setItem('scutoons_session', ${JSON.stringify(token)})`);
	await send('Page.navigate', { url: PAGE });
	check(await until(`!!${q('meta-panel')} && !!${q('chapter-number')} && !!${q('chapter-status')}`, 30000), 'meta: the chapter page loads signed in as the test user (Meta panel, number, status)');

	// ── the page's Meta / Audio actions ──────────────────────────────────────────────────────────────────
	const action = (search) => `document.querySelector('[data-testid="page-actions"] a[href="/${TOON}/chapter/${CHAPTER}${search}"]')`;
	await js(`${action('?section=audio')}?.click(); true`);
	check(await until(`!!${q('audio-panel')} && !${q('meta-panel')} && location.search === '?section=audio'`), 'audio: the Audio action shows the Audio panel (?section=audio)', await js('location.search'));
	await js(`${action('')}?.click(); true`);
	check(await until(`!!${q('meta-panel')} && !${q('audio-panel')} && location.search === ''`), 'audio: the Meta action brings the Meta panel back and clears the URL', await js('location.search'));

	// ── an old slice address (#1113) ─────────────────────────────────────────────────────────────────────
	await send('Page.navigate', { url: `${PAGE}?group=1&slice=2` });
	check(
		await until(`!/[?&](group|slice)=/.test(location.search)`, 30000),
		'redirect: an old ?group=…&slice=… address leaves the chapter page without the query (the deck\'s Story opens the scene)',
		await js('location.href').catch(() => '')
	);
	check(errors.length === 0, 'no page errors', errors.join(' | '));
} catch (e) {
	failed = true;
	check(false, 'run', e?.stack ?? String(e));
} finally {
	await restore().catch((e) => check(false, 'restore', String(e)));
}
const bad = results.filter((r) => !r).length;
console.log(bad || failed ? `creator-chapter-check: ${bad} failed` : `creator-chapter-check: all ${results.length} passed`);
process.exit(bad || failed ? 1 : 0);
