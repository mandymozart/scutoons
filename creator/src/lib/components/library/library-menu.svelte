<script lang="ts" module>
	import { Menu } from '@scutoons/ui/editor';
	import type { ComponentProps } from 'svelte';

	export interface FileMenuInvocation {
		address: string;
		anchor: NonNullable<ComponentProps<typeof Menu>['anchor']>;
		origin: HTMLElement;
	}

	export interface FileMenuRequest extends FileMenuInvocation {
		targets: { address: string; key: string }[];
	}
</script>

<script lang="ts">
	import { MenuItem } from '@scutoons/ui/editor';
	import type { AssetFamily } from '@scutoons/media';
	import { library } from '$lib/editor/library.svelte.ts';
	import { copyPath, deleteFamilies, downloadFamilies, renameFamily } from '$lib/editor/library-actions.ts';
	import { m } from '$lib/paraglide/messages.js';

	let { request, onclose, onreplace }: {
		request: FileMenuRequest;
		onclose: (event?: Event) => void;
		onreplace: (family: AssetFamily) => void;
	} = $props();

	const count = $derived(new Set(request.targets.map((target) => target.key)).size);

	function run(action: (families: AssetFamily[]) => unknown) {
		const families = new Map<string, AssetFamily>();
		for (const { address, key } of request.targets) {
			const family = library.familyAt(address);
			if (!family || family.key !== key) return onclose();
			families.set(key, family);
		}
		onclose();
		action([...families.values()]);
	}

	function details(address: string) {
		run(() => {
			if (library.chosen.length !== 1 || library.chosen[0] !== address) library.click(address);
			library.details = true;
		});
	}
</script>

<Menu open anchor={request.anchor} origin={request.origin} label={m['library.actions']()} width="13rem" menuTestid="library-menu" {onclose}>
	{#snippet children()}
		{#if count === 1}
			<MenuItem icon="info" label={m['library.details']()} onclick={() => details(request.address)} />
			<MenuItem icon="edit-2" label={m['library.rename']()} kbd="F2" onclick={() => run(([one]) => renameFamily(one))} />
			<MenuItem icon="repeat" label={m['library.replace']()} onclick={() => run(([one]) => onreplace(one))} />
			<MenuItem icon="copy" label={m['library.copy_path']()} onclick={() => run(([one]) => copyPath(one))} />
		{/if}
		<MenuItem icon="download" label={count > 1 ? m['library.download_n']({ count }) : m['library.download']()} onclick={() => run(downloadFamilies)} />
		<hr />
		<MenuItem style="color: var(--tool-danger)" icon="trash-2" label={count > 1 ? m['library.delete_n']({ count }) : m['library.delete']()} kbd="Del" onclick={() => run(deleteFamilies)} />
	{/snippet}
</Menu>
