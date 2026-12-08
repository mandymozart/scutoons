import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';

const BASE = '/way-b';
const PAGE = new URL('../../shared/xr-engine/way-b/', import.meta.url);
/** git-ignored: the wasm build (`npm run build:wasm -w shared/live-deck -- --way-b`) and the poster's picture */
const LOCAL = new URL('../../shared/live-deck/wasm/way-b/', import.meta.url);
const TYPES: Record<string, string> = { 'space_web.js': 'text/javascript', 'space_web_bg.wasm': 'application/wasm', 'poster.webp': 'image/webp' };

/** The way-B measurement page at /way-b (agents/research/XR-WAY-B-TEST.md): the dev server only, in no build and no route. */
export function wayB(): Plugin {
	return {
		name: 'scutoons-way-b',
		apply: 'serve',
		// the page's one npm import, prepared with the rest: found late it would change under an open page
		config: () => ({ optimizeDeps: { include: ['three'] } }),
		configureServer(server) {
			server.middlewares.use(BASE, async (req, res, next) => {
				const name = (req.url ?? '').split('?')[0].replace(/^\//, '');
				try {
					if (!name) {
						const main = `/@fs/${fileURLToPath(new URL('main.ts', PAGE)).replaceAll('\\', '/').replace(/^\//, '')}`;
						res.setHeader('Content-Type', 'text/html; charset=utf-8');
						return res.end((await readFile(new URL('index.html', PAGE), 'utf8')).replace('%main%', main));
					}
					if (!Object.hasOwn(TYPES, name)) return next();
					const data = await readFile(new URL(name, LOCAL));
					res.setHeader('Content-Type', TYPES[name]);
					res.end(data);
				} catch (error) {
					if ((error as NodeJS.ErrnoException).code !== 'ENOENT') return next(error);
					res.statusCode = 404;
					res.end(`${name} is missing in shared/live-deck/wasm/way-b/ (agents/research/XR-WAY-B-TEST.md)`);
				}
			});
		}
	};
}
