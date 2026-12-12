// camera-worker.test.ts (#1215 U4): the tracker worker and the page's frame loop on literals – two fake frames give two
// samples, every frame is released after use, a frame that lands while the model runs is dropped (latest wins), the page
// never waits on a grab, and a close stops the timer, the capture and the worker. No browser, camera, model, wasm or
// window is touched.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
	analyseGrid,
	CameraTracker,
	GRID_H,
	GRID_W,
	type CameraModel,
	type FrameMessage,
	type TrackerIn,
	type TrackerOut
} from '../src/camera-tracker.ts';
import { cameraTracker, cameraWorkerEnv, type CameraCapture, type CameraWorkerLike } from '../src/camera-worker.ts';
import { cameraSupported, connectCamera, type CameraCore } from '../src/camera-input.ts';
import { browserCameraEnv, type CameraStream } from '../src/camera-start.ts';
import { FACE_JAW_OPEN, FACE_NAMES, type CameraSample } from '../src/camera-sensors.ts';

/** a frame the worker could take: only `close` matters here (a real ImageBitmap is the browser's) */
class FakeFrame {
	closes = 0;
	close(): void {
		this.closes++;
	}
}

const asFrame = (frame: FakeFrame) => frame as unknown as ImageBitmap;

const close = (a: number, b: number, label: string) => assert.ok(Math.abs(a - b) < 1e-9, `${label}: ${a} != ${b}`);

/** a worker scope a test drives: collects what the body posts */
function fakeScope() {
	const posted: TrackerOut[] = [];
	const scope = {
		onmessage: null as ((ev: { data: TrackerIn }) => void) | null,
		postMessage(message: TrackerOut) {
			posted.push(message);
		}
	};
	return { scope, posted };
}

const sampleIn = (out: TrackerOut): CameraSample => {
	assert.equal(out.type, 'sample');
	return (out as { type: 'sample'; sample: CameraSample }).sample;
};

const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

const grid = (value: number) => new Float32Array(GRID_W * GRID_H).fill(value);

/** a frame the model calls its own: shapes with one jaw coefficient, a fixed pose */
function face(jaw: number) {
	const shapes = FACE_NAMES.map(() => 0);
	shapes[FACE_JAW_OPEN] = jaw;
	return { shapes, yaw: 0.2, pitch: -0.1, roll: 0.05 };
}

test('U4: the frame analysis reads two luma grids – mean brightness, movement and where it moved', () => {
	const dark = grid(0);
	assert.deepEqual(analyseGrid(dark, null), { energy: 0, centroid: [0.5, 0.5], luma: 0 }, 'no previous frame: no movement');
	const bright = grid(0.5);
	close(analyseGrid(bright, null).luma, 0.5, 'mean luma');
	const moved = grid(0.5);
	for (let y = 0; y < GRID_H; y++) for (let x = 0; x < GRID_W / 2; x++) moved[y * GRID_W + x] = 1;
	const second = analyseGrid(moved, bright);
	close(second.energy, 0.25, 'half the grid moved by 0.5');
	close(second.centroid[0], 0.25, 'the moving half is the left one');
	close(second.centroid[1], 0.5, 'it moved evenly down the frame');
	close(second.luma, 0.75, 'mean luma');
});

test('U4: two fake frames give two samples in the core’s channel order, and every frame is released after use', async () => {
	const { scope, posted } = fakeScope();
	const jaws = [0.25, 0.75];
	let call = 0;
	const model: CameraModel = { detect: () => face(jaws[call++]) };
	const bright = grid(0.5);
	const moved = grid(0.5);
	for (let y = 0; y < GRID_H; y++) for (let x = 0; x < GRID_W / 2; x++) moved[y * GRID_W + x] = 1;
	const grids = [bright, moved];
	const tracker = new CameraTracker(scope, model, async () => grids.shift() ?? null);
	const first = new FakeFrame();
	const second = new FakeFrame();
	await tracker.handle({ type: 'frame', frame: asFrame(first), atMs: 1_000 });
	await tracker.handle({ type: 'frame', frame: asFrame(second), atMs: 1_100 });

	assert.equal(posted.length, 2, 'one sample per frame');
	const one = sampleIn(posted[0]);
	const two = sampleIn(posted[1]);
	assert.equal(one.shapes.length, FACE_NAMES.length, 'all 52 blendshape channels ride along');
	assert.equal(one.shapes[FACE_JAW_OPEN], 0.25, 'the first frame’s jaw');
	assert.equal(two.shapes[FACE_JAW_OPEN], 0.75, 'the second frame’s jaw');
	assert.deepEqual([one.yaw, one.pitch, one.roll], [0.2, -0.1, 0.05], 'the head pose is passed untouched (the core folds it)');
	close(one.luma, 0.5, 'first frame luma');
	assert.equal(one.energy, 0, 'the first frame has no previous one');
	close(two.luma, 0.75, 'second frame luma');
	close(two.energy, 0.25, 'second frame movement');
	assert.equal(one.atMs, 1_000, 'the page’s clock rides along');
	assert.equal(two.atMs, 1_100);
	assert.deepEqual([first.closes, second.closes], [1, 1], 'each frame is released exactly once');
});

