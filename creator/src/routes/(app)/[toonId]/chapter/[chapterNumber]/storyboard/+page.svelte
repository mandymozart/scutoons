<script lang="ts">
	// An old Storyboard link opens Story: the browser goes on to the chapter, the deck comes up on it.
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { deckLink } from '@scutoons/api';
	import { hrefOf } from '$lib/shell/address.ts';
	import { openDeck } from '$lib/shell/deck.ts';

	onMount(async () => {
		const chapter = `chapter:${page.params.toonId}:${page.params.chapterNumber}`;
		await goto(hrefOf(chapter) ?? '/', { replaceState: true });
		openDeck(deckLink('story', chapter));
	});
</script>
