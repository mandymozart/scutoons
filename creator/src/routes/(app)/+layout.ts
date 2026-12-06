import { loadContentCore } from '@scutoons/live-deck/content-core';

export async function load() {
	// Keep the root layout available for SvelteKit's error page if wasm is unavailable.
	await loadContentCore({ base: '/live/' });
}
