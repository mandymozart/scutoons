<script lang="ts">
	import { CatalogField, EditionForm, catalogMessages as m, matchesEdition, type CatalogLists, type SoldEditionLink } from '@scutoons/catalog';
	import { IconButton } from '@scutoons/ui/editor';
	import type { ContentDoc } from '$lib/editor/doc.svelte.ts';
	import { m as creator } from '$lib/paraglide/messages.js';

	let { links, id = $bindable(), doc, lists, live, retry }: {
		links: SoldEditionLink[];
		id: string | null;
		doc?: ContentDoc;
		lists: CatalogLists;
		live: boolean;
		retry: (id: string) => void;
	} = $props();

	function label(link: SoldEditionLink) {
		if (link.source === 'both') return link.id;
		const source = link.source === 'item' ? m['catalog.item']() : m['catalog.product']();
		return `${source} (${link.id})`;
	}
</script>

{#if links.length}
	<fieldset class="sc-fields" data-testid="item-sold-edition">
		<legend>{m['catalog.edition']()}</legend>
		{#if links.length > 1}
			<CatalogField type="select" label={m['catalog.edit_edition']()} value={id} none={m['catalog.choose']()}
				options={links.map((link) => ({ value: link.id, label: label(link) }))}
				onchange={(value) => (id = value)} testid="sold-edition-choice" />
		{:else}
			<a href={`/catalog/editions?id=${encodeURIComponent(links[0].id)}`}>{label(links[0])}</a>
		{/if}
		{#if id}
			{#if !doc || doc.loading}
				<p class="hint">{creator['creator.loading']()}</p>
			{:else if !doc.error && matchesEdition(doc.data[doc.primary], id)}
				{#key doc}
					<EditionForm bind:data={doc.data[doc.primary]} {id} {lists} creating={!live} problems={doc.dirty ? doc.saveProblems : []} />
				{/key}
			{:else}
				<p class="sc-error" role="alert">{doc.error ?? m['catalog.edition_unavailable']({ id })}</p>
				<IconButton icon="rotate-ccw" label={creator['creator.reload']()} onclick={() => id && retry(id)} />
			{/if}
		{/if}
	</fieldset>
{/if}
