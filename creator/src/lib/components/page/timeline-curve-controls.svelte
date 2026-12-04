<script lang="ts">
	import { Button, Field, Pill, PillTabs, ScrubNumber } from '@scutoons/ui/editor';
	import type { TimelineWidget } from './kit-timeline-wasm.ts';

	let { widget, picked, mode, onchange }: {
		widget: TimelineWidget;
		picked: number;
		mode?: string;
		onchange: () => void;
	} = $props();

	const tools = [
		{ id: 'normalise', label: 'Normalise' },
		{ id: 'reduce', label: 'Reduce' },
		{ id: 'smooth', label: 'Smooth' },
		{ id: 'retime', label: 'Retime' }
	];
	let tool = $state<string>();
	let error = $state('');
	let low = $state(0);
	let high = $state(1);
	let tolerance = $state(0.05);
	let width = $state(1.5);
	let scale = $state(0.8);
	let offset = $state(0);
	let modes = $derived(widget.curve_modes());
	let modeTabs = $derived(modes.map((label) => ({ id: label, label, disabled: picked === 0 })));

	function edit(action: () => void) {
		try {
			action();
			error = '';
			onchange();
		} catch (reason) {
			error = String(reason);
		}
	}

	function apply() {
		edit(() => {
			switch (tool) {
				case 'normalise': widget.normalise_keys(low, high); break;
				case 'reduce': widget.reduce_keys(tolerance); break;
				case 'smooth': widget.smooth_keys(width); break;
				case 'retime': widget.retime_keys(scale, offset); break;
			}
		});
	}
</script>

<div class="curve-controls">
	<Pill><PillTabs items={modeTabs} on={mode} onselect={(name) => edit(() => widget.set_curve_mode(name))} label="Key interpolation" /></Pill>
	<Pill><PillTabs items={tools} on={tool} onselect={(id) => { tool = tool === id ? undefined : id; error = ''; }} label="Curve tools" /></Pill>
	<span class="picked" aria-live="polite">{picked} picked</span>
</div>
{#if tool}
	<div class="curve-controls" aria-label="Curve tool parameters">
		{#if tool === 'normalise'}
			<div class="parameter">
				<Field label="Low"><ScrubNumber label="Range low" value={low} step={0.05} required onchange={(v) => low = v ?? low} /></Field>
			</div>
			<div class="parameter">
				<Field label="High"><ScrubNumber label="Range high" value={high} step={0.05} required onchange={(v) => high = v ?? high} /></Field>
			</div>
		{:else if tool === 'reduce'}
			<div class="parameter">
				<Field label="Tolerance"><ScrubNumber label="Value tolerance" value={tolerance} step={0.01} required onchange={(v) => tolerance = v ?? tolerance} /></Field>
			</div>
		{:else if tool === 'smooth'}
			<div class="parameter">
				<Field label="Width"><ScrubNumber label="Smoothing width" unit="s" value={width} step={0.1} required onchange={(v) => width = v ?? width} /></Field>
			</div>
		{:else}
			<div class="parameter">
				<Field label="Scale"><ScrubNumber label="Time scale" unit="×" value={scale} step={0.05} required onchange={(v) => scale = v ?? scale} /></Field>
			</div>
			<div class="parameter">
				<Field label="Offset"><ScrubNumber label="Time offset" unit="s" value={offset} step={0.05} required onchange={(v) => offset = v ?? offset} /></Field>
			</div>
		{/if}
		<Button title="Apply to picked keys" disabled={picked === 0} onclick={apply}>Apply</Button>
	</div>
{/if}
{#if error}<p class="sc-error" role="alert">{error}</p>{/if}

<style>
	.curve-controls {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--editor-gap);
		margin-block-end: var(--editor-gap);
	}
	.parameter {
		width: 13rem;
		max-width: 100%;
	}
	.picked {
		white-space: nowrap;
	}
</style>
