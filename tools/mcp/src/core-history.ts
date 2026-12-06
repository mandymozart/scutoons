// deck-core's rules for the MCP (#687 history, #1168 content): the same wasm module the browser deck loads (space-web,
// no GPU), run in Node from files on this machine only: SCUTOONS_CORE_DIR, or a checkout's shared/live-deck/wasm
// (build:wasm). Nothing is downloaded and run. Nothing of the rules is here.
//
// #1168 (owner): the content core is MANDATORY – `bootContentCore` runs at server start and fails the process when the
// files are missing or the init rejects; the content tools' language / text / name calls go through the installed wasm
// getters (@scutoons/content/core-getters), never a silent TypeScript fallback.
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { historyView, type HistoryExports, type HistoryView } from '@scutoons/content';
import { loadContentCore } from '@scutoons/live-deck/content-core';
import { BUNDLED, ROOT } from './config.ts';

/** no core files on this machine */
export class CoreMissing extends Error {
	constructor() {
		super(
			`the core is not on this machine – set SCUTOONS_CORE_DIR to a folder with space_web.js and space_web_bg.wasm${BUNDLED ? '' : ", or build the checkout's shared/live-deck/wasm (npm run build:wasm -w shared/live-deck)"}`
		);
	}
}

const JS = 'space_web.js';
const WASM = 'space_web_bg.wasm';

/** where the core's files are: a folder holding both, or null */
export function coreDir(env: NodeJS.ProcessEnv = process.env, bundled = BUNDLED): string | null {
	const candidates = [env.SCUTOONS_CORE_DIR, bundled ? undefined : resolve(ROOT, 'shared/live-deck/wasm')];
	return candidates.find((d): d is string => !!d && existsSync(resolve(d, JS)) && existsSync(resolve(d, WASM))) ?? null;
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

/** the core's history rules (the same module bootContentCore installed, loaded once on the first revert) */
export function coreHistory(): () => Promise<HistoryView> {
	let core: Promise<HistoryView> | null = null;
	return () =>
		(core ??= loadContentCore(coreSource())
			// the one space-web module carries the content getters and the history_* exports
			.then((mod) => historyView(mod as unknown as HistoryExports))
			.catch((e) => {
				core = null;
				throw e;
			}));
}
