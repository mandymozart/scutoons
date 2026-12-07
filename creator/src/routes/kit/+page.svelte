<script lang="ts">
	import { Icon, installTooltips, ScrubNumber } from '@scutoons/ui';
	import UnitNumber from '$lib/components/fields/unit-number.svelte';
	import { readSettings, SETTINGS_KEY } from '$lib/shell/settings.ts';
	import KitStates from '$lib/components/page/kit-states.svelte';
	import KitShell from '$lib/components/page/kit-shell.svelte';
	import KitParts from '$lib/components/page/kit-parts.svelte';
	import KitTimeline from '$lib/components/page/kit-timeline.svelte';
	import KitStory from '$lib/components/page/kit-story.svelte';
	import KitStage from '$lib/components/page/kit-stage.svelte';
	import { at, Button, Floats, FloatingPanels, IconButton, Menu, MenuItem, Pill, PillTabs, Section, Toggle, ToolGroup, ToolMenu, TreeFooter, TreeRow, type PanelSpec, type TabSpec } from '@scutoons/ui/editor';

	// Dev only: the editor kit over a stage – drag a panel by its grip, a tab into another panel or out onto the stage,
	// resize an edge (the neighbours make room), fold by a double-click on the head; reload and the layout is back.
	// States: every component of the kit in its states (kit-states.svelte, then kit-parts.svelte). Shell: the creator's bar and menus (kit-shell.svelte).
	const TABS: TabSpec[] = [
		{ id: 'outline', name: 'Outline', icon: 'list', about: 'The open item’s structure' },
		{ id: 'history', name: 'History', icon: 'clock', about: 'Saved versions' },
		{ id: 'inspector', name: 'Inspector', icon: 'sliders', about: 'Whatever is selected', essential: true },
		{ id: 'log', name: 'Log', icon: 'alert-triangle', about: 'Errors, warnings and what happened' },
		{ id: 'library', name: 'Library', icon: 'grid', about: 'Every asset of the scope', size: { w: 26, h: 18 } },
		{ id: 'info', name: 'Info', icon: 'info', about: 'The control under the pointer' }
	];
	const PANELS: PanelSpec[] = [
		{
			id: 'tools',
			name: 'Tools',
			icon: 'tool',
			about: 'The stage’s tools',
			place: at('top-left', 21, 0),
			size: { w: 'content', h: 'content' },
			min: { w: 3, h: 2 },
			inline: true,
			essential: true
		},
		{ id: 'outline', name: 'Outline', icon: 'list', about: '', place: at('top-left', 0, 0), size: { w: 20, h: 'fill' }, min: { w: 12, h: 8 }, tabs: ['outline', 'history'] },
		{ id: 'inspector', name: 'Inspector', icon: 'sliders', about: '', place: at('top-right', 0, 0), size: { w: 24, h: 'fill' }, min: { w: 16, h: 10 }, tabs: ['inspector', 'log'] },
		{ id: 'library', name: 'Library', icon: 'grid', about: '', place: at('bottom-left', 21, 0), size: { w: 'fill', h: 16 }, min: { w: 20, h: 8 }, tabs: ['library', 'info'] }
	];
	const WORKSPACES = [
		{ id: 'scene', label: 'Scene' },
		{ id: 'character', label: 'Character' },
		{ id: 'states', label: 'States' },
		{ id: 'stage', label: 'Stage' },
		{ id: 'shell', label: 'Shell' },
		{ id: 'timeline', label: 'Timeline' },
		{ id: 'story', label: 'Story' }
	];

	type OutlineKind = 'chapter' | 'slice' | 'entity';
	type OutlineRow = { id: string; label: string; depth: number; type: OutlineKind; icon: string; hint?: string };
	const OUTLINE: OutlineRow[] = [
		{ id: 'chapter', label: 'Chapter 3', depth: 0, type: 'chapter', icon: 'book', hint: 'webtoon' },
		{ id: 'slice-1', label: 'Slice 1', depth: 1, type: 'slice', icon: 'layers', hint: 'vertical' },
		{ id: 'catpope', label: 'Catpope', depth: 2, type: 'entity', icon: 'box', hint: 'character' },
		{ id: 'lantern', label: 'Lantern', depth: 2, type: 'entity', icon: 'box', hint: 'item' },
		{ id: 'slice-2', label: 'Slice 2', depth: 1, type: 'slice', icon: 'layers' },
		{ id: 'slice-3', label: 'Slice 3', depth: 1, type: 'slice', icon: 'layers', hint: 'no lettering' }
	];
	const OUTLINE_KINDS: { id: OutlineKind; label: string }[] = [
		{ id: 'chapter', label: 'Chapter' },
		{ id: 'slice', label: 'Slice' },
		{ id: 'entity', label: 'Entity' }
	];

	function filteredOutline(rows: OutlineRow[], filter: OutlineKind | 'all') {
		if (filter === 'all') return rows;
		const keep = new Set<number>();
		rows.forEach((row, i) => {
			if (row.type !== filter) return;
			keep.add(i);
			let depth = row.depth;
			for (let j = i - 1; j >= 0 && depth > 0; j--) {
				if (rows[j].depth >= depth) continue;
				keep.add(j);
				depth = rows[j].depth;
			}
		});
		return rows.filter((_, i) => keep.has(i));
	}

	let workspace = $state('scene');
	const page = $derived(workspace === 'states' || workspace === 'stage');
	const floats = $derived(new Floats(`kit-${page ? 'scene' : workspace}`, PANELS, TABS));
	// Day / Night and the colour-blind colours only in the creator's Settings (Look): the demo follows what they keep in this browser
	let day = $state(false);
	let colorblind = $state(false);
	// the kit's one tooltip, as in the creator (outside its (app) layout)
	$effect(() => installTooltips());
	$effect(() => {
		try {
			const kept = readSettings(JSON.parse(localStorage.getItem(SETTINGS_KEY) ?? 'null'));
			day = kept.theme === 'day';
			colorblind = kept.colorblind;
		} catch {
			day = false;
		}
	});

	let tool = $state('move');
	let pick = $state<string[]>(['entities']);
	let snap = $state(true);
	let grid = $state<number | undefined>(1);
	let x = $state<number | undefined>(120);
	let y = $state<number | undefined>(40);
	let scale = $state<number | undefined>(1);
	let fade = $state<number | undefined>(1.5);
	let slot = $state<number | undefined>(12.5);
	let visible = $state(true);
	let shadow = $state(false);
	let glow = $state(true);
	let strength = $state<number | undefined>(0.35);
	let outlineFilter = $state<OutlineKind | 'all'>('all');
	let outlinePick = $state('catpope');
	const outlineKinds = $derived(OUTLINE_KINDS.filter((kind) => OUTLINE.some((row) => row.type === kind.id)));
	const visibleOutline = $derived(filteredOutline(OUTLINE, outlineFilter));
	const outlineFilterName = $derived(outlineKinds.find((kind) => kind.id === outlineFilter)?.label ?? 'All');
