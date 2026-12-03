<script lang="ts">
	// The variants board's tools on the stage toolbar (T2), handed up through `ontools`: Compare · n – a toggle (C; shown
	// once a card is selected or Compare is open), Show rejected · n (hidden at 0, not remembered), the zoom (its menu: out ·
	// in · back to 100 %; 0 fits) and Add: images or videos for the current shot – the keys' way to what a drop on a band does.
	import type { StageTool, StageToolGroup } from '@scutoons/ui/editor';
	import { m } from '$lib/paraglide/messages.js';
	import { ACCEPT } from '$lib/editor/storyboard-generate.ts';
	import { percent, zoomStep, ZOOM_MAX, ZOOM_MIN } from '$lib/editor/storyboard-board-zoom.ts';
	import type { StoryboardPage } from '$lib/editor/storyboard-page.svelte.ts';

	let { sb, rejected, selected, oncompare, onzoom, onfiles, ontools }: { sb: StoryboardPage; rejected: number; selected: number; oncompare: () => void; onzoom: (z: number) => void; onfiles: (files: File[]) => void; ontools: (groups: StageToolGroup[]) => void } = $props();
	const board = $derived(sb.board);
	let picker = $state<HTMLInputElement>();

	const groups = $derived.by((): StageToolGroup[] => {
		const zoom = percent(board.zoom);
		const tools: StageTool[] = [];
		if (selected || board.compare)
			tools.push({ id: 'compare', icon: 'columns', name: m['storyboard.compare_n']({ n: selected }), label: board.compare ? m['storyboard.compare_close']() : m['storyboard.compare_open_hint']({ n: selected }), key: 'C', on: board.compare, run: oncompare, testid: 'compare-toggle' });
		if (rejected)
			tools.push({ id: 'rejected', icon: 'archive', name: m['storyboard.board_show_rejected']({ n: rejected }), label: m['storyboard.board_show_rejected_hint'](), on: board.showRejected, run: () => (board.showRejected = !board.showRejected), testid: 'show-rejected' });
		tools.push({
			id: 'zoom',
			icon: 'zoom-in',
			name: m['creator.storyboard_tool_zoom'](),
			label: m['creator.storyboard_tool_zoom_at']({ percent: zoom }),
			testid: 'board-zoom',
			more: {
				label: m['storyboard.board_zoom'](),
				readout: zoom,
				kind: 'actions',
				testid: 'board-zoom-menu',
				options: [
					{ id: 'out', name: m['storyboard.board_zoom_out'](), icon: 'zoom-out', disabled: board.zoom <= ZOOM_MIN, run: () => onzoom(zoomStep(board.zoom, -1)), testid: 'board-zoom-out' },
					{ id: 'in', name: m['storyboard.board_zoom_in'](), icon: 'zoom-in', disabled: board.zoom >= ZOOM_MAX, run: () => onzoom(zoomStep(board.zoom, 1)), testid: 'board-zoom-in' },
					{ id: '100', name: '100 %', label: m['storyboard.board_zoom_hint'](), icon: 'square', on: board.zoom === 1, run: () => onzoom(1), testid: 'board-zoom-100' }
				]
			}
		});
		if (sb.current) tools.push({ id: 'add', icon: 'upload', name: m['creator.storyboard_tool_add'](), label: m['storyboard.board_add']({ shot: sb.current }), run: () => picker?.click(), testid: 'board-add' });
		return [{ id: 'board', label: m['creator.storyboard_tool_board'](), kind: 'actions', icon: 'grid', testid: 'board-tools', tools }];
	});
	$effect(() => ontools(groups));
	$effect(() => () => ontools([]));
</script>

<input bind:this={picker} type="file" accept={ACCEPT} multiple hidden onchange={(e) => { onfiles([...(e.currentTarget.files ?? [])]); e.currentTarget.value = ''; }} data-testid="board-add-input" />
