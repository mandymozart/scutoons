<script lang="ts">
	import { flushSync, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { FILE_KINDS, FILE_ORIGINS, type LibraryEntry } from '@scutoons/api';
	import { CloseButton } from '@scutoons/ui';
	import { Button, Chip } from '@scutoons/ui/editor';
	import type { AssetFamily } from '@scutoons/media';
	import { getCreatorNav } from '$lib/nav.svelte.ts';
	import { library } from '$lib/editor/library.svelte.ts';
	import { shelf } from '$lib/editor/library-shelf.svelte.ts';
	import { findIn, placeAvailable, seasonToon, sortEntries, type PlaceContext, type ShelfPlace } from '$lib/editor/library-list.ts';
	import { deleteFamilies, downloadFamilies, renameFamily } from '$lib/editor/library-actions.ts';
	import { revealFileMenuOrigin } from '$lib/editor/library-menu-focus.ts';
	import { hrefOf } from '$lib/shell/address.ts';
	import { m } from '$lib/paraglide/messages.js';
	import AssetDetails from '$lib/components/library/asset-details.svelte';
	import LibraryFind from '$lib/components/library/library-find.svelte';
	import LibraryGrid from '$lib/components/library/library-grid.svelte';
	import LibraryMenu, { type FileMenuInvocation, type FileMenuRequest } from '$lib/components/library/library-menu.svelte';
	import LibraryPlaces from '$lib/components/library/library-places.svelte';
	import LibraryStep from '$lib/components/library/library-step.svelte';
	import LibraryToolbar from '$lib/components/library/library-toolbar.svelte';

	/**
	 * The Library (lap2 C12, C12b, F1; LIBRARY.md): the server's one answer – things with their type beside files with
	 * their kind, one list. The places as chips, Find (Ctrl L), Upload or files dropped anywhere on it, the type, Grouping
	 * and Sort; a click selects (Ctrl / Shift several), a double click steps into a thing or uses a file; F2 renames,
	 * Delete deletes a file, right-click or ⋯ has every action. Taken full (⤢) the places stand at the left as rows. A
	 * slot's pick is the same Library on the overlay level (library-picker.svelte).
	 */
	const nav = getCreatorNav();

	let root = $state<HTMLElement>();
	let pane: HTMLDivElement;
	let scrolled = $state(false);
	let search: HTMLInputElement | null = $state(null);
	let replaceInput: HTMLInputElement | null = $state(null);
	let replacing: AssetFamily | null = null;
	let note = $state('');
	let dropping = $state(false);
	let menu = $state.raw<FileMenuRequest | null>(null);
	const menuAddress = $derived(menu?.address);
	const drawerFamily = $derived(library.details && library.chosen.length === 1 ? library.selectedFamily : null);
	let inFlowFamilyKey = $state<string>();

	$effect.pre(() => {
		if (inFlowFamilyKey !== drawerFamily?.key) inFlowFamilyKey = undefined;
	});

	function closeMenu(event?: Event) {
		const request = menu;
		// An outside press keeps this drawer in flow so its native click target stays put.
		inFlowFamilyKey = event instanceof PointerEvent ? drawerFamily?.key : undefined;
		menu = null;
		if (!(event instanceof KeyboardEvent) || !request) return;

		// Measure the pane with the popover gone and Details back in its sticky position.
		flushSync();
		const origin = request.origin;
		if (!origin.isConnected || !root?.contains(origin)) return;
		const drawer = root.querySelector<HTMLElement>('.details.drawer');
		if (!revealFileMenuOrigin(origin, pane, drawer) && drawer) {
			flushSync(() => (library.details = false));
			revealFileMenuOrigin(origin, pane, null);
		}
	}

	function openMenu(invocation: FileMenuInvocation) {
		menu = null;
		const { address: invokedAddress } = invocation;
		if (!library.familyAt(invokedAddress)) return;
		const alreadyInspecting = library.details && library.chosen.length === 1 && library.chosen[0] === invokedAddress;
		if (!library.chosen.includes(invokedAddress)) library.click(invokedAddress);
		const targets: FileMenuRequest['targets'] = [];
		for (const address of library.chosen) {
			if (!FILE_KINDS.some((kind) => address.startsWith(kind + ':'))) continue;
			const family = library.familyAt(address);
			if (!family) return;
			targets.push({ address, key: family.key });
		}
		if (!alreadyInspecting) library.details = false;
		menu = { ...invocation, targets };
	}

	/** the toon: the front item's, else the one the server says the open thing belongs to */
	const toon = $derived(library.toon ?? shelf.toonOf(library.address));
	const ctx = $derived<PlaceContext>({ toon, open: library.address, season: shelf.seasonFor(toon, library.address) });
	const place = $derived(shelf.place(ctx));
	const query = $derived(shelf.queryFor(ctx));
	const shown = $derived(sortEntries(findIn(shelf.entries, shelf.query), shelf.sort));
	const chips = $derived((['item', 'cast', 'toon', 'all', 'unused', 'recent'] as const).filter((p) => placeAvailable(p, ctx)));
	const placeLabel = (p: ShelfPlace) => m[`library.place_${p}`]();
	/** the crumb's first part: the place, a cast with its toon and season (`Cat Pope · Awakening · cast`) */
	const crumbPlace = $derived.by(() => {
		const season = place === 'cast' && ctx.season && toon ? shelf.toons[seasonToon(ctx.season)]?.seasons.find((s) => s.address === ctx.season) : null;
		return season ? m['library.cast_of']({ toon: nav.toonName(seasonToon(season.address)), season: season.name }) : placeLabel(place);
	});

	// the registry's files for the actions and the fit: once, and never again by itself after a failure (#881)
	$effect(() => untrack(() => void library.load()));
	$effect(() => {
		if (toon) shelf.loadToon(toon);
	});
	let seen = library.changed;
	$effect(() => {
		const q = query;
		const changed = library.changed;
		untrack(() => {
			void shelf.show(q, changed !== seen);
			seen = changed;
		});
	});

	const typing = (e: KeyboardEvent) => e.target instanceof HTMLElement && !!e.target.closest('input, textarea, select, [contenteditable]');

	function keys(event: KeyboardEvent) {
		if (library.pick) return;
		if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'l') {
			event.preventDefault();
			search?.focus();
			search?.select();
		} else if (!root?.contains(document.activeElement) || typing(event)) return;
		else if (event.key === 'F2' && library.selectedFamily) (event.preventDefault(), renameFamily(library.selectedFamily));
		else if (event.key === 'Delete' && library.chosenFamilies.length) (event.preventDefault(), deleteFamilies(library.chosenFamilies));
	}

	async function upload(files: File[]) {
		note = '';
		for (const file of files) {
			try {
				const { converted } = await library.upload(file);
				if (converted) note = m['library.converted']({ name: file.name, path: converted });
			} catch (e) {
				note = m['library.upload_failed']({ reason: e instanceof Error ? e.message : String(e) });
			}
		}
	}

	async function replace(file: File, family: AssetFamily) {
		note = '';
		try {
			await library.replace(family, file);
		} catch (e) {
			note = m['library.upload_failed']({ reason: e instanceof Error ? e.message : String(e) });
		}
	}

	function replaceFromMenu(input: HTMLInputElement) {
		const file = input.files?.[0];
		const family = replacing;
		replacing = null;
		input.value = '';
		if (file && family) void replace(file, family);
	}

	/** a thing opens in its workspace by the core's open rule; a link to what is no entry (a season) too */
	async function openAddress(address: string) {
		note = '';
		const answer = (await library.opener()).open(address);
		if (!answer.ok) return (note = answer.why);
		const href = hrefOf(answer.address);
		if (href) void goto(href);
		else note = m['library.no_page']({ address: answer.address });
	}

	/** a double click: a thing is stepped into, a file used */
	function open(entry: LibraryEntry) {
		if (entry.type) return shelf.stepInto(entry.address);
		const family = library.familyAt(entry.address);
		if (family) library.use(family);
	}

	const hasFiles = (e: DragEvent) => !!e.dataTransfer?.types.includes('Files');
