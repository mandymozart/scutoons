#!/usr/bin/env node
// The camera face check (#1215 U13): the live deck's own Start tap starts the classic tracker worker, and the dev fake's
// face frames turn the knob a camera mapping names. Headless Chromium with a fake camera device: no camera hardware and
// no model download (the worker's `__scutoonsFakeFace` is set through Playwright's `worker.evaluate` – the only way to
// reach a worker's global, U5's finding; a page global cannot).
// What it proves: `viewer/src/lib/live-deck-controls.svelte.ts` passes `options.tracker: cameraTracker(...)` at the Start
// tap; the page creates `deck-camera.worker.ts` as a classic worker (no `type: 'module'`); a stored `camera jaw.open`
// mapping survives the deck's rig playing (the controls read the deck's text again when its knobs come, U13); one fake
// jawOpen frame at 0.25 and one at 0.75 of the mapped knob's range come back through the worker's sample, the camera
// gate's deck-core fold and the controls' `Hands.camera` to the knob; the panel names no camera failure.
// What it cannot prove: the real MediaPipe model and its wasm, a real face or camera, the sound, or the tracker's real rate.
// The page must be a development build of the viewer, served on :8000 (`cd viewer && NODE_ENV=development npx vite build`,
// then `npx vite preview`): Vite's dev server serves every worker as an ES module, and this worker must be classic in the
// build (tasks-vision's wasm loader installs `ModuleFactory` through `importScripts`); `import.meta.env.DEV` stays true in
// that build, which is how the fake is wired. Without the build's `@mediapipe/tasks-vision` installed the build cannot
// resolve the worker's dynamic import – then this check cannot run (the package is a U5 dependency, `npm install` per worktree).
//   node scripts/check-camera-face.mjs [--viewer=http://localhost:8000] [--character=catpope] [--path=voice_voice.gain]
//        [--timeout=60000]      (a guest deck, the core rig plays: no API needed)
// U14: the knob's path is the rig's flattened one – `<track>_<node>.<port>` (`deck/space/src/rig/flatten.rs` `prefixed`),
// e.g. the catpope core rig's `voice` track carries its `voice` node, so `voice.gain` is the deck's `voice_voice.gain`;
// a mapping the panel cannot bind to a current knob is refused, so the stored line names that path. The panel also starts
// folded and its knobs exist only in the open fold, so the check opens it first (`aria-controls="deck-controls"`).
import { chromium } from 'playwright-core';
import { local as devUrl } from './dev/ports.mjs';

