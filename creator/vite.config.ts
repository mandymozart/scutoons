import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { sveltekit } from '@sveltejs/kit/vite';
import { cdnFonts } from '@scutoons/tokens/vite';
import { defineConfig } from 'vite';
import paraglide from './paraglide.config.js';
import ports from '../shared/dev-ports.json' with { type: 'json' };
import { kitTimelineFiles } from './vite/kit-timeline-files.ts';

// Dev: paraglide as one module per locale instead of one per message (the dev server would otherwise serve 200–380
// message files one by one before the first render, agents/PERFORMANCE.md). Builds use the same layout (+2 KB gzip) so a
// build never swaps the modules under a running dev server (it used to break the dev apps until a restart).
export default defineConfig(({ command }) => ({
	plugins: [
		kitTimelineFiles(),
		cdnFonts(), // @font-face from the CDN (VITE_CDN_URL), the bundled copy as fallback
		sveltekit(),
		paraglideVitePlugin({ ...paraglide, outputStructure: 'locale-modules' })
	],
	server: {
		// local dev port: shared/dev-ports.json (the single source of truth)
		port: ports.creator,
		strictPort: true,
		// 127.0.0.1, not the default `localhost` (= ::1 alone on Windows; Firefox then loses Vite's HMR socket – viewer/vite.config.ts)
		host: '127.0.0.1',
		// shared workspace packages (@scutoons/*) are linked source folders outside the app (fonts, svelte files)
		fs: { allow: ['../shared'] }
	},
	preview: {
		port: ports.creator,
		strictPort: true
	},
	// the workspace packages are sources (.css, .ts): the dev server would hand them to Node when it renders /docs on the server
	ssr: command === 'serve' ? { noExternal: [/^@scutoons\//] } : undefined
}));
