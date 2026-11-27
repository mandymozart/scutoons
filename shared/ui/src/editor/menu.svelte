<script lang="ts" generics="Id extends string = string">
	import { onDestroy, tick, type Snippet } from 'svelte';
	import { clickOutside } from '../click-outside.ts';
	import IconButton from './icon-button.svelte';
	import { menuDwell } from './menu-dwell.ts';
	import MenuPanel from './menu-panel.svelte';
	let {
		label,
		role = 'menu',
		trigger,
		anchor,
		origin,
		icon = 'menu',
		about,
		dot = false,
		align = 'end',
		side = 'below',
		width = '17rem',
		beside,
		submenus,
		submenu = $bindable(null),
		testid,
		menuTestid,
		besideTestid,
		open = $bindable(false),
		onclose,
		children
	}: {
		label: string;
		role?: 'menu' | 'listbox';
		trigger?: Snippet<[open: boolean, toggle: (event: MouseEvent) => void]>;
		anchor?: HTMLElement | { x: number; y: number };
		origin?: HTMLElement;
		icon?: string;
		about?: string;
		dot?: boolean;
		align?: 'start' | 'end';
		side?: 'below' | 'above';
		width?: string;
		beside?: Snippet<[close: () => void, id: Id]>;
		submenus?: { id: Id; label: string; width: string }[];
		submenu?: Id | null;
		testid?: string;
		menuTestid?: string;
		besideTestid?: string;
		open?: boolean;
		onclose?: (event?: Event) => void;
		children: Snippet<[close: () => void, focusTrigger: () => void, item: typeof submenuItem]>;
	} = $props();

	let host: HTMLDivElement;
	const uid = $props.id();
	const triggerId = (id: Id) => `${uid}-trigger-${id}`;
	const panelId = (id: Id) => `${uid}-panel-${id}`;
	let pointerOpened: Id | null = null;
	function focusTrigger() {
		const target = origin ?? host.querySelector('button');
		if (target?.isConnected) target.focus({ preventScroll: true });
	}
	function firstAction(panel: Element | null) {
		panel?.querySelector<HTMLElement>('button:not(:disabled), a[href]')?.focus({ preventScroll: true });
	}

	function closeChild(restoreFocus = false) {
		dwell.cancel();
		if (submenu === null) return;
		const panel = document.getElementById(panelId(submenu));
		if (restoreFocus || panel?.contains(document.activeElement)) {
			document.getElementById(triggerId(submenu))?.focus({ preventScroll: true });
		}
		submenu = pointerOpened = null;
	}

	const dwell = menuDwell<Id>((id) => {
		if (!open) return;
		closeChild();
		submenu = pointerOpened = id;
	}, () => closeChild());
	onDestroy(dwell.cancel);
	async function focusChild(id: Id) {
		await tick();
		if (!open || submenu !== id) return;
		const panel = document.getElementById(panelId(id));
		if (panel && !panel.contains(document.activeElement)) firstAction(panel);
	}

	$effect(() => {
		if (!open) {
			dwell.cancel();
			submenu = pointerOpened = null;
		} else if (submenu !== null && pointerOpened !== submenu) {
			void focusChild(submenu);
		}
	});

	function openChild(id: Id) {
		dwell.cancel();
		if (submenu !== id) closeChild();
		submenu = id;
		pointerOpened = null;
		void focusChild(id);
	}

	function leaveChild(event: PointerEvent) {
		if (event.pointerType === 'touch') return;
		if (submenu === null) dwell.cancel();
		else dwell.leave();
	}
	function submenuItem(id: Id) {
		function rest(event: PointerEvent) {
			if (event.pointerType === 'touch') return;
			if (submenu === id) dwell.cancel();
			else dwell.enter(id);
		}
		return {
			id: triggerId(id),
			'aria-controls': panelId(id),
			'data-menu-submenu': id,
			expanded: submenu === id,
			onpointerenter: rest,
			onpointermove: rest,
			onpointerleave: leaveChild,
			onclick: () => {
				if (submenu === id && pointerOpened !== id) closeChild(true);
				else openChild(id);
			},
			onkeydown: (event: KeyboardEvent) => {
				if (event.key !== 'ArrowRight') return;
				event.preventDefault();
				openChild(id);
			}
		};
	}

	function overSibling(event: PointerEvent) {
		const row = event.target instanceof Element && event.target.closest('.kit-menu-item');
		if (event.pointerType !== 'touch' && row && !row.hasAttribute('data-menu-submenu')) closeChild();
	}

	const close = (event?: Event) => {
		dwell.cancel();
		if (!open) return;
		open = false;
		submenu = pointerOpened = null;
		onclose?.(event);
	};
	function dismiss(event: Event) {
		if (!open) return;
		if (event instanceof KeyboardEvent) {
			event.preventDefault();
			event.stopPropagation();
			if (submenu !== null) {
				closeChild(true);
				return;
			}
		}
		const target = event instanceof KeyboardEvent ? origin ?? host.querySelector('button') : null;
		close(event);
		if (target?.isConnected) target.focus({ preventScroll: true });
	}

	async function toggle(event: MouseEvent) {
		if (open) return close();
		open = true;
		if ((!submenus && role !== 'listbox') || event.detail !== 0) return;
		await tick();
		if (!open) return;
		const panel = host.querySelector(`.drop > [role="${role}"]`);
		const selected = role === 'listbox' ? panel?.querySelector<HTMLElement>('[role="option"][aria-selected="true"]') : null;
		if (selected) selected.focus({ preventScroll: true });
		else firstAction(panel);
	}
	function childKeys(event: KeyboardEvent) {
		if (event.key !== 'ArrowLeft') return;
		event.preventDefault();
		closeChild(true);
	}

	function place(node: HTMLElement) {
		const source = anchor;
		const trigger = origin;
		if (!source) return;
		const position = () => {
			const { left: x, bottom: y } = source instanceof HTMLElement
				? source.getBoundingClientRect()
				: { left: source.x, bottom: source.y };
			const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
			const fit = (value: number, space: number) => Math.max(0.5, Math.min(value / rem, space / rem - 0.5));
			node.style.left = fit(x, window.innerWidth - node.offsetWidth) + 'rem';
			node.style.top = fit(y, window.innerHeight - node.offsetHeight) + 'rem';
		};

		node.showPopover();
		position();
		firstAction(node);
		const resize = new ResizeObserver(position);
		resize.observe(node);
		const removed = new MutationObserver(() => {
			if (trigger && !trigger.isConnected) close();
		});
		removed.observe(document.body, { childList: true, subtree: true });
		window.addEventListener('resize', position);
		document.addEventListener('scroll', position, true);
		return () => {
			resize.disconnect();
			removed.disconnect();
			window.removeEventListener('resize', position);
			document.removeEventListener('scroll', position, true);
		};
	}