const opt = Object.fromEntries(process.argv.slice(2).filter((a) => a.startsWith('--')).map((a) => { const [k, ...v] = a.slice(2).split('='); return [k, v.length ? v.join('=') : true]; }));
const VIEWER = String(opt.viewer || devUrl('viewer')).replace(/\/$/, '');
if (!/^https?:\/\/(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$/.test(VIEWER)) { console.error('camera-face-check: local viewer only'); process.exit(2); }
const CHARACTER = String(opt.character || 'catpope');
const PATH = String(opt.path || 'voice_voice.gain');
const TIMEOUT = Number(opt.timeout || 60000);
const MAPPING_KEY = `scutoons.live-deck.midi.${CHARACTER}`;
const MAPPING = `camera jaw.open ${PATH}\n`;
/** the fake's two levels: jawOpen at a quarter and at three quarters of the mapped knob's range */
const LEVELS = [0.25, 0.75];
const TOLERANCE = 0.01;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (name, ok, detail = '') => { results.push(!!ok); console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${!ok && detail ? `  — ${detail}` : ''}`); };

try {
	await fetch(`${VIEWER}/live/deck`, { signal: AbortSignal.timeout(5000) });
} catch {
	console.error(`camera-face-check: no viewer at ${VIEWER} (run \`npm run dev:viewer\`)`);
	process.exit(2);
}

const browser = await chromium.launch({
	headless: true,
	args: ['--use-fake-ui-for-media-stream', '--use-fake-device-for-media-stream', '--autoplay-policy=no-user-gesture-required', '--enable-unsafe-swiftshader', '--disable-background-networking']
});
try {
	const context = await browser.newContext({ viewport: { width: 1100, height: 800 }, permissions: ['camera'] });
	await context.addInitScript(([key, text]) => { try { localStorage.setItem(key, text); } catch { /* private mode */ } }, [MAPPING_KEY, MAPPING]);
	const page = await context.newPage();
	const errors = [];
	page.on('pageerror', (e) => errors.push(e.message));
	page.on('console', (msg) => { if (msg.type() === 'error') errors.push(`${msg.text()} ${msg.location()?.url ?? ''}`); });

	// the deck, a guest with the character's core rig: the mapped knob is on the panel before the Start tap
	await page.goto(`${VIEWER}/live/deck?character=${CHARACTER}&rig=1`, { waitUntil: 'domcontentloaded' });
	// U14: the panel starts folded (`deck-panel.svelte`: `let open = $state(false)`) and its knobs exist only in the open
	// fold – the fold's own button (`aria-controls="deck-controls"`) is how a person opens them, so the check does that first
	await page.locator('button[aria-controls="deck-controls"]').click();
	const knob = page.getByTestId(`deck-knob-${PATH}`);
	try {
		await knob.waitFor({ state: 'visible', timeout: TIMEOUT });
	} catch {
		console.error('camera-face-check: the deck never showed the rig\'s knob (the page did not hydrate or the rig did not play)');
		console.error(errors.slice(0, 5).join('\n'));
		throw new Error('no knob');
	}
	const range = await knob.evaluate((el) => ({ min: Number(el.getAttribute('aria-valuemin')), max: Number(el.getAttribute('aria-valuemax')) }));
	const expect = LEVELS.map((level) => range.min + level * (range.max - range.min));
	check(`the deck loaded the rig's knob ${PATH} (range ${range.min}…${range.max})`, Number.isFinite(range.min) && Number.isFinite(range.max) && range.max > range.min, JSON.stringify(range));
	const loaded = await page.evaluate((key) => localStorage.getItem(key), MAPPING_KEY);
	check('the camera mapping is the deck\'s loaded text', (loaded ?? '').trim() === MAPPING.trim(), JSON.stringify(loaded));
	const shown = await knob.evaluate((el) => el.textContent ?? '');
	check('the mapping is live on the knob (the panel names `camera jaw.open`)', shown.includes('camera jaw.open'), shown);

	// every value the knob's aria-valuenow takes after the tap
	await knob.evaluate((el) => {
		window.__cameraFace = { values: [] };
		const read = () => {
			const value = Number(el.getAttribute('aria-valuenow'));
			if (Number.isFinite(value)) window.__cameraFace.values.push(value);
		};
		read();
		new MutationObserver(read).observe(el, { attributes: true, attributeFilter: ['aria-valuenow'] });
	});

	// the Start tap is the camera's one prompt; the worker it makes is the tracker's
	const workerWanted = page.waitForEvent('worker', { predicate: (w) => w.url().includes('deck-camera.worker'), timeout: TIMEOUT });
	await page.getByTestId('deck-start').click();
	let worker = null;
	try {
		worker = await workerWanted;
	} catch {
		/* named below */
	}
	check('the Start tap made the deck-camera worker', worker !== null, errors.slice(-3).join(' · '));
	if (!worker) throw new Error('no tracker worker');
	const url = worker.url();
	check('the worker is the page\'s built script (not a dev `?worker_file` module)', !url.includes('worker_file'), url);
	check('the panel names no camera failure', (await page.getByTestId('deck-camera').count()) === 0, await page.getByTestId('deck-camera').allTextContents().then((t) => t.join(' · ')));

	// the fake's two frames: jawOpen 0.25 then 0.75 in the model's order (index 25), one still head
	const frames = await worker.evaluate((levels) => {
		const frames = levels.map((jaw) => {
			const shapes = new Array(52).fill(0);
			shapes[25] = jaw;
			return { shapes, yaw: 0, pitch: 0, roll: 0 };
		});
		globalThis.__scutoonsFakeFace = frames;
		return frames.length;
	}, LEVELS);
	check('the worker took the fake face frames', frames === LEVELS.length, String(frames));

	// the knob reached the two levels, in order
	const reached = async () => await page.evaluate(() => window.__cameraFace?.values ?? []);
	let values = [];
	const deadline = Date.now() + TIMEOUT;
	while (Date.now() < deadline) {
		values = await reached();
		const low = values.findIndex((v) => Math.abs(v - expect[0]) <= TOLERANCE);
		const high = values.findIndex((v) => Math.abs(v - expect[1]) <= TOLERANCE);
		if (low >= 0 && high > low) break;
		await sleep(100);
	}
	const low = values.findIndex((v) => Math.abs(v - expect[0]) <= TOLERANCE);
	const high = values.findIndex((v) => Math.abs(v - expect[1]) <= TOLERANCE);
	check(`jawOpen 0.25 turned ${PATH} to ${expect[0].toFixed(3)}`, low >= 0, `saw ${values.slice(0, 8).map((v) => v.toFixed(3)).join(', ')}`);
	check(`jawOpen 0.75 then turned ${PATH} to ${expect[1].toFixed(3)} (after 0.25)`, high > low && low >= 0, `saw ${values.slice(0, 8).map((v) => v.toFixed(3)).join(', ')}`);
	// the camera's own path threw nothing: the API, the CDN and the relay are absent here, so other lines are expected
	const cameraErrors = errors.filter((e) => /camera|worker|face|tracker|mediapipe/i.test(e));
	check('nothing on the camera path threw', cameraErrors.length === 0, cameraErrors.join(' · '));

	const proof = { worker: url, knob: PATH, range, expected: expect, values: values.slice(0, 16), errors: errors.slice(0, 4) };
	console.log(JSON.stringify(proof, null, 1));
} finally {
	await browser.close();
}
const failed = results.filter((ok) => !ok).length;
console.log(failed ? `camera-face-check: ${failed} of ${results.length} failed` : `camera-face-check: ${results.length} ok`);
process.exitCode = failed ? 1 : 0;