test('U4: a frame that lands while the model still runs is dropped, not queued (latest wins), and released', async () => {
	const { scope, posted } = fakeScope();
	let finish: ((value: ReturnType<typeof face>) => void) | null = null;
	const model: CameraModel = { detect: () => new Promise((resolve) => (finish = resolve)) };
	const tracker = new CameraTracker(scope, model, async () => null);
	const slow = new FakeFrame();
	const late = new FakeFrame();
	const running = tracker.handle({ type: 'frame', frame: asFrame(slow), atMs: 1 });
	await tracker.handle({ type: 'frame', frame: asFrame(late), atMs: 2 });
	assert.equal(late.closes, 1, 'the frame that arrived while the model ran is released at once');
	assert.equal(posted.length, 0, 'nothing is posted for it');
	finish!(face(0.5));
	await running;
	assert.equal(posted.length, 1, 'only the frame the model ran gets a sample');
	assert.equal(slow.closes, 1);
});

test('U4: the model’s throw is one error word and the next frame still runs; no face reads as zeros', async () => {
	const { scope, posted } = fakeScope();
	let call = 0;
	const model: CameraModel = {
		detect: () => {
			call++;
			if (call === 1) throw new Error('tracker failed');
			return null;
		}
	};
	const tracker = new CameraTracker(scope, model, async () => null);
	const first = new FakeFrame();
	await tracker.handle({ type: 'frame', frame: asFrame(first), atMs: 1 });
	assert.deepEqual(posted[0], { type: 'error', error: 'tracker failed' }, 'a failed frame is a line, never a block');
	assert.equal(first.closes, 1, 'the frame is released even when the model throws');
	await tracker.handle({ type: 'frame', frame: asFrame(new FakeFrame()), atMs: 2 });
	const noFace = sampleIn(posted[1]);
	assert.equal(noFace.shapes.length, FACE_NAMES.length);
	assert.equal(noFace.shapes[FACE_JAW_OPEN], 0, 'no face: the blendshapes read zero');
	assert.deepEqual([noFace.yaw, noFace.pitch, noFace.roll], [0, 0, 0]);
});

test('U4: a close releases the queued frame and posts nothing after it', async () => {
	const { scope, posted } = fakeScope();
	const tracker = new CameraTracker(scope, { detect: () => face(0.5) }, async () => null);
	await tracker.handle({ type: 'close' });
	assert.deepEqual(posted, [{ type: 'closed' }]);
	const frame = new FakeFrame();
	await tracker.handle({ type: 'frame', frame: asFrame(frame), atMs: 1 });
	assert.equal(frame.closes, 1, 'a frame after the close is released, never run');
	assert.equal(posted.length, 1, 'and no sample follows the close');
});

