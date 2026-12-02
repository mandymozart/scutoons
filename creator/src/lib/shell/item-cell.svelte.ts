import { innerHeight, innerWidth } from 'svelte/reactivity/window';
import { itemCell } from '@scutoons/ui/editor';
import { shell } from './shell.svelte.ts';
import { ITEM_VIEW } from './stage.ts';

/** The free stage cell the item's view shows through (screen px), where its stage toolbar sits; null while that view is full or the stage has no free cell. */
export const stageItemCell = () =>
	shell.floats && shell.full !== ITEM_VIEW
		? itemCell(shell.floats.stage, { x: 0, y: 0, w: innerWidth.current ?? 1440, h: innerHeight.current ?? 900 }, (v) => shell.available.has(v) && v !== shell.full)
		: null;
