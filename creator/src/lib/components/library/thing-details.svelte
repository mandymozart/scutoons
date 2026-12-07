<script lang="ts">
	import { Button, Section } from '@scutoons/ui/editor';
	import { copyAddress, openThing } from '$lib/editor/library-actions.ts';
	import { library } from '$lib/editor/library.svelte.ts';
	import { lookupEntry } from '$lib/editor/library-shelf.svelte.ts';
	import { m } from '$lib/paraglide/messages.js';
	import OpenInDeck from '$lib/components/shell/open-in-deck.svelte';

	/** a thing's record, read only: Open where the creator has a workspace for it (the core's open rule), Open in deck */
	let { address }: { address: string } = $props();
	const answer = $derived(lookupEntry(address));
	let note = $state('');
	let opens = $state(false);
	$effect(() => {
		const asked = address;
		let current = true;
		library
			.opener()
			.then((rule) => current && (opens = rule.open(asked).ok))
			.catch(() => current && (opens = false));
		return () => (current = false);
	});

	async function open(target: string) {
		note = await openThing(target);
	}
</script>

<aside class="details" data-testid="library-thing-details" data-address={address}>
	{#await answer}
		<p class="sc-empty">{m['library.loading']()}</p>
	{:then step}
		{#if step?.at.address === address && step.at.type}
			<h2>{step.at.name}</h2>
			<p class="sub">{m[`library.type_${step.at.type}`]()} · {address}</p>
			<div class="actions">
				{#if opens}<Button icon="external-link" onclick={() => open(address)}>{m['library.open']()}</Button>{/if}
				<OpenInDeck {address} testid="library-thing-open-in-deck" />
				<Button icon="copy" onclick={() => copyAddress(address)}>{m['library.copy_address']()}</Button>
			</div>
			{#if note}<p class="sc-empty">{note}</p>{/if}
			<Section id="library-thing-inside" label={m['library.inside']()}>
				<ul>
					{#each [...step.levels, ...step.uses, ...step.files] as item}
						<li title={item.address}>{item.name}</li>
					{:else}
						<li class="sub">{m['shell.none']()}</li>
					{/each}
				</ul>
			</Section>
			<Section id="library-thing-used-in" label={m['library.used_in']()}>
				<ul>
					{#each step.usedIn as link}
						<li title={link.address}>{link.name} · {m[`library.as_${link.as}`]()}</li>
					{:else}
						<li class="sub">{m['shell.none']()}</li>
					{/each}
				</ul>
			</Section>
		{:else}
			<p class="sc-empty">{m['library.detail_failed']()}</p>
		{/if}
	{:catch}
		<p class="sc-empty">{m['library.detail_failed']()}</p>
	{/await}
</aside>

<style>
	.details {
		padding: var(--editor-pad);
		font-size: var(--editor-small);
		overflow-wrap: anywhere;
	}
	h2 {
		margin: 0.6rem 0 0.1rem;
		font: 400 var(--editor-title, 1.15rem) var(--editor-sans);
	}
	.sub {
		margin: 0 0 0.5rem;
		color: var(--tool-muted);
	}
	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.3rem;
		margin-bottom: 0.4rem;
	}
	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}
</style>
