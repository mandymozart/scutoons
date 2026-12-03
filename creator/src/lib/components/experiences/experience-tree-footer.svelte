<script lang="ts">
	import { clickOutside } from '@scutoons/ui';
	import { Button, IconButton, MenuHead, MenuItem, MenuPanel, Pill, TreeFooter, treeActionHints, type TreeAction } from '@scutoons/ui/editor';
	import { xrFilterTreeAdd, xrNodeFileTypes, xrNodeTypes, xrPluginNodeTypes, xrTreeAddItems, type XrTreeAdd, type XrTreeAddItem } from '@scutoons/xr-engine/tree';
	import { entitySlot, fileName, nodeAtPath, nodeName, type NodeRef, type XrFile } from '$lib/editor/xr-nodes.ts';
	import { m } from '$lib/paraglide/messages.js';

	let {
		configuration,
		actions,
		files,
		onadd,
		onaction,
		onreturn
	}: {
		configuration: unknown;
		actions: TreeAction[];
		files: XrFile[];
		onadd: (ref: NodeRef | null, add: XrTreeAdd, file: XrFile | null) => void;
		onaction: (action: TreeAction) => void;
		onreturn: () => void;
	} = $props();

	let request = $state.raw<{ ref: NodeRef | null } | null>(null);
	let query = $state('');
	/** a part's type that takes a file: the menu's second step lists the files */
	let picking = $state<string | null>(null);

	function items(ref: NodeRef | null): XrTreeAddItem[] {
		const slot = ref && entitySlot(configuration, ref.target);
		const node = slot?.tree && ref?.path ? nodeAtPath(slot.tree, ref.path) : null;
		const plugins = xrPluginNodeTypes();
		return xrTreeAddItems({
			target: slot && ref && (ref.path === null || node) ? ref.target : null,
			hasEntity: !!slot?.tree,
			node: node ? nodeName(node) : null,
			builtIn: xrNodeTypes().filter((t) => !plugins.includes(t)),
			plugins,
			takesFile: (t) => !!xrNodeFileTypes(t),
			canAddTarget: false,
			canAddEntry: false
		});
	}
	let all = $state<XrTreeAddItem[]>([]);
	const shown = $derived(xrFilterTreeAdd(all, query));
	const groups = $derived([...new Set(shown.map((i) => i.group))].map((g) => ({ group: g, items: shown.filter((i) => i.group === g) })));
	const choices = $derived(picking ? files.filter((f) => (xrNodeFileTypes(picking!) ?? []).includes(f.assetType)) : []);

	const GROUPS: Record<string, () => string> = {
		scene: () => m['creator.experiences_add_group_scene'](),
		nodes: () => m['creator.experiences_add_group_parts'](),
		'plugin nodes': () => m['creator.experiences_add_group_plugins']()
	};
	const LABELS: Record<string, () => string> = {
		'surface:double': () => m['creator.experiences_add_surface_double'](),
		'surface:single': () => m['creator.experiences_add_surface_single'](),
		'surface:wall': () => m['creator.experiences_add_surface_wall'](),
		'surface:custom': () => m['creator.experiences_add_surface_custom'](),
		target: () => m['creator.experiences_add_target'](),
		entry: () => m['creator.experiences_add_entry']()
	};
	const label = (i: XrTreeAddItem) => LABELS[i.key]?.() ?? i.label;
	/** a surface's size from OSCT's words (numbers read the same in every language); a part: where it goes */
	const detail = (i: XrTreeAddItem) =>
		i.add.add === 'surface'
			? (/\d+ × \d+ mm/.exec(i.detail)?.[0] ?? '')
			: i.add.add === 'node'
				? xrNodeFileTypes(i.add.type)
					? m['creator.experiences_add_takes_file']()
					: ''
				: '';
	const why = (i: XrTreeAddItem) => (!i.disabled ? '' : i.add.add === 'node' ? m['creator.experiences_add_needs_target']() : m['creator.experiences_add_not_yet']());

	export function openFor(ref: NodeRef | null) {
		request = { ref };
		query = '';
		picking = null;
		all = items(ref);
	}
	function close(event?: Event) {
		if (!request) return;
		request = null;
		picking = null;
		if (!event || event instanceof KeyboardEvent) onreturn();
	}
	function focusControl(element: Element) {
		if (element instanceof HTMLElement) element.focus({ preventScroll: true });
	}
	function choose(i: XrTreeAddItem) {
		if (!request || i.disabled) return;
		if (i.add.add === 'node' && xrNodeFileTypes(i.add.type)) {
			picking = i.add.type;
			return;
		}
		onadd(request.ref, i.add, null);
		close();
	}
	function pick(file: XrFile) {
		if (!request || !picking) return;
		onadd(request.ref, { add: 'node', type: picking }, file);
		close();
	}
	function onkeydown(event: KeyboardEvent) {
		event.stopPropagation();
		if (event.key === 'Escape') {
			event.preventDefault();
			close();
		} else if (event.key === 'Enter' && !event.isComposing && event.target instanceof HTMLInputElement) {
			const first = shown.find((i) => !i.disabled);
			if (first) {
				event.preventDefault();
				choose(first);
			}
		}
	}