test('U4: the page loop posts one frame per tick, skips a tick while a grab runs, and a close stops all three', async () => {
	let terminated = 0;
	const posted: { message: TrackerIn; transfer: Transferable[] }[] = [];
	const worker: CameraWorkerLike = {
		onmessage: null,
		postMessage(message, transfer) {
			posted.push({ message, transfer });
		},
		terminate() {
			terminated++;
		}
	};
	const frames = [new FakeFrame(), new FakeFrame()];
	const taken: FakeFrame[] = [];
	let grabs = 0;
	let captureClosed = 0;
	const capture: CameraCapture = {
		async grab() {
			grabs++;
			const frame = frames.shift();
			if (!frame) return null;
			taken.push(frame);
			return frame as unknown as ImageBitmap;
		},
		close() {
			captureClosed++;
		}
	};
	let tick: (() => void) | null = null;
	let cancelled = 0;
	const every = (fn: () => void) => {
		tick = fn;
		return () => void cancelled++;
	};
	const stream: CameraStream = { stop() {} };
	const env = cameraWorkerEnv(stream, { worker, capture: () => capture, every, now: () => 7 });
	const said: CameraSample[] = [];
	env.onSample((sample) => said.push(sample));

	tick!();
	tick!();
	assert.equal(grabs, 1, 'the tick while a grab runs is skipped: the page never waits on one');
	await flush();
	assert.equal(posted.length, 1, 'the first grab became one frame');
	assert.equal(posted[0].transfer[0], taken[0], 'the bitmap itself is transferred, not copied');
	assert.equal((posted[0].message as FrameMessage).type, 'frame');
	assert.equal((posted[0].message as FrameMessage).atMs, 7, 'the page’s clock');
	tick!();
	await flush();
	assert.equal(posted.length, 2, 'the second tick takes the second frame');
	assert.equal(grabs, 2);

	worker.onmessage!({ data: { type: 'sample', sample: { shapes: [], yaw: 0, pitch: 0, roll: 0, energy: 0, centroid: [0, 0], luma: 0, atMs: 1 } } } as MessageEvent);
	assert.equal(said.length, 1, 'the worker’s sample reaches the gate’s handler');
	env.close?.();
	assert.deepEqual([cancelled, captureClosed, terminated], [1, 1, 1], 'close stops the timer, the capture and the worker');
	tick!();
	assert.equal(grabs, 2, 'a closed loop grabs nothing more');
});

test('U14: the page loop’s default clock is a call to performance.now (a detached method is an Illegal invocation)', async () => {
	// U14 found this in a real page: `options.now ?? performance.now` handed the tick a method detached from `performance`,
	// so `now()` threw Illegal invocation, the tick’s catch swallowed it and the worker never got a frame. Node throws on the
	// same call ("Value of \"this\" must be of type Performance"), so the regression is a test with no `now` handed in.
	const posted: TrackerIn[] = [];
	const worker: CameraWorkerLike = {
		onmessage: null,
		postMessage(message) {
			posted.push(message);
		},
		terminate() {}
	};
	const capture: CameraCapture = {
		async grab() {
			return new FakeFrame() as unknown as ImageBitmap;
		},
		close() {}
	};
	let tick: (() => void) | null = null;
	const env = cameraWorkerEnv({ stop() {} }, { worker, capture: () => capture, every: (fn) => ((tick = fn), () => {}) });
	tick!();
	await flush();
	assert.equal(posted.length, 1, 'the frame goes to the worker with the default clock');
	const at = (posted[0] as FrameMessage).atMs;
	assert.ok(Number.isFinite(at) && at >= 0, `the clock is a number: ${at}`);
	env.close?.();
});

test('U4: the tracker factory makes one worker per start; the bridge’s close stops it', async () => {
	let made = 0;
	let terminated = 0;
	const worker = (): CameraWorkerLike => {
		made++;
		return { onmessage: null, postMessage() {}, terminate: () => void terminated++ };
	};
	const tracker = cameraTracker(worker, { capture: () => ({ grab: async () => null, close() {} }), every: () => () => {} });
	const stream: CameraStream = { stop() {} };
	const first = tracker(stream);
	const second = tracker(stream);
	assert.equal(made, 2, 'a fresh worker per start');
	first.close?.();
	second.close?.();
	assert.equal(terminated, 2, 'and each one closed');
});

test('U4: the browser env’s stream carries its media, so the tracker has frames to take', async () => {
	const media = { getTracks: () => [{ stop() {} }] };
	const env = browserCameraEnv({ navigator: { mediaDevices: { getUserMedia: async () => media } } });
	assert.ok(env);
	const stream = await env.getUserMedia({ video: true, audio: false });
	assert.equal(stream.media, media, 'the tracker reads the same stream the gate stops');
	assert.equal(cameraSupported({ navigator: { mediaDevices: { getUserMedia() {} } } }), true);
});

test('U4: a close through U2’s bridge reaches the tracker itself (CameraEnv.close)', () => {
	let closed = 0;
	const core: CameraCore = { cameraFold: () => new Array(59).fill(0), cameraBlink: () => false };
	const link = connectCamera(() => {}, core, { onSample: () => () => {}, close: () => void closed++ });
	link.close();
	assert.equal(closed, 1, 'the gate’s link close closes the tracker, not only its handler');
});

/** the browser's Worker is what the page passes as the tracker's worker: type-checked here, never started in a test */
const browserWorkerSeam: () => CameraWorkerLike = () => new Worker('deck-camera.worker.js');
assert.equal(typeof browserWorkerSeam, 'function');
