<script lang="ts" module>
	import { Menu } from '@scutoons/ui/editor';
	import type { ComponentProps } from 'svelte';

	export interface EntryMenuInvocation {
		address: string;
		anchor: NonNullable<ComponentProps<typeof Menu>['anchor']>;
		origin: HTMLElement;
	}

	export interface EntryMenuRequest extends EntryMenuInvocation {
		targets: { address: string; key: string }[] | null;
	}
</script>

<script lang="ts">
	import { MenuItem } from '@scutoons/ui/editor';
	import type { AssetFamily } from '@scutoons/media';
	import { library, useOpenDetails } from '$lib/editor/library.svelte.ts';
	import { copyAddress, copyPath, deleteFamilies, downloadFamilies, renameFamily } from '$lib/editor/library-actions.ts';
	import { m } from '$lib/paraglide/messages.js';

	let { request, onclose, onreplace, onopen }: {
		request: EntryMenuRequest;
		onclose: (event?: Event) => void;
		onopen: (address: string) => void;
		onreplace: (family: AssetFamily) => void;
	} = $props();

	const count = $derived(new Set(request.targets?.map((target) => target.key)).size);
	const showDetails = useOpenDetails();

	function run(action: (families: AssetFamily[]) => unknown) {
		if (!request.targets) return;
		const families = new Map<string, AssetFamily>();
		for (const { address, key } of request.targets) {
			const family = library.familyAt(address);
			if (!family || family.key !== key) return onclose();
			families.set(key, family);
		}
		onclose();
		action([...families.values()]);
	}

	function onThing(action: (address: string) => unknown) {
		const { address } = request;
		onclose();
		action(address);
	}

	function openDetails() {
		const { address, origin } = request;
		if (request.targets) run(() => showDetails(address, origin));
		else onThing((target) => showDetails(target, origin));
	}
</script>

<Menu open anchor={request.anchor} origin={request.origin} label={m['library.actions']()} width="13rem" menuTestid="library-menu" {onclose}>
	{#snippet children()}
		{#if !request.targets}
			<MenuItem icon="info" label={m['library.details']()} onclick={openDetails} />
			<MenuItem icon="external-link" label={m['library.open']()} onclick={() => onThing(onopen)} />
			<MenuItem icon="copy" label={m['library.copy_address']()} onclick={() => onThing(copyAddress)} />
		{:else}
			{#if count === 1}
				<MenuItem icon="info" label={m['library.details']()} onclick={openDetails} />
				<MenuItem icon="edit-2" label={m['library.rename']()} kbd="F2" onclick={() => run(([one]) => renameFamily(one))} />
				<MenuItem icon="repeat" label={m['library.replace']()} onclick={() => run(([one]) => onreplace(one))} />
				<MenuItem icon="copy" label={m['library.copy_path']()} onclick={() => run(([one]) => copyPath(one))} />
			{/if}
			<MenuItem icon="download" label={count > 1 ? m['library.download_n']({ count }) : m['library.download']()} onclick={() => run(downloadFamilies)} />
			<hr />
			<MenuItem style="color: var(--tool-danger)" icon="trash-2" label={count > 1 ? m['library.delete_n']({ count }) : m['library.delete']()} kbd="Del" onclick={() => run(deleteFamilies)} />
		{/if}
	{/snippet}
</Menu>
