<script lang="ts" module>
	import { MenuItem } from '@scutoons/ui/editor';
	import { clipboard, type ClipHandler } from '$lib/editor/clipboard.svelte.ts';
	import { m } from '$lib/paraglide/messages.js';

	export { clipItems };

	export function stepMenuFocus(event: KeyboardEvent, menu: Element | null) {
		if (!menu || (event.key !== 'ArrowDown' && event.key !== 'ArrowUp')) return;
		const items = [...menu.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')];
		const i = items.indexOf(document.activeElement as HTMLButtonElement);
		items[(i + (event.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length]?.focus();
		event.preventDefault();
		event.stopPropagation();
	}
</script>

{#snippet clipItems(close: () => void, target?: () => ClipHandler | null)}
	<MenuItem icon="copy" label={m['creator.clip_copy']()} onclick={() => { close(); clipboard.copyFromMenu(false, target?.()); }} data-testid="clip-copy" />
	<MenuItem icon="scissors" label={m['creator.clip_cut_action']()} onclick={() => { close(); clipboard.copyFromMenu(true, target?.()); }} data-testid="clip-cut" />
	<MenuItem icon="clipboard" label={m['creator.clip_paste']()} onclick={() => { close(); clipboard.pasteFromMenu(false, target); }} data-testid="clip-paste" />
	<MenuItem label={m['creator.clip_paste_settings']()} onclick={() => { close(); clipboard.pasteFromMenu(true, target); }} data-testid="clip-paste-settings" />
{/snippet}

<script lang="ts">
	import { tick } from 'svelte';
	import { liveRegion } from '@scutoons/ui';
	import { MenuPanel } from '@scutoons/ui/editor';
	import { nativeClipMenu } from '$lib/editor/clipboard.svelte.ts';

	let at = $state<{ x: number; y: number } | null>(null);
	let menu = $state<HTMLElement | null>(null);

	async function onContextMenu(event: MouseEvent) {
		if (nativeClipMenu(event)) return;
		const target = event.target as Element;
		const region = target.closest<HTMLElement>('[data-sc-region]')?.dataset.scRegion;
		if (!clipboard.handles(region)) return;
		event.preventDefault();
		if (region) liveRegion.set(region);
		at = { x: event.clientX, y: event.clientY };
		await tick();
		if (!menu) return;
		// inside the window: flip left / up where it would leave it
		const box = menu.getBoundingClientRect();
		at = { x: Math.max(0, Math.min(at.x, window.innerWidth - box.width)), y: Math.max(0, Math.min(at.y, window.innerHeight - box.height)) };
		menu.querySelector<HTMLButtonElement>('button')?.focus();
	}

	/** the pointer's place in rem (sizes and places in rem, also from JS – DESIGN.md) */
	const rem = () => parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;

	function close() {
		at = null;
	}

	function onKeydown(event: KeyboardEvent) {
		if (!at) return;
		if (event.key === 'Escape') {
			event.preventDefault();
			close();
			return;
		}
		stepMenuFocus(event, menu);
	}

	function onPointerDown(event: PointerEvent) {
		if (at && !menu?.contains(event.target as Node)) close();
	}
</script>

<svelte:window oncontextmenu={onContextMenu} onkeydown={onKeydown} onpointerdown={onPointerDown} onscroll={close} onresize={close} />

{#if at}
	<div class="clip-menu" bind:this={menu} style:left="{at.x / rem()}rem" style:top="{at.y / rem()}rem">
		<MenuPanel width="12rem" aria-label={m['creator.clip_menu']()} data-testid="clip-menu">
			{@render clipItems(close)}
		</MenuPanel>
	</div>
{/if}

<style>
	.clip-menu {
		position: fixed;
		z-index: 200;
	}
</style>
