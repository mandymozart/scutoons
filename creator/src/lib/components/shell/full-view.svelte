<script lang="ts">
	import { flushSync, setContext, tick, type Snippet } from 'svelte';
	import { CloseIcon } from '@scutoons/ui';
	import { IconButton, Overlay, PillTabs, type Floats } from '@scutoons/ui/editor';
	import { ITEM_VIEW, isCanvas } from '$lib/shell/stage.ts';
	import { FULL_LIBRARY_DETAILS, library } from '$lib/editor/library.svelte.ts';
	import { revealFileMenuOrigin } from '$lib/editor/library-menu-focus.ts';
	import { m } from '$lib/paraglide/messages.js';

	/**
	 * A view taken full (lap2 B4, RULES H15): a box close to the window's edges on the overlay level, the workspace – the
	 * bar, the stage, the panels – blurred under it. Its head: the tabs of its panel (another one takes the box), Back and
	 * ✕ (the view hidden). Esc, a click outside or Back bring it back where it was. The open item's own view is the stage
	 * itself: the layout raises the stage over the veil (`item-full`) and only Back lies on it here.
	 */
	let { floats, full, name, has, content }: { floats: Floats; full: string; name: (tab: string) => string; has: (tab: string) => boolean; content: Snippet<[tab: string, address?: string]> } = $props();

	let visit = $state.raw<{ address: string; row: HTMLElement } | null>(null);
	let heading = $state<HTMLElement>();
	setContext(FULL_LIBRARY_DETAILS, async (address: string, origin: HTMLElement) => {
		const row = origin.closest<HTMLElement>('[role="option"]');
		if (!row || getComputedStyle(row).getPropertyValue('--library-wide').trim()) return;
		visit = { address, row };
		await tick();
		heading?.focus();
	});

	function back() {
		if (!visit) {
			floats.full = null;
			return;
		}
		const { row } = visit;
		flushSync(() => (visit = null));
		row.focus();
		const pane = row.closest<HTMLElement>('.scroll');
		const drawer = pane?.querySelector<HTMLElement>('.details.drawer');
		if (pane && drawer && !revealFileMenuOrigin(row, pane, drawer)) {
			flushSync(() => (library.details = false));
			revealFileMenuOrigin(row, pane, null);
		}
	}
	const tabs = $derived(floats.tabsBeside(full).filter((t) => t === full || has(t)).map((id) => ({ id, label: name(id), testid: `full-tab-${id}` })));
</script>

{#snippet ends()}
	<span class="ends">
		<IconButton icon="minimize-2" label={m['shell.full_back']()} onclick={back} data-testid="full-back" />
		{#if full !== ITEM_VIEW}<IconButton label={m['creator.close']()} onclick={() => floats.setState(full, 'hidden')} data-testid="full-close"><CloseIcon size="0.8rem" stroke={1} /></IconButton>{/if}
	</span>
{/snippet}

{#if full === ITEM_VIEW}
	<Overlay place="veil" onclose={back} />
	<div class="item-back">{@render ends()}</div>
{:else}
	<Overlay place="edge" label={visit ? m['library.details']() : name(full)} onclose={back} data-testid="full">
		<header class="head">
			{#if visit}
				<h2 bind:this={heading} tabindex="-1">{m['library.details']()}</h2>
				<span class="ends"><IconButton icon="arrow-left" label={m['library.back']()} onclick={back} data-testid="full-details-back" /></span>
			{:else}
				<PillTabs items={tabs} on={full} onselect={(id) => (floats.full = id)} label={name(full)} />
				{@render ends()}
			{/if}
		</header>
		<div class="body" class:canvas={isCanvas(full)} hidden={!!visit}>
			{#if isCanvas(full)}{@render content(full)}{:else}<div class="page">{@render content(full)}</div>{/if}
		</div>
		{#if visit}
			<div class="body"><div class="page">{#key visit.address}{@render content('inspector', visit.address)}{/key}</div></div>
		{/if}
	</Overlay>
{/if}

<style>
	.head {
		display: flex;
		align-items: center;
		gap: var(--kit-gap);
		min-height: var(--kit-bar);
		padding: 0 var(--kit-inset) 0 var(--editor-pad);
	}
	.ends {
		display: flex;
		align-items: center;
		gap: var(--kit-seam);
		margin-left: auto;
	}
	.head h2 {
		margin: 0;
		font-size: var(--editor-small);
	}
	.body[hidden] {
		display: none;
	}
	.body {
		display: flex;
		flex: 1;
		flex-direction: column;
		min-height: 0;
		overflow: auto;
	}
	.body.canvas {
		overflow: hidden;
	}
	.page {
		box-sizing: border-box;
		width: 100%;
		padding: 0 var(--editor-pad) var(--editor-pad);
	}
	/* Back on the raised stage's corner (over the veil and the stage) */
	.item-back {
		position: fixed;
		z-index: 92;
		top: calc(var(--kit-margin) + var(--kit-inset));
		right: calc(var(--kit-margin) + var(--kit-inset));
	}
</style>
