/**
 * The way-B measurement page (agents/research/XR-WAY-B-TEST.md): one run of one mode per page load. Dev server only,
 * no reader route. It forwards the camera and the tracker to the deck and shows what the deck measured.
 */
import { loadXr8, makeImageTarget } from '../osct/engine/src/scene/xr8';
import { releaseCameraRequest, wrapCameraRequest } from '../osct/engine/src/utils/camera-request';
import { playCamera } from './camera.ts';
import { openDeck } from './deck.ts';
import { clear, keep, lines, results, type Result } from './results.ts';
import { track } from './tracker.ts';

const MODES = ['combined', 'deck', 'tracking'];
const ask = new URLSearchParams(location.search);
const mode = ask.get('mode') ?? MODES[0];
const byId = <T extends HTMLElement>(id: string): T => document.getElementById(id) as T;
const [state, start, phone] = [byId('state'), byId<HTMLButtonElement>('start'), byId<HTMLInputElement>('phone')];
const PHONE = 'scutoons-way-b-phone';

function show(): void {
	byId('results').textContent = results().map((r) => lines(r).join('\n')).reverse().join('\n\n');
}

function canvas(id: string): HTMLCanvasElement {
	const element = document.createElement('canvas');
	element.id = id;
	document.body.prepend(element);
	return element;
}

/** the deck on a canvas of its own; a canvas WebGPU failed on gives no WebGL2, so that is tried on a fresh one */
async function open(prefer: string): Promise<Awaited<ReturnType<typeof openDeck>> & { drawn?: HTMLCanvasElement }> {
	const drawn = mode === 'tracking' ? undefined : canvas('deck');
	try {
		return { ...(await openDeck(mode, Number(ask.get('minutes') ?? 5), drawn, prefer)), drawn };
	} catch (error) {
		drawn?.remove();
		if (prefer === 'webgl2') throw error;
		console.warn('[way-b] WebGL2 instead:', error);
		return open('webgl2');
	}
}

async function ready() {
	const { deck, memory, drawn } = await open(ask.get('gpu') ?? 'auto');
	drawn?.addEventListener('webglcontextlost', () => deck.event("lost: the deck's canvas", performance.now()));
	const size = () => deck.resize(innerWidth, innerHeight, devicePixelRatio);
	size();
	addEventListener('resize', size);
	document.addEventListener('visibilitychange', () => deck.event(document.hidden ? 'hidden' : 'shown', performance.now()));
	deck.mark('deck ready', performance.now());
	if (mode === 'deck') return { deck, memory, run: () => playCamera(deck) };

	const [XR8, target] = await Promise.all([loadXr8('/xr8/'), makeImageTarget('/way-b/poster.webp')]);
	const tracked = canvas('tracker');
	// hidden, the engine needs the canvas only for its context: a small one of the same shape
	[tracked.width, tracked.height] = size().map((side) => (mode === 'tracking' ? side : side >> 2));
	tracked.hidden = mode !== 'tracking';
	tracked.addEventListener('webglcontextlost', () => deck.event("lost: the tracker's canvas", performance.now()));
	deck.mark('tracker ready', performance.now());
	return { deck, memory, run: () => track(XR8, deck, target, tracked, size, mode === 'tracking') };
}

async function measure({ deck, memory, run }: Awaited<ReturnType<typeof ready>>): Promise<void> {
	deck.mark('pressed', performance.now());
	localStorage.setItem(PHONE, phone.value);
	document.body.classList.add('running');
	wrapCameraRequest();
	// first of all: a phone grants camera and motion only while the tap counts
	const running = run();
	// the screen stays on for the run, where the browser can
	void navigator.wakeLock?.request('screen').catch(() => undefined);
	const stop = await running;
	const timer = setInterval(() => {
		state.textContent = `${mode}: ${deck.line()}`;
		if (!deck.done()) return;
		clearInterval(timer);
		stop();
		releaseCameraRequest();
		const heap = (performance as { memory?: { usedJSHeapSize: number } }).memory?.usedJSHeapSize;
		deck.fact('memory', `wasm ${memory.buffer.byteLength}, page ${heap ?? 'not said'}`);
		keep({ at: new Date().toISOString(), phone: phone.value, browser: navigator.userAgent, report: JSON.parse(deck.report()) as Result['report'] });
		document.body.classList.remove('running');
		state.textContent = `${mode}: done and kept on this phone`;
		show();
	}, 1000);
}

function failed(error: unknown): void {
	console.error('[way-b]', error);
	document.body.classList.remove('running');
	state.textContent = `${mode}: ${error instanceof Error ? error.message : String(error)}`;
}

for (const name of MODES) {
	const link = document.createElement('a');
	ask.set('mode', name);
	link.href = `?${ask}`;
	link.textContent = name;
	if (name === mode) link.setAttribute('aria-current', 'page');
	byId('modes').append(link);
}
const text = () => JSON.stringify(results(), null, 1);
byId('copy').onclick = () => void navigator.clipboard.writeText(text()).then(() => (state.textContent = 'copied'), failed);
byId('download').onclick = () => {
	const link = document.createElement('a');
	link.href = URL.createObjectURL(new Blob([text()], { type: 'application/json' }));
	link.download = 'way-b.json';
	link.click();
};
byId('clear').onclick = () => {
	clear();
	show();
};
phone.value = localStorage.getItem(PHONE) ?? '';
show();
state.textContent = `${mode}: loading`;
ready().then((loaded) => {
	state.textContent = `${mode}: ready`;
	start.disabled = false;
	start.onclick = () => {
		start.disabled = true;
		measure(loaded).catch(failed);
	};
}, failed);
