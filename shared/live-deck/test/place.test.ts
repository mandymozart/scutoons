// place.test.ts (#1214): the browser position source on a stubbed geolocation – a fix comes out of deck-core's fold
// coarse by default and exact when `position.precise` is declared; a denial or no fix is a state, never a listener left.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { WasmCore } from '../../live-core/src/engine.ts';
import { MotionSensors } from '../../live-core/src/motion.ts';
import { wasmPath } from '../../live-core/scripts/wasm.ts';
import { PlaceGate, browserGeolocation, placeWanted, type GeolocationLike, type PositionErrorLike, type PositionLike } from '../src/place.ts';

const path = wasmPath();
const skip = existsSync(path) ? false : 'live_core.wasm is not built – npm run build:wasm -w shared/live-core';

function fakeGeo() {
	const calls: { highAccuracy: boolean | undefined }[] = [];
	const cleared: number[] = [];
	let ok: ((p: PositionLike) => void) | null = null;
	let fail: ((e: PositionErrorLike) => void) | null = null;
	const geo: GeolocationLike = {
		watchPosition(o, f, options) {
			ok = o;
			fail = f;
			calls.push({ highAccuracy: options?.enableHighAccuracy });
			return calls.length;
		},
		clearWatch: (id) => void cleared.push(id)
	};
	return {
		geo,
		calls,
		cleared,
		fix: (latitude: number, longitude: number, accuracy: number) => ok?.({ coords: { latitude, longitude, accuracy } }),
		error: (code: number) => fail?.({ code, PERMISSION_DENIED: 1 })
	};
}

const PLACE = 'place:lat voice.cutoff\n';
const wasmCore = async () => new MotionSensors(await WasmCore.instantiate(readFileSync(path), 48_000, 2));
const settle = () => new Promise((r) => setTimeout(r, 0));

test('the position is wanted only when loaded text names place:, and exact only with position.precise', () => {
	assert.equal(placeWanted(undefined), '');
	assert.equal(placeWanted('motion tilt.x voice.cutoff\n'), '');
	assert.equal(placeWanted('displace:x'), '', 'a word ending in place is no source');
	assert.equal(placeWanted(PLACE), 'coarse');
	assert.equal(placeWanted(`${PLACE}needs = "position.precise"`), 'precise');
	assert.equal(browserGeolocation({}), undefined);
});

test('a fix of 52.5/13.4 comes out of deck-core coarse by default and exact for position.precise', { skip }, async () => {
	const core = await wasmCore();
	const coarse = new PlaceGate();
	const a = fakeGeo();
	const started = coarse.start(PLACE, async () => core, a.geo);
	a.fix(52.512345, 13.398765, 8);
	assert.equal(await started, 'started');
	assert.deepEqual(a.calls, [{ highAccuracy: false }], 'coarse asks without high accuracy');
	assert.ok(Math.abs(coarse.latest!.lat - 52.512) < 1e-9 && Math.abs(coarse.latest!.lon - 13.399) < 1e-9, JSON.stringify(coarse.latest));
	assert.equal(coarse.latest!.accuracy, 100);
	a.fix(52.6, 13.5, 8);
	await settle();
	assert.ok(Math.abs(coarse.latest!.lat - 52.6) < 1e-9, 'a later fix replaces the latest values');

	const precise = new PlaceGate();
	const b = fakeGeo();
	const exact = precise.start(`${PLACE}position.precise\n`, async () => core, b.geo);
	b.fix(52.512345, 13.398765, 8);
	assert.equal(await exact, 'started');
	assert.deepEqual(b.calls, [{ highAccuracy: true }]);
	assert.deepEqual(precise.latest, { lat: 52.512345, lon: 13.398765, accuracy: 8 });
	precise.close();
	assert.deepEqual(b.cleared, [1], 'the watch ends with the deck');
	assert.equal(precise.latest, null);
});

test('denied and no fix are states that leave no watch; not wanted never asks; no geolocation is unavailable', async () => {
	let made = 0;
	const never = async () => {
		made++;
		throw new Error('no core without a fix');
	};
	const denied = fakeGeo();
	const d = new PlaceGate().start(PLACE, never, denied.geo);
	denied.error(1);
	assert.equal(await d, 'denied');
	assert.deepEqual(denied.cleared, [1]);

	const nofix = fakeGeo();
	const n = new PlaceGate().start(PLACE, never, nofix.geo);
	nofix.error(2);
	assert.equal(await n, 'unavailable');
	assert.deepEqual(nofix.cleared, [1]);
	assert.equal(made, 0, 'the wasm is never fetched without a fix');

	const unneeded = fakeGeo();
	assert.equal(await new PlaceGate().start('motion tilt.x voice.cutoff\n', never, unneeded.geo), 'unneeded');
	assert.equal(unneeded.calls.length, 0, 'no prompt when nothing names place:');
	assert.equal(await new PlaceGate().start(PLACE, never, undefined), 'unavailable');
});

test('a close with the deck while the first answer is pending clears the watch; one ask per deck', async () => {
	const g = fakeGeo();
	const gate = new PlaceGate();
	const first = gate.start(PLACE, async () => ({ placeFold: () => [1, 2, 3] }) as never, g.geo);
	assert.equal(await gate.start(PLACE, async () => ({}) as never, g.geo), 'unneeded', 'a second tap does not ask again');
	gate.close();
	assert.deepEqual(g.cleared, [1]);
	g.fix(52.5, 13.4, 5);
	assert.equal(await first, 'unneeded');
	assert.equal(gate.latest, null);
});
