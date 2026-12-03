<script lang="ts">
	import { onMount } from 'svelte';
	import { Button, Pill, PillTabs, ScrubNumber } from '@scutoons/ui/editor';
	import { loadEditorWidgets, type TimelineWidget } from '$lib/spores/wasm.ts';
	import TimelineCurveControls from '$lib/components/page/timeline-curve-controls.svelte';

	const rulerModes = [
		{ id: 'time', label: 'Time', title: 'Show and snap to time' },
		{ id: 'beats', label: 'Beats', title: 'Show and snap to beats' },
		{ id: 'both', label: 'Both', title: 'Show both rulers and snap to the nearest grid line' }
	];
	let { day }: { day: boolean } = $props();
	let canvas: HTMLCanvasElement;
	let widget = $state.raw<TimelineWidget>();
	let rulerMode = $state<string>();
	let bpm = $state<number>();
	let curveOpen = $state(false);
	let picked = $state(0);
	let mode = $state<string>();
	let failed = $state(false);
	let frame = 0;

	function paint(retry = true) {
		curveOpen = widget?.curve_open() ?? false;
		picked = widget?.picked_keys() ?? 0;
		mode = widget?.curve_mode();
		cancelAnimationFrame(frame);
		frame = requestAnimationFrame(() => {
			try {
				if (widget?.frame() === false && retry) paint(false);
			} catch {
				failed = true;
			}
		});
	}

	function selectRuler(mode: string) {
		if (!widget) return;
		widget.set_ruler_mode(mode);
		rulerMode = widget.ruler_mode();
		paint();
	}

	function setTempo(value: number | undefined) {
		if (!widget || value === undefined) return;
		widget.set_bpm(value);
		bpm = widget.bpm();
		paint();
	}

	function tapTempo() {
		if (!widget) return;
		widget.tap_tempo(performance.now());
		bpm = widget.bpm();
		paint();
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
		const at = (e: MouseEvent) => {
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
			canvas.focus({ preventScroll: true });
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
		canvas.addEventListener('dblclick', (e) => {
			if (widget?.add_key_at(...at(e))) paint();
		}, { signal });
		canvas.addEventListener('keydown', (e) => {
			if (e.repeat || e.altKey || e.ctrlKey || e.metaKey || !widget?.key(e.key)) return;
			e.preventDefault();
			paint();
		}, { signal });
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
			rulerMode = sample.ruler_mode();
			bpm = sample.bpm();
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

{#if widget && !failed}
	<div class="timeline-controls">
		<Pill><PillTabs items={rulerModes} on={rulerMode} onselect={selectRuler} label="Timeline ruler" /></Pill>
		<div class="tempo-field">
			<ScrubNumber label="Tempo (BPM)" unit="BPM" value={bpm} step={0.1} required onchange={setTempo} />
		</div>
		<Button title="Tap in time to set the tempo" onclick={tapTempo}>Tap tempo</Button>
	</div>
	{#if curveOpen}
		<TimelineCurveControls {widget} {picked} {mode} onchange={paint} />
	{/if}
{/if}
<canvas
	bind:this={canvas}
	class:curve-open={curveOpen}
	data-testid="kit-timeline-canvas"
	tabindex="0"
	aria-label="Timeline with clips, curve keys and media"
	title="Click Picture, then Curve to open its graph. Drag a key or a Bezier handle, or drag empty space to pick keys. Double-click empty space or press Insert at the playhead to add a key. Press Delete to remove picked keys. Drag the ruler or media to scrub. Scroll to pan, Ctrl or Command and scroll to zoom."
></canvas>
{#if failed}
	<p class="sc-empty">The timeline could not load.</p>
{/if}

<style>
	.timeline-controls {
		display: flex;
		align-items: center;
		gap: var(--editor-gap);
		margin-block-end: var(--editor-gap);
	}
	.tempo-field {
		width: 7rem;
	}
	canvas {
		display: block;
		width: 100%;
		height: 22rem;
		touch-action: none;
	}
	canvas.curve-open {
		height: 33rem;
	}
</style>
