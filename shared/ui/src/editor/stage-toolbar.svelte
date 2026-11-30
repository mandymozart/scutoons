<script lang="ts">
	import Pill from './pill.svelte';
	import ToolGroup from './tool-group.svelte';
	import { toRem } from './tool-groups.ts';
	import { foldGroups, groupSelected, groupValue, laneInsets, metricsOf, toolOption, type StageToolGroup } from './stage-toolbar.ts';
	import type { Rect } from './floats.ts';
	import { keepClear } from './keep-clear.svelte.ts';

	/**
	 * The stage toolbar (T2): one pill at the top centre of its cell, filled by the workspace with ordered groups. Groups
	 * fold to one button with a menu from the last one on as the cell narrows – the room is the lane's width (the cell
	 * less `--stage-toolbar-aside` on each side, kept for the cell's corner word), observed on the lane, never the window.
	 * `cell` (screen px): the part of the parent its view shows in, when that is less than the parent (a free stage cell).
	 */
	let { label, groups, cell = null }: { label: string; groups: readonly StageToolGroup[]; cell?: Rect | null } = $props();

	let lane = $state<HTMLDivElement>();
	let room = $state(Infinity);
	let measures = $state<ReturnType<typeof metricsOf> | null>(null);

	const px = (value: string) => parseFloat(value) || 0;
	const measure = () => {
		const bar = lane?.firstElementChild;
		if (!bar) return;
		const button = bar.querySelector<HTMLElement>('.tool');
		if (!button) return;
		const pill = getComputedStyle(bar);
		const group = bar.querySelector<HTMLElement>('.tool-group');
		const rule = bar.querySelector<HTMLElement>('.rule');
		measures = metricsOf({
			button: button.getBoundingClientRect().width,
			gap: group ? px(getComputedStyle(group).columnGap) : 0,
			seam: px(pill.columnGap),
			rule: rule ? rule.getBoundingClientRect().width : 0,
			chrome: px(pill.paddingLeft) + px(pill.paddingRight) + px(pill.borderLeftWidth) + px(pill.borderRightWidth)
		});
	};

	$effect(() => {
		if (!lane) return;
		const observer = new ResizeObserver(([entry]) => {
			room = entry.contentRect.width;
			measure();
		});
		observer.observe(lane);
		return () => observer.disconnect();
	});
	let insets = $state({ left: 0, right: 0, top: 0 });
	const rem = (value: number) => toRem(value, parseFloat(getComputedStyle(document.documentElement).fontSize));
	$effect(() => {
		const parent = lane?.offsetParent;
		if (!parent) return;
		const within = cell;
		const place = () => {
			const r = parent.getBoundingClientRect();
			insets = laneInsets({ x: r.x, y: r.y, w: r.width }, within);
		};
		place();
		const observer = new ResizeObserver(place);
		observer.observe(parent);
		return () => observer.disconnect();
	});
	$effect(() => {
		void groups.length;
		measure();
	});

	// the floating panels keep clear of the pill: its rectangle on the screen while it is mounted – only once its groups are
	// measured, so the panels never yield to the narrow first draw (every group folded) and then to the real one
	const clearId = `stage-toolbar-${Math.random().toString(36).slice(2)}`;
	$effect(() => {
		const bar = lane?.firstElementChild;
		if (!bar || !measures) return;
		void insets;
		void expanded;
		const report = () => {
			const r = bar.getBoundingClientRect();
			keepClear.set(clearId, { x: r.x, y: r.y, w: r.width, h: r.height });
		};
		report();
		const observer = new ResizeObserver(report);
		observer.observe(bar);
		// the cell may move without the bar resizing
		const cellParent = lane?.offsetParent;
		if (cellParent) observer.observe(cellParent);
		window.addEventListener('resize', report);
		return () => {
			observer.disconnect();
			window.removeEventListener('resize', report);
		};
	});
	$effect(() => () => keepClear.set(clearId, null));

	const expanded = $derived(measures ? foldGroups(groups, room - 1, measures) : groups.map(() => false));
</script>

<div class="stage-toolbar-lane" bind:this={lane} style:left={rem(insets.left)} style:right={rem(insets.right)} style:--lane-top={rem(insets.top)}>
	<Pill role="toolbar" aria-label={label} data-testid="stage-toolbar">
		{#each groups as group, i (group.id)}
			{#if i > 0}<span class="rule" aria-hidden="true"></span>{/if}
			<span class="slot" data-group={group.id} data-folded={!expanded[i] || undefined}>
				<ToolGroup
					label={group.label}
					options={group.tools.map(toolOption)}
					value={groupValue(group)}
					selected={groupSelected(group)}
					icon={group.icon}
					actions={group.kind === 'actions'}
					expanded={expanded[i]}
					testid={group.testid}
					onchoose={(id) => group.tools.find((t) => t.id === id)?.run?.()}
				/>
			</span>
		{/each}
	</Pill>
</div>

<style>
	/* the lane: the cell's width at its top, less the corner word on each side; only the toolbar takes pointers */
	.stage-toolbar-lane {
		position: absolute;
		z-index: 2;
		top: calc(var(--stage-top, 0rem) + var(--lane-top, 0rem) + 0.5rem);
		display: flex;
		justify-content: center;
		box-sizing: border-box;
		padding: 0 var(--stage-toolbar-aside, 0.5rem);
		pointer-events: none;
	}
	.stage-toolbar-lane > :global(*) {
		pointer-events: auto;
	}
	.slot {
		display: contents;
	}
	.rule {
		flex: none;
		align-self: stretch;
		width: var(--editor-edge);
		margin: var(--kit-inset) 0;
		background: var(--tool-line);
	}
</style>
