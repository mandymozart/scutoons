<script lang="ts">
	import { onMount } from 'svelte';
	import { Button, Pill } from '@scutoons/ui/editor';
	import { loadEditorWidgets, type StoryWidget } from '$lib/spores/wasm.ts';

	let { day }: { day: boolean } = $props();
	let canvas: HTMLCanvasElement;
	let chooser: HTMLInputElement;
	let widget = $state.raw<StoryWidget>();
	let problem = $state('');
	let frame = 0;
	let loadSequence = 0;

	function paint(retry = true) {
		cancelAnimationFrame(frame);
		frame = requestAnimationFrame(() => {
			try {
				if (widget?.frame() === false && retry) paint(false);
			} catch (why) {
				problem = String(why);
			}
		});
	}

	$effect(() => {
		widget?.set_theme(day);
		paint();
	});

	async function load(file: File | undefined) {
		const target = widget;
		if (!file || !target) return;
		const sequence = ++loadSequence;
		try {
			const text = await file.text();
			if (widget !== target || sequence !== loadSequence) return;
			target.load_fixture(text);
			problem = '';
			paint();
		} catch (why) {
			if (widget === target && sequence === loadSequence) problem = String(why);
		}
	}

	onMount(() => {
		const events = new AbortController();
		const { signal } = events;
		const fit = () => {
			const scale = window.devicePixelRatio || 1;
			widget?.resize(Math.round(canvas.clientWidth * scale), Math.round(canvas.clientHeight * scale), scale);
			paint();
		};
		const at = (e: MouseEvent) => {
			const r = canvas.getBoundingClientRect();
			return [e.clientX - r.left, e.clientY - r.top] as const;
		};
		canvas.addEventListener('pointerdown', (e) => {
			if (e.button !== 0 || !e.isPrimary || !widget) return;
			canvas.focus({ preventScroll: true });
			canvas.setPointerCapture(e.pointerId);
			widget.pointer_down(...at(e));
			paint();
		}, { signal });
		canvas.addEventListener('contextmenu', (e) => {
			if (!widget?.context(...at(e))) return;
			e.preventDefault();
			canvas.focus({ preventScroll: true });
			paint();
		}, { signal });
		canvas.addEventListener('keydown', (e) => {
			if (e.isComposing || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
			if (!widget?.key(e.key, e.repeat)) return;
			e.preventDefault();
			e.stopPropagation();
			paint();
		}, { signal });
		canvas.addEventListener('pointermove', (e) => {
			if (!e.isPrimary) return;
			widget?.pointer_move(...at(e));
			paint();
		}, { signal });
		canvas.addEventListener('pointerleave', (e) => {
			if (canvas.hasPointerCapture(e.pointerId)) return;
			widget?.pointer_move(-1, -1);
			paint();
		}, { signal });
		const release = () => {
			widget?.pointer_up();
			paint();
		};
		canvas.addEventListener('lostpointercapture', release, { signal });
		canvas.addEventListener('wheel', (e) => {
			const delta = e.deltaY || e.deltaX;
			const steps = e.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? -delta / 40 : -delta;
			if (!widget?.wheel(...at(e), steps)) return;
			e.preventDefault();
			paint();
		}, { signal, passive: false });

		const observer = new ResizeObserver(fit);
		observer.observe(canvas);
		void loadEditorWidgets('/live/').then(async ({ StoryWorkspace }) => {
			if (signal.aborted) return;
			const view = await StoryWorkspace.create(canvas, 'auto').catch((why) => {
				if (signal.aborted) throw why;
				return StoryWorkspace.create(canvas, 'webgl2');
			});
			if (signal.aborted) view.free();
			else {
				widget = view;
				fit();
			}
		}).catch((why) => {
			if (!signal.aborted) problem = String(why);
		});
		return () => {
			events.abort();
			observer.disconnect();
			cancelAnimationFrame(frame);
			const view = widget;
			widget = undefined;
			view?.free();
		};
	});
</script>

<div class="story-host">
	<div class="story-file">
		<input bind:this={chooser} type="file" accept=".json,application/json" hidden onchange={() => {
			void load(chooser.files?.[0]);
			chooser.value = '';
		}} />
		<Pill><Button variant="quiet" disabled={!widget} onclick={() => chooser.click()}>Open Story fixture</Button></Pill>
		{#if problem}<span role="alert">{problem}</span>{/if}
	</div>
	<canvas bind:this={canvas} aria-label="Story workspace" tabindex="0"></canvas>
</div>

<style>
	.story-host { position: absolute; inset: 0; display: flex; flex-direction: column; }
	.story-file { display: flex; align-items: center; gap: 1rem; padding: 0.5rem 1rem; }
	canvas { flex: 1; width: 100%; min-height: 0; touch-action: none; }
</style>
