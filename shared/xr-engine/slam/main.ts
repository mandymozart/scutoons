/**
 * The #848 SLAM sandbox: dev-server page only, no reader/product route. It loads the open 8th Wall engine from /xr8/,
 * then the closed SLAM chunk from /xr8-binary/ unmodified, and places one 20 cm cube by XrController.hitTest.
 */
import * as THREE from 'three';
import {
	makeImageTarget,
	type PreparedImageTarget,
	type XrImageDetail
} from '../osct/engine/src/scene/xr8';

interface XrHit {
	type: 'FEATURE_POINT' | 'ESTIMATED_SURFACE' | 'DETECTED_SURFACE' | 'UNSPECIFIED' | string;
	position: { x: number; y: number; z: number };
	rotation: { x: number; y: number; z: number; w: number };
	distance: number;
}

interface XrSceneParts {
	scene: THREE.Scene;
	camera: THREE.PerspectiveCamera;
	renderer: THREE.WebGLRenderer;
}

interface XR8SlamApi {
	version(): string;
	loadChunk(chunk: { name: string; url: string }): Promise<void>;
	run(config: {
		canvas: HTMLCanvasElement;
		allowedDevices?: string;
		cameraConfig?: { direction: string };
	}): void;
	stop(): void;
	pause(): void;
	resume(): void;
	addCameraPipelineModules(modules: unknown[]): void;
	clearCameraPipelineModules(): void;
	GlTextureRenderer: { pipelineModule(): unknown };
	Threejs: { pipelineModule(): unknown; xrScene(): XrSceneParts };
	XrController: {
		pipelineModule(): unknown;
		configure(config: {
			disableWorldTracking?: boolean;
			scale?: 'responsive' | 'absolute';
			imageTargetData?: PreparedImageTarget['data'][];
		}): void;
		hitTest(x: number, y: number, includedTypes?: string[]): XrHit[];
		updateCameraProjectionMatrix(config: {
			cam?: {
				pixelRectWidth: number;
				pixelRectHeight: number;
				nearClipPlane: number;
				farClipPlane: number;
			};
			origin?: { x: number; y: number; z: number };
			facing?: { x: number; y: number; z: number; w: number };
		}): void;
	} | null;
	XrConfig: { device(): { ANY: string }; camera(): { BACK: string } };
}

const slamWindow = window as unknown as { XR8?: XR8SlamApi; THREE?: typeof THREE };
// the engine's own three.js pipeline is a classic script integration and reads the library here
slamWindow.THREE = THREE;

const byId = <T extends HTMLElement>(id: string): T => document.getElementById(id) as T;
const statusLine = byId('status');
const reportBox = byId('report');
const startButton = byId<HTMLButtonElement>('start');
const stage = byId<HTMLCanvasElement>('slam-stage');

/** the engine draws at the canvas' pixel size; the CSS size alone would leave it at 300×150 */
function sizeStage(): void {
	const ratio = Math.min(window.devicePixelRatio || 1, 2);
	const width = Math.round(window.innerWidth * ratio);
	const height = Math.round(window.innerHeight * ratio);
	if (!width || !height || (stage.width === width && stage.height === height)) return;
	stage.width = width;
	stage.height = height;
}

let XR8: XR8SlamApi | null = null;
let sceneParts: XrSceneParts | null = null;
let cube: THREE.Group | null = null;
let placed = '';
let imageTarget: PreparedImageTarget | null = null;
let imageTargetLoading: Promise<PreparedImageTarget> | null = null;
let imageTargetState = 'not prepared yet';
let imageFinds = 0;
let imageUpdates = 0;
let imageLosses = 0;
let imagePoseWrittenAt = 0;
let frames = 0;
let lastFrame = 0;
let fps = 0;
let startedAt = 0;
const frameTimes: number[] = [];

const say = (text: string) => {
	statusLine.textContent = text;
};

const megabytes = (bytes: number) => `${(bytes / 1_000_000).toFixed(2)} MB`;

function resources(): PerformanceResourceTiming[] {
	return performance
		.getEntriesByType('resource')
		.filter((entry) => entry.entryType === 'resource') as PerformanceResourceTiming[];
}

