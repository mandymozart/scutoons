// The admin is a client-only SPA: session (localStorage) and role gate decide what renders.
export const ssr = false;
export const prerender = false;
export const csr = true;

import { loadContentCore } from '@scutoons/live-deck/content-core';

export async function load() {
	// The content core (#1168): the wasm-backed getters install here, before any consumer evaluates; a failed load
	// fails the layout (mandatory bootstrap – no TS fallback).
	await loadContentCore({ base: '/live/' });
}
