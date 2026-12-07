import { api } from '$lib/api.ts';
import { incomingJumps, variablesElsewhere } from '@scutoons/content/core-getters';
import type { FlowIndex } from '@scutoons/content';

/** Which documents unlock each map place; null when the server's flow index is unavailable. */
export async function loadPlaceUnlocks(): Promise<Record<string, string[]> | null> {
	try {
		const index = await api.get<FlowIndex>('/creator/flow-index');
		return index.placeUnlocks ?? {};
	} catch {
		return null;
	}
}

/** Cross-toon jumps and variables from the server's flow index. */
export async function loadIncoming(toon: string): Promise<{ chapters: number[]; labels: string[]; elsewhere: { sets: string[]; reads: string[] } }> {
	try {
		const index = await api.get<FlowIndex>('/creator/flow-index');
		return { ...incomingJumps(index, toon), elsewhere: variablesElsewhere(index, toon) };
	} catch {
		return { chapters: [], labels: [], elsewhere: { sets: [], reads: [] } };
	}
}