function resourceReport(): string[] {
	const entries = resources();
	const totalTransfer = entries.reduce((sum, entry) => sum + (entry.transferSize || 0), 0);
	const totalEncoded = entries.reduce((sum, entry) => sum + (entry.encodedBodySize || 0), 0);
	const largest = (match: string) =>
		entries
			.filter((entry) => entry.name.includes(match))
			.sort(
				(a, b) =>
					(b.transferSize || b.encodedBodySize || 0) - (a.transferSize || a.encodedBodySize || 0)
			)[0];
	const slam = largest('xr-slam.js');
	const engine = largest('/xr8/xr.js');
	const niantic = entries.filter((entry) =>
		/(^|\.)(nianticspatial|niantic|8thwall)\./i.test(new URL(entry.name).hostname)
	);
	const nianticUrls = niantic.map((entry) => {
		const url = new URL(entry.name);
		return `${url.host}${url.pathname}${url.search}`;
	});
	return [
		`download: ${megabytes(totalTransfer)} transferred / ${megabytes(totalEncoded)} encoded (${entries.length} resources)`,
		`open engine xr.js: ${engine ? `${megabytes(engine.transferSize || engine.encodedBodySize || 0)}` : 'not observed'}`,
		`closed xr-slam.js: ${slam ? `${megabytes(slam.transferSize || slam.encodedBodySize || 0)}` : 'not observed'}`,
		`Niantic host requests observed by resource timing: ${niantic.length ? `${niantic.length}: ${nianticUrls.join(' | ')}` : 'none'}`
	];
}

function report(): void {
	const seconds = startedAt ? (performance.now() - startedAt) / 1000 : 0;
	const mean = seconds > 0 ? frames / seconds : 0;
	const lines = [
		`frames: ${frames} in ${seconds.toFixed(1)} s — mean ${mean.toFixed(1)} fps, rolling ${fps.toFixed(1)} fps`,
		...resourceReport(),
		`cube: ${placed || 'not placed yet — tap a floor point'}`,
		`image target: ${imageTargetState}`,
		'walking stability and the visual image-target result are owner phone observations'
	];
	reportBox.textContent = lines.join('\n');
}

function loadOpenEngine(): Promise<XR8SlamApi> {
	if (slamWindow.XR8) return Promise.resolve(slamWindow.XR8);
	return new Promise((resolve, reject) => {
		const timer = window.setTimeout(
			() => reject(new Error('timed out waiting for the open 8th Wall engine')),
			15000
		);
		window.addEventListener(
			'xrloaded',
			() => {
				window.clearTimeout(timer);
				if (slamWindow.XR8) resolve(slamWindow.XR8);
				else reject(new Error('the open 8th Wall engine loaded without window.XR8'));
			},
			{ once: true }
		);
		const script = document.createElement('script');
		script.src = '/xr8/xr.js';
		script.async = true;
		script.crossOrigin = 'anonymous';
		script.onerror = () => {
			window.clearTimeout(timer);
			reject(new Error('could not load /xr8/xr.js'));
		};
		document.head.appendChild(script);
	});
}

async function loadSlam(): Promise<XR8SlamApi> {
	const engine = await loadOpenEngine();
	await engine.loadChunk({
		name: 'slam',
		url: new URL('/xr8-binary/xr-slam.js', location.href).href
	});
	if (!engine.XrController) throw new Error('the SLAM chunk did not install XrController');
	if (!engine.Threejs) throw new Error('the open engine did not install its three.js pipeline');
	return engine;
}

let slamLoading: Promise<XR8SlamApi> | null = null;

/** one preload before the camera tap: mobile browsers count the tap as the camera gesture only for a short time */
function prepareSlam(): Promise<XR8SlamApi> {
	slamLoading ??= loadSlam().catch((error) => {
		slamLoading = null;
		throw error;
	});
	return slamLoading;
}

/** one asymmetric test target, made with the reader engine's one image-target frame builder */
function prepareImageTarget(): Promise<PreparedImageTarget> {
	if (imageTarget) return Promise.resolve(imageTarget);
	imageTargetLoading ??= (async () => {
		imageTargetState = 'preparing the test target';
		const prepared = await makeImageTarget('/xr-slam-target.svg');
		imageTarget = prepared;
		imageTargetState = 'prepared; waiting for the engine to extract its features';
		return prepared;
	})().catch((error) => {
		imageTargetLoading = null;
		imageTargetState = `preparation failed: ${error instanceof Error ? error.message : String(error)}`;
		throw error;
	});
	return imageTargetLoading;
}