</script>

<svelte:window onkeydown={keys} />

<div
	bind:this={root}
	class="library"
	class:dropping
	class:drawer-in-flow={!!menu || inFlowFamilyKey !== undefined}
	data-testid="library"
	role="region"
	aria-label={m['library.title']()}
	ondragover={(e) => {
		if (!hasFiles(e)) return;
		e.preventDefault();
		dropping = true;
	}}
	ondragleave={(e) => {
		if (!root?.contains(e.relatedTarget as Node)) dropping = false;
	}}
	ondrop={(e) => {
		if (!hasFiles(e)) return;
		e.preventDefault();
		dropping = false;
		upload([...(e.dataTransfer?.files ?? [])]);
	}}
>
	<div class="side"><LibraryPlaces {ctx} {place} /></div>
	<div class="main">
		<div class="head" class:scrolled>
			<div class="chips" role="group" aria-label={m['library.places']()}>
				{#each chips as p (p)}
					<Chip label={placeLabel(p)} on={place === p} onclick={() => shelf.setPlace(p, library.address)} testid="place-chip-{p}" />
				{/each}
				<span class="from" title={m['library.from']()}>
					{#each FILE_ORIGINS as o (o)}
						<Chip label={m[`library.from_${o}`]()} on={shelf.from === o} onclick={() => (shelf.from = shelf.from === o ? null : o)} testid="from-chip-{o}" />
					{/each}
				</span>
			</div>
			<div class="row">
				<LibraryFind bind:value={shelf.query} bind:input={search} testid="library-search" onupload={upload} uploadTestid="library-upload" />
				<input bind:this={replaceInput} type="file" hidden onchange={(e) => replaceFromMenu(e.currentTarget)} oncancel={() => (replacing = null)} />
			</div>
			<LibraryToolbar />
			{#if note}<p class="sc-empty note">{note}</p>{/if}
		</div>

		<div class="scroll" bind:this={pane} onscroll={() => (scrolled = pane.scrollTop > 0)}>
			<div class="body">
				{#if shelf.trail.length}
					<LibraryStep place={crumbPlace} tile={library.tile} onopen={openAddress} onmenu={openMenu} {menuAddress} />
				{:else if shelf.status === 'error'}
					<p class="sc-empty">{m['library.load_failed']({ reason: shelf.error })}</p>
				{:else if shelf.status === 'ready' && !shown.length}
					{#if shelf.query.trim()}<p class="sc-empty">{m['library.none_found']()}</p>{/if}
				{:else}
					<LibraryGrid entries={shown} tile={library.tile} list={library.list} grouped={shelf.grouping === 'type'} label={m['library.title']()} onopen={open} onmenu={openMenu} {menuAddress} />
				{/if}
			</div>
			{#if drawerFamily}
				{#key drawerFamily.key}
					<AssetDetails family={drawerFamily} drawer onreplace={replace} onclose={() => (library.details = false)} />
				{/key}
			{/if}
		</div>
		{#if library.chosen.length > 1}
			<div class="selection" data-testid="library-selection">
				<span>{m['library.n_selected']({ count: library.chosen.length })}</span>
				{#if library.chosenFamilies.length}
					<Button variant="quiet" icon="download" onclick={() => downloadFamilies(library.chosenFamilies)}>{m['library.download']()}</Button>
					<Button variant="quiet" destroy icon="trash-2" onclick={() => deleteFamilies(library.chosenFamilies)}>{m['library.delete']()}</Button>
				{/if}
				<CloseButton label={m['library.clear_selection']()} onclick={() => library.clearSelection()} />
			</div>
		{/if}
	</div>
	{#if dropping}<div class="drop" aria-hidden="true">{m['library.drop_here']()}</div>{/if}
</div>

{#if menu}
	{#key menu}
		<LibraryMenu request={menu} onclose={closeMenu} onreplace={(f) => ((replacing = f), replaceInput?.click())} />
	{/key}
{/if}

<style>
	/* Keep the split and full-screen page insets while giving the list a bounded height. */
	:global([data-stage-box='library'] > .page-body),
	:global([data-stage-box='library'] > .page-body > .page-col),
	:global([data-testid='full'] .page:has(> [data-testid='panel-library'])) {
		flex: 1;
		display: flex;
		flex-direction: column;
		min-height: 0;
	}
	:global([data-stage-box='library'] > .page-body > .page-col) {
		width: 100%;
	}
	.library {
		position: relative;
		container: library / inline-size;
		display: flex;
		flex: 1 1 auto;
		min-height: 0;
		padding: 0 var(--editor-pad);
	}
	.side {
		display: none;
	}
	.drawer-in-flow :global(.details.drawer) {
		position: relative;
	}
	@container library (min-width: 52rem) {
		.side {
			display: flex;
			flex: 0 0 14rem;
			margin-right: var(--editor-pad);
		}
		.side > :global(*) {
			flex: 1 1 auto;
		}
	}
	.main {
		flex: 1 1 auto;
		display: flex;
		flex-direction: column;
		min-width: 0;
	}
	.head {
		flex: none;
		display: flex;
		flex-direction: column;
		gap: 0.45rem;
		padding-bottom: 0.6rem;
	}
	.head.scrolled {
		box-shadow: inset 0 calc(-1 * var(--editor-edge)) var(--tool-line);
	}
	.scroll {
		flex: 1 1 auto;
		display: flex;
		flex-direction: column;
		min-height: 0;
		overflow: auto;
		overscroll-behavior: contain;
		margin-inline: calc(-1 * var(--editor-pad));
		padding-inline: var(--editor-pad);
	}
	.scroll > :global(.details.drawer) {
		flex: none;
	}
	.body {
		flex: 1 0 auto;
		display: flex;
		flex-direction: column;
		gap: 0.6rem;
		padding-block: 0.125rem var(--editor-pad);
	}
	.selection {
		flex: none;
		display: flex;
		align-items: center;
		gap: 0.5rem;
		padding: 0.3rem 0.5rem;
		border: var(--editor-edge) solid var(--tool-line);
		border-radius: var(--editor-radius);
		font-size: var(--editor-small);
	}
	.selection > span {
		flex: 1 1 auto;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.chips,
	.from {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.25rem;
	}
	.from {
		padding-left: 0.35rem;
		border-left: var(--editor-edge) solid var(--tool-line);
	}
	.row {
		display: flex;
		align-items: center;
		gap: 0.35rem;
	}
	.note {
		margin: 0;
		color: var(--tool-warn);
	}
	.drop {
		position: absolute;
		inset: 0;
		z-index: 2;
		display: grid;
		place-items: center;
		border: var(--editor-edge) dashed var(--tool-text);
		border-radius: var(--editor-radius);
		background: color-mix(in srgb, var(--tool-popover) 80%, transparent);
		text-shadow: var(--tool-halo);
		color: var(--tool-text);
		pointer-events: none;
	}
</style>
