<script lang="ts">
	import { contentUrl, type OutlineScene } from '$lib/editor/experiences.ts';
	import { m } from '$lib/paraglide/messages.js';
	import { asset } from '$lib/utils/cdn.ts';
	import Filmstrip from '$lib/components/filmstrip/filmstrip.svelte';

	/**
	 * The Scenes tab: the Filmstrip of the experience's scenes (each with its first target's picture; lap 2 C3: the same
	 * strip as a storyboard's shots). Picking a scene plays it on the stage; the stage's own tools sit on its toolbar.
	 */
	let {
		scenes,
		current,
		assets,
		onpick
	}: { scenes: OutlineScene[]; current: string; assets: string; onpick: (id: string) => void } = $props();

	const picture = (s: OutlineScene) => {
		const entry = [...s.surfaces.flatMap((x) => x.entries), ...s.loose].find((e) => e.target?.image);
		return entry?.target ? contentUrl(assets, entry.target.image, asset) : null;
	};
	const groups = $derived([{ key: 'scenes', label: '', frames: scenes.map((s) => ({ id: s.id, label: s.label || s.id, aspect: 1, src: picture(s) })) }]);
</script>

<div class="scenes-tab">
	<div class="strip"><Filmstrip {groups} {current} {onpick} label={m['shell.filmstrip_scenes']()} row testid="experience-scenes" /></div>
</div>

<style>
	.scenes-tab {
		display: flex;
		flex-direction: column;
		height: 100%;
		min-height: 0;
	}
	.strip {
		flex: 1;
		min-height: 0;
	}
</style>
