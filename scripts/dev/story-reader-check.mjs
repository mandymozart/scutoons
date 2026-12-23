#!/usr/bin/env node
// #1111 unit 7 — the proof, live on the local stack: a chapter's slices are placed and ordered in Story and read
// the same in the reader. One chapter (default catpope 3, the seed's story scene 25): its draft gains the proof
// from-slices Story places (a from-scene through its camera, a from-still, a from-script with nothing to serve),
// saved through the API like the editor's Save and swept afterwards (creator-reader-check's restore pattern);
// then the reader (the viewer's draft preview) is read slice by slice in headless Chrome and compared with the
// page Story reads — the same rule the core's page()/from_picture pin (the shared vectors' `servedPage` case,
// pinned by deck-story and StoryScenesTest):
//   - the served form (GET /library/toons/<toon>/chapters/<n>?draft=1): per slice in reading order the resolved
//     picture (a from-slice shows the file of what it names, never its own poster), its size, no `from` when
//     resolved — the reading `servedPage` records;
//   - the rendered reader: the group's flow (.renderer--vertical / a strip), the slices in order
//     (`data-slice-index`), each slice's img src (the resolved file), the reserved box (data-w/data-h) and the
//     lettering (the slice's dialog boxes);
//   - a screenshot of the reader (READER_SHOTS=<dir>, the night picture).
// The stack must be up (npm run dev): the viewer :8000, the API :9000 on the lane's own database
// (SCUTOONS_DB_NAME), the cdn :8001; the sweep needs the MariaDB container (docker exec).
//   SCUTOONS_STORY_TOON / SCUTOONS_STORY_CHAPTER (default catpope 3), SCUTOONS_STORY_SCENE (default story-25),
//   SCUTOONS_STORY_WEBTOON (default scene-25), SCUTOONS_STORY_SHOT (default sb-25-1)
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { tempProfile } from './chrome-profile.mjs';
import { local } from './ports.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
async function openCompositionReader(snapshotFile, interactive, width = 1024, language) {
	const { createRequire } = await import('node:module');
	const { chromium } = createRequire(
		resolve(dirname(execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8' }).trim()), 'package.json')
	)('playwright-core');
	const { basename } = await import('node:path');
	const viewer = new URL(process.env.SCUTOONS_VIEWER ?? local('viewer'));
	if (!['localhost', '127.0.0.1'].includes(viewer.hostname)) throw new Error('The fixture reader needs the local viewer');
	const chrome =
		process.env.CHROME ||
		[
			'C:/Program Files/Google/Chrome/Application/chrome.exe',
			'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
			'/usr/bin/google-chrome'
		].find(existsSync);
	const saved = typeof snapshotFile === 'string' ? JSON.parse(readFileSync(snapshotFile, 'utf8')) : snapshotFile;
	const scene = saved.chapter.scenes.find((s) => s.id === saved.scene);
	const rep = structuredClone(scene.representations.find((r) => r.id === saved.representation));
	const locale = language ?? saved.locale;
	for (const slice of rep.slices)
		for (const dialog of slice.dialog ?? []) {
			if (typeof dialog.text === 'object' && !Array.isArray(dialog.text)) dialog.text = dialog.text[locale];
		}
	const chapter = {
		...saved.chapter,
		isPreview: true,
		number: 2,
		title: 'Cathedral',
		language: locale,
		description: '',
		author: '',
		thumbnail: '',
		scenes: [{ ...scene, title: 'Cathedral', representations: [rep], picks: [{ by: 'webtoon', rep: rep.id }] }]
	};
	const entry = { id: 'catpope', uri: 'catpope', title: 'Cat Pope', language: locale, status: 'published' };
	const chapterEntry = { number: 2, status: 'published', title: 'Cathedral', chapter };
	const season = { number: 1, title: 'Cat Pope', sequence: [chapterEntry] };
	const catalog = {
		version: 1,
		items: [{ id: 'catpope', name: { en: 'Cat Pope', de: 'Cat Pope' }, icon: 'full-catpope.webp', kind: 'object' }],
		slots: [],
		recipes: []
	};
	const browser = await chromium.launch({ executablePath: chrome, headless: !interactive, timeout: 25000 });
	try {
		const ctx = await browser.newContext({ locale: locale === 'de' ? 'de-DE' : 'en-US', serviceWorkers: 'block', viewport: { width, height: 860 }, hasTouch: width === 390 });
		const page = await ctx.newPage();
		const problems = [];
		const fixturePaths = new Set();
		page.on('console', (message) => {
			if (message.type() === 'error') problems.push(message.text().slice(0, 250));
		});
		page.on('response', (response) => {
			if (response.status() >= 400) problems.push(`${response.status()} ${new URL(response.url()).pathname}`);
		});
		page.on('pageerror', (e) => problems.push(e.message));
		await ctx.route('**/*', async (route) => {
			const url = new URL(route.request().url()),
				path = decodeURIComponent(url.pathname);
			const name = basename(path);
			const headers = {
				'access-control-allow-origin': viewer.origin,
				'access-control-allow-credentials': 'true',
				'access-control-allow-headers': route.request().headers()['access-control-request-headers'] ?? 'content-type',
				'access-control-allow-methods': 'GET, POST, OPTIONS'
			};
			if (route.request().method() === 'OPTIONS') return route.fulfill({ status: 204, headers });
			if (url.origin !== viewer.origin || path.startsWith('/api/')) fixturePaths.add(path);
			if (path.includes('/library/toons/catpope/chapters/2')) return route.fulfill({ json: chapter, headers });
			if (path.endsWith('/library/toons/catpope'))
				return route.fulfill({ json: { entry, toon: entry, seasons: [{ number: 1, season, chapters: [chapterEntry] }] }, headers });
			if (path.endsWith('/library/map')) return route.fulfill({ json: { width: 1, height: 1, layers: [], locations: [], routes: [] }, headers });
			if (path.endsWith('/cast')) return route.fulfill({ json: { cast: null, registry: null }, headers });
			if (path.endsWith('/library/toons')) return route.fulfill({ json: [entry], headers });
			if (/\/items\/?$/.test(path)) return route.fulfill({ json: catalog, headers });
			if (/^s1c2-slice-(38|39|40)\.webp$/.test(name) || name === 'full-catpope.webp') {
				return route.fulfill({
					path: join(ROOT, 'agents/research', name.startsWith('s1c2') ? 'strip-editor/img' : 'character-page/img', name),
					headers
				});
			}
			if (url.origin === viewer.origin && route.request().method() === 'GET' && !path.startsWith('/api/')) {
				return route.continue();
			}
			return route.fulfill({ json: [], headers });
		});
		await page.goto(new URL(`/${encodeURIComponent(locale)}/catpope/chapter/2?draft=1`, viewer).href, {
			waitUntil: 'domcontentloaded',
			timeout: 30000
		});
		const group = page.locator('[data-group-id="cathedral-page"]');
		const items = group.locator('[data-item="catpope"]');
		try {
			await (interactive ? group : items.nth(1)).waitFor({ state: 'attached', timeout: 40000 });
		} catch (error) {
			throw new Error(
				'Reader did not render the saved placements. ' +
					(await page.locator('body').innerText()).slice(0, 400) +
					' ' +
					problems.slice(-12).join(' / ') +
					'; fixture requests ' +
					[...fixturePaths].slice(0, 24).join(', '),
				{ cause: error }
			);
		}
		if (interactive) {
			await Promise.race([
				page.waitForEvent('close', { timeout: 300000 }).catch(() => {}),
				new Promise((resolve) => (process.stdin.readableEnded ? resolve() : process.stdin.once('end', resolve)))
			]);
		} else {
			const placed = rep.slices.flatMap((slice) => slice.items ?? []);
			if (placed.length !== 2 || new Set(placed.map((item) => item.id)).size !== 2 || placed.some((item) => item.item !== 'catpope')) {
				throw new Error(`Saved placements have inconsistent identities: ${JSON.stringify(placed)}`);
			}
			const rendered = await items.evaluateAll((elements) => elements.map((element) => ({
				item: element.dataset.item,
				x: Number.parseFloat(element.style.left),
				y: Number.parseFloat(element.style.top)
			})));
			if (rendered.length !== placed.length || rendered.some((item, index) =>
				item.item !== placed[index].item || Math.abs(item.x - placed[index].rect.x) > 0.001 || Math.abs(item.y - placed[index].rect.y) > 0.001)) {
				throw new Error(`Reader placement positions differ from saved revision ${saved.revision}: ${JSON.stringify(rendered)}`);
			}
			console.log(`Reader revision ${saved.revision}: both placed identities have matching catalog references and positions.`);
			if (typeof snapshotFile === 'string') {
				await items.first().scrollIntoViewIfNeeded({ timeout: 10000 });
				await page.screenshot({path: snapshotFile.replace(/\.json$/, '-reader.png'), timeout: 10000});
			}
			const expected = rep.slices.flatMap((slice) => slice.dialog ?? []).find((box) => box.id === 'line-1')?.text;
			if (!expected) throw new Error(`Missing ${locale} lettering in revision ${saved.revision}`);
			const line = group.locator('.dialog').filter({ hasText: expected });
			if (await line.count()) throw new Error('Linked line was visible before the tap');
			if (width === 390) {
				await items.first().scrollIntoViewIfNeeded({ timeout: 10000 });
				const target = await items.first().boundingBox({ timeout: 10000 });
				if (!target) throw new Error('Unlinked placement has no tap bounds');
				await page.touchscreen.tap(target.x + target.width / 2, target.y + target.height / 2);
			} else await items.first().dispatchEvent('click');
			if (await line.count()) throw new Error('Unlinked placement revealed the line');
			if (width === 390) await items.nth(1).tap({ timeout: 10000 });
			else await items.nth(1).dispatchEvent('click');
			await line.waitFor({ state: 'visible', timeout: 10000 });
			if ((await line.count()) !== 1) throw new Error('Reader revealed the line more than once');
			const slice = rep.slices.findIndex((slice) => slice.dialog?.some((box) => box.id === 'line-1'));
			const box = rep.slices[slice].dialog.find((box) => box.id === 'line-1');
			const position = await line.evaluate((el) => ({ slice: Number(el.closest('[data-slice-index]')?.getAttribute('data-slice-index')), x: Number.parseFloat(el.style.left), y: Number.parseFloat(el.style.top) }));
			if (position.slice !== slice || Math.abs(position.x - box.rect.x) > 0.001 || Math.abs(position.y - box.rect.y) > 0.001) throw new Error(`Moved lettering position differs: ${JSON.stringify(position)} vs ${JSON.stringify(box.rect)}`);
			console.log(`Reader moved line: slice ${position.slice}, x ${position.x}%, y ${position.y}%.`);
			if (width === 390) await items.nth(1).tap({ timeout: 10000 });
			else await items.nth(1).dispatchEvent('click');
			if ((await line.count()) !== 1) throw new Error('Repeated tap duplicated the line');
			if (width === 390 && typeof snapshotFile === 'string') {
				await line.scrollIntoViewIfNeeded({ timeout: 10000 });
				await page.screenshot({ path: snapshotFile.replace(/\.json$/, `-${locale}-revealed.png`), timeout: 10000 });
			}
			console.log(`Reader revision ${saved.revision}, ${locale}: unlinked tap kept the box hidden, linked tap revealed it once.`);
		}
	} finally {
		await browser.close();
	}
}

if (process.argv[2] === '--fixture-preview') {
	if (process.argv[3]) {
		await openCompositionReader(process.argv[3], false);
		process.exit(0);
	}
	const { createInterface } = await import('node:readline');
	const input = createInterface({ input: process.stdin });
	const snapshot = await new Promise((resolve) => input.once('line', resolve));
	await openCompositionReader(JSON.parse(snapshot), true);
	input.close();
	process.exit(0);
}
if (process.argv[2] === '--lettering-latency') {
	const [editor, output] = process.argv.slice(3);
	if (!editor || !output) throw new Error('Expected --lettering-latency EDITOR OUTPUT_DIRECTORY');
	const { mkdirSync } = await import('node:fs');
	mkdirSync(output, { recursive: true });
	const chapter = JSON.parse(readFileSync(resolve(ROOT, 'server/tests/fixtures/content/catpope/_/chapter1.json'), 'utf8'));
	const fixture = {
		toons: [{ id: 'catpope', title: { en: 'Cat Pope' } }],
		details: { catpope: { entry: { sourceLanguage: 'en', languages: ['en', 'de'] }, seasons: [{ number: 1, chapters: [{ number: 1 }] }] } },
		chapters: { 'chapter:catpope:1': chapter }
	};
	const input = join(output, 'lettering-fixture.json');
	writeFileSync(input, JSON.stringify(fixture));
	execFileSync(editor, ['--empty', 'story', '--api', 'http://127.0.0.1:1/api', '--story-fixture', input,
		'--size', '1440,860', '--theme', 'night', '--gesture', 'story,lettering-latency', '--frames', '105',
		'--screenshot', join(output, 'lettering-latency.png')], { stdio: 'inherit', timeout: 120000, env: { ...process.env, DECK_LATENCY: '1' } });
	process.exit(0);
}
if (process.argv[2] === '--composition') {
	const [editor, output] = process.argv.slice(3);
	if (!editor || !output) throw new Error('Expected --composition EDITOR OUTPUT_DIRECTORY');
	const { mkdirSync } = await import('node:fs');
	mkdirSync(output, { recursive: true });
	const study = resolve(ROOT, 'agents/research');
	const art = ['s1c2-slice-38.webp', 's1c2-slice-39.webp', 's1c2-slice-40.webp'];
	const portrait = 'full-catpope.webp';
	const pictures = {};
	for (const file of [...art, portrait]) {
		const isPortrait = file === portrait;
		const path = resolve(study, isPortrait ? 'character-page/img' : 'strip-editor/img', file);
		const width = isPortrait ? 96 : 312;
		const height = isPortrait ? 192 : 500;
		const pixels = execFileSync(
			'ffmpeg',
			['-loglevel', 'error', '-i', path, '-vf', `scale=${width}:${height}`, '-frames:v', '1', '-f', 'rawvideo', '-pix_fmt', 'rgba', 'pipe:1'],
			{ timeout: 20000, maxBuffer: width * height * 4 + 4096 }
		);
		pictures[file] = { width, height, rgba: [...pixels] };
	}
	const box = (id, x, de) => ({
		id,
		rect: { x, y: 24, width: 35, height: 8 },
		text: { en: 'No sound.', de },
		frame: true,
		variant: 'caption',
		size: 4
	});
	const slices = art.map((image) => ({ image, width: 390, height: 625 }));
	slices[1].dialog = [box('dialog-a', 8, 'Kein Laut.'), box('dialog-b', 52, 'Still.')];
	const rep = { kind: 'webtoon', id: 'cathedral-page', slices };
	const cue = { kind: 'webtoon', id: 'cathedral-cue', slices: [], events: [{ id: 'group-start', type: 'label', params: { name: 'start' } }] };
	const fixture = {
		toons: [{ id: 'catpope', title: { en: 'Cat Pope' } }],
		details: {
			catpope: {
				toon: { language: 'en' },
				entry: { sourceLanguage: 'en', languages: ['en', 'de'] },
				seasons: [{ number: 1, chapters: [{ number: 2 }] }]
			}
		},
		chapters: {
			'chapter:catpope:2': { number: 2, scenes: [{ id: 'cathedral', title: { en: 'Cathedral' }, canon: rep.id, representations: [rep, cue] }] }
		},
		composition: { scene: 'cathedral', representation: rep.id, library: { catpope: portrait } },
		pagePictures: pictures
	};
	const input = join(output, 'cathedral.json');
	writeFileSync(input, JSON.stringify(fixture));
	for (const width of [1440, 744]) {
		const screenshot = join(output, `story-${width}.png`);
		execFileSync(
			editor,
			[
				'--empty',
				'story',
				'--api',
				'http://127.0.0.1:1/api',
				'--story-fixture',
				input,
				'--size',
				`${width},860`,
				'--theme',
				'night',
				'--gesture',
				'story,composition',
				'--frames',
				'135',
				'--screenshot',
				screenshot
			],
			{ stdio: 'inherit', timeout: 120000 }
		);
		const png = readFileSync(screenshot);
		if (png.readUInt32BE(16) !== width || png.readUInt32BE(20) !== 860) throw new Error(`Unexpected capture dimensions for ${screenshot}`);
	}
	for (const width of [1440, 744]) {
		await openCompositionReader(join(output, `story-${width}.json`), false, width);
		const first = JSON.parse(readFileSync(join(output, `story-${width}.first.json`), 'utf8'));
		const revised = JSON.parse(readFileSync(join(output, `story-${width}.revised.json`), 'utf8'));
		const expected = structuredClone(first.chapter);
		const box = expected.scenes.find((scene) => scene.id === first.scene).representations.find((rep) => rep.id === first.representation).slices.flatMap((slice) => slice.dialog ?? []).find((box) => box.id === 'line-1');
		if (box.text.en !== 'One step.' || box.text.de !== 'Ein Schritt.') throw new Error('Unexpected original lettering');
		box.text.de = 'Noch ein Schritt.';
		if (JSON.stringify(expected) !== JSON.stringify(revised.chapter) || revised.revision <= first.revision) throw new Error('Revision changed more than the chosen German wording');
		console.log(`Scripted rehearsal: revision ${first.revision} to ${revised.revision}, line-1 text.de: Ein Schritt. => Noch ein Schritt.`);
		for (const phase of ['first', 'revised']) for (const locale of ['de', 'en']) await openCompositionReader(join(output, `story-${width}.${phase}.json`), false, 390, locale);
	}
	process.exit(0);
}
const VIEWER = (process.env.SCUTOONS_VIEWER ?? local('viewer')).replace(/\/$/, '');
const API = (process.env.SCUTOONS_API ?? local('api', '/api')).replace(/\/$/, '');
for (const url of [VIEWER, API]) {
	if (!['localhost', '127.0.0.1'].includes(new URL(url).hostname)) {
		console.error(`story-reader-check: refusing ${url} – local dev stack only`);
		process.exit(2);
	}
}
const TOON = process.env.SCUTOONS_STORY_TOON ?? 'catpope';
const CHAPTER = Number(process.env.SCUTOONS_STORY_CHAPTER ?? 3);
const SCENE = process.env.SCUTOONS_STORY_SCENE ?? 'story-25';
const WEBTOON = process.env.SCUTOONS_STORY_WEBTOON ?? 'scene-25';
const SHOT = process.env.SCUTOONS_STORY_SHOT ?? 'sb-25-1';
/** the files the proof slices name: the from-scene's shot still, the still's file, the slice's own poster (index by use) */
const FILES = { shotAsset: 's1/c3/v2/s1c3-slice-01.webp', still: 's1/c3/v2/s1c3-slice-07.webp' };
const { token } = JSON.parse(readFileSync(resolve(ROOT, 'logs/dev/test-user.json'), 'utf8'));
const DB = process.env.SCUTOONS_DB_NAME ?? 'scutoons';
const CONTAINER = process.env.SCUTOONS_DB_CONTAINER ?? 'scutoons-mariadb-1';
const KEY = `chapter:${TOON}:${CHAPTER}`;
const NOTE = 'story-reader-proof (removed again)';
const SHOTS = process.env.READER_SHOTS;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (ok, what, detail = '') => (results.push(!!ok), console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${!ok && detail ? `  — ${detail}` : ''}`));

// ── API ──
async function api(method, path, body) {
	const res = await fetch(`${API}${path}`, {
		method,
		headers: { Authorization: `Bearer ${token}`, ...(body ? { 'Content-Type': 'application/json' } : {}) },
		...(body ? { body: JSON.stringify(body) } : {})
	});
	const json = await res.json().catch(() => null);
	if (!res.ok) throw new Error(`${method} ${path}: ${res.status} ${JSON.stringify(json)}`);
	return json;
}
const sql = (query) =>
	execFileSync('docker', ['exec', '-i', CONTAINER, 'sh', '-c', `mariadb -uroot -p"$MARIADB_ROOT_PASSWORD" -N -r ${DB}`], { input: query }).toString().trim();
const quote = (s) => `'${String(s).replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`;
const sweep = () => {
	const ids = sql(`SELECT id FROM entity_versions WHERE entity_key = ${quote(KEY)} AND message = ${quote(NOTE)}`).split('\n').filter(Boolean).map(Number);
	if (ids.length) sql(`DELETE FROM entity_versions WHERE id IN (${ids.join(',')})`);
	return ids.length;
};

/** the from-resolution as the core reads it (deck-story `StoryScene::from_picture`, the shared vectors' rule):
 *  a still/sketch rep shows its `image:` file, a scene through `from.camera` the still of the first shot holding
 *  that camera (its `asset` slot); anything else names nothing with a file to serve. */
const fromPicture = (scene, slice) => {
	const from = slice?.from;
	if (!from?.rep) return null;
	const rep = scene.representations.find((r) => r.id === from.rep);
	const file = (reference) => (reference?.startsWith('image:') && reference.slice('image:'.length)) || null;
	if (!rep) return null;
	if (rep.kind === 'still' || rep.kind === 'sketch') return file(rep.ref);
	if (rep.kind === 'scene' && from.camera) {
		const shot = (scene.shots ?? []).find((s) => s.camera === from.camera);
		return shot ? file(shot.asset) : null;
	}
	return null;
};

let restoreNeeded = false;
let before = null;
const proof = [];
try {
	// ── the proof draft: the chapter's slices placed as Story places them (its own picture, the from-slices) ──
	before = await api('GET', `/entities/${KEY}?draft=1&wrap=1`);
	const draft = structuredClone(before.content);
	const scene = draft.scenes.find((s) => s.id === SCENE);
	if (!scene) throw new Error(`${SCENE} is not a story scene of ${TOON} ch${CHAPTER}`);
	const webtoon = scene.representations.find((r) => r.kind === 'webtoon' && r.id === WEBTOON);
	const shot = (scene.shots ?? []).find((s) => s.id === SHOT);
	if (!webtoon || !shot) throw new Error(`no webtoon scene ${WEBTOON} or shot ${SHOT} in ${SCENE}`);
	// the shot's still (what a from-scene through its camera shows) and a still the slice can name
	if (!shot.asset) shot.asset = `image:${FILES.shotAsset}`;
	if (!scene.representations.some((r) => r.id === 'story-25-still'))
		scene.representations.push({ kind: 'still', id: 'story-25-still', ref: `image:${FILES.still}` });
	// the from-slices: keep their own poster (the proof shows the reader serves the resolved file, not it)
	const froms = [
		{ at: 1, from: { rep: scene.canon, camera: SHOT } },
		{ at: 4, from: { rep: 'story-25-still' } },
		{ at: webtoon.slices.length - 3, from: { rep: `${SCENE}-script` } }
	];
	for (const { at, from } of froms) {
		if (!webtoon.slices[at]?.image) throw new Error(`slice ${at + 1} of ${WEBTOON} has no poster to keep`);
		webtoon.slices[at].from = from;
	}
	const saved = await api('PUT', `/entities/${KEY}`, { content: draft, base: before.version.id, message: NOTE });
	restoreNeeded = true;
	check(saved?.version?.id > before.version.id, `the proof draft saved (v${before.version.id} → v${saved.version.id}), swept after the run`);

	// ── the Story reading of the page (what the Page panel's cells show; page() per slice) ──
	const flow = webtoon.renderer?.type === 'horizontal' ? 'horizontal' : 'vertical';
	const page = webtoon.slices.map((slice, index) => {
		const shown = fromPicture(scene, slice) ?? slice.image ?? null;
		return { index, shown, own: slice.image ?? null, width: slice.width, height: slice.height, dialogs: (slice.dialog ?? []).length, from: slice.from ?? null };
	});
	for (const { at } of froms) {
		check(!page[at].from || page[at].shown !== page[at].own || fromPicture(scene, webtoon.slices[at]) === null,
			`slice ${at + 1} of ${WEBTOON}: a from-slice shows what it names (${page[at].shown}), not its own poster (${page[at].own})`,
			JSON.stringify(page[at]));
	}

	// ── the served form: the reader is served the same reading (forReader, the `servedPage` vectors' rule) ──
	const served = await (await fetch(`${API.replace(/\/api$/, '')}/api/library/toons/${TOON}/chapters/${CHAPTER}?draft=1`, { headers: { Authorization: `Bearer ${token}` } })).json();
	const servedScene = served.scenes.find((s) => s.id === SCENE);
	const servedWebtoon = (servedScene?.representations ?? []).find((r) => r.id === WEBTOON);
	check(!!servedWebtoon, `the served chapter holds the webtoon scene ${WEBTOON} of ${SCENE}`);
	const servedFlow = servedWebtoon.renderer?.type === 'horizontal' ? 'horizontal' : 'vertical';
	check(servedFlow === flow, `the served flow is the flow Story reads (${servedFlow})`);
	check((servedWebtoon.slices ?? []).length === page.length, `the served page carries all ${page.length} slices in order`);
	page.forEach((want, i) => {
		const slice = servedWebtoon.slices?.[i] ?? {};
		check(slice.image === want.shown, `served slice ${i + 1} shows ${want.shown} (resolved, never the reader's own decoding)`, JSON.stringify(slice));
		check((slice.width ?? null) === (want.width ?? null) && (slice.height ?? null) === (want.height ?? null), `served slice ${i + 1} keeps its box (${want.width}×${want.height})`);
		if (want.from && fromPicture(scene, webtoon.slices[i]) !== null) check(!('from' in slice), `served slice ${i + 1} carries no from (the server resolved it)`);
		if (want.from && fromPicture(scene, webtoon.slices[i]) === null) check('from' in slice, `served slice ${i + 1} keeps its inert from (nothing to serve)`);
	});

	// ── the rendered reader in headless Chrome ──
	const CHROME = process.env.CHROME || ['C:/Program Files/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', '/usr/bin/google-chrome'].find((p) => existsSync(p));
	const port = 9750 + Math.floor(Math.random() * 150);
	const profile = tempProfile('story-reader-'); // removed on exit (chrome-profile.mjs)
	const chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, '--no-first-run', '--disable-extensions', '--window-size=1440,1000', 'about:blank'], { stdio: 'ignore' });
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
	});
	const send = (method, params = {}) => new Promise((r) => { const i = ++seq; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
	async function js(expression) {
		const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
		if (r.result?.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails.text);
		if (r.error) throw new Error(r.error.message);
		return r.result?.result?.value;
	}
	async function until(expression, ms = 20000) {
		const end = Date.now() + ms;
		while (Date.now() < end) {
			const v = await js(expression).catch(() => null);
			if (v) return v;
			await sleep(150);
		}
		return null;
	}
	const snap = (name) => send('Page.captureScreenshot', { format: 'png' }).then((r) => writeFileSync(join(SHOTS, name), Buffer.from(r.result.data, 'base64')));

	await send('Runtime.enable');
	await send('Page.enable');
	await send('Emulation.setDeviceMetricsOverride', { width: 1440, height: 1000, deviceScaleFactor: 1, mobile: false });
	await js(`location.href = ${JSON.stringify(VIEWER)}, true`);
	await until('document.readyState === "complete"');
	await js(`localStorage.clear(); localStorage.setItem('scutoons_session', ${JSON.stringify(token)}); localStorage.setItem('scutoons.draft-preview', '1'); true`);
	await js(`location.href = ${JSON.stringify(`${VIEWER}/${TOON}/chapter/${CHAPTER}?draft=1`)}, true`);
	let ready = await until(`document.querySelectorAll('[data-group-id="${WEBTOON}"] [data-slice-index]').length >= ${page.length} ? true : null`, 60000);
	if (!ready) {
		// a cold dev page (the whole chapter compiles and loads on first visit) gets one reload before it fails
		await js('location.reload(), true').catch(() => null);
		ready = await until(`document.querySelectorAll('[data-group-id="${WEBTOON}"] [data-slice-index]').length >= ${page.length} ? true : null`, 60000);
	}
	check(!!ready, `the reader opens ${TOON} ch${CHAPTER} in the draft preview and shows ${WEBTOON}`,
		ready ? '' : String(await js('document.body?.innerText?.slice(0, 200) ?? "no page"').catch(() => 'no page')));

	// the rendered page: flow, order, src, box, lettering — slice by slice, the reading Story places
	// (the img src carries the reader's quality variant of the served file, `<file>.2x.webp`; the flow's
	// `data-group-id` sits on the renderer element itself)
	const group = await js(`(() => { const g = document.querySelector('[data-group-id="${WEBTOON}"]'); if (!g) return null; return { vertical: !!(g.matches('.renderer--vertical') || g.querySelector('.renderer--vertical')), strip: !!(g.matches('.strip') || g.querySelector('.strip')), slices: [...g.querySelectorAll('[data-slice-index]')].map((el) => ({ index: Number(el.dataset.sliceIndex), src: el.querySelector('img')?.getAttribute('src') ?? null, w: Number(el.dataset.w), h: Number(el.dataset.h), dialogs: el.querySelectorAll('.dialog').length })), firstText: g.querySelector('.dialog')?.textContent?.trim() ?? null }; })()`);
	check(!!group && (flow === 'vertical' ? group.vertical : group.strip), `the reader renders ${WEBTOON} in its flow (${flow})`, JSON.stringify(group?.slices?.length));
	check((group?.slices?.length ?? 0) === page.length, `the reader renders all ${page.length} slices of ${WEBTOON}`, `${group?.slices?.length}`);
	if (group) page.forEach((want, i) => {
		const got = group.slices.find((s) => s.index === i);
		check(!!got, `slice ${i + 1} reads at its place (data-slice-index ${i})`, JSON.stringify(got));
		if (!got) return;
		if (want.shown) {
			// the src may carry the reader's quality variant of the same served file (`.2x`/`.3x` before the extension)
			const served = (got.src ?? '').replace(/%\d+x(?=\.webp$)/, '').replace(/\.\d+x(?=\.webp$)/, '');
			check(decodeURIComponent(served).endsWith(`/${TOON}/${want.shown}`), `slice ${i + 1}'s img is the served file ${want.shown}${want.own && want.own !== want.shown ? ' (not its own poster ' + want.own + ')' : ''}`, got.src);
		} else check(got.src === null, `slice ${i + 1} has no picture to show`, got.src);
		check(got.w === want.width && got.h === want.height, `slice ${i + 1} reserves its box (${want.width}×${want.height})`, `${got.w}×${got.h}`);
		check(got.dialogs === want.dialogs, `slice ${i + 1} draws its lettering (${want.dialogs} text box${want.dialogs === 1 ? '' : 'es'})`, `${got.dialogs}`);
	});
	const sample = page.find((want, i) => want.dialogs > 0 && webtoon.slices[i].dialog?.[0]?.text);
	if (sample && group) {
		// the reader resolves the lettering for its locale: the text is one of the slice's translations
		const said = (group.firstText ?? '').replace(/\s+/g, ' ').trim();
		const texts = Object.values(webtoon.slices[page.indexOf(sample)].dialog[0].text).map((t) => String(t).replace(/\s+/g, ' ').trim());
		check(texts.includes(said), `the first lettering reads the slice's text ("${said.slice(0, 40)}…")`, JSON.stringify(texts));
	}

	if (SHOTS) {
		// the picture shows the chapter's slices: bring the group into the viewport (the chapter's earlier scenes
		// may sit above it) and let its pictures load
		await js(`document.querySelector('[data-group-id="${WEBTOON}"]')?.scrollIntoView({ block: 'start' }), true`).catch(() => null);
		await until(`document.querySelectorAll('[data-group-id="${WEBTOON}"] img').length >= ${Math.max(1, page.filter((p) => p.shown).length - 2)}`, 15000);
		// reading the chapter can open the map overlay over the slices (a place unlocked by the story's events,
		// map-reveal.ts): a picture taken under the open overlay proves nothing about them — close it (the ✕ ends
		// a reveal at once) and keep it closed until the shot; a queued reveal may open it again
		const overlayHidden = `(() => { const o = document.querySelector('[data-testid="map-overlay"]'); return !o || !o.classList.contains('visible') ? true : null; })()`;
		const closeOverlay = async () => {
			for (let i = 0; i < 10 && !(await js(overlayHidden).catch(() => null)); i++) {
				await js(`document.querySelector('[data-testid="map-close"]')?.click()`, true).catch(() => null);
				await until(overlayHidden, 8000);
				await sleep(300);
			}
			return !!(await js(overlayHidden).catch(() => null));
		};
		check(await closeOverlay(), 'the night picture shows the slices: no map overlay open over the reader');
		await sleep(1200);
		check(await closeOverlay(), 'the overlay stays closed until the shot is taken');
		await snap(`u7-reader-${TOON}-ch${CHAPTER}.png`);
		console.log(`     shot u7-reader-${TOON}-ch${CHAPTER}.png`);
	}
	if (errors.length) check(false, `page errors: ${errors.length}`, errors.slice(0, 3).join(' | '));
	ws.close();
	chrome.kill();
} catch (e) {
	check(false, 'run', e?.stack ?? String(e));
} finally {
	if (restoreNeeded) {
		const removed = sweep();
		const after = await api('GET', `/entities/${KEY}?draft=1&wrap=1`).catch(() => null);
		check(removed >= 1 && after?.version?.id === before?.version?.id, `restored ${KEY}: ${removed} proof draft version(s) removed, newest v${after?.version?.id} (was v${before?.version?.id})`);
	}
}
const passed = results.filter(Boolean).length;
console.log(`\n${passed}/${results.length} passed`);
process.exit(passed === results.length ? 0 : 1);
