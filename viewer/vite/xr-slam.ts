import { existsSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';

const PAGE_BASE = '/xr-slam';
const BINARY_BASE = '/xr8-binary/';
const PAGE = new URL('../../shared/xr-engine/slam/', import.meta.url);
const TYPES: Record<string, string> = {
	'.js': 'text/javascript; charset=utf-8',
	'.wasm': 'application/wasm',
	'.tflite': 'application/octet-stream',
	'.glb': 'model/gltf-binary',
	'.svg': 'image/svg+xml',
	'.txt': 'text/plain; charset=utf-8',
	'': 'text/plain; charset=utf-8'
};

/** the closed package's folder: the app's own node_modules, else the workspace's hoisted one; absent until the owner installs it */
function binaryFolder(): string | null {
	const found = [
		'../node_modules/@8thwall/engine-binary/',
		'../../node_modules/@8thwall/engine-binary/'
	]
		.map((path) => fileURLToPath(new URL(path, import.meta.url)))
		.find((folder) => existsSync(folder));
	return found ?? null;
}

function binaryFile(name: string): string | null {
	const folder = binaryFolder();
	if (!folder) return null;
	const dist = resolve(folder, 'dist');
	// the chunk and the files it names are served byte for byte; never rewritten, never bundled
	const file = normalize(join(dist, name));
	return file.startsWith(dist + sep) && existsSync(file) ? file : null;
}

/**
 * The #848 SLAM sandbox at /xr-slam: dev server only, in no build and no reader route. The closed
 * `@8thwall/engine-binary` files are optional local input at /xr8-binary/ (the licence does not go into the repository).
 */
export function xrSlam(): Plugin {
	return {
		name: 'scutoons-xr-slam',
		apply: 'serve',
		// the page's one npm import, prepared with the rest: found late it would change under an open page
		config: () => ({ optimizeDeps: { include: ['three'] } }),
		configureServer(server) {
			server.middlewares.use(async (req, res, next) => {
				const path = (req.url ?? '').split('?')[0];
				try {
					if (path === PAGE_BASE || path === `${PAGE_BASE}/`) {
						const main = `/@fs/${fileURLToPath(new URL('main.ts', PAGE)).replaceAll('\\', '/').replace(/^\//, '')}`;
						res.setHeader('Content-Type', 'text/html; charset=utf-8');
						return res.end(
							(await readFile(new URL('index.html', PAGE), 'utf8')).replace('%main%', main)
						);
					}
					if (path === '/xr-slam-target.svg') {
						res.setHeader('Content-Type', 'image/svg+xml');
						res.setHeader('Cache-Control', 'no-store');
						return res.end(await readFile(new URL('target.svg', PAGE), 'utf8'));
					}
					if (path === '/xr-slam-binary-status') {
						res.setHeader('Content-Type', 'application/json; charset=utf-8');
						return res.end(JSON.stringify({ present: binaryFile('xr-slam.js') !== null }));
					}
					if (!path.startsWith(BINARY_BASE)) return next();
					const name = decodeURIComponent(path.slice(BINARY_BASE.length));
					if (!name || name.includes('..') || name.startsWith('/') || name.startsWith('\\')) {
						res.statusCode = 404;
						return res.end('not found');
					}
					// /xr8-binary/LICENSE names the package's top-level agreement; everything else is inside dist/
					const file =
						name === 'LICENSE' && binaryFolder() && existsSync(join(binaryFolder()!, 'LICENSE'))
							? join(binaryFolder()!, 'LICENSE')
							: binaryFile(name);
					if (!file) {
						res.statusCode = 404;
						res.setHeader('Content-Type', 'text/plain; charset=utf-8');
						return res.end(
							`${name} is missing: @8thwall/engine-binary is not installed locally. ` +
								'The owner installs it with `npm install @8thwall/engine-binary@1.0.0 --no-save`; the sandbox serves its files unmodified.'
						);
					}
					res.setHeader('Content-Type', TYPES[extname(file)] ?? 'application/octet-stream');
					res.end(req.method === 'HEAD' ? undefined : await readFile(file));
				} catch (error) {
					next(error);
				}
			});
		}
	};
}
