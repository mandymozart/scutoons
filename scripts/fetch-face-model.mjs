// fetch-face-model.mjs (#1215 U5): put MediaPipe Face Landmarker on our own static files. The model is fetched from
// Google's published model store once, then committed and served by the app (viewer/static/models/face_landmarker), and
// tasks-vision's wasm is copied from the installed npm package beside it – so the browser never asks a third-party CDN
// at run time. Idempotent and offline when the committed model is present: it only downloads a missing (or --refresh)
// model. The licence text (LICENSE) and the model/runtime version (VERSION) sit beside the model, where the attributions
// page (scripts/../viewer/src/routes/(about)/attributions) and G3 point.
//
//   node scripts/fetch-face-model.mjs            ensure the model, the wasm and the licence are in place
//   node scripts/fetch-face-model.mjs --refresh  download the model again even when it is present
import { createHash } from 'node:crypto';
import { copyFile, mkdir, readFile, stat, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const dir = join(root, 'viewer/static/models/face_landmarker');
const wasmDir = join(dir, 'wasm');
const wasmSrc = join(root, 'node_modules/@mediapipe/tasks-vision/wasm');
const modelUrl = 'https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task';
const packageJson = join(root, 'node_modules/@mediapipe/tasks-vision/package.json');
const wasmFiles = ['vision_wasm_internal.js', 'vision_wasm_internal.wasm', 'vision_wasm_module_internal.js', 'vision_wasm_module_internal.wasm'];
const refresh = process.argv.includes('--refresh');
const modelPath = join(dir, 'face_landmarker.task');

/** the size of a file, or 0 when it is not there */
const size = (path) => stat(path).then((s) => s.size, () => 0);

async function download() {
	const response = await fetch(modelUrl, { redirect: 'follow' });
	if (!response.ok) throw new Error(`model download failed: HTTP ${response.status} ${modelUrl}`);
	const bytes = Buffer.from(await response.arrayBuffer());
	if (bytes.length < 1_000_000) throw new Error(`model download is only ${bytes.length} bytes: ${modelUrl}`);
	await writeFile(modelPath, bytes);
	return bytes;
}

async function main() {
	await mkdir(wasmDir, { recursive: true });
	const current = await size(modelPath);
	const bytes = refresh || current === 0 ? await download() : await readFile(modelPath);
	const sha = createHash('sha256').update(bytes).digest('hex');

	for (const file of wasmFiles) {
		if (!(await size(join(wasmSrc, file)))) throw new Error(`missing ${file} in ${wasmSrc} – run npm install`);
		await copyFile(join(wasmSrc, file), join(wasmDir, file));
	}
	const licence = join(dir, 'LICENSE');
	if (!(await size(licence))) {
		await copyFile(join(root, 'node_modules/@mediapipe/tasks-vision/LICENSE'), licence);
		console.log('LICENSE: copied Apache-2.0 from @mediapipe/tasks-vision');
	}
	const version = JSON.parse(await readFile(packageJson, 'utf8')).version;
	await writeFile(
		join(dir, 'VERSION'),
		`face_landmarker.task\nmodel: MediaPipe Face Landmarker (face_landmarker, float16, version 1)\nsource: ${modelUrl}\nlicence: Apache-2.0 (LICENSE beside this file)\nruntime: @mediapipe/tasks-vision ${version} (wasm/ beside this file, copied from the npm package)\n`
	);

	const wasmBytes = (await Promise.all(wasmFiles.map((f) => size(join(wasmDir, f))))).reduce((a, b) => a + b, 0);
	console.log(`model   ${modelPath}  ${bytes.length} bytes  sha256 ${sha}`);
	console.log(`wasm    ${wasmDir}  ${wasmFiles.length} files  ${wasmBytes} bytes`);
	console.log(`LICENSE ${licence}  ${await size(licence)} bytes`);
	console.log(`VERSION ${join(dir, 'VERSION')}`);
}

await main();
