import { readFile } from 'node:fs/promises';
import type { Plugin } from 'vite';

const BASE = '/kit-wasm/';
const FOLDER = new URL('../../shared/live-deck/wasm/kit/', import.meta.url);
const files = new Map([
	['timeline_sample.js', 'text/javascript'],
	['timeline_sample_bg.wasm', 'application/wasm']
]);

/** Serve the opt-in /kit build during development. These files stay outside creator/static. */
export function kitTimelineFiles(): Plugin {
	return {
		name: 'scutoons-kit-timeline-files',
		apply: 'serve',
		configureServer(server) {
			server.middlewares.use(BASE, async (req, res, next) => {
				const name = (req.url ?? '').split('?')[0].slice(1);
				const type = files.get(name);
				if (!type) return next();
				try {
					const data = await readFile(new URL(name, FOLDER));
					res.setHeader('Content-Type', type);
					res.end(data);
				} catch (error) {
					if ((error as NodeJS.ErrnoException).code !== 'ENOENT') return next(error);
					res.statusCode = 404;
					res.end('Build the timeline sample with npm run build:wasm -w shared/live-deck -- --kit-timeline');
				}
			});
		}
	};
}
