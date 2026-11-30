<script lang="ts">
	import { tick } from 'svelte';
	import Icon from '../icon.svelte';
	import { closeOnOutsideTap, closesOnResize, menuPlace, menuStep, toRem } from './tool-groups.ts';
	import type { StageToolMore } from './stage-toolbar.ts';

	/**
	 * A stage tool's settings (the grid's sizes, the zoom's steps): a menu attached to the tool – below a toolbar button,
	 * beside a folded group's line. Opens with its chosen option focused; ↑ ↓ Home End move, Esc or ← close it and return
	 * the focus to the tool, Tab or a tap outside close it. A radio choice closes it, an action keeps it open.
	 */
	let { more, anchor, onclose }: { more: StageToolMore; anchor: HTMLElement; onclose: (refocus: boolean) => void } = $props();

	let menu = $state<HTMLDivElement>();
	let at = $state({ left: 0, top: 0 });
	const items: HTMLButtonElement[] = $state([]);
	const enabled = () => items.filter((b) => b && !b.disabled);
	const widthAtOpen = window.innerWidth;

	$effect(() => {
		const r = anchor.getBoundingClientRect();
		at = { left: r.left, top: r.bottom + 2 };
		void tick().then(() => {
			if (!menu) return;
			at = menuPlace(r, menu.getBoundingClientRect(), { width: window.innerWidth, height: window.innerHeight }, !!anchor.closest('[role="menu"]'));
			(items.find((b) => b?.getAttribute('aria-checked') === 'true') ?? enabled()[0])?.focus();
		});
	});
	$effect(() => closeOnOutsideTap(() => [menu, anchor], () => onclose(false)));
	const root = parseFloat(getComputedStyle(document.documentElement).fontSize);
	const choose = (run: () => void) => {
		run();
		if (more.kind === 'radio') onclose(true);
	};
	const key = (event: KeyboardEvent) => {
		event.stopPropagation();
		if (event.key === 'Escape' || event.key === 'ArrowLeft') {
			event.preventDefault();
			return onclose(true);
		}
		if (event.key === 'Tab') return onclose(false);
		if (event.key === 'ArrowRight') return event.preventDefault();
		const all = enabled();
		const next = menuStep(event.key, all.indexOf(document.activeElement as HTMLButtonElement), all.length);
		if (next === null) return;
		event.preventDefault();
		all[next]?.focus();
	};
</script>

<svelte:window
	onresize={() => {
		if (closesOnResize(widthAtOpen, window.innerWidth)) onclose(false);
	}}
/>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div bind:this={menu} class="more" role="menu" aria-label={more.label} tabindex="-1" data-sc-tip="side" popover="manual" {@attach (node) => node.showPopover?.()} style:left={toRem(at.left, root)} style:top={toRem(at.top, root)} onkeydown={key} data-testid={more.testid}>
	{#if more.readout}<output class="readout" aria-live="polite" data-testid={more.testid ? `${more.testid}-value` : undefined}>{more.readout}</output>{/if}
	{#each more.options as option, i (option.id)}
		<button
			bind:this={items[i]}
			type="button"
			class="item"
			class:on={!!option.on}
			role={more.kind === 'radio' ? 'menuitemradio' : 'menuitem'}
			aria-checked={more.kind === 'radio' ? !!option.on : undefined}
			aria-pressed={more.kind === 'actions' && option.on !== undefined ? option.on : undefined}
			tabindex="-1"
			title={option.label ?? option.name}
			disabled={option.disabled}
			data-testid={option.testid}
			onclick={() => choose(option.run)}
		>
			{#if option.icon}<Icon name={option.icon} size="1rem" strokeWidth={2} />{/if}<span class="name">{option.name}</span>
		</button>
	{/each}
</div>

<style>
	.more {
		/* a popover (RULES H15): in the top layer, over every floating panel, whatever stacking context the toolbar sits in */
		position: fixed;
		inset: auto;
		margin: 0;
		overflow: visible;
		display: flex;
		flex-direction: column;
		min-width: 7rem;
		padding: 0.25rem;
		border: var(--editor-edge) solid var(--kit-menu-rest-border);
		border-radius: var(--kit-radius-box);
		background: var(--kit-menu-rest-ground);
		color: var(--tool-text);
		outline: none;
		text-shadow: var(--tool-halo);
	}
	.readout {
		padding: 0.25rem 0.625rem;
		color: var(--tool-muted);
		font-variant-numeric: tabular-nums;
	}
	.item {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		height: var(--control-height);
		padding: 0 0.625rem;
		border: none;
		border-radius: var(--editor-radius);
		background: none;
		color: inherit;
		font: inherit;
		font-variant-numeric: tabular-nums;
		text-align: left;
		cursor: pointer;
		white-space: nowrap;
	}
	.item.on {
		background: var(--kit-list-row-selected-ground);
		color: var(--kit-list-row-selected-text);
	}
	.name {
		flex: 1;
	}
	.item:disabled {
		opacity: var(--kit-icon-button-disabled-opacity);
		cursor: default;
	}
	.item:focus-visible {
		outline: 2px solid var(--kit-focus-rest-ring);
		outline-offset: -2px;
	}
	@media (hover: hover) {
		.item:not(.on, :disabled):hover {
			background: var(--kit-menu-item-hover-ground);
		}
	}
</style>
