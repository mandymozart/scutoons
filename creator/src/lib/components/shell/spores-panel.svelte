<script lang="ts">
	import { onMount } from 'svelte';
	import { Button } from '@scutoons/ui/editor';
	import SporeFaceEditor from '$lib/components/shell/spore-face-editor.svelte';
	import { shell } from '$lib/shell/shell.svelte.ts';
	import { dispatchSporeGesture } from '$lib/spores/dispatch.ts';
	import { sporeScope } from '$lib/spores/scope.svelte.ts';
	import { SporesView, type SporeGesture } from '$lib/spores/view.ts';
	import { m } from '$lib/paraglide/messages.js';
	import { getLocale } from '$lib/paraglide/runtime.js';

	/**
	 * The Spores tab (#763): the front item's weave of the spore network, drawn by the Spores widget (deck-spores in
	 * wasm) – the same canvas the deck editor's node view is. What the item offers (lib/spores/scope.svelte.ts) is drawn;
	 * an item without a projector yet offers nothing.
	 */
	let host = $state<HTMLDivElement>();
	let canvas = $state<HTMLCanvasElement>();
	let view = $state.raw<SporesView | null>(null);
	let failed = $state('');

	const weave = $derived(sporeScope.offer?.weave() ?? null);
	let selected = $state('');
	let faceOpen = $state(false);
	const spore = $derived(weave?.spores.find((node) => node.id === selected));

	function ongesture(gesture: SporeGesture) {
		dispatchSporeGesture(sporeScope.offer, gesture);
	}

	onMount(() => {
		if (!host || !canvas) return;
		const v = new SporesView(host, canvas, ongesture, '/live/', (ids) => {
			const next = ids[0] ?? '';
			if (next !== selected) {
				selected = next;
				faceOpen = false;
			}
		});
		view = v;
		v.theme(shell.settings.theme !== 'day');
		v.start().catch((e) => (failed = String(e)));
		return () => v.stop();
	});

	$effect(() => {
		view?.show(weave);
	});
	$effect(() => {
		view?.theme(shell.settings.theme !== 'day');
	});
</script>

<div class="spores-frame">
	<div class="spores" bind:this={host} data-testid="spores">
		<canvas bind:this={canvas} class:hidden={!weave} inert={sporeScope.offer?.busy} aria-busy={sporeScope.offer?.busy} aria-describedby={weave?.problems.length ? 'spores-diagnostics' : undefined}></canvas>
		{#if weave?.problems.length}
			<ul class="spores-diagnostics" id="spores-diagnostics" data-testid="spores-diagnostics">
				{#each weave.problems as problem}
					<li>{weave.spores.find((spore) => spore.id === problem.at)?.label ?? problem.at}: {problem.text}</li>
				{/each}
			</ul>
		{/if}
		{#if spore?.interface && sporeScope.offer?.editFace}
			<div class="face-tools" class:expanded={faceOpen} inert={sporeScope.offer?.busy}>
				<Button variant="quiet" aria-expanded={faceOpen} onclick={() => (faceOpen = !faceOpen)}>{getLocale() === 'de' ? 'Sporenfläche' : 'Spore face'}</Button>
				{#if faceOpen}<SporeFaceEditor {spore} onedit={(face) => sporeScope.offer?.editFace?.(spore.id, face)} />{/if}
			</div>
		{/if}
		{#if sporeScope.offer?.busy}<p class="sc-empty" role="status">{getLocale() === 'de' ? 'Wird gespeichert …' : 'Saving …'}</p>{/if}
		{#if failed}
			<p class="sc-empty">{m['shell.spores_failed']()}</p>
		{:else if !weave}
			<p class="sc-empty">{m['shell.spores_none']()}</p>
		{/if}
	</div>
</div>

<style>
	.face-tools {
		position: absolute;
		right: 0.5rem;
		bottom: 0.5rem;

		background: var(--tool-panel);
		text-shadow: var(--tool-halo);
	}
	.face-tools.expanded {
		width: min(28rem, calc(100% - 1rem));
	}
	.spores-frame {
		box-sizing: border-box;
		height: 100%;
		padding-block: var(--stage-top, 0rem) var(--stage-bottom, 0rem);
	}
	.spores {
		position: relative;
		width: 100%;
		height: 100%;
		min-height: 12rem;
		overflow: hidden;
	}
	canvas {
		display: block;
		outline: none;
	}
	.hidden {
		visibility: hidden;
	}
	.spores-diagnostics {
		position: absolute;
		width: 1px;
		height: 1px;
		clip-path: inset(50%);
		overflow: hidden;
	}
	.sc-empty {
		position: absolute;
		inset: 1rem auto auto 1rem;
		margin: 0;
	}
</style>
