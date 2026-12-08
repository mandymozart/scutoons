// deck-core's rules for the MCP (#687 history, #1168 content): the same wasm module the browser deck loads (space-web,
// no GPU), run in Node from files on this machine only: SCUTOONS_CORE_DIR, else the extension's own server/core/ copy
// (bundled) or a checkout's shared/live-deck/wasm (build:wasm). Nothing is downloaded and run. Nothing of the rules is here.
//
// #1168 (owner): the content core is MANDATORY – `bootContentCore` runs at server start and fails the process when the
// files are missing or the init rejects; the content tools' language / text / name calls go through the installed wasm
// getters (@scutoons/content/core-getters), never a silent TypeScript fallback.
import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { canvasView, historyView, type CanvasExports, type CanvasView, type HistoryExports, type HistoryView } from '@scutoons/content';
import { loadContentCore } from '@scutoons/live-deck/content-core';
import { BUNDLED, ROOT } from './config.ts';

/** no core files on this machine */
export class CoreMissing extends Error {
	constructor() {
		super(
			`the core is not on this machine – set SCUTOONS_CORE_DIR to a folder with space_web.js and space_web_bg.wasm${BUNDLED ? ' (or reinstall the extension, which carries it in server/core/)' : ", or build the checkout's shared/live-deck/wasm (npm run build:wasm -w shared/live-deck)"}`
		);
	}
}

const JS = 'space_web.js';
const WASM = 'space_web_bg.wasm';

/** the folder of the running module: in a bundle that is index.mjs's (scripts/build.mjs ships the core next to it in core/) */
const HERE = dirname(fileURLToPath(import.meta.url));

const complete = (d: string | undefined): d is string => !!d && existsSync(resolve(d, JS)) && existsSync(resolve(d, WASM));

/**
 * where the core's files are: a folder holding both, or null. Order: SCUTOONS_CORE_DIR (the explicit override), then –
 * bundled – the copy the extension ships next to index.mjs (<here>/core, scripts/build.mjs), else the checkout's
 * shared/live-deck/wasm.
 */
export function coreDir(env: NodeJS.ProcessEnv = process.env, bundled = BUNDLED, here = HERE): string | null {
	const override = env.SCUTOONS_CORE_DIR;
	const candidates = [override, bundled ? resolve(here, 'core') : resolve(ROOT, 'shared/live-deck/wasm')];
	const found = candidates.find(complete) ?? null;
	if (override && found !== override)
		console.error(`scutoons-mcp: SCUTOONS_CORE_DIR=${override} lacks ${JS} or ${WASM}${found ? ` – using ${found} instead` : ''}`);
	return found;
}

/** the Node source for the one content-core init (glue module + wasm bytes); CoreMissing when there is no folder */
function coreSource(): { glue: string; bytes: Uint8Array } {
	const dir = coreDir();
	if (!dir) throw new CoreMissing();
	return { glue: pathToFileURL(resolve(dir, JS)).href, bytes: readFileSync(resolve(dir, WASM)) };
}

/**
 * The mandatory bootstrap (#1168): instantiates space-web once and installs its content getters into
 * @scutoons/content's `core()`. Rejects with CoreMissing (no files) or the init error – the caller exits, the content
 * tools never see a TypeScript fallback.
 */
export async function bootContentCore(): Promise<void> {
	await loadContentCore(coreSource());
}

/** a view over the one space-web module bootContentCore installed, loaded once on its first use (a failed load retries) */
function coreView<T>(wrap: (mod: unknown) => T): () => Promise<T> {
	let core: Promise<T> | null = null;
	return () =>
		(core ??= loadContentCore(coreSource())
			.then(wrap)
			.catch((e) => {
				core = null;
				throw e;
			}));
}

/** the core's history rules (#687): the history_* exports of the one module */
export const coreHistory = () => coreView((mod) => historyView(mod as HistoryExports));

/** the core's canvas driver (#1186): its `story_canvas` export */
export const coreCanvas = () => coreView((mod) => canvasView(mod as CanvasExports));
