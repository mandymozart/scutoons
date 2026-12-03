<script lang="ts" module>
	// over 300 lines: a group's two shapes (buttons, menu) share one option state, its gestures and its settings menu
	import type { ToolOption } from './tool-groups.ts';
	import type { StageToolMore } from './stage-toolbar.ts';

	/** `more`: settings the option opens (ToolMore) – a press when it doesn't `runs`, else a hold, right click, `corner` or → */
	export type ToolGroupOption = ToolOption & { icon: string; disabled?: boolean; testid?: string; more?: StageToolMore; runs?: boolean; corner?: string };
</script>

<script lang="ts">
	import { tick, untrack } from 'svelte';
	import Icon from '../icon.svelte';
	import ToolMore from './tool-more.svelte';
	import { activeIndex, activeOption, closeOnOutsideTap, holdPress, menuPlace, menuStep, toRem } from './tool-groups.ts';

	/**
	 * One group of a stage toolbar: collapsed, one button with the active option's icon (a corner mark says it opens more)
	 * whose menu of options attaches to it; expanded, the options side by side as pressed buttons. The menu is a WAI-ARIA
	 * menu (↑ ↓ ← →, Home / End, Enter / Space choose, Esc or Tab close), fixed to the screen and kept on it; a tap outside
	 * closes it. With `selected` the group is a set of toggles: each option on or off, the menu stays open after a choice;
	 * with `actions` too it is a group of commands: the ones in `selected` show pressed, a choice closes the menu.
	 */
	let {
		label,
		options,
		value = '',
		selected,
		icon,
		expanded = false,
		actions = false,
		testid,
		onchoose
	}: {
		label: string;
		options: readonly ToolGroupOption[];
		value?: string;
		selected?: readonly string[];
		/** Toggles, collapsed: the button's icon unless exactly one option is on */
		icon?: string;
		expanded?: boolean;
		/** Commands, not a choice: with `selected` the pressed ones; the collapsed button shows `icon` */
		actions?: boolean;
		/** The collapsed button's test id */
		testid?: string;
		onchoose: (value: string) => void;
	} = $props();

	const toggles = $derived(selected !== undefined);
	const active = $derived(activeOption(options, selected ? (selected[0] ?? '') : value));
	const isOn = (option: ToolGroupOption) => (selected ? selected.includes(option.value) : option.value === active.value);
	const onNames = $derived(selected ? options.filter((o) => selected.includes(o.value)).map((o) => o.name) : []);
	const buttonIcon = $derived(actions ? (icon ?? options[0]?.icon ?? '') : !selected || selected.length === 1 ? active.icon : (icon ?? active.icon));
	const buttonName = $derived(actions ? options.map((o) => o.name).join(', ') : !selected ? active.name : onNames.length ? onNames.join(', ') : '–');
	const menuId = $props.id();
	let open = $state(false);
	let trigger = $state<HTMLButtonElement>();
	let menu = $state<HTMLDivElement>();
	let at = $state({ left: 0, top: 0 });
	let root = $state(16);
	const items: HTMLButtonElement[] = $state([]);

	let moreOf = $state<string | null>(null);
	let moreAt = $state<HTMLElement | null>(null);
	const moreOption = $derived(moreOf ? options.find((o) => o.value === moreOf && o.more) : undefined);
	const hold = holdPress();
	const openMore = (value: string, el: HTMLElement) => {
		moreAt = el;
		moreOf = value;
	};
	const closeMore = (refocus: boolean) => {
		moreOf = null;
		if (refocus) moreAt?.focus();
	};
	// a fold or unfold (the cell resized) takes the settings' anchor away
	let wasExpanded: boolean | undefined;
	$effect(() => {
		if (wasExpanded !== undefined && expanded !== wasExpanded) untrack(() => closeMore(false));
		wasExpanded = expanded;
	});
	/** a press on an option: a hold's release counts for nothing; its corner, or an option that doesn't run, opens its settings */
	const press = (option: ToolGroupOption, event: MouseEvent, run: () => void) => {
		if (option.more) {
			if (!hold.click()) return;
			if (!option.runs || (event.target as Element).closest('.corner'))
				return moreOf === option.value ? closeMore(false) : openMore(option.value, event.currentTarget as HTMLElement);
		}
		run();
	};
	const gestures = (option: ToolGroupOption) =>
		option.more
			? {
					onpointerdown: (e: PointerEvent) => {
						const el = e.currentTarget as HTMLElement;
						hold.down(e.button, () => openMore(option.value, el));
					},
					onpointerup: hold.end,
					onpointerleave: hold.end,
					onpointercancel: hold.end,
					oncontextmenu: (e: MouseEvent) => {
						e.preventDefault();
						hold.end();
						openMore(option.value, e.currentTarget as HTMLElement);
					},
					onkeydown: (e: KeyboardEvent) => {
						if (e.key !== 'ArrowRight') return;
						e.preventDefault();
						e.stopPropagation();
						openMore(option.value, e.currentTarget as HTMLElement);
					},
					'aria-haspopup': 'menu' as const,
					'aria-expanded': moreOf === option.value
				}
			: {};

	const focusItem = (index: number) => items[index]?.focus();
	const show = async () => {
		if (!trigger) return;
		const r = trigger.getBoundingClientRect();
		root = parseFloat(getComputedStyle(document.documentElement).fontSize);
		at = { left: r.left, top: r.bottom + 2 };
		open = true;
		await tick();
		if (menu) {
			const m = menu.getBoundingClientRect();
			at = menuPlace(r, m, { width: window.innerWidth, height: window.innerHeight }, !!trigger.closest('[aria-orientation="vertical"], .vertical'));
		}
		focusItem(toggles ? 0 : activeIndex(options, value));
	};
	const close = (refocus: boolean) => {
		open = false;
		moreOf = null;
		if (refocus) trigger?.focus();
	};
	const choose = (next: string) => {
		onchoose(next);
		if (!toggles || actions) close(true);
	};
	$effect(() => (open ? closeOnOutsideTap(() => [menu, trigger], () => close(false)) : undefined));
	const triggerKey = (event: KeyboardEvent) => {
		if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
		event.preventDefault();
		event.stopPropagation();
		void show();
	};
	const menuKey = (event: KeyboardEvent) => {
		if (event.key === 'Escape') {
			event.preventDefault();
			event.stopPropagation();
			close(true);
			return;
		}
		if (event.key === 'Tab') return close(false);
		const index = items.indexOf(document.activeElement as HTMLButtonElement);
		const next = menuStep(event.key, index < 0 ? activeIndex(options, value) : index, options.length);
		if (next === null) return;
		event.preventDefault();
		event.stopPropagation();
		focusItem(next);
	};
