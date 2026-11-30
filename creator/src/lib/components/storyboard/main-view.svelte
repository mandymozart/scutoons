<script lang="ts">
	// The Storyboard page's main view: two editors behind one switch – the Viewport (the current shot's 3D view,
	// shot-canvas) and Variants (the board: every generation of the picked shots, a band each – variants-canvas). One stage
	// toolbar (T2) at the top centre of the cell: the switch leads, the shown editor's groups follow. V toggles it outside
	// text fields; each step remembers its editor (Generate opens Variants). The Viewport stays mounted under the board
	// (inert while the board is open) – switching back doesn't rebuild the scene.
	import { onDestroy } from 'svelte';
	import { StageToolbar, itemCell, type StageToolGroup } from '@scutoons/ui/editor';
	import { m } from '$lib/paraglide/messages.js';
	import type { StoryboardPage } from '$lib/editor/storyboard-page.svelte.ts';
	import type { Editor } from '$lib/editor/storyboard-board.svelte.ts';
	import { shell } from '$lib/shell/shell.svelte.ts';
	import { ITEM_VIEW } from '$lib/shell/stage.ts';
	import ShotCanvas from '$lib/components/storyboard/shot-canvas.svelte';
	import VariantsCanvas from '$lib/components/storyboard/variants-canvas.svelte';
	import PickedShots from '$lib/components/storyboard/picked-shots.svelte';

	let { sb }: { sb: StoryboardPage } = $props();
	/** several shots picked: the stage shows them side by side (the Viewport stays mounted under them) */
	const side = $derived(sb.picked.length > 1);
	onDestroy(() => sb.board.dispose());

	const typing = (el: Element | null) => !!el?.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="spinbutton"]');
	function onkeydown(e: KeyboardEvent) {
		if (e.ctrlKey || e.metaKey || e.altKey || e.repeat || e.defaultPrevented || typing(document.activeElement) || document.querySelector('dialog[open]')) return;
		if (e.key !== 'v' && e.key !== 'V') return;
		sb.board.toggleEditor();
		e.preventDefault();
	}

	let viewTools = $state<StageToolGroup[]>([]);
	let boardTools = $state<StageToolGroup[]>([]);
	const EDITORS: { id: Editor; icon: string; name: () => string; label: () => string }[] = [
		{ id: 'viewport', icon: 'box', name: () => m['storyboard.editor_viewport'](), label: () => m['storyboard.editor_viewport_hint']() },
		{ id: 'variants', icon: 'grid', name: () => m['storyboard.editor_variants'](), label: () => m['storyboard.editor_variants_hint']() }
	];
	const groups = $derived.by((): StageToolGroup[] => [
		{
			id: 'editor',
			label: m['storyboard.editor_switch'](),
			kind: 'radio',
			testid: 'editor-switch',
			tools: EDITORS.map((e) => ({ id: e.id, icon: e.icon, name: e.name(), label: e.label(), on: sb.board.editor === e.id, run: () => sb.board.setEditor(e.id), testid: `editor-${e.id}` }))
		},
		...(sb.board.open ? boardTools : side ? [] : viewTools)
	]);

	let winW = $state(1440);
	let winH = $state(900);
	const cell = $derived(shell.floats && shell.full !== ITEM_VIEW ? itemCell(shell.floats.stage, { x: 0, y: 0, w: winW, h: winH }, (v) => shell.available.has(v) && v !== shell.full) : null);
</script>

<svelte:window {onkeydown} bind:innerWidth={winW} bind:innerHeight={winH} />

<div class="main" data-testid="main-view">
	<div class="room">
		<div class="viewport" inert={sb.board.open || side} class:hidden={side && !sb.board.open}>
			<ShotCanvas {sb} ontools={(g) => (viewTools = g)} />
		</div>
		{#if side && !sb.board.open}
			<PickedShots {sb} />
		{/if}
		{#if sb.board.open}
			<VariantsCanvas {sb} ontools={(g) => (boardTools = g)} />
		{/if}
	</div>
	<StageToolbar label={m['creator.storyboard_tool_bar']()} {groups} {cell} />
</div>

<style>
	/* the toolbar's lane measures from the main's top, not the stage's */
	.main {
		--stage-top: 0rem;
		position: relative;
		height: 100%;
		min-height: 0;
	}
	/* the editors start under the toolbar */
	.room {
		position: absolute;
		inset: calc(var(--control-height) + 1rem) 0 0 0;
	}
	.viewport {
		height: 100%;
		min-height: 0;
	}
	.viewport.hidden {
		visibility: hidden;
	}
</style>
