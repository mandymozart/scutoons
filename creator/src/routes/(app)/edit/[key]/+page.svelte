<script lang="ts">
	// /edit/<address> – the old editor URL of a rig or a module (the deck's and the MCP's links name it): the deck edits
	// them now; the creator shows their Library record with Open in deck, and the bar's Publish sends their drafts out.
	import { page } from '$app/state';
	import { recordHref } from '$lib/shell/address.ts';
	import { m } from '$lib/paraglide/messages.js';
	import ThingDetails from '$lib/components/library/thing-details.svelte';
	import WritingPage from '$lib/components/writing/writing-page.svelte';

	const key = $derived(page.params.key ?? '');
	const record = $derived(!!recordHref(key));
</script>

{#if record}
	<WritingPage title={key} testid="edit-record">
		{#key key}<ThingDetails address={key} />{/key}
	</WritingPage>
{:else}
	<WritingPage title={m['creator.edit_nothing']()} testid="edit-unknown">
		<p class="sc-empty">{key}</p>
	</WritingPage>
{/if}
