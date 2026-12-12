import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { sveltekit } from '@sveltejs/kit/vite';
import { cdnFonts } from '@scutoons/tokens/vite';
import { readFileSync } from 'node:fs';
import { defineConfig } from 'vite';
import { wayB } from './vite/way-b.ts';
import { xr8Engine } from './vite/xr8-engine.ts';
import { xrSlam } from './vite/xr-slam.ts';
import paraglide from './paraglide.config.js';
import ports from '../shared/dev-ports.json' with { type: 'json' };

/**
 * The Live pages cross-origin isolated in dev too (#198, shared/live-core README "Production headers" – production:
 * static/.htaccess): /live/… documents and the bundled workers get COOP + COEP, so live-core's audio ring can share
 * memory. `credentialless`: the page's own no-cors pictures keep loading.
 */
const liveIsolation = {
	name: 'scutoons-live-isolation',
	configureServer(server: { middlewares: { use: (f: (req: { url?: string }, res: { setHeader: (k: string, v: string) => void }, next: () => void) => void) => void } }) {
		server.middlewares.use((req, res, next) => {
			const path = (req.url ?? '').replace(/^\/(de|en)(?=\/)/, '');
			if (path.startsWith('/live/') || /[?&]worker/.test(path) || path.includes('/live-core/src/')) {
				res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
				res.setHeader('Cross-Origin-Embedder-Policy', 'credentialless');
			}
			next();
		});
	}
};

/**
 * LAN mode (`npm run dev:lan`, scripts/dev/lan.mjs; owner 2026-10-31: "test on the phone without pushing"): HTTPS with
 * a self-signed certificate for the LAN address (a phone needs a secure context for the audio worklet, shared memory and
 * WebGPU), on every interface, and the production API plus the local relay through this server, so the phone
 * talks to one origin: /api → api.scutoons.com, /relay/… → the relay on this machine (wss from the page).
 */
const lan = process.env.SCUTOONS_LAN_CERT
	? {
			host: true,
			https: { key: readFileSync(`${process.env.SCUTOONS_LAN_CERT}.key`), cert: readFileSync(`${process.env.SCUTOONS_LAN_CERT}.crt`) },
			proxy: {
				'/api': { target: 'https://api.scutoons.com', changeOrigin: true },
				'/relay': { target: process.env.SCUTOONS_LAN_RELAY ?? 'ws://127.0.0.1:7070', ws: true, rewrite: (p: string) => p.replace(/^\/relay/, '') }
			}
		}
	: {};

// Dev: paraglide as one module per locale instead of one per message (the dev server would otherwise serve 200–380
// message files one by one before the first render, agents/PERFORMANCE.md). Builds use the same layout (+2 KB gzip) so a
// build never swaps the modules under a running dev server (it used to break the dev apps until a restart).
export default defineConfig(({ command }) => ({
	// the service worker's kill switch (agents/research/PWA.md "Kill switch"): a build with VITE_SW=off registers no
	// worker, and its service-worker.js removes itself and its caches from every device that had one. Also seen by the
	// service worker's own build (SvelteKit passes `define` on).
	define: { __SW_OFF__: JSON.stringify(process.env.VITE_SW === 'off') },
	plugins: [
		liveIsolation,
		xr8Engine(), // the image tracking's prebuilt files at /xr8/ (the XR mode loads them on its first start)
		wayB(), // the way-B measurement at /way-b, dev server only
		xrSlam(), // the #848 SLAM sandbox at /xr-slam, dev server only
		cdnFonts(), // @font-face from the CDN (VITE_CDN_URL), the bundled copy as fallback
		sveltekit(),
		paraglideVitePlugin({ ...paraglide, outputStructure: 'locale-modules' })
	],
	server: {
		// local dev port: shared/dev-ports.json (the single source of truth)
		port: ports.viewer,
		strictPort: true,
		// 127.0.0.1, not the default `localhost`: on Windows Node resolves that to ::1 alone, and Firefox then opens the
		// page but not Vite's HMR socket (ws://localhost:…, which it tries on 127.0.0.1). Every browser reaches 127.0.0.1
		// under the name localhost. The LAN mode below overrides this with every interface.
		host: '127.0.0.1',
		// shared workspace packages (@scutoons/*) are linked source folders outside the app (fonts, svelte files)
		fs: { allow: ['../shared'] },
		...lan
	},
	preview: {
		port: ports.viewer,
		strictPort: true
	}
}));
