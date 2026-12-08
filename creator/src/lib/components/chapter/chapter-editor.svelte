<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { entities, toonAssetRef, type ToonLanguages } from '@scutoons/content';
	import { Button } from '@scutoons/ui/editor';
	import { m } from '$lib/paraglide/messages.js';
	import { toonDoc } from '$lib/editor/languages.ts';
	import { knownImages } from '$lib/editor/images.ts';
	import { onLibrarySet, shareUses } from '$lib/editor/library-hook.svelte.ts';
	import { syncChapter } from '$lib/editor/visibility.ts';
	import { sliceStoryLink } from '$lib/editor/slice-story.ts';
	import { openDeck } from '$lib/shell/deck.ts';
	import { usePageNav } from '$lib/nav.svelte.ts';
	import { fileLabel } from '$lib/labels.ts';
	import MetaPage from '$lib/components/page/meta-page.svelte';
	import OpenInDeck from '$lib/components/shell/open-in-deck.svelte';
	import MetaPanel from '$lib/components/chapter/meta-panel.svelte';
	import AudioPanel from '$lib/components/chapter/audio-panel.svelte';

	let { toon, chapterNumber, languages }: { toon: string; chapterNumber: number; languages: ToonLanguages } = $props();
	const chapter = untrack(() => toonDoc(entities.chapter(toon, chapterNumber), languages));
	const season = untrack(() => toonDoc(entities.season(toon, 1), languages));
	// the route re-creates this component per toon / chapter / languages ({#key}): load the docs once here
	onMount(() => void Promise.all([chapter.load(), season.load()]));
	const images = $derived(knownImages(toon, languages.languages));
	shareUses(() => chapter.entity, () => chapter.loading ? null : chapter.data[chapter.primary], () => toon);
	onLibrarySet('thumbnail', () => chapter.entity, (path) => chapter.edit((file) => void (file.thumbnail = toonAssetRef(toon, path))));
	usePageNav({});

	$effect(() => {
		if (chapter.loading) return;
		const href = sliceStoryLink(toon, chapterNumber, page.url.search, chapter.data[chapter.primary]);
		if (!href) return;
		untrack(() => {
			void goto(`/${toon}/chapter/${chapterNumber}`, { replaceState: true }).then(() => openDeck(href));
		});
	});

	function beforeSave() {
		syncChapter(chapter);
	}
</script>

<MetaPage {toon} title={fileLabel(chapter.entity)} docs={[chapter, season]} {beforeSave} help="chapter">
	{#snippet actions()}
		<Button href={`/${toon}/chapter/${chapterNumber}`} variant="quiet">{m['creator.meta']()}</Button>
		<Button href={`/${toon}/chapter/${chapterNumber}?section=audio`} variant="quiet">{m['creator.audio']()}</Button>
		<OpenInDeck address={chapter.entity} edit />
	{/snippet}
	{#if page.url.searchParams.get('section') === 'audio'}
		<AudioPanel doc={chapter} {season} number={chapterNumber} />
	{:else}
		{#await images then paths}
			<MetaPanel doc={chapter} {season} number={chapterNumber} images={paths} />
		{/await}
	{/if}
</MetaPage>
