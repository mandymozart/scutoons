import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { readFileSync } from 'node:fs';
import { gitSha } from '../deploy/version.mjs';

const pkg = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8'));
// one build time per build: the config is loaded more than once – all must agree on the name
process.env.SCUTOONS_BUILD_ID ??= Date.now().toString(36);

/** @type {import('@sveltejs/kit').Config} */
const config = {
	preprocess: vitePreprocess(),
	// single-page app: every route is rendered in the browser (session + role gate), index.html as fallback
	kit: {
		adapter: adapter({ fallback: 'index.html' }),
		// every build a new version
		version: { name: `${pkg.version}-${gitSha().slice(0, 12)}-${process.env.SCUTOONS_BUILD_ID}`, pollInterval: 60_000 },
		// pollInterval: an open tab learns of a new build within a minute (routes/+layout.svelte reloads on its next navigation)
	}
};

export default config;
