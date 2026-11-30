<script lang="ts">
	import { StageToolbar, type StageToolGroup } from '@scutoons/ui/editor';
	import { stageItemCell } from '$lib/shell/item-cell.svelte.ts';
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

	const cell = $derived(stageItemCell());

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

<!-- the lane sits in the shell's fixed stage: while the Cover's cell reaches the window top, it moves down by the
     workspace bar's height so the toolbar shows below that bar instead of hidden behind it -->
<div class="cover-toolbar" style:--stage-top={cell && cell.y >= 1 ? '0rem' : 'var(--shell-top, 0rem)'}>
	<StageToolbar label={m['creator.cover_tool_tools']()} {groups} {cell} />
</div>
