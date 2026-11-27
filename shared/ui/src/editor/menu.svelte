<script lang="ts">
	import type { Snippet } from 'svelte';
	import { clickOutside } from '../click-outside.ts';
	import IconButton from './icon-button.svelte';
	import MenuPanel from './menu-panel.svelte';

	let {
		label,
		anchor,
		origin,
		icon = 'menu',
		about,
		dot = false,
		align = 'end',
		side = 'below',
		width = '17rem',
		beside,
		besideWidth = '19rem',
		besideOpen = false,
		testid,
		menuTestid,
		besideTestid,
		open = $bindable(false),
		onclose,
		children
	}: {
		label: string;
		anchor?: HTMLElement | { x: number; y: number };
		origin?: HTMLElement;
		icon?: string;
		about?: string;
		dot?: boolean;
		align?: 'start' | 'end';
		side?: 'below' | 'above';
		width?: string;
		beside?: Snippet<[close: () => void]>;
		besideWidth?: string;
		besideOpen?: boolean;
		testid?: string;
		menuTestid?: string;
		besideTestid?: string;
		open?: boolean;
		onclose?: (event?: Event) => void;
		children: Snippet<[close: () => void]>;
	} = $props();

	let host: HTMLDivElement;

	const close = (event?: Event) => {
		if (!open) return;
		open = false;
		onclose?.(event);
	};

	function dismiss(event: Event) {
		if (!open) return;
		let target: HTMLElement | null = null;
		if (event instanceof KeyboardEvent) {
			event.preventDefault();
			event.stopPropagation();
			target = origin ?? host.querySelector('button');
		}
		close(event);
		if (target?.isConnected) target.focus({ preventScroll: true });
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
		node.querySelector<HTMLElement>('button:not(:disabled), a[href]')?.focus({ preventScroll: true });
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

<svelte:window onblur={() => anchor && close()} />

<div bind:this={host} class="kit-menu" {@attach clickOutside(dismiss)}>
	{#if !anchor}
		<IconButton {label} {icon} title={about ?? label} {dot} aria-expanded={open} aria-haspopup="menu" onclick={() => (open ? close() : (open = true))} data-testid={testid} />
	{/if}
	{#if open}
		<div class="drop {align} {side}" class:external={!!anchor} popover={anchor ? 'manual' : undefined} {@attach place}>
			<MenuPanel {width} aria-label={label} data-testid={menuTestid ?? (testid ? `${testid}-menu` : undefined)}>{@render children(close)}</MenuPanel>
			{#if beside}<MenuPanel width={besideWidth} open={besideOpen} data-testid={besideTestid}>{@render beside(close)}</MenuPanel>{/if}
		</div>
	{/if}
</div>

<style>
	.kit-menu {
		position: relative;
		flex: none;
	}
	/* under the pill the button sits in (its inset, then deck-kit's 0.43rem), flush with the pill's outer end */
	.drop {
		position: absolute;
		z-index: 60;
		top: calc(100% + var(--kit-inset) + 0.43rem);
		display: flex;
		align-items: flex-start;
		gap: var(--kit-seam);
	}
	/* a menu along the bottom of the window opens upward */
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
</style>
