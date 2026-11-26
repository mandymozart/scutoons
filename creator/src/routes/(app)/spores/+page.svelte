<script lang="ts">
	import { usePageNav } from '$lib/nav.svelte.ts';
	import { AREAS } from '$lib/shell/address.ts';
	import { sporeScope } from '$lib/spores/scope.svelte.ts';
	import { storyOffer } from '$lib/spores/story-navigation.svelte.ts';
	import { ROOT_LEVEL } from '$lib/spores/story.ts';

	usePageNav({ fill: true });
	$effect(() => {
		sporeScope.set(storyOffer(AREAS.spores, ROOT_LEVEL.address));
		return () => sporeScope.drop(AREAS.spores);
	});
</script>
