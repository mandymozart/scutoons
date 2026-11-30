<script lang="ts">
	import { StageToolbar, itemCell, type StageToolGroup } from '@scutoons/ui/editor';
	import { m } from '$lib/paraglide/messages.js';
	import { GRID_SIZES, type ChapterView } from '$lib/editor/chapter-state.svelte.ts';
	import type { Tool } from '$lib/components/slice/slice-canvas.svelte';
	import { exprContext } from '$lib/editor/expr-context.svelte.ts';
	import { SAMPLE_READERS, type SampleReaderId } from '$lib/editor/sample-readers.ts';
	import { shell } from '$lib/shell/shell.svelte.ts';
	import { ITEM_VIEW } from '$lib/shell/stage.ts';

	/**
	 * The slice editor's tools on the stage toolbar (T2), at the top centre of the cell the Chapter shows through.
	 * **View**: the grid (pressed = snap on, its size in the corner; a hold, right click, the size or → open the sizes), the
	 * zoom's steps, the strip's seams and, with texts holding `{…}`, the sample-reader preview. **Content**: the canvas
	 * tools, each tied to its inspector tab. All of it is view state – nothing here edits the document.
	 */
	let { view, expressions = false }: { view: ChapterView; expressions?: boolean } = $props();

	const SAMPLE_WORDS: Record<SampleReaderId | 'written', () => string> = {
		written: () => m['creator.expr_sample_written'](),
		guest: () => m['creator.expr_sample_guest'](),
		halfway: () => m['creator.expr_sample_halfway'](),
		complete: () => m['creator.expr_sample_complete']()
	};

	const TOOLS: { value: Tool; icon: string; name: () => string; title: () => string }[] = [
		{ value: 'text', icon: 'type', name: () => m['creator.tool_text_name'](), title: () => m['creator.tool_text']() },
		{ value: 'item', icon: 'box', name: () => m['creator.tool_item_name'](), title: () => m['creator.tool_item']() },
		{ value: 'piece', icon: 'shapes', name: () => m['creator.tool_piece_name'](), title: () => m['creator.tool_piece']() },
		{ value: 'sample', icon: 'music', name: () => m['creator.tool_sample_name'](), title: () => m['creator.tool_sample']() },
		{ value: 'event', icon: 'zap', name: () => m['creator.tool_event_name'](), title: () => m['creator.tool_event']() }
	];

	const percent = $derived(Math.round(view.shownZoom * 100));

	let winW = $state(1440);
	let winH = $state(900);
	const cell = $derived(shell.floats && shell.full !== ITEM_VIEW ? itemCell(shell.floats.stage, { x: 0, y: 0, w: winW, h: winH }, (v) => shell.available.has(v) && v !== shell.full) : null);

	const groups = $derived.by((): StageToolGroup[] => {
		const viewGroup: StageToolGroup = {
			id: 'view',
			label: m['creator.canvas_view'](),
			kind: 'toggles',
			icon: 'grid',
			testid: 'tools-view',
			tools: [
				{
					id: 'snap',
					icon: 'grid',
					name: m['creator.canvas_snap'](),
					label: m['creator.canvas_snap_size']({ size: view.gridSize }),
					on: view.snap,
					corner: String(view.gridSize),
					run: () => (view.snap = !view.snap),
					testid: 'snap-toggle',
					more: {
						label: m['creator.canvas_grid_sizes'](),
						kind: 'radio',
						testid: 'grid-sizes',
						options: GRID_SIZES.map((g) => ({
							id: String(g),
							name: String(g),
							label: m['creator.canvas_grid_size'](),
							on: view.snap && view.gridSize === g,
							run: () => {
								view.gridSize = g;
								view.snap = true;
							},
							testid: `grid-size-${g}`
						}))
					}
				},
				{
					id: 'zoom',
					icon: 'zoom-in',
					name: m['creator.canvas_zoom_name'](),
					label: m['creator.canvas_zoom']({ percent }),
					testid: 'canvas-zoom',
					more: {
						label: m['creator.canvas_zoom']({ percent }),
						readout: `${percent} %`,
						kind: 'actions',
						testid: 'canvas-zoom-flyout',
						options: [
							{ id: 'out', name: m['creator.flow_zoom_out'](), icon: 'zoom-out', disabled: view.shownZoom <= 0.5, run: () => view.zoomOut(), testid: 'canvas-zoom-out' },
							{ id: 'in', name: m['creator.flow_zoom_in'](), icon: 'zoom-in', disabled: view.shownZoom >= 3, run: () => view.zoomIn(), testid: 'canvas-zoom-in' },
							{ id: 'fit', name: m['creator.canvas_zoom_fit'](), icon: 'maximize', on: view.zoom === null, run: () => (view.zoom = null), testid: 'canvas-zoom-fit' },
							{ id: '1x', name: '1:1', label: m['creator.canvas_zoom_1x'](), icon: 'square', on: view.zoom === 1, run: () => (view.zoom = 1), testid: 'canvas-zoom-1x' }
						]
					}
				},
				{ id: 'seams', icon: 'scissors', name: m['creator.canvas_seams'](), on: view.seams, run: () => (view.seams = !view.seams), testid: 'seams-toggle' },
				...(expressions
					? [
							{
								id: 'sample',
								icon: 'eye',
								name: m['creator.canvas_preview_name'](),
								label: m['creator.expr_canvas_preview'](),
								on: exprContext.sample !== 'written',
								testid: 'canvas-sample-open',
								more: {
									label: m['creator.expr_preview_as'](),
									kind: 'radio' as const,
									testid: 'canvas-sample',
									options: (['written', ...SAMPLE_READERS] as const).map((id) => ({
										id,
										name: SAMPLE_WORDS[id](),
										on: exprContext.sample === id,
										run: () => (exprContext.sample = id),
										testid: `canvas-sample-${id}`
									}))
								}
							}
						]
					: [])
			]
		};
		const content: StageToolGroup = {
			id: 'content',
			label: m['creator.canvas_content'](),
			kind: 'radio',
			testid: 'tools-content',
			tools: TOOLS.map((t) => ({ id: t.value, icon: t.icon, name: t.name(), label: t.title(), on: view.tool === t.value, run: () => view.setTool(t.value), testid: `tool-${t.value}` }))
		};
		return [viewGroup, content];
	});
</script>

<svelte:window bind:innerWidth={winW} bind:innerHeight={winH} />

<StageToolbar label={m['creator.canvas_tools']()} {groups} {cell} />
