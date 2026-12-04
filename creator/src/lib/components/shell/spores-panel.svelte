<script lang="ts">
	import { onMount } from 'svelte';
	import { Button, Field, ListRow, Menu, MenuItem, Section } from '@scutoons/ui/editor';
	import SporeFaceEditor from '$lib/components/shell/spore-face-editor.svelte';
	import { shell } from '$lib/shell/shell.svelte.ts';
	import { dispatchSporeGesture, type SporeMenu } from '$lib/spores/dispatch.ts';
	import { sporeScope } from '$lib/spores/scope.svelte.ts';
	import { SporesView, type SporeAddAction, type SporeGesture } from '$lib/spores/view.ts';
	import { m } from '$lib/paraglide/messages.js';
	import { toast } from '$lib/toasts.ts';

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
	let revision = $state(0);
	const connections = $derived.by(() => {
		void revision;
		return view && spore && weave ? view.connections(spore.id) : [];
	});

	let menu = $state.raw<SporeMenu | null>(null);
	let query = $state('');
	const families = $derived.by(() => {
		const groups = new Map<string, SporeAddAction[]>();
		if (menu?.kind === 'addMenu') {
			const words = query.toLowerCase().trim().split(/\s+/);
			for (const action of menu.actions) {
				const name = `${action.label} ${action.detail} ${action.family}`.toLowerCase();
				if (!words.every((word) => name.includes(word))) continue;
				if (!groups.has(action.family)) groups.set(action.family, []);
				groups.get(action.family)?.push(action);
			}
		}
		return [...groups];
	});

	function ongesture(gesture: SporeGesture) {
		dispatchSporeGesture(sporeScope.offer, gesture, {
			menu: (request) => { query = ''; menu = request; },
			unfold,
			refused: (text) => toast(text, { type: 'warning' })
		});
	}

	function unfold(spore: string, address: string) {
		const offer = sporeScope.offer;
		offer?.inside?.(address).then((inside) => {
			if (inside && sporeScope.offer === offer) view?.unfold(spore, inside);
		}).catch((error) => console.warn('Spores unfold:', error));
	}

	function closeMenu() {
		if (menu?.kind === 'addMenu') view?.cancelAdd(menu.menu);
		menu = null;
	}

	function run(action: string | number) {
		const request = menu;
		if (!request) return;
		menu = null;
		canvas?.focus({ preventScroll: true });
		if (request.kind === 'addMenu' && typeof action === 'number') view?.runAdd(request.menu, action);
		else if (request.kind === 'menu' && typeof action === 'string') view?.runAction(request.spore, action);
	}

	onMount(() => {
		if (!host || !canvas) return;
		const v = new SporesView(host, canvas, ongesture, '/live/', (ids) => {
			const next = ids[0] ?? '';
			if (next !== selected) {
				selected = next;
				faceOpen = false;
			}
		}, () => revision++);
		view = v;
		v.theme(shell.settings.theme !== 'day');
		v.start().catch((e) => (failed = String(e)));
		return () => v.stop();
	});

	$effect(() => {
		view?.show(weave, sporeScope.offer?.wireOptions);
		menu = null;
	});
	$effect(() => {
		view?.canUnfold(!!sporeScope.offer?.inside);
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
		{#if spore && connections.length}
			<div class="connections" data-testid="spore-connections">
				<Section id="spores-connections" label={m['creator.spores_conn_title']()}>
					{#each connections as connection, i (i)}
						<ListRow dense icon={connection.dir === 'in' ? 'arrow-left' : 'arrow-right'} label={connection.far} detail={connection.port} title={connection.address ?? connection.far} data-testid="spore-connection" onclick={() => view?.go(connection)} />
					{/each}
				</Section>
			</div>
		{/if}
		{#if spore?.interface && sporeScope.offer?.editFace}
			<div class="face-tools" class:expanded={faceOpen} inert={sporeScope.offer?.busy}>
				<Button variant="quiet" aria-expanded={faceOpen} onclick={() => (faceOpen = !faceOpen)}>{m['shell.spores_face']()}</Button>
				{#if faceOpen}<SporeFaceEditor {spore} onedit={(face) => sporeScope.offer?.editFace?.(spore.id, face)} />{/if}
			</div>
		{/if}
		{#if menu && view && canvas}
			<Menu open anchor={view.pageAt(menu.at)} origin={canvas} label={m['creator.spores_conn_menu']()} width={menu.kind === 'addMenu' ? '17rem' : '13rem'} menuTestid="spore-menu" onclose={closeMenu}>
				{#snippet children()}
					{#if menu?.kind === 'addMenu'}
						<Field bare type="search" bind:value={query} label={m['library.find']()} placeholder={m['library.find']()} data-testid="spore-add-search" onkeydown={(e) => {
							const first = families[0]?.[1][0];
							if (e.key === 'Enter' && first) { e.preventDefault(); run(first.id); }
						}} />
						{#each families as [family, actions] (family)}
							<MenuItem label={family} muted />
							{#each actions as action (action.id)}
								<MenuItem label={action.label} kbd={action.detail} data-testid="spore-add-{action.id}" onclick={() => run(action.id)} />
							{/each}
						{/each}
					{:else if menu}
						{#each menu.actions as action (action.id)}
							<MenuItem label={action.label} disabled={!action.enabled} data-testid="spore-action-{action.id}" onclick={() => run(action.id)} />
						{/each}
					{/if}
				{/snippet}
			</Menu>
		{/if}
		{#if sporeScope.offer?.busy}<p class="sc-empty" role="status">{m['creator.saving']()}</p>{/if}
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
	.connections {
		position: absolute;
		left: 0.5rem;
		bottom: 0.5rem;
		width: min(20rem, calc(50% - 1rem));
		max-height: 40%;
		overflow: auto;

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
