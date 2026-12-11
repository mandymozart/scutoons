// camera-model.test.ts (#1215 U5): the face model's adapter on literals – MediaPipe's category names become the
// deck's 52-channel order (the one name translated is `_neutral` → `neutral`), a column-major head-pose matrix becomes
// yaw/pitch/roll in radians, and the dev fake drives faces in order with no model, no wasm and no window. No network and
// no download is touched.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { FACE_EYE_BLINK_LEFT, FACE_JAW_OPEN, FACE_NAMES } from '../src/camera-sensors.ts';
import { faceFeaturesOf, faceModel, type FaceResult } from '../src/camera-model.ts';
import type { FaceFeatures } from '../src/camera-tracker.ts';

const close = (a: number, b: number, label: string) => assert.ok(Math.abs(a - b) < 1e-9, `${label}: ${a} != ${b}`);
const index = (name: string) => FACE_NAMES.indexOf(name as (typeof FACE_NAMES)[number]);

/** a column-major 4×4 from a row-major 3×3 rotation (the rotation part only) */
function rotation(rows: number[][]): number[] {
	const m = new Array<number>(16).fill(0);
	m[15] = 1;
	for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) m[c * 4 + r] = rows[r][c];
	return m;
}
const cos = Math.cos;
const sin = Math.sin;

test('the 52 blendshape names land in the deck order, _neutral translated', () => {
	const result: FaceResult = {
		faceBlendshapes: [
			{
				categories: [
					{ categoryName: '_neutral', score: 0.9 },
					{ categoryName: 'eyeBlinkLeft', score: 0.6 },
					{ categoryName: 'jawOpen', score: 0.75 },
					{ categoryName: 'notABlendshape', score: 0.4 },
					{ categoryName: 'mouthSmileLeft', score: Number.NaN }
				]
			}
		]
	};
	const features = faceFeaturesOf(result);
	assert.equal(features.shapes.length, FACE_NAMES.length);
	close(features.shapes[0], 0.9, 'neutral');
	close(features.shapes[FACE_EYE_BLINK_LEFT], 0.6, 'eyeBlinkLeft');
	close(features.shapes[FACE_JAW_OPEN], 0.75, 'jawOpen');
	assert.equal(features.shapes[index('mouthSmileLeft')], 0, 'a non-finite score is no value');
	assert.equal(features.shapes[index('noseSneerLeft')], 0, 'a missing category reads zero');
});

test('no face is 52 zeros and a still head', () => {
	const features = faceFeaturesOf({});
	assert.equal(features.shapes.length, FACE_NAMES.length);
	assert.ok(features.shapes.every((s) => s === 0));
	close(features.yaw, 0, 'still yaw');
	close(features.pitch, 0, 'still pitch');
	close(features.roll, 0, 'still roll');
});

test('a column-major turn reads its angle: +Y yaw, +X pitch, +Z roll', () => {
	const yaw = faceFeaturesOf({ facialTransformationMatrixes: [{ data: rotation([[cos(0.5), 0, sin(0.5)], [0, 1, 0], [-sin(0.5), 0, cos(0.5)]]) }] });
	close(yaw.yaw, 0.5, 'yaw');
	close(yaw.pitch, 0, 'yaw keeps pitch');
	const pitch = faceFeaturesOf({ facialTransformationMatrixes: [{ data: rotation([[1, 0, 0], [0, cos(0.7), -sin(0.7)], [0, sin(0.7), cos(0.7)]]) }] });
	close(pitch.pitch, 0.7, 'pitch');
	const roll = faceFeaturesOf({ facialTransformationMatrixes: [{ data: rotation([[cos(0.3), -sin(0.3), 0], [sin(0.3), cos(0.3), 0], [0, 0, 1]]) }] });
	close(roll.roll, 0.3, 'roll');
});

test('a matrix too short to be 4×4 reads a still head', () => {
	const features = faceFeaturesOf({ facialTransformationMatrixes: [{ data: [1, 0, 0, 0] }] });
	close(features.yaw, 0, 'short yaw');
	close(features.pitch, 0, 'short pitch');
	close(features.roll, 0, 'short roll');
});

test('the dev fake drives frames in order, then the last frame holds', async () => {
	const face = (jaw: number): FaceFeatures => ({
		shapes: FACE_NAMES.map((_, i) => (i === FACE_JAW_OPEN ? jaw : 0)),
		yaw: 0,
		pitch: 0,
		roll: 0
	});
	const model = faceModel({ modelUrl: 'unused', wasmBase: 'unused', fake: () => [face(0.2), face(0.8)] });
	const first = await model.detect({} as ImageBitmap);
	const second = await model.detect({} as ImageBitmap);
	const third = await model.detect({} as ImageBitmap);
	assert.ok(first && second && third);
	close(first.shapes[FACE_JAW_OPEN], 0.2, 'first frame');
	close(second.shapes[FACE_JAW_OPEN], 0.8, 'second frame');
	close(third.shapes[FACE_JAW_OPEN], 0.8, 'the last frame holds');
});

test('an empty dev fake is no face', async () => {
	const model = faceModel({ modelUrl: 'unused', wasmBase: 'unused', fake: () => [] });
	assert.equal(await model.detect({} as ImageBitmap), null);
});
