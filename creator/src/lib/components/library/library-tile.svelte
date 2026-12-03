<script lang="ts" module>
	/** the models whose still this visit already sent up */
	const sent = new Set<string>();
</script>

<script lang="ts">
	import type { EntryMenuInvocation } from '$lib/components/library/library-menu.svelte';
	import { assetThumbKey, THUMB_HEIGHT, THUMB_WIDTH, type LibraryEntry } from '@scutoons/api';
	import { IconButton, Thumb } from '@scutoons/ui/editor';
	import { ModelThumb } from '@scutoons/media';
	import { library, useOpenDetails } from '$lib/editor/library.svelte.ts';
	import { filePath } from '$lib/editor/library-list.ts';
	import { sold } from '$lib/editor/library-sold.svelte.ts';
	import { thumbs, urlToStill } from '$lib/shell/thumbs.svelte.ts';
	import { FILE_ICONS, iconOf } from '$lib/shell/address.ts';
	import { m } from '$lib/paraglide/messages.js';

	let {
		entry,
		selected = false,
		row = false,
		fresh = false,
		onpress,
		onopen,
		onmenu,
		menuOpen = false
	}: {
		entry: LibraryEntry;
		selected?: boolean;
		row?: boolean;
		fresh?: boolean;
		onpress: (keys: { shift: boolean; toggle: boolean }) => void;
		onopen: () => void;
		onmenu?: (invocation: EntryMenuInvocation) => void;
		menuOpen?: boolean;
	} = $props();

	const TYPE_ICONS: Record<string, string> = { place: 'map-pin', show: 'play', instrument: 'music', person: 'user' };
	const path = $derived(filePath(entry));
	const openDetails = useOpenDetails();
	const icon = $derived(entry.kind ? (FILE_ICONS[entry.kind] ?? 'file') : (TYPE_ICONS[entry.type ?? ''] ?? iconOf(entry.address)));
	const what = $derived(entry.type ? m[`library.type_${entry.type}`]() : m[`library.file_${entry.kind ?? 'file'}`]());
	const family = $derived(path ? library.familyAt(entry.address) : undefined);
	const soldAs = $derived(row && entry.type === 'item' ? sold.mark(entry.address) : null);
	/** a model whose still is not stored yet: rendered here, sent up once */
	const renders = $derived(entry.kind === 'model' && !entry.picture && !!path);

	async function store(png: string) {
		const id = family?.versions.find((v) => v.path === family.main)?.asset ?? family?.assets[0];
		if (!id || sent.has(id)) return;
		sent.add(id);
		const still = await urlToStill(png);
		if (still) await thumbs.put(assetThumbKey(id), still);
	}

	function drag(event: DragEvent) {
		if (!event.dataTransfer || !path) return event.preventDefault();
		event.dataTransfer.effectAllowed = 'copy';
		event.dataTransfer.setData('application/x-scutoons-asset', JSON.stringify({ path, key: family?.key ?? entry.address, kind: entry.kind }));
		event.dataTransfer.setData('text/plain', path);
		library.dragging = path;
	}

	function key(event: KeyboardEvent) {
		if (event.target !== event.currentTarget) return;
		if (event.key === 'Enter') onopen();
		else if (event.key === ' ') {
			event.preventDefault();
			event.stopPropagation();
			if (event.repeat) return;
			const toggle = event.ctrlKey || event.metaKey;
			if (onmenu && (entry.type || family) && selected && library.chosen.length === 1 && !toggle && !event.shiftKey && !event.altKey) {
				openDetails(entry.address, event.currentTarget as HTMLElement);
			} else onpress({ shift: event.shiftKey, toggle });
		} else if (onmenu && (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10'))) {
			event.preventDefault();
			const row = event.currentTarget as HTMLElement;
			onmenu({ address: entry.address, anchor: row, origin: row });
		}
	}

	function menu(event: MouseEvent) {
		if (!onmenu) return;
		event.preventDefault();
		event.stopPropagation();
		onmenu({ address: entry.address, anchor: { x: event.clientX, y: event.clientY }, origin: event.currentTarget as HTMLElement });
	}
</script>

<div
	class="tile"
	class:row
	class:selected
	role="option"
	tabindex="0"
	aria-selected={selected}
	title={entry.name}
	draggable={!!path}
	data-control-exempt="library tile"
	data-testid="library-tile"
	data-address={entry.address}
	onclick={(e) => onpress({ shift: e.shiftKey, toggle: e.ctrlKey || e.metaKey })}
	ondblclick={onopen}
	oncontextmenu={menu}
	onkeydown={key}
	ondragstart={drag}
	ondragend={() => (library.dragging = null)}
>
	{#if renders && path}
		<Thumb {icon} empty={m['library.no_still']()} class="pic">
			<ModelThumb {path} size={row ? '0.9rem' : '1.4rem'} still={{ width: THUMB_WIDTH, height: THUMB_HEIGHT }} onstill={(png) => void store(png)} />
		</Thumb>
	{:else}
		<Thumb src={entry.picture} {icon} size={row ? '0.9rem' : '1.4rem'} empty={m['library.no_still']()} class="pic" />
	{/if}
	<span class="text">
		<span class="name">{entry.name}</span>
		<span class="what" class:fresh>{fresh ? m['library.just_uploaded']() : what}</span>
		{#if soldAs}<span class="sold" class:out={soldAs === 'sold-out'} data-testid="library-sold">{soldAs === 'sold-out' ? m['creator.sold_out']() : soldAs.price}</span>{/if}
	</span>
	{#if onmenu}
		<IconButton
			class="more"
			icon="more-horizontal"
			label={m['library.actions']()}
			data-control-exempt="tile action"
			aria-haspopup="menu"
			aria-expanded={menuOpen}
			ondblclick={(e) => e.stopPropagation()}
			onclick={(e) => {
				e.stopPropagation();
				const button = e.currentTarget as HTMLButtonElement;
				onmenu?.({ address: entry.address, anchor: button, origin: button });
			}}
		/>
	{/if}
</div>

<style>
	.tile {
		position: relative;
		display: flex;
		flex-direction: column;
		gap: 0.15rem;
		min-width: 0;
		cursor: pointer;
		outline: none;
		font-size: var(--editor-small);
	}
	.tile :global(.pic) {
		border-radius: var(--kit-radius-tile);
	}
	.tile:focus-visible :global(.pic) {
		outline: 0.125rem solid var(--tool-text);
		outline-offset: 0.0625rem;
	}
	.tile.selected {
		border-radius: var(--kit-radius-tile);
		background: var(--tool-selected);
		color: var(--tool-bright);
	}
	.tile.selected .name,
	.tile.selected .what {
		color: var(--tool-bright);
	}
	.text {
		display: flex;
		flex-direction: column;
		min-width: 0;
		padding: 0.1rem 0.1rem 0;
	}
	.name,
	.what {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.name {
		color: var(--tool-text);
	}
	.what {
		color: var(--tool-muted);
		font-size: var(--editor-label);
	}
	.what.fresh {
		color: var(--tool-text);
	}
	.tile :global(.more) {
		--kit-h: 1.5rem;
		min-height: 0;
		position: absolute;
		top: 0.3rem;
		right: 0.3rem;
		opacity: 0;
		pointer-events: none;
	}
	.tile:is(:hover, :focus-within, .selected) :global(.more),
	.tile :global(.more[aria-expanded='true']) {
		opacity: 1;
		pointer-events: auto;
	}

	/* list rows */
	.tile.row {
		flex-direction: row;
		align-items: center;
		gap: 0.5rem;
		min-height: var(--editor-tree-row);
		padding: 0 0.4rem 0 0.2rem;
		border-radius: var(--editor-radius);
	}
	.tile.row:has(> :global(.more)) {
		min-height: max(var(--editor-tree-row), var(--control-height));
	}
	.tile.row:hover {
		background: var(--tool-hover);
	}
	.tile.row.selected {
		--kit-icon-button-rest-text: var(--tool-bright);
		background: var(--tool-selected);
	}
	.row.selected .name,
	.row.selected .what {
		color: var(--tool-bright);
	}
	.row :global(.pic) {
		flex: none;
		width: 2.4rem;
	}
	.row .text {
		flex: 1 1 auto;
		flex-direction: row;
		gap: 0.5rem;
		align-items: baseline;
		padding: 0;
	}
	.row .name {
		flex: 1 1 auto;
	}
	.text:has(> .sold) .what {
		flex: none;
	}
	.sold {
		flex: none;
		color: var(--tool-text);
		font-size: var(--editor-label);
		white-space: nowrap;
	}
	.sold.out {
		color: var(--tool-muted);
	}
	.row.selected .sold {
		color: var(--tool-bright);
	}
	.tile.row :global(.more) {
		position: static;
	}
</style>
