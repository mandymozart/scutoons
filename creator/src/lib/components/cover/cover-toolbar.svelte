<script lang="ts">
	import { StageToolbar, itemCell, type StageToolGroup } from '@scutoons/ui/editor';
	import { shell } from '$lib/shell/shell.svelte.ts';
	import { ITEM_VIEW } from '$lib/shell/stage.ts';
	import { m } from '$lib/paraglide/messages.js';

	/**
	 * The cover editor's tools on the stage toolbar (T2), at the top centre of the cell the Cover shows through.
	 * **Lettering**: the persisted Off / Default / Custom mode – the same document write the bar's Segmented made (a
	 * document edit, not a view preference).
	 */
	let {
		mode,
		onmode
	}: {
		mode: 'off' | 'default' | 'custom';
		onmode: (mode: 'off' | 'default' | 'custom') => void;
	} = $props();

	let winW = $state(1440);
	let winH = $state(900);
	const cell = $derived(shell.floats && shell.full !== ITEM_VIEW ? itemCell(shell.floats.stage, { x: 0, y: 0, w: winW, h: winH }, (v) => shell.available.has(v) && v !== shell.full) : null);

	const groups = $derived.by((): StageToolGroup[] => [
		{
			id: 'mode',
			label: m['creator.cover_mode'](),
			kind: 'radio',
			testid: 'tools-mode',
			tools: [
				{ id: 'off', icon: 'eye-off', name: m['creator.cover_mode_off'](), on: mode === 'off', run: () => onmode('off'), testid: 'cover-mode-off' },
				{ id: 'default', icon: 'type', name: m['creator.cover_mode_default'](), on: mode === 'default', run: () => onmode('default'), testid: 'cover-mode-default' },
				{ id: 'custom', icon: 'edit-3', name: m['creator.cover_mode_custom'](), on: mode === 'custom', run: () => onmode('custom'), testid: 'cover-mode-custom' }
			]
		}
	]);
</script>

<svelte:window bind:innerWidth={winW} bind:innerHeight={winH} />

<!-- the Cover page's nearest positioned ancestor is the shell's fixed stage: while the cell the Cover shows through
     touches the bar, the lane reads --stage-top from here so the bar lands under the workspace bar, not under it -->
<div class="cover-toolbar" style:--stage-top={cell && cell.y >= 1 ? '0rem' : 'var(--shell-top, 0rem)'}>
	<StageToolbar label={m['creator.cover_tool_tools']()} {groups} {cell} />
</div>