function imagePose(detail: XrImageDetail): string {
	const { position: p, rotation: r } = detail;
	return `x ${p.x.toFixed(3)}, y ${p.y.toFixed(3)}, z ${p.z.toFixed(3)}; rotation ${r.x.toFixed(3)}, ${r.y.toFixed(3)}, ${r.z.toFixed(3)}, ${r.w.toFixed(3)}; scale ${detail.scale.toFixed(3)}`;
}

function noteImageTarget(kind: 'scanning' | 'found' | 'updated' | 'lost', detail?: XrImageDetail): void {
	if (kind === 'found') imageFinds += 1;
	if (kind === 'updated') imageUpdates += 1;
	if (kind === 'lost') imageLosses += 1;
	const now = performance.now();
	// imageupdated can arrive once per camera frame; the one-second report interval carries those poses
	if (kind === 'updated' && now - imagePoseWrittenAt < 500) return;
	imagePoseWrittenAt = now;
	const counts = `finds ${imageFinds}, updates ${imageUpdates}, losses ${imageLosses}`;
	imageTargetState =
		kind === 'scanning'
			? `features extracted; scan the printed or second-screen target (${counts})`
			: `${kind} — ${counts}${detail ? `; pose ${imagePose(detail)}` : ''}`;
	if (kind !== 'updated') report();
}

function makeCube(): THREE.Group {
	const group = new THREE.Group();
	const body = new THREE.Mesh(
		new THREE.BoxGeometry(0.2, 0.2, 0.2),
		new THREE.MeshStandardMaterial({
			color: 0xff7a1a,
			roughness: 0.55,
			metalness: 0.05
		})
	);
	const edges = new THREE.LineSegments(
		new THREE.EdgesGeometry(body.geometry),
		new THREE.LineBasicMaterial({ color: 0x050607 })
	);
	group.add(body, edges);
	group.visible = false;
	return group;
}

function placeCube(clientX: number, clientY: number): void {
	if (!XR8?.XrController || !sceneParts || !cube) return;
	const x = clientX / window.innerWidth;
	const y = clientY / window.innerHeight;
	const hits = XR8.XrController.hitTest(x, y, ['FEATURE_POINT']);
	const hit = hits[0];
	if (!hit) {
		placed = `no feature point at ${x.toFixed(2)}, ${y.toFixed(2)}`;
		say('no floor point found there — tap a textured floor point');
		report();
		return;
	}
	cube.position.set(hit.position.x, hit.position.y + 0.1, hit.position.z);
	cube.visible = true;
	placed = `${hit.type} at x ${hit.position.x.toFixed(3)} m, y ${hit.position.y.toFixed(3)} m, z ${hit.position.z.toFixed(3)} m — ${hit.distance.toFixed(2)} m away; centre lifted 0.10 m`;
	say('cube placed — walk around it');
	report();
}