</script>

<svelte:head><title>Editor kit</title></svelte:head>

<div class="kit sc-tool sc-desktop-only" data-theme={day ? 'day' : 'night'} data-colorblind={colorblind ? '' : undefined}>
	<header class="bar">
		<span class="name">Editor kit</span>
		<Pill as="nav" label="Workspaces"><PillTabs items={WORKSPACES} on={workspace} onselect={(id) => (workspace = id)} /></Pill>
		<span class="spacer"></span>
		{#if workspace === 'timeline' || workspace === 'story'}
			<Pill><Button variant="quiet" onclick={() => (day = !day)}>{day ? 'Night' : 'Day'}</Button></Pill>
		{:else if !page}
			<Pill><Button variant="quiet" icon="rotate-ccw" onclick={() => floats.reset()}>Reset layout</Button></Pill>
		{/if}
	</header>
	<main class="room" class:scroll={page}>
		{#if workspace === 'states'}
			<KitStates />
			<KitParts {day} {colorblind} />
		{:else if workspace === 'stage'}
			<KitStage />
		{:else if workspace === 'shell'}
			<KitShell onleave={() => (workspace = 'scene')} />
		{:else if workspace === 'timeline'}
			<KitTimeline {day} />
		{:else if workspace === 'story'}
			<KitStory {day} />
		{:else}
		{#key floats}
			<FloatingPanels {floats}>
				<div class="stage-art"><span>Stage · {WORKSPACES.find((w) => w.id === workspace)?.label}</span></div>
				{#snippet toolbar()}
					<div class="tools">
						<ToolGroup
							label="Transform"
							expanded
							value={tool}
							options={[
								{ value: 'move', name: 'Move', label: 'Move (W)', icon: 'move', key: 'W' },
								{ value: 'rotate', name: 'Rotate', label: 'Rotate (E)', icon: 'rotate-cw', key: 'E' },
								{ value: 'scale', name: 'Scale', label: 'Scale (R)', icon: 'maximize-2', key: 'R' }
							]}
							onchoose={(v) => (tool = v)}
						/>
						<ToolGroup
							label="Pick"
							icon="crosshair"
							selected={pick}
							options={[
								{ value: 'entities', name: 'Entities', label: 'Pick entities', icon: 'box' },
								{ value: 'targets', name: 'Targets', label: 'Pick targets', icon: 'target' }
							]}
							onchoose={(v) => (pick = pick.includes(v) ? pick.filter((p) => p !== v) : [...pick, v])}
						/>
						<ToolMenu label="Grid & snap" title={snap ? `Snap on · ${grid ?? 1} m` : 'Snap off'} icon="grid" marked={snap}>
							<div class="row"><span>Snap</span><Toggle on={snap} label="Snap" onchange={(on) => (snap = on)} /></div>
							<div class="row"><span>Grid</span><ScrubNumber label="Grid" value={grid} unit="m" step={0.25} min={0.25} onchange={(v) => (grid = v)} /></div>
						</ToolMenu>
					</div>
				{/snippet}
				{#snippet tab(id)}
					{#if id === 'outline'}
						<div class="outline">
							<div class="outline-tree" role="tree" aria-label="Chapter outline">
								{#each visibleOutline as row (row.id)}
									<TreeRow depth={row.depth} label={row.label} icon={row.icon} hint={row.hint} selected={outlinePick === row.id} onpick={() => (outlinePick = row.id)} />
								{/each}
							</div>
							<TreeFooter label="Outline actions" data-testid="kit-outline-footer">
								{#snippet add()}
									<IconButton icon="plus" label="Add" onclick={() => {}} data-testid="kit-outline-add" />
								{/snippet}
								<Menu label="Filter outline" role="menu" side="above" align="end" width="10rem" menuTestid="kit-outline-filter-menu">
									{#snippet trigger(open, toggle)}
										<button type="button" class="filter-control" aria-label={`Filter outline: ${outlineFilterName}`} aria-haspopup="menu" aria-expanded={open} onclick={toggle} data-testid="kit-outline-filter">
											<span class="filter-icon" class:pressed={outlineFilter !== 'all'}><Icon name="filter" size="0.85rem" /></span>
											{#if outlineFilter !== 'all'}<span class="filter-name">{outlineFilterName}</span>{/if}
											<Icon name={open ? 'chevron-up' : 'chevron-down'} size="0.8rem" />
										</button>
									{/snippet}
									{#snippet children(close, focusTrigger)}
										<MenuItem role="menuitemradio" label="All" on={outlineFilter === 'all'} aria-checked={outlineFilter === 'all'} onclick={() => { outlineFilter = 'all'; close(); focusTrigger(); }} data-testid="kit-outline-filter-all" />
										{#each outlineKinds as kind (kind.id)}
											<MenuItem role="menuitemradio" label={kind.label} on={outlineFilter === kind.id} aria-checked={outlineFilter === kind.id} onclick={() => { outlineFilter = kind.id; close(); focusTrigger(); }} data-testid="kit-outline-filter-{kind.id}" />
										{/each}
									{/snippet}
								</Menu>
							</TreeFooter>
						</div>
					{:else if id === 'history'}
						<ul class="list">
							<li>Today 14:02 · draft</li>
							<li>Yesterday · published</li>
						</ul>
					{:else if id === 'inspector'}
						<div class="sheet">
							<Section id="kit-transform" label="Transform" summary="x {x ?? 0} · y {y ?? 0}">
								<div class="row"><span>X</span><ScrubNumber label="X" tag="X" value={x} unit="px" onchange={(v) => (x = v)} /></div>
								<div class="row"><span>Y</span><ScrubNumber label="Y" tag="Y" value={y} unit="px" onchange={(v) => (y = v)} /></div>
								<div class="row"><span>Scale</span><ScrubNumber label="Scale" value={scale} step={0.05} min={0.05} placeholder="1" onchange={(v) => (scale = v)} /></div>
								<div class="row"><span>Fade</span><UnitNumber label="Fade" kind="kit-fade" dimension="time" stored="s" refs={{ fps: 25, bpm: 120, perBar: 4 }} value={fade} min={0} onchange={(v) => (fade = v)} testid="kit-fade" /></div>
								<div class="row"><span>Width</span><UnitNumber label="Width" kind="kit-length" dimension="length" stored="percent" refs={{ pixels: 390, web: true }} value={slot} min={0} onchange={(v) => (slot = v)} testid="kit-length" /></div>
							</Section>
							<Section id="kit-look" label="Look" summary={visible ? 'visible' : 'hidden'}>
								<div class="row"><span>Visible</span><Toggle on={visible} label="Visible" onchange={(on) => (visible = on)} /></div>
								<div class="row"><span>Shadow</span><Toggle on={shadow} label="Shadow" onchange={(on) => (shadow = on)} /></div>
							</Section>
							<Section id="kit-glow" label="Glow" summary="strength {strength ?? 0}" enabled={glow} onenabled={(on) => (glow = on)}>
								<div class="row"><span>Strength</span><ScrubNumber label="Strength" value={strength} step={0.05} min={0} max={1} onchange={(v) => (strength = v)} /></div>
								<Section id="kit-glow-tint" label="Tint" nested open={false} summary="cyan">
									<div class="row"><span>Colour</span><span class="muted">cyan</span></div>
								</Section>
							</Section>
						</div>
					{:else if id === 'log'}
						<p class="note warn">1 warning · Slice 3 has no lettering</p>
					{:else if id === 'library'}
						<div class="tiles">
							{#each ['Catpope', 'Lantern', 'Feilchen', 'Harbour', 'Moon', 'Choir'] as name (name)}
								<div class="tile"><span class="art"></span>{name}</div>
							{/each}
						</div>
					{:else}
						<p class="note">Point at a control to read what it does.</p>
					{/if}
				{/snippet}
			</FloatingPanels>
		{/key}
		{/if}
	</main>
</div>

<style>
	.kit {
		display: flex;
		flex-direction: column;
		height: 100vh;
		background: var(--tool-ground);
		color: var(--tool-text);
		font-family: var(--editor-sans);
	}
	/* the bar stands on the stage: pills, no ground of its own (RULES H11) */
	.bar {
		display: flex;
		align-items: center;
		gap: var(--kit-gap);
		padding: var(--kit-margin);
	}
	.name {
		margin-right: 0.75rem;
	}
	.spacer {
		flex: 1;
	}
	.room {
		position: relative;
		flex: 1;
		min-height: 0;
	}
	.room.scroll {
		overflow: auto;
	}
	.stage-art {
		position: absolute;
		inset: 0;
		display: grid;
		place-items: center;
		background:
			linear-gradient(var(--tool-line) 1px, transparent 1px) 0 0 / 3rem 3rem,
			linear-gradient(90deg, var(--tool-line) 1px, transparent 1px) 0 0 / 3rem 3rem,
			var(--tool-ground);
		color: var(--tool-muted);
		letter-spacing: var(--editor-label-spacing);
		text-transform: uppercase;
	}
	.tools {
		display: flex;
		align-items: center;
		gap: 0.375rem;
	}
	.sheet {
		padding-bottom: 0.5rem;
	}
	.row {
		display: grid;
		grid-template-columns: 6rem minmax(0, 1fr);
		align-items: center;
		gap: 0.5rem;
		min-height: var(--control-height);
	}
	.row > span:first-child {
		color: var(--tool-muted);
		font-size: var(--editor-small);
	}
	.list {
		display: grid;
		padding: 0.25rem;
		white-space: pre;
	}
	.outline {
		min-height: 100%;
		display: flex;
		flex-direction: column;
	}
	.outline-tree {
		flex: 1;
		display: grid;
		align-content: start;
		padding: 0.25rem;
	}
	.filter-control {
		display: inline-flex;
		align-items: center;
		gap: 0.35rem;
		box-sizing: border-box;
		height: var(--control-height);
		margin: 0;
		padding: 0 0.55rem;
		border: var(--editor-edge) solid transparent;
		border-radius: calc(var(--control-height) / 2);
		background: none;
		color: var(--kit-select-quiet-rest-text, var(--tool-text));
		font: inherit;
		cursor: pointer;
		white-space: nowrap;
	}
	@media (hover: hover) {
		.filter-control:hover {
			border-color: var(--kit-select-quiet-hover-border, var(--tool-line));
		}
	}
	.filter-control[aria-expanded='true'] {
		border-color: var(--kit-select-quiet-on-border, var(--tool-text));
	}
	.filter-icon {
		display: inline-grid;
		place-items: center;
		width: 1.35rem;
		height: 1.35rem;
		border-radius: 50%;
		color: var(--kit-icon-button-rest-text, currentColor);
	}
	.filter-icon.pressed {
		background: var(--kit-icon-button-on-ground, var(--tool-pressed));
		color: var(--kit-icon-button-on-text, var(--tool-pressed-text));
	}
	.filter-name {
		overflow: hidden;
		max-width: 8rem;
		font-size: var(--editor-label);
		letter-spacing: var(--editor-label-spacing);
		text-overflow: ellipsis;
		text-transform: uppercase;
		white-space: nowrap;
	}
	.note {
		margin: 0;
		padding: var(--editor-pad);
		font-family: inherit;
		color: var(--tool-muted);
		font-size: var(--editor-small);
	}
	.note.warn {
		color: var(--tool-warn);
	}
	.muted {
		color: var(--tool-muted);
	}
	.tiles {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(6rem, 1fr));
		gap: 0.5rem;
		padding: var(--editor-pad);
	}
	.tile {
		display: grid;
		gap: 0.25rem;
		font-size: var(--editor-small);
	}
	/* an empty thumbnail: its line on the stage, no placeholder ground (RULES H11) */
	.art {
		aspect-ratio: 1;
		border: var(--editor-edge) solid var(--kit-thumb-rest-border);
		border-radius: var(--editor-radius);
	}
</style>
