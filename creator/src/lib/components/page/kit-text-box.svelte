<script lang="ts" module>
	export const TEXT_BOX_STATES = ['rest', 'hover', 'selected', 'editing', 'tail', 'dragged'] as const;
	export type TextBoxState = (typeof TEXT_BOX_STATES)[number];
</script>

<script lang="ts">
	import { onMount, tick, untrack } from 'svelte';
	import type { Dialog } from '@scutoons/content';
	import { ContentDoc } from '$lib/editor/doc.svelte.ts';
	import SliceCanvas from '$lib/components/slice/slice-canvas.svelte';

	/**
	 * One text box on the slice editor's own canvas, in one state. The canvas is the real one on a document kept in this
	 * cell only; a state the canvas keeps to itself (editing, a drag, a tail drag) is reached the way a person reaches it –
	 * a double click, a pointer pressed and moved and not let go. Every cell but hover is inert: nothing on it takes the
	 * pointer or the focus, so the states stay as shown.
	 */
	let { dialog, lang, shown, zoom }: { dialog: Dialog; lang: string; shown: TextBoxState; zoom: number } = $props();

	const SLICE = ['scenes', 0, 'representations', 0, 'slices', 0];
	const doc = untrack(() => {
		const d = new ContentDoc(`chapter:kit:${lang}`, [lang], lang);
		d.data = { [lang]: { scenes: [{ id: 'story-kit', canon: 'kit', representations: [{ kind: 'webtoon', id: 'kit', slices: [{ dialog: [structuredClone($state.snapshot(dialog))] }] }] }] } };
		d.loading = false;
		return d;
	});
	const selection = untrack(() => (shown === 'rest' || shown === 'hover' ? null : { kind: 'dialog' as const, index: 0 }));
	let cell: HTMLDivElement | undefined = $state();

	const frame = () => new Promise((done) => requestAnimationFrame(() => done(null)));
	const pointer = (type: string, x: number, y: number) => new PointerEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, pointerId: 1, button: 0, isPrimary: true });

	onMount(() => {
		if (shown !== 'editing' && shown !== 'tail' && shown !== 'dragged') return;
		let gone = false;
		(async () => {
			// the canvas measures its boxes on the frame after it lays out
			await tick();
			await frame();
			await frame();
			if (gone || !cell) return;
			const overlay = cell.querySelector<HTMLElement>('.overlay');
			const box = cell.querySelector<HTMLElement>('.box.kind-dialog');
			if (!overlay || !box) return;
			const r = box.getBoundingClientRect();
			if (shown === 'editing') {
				overlay.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
			} else if (shown === 'dragged') {
				const x = r.left + r.width / 2;
				const y = r.top + r.height / 2;
				box.dispatchEvent(pointer('pointerdown', x, y));
				overlay.dispatchEvent(pointer('pointermove', x + overlay.clientWidth * 0.06, y + overlay.clientHeight * 0.08));
			} else {
				const tip = cell.querySelector<HTMLElement>('[data-testid="tail-tip"]');
				if (!tip) return;
				const t = tip.getBoundingClientRect();
				const x = t.left + t.width / 2;
				const y = t.top + t.height / 2;
				tip.dispatchEvent(pointer('pointerdown', x, y));
				tip.dispatchEvent(pointer('pointermove', x + overlay.clientWidth * 0.25, y + overlay.clientHeight * 0.06));
			}
		})();
		return () => {
			gone = true;
		};
	});
</script>

<div class="cell" bind:this={cell} inert={shown !== 'hover'} data-kit-text-box={shown}>
	<SliceCanvas {doc} slicePath={SLICE} locale={lang} {selection} {zoom} live onselect={() => {}} />
</div>

<style>
	/* the slice's edge: the canvas has no art here, its ground is the stage's */
	.cell {
		display: block;
		width: max-content;
		border: var(--editor-edge) dashed var(--tool-line);
	}
</style>
