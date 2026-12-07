import { stageCanvas, type SpaceModule } from './space.ts';
import type { SceneOptions, SceneView } from './scene-stage.ts';
// published.ts (#246): the browser deck's side of a published scene (`?scene=scene:<id>`) – the core's loader (deck-space
// published.rs, through fetched.rs) asks for its document and scene-content; here only the fetches and their answers.
// #520: in a session it listens – its link (deck-space published.rs `CastLink`, space-web `SceneLink`) runs on a socket
// of its own; what the cast words and story events do is the core's.
import { RelaySocket, type RelayCoreView } from './client.ts';

/** #246: the published scene's side of the view (space-web `SceneView`): its loader's asks and their answers */
export interface PublishedView {
	scene_asks(): unknown[];
	scene_answer(key: string, status: number, body: string): void;
	/** #520: its link to the session at `relay` (named `nick`) – a relay core for the socket (`SceneLink`); undefined: no
	 *  relay named, or no published scene */
	join_scene(relay: string, nick: string): unknown;
}

/** #520: the published scene joins the session at `relay` ("" or none: it plays alone) – the socket under its link */
export function joinScene(view: PublishedView, relay = '', nick = ''): RelaySocket | null {
	const link = view.join_scene(relay, nick);
	if (!link) return null;
	const socket = new RelaySocket(link as RelayCoreView, {});
	socket.start();
	return socket;
}

/** #246: what the core's scene loader asked for (the document, scene-content) – its status and body back (0: unreachable);
 *  #520: what the scene's link says goes out */
export function fetchSceneAsks(host: { view: PublishedView; stopped: boolean; scene?: RelaySocket | null }, api: string) {
	host.scene?.run();
	const asked = host.view.scene_asks();
	for (let i = 0; i + 1 < asked.length; i += 2) void fetchSceneAsk(host, api, asked[i] as string, asked[i + 1] as string);
}

async function fetchSceneAsk(host: { view: PublishedView; stopped: boolean }, api: string, key: string, path: string) {
	let status = 0;
	let body = '';
	try {
		const r = await fetch(api + path, { credentials: 'omit' });
		status = r.status;
		body = await r.text();
	} catch {
		// the network is gone: status 0
	}
	if (!host.stopped) host.view.scene_answer(key, status, body);
}

export interface PickView { play_pick(chapter: string, by: string, representation: string): void }

function startPick(view: PickView & { free(): void }, canvas: HTMLCanvasElement, pick: {chapter: string; by: string; representation: string}) {
	try { view.play_pick(pick.chapter, pick.by, pick.representation); }
	catch (why) { view.free(); canvas.remove(); throw why; }
}

/** Start the selected scene or pick on the browser deck. */
export async function createSceneView(mod: SpaceModule, o: SceneOptions) {
	let canvas = stageCanvas(o);
	let view: SceneView;
	try {
		view = await mod.SceneView.create(canvas, o.scene ?? '', o.prefer ?? 'auto');
	} catch (e) {
		if (o.prefer === 'webgl2') throw e;
		console.warn('scene: WebGPU failed, WebGL2 instead', e);
		canvas.remove();
		canvas = stageCanvas(o);
		view = await mod.SceneView.create(canvas, o.scene ?? '', 'webgl2');
	}
	if (o.pick) startPick(view, canvas, o.pick);
	return { canvas, view };
}
