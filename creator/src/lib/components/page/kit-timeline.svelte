<script lang="ts">
	import { onMount } from 'svelte';
	import { loadEditorWidgets, type TimelineWidget } from '$lib/spores/wasm.ts';

	let { day }: { day: boolean } = $props();
	let canvas: HTMLCanvasElement;
	let widget = $state.raw<TimelineWidget>();
	let failed = $state(false);
	let frame = 0;

	function paint(retry = true) {
		cancelAnimationFrame(frame);
		frame = requestAnimationFrame(() => {
			try {
				if (widget?.frame() === false && retry) paint(false);
			} catch {
				failed = true;
			}
		});
	}

	$effect(() => {
		widget?.set_theme(day);
		paint();
	});

	onMount(() => {
		const events = new AbortController();
		let observer: ResizeObserver | undefined;
		let pointer: number | undefined;
		const fit = () => {
			const scale = Math.min(window.devicePixelRatio || 1, 2);
			widget?.resize(Math.round(canvas.clientWidth * scale), Math.round(canvas.clientHeight * scale), scale);
			paint();
		};
		const at = (e: PointerEvent | WheelEvent) => {
			const r = canvas.getBoundingClientRect();
			return [e.clientX - r.left, e.clientY - r.top] as const;
		};
		const finish = (e: PointerEvent, cancel: boolean) => {
			if (e.pointerId !== pointer) return;
			pointer = undefined;
			if (cancel) widget?.pointer_cancel();
			else {
				widget?.pointer_move(...at(e));
				widget?.pointer_up();
			}
			paint();
		};
		const { signal } = events;
		canvas.addEventListener('pointerdown', (e) => {
			if (e.button !== 0 || pointer !== undefined || !widget?.pointer_down(...at(e))) return;
			canvas.setPointerCapture(e.pointerId);
			pointer = e.pointerId;
			paint();
		}, { signal });
		canvas.addEventListener('pointermove', (e) => {
			if (pointer === e.pointerId && widget?.pointer_move(...at(e))) paint();
		}, { signal });
		canvas.addEventListener('pointerup', (e) => finish(e, false), { signal });
		canvas.addEventListener('pointercancel', (e) => finish(e, true), { signal });
		canvas.addEventListener('lostpointercapture', (e) => finish(e, true), { signal });
		canvas.addEventListener('wheel', (e) => {
			const scale = e.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16
				: e.deltaMode === WheelEvent.DOM_DELTA_PAGE ? canvas.clientHeight : 1;
			const dx = e.shiftKey && !e.deltaX ? e.deltaY : e.deltaX;
			const dy = e.shiftKey && !e.deltaX ? 0 : e.deltaY;
			if (!widget?.wheel(...at(e), dx * scale, dy * scale, e.ctrlKey || e.metaKey)) return;
			e.preventDefault();
			paint();
		}, { signal, passive: false });

		async function start() {
			const { TimelineSample } = await loadEditorWidgets('/live/');
			if (signal.aborted) return;
			let sample: TimelineWidget;
			try {
				sample = await TimelineSample.create(canvas, 'auto');
			} catch (error) {
				if (signal.aborted) return;
				sample = await TimelineSample.create(canvas, 'webgl2').catch(() => { throw error; });
			}
			if (signal.aborted) {
				sample.free();
				return;
			}
			widget = sample;
			observer = new ResizeObserver(fit);
			observer.observe(canvas);
			fit();
		}
		start().catch(() => {
			if (!signal.aborted) failed = true;
		});
		return () => {
			events.abort();
			observer?.disconnect();
			cancelAnimationFrame(frame);
			widget?.free();
		};
	});
</script>

<canvas bind:this={canvas} aria-label="Timeline sample" title="Drag clips to move or trim. Scroll to pan, Ctrl or Command and scroll to zoom."></canvas>
{#if failed}
	<p class="sc-empty">The timeline could not load.</p>
{/if}

<style>
	canvas {
		display: block;
		width: 100%;
		height: 10rem;
		touch-action: none;
	}
</style>