</script>

<svelte:window onblur={() => (anchor || submenus) && close()} />
<div bind:this={host} class="kit-menu" {@attach clickOutside(dismiss)}>
	{#if !anchor}
		{#if trigger}
			{@render trigger(open, toggle)}
		{:else}
			<IconButton {label} {icon} title={about ?? label} {dot} aria-expanded={open} aria-haspopup={role} onclick={toggle} data-testid={testid} />
		{/if}
	{/if}
	{#if open || submenus}
		<div class="drop {align} {side}" class:external={!!anchor} class:timed={!!submenus} hidden={!open} inert={!open} popover={anchor ? 'manual' : undefined} {@attach place}>
			<MenuPanel {width} {role} aria-label={label} data-testid={menuTestid ?? (testid ? `${testid}-menu` : undefined)} onpointerover={submenus ? overSibling : undefined} onfocusout={submenus ? dwell.cancel : undefined}>
				{@render children(close, focusTrigger, submenuItem)}
			</MenuPanel>
			{#if submenus && beside}
				<div class="children">
					{#each submenus as { id, label, width } (id)}
						<MenuPanel
							{width}
							class="timed child"
							id={panelId(id)}
							aria-label={label}
							hidden={submenu !== id}
							inert={submenu !== id}
							data-testid={submenu === id ? besideTestid : undefined}
							onpointerenter={dwell.cancel}
							onpointerleave={leaveChild}
							onkeydown={childKeys}
						>
							{@render beside(() => (close(), focusTrigger()), id)}
						</MenuPanel>
					{/each}
				</div>
			{/if}
		</div>
	{/if}
</div>

<style>
	.kit-menu {
		position: relative;
		flex: none;
	}
	.drop {
		position: absolute;
		z-index: 60;
		top: calc(100% + var(--kit-inset) + 0.43rem);
		display: flex;
		align-items: flex-start;
		gap: var(--kit-seam);
	}
	.above {
		top: auto;
		bottom: calc(100% + var(--kit-inset) + 0.43rem);
		align-items: flex-end;
	}
	.end {
		right: calc(-1 * var(--kit-inset));
		flex-direction: row-reverse;
	}
	.start {
		left: calc(-1 * var(--kit-inset));
	}
	.drop.external {
		position: fixed;
		inset: auto;
		margin: 0;
		padding: 0;
		border: 0;
		background: transparent;
	}
	.children {
		display: grid;
		align-items: start;
	}
	.end .children {
		justify-items: end;
	}
	.children > :global(.child) {
		grid-area: 1 / 1;
	}
	.drop.timed,
	.children > :global(.timed) {
		opacity: 1;
		translate: 0;
		transition: opacity 120ms ease, translate 120ms ease, display 120ms allow-discrete;
	}
	.drop.timed[hidden],
	.children > :global(.timed[hidden]) {
		display: none;
		opacity: 0;
		pointer-events: none;
		transition: opacity 80ms ease, display 80ms allow-discrete;
	}
	@starting-style {
		.drop.timed:not([hidden]),
		.children > :global(.timed:not([hidden])) {
			opacity: 0;
			translate: 0 0.25rem;
		}
	}
</style>
