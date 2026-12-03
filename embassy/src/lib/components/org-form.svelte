<script lang="ts">
	import type { Snippet } from 'svelte';
	import { onMount } from 'svelte';
	import { Field, Select, Toggle } from '@scutoons/ui/editor';
	import { ORG_TYPES, TIERS, isStockist, type Org, type OrgInput } from '@scutoons/api';
	import type { Product } from '@scutoons/content';
	import { label, splitList } from '$lib/labels.ts';
	import { loadProducts, productIcon } from '$lib/products.ts';
	import { m } from '$lib/paraglide/messages.js';

	/** The organisation's fields; `onsubmit` gets an OrgInput (lists split, country upper case) */
	let {
		org = null,
		onsubmit,
		actions
	}: { org?: Org | null; onsubmit: (input: OrgInput) => void; actions: Snippet } = $props();

	// svelte-ignore state_referenced_locally
	const start = org;
	let name = $state(start?.name ?? '');
	let type = $state<string>(start?.type ?? 'venue');
	let city = $state(start?.city ?? '');
	let country = $state(start?.country ?? '');
	let website = $state(start?.website ?? '');
	let email = $state(start?.email ?? '');
	let phone = $state(start?.phone ?? '');
	let tier = $state<string>(start?.tier ?? '');
	let tags = $state((start?.tags ?? []).join(', '));
	let territories = $state((start?.territories ?? []).join(', '));
	let links = $state((start?.links ?? []).join('\n'));
	let source = $state(start?.source ?? '');
	let notes = $state(start?.notes ?? '');
	let doNotContact = $state(start?.do_not_contact ?? false);
	// stores (agents/EMBASSY.md "Stores"): the public "Where to buy" fields, only for store / record shop
	let listed = $state(start?.listed ?? false);
	let independent = $state(start?.independent ?? false);
	let address = $state(start?.address ?? '');
	let opening = $state(start?.opening ?? '');
	let carries = $state<string[]>([...(start?.carries ?? [])]);
	let products = $state<Product[]>([]);
	onMount(() => {
		loadProducts().then((list) => (products = list));
	});
	const stockist = $derived(isStockist(type));
	// ids the store carries that the catalog doesn't know (any more) stay visible, so they can be removed
	const unknownCarries = $derived(products.length ? carries.filter((id) => !products.some((p) => p.id === id)) : []);

	function toggleCarry(id: string, on: boolean) {
		carries = on ? [...carries.filter((c) => c !== id), id] : carries.filter((c) => c !== id);
	}

	function submit(event: SubmitEvent) {
		event.preventDefault();
		onsubmit({
			name: name.trim(),
			type: type as Org['type'],
			city: city.trim(),
			country: country.trim().toUpperCase(),
			website: website.trim(),
			email: email.trim(),
			phone: phone.trim(),
			tier: (tier || null) as Org['tier'],
			tags: splitList(tags),
			territories: splitList(territories).map((t) => t.toUpperCase()),
			links: links.split('\n').map((l) => l.trim()).filter(Boolean),
			source: source.trim(),
			notes: notes.trim(),
			do_not_contact: doNotContact,
			// the store fields are kept as they are when the type is not a store (nothing public without the type)
			...(stockist
				? { listed, independent, address: address.trim(), opening: opening.trim(), carries: carries.filter((id) => !unknownCarries.includes(id)) }
				: {})
		});
	}
</script>

<form class="sc-fields" data-cols="fit" onsubmit={submit}>
	<div class="wide"><Field label={m['org.name']()} bind:value={name} required maxlength={255} /></div>
	<label class="field"><span>{m['org.type']()}</span><Select label={m['org.type']()} bind:value={type} options={ORG_TYPES.map((t) => ({ value: t, label: label('type', t) }))} /></label>
	<label class="field"><span>{m['org.tier']()}</span><Select label={m['org.tier']()} bind:value={tier} options={[{ value: '', label: m['org.tier_none']() }, ...TIERS.map((t) => ({ value: t, label: t }))]} /></label>
	<Field label={m['org.city']()} bind:value={city} />
	<Field label={m['org.country']()} bind:value={country} maxlength={2} pattern="[A-Za-z]{2}" />
	<Field label={m['org.phone']()} type="tel" bind:value={phone} />
	<Field label={m['org.email']()} type="email" bind:value={email} />
	<div class="wide"><Field label={m['org.website']()} bind:value={website} inputmode="url" /></div>
	<label class="field wide">
		<span>{m['org.links']()}</span>
		<textarea rows="2" bind:value={links}></textarea>
	</label>
	<Field label={m['org.tags']()} bind:value={tags} />
	<Field label={m['org.territories']()} bind:value={territories} placeholder="DE, AT, CH" />
	<Field label={m['org.source']()} bind:value={source} />
	<label class="field wide">
		<span>{m['org.notes']()}</span>
		<textarea rows="3" bind:value={notes}></textarea>
	</label>
	<div class="wide"><Toggle label={m['org.do_not_contact']()} shown on={doNotContact} onchange={(on) => (doNotContact = on)} /></div>
	{#if stockist}
		<fieldset class="wide store" data-testid="store-fields">
			<legend>{m['store.title']()}</legend>
			<p class="caption muted">{m['store.intro']()}</p>
			<Toggle label={m['store.listed']()} shown title={m['store.listed_hint']()} on={listed} onchange={(on) => (listed = on)} data-testid="store-listed" />
			<Toggle label={m['store.independent']()} shown title={m['store.independent_hint']()} on={independent} onchange={(on) => (independent = on)} data-testid="store-independent" />
			<div class="sc-fields" data-cols="fit">
				<Field label={m['store.address']()} bind:value={address} maxlength={255} placeholder={m['store.address_placeholder']()} />
				<Field label={m['store.opening']()} bind:value={opening} maxlength={255} placeholder={m['store.opening_placeholder']()} />
			</div>
			<div class="carries" role="group" aria-label={m['store.carries']()}>
				<span class="caption muted">{m['store.carries']()}</span>
				{#if !products.length}
					<p class="caption muted">{m['shell.loading']()}</p>
				{/if}
				<ul>
					{#each products as product (product.id)}
						{@const icon = productIcon(product)}
						<li class="product" title={product.id} data-product={product.id}>
							{#if icon}<img src={icon} alt="" width="40" height="40" loading="lazy" />{/if}
							<Toggle label={product.name} shown on={carries.includes(product.id)} onchange={(on) => toggleCarry(product.id, on)} />
						</li>
					{/each}
					{#each unknownCarries as id (id)}
						<li class="caption">{m['store.unknown_product']({ id })}</li>
					{/each}
				</ul>
			</div>
		</fieldset>
	{/if}
	<div class="wide row">{@render actions()}</div>
</form>

<style>
	.store {
		display: flex;
		flex-direction: column;
		gap: var(--space-075);
		margin: 0;
	}
	.store p {
		margin: 0;
	}
	.carries ul {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(min(18rem, 100%), 1fr));
		gap: var(--space-05) var(--space-1);
		margin: var(--space-05) 0 0;
		padding: 0;
		list-style: none;
	}
	.product {
		display: flex;
		align-items: center;
		gap: var(--space-05);
		min-width: 0;
	}
	.product img {
		width: 2.5rem;
		height: 2.5rem;
		object-fit: contain;
		flex: none;
	}
</style>