</script>

<TreeFooter label={m['creator.experiences_tree_actions']()} data-testid="tree-footer" {@attach clickOutside(close)}>
	{#snippet add()}
		{#if request}
			<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
			<div class="add-menu" role="menu" tabindex="-1" {onkeydown} data-testid="tree-add-menu">
				<MenuPanel width="min(18rem, 100%)" role="group">
					{#if picking}
						<MenuItem icon="chevron-left" {@attach focusControl} onclick={() => (picking = null)}>{m['creator.experiences_add_file_pick']({ type: picking })}</MenuItem>
						{#each choices as f (f.src)}
							<MenuItem title={f.src} onclick={() => pick(f)} data-testid="tree-add-file">{fileName(f.src)}<span class="detail">{f.assetType}</span></MenuItem>
						{:else}
							<p class="kit-menu-note">{m['creator.experiences_add_file_none']()}</p>
						{/each}
					{:else}
						<input class="filter" type="search" bind:value={query} placeholder={m['creator.experiences_add_filter']()} aria-label={m['creator.experiences_add_filter']()} {@attach focusControl} data-testid="tree-add-filter" />
						{#each groups as g (g.group)}
							<MenuHead label={GROUPS[g.group]?.() ?? g.group} />
							{#each g.items as i (i.key)}
								<MenuItem disabled={!!i.disabled} title={why(i) || detail(i)} onclick={() => choose(i)} data-testid="tree-add-{i.key}">{label(i)}<span class="detail">{why(i) || detail(i)}</span></MenuItem>
							{/each}
						{/each}
					{/if}
				</MenuPanel>
			</div>
		{/if}
		<Pill>
			{@const addAction = actions[0]}
			<Button variant="quiet" icon={addAction.icon} disabled={addAction.disabled} aria-haspopup="menu" aria-expanded={!!request} onclick={() => request ? close() : onaction(addAction)} title={m['creator.experiences_add_about']()} data-testid="tree-add">{addAction.label}</Button>
		</Pill>
	{/snippet}
	<Pill label={m['creator.experiences_tree_actions']()}>
		{#each actions.slice(1) as action (action.id)}
			<IconButton icon={action.icon} disabled={action.disabled} onclick={() => onaction(action)} label={action.label}
				title={`${action.label} (${treeActionHints[action.id]})`} data-testid="tree-{action.id}" />
		{/each}
	</Pill>
</TreeFooter>

<style>
	.add-menu {
		position: absolute;
		left: 0;
		bottom: calc(100% + 0.25rem);
		width: min(18rem, 100%);
		max-height: min(24rem, calc(100cqh - var(--kit-bar) - 1rem));
		display: flex;
	}
	.add-menu :global(.kit-menu-panel) {
		max-height: inherit;
	}
	.filter {
		margin: 0 0 0.25rem;
	}
	.detail {
		margin-left: auto;
		padding-left: 0.5rem;
		color: var(--tool-muted);
		font-size: var(--editor-label);
	}
</style>
