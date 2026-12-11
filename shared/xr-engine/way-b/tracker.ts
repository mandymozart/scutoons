import type { PreparedImageTarget, XR8Tracking, XrImageDetail, XrPipelineModule, XrReality } from '../osct/engine/src/scene/xr8';
import { applyCameraDefaults } from '../osct/engine/src/utils/camera-request';
import { watch } from './camera.ts';
import { frameTime, type Deck } from './deck.ts';

/** What the engine also hands a module, which the reader does not use: its textures name the picture a pose belongs to. */
interface FrameModule extends Omit<XrPipelineModule, 'onUpdate' | 'onCameraStatusChange'> {
	onUpdate(args: { processCpuResult: { reality?: XrReality & { realityTexture: object | null } } }): void;
	onRender(): void;
	onProcessGpu(args: { frameStartResult: { cameraTexture: object; videoTime: number; repeatFrame: boolean } }): void;
	onCameraStatusChange(args: { status: string; reason?: string; stream?: MediaStream; video?: HTMLVideoElement }): void;
}

const NEAR = 0.01;
const FAR = 1000;

/**
 * 8th Wall, image tracking only, forwarded to the deck as numbers. In one animation frame the engine answers for an
 * earlier picture (`onUpdate`), reads the camera's new one, renders (`onRender`: the deck takes the same new picture and
 * draws the earlier one with its pose) and says which texture it read it into (`onProcessGpu`). `picture`: the engine
 * draws the camera itself (tracking alone). Returns the stop.
 */
export function track(XR8: XR8Tracking, deck: Deck, target: PreparedImageTarget, canvas: HTMLCanvasElement, size: () => Uint32Array, picture: boolean): Promise<() => void> {
	const textures = new Map<object, number>();
	const number = (texture: object): number => {
		if (!textures.has(texture)) textures.set(texture, textures.size);
		return textures.get(texture)!;
	};
	const seen = ({ position: p, rotation: r, scale, scaledWidth }: XrImageDetail) =>
		deck.seen(Float64Array.of(p.x, p.y, p.z, r.x, r.y, r.z, r.w, scale, scaledWidth, target.widthFactor), performance.now());
	const lens = () => {
		const [pixelRectWidth, pixelRectHeight] = size();
		XR8.XrController.updateCameraProjectionMatrix({ cam: { pixelRectWidth, pixelRectHeight, nearClipPlane: NEAR, farClipPlane: FAR } });
	};
	let camera: { video: HTMLVideoElement; said: ReturnType<typeof watch> } | null = null;

	return new Promise((resolve, reject) => {
		const module: FrameModule = {
			name: 'way-b',
			onStart: () => {
				lens();
				resolve(() => XR8.stop());
			},
			onCanvasSizeChange: lens,
			onCameraStatusChange: ({ status, reason, stream, video }) => {
				const opened = status === 'hasStream' ? stream?.getVideoTracks()[0] : undefined;
				if (opened) void applyCameraDefaults(opened);
				if (status === 'hasVideo' && video) {
					camera = { video, said: watch(video) };
					deck.mark('camera', performance.now());
				}
				if (status === 'failed') reject(new Error(`no camera: ${reason ?? 'failed'}`));
			},
			onException: (error) => {
				console.error('[way-b]', error);
				deck.event(`error: ${error instanceof Error ? error.message : String(error)}`, performance.now());
				reject(error);
			},
			onUpdate: ({ processCpuResult: { reality } }) => {
				if (!reality?.intrinsics || !reality.realityTexture) return;
				const { position: p, rotation: r } = reality;
				deck.pose(number(reality.realityTexture), Float64Array.of(p.x, p.y, p.z, r.x, r.y, r.z, r.w, ...reality.intrinsics), performance.now());
			},
			onRender: () => {
				if (camera) deck.picture(camera.video, camera.said.count, camera.said.taken, performance.now());
				deck.frame(frameTime());
			},
			onProcessGpu: ({ frameStartResult: { cameraTexture, videoTime, repeatFrame } }) => {
				if (!repeatFrame) deck.filled(number(cameraTexture), videoTime);
			},
			listeners: [
				{ event: 'reality.imagescanning', process: () => deck.mark('target ready', performance.now()) },
				{ event: 'reality.imagefound', process: ({ detail }) => seen(detail) },
				{ event: 'reality.imageupdated', process: ({ detail }) => seen(detail) },
				{ event: 'reality.imagelost', process: () => deck.unseen(performance.now()) }
			]
		};
		XR8.XrController.configure({ disableWorldTracking: true, imageTargetData: [target.data] });
		XR8.addCameraPipelineModules([...(picture ? [XR8.GlTextureRenderer.pipelineModule()] : []), XR8.XrController.pipelineModule(), module]);
		XR8.run({ canvas, allowedDevices: XR8.XrConfig.device().ANY, cameraConfig: { direction: XR8.XrConfig.camera().BACK } });
	});
}