function pipeline(started: () => void, failed: (error: unknown) => void): unknown {
	return {
		name: 'scutoons-slam-sandbox',
		onStart: ({ canvasWidth, canvasHeight }: { canvasWidth: number; canvasHeight: number }) => {
			if (!XR8?.XrController) return failed(new Error('XrController is not installed'));
			sceneParts = XR8.Threejs.xrScene();
			const { scene, camera } = sceneParts;
			scene.add(new THREE.HemisphereLight(0xffffff, 0x1b1d22, 1.6));
			const sun = new THREE.DirectionalLight(0xffffff, 1.4);
			sun.position.set(2, 4, 3);
			scene.add(sun);
			cube = makeCube();
			scene.add(cube);
			camera.position.set(0, 1.6, 0);
			XR8.XrController.updateCameraProjectionMatrix({
				cam: {
					pixelRectWidth: canvasWidth,
					pixelRectHeight: canvasHeight,
					nearClipPlane: 0.01,
					farClipPlane: 1000
				},
				origin: {
					x: camera.position.x,
					y: camera.position.y,
					z: camera.position.z
				},
				facing: {
					x: camera.quaternion.x,
					y: camera.quaternion.y,
					z: camera.quaternion.z,
					w: camera.quaternion.w
				}
			});
			startedAt = performance.now();
			started();
		},
		onCanvasSizeChange: ({
			canvasWidth,
			canvasHeight
		}: {
			canvasWidth: number;
			canvasHeight: number;
		}) => {
			XR8?.XrController?.updateCameraProjectionMatrix({
				cam: {
					pixelRectWidth: canvasWidth,
					pixelRectHeight: canvasHeight,
					nearClipPlane: 0.01,
					farClipPlane: 1000
				}
			});
		},
		onUpdate: () => {
			const now = performance.now();
			if (lastFrame) {
				const elapsed = now - lastFrame;
				frameTimes.push(elapsed);
				if (frameTimes.length > 60) frameTimes.shift();
				fps = 1000 / (frameTimes.reduce((sum, value) => sum + value, 0) / frameTimes.length);
			}
			lastFrame = now;
			frames += 1;
		},
		onException: (error: unknown) => {
			say(`engine error: ${error instanceof Error ? error.message : String(error)}`);
			failed(error);
		},
		listeners: [
			{ event: 'reality.imagescanning', process: () => noteImageTarget('scanning') },
			{
				event: 'reality.imagefound',
				process: ({ detail }: { detail: XrImageDetail }) => noteImageTarget('found', detail)
			},
			{
				event: 'reality.imageupdated',
				process: ({ detail }: { detail: XrImageDetail }) => noteImageTarget('updated', detail)
			},
			{
				event: 'reality.imagelost',
				process: ({ detail }: { detail: XrImageDetail }) => noteImageTarget('lost', detail)
			}
		]
	};
}

async function start(): Promise<void> {
	startButton.disabled = true;
	say('loading the open engine and the SLAM chunk');
	try {
		const [engine, target] = await Promise.all([prepareSlam(), prepareImageTarget()]);
		XR8 = engine;
		XR8.XrController!.configure({
			disableWorldTracking: false,
			scale: 'absolute',
			imageTargetData: [target.data]
		});
		const cameraStarted = new Promise<void>((resolve, reject) => {
			const timer = window.setTimeout(
				() => reject(new Error('camera not responding within 20 s')),
				20000
			);
			const started = () => {
				window.clearTimeout(timer);
				resolve();
			};
			const failed = (error: unknown) => {
				window.clearTimeout(timer);
				reject(error);
			};
			XR8!.clearCameraPipelineModules();
			XR8!.addCameraPipelineModules([
				XR8!.GlTextureRenderer.pipelineModule(),
				XR8!.Threejs.pipelineModule(),
				XR8!.XrController!.pipelineModule(),
				pipeline(started, failed)
			]);
		});
		say('asking for the rear camera');
		sizeStage();
		XR8.run({
			canvas: stage,
			allowedDevices: XR8.XrConfig.device().ANY,
			cameraConfig: { direction: XR8.XrConfig.camera().BACK }
		});
		await cameraStarted;
		document.body.classList.add('running');
		say('running — tap a floor point or scan the test target');
	} catch (error) {
		console.error('[slam-sandbox]', error);
		startButton.disabled = false;
		say(error instanceof Error ? error.message : String(error));
	}
	report();
}

stage.addEventListener('pointerup', (event) => {
	if (!document.body.classList.contains('running')) return;
	placeCube(event.clientX, event.clientY);
});
startButton.addEventListener('click', () => void start());
window.addEventListener('resize', sizeStage);
sizeStage();
window.setInterval(report, 1000);

say('checking for the SLAM chunk');
report();
void fetch('/xr-slam-binary-status', { cache: 'no-store' })
	.then(async (response) => {
		const present =
			response.ok && ((await response.json()) as { present?: boolean }).present === true;
		if (!present) {
			say('SLAM chunk missing — the owner installs @8thwall/engine-binary locally');
			return;
		}
		say('loading the open engine and the SLAM chunk');
		try {
			void prepareImageTarget().catch(() => undefined);
			XR8 = await prepareSlam();
			say('ready — tap Start camera');
			startButton.disabled = false;
		} catch (error) {
			console.error('[slam-sandbox]', error);
			say(error instanceof Error ? error.message : String(error));
			startButton.disabled = false;
		}
	})
	.catch(() => say('the SLAM chunk could not be checked'));
