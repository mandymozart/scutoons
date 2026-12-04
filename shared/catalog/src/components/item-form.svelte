<script lang="ts">
	import { AVATAR_SLOTS, FX_SOUNDS, READER_EFFECTS } from '@scutoons/content';
	import { FileSlot, MediaSlot, ModelPreview } from '@scutoons/media';
	import { Toggle } from '@scutoons/ui/editor';
	import { belongsToItem } from '../sold-product.ts';
	import { problemFor, text, type CatalogFormProps, type Data } from '../kinds.ts';
	import { m } from '../messages.ts';
	import CatalogField from './catalog-field.svelte';
	import CatalogRows from './catalog-rows.svelte';
	import CheckField from './check-field.svelte';
	import LocaleText from './locale-text.svelte';
	import RespawnField from './respawn-field.svelte';
	import ContainerField from './container-field.svelte';
	import ScoreField from './score-field.svelte';
	import FurnitureField from './furniture-field.svelte';
	import VinylField from './vinyl-field.svelte';

	/**
	 * An item (agents/ITEMS.md "Item definition"): texts per language, kind / category, the picture (a slot; uploads go
	 * to <toon>/items/), the flags, slot / edition / product / album, variants (each with its picture) and when a placed
	 * one reappears; the 3D model (a .glb slot + its live preview, FEATURES 10.102 – each variant may have its own); what it holds (a container), how it ages, a score's files (research/SCORES.md). Skills, effects,
	 * wear, grantable … are the editor's Advanced JSON.
	 */
	let { data = $bindable(), id, lists, problems, sold }: CatalogFormProps = $props();
	let choosingProduct = $state(false);
	const products = $derived((lists.products ?? []).filter((entry) => belongsToItem(entry.data, id)));

	function enableSold(on: boolean) {
		choosingProduct = on;
		if (!on) sold?.choose(null);
		else if (!data.product && products.length === 1) sold?.choose(products[0].id);
	}

	const CATEGORIES = ['tool', 'consumable', 'wearable', 'collectible', 'media', 'substance', 'food', 'score', 'furniture', 'bag'];
	/** the VR headset: "use" enters the reader's home from anywhere (research/CAVE.md D2) */
	const entersHome = $derived(Array.isArray(data.skills) && data.skills.some((s: Data) => s?.type === 'enter_home'));
	function setEntersHome(on: boolean) {
		const others = (Array.isArray(data.skills) ? data.skills : []).filter((s: Data) => s?.type !== 'enter_home');
		data.skills = on ? [...others, { type: 'enter_home' }] : others;
	}
	const FORMATS = ['vinyl', 'tape', 'cd'];
	const options = (kind: 'toons' | 'editions' | 'products' | 'albums') =>
		(lists[kind] ?? []).map((e) => ({ value: e.id, label: `${text(e.data?.name ?? e.data?.title) || e.id}` }));
	const soundOptions = [{ value: 'none', label: m['catalog.pickup_sound_none']() }, ...FX_SOUNDS.map((s) => ({ value: s }))];
	const place = $derived(`${data.toon || 'scutoons'}/items/`);
	let bust = $state(0);

	const variants = $derived<Data[]>(Array.isArray(data.variants) ? data.variants : []);
	const newVariant = (): Data => ({ id: '', name: { de: '', en: '' }, icon: null, ...(data.product ? { product: data.product } : {}) });
	const err = (...words: string[]) => problemFor(problems, ...words);
	/** a limit field: a whole number, empty = none (the key goes) */
	function setLimit(key: 'max' | 'placements' | 'max_world', value: unknown) {
		if (value === null || value === undefined || value === '') delete data[key];
		else data[key] = typeof value === 'number' ? Math.round(value) : value;
	}
	/** ageing (the DIY song book): three day counts; all empty = it doesn't age */
	function setAge(key: 'tint_days' | 'spots_days' | 'full_days', value: unknown) {
		const next = { ...(data.ages ?? {}), [key]: value === null || value === '' ? undefined : Math.max(0, Math.round(Number(value))) };
		if (next.tint_days == null && next.spots_days == null && next.full_days == null) delete data.ages;
		else data.ages = next;
	}
