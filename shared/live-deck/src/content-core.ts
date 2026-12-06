// content-core.ts (#1168 C2): the pure space-web loader for the content getters – the same wasm the deck's stage
// loads, but without the canvas / codec / device init (`video_install` stays with the stage's `spaceModule`). The
// app's bootstrap awaits this BEFORE eager sync consumers evaluate; the initialized module is installed into
// @scutoons/content's `core()` so the thin getters run synchronously afterwards. Concurrent callers share the one
// init; bad glue or wasm bytes reject (a retry starts a fresh init) – never a silent half-initialized core.
import { installCore, type ContentCoreExports } from '@scutoons/content';

export interface ContentCoreSource {
	/** browser: the folder URL holding space_web.js / space_web_bg.wasm (ends with /) */
	base?: string;
	/** Node / CLI / tests: the glue module specifier (file URL or path); default '../wasm/space_web.js' */
	glue?: string;
	/** Node / CLI / tests: the space_web_bg.wasm bytes; required when no base is given */
	bytes?: Uint8Array;
}

let pending: Promise<ContentCoreExports> | undefined;

/**
 * Load the space-web glue, instantiate the wasm once and install the content getters. The resolved module is the
 * same promise for every concurrent caller; a rejection clears the slot so the next call retries.
 */
export function loadContentCore(source: ContentCoreSource = {}): Promise<ContentCoreExports> {
	pending ??= (async () => {
		const glue = source.glue ?? (source.base ? `${source.base}space_web.js` : '../wasm/space_web.js');
		const mod = (await import(/* @vite-ignore */ glue)) as {
			default: (input: { module_or_path: unknown }) => Promise<unknown>;
		} & ContentCoreExports;
		if (source.base) await mod.default({ module_or_path: `${source.base}space_web_bg.wasm` });
		else if (source.bytes) await mod.default({ module_or_path: source.bytes });
		else throw new Error('content core: no wasm source – pass base (browser) or bytes (Node)');
		installCore(mod);
		return mod;
	})();
	pending.catch(() => {
		pending = undefined;
	});
	return pending;
}
