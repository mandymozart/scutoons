<script lang="ts" module>
	/** the handheld stage's words (each page brings its own: the creator's phone-words, the reader's paraglide) */
	export interface HandheldWords {
		title: string;
		start: string;
		startAr: string;
		rotationOnly: string;
		startHint: string;
		recenter: string;
		recenterHint: string;
		modeXr: string;
		modeOrientation: string;
		trackingLost: string;
		dragHint: string;
		stage: string;
	}

	/** the handheld's side the stage drives (@scutoons/content/storyboard `Handheld`), its state as plain values */
	export interface HandheldControls {
		down(e: PointerEvent): void;
		move(e: PointerEvent): void;
		up(e: PointerEvent): void;
		startXR(root: HTMLElement): void;
		startOrientation(): void;
	}
</script>

<script lang="ts">
	// The one handheld's phone screen: the stage a finger drags (rotation only), what the phone tracks, Start (AR where
	// the phone has it), Recenter – on ink, without the app's frame. The reader's camera page wraps it: its own
	// header items (`top`), status line and buttons (`actions`).
	import type { Snippet } from 'svelte';

	interface Props {
		words: HandheldWords;
		hand: HandheldControls;
		mode: 'xr' | 'orientation' | 'none';
		tracking: boolean;
		/** WebXR immersive-ar is there */
		xr: boolean;
		/** the link stands: the controls show */
		live: boolean;
		/** what the phone films (the shot, the camera's name) */
		big: string;
		/** a line over the stage (connecting, refused …); '' = none */
		status?: string;
		/** what the phone does now, one word in a chip (holding, starting, steering, recording, why not); '' = none */
		state?: string;
		/** the state's tone: a chip in the stop colour (recording, a sensor that gives nothing) */
		alert?: boolean;
		onrecenter?: () => void;
		top?: Snippet;
		actions?: Snippet;
		/** more under the stage's words (a question, a warning) */
		children?: Snippet;
	}
	const { words: w, hand, mode, tracking, xr, live, big, status = '', state = '', alert = false, onrecenter, top, actions, children }: Props = $props();
	let root = $state<HTMLElement>();
	/** #1251: one tap on the stage starts the motion while nothing runs yet (AR where the phone has it, as Start) */
	const begin = () => {
		if (mode !== 'none' || !live || !root) return;
		if (xr) hand.startXR(root);
		else hand.startOrientation();
	};
	const tracked = $derived(mode === 'xr' ? (tracking ? w.modeXr : w.trackingLost) : mode === 'orientation' ? w.modeOrientation : '');
</script>

<!-- the stage is always night (#1251): a phone held up in the dark, whatever the reader's look -->
<main class="phone sc-tool" data-theme="night" bind:this={root} data-testid="handheld-phone">
	<div class="stage" class:startable={mode === 'none' && live} role="application" aria-label={w.stage} onpointerdown={hand.down} onpointermove={hand.move} onpointerup={hand.up} onpointercancel={hand.up} onclick={begin} onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && begin()}>
		<p class="big" data-testid="handheld-big">{big}</p>
		{#if state}<p class="state" class:alert role="status" aria-live="polite" data-testid="phone-state">{state}</p>{/if}
		{#if tracked}<p class="small">{tracked}</p>{/if}
		{#if mode === 'orientation'}<p class="small">{w.dragHint}</p>{/if}
		{#if mode === 'none' && live}<p class="small">{w.startHint}</p>{/if}
		{@render children?.()}
	</div>
	<header class="bar">
		<span>{w.title}</span>
		{@render top?.()}
	</header>
	{#if status}<p class="status" role="status" data-testid="phone-status">{status}</p>{/if}
	{#if live}
		<footer class="bar bottom">
			{#if mode === 'none'}
				{#if xr}<button type="button" onclick={() => root && hand.startXR(root)} data-testid="phone-start-xr">{w.startAr}</button>{/if}
				<button type="button" class:secondary={xr} onclick={() => hand.startOrientation()} data-testid="phone-start">{xr ? w.rotationOnly : w.start}</button>
			{:else if onrecenter}
				<button type="button" class="secondary" title={w.recenterHint} onclick={onrecenter} data-testid="phone-recenter">{w.recenter}</button>
			{/if}
			{@render actions?.()}
		</footer>
	{/if}
</main>

<style>
	:global(body) {
		margin: 0;
		background: var(--tool-ground);
	}
	/* over an app's chrome (the reader's menu 1003 and logo 1004); the tool colours of the night look (data-theme), never
	   --ink / --paper (the tools turn those round: a paper ground with paper buttons, #1251) */
	.phone {
		position: fixed;
		inset: 0;
		z-index: 1005;
		background: var(--tool-ground);
		color: var(--tool-text);
		text-shadow: none;
		overflow: hidden;
		touch-action: none;
		user-select: none;
		font-family: var(--font-sans);
	}
	.stage {
		position: absolute;
		inset: 0;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: var(--space-05);
		padding: var(--space-1);
		text-align: center;
	}
	.stage :global(p) {
		margin: 0;
	}
	.big {
		font-size: var(--type-title-size, 1.5rem);
	}
	.small {
		font-size: var(--type-caption-size);
		color: var(--tool-muted);
	}
	.startable {
		cursor: pointer;
	}
	/* the phone's state: a round chip with a line, the stop colour when it records or a sensor gives nothing */
	.state {
		max-width: 22rem;
		padding: var(--space-025) var(--space-1);
		border: var(--border-width, 1px) solid var(--tool-line);
		border-radius: 999px;
		font-size: var(--type-body-size);
	}
	.state.alert {
		border-color: var(--tool-stop);
		color: var(--tool-stop);
	}
	.bar {
		position: absolute;
		left: 0;
		right: 0;
		top: 0;
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-05);
		align-items: center;
		padding: var(--space-05) var(--space-1);
		font-size: var(--type-caption-size);
		pointer-events: none;
	}
	.bottom {
		top: auto;
		bottom: 0;
		justify-content: center;
		padding-bottom: calc(var(--space-1) + env(safe-area-inset-bottom));
		pointer-events: auto;
	}
	/* the primary is the pressed fill, the secondary a line; round pills at the touch height */
	.bottom :global(button) {
		flex: 1 1 0;
		max-width: 12rem;
		min-height: max(44px, var(--control-height));
		border-radius: 999px;
		background: var(--tool-pressed);
		color: var(--tool-pressed-text);
		border: var(--border-width, 1px) solid var(--tool-pressed);
	}
	.bottom :global(button.secondary) {
		background: transparent;
		color: var(--tool-text);
		border-color: var(--tool-text);
	}
	.bottom :global(button.rec-on) {
		background: var(--tool-stop);
		border-color: var(--tool-stop);
		color: var(--tool-text);
	}
	.status {
		position: absolute;
		left: var(--space-1);
		right: var(--space-1);
		top: 30%;
		margin: 0;
		text-align: center;
	}
</style>