</script>

<CatalogField label={m['catalog.toon']()} type="select" value={data.toon} options={options('toons')} none={m['catalog.toon_none']()} error={err('toon')} onchange={(v) => (data.toon = v)} testid="item-toon" />
<LocaleText label={m['catalog.name']()} required value={data.name} error={err('name')} onchange={(v) => (data.name = v)} testid="item-name" />
<LocaleText label={m['catalog.description']()} multiline value={data.description} onchange={(v) => (data.description = v)} testid="item-description" />

<div class="sc-fields" data-cols="fit" style:--fields-fit-min="10rem">
	<CatalogField
		label={m['catalog.kind']()}
		type="select"
		value={data.kind}
		options={[
			{ value: 'virtual', label: m['catalog.kind_virtual']() },
			{ value: 'physical', label: m['catalog.kind_physical']() }
		]}
		error={err('kind')}
		onchange={(v) => (data.kind = v)}
	/>
	<CatalogField label={m['catalog.category']()} type="select" value={data.category} options={CATEGORIES.map((c) => ({ value: c }))} error={err('category')} onchange={(v) => (data.category = v)} testid="item-category" />
</div>

<div class="picture">
	<MediaSlot toon="" value={data.icon ?? undefined} label={m['catalog.picture']()} {place} {bust} onchange={(path) => ((data.icon = path ?? null), (bust = Date.now()))} testid="item-icon" />
	<!-- the item's 3D model (FEATURES 10.102): the reader's item view turns it, the record player plays it -->
	<div class="model">
		<FileSlot kind="model" value={data.model} label={m['catalog.model']()} {place} player={false} onchange={(path) => (path ? (data.model = path) : delete data.model)} testid="item-model" />
		{#if data.model}<ModelPreview path={data.model} testid="item-model-preview" />{/if}
	</div>
</div>
<!-- a record: the shared record model with its pictures (ITEMS.md "3D item models") instead of a whole .glb -->
{#if data.format === 'vinyl' || data.vinyl}<VinylField bind:data {place} />{/if}

<fieldset class="flags">
	<legend>{m['catalog.flags']()}</legend>
	<CheckField label={m['catalog.stackable']()} checked={!!data.stackable} onchange={(v) => (data.stackable = v)} />
	<CheckField label={m['catalog.starter']()} checked={!!data.starter} onchange={(v) => (data.starter = v)} />
	<!-- a story may take it (VN takeItem, owner 2026-10-07 – BACKLOG 10.38); a physical item never: only claims move those -->
	{#if data.kind !== 'physical'}
		<CheckField label={m['catalog.takeable']()} checked={data.takeable === true} onchange={(v) => (data.takeable = v || undefined)} testid="item-takeable" />
	{/if}
	<CheckField label={m['catalog.enters_home']()} checked={entersHome} onchange={setEntersHome} testid="item-enters-home" />
</fieldset>

<CatalogField label={m['catalog.slot']()} type="select" value={data.slot} options={AVATAR_SLOTS.map((s) => ({ value: s }))} none={m['catalog.slot_none']()} error={err('slot')} onchange={(v) => (data.slot = v)} />
<CatalogField label={m['common.edition']()} type="select" value={data.edition_id} options={options('editions')} none={m['catalog.none']()} error={err('edition', 'edition_id')} onchange={(v) => (data.edition_id = v)} />
{#if sold}
	<Toggle on={!!data.product || !!sold.pending} disabled={!!data.product || !lists.products} shown label={m['catalog.sold']()} onchange={enableSold} data-testid="item-sold" />
	{#if data.product || choosingProduct}
		<fieldset data-testid="item-sold-fields" aria-label={m['catalog.sold']()}>
			{#if products.length || data.product}
				<CatalogField label={m['catalog.product']()} type="select" value={sold.pending ?? data.product} options={products.map((p) => ({ value: p.id, label: text(p.data.name) || p.id }))} error={err('product')} onchange={sold.choose} testid="item-sold-product" />
			{:else}
				<p class="sc-empty">{m['catalog.sold_no_product']()}</p>
			{/if}
			{#if data.product || sold.pending}{@render sold.fields()}{/if}
		</fieldset>
	{/if}
{:else}
	<CatalogField label={m['catalog.product']()} type="select" value={data.product} options={options('products')} none={m['catalog.none']()} error={err('product')} onchange={(v) => (data.product = v)} />
{/if}

<div class="sc-fields" data-cols="fit" style:--fields-fit-min="10rem">
	<CatalogField
		label={m['catalog.album']()}
		type="select"
		value={data.album}
		options={options('albums')}
		none={m['catalog.none']()}
		error={err('album')}
		onchange={(v) => {
			if (v === null) delete data.album;
			else data.album = v;
		}}
	/>
	<CatalogField
		label={m['catalog.format']()}
		type="select"
		value={data.format}
		options={FORMATS.map((f) => ({ value: f }))}
		none={m['catalog.none']()}
		error={err('format')}
		onchange={(v) => {
			if (v === null) delete data.format;
			else data.format = v;
		}}
	/>
</div>

<CatalogRows
	legend={m['catalog.variants']()}
	items={variants}
	onchange={(next) => (data.variants = next.length ? next : null)}
	create={newVariant}
	addLabel={m['catalog.add_variant']()}
	removeLabel={m['catalog.remove_variant']()}
	error={err('variant', 'variants')}
	testid="item-variants"
	rowTestid="item-variant"
	addTestid="item-add-variant"
>
	{#snippet head(v)}<CatalogField label="id" value={v.id} onchange={(x) => (v.id = x)} testid="item-variant-id" />{/snippet}
	{#snippet row(v)}
		<LocaleText label={m['catalog.name']()} value={v.name} onchange={(x) => (v.name = x)} />
		<CatalogField
			label={m['catalog.product']()}
			type="select"
			value={v.product}
			options={options('products')}
			none={m['catalog.none']()}
			onchange={(x) => {
				if (x === null) delete v.product;
				else v.product = x;
			}}
		/>
		<MediaSlot toon="" value={v.icon ?? undefined} label={m['catalog.picture']()} {place} {bust} onchange={(path) => ((v.icon = path ?? null), (bust = Date.now()))} testid="item-variant-icon" />
		<!-- its own 3D model; empty = the item's -->
		<FileSlot kind="model" value={v.model} label={m['catalog.model']()} {place} player={false} onchange={(path) => (path ? (v.model = path) : delete v.model)} testid="item-variant-model" />
		<!-- its own tint while worn (owner 2026-10-08: the sunglasses' colours as variants); empty = the item's -->
		<CatalogField label={m['catalog.worn_tint']()} value={v.worn_tint ?? null} placeholder={data.worn_tint ?? '#ff9a2e'} onchange={(x) => (x ? (v.worn_tint = String(x).trim()) : delete v.worn_tint)} testid="item-variant-tint" />
	{/snippet}
	{#snippet footer()}{#if id && variants.length}<p class="sc-caption muted">{m['catalog.variant_files']({ id })}</p>{/if}{/snippet}
</CatalogRows>

{#if data.category === 'score' || data.score}
	<ScoreField value={data.score} item={id || data.id} error={err('score')} onchange={(v) => (data.score = v)} />
{/if}

{#if data.category === 'furniture' || data.furniture}
	<FurnitureField value={data.furniture} error={err('furniture')} onchange={(v) => (data.furniture = v)} />
{/if}

<ContainerField value={data.holds} categories={CATEGORIES} {lists} error={err('holds', 'overfill', 'container')} onchange={(v) => (v ? (data.holds = v) : delete data.holds)} />

<!-- it ages from its creation: a tint, then spots (the DIY song book, owner 2026-10-14) -->
<fieldset class="ages" data-testid="item-ages">
	<legend>{m['catalog.ages']()}</legend>
	<div class="sc-fields" data-cols="fit" style:--fields-fit-min="9rem">
		<CatalogField label={m['catalog.ages_tint']()} type="number" value={data.ages?.tint_days} onchange={(v) => setAge('tint_days', v)} testid="item-ages-tint" />
		<CatalogField label={m['catalog.ages_spots']()} type="number" value={data.ages?.spots_days} onchange={(v) => setAge('spots_days', v)} testid="item-ages-spots" />
		<CatalogField label={m['catalog.ages_full']()} type="number" value={data.ages?.full_days} onchange={(v) => setAge('full_days', v)} testid="item-ages-full" />
	</div>
	{#if err('ages')}<p class="sc-error">{err('ages')}</p>{/if}
</fieldset>

<!-- item limits across the system (BACKLOG 10.39, ITEMS.md "Item limits"): empty = unlimited -->
<div class="sc-fields" data-cols="fit" style:--fields-fit-min="12rem">
	<CatalogField label={m['catalog.max']()} type="number" value={data.max} hint={m['catalog.max_hint']()} error={err('max')} onchange={(v) => setLimit('max', v)} testid="item-max" />
	<CatalogField label={m['catalog.placements']()} type="number" value={data.placements} hint={m['catalog.placements_hint']()} error={err('placements')} onchange={(v) => setLimit('placements', v)} testid="item-placements" />
	<CatalogField label={m['catalog.max_world']()} type="number" value={data.max_world} hint={m['catalog.max_world_hint']()} error={err('max_world')} onchange={(v) => setLimit('max_world', v)} testid="item-max-world" />
</div>

<RespawnField
	value={data.respawn}
	onchange={(rule) => {
		if (rule === null) delete data.respawn;
		else data.respawn = rule;
	}}
/>

<!-- agents/FX.md: the sound when a picked-up placement lands in the bag (a placement may choose its own) -->
<CatalogField label={m['catalog.pickup_sound']()} type="select" value={data.sound} options={soundOptions} none={m['catalog.pickup_sound_default']()} hint={m['catalog.pickup_sound_hint']()} error={err('sound')} onchange={(v) => (v ? (data.sound = v) : delete data.sound)} testid="item-sound" />

<!-- the reader effect it starts when used (owner 2026-10-08: "configure these effects per item" – content READER_EFFECTS) -->
<CatalogField label={m['catalog.reader_effect']()} type="select" value={data.effect?.kind ?? null} options={READER_EFFECTS.map((k) => ({ value: k, label: m[`catalog.reader_effect_${k}`]() }))} none={m['catalog.none']()} hint={m['catalog.reader_effect_hint']()} error={err('effect')} onchange={(v) => (v ? (data.effect = { kind: v, duration_min: data.effect?.duration_min ?? 30 }) : delete data.effect)} testid="item-effect" />
{#if data.effect}
	<CatalogField label={m['catalog.reader_effect_minutes']()} type="number" value={data.effect.duration_min} onchange={(v) => (data.effect = { ...data.effect, duration_min: Number(v) > 0 ? Number(v) : 30 })} testid="item-effect-minutes" />
{/if}
<!-- sobering up (owner 2026-10-08): each piece used takes this share off every running effect – shown in %, stored as 0…1 -->
<CatalogField label={m['catalog.sober']()} type="number" value={data.sober != null ? Math.round(data.sober * 100) : null} hint={m['catalog.sober_hint']()} error={err('sober')} onchange={(v) => (Number(v) > 0 && Number(v) < 100 ? (data.sober = Number(v) / 100) : delete data.sober)} testid="item-sober" />
<!-- a wearable's tint while worn (owner 2026-10-08: sunglasses make everything orange) -->
<CatalogField label={m['catalog.worn_tint']()} value={data.worn_tint ?? null} placeholder="#ff9a2e" hint={m['catalog.worn_tint_hint']()} error={err('worn_tint')} onchange={(v) => (v ? (data.worn_tint = String(v).trim()) : delete data.worn_tint)} testid="item-worn-tint" />

<style>
	.picture {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: var(--space-15);
		margin-bottom: var(--space-15);
	}
	.model {
		display: flex;
		flex-direction: column;
		gap: var(--space-05);
	}
	.ages {
		margin-bottom: var(--space-15);
	}
	.flags {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-05) var(--space-15);
		margin-bottom: var(--space-15);
	}
</style>