</script>

<svelte:window
	onresize={() => {
		if (open) close(false);
	}}
/>

<span class="tool-group" role="group" aria-label={label}>
	{#if expanded}
		{#each options as option (option.value)}
			<button
				type="button"
				class="tool"
				class:on={isOn(option)}
				aria-pressed={isOn(option)}
				title={option.label}
				aria-label={option.label}
				disabled={option.disabled}
				data-testid={option.testid}
				class:cornered={option.corner !== undefined}
				{...gestures(option)}
				onclick={(e) => press(option, e, () => onchoose(option.value))}
				><Icon name={option.icon} size="1rem" strokeWidth={2} />{#if option.corner !== undefined}<span class="corner">{option.corner}</span>{/if}</button
			>
		{/each}
		{#if moreOption?.more && moreAt}<ToolMore more={moreOption.more} anchor={moreAt} onclose={closeMore} />{/if}
	{:else}
		<button
			bind:this={trigger}
			type="button"
			class="tool more"
			class:open
			aria-haspopup="menu"
			aria-expanded={open}
			aria-controls={open ? menuId : undefined}
			title="{label}: {buttonName}"
			aria-label="{label}: {buttonName}"
			data-testid={testid}
			onclick={() => (open ? close(false) : void show())}
			onkeydown={triggerKey}
		>
			<Icon name={buttonIcon} size="1rem" strokeWidth={2} />
		</button>
		{#if open}
			<!-- svelte-ignore a11y_interactive_supports_focus -->
			<div bind:this={menu} id={menuId} class="flyout" role="menu" aria-label={label} tabindex="-1" data-sc-tip="side" popover="manual" {@attach (node) => node.showPopover?.()} style:left={toRem(at.left, root)} style:top={toRem(at.top, root)} onkeydown={menuKey}>
				{#each options as option, i (option.value)}
					<button
						bind:this={items[i]}
						type="button"
						class="item"
						class:on={isOn(option)}
						role={actions ? 'menuitem' : toggles ? 'menuitemcheckbox' : 'menuitemradio'}
						aria-checked={actions ? undefined : isOn(option)}
						tabindex={(toggles ? i === 0 : option.value === active.value) ? 0 : -1}
						title={option.label}
						disabled={option.disabled}
						data-testid={option.testid}
						{...gestures(option)}
						onclick={(e) => press(option, e, () => choose(option.value))}
					>
						<Icon name={option.icon} size="1rem" strokeWidth={2} /><span class="name">{option.name}</span>{#if option.corner !== undefined}<span class="corner">{option.corner}</span>{/if}{#if option.key}<kbd>{option.key}</kbd>{/if}
					</button>
				{/each}
				{#if moreOption?.more && moreAt}<ToolMore more={moreOption.more} anchor={moreAt} onclose={closeMore} />{/if}
			</div>
		{/if}
	{/if}
</span>

<style>
	.tool-group {
		flex: none;
		display: inline-flex;
		align-items: center;
		gap: 0.125rem;
	}
	.tool {
		position: relative;
		display: inline-grid;
		place-items: center;
		width: var(--kit-h, var(--control-height));
		height: var(--kit-h, var(--control-height));
		padding: 0;
		border: 0;
		/* in a Pill: round and concentric with it (--kit-h / --kit-r), as the kit's IconButton */
		border-radius: var(--kit-r, var(--editor-radius));
		background: var(--kit-icon-button-rest-ground);
		color: var(--kit-icon-button-rest-text);
		cursor: pointer;
	}
	.tool.on,
	.tool.open {
		background: var(--kit-icon-button-on-ground);
		color: var(--kit-icon-button-on-text);
		text-shadow: none;
	}
	.tool.on :global(svg),
	.tool.open :global(svg) {
		filter: none;
	}
	.more::after {
		content: '';
		position: absolute;
		right: 0.125rem;
		bottom: 0.125rem;
		border: 0.15rem solid transparent;
		border-right-color: var(--tool-muted);
		border-bottom-color: var(--tool-muted);
	}
	.flyout {
		/* a popover (RULES H15): in the top layer, over every floating panel, whatever stacking context the toolbar sits in */
		position: fixed;
		inset: auto;
		margin: 0;
		overflow: visible;
		display: flex;
		flex-direction: column;
		min-width: 9rem;
		padding: 0.25rem;
		border: var(--editor-edge) solid var(--kit-menu-rest-border);
		border-radius: var(--kit-radius-box);
		background: var(--kit-menu-rest-ground);
		color: var(--tool-text);
		outline: none;
		text-shadow: var(--tool-halo);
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
	/* a tool's value in its corner (the icon steps up-left for it) – its own target: a press there opens the settings */
	.cornered > :global(svg) {
		translate: -0.1875rem -0.1875rem;
	}
	.tool > .corner {
		position: absolute;
		right: 0.0625rem;
		bottom: 0;
		padding: 0 0.125rem;
		font-size: var(--type-caption-size);
		line-height: 1;
	}
	.corner {
		font-variant-numeric: tabular-nums;
	}
	.tool:not(.on) > .corner {
		opacity: 0.6;
	}
	kbd {
		font: inherit;
		font-size: var(--editor-small);
		color: var(--tool-muted);
	}
	.tool:disabled,
	.item:disabled {
		opacity: var(--kit-icon-button-disabled-opacity);
		cursor: default;
	}
	.tool:focus-visible,
	.item:focus-visible {
		outline: 2px solid var(--kit-focus-rest-ring);
		outline-offset: -2px;
	}
	@media (hover: hover) {
		.tool:not(.on, .open, :disabled):hover {
			background: var(--kit-icon-button-hover-ground);
		}
		.item:not(.on, :disabled):hover {
			background: var(--kit-menu-item-hover-ground);
		}
	}
</style>
