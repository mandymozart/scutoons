import { untrack } from 'svelte';
import type { Rect } from './floats.ts';

/**
 * Rectangles on the screen (px) the floating panels keep clear of by default – the stage toolbar's pill (#1038). A panel
 * still at its default place starts beside them, a `fill` panel grows only to them; a panel the member places lies where
 * he puts it, over them too. The pill registers its rectangle while it is mounted.
 */
let rects = $state<Record<string, Rect>>({});

export const keepClear = {
	get rects(): readonly Rect[] {
		return Object.values(rects);
	},
	/** `id`'s rectangle now (null: gone) */
	set(id: string, rect: Rect | null): void {
		const was = untrack(() => rects[id]);
		if (!rect) {
			if (was) delete rects[id];
			return;
		}
		if (was && was.x === rect.x && was.y === rect.y && was.w === rect.w && was.h === rect.h) return;
		rects[id] = rect;
	}
};
