// places.ts: deck-core's jump places (the ids of the webtoon scenes a chapter's webtoon reads) from the wasm the page
// loads (the same module the deck loads: once per page, as wasm, no GPU). No rule here.
import { spaceModule } from './space.ts';

export interface PlacesView {
	/** a chapter document's jump places */
	jumpLabels(chapter: unknown): string[];
}

interface PlacesExports {
	jump_labels(chapter: string): string[];
}

/** the core's jump places from the wasm at `base` */
export async function loadPlaces(base: string): Promise<PlacesView> {
	const mod = (await spaceModule(base)) as unknown as PlacesExports;
	return { jumpLabels: (chapter) => mod.jump_labels(JSON.stringify(chapter ?? {})) };
}
