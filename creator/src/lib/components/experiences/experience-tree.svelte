<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';
	import { Icon, Menu } from '@scutoons/ui';
	import { TreeRow as EditorTreeRow } from '@scutoons/ui/editor';
	import type { XrTreeAdd } from '@scutoons/xr-engine/tree';
	import { sameRef, sceneRows, type NodeRef, type PartAction, type TreeRow, type XrFile } from '$lib/editor/xr-nodes.ts';
	import ExperienceTreeFooter from '$lib/components/experiences/experience-tree-footer.svelte';
	import { m } from '$lib/paraglide/messages.js';

	/**
	 * The Tree tab: the open scene as an outliner (after OSCT's editor, panels/TreePanel.svelte) – its surfaces, each
	 * entry, the entry's target and the target's entity as its node tree. A tap on a target or a node row selects it (the
	 * stage outlines it, the Inspector shows it); the chevron folds a node; ↑ ↓ walk the selectable rows. A part's ⋯ menu
	 * and the keys move it (Alt ↑ ↓ among its siblings, Tab into the part above, Shift Tab out of its parent); Delete
	 * removes it. The footer (OSCT's, as in Photoshop's layers panel) adds, duplicates, groups and removes.
	 */
	let {
		configuration,
		scene,
		selected,
		onselect,
		onpart,
		onadd,
		files
	}: {
		configuration: unknown;
		scene: string;
		selected: NodeRef | null;
		onselect: (ref: NodeRef | null) => void;
		onpart: (ref: NodeRef, action: PartAction) => void;
		onadd: (add: XrTreeAdd, file: XrFile | null) => void;
		files: XrFile[];
	} = $props();

	const folded = new SvelteSet<string>();
	const rows = $derived(sceneRows(configuration, scene, folded));
	const refs = $derived(rows.flatMap((r) => (r.kind === 'target' || r.kind === 'node' ? [r.ref] : [])));

	const ICONS: Record<string, string> = { group: 'layers', model: 'box', light: 'sun', text: 'type', image: 'image', video: 'film', audio: 'music' };
	const icon = (r: TreeRow) => (r.kind === 'surface' ? 'square' : r.kind === 'entry' ? 'file-text' : r.kind === 'target' ? 'crosshair' : (ICONS[r.type] ?? 'circle'));
	const foldKey = (ref: NodeRef) => `${ref.target}:${(ref.path ?? []).join('.')}`;

	function fold(ref: NodeRef) {
		const key = foldKey(ref);
		if (folded.has(key)) folded.delete(key);
		else folded.add(key);
	}

	/** the part's moves as the menu offers them: what cannot be done now is left out */
	function moves(r: Extract<TreeRow, { kind: 'node' }>): { action: PartAction; label: string; keys: string }[] {
		const path = r.ref.path ?? [];
		if (!path.length) return [];
		const last = path[path.length - 1];
		const siblings = rows.filter((x) => x.kind === 'node' && x.ref.target === r.ref.target && x.ref.path?.length === path.length && x.ref.path.slice(0, -1).join('.') === path.slice(0, -1).join('.')).length;
		return [
			...(last > 0 ? [{ action: 'up' as const, label: m['creator.experiences_part_up'](), keys: 'Alt ↑' }] : []),
			...(last < siblings - 1 ? [{ action: 'down' as const, label: m['creator.experiences_part_down'](), keys: 'Alt ↓' }] : []),
			...(last > 0 ? [{ action: 'indent' as const, label: m['creator.experiences_part_indent'](), keys: 'Tab' }] : []),
			{ action: 'outdent', label: m['creator.experiences_part_outdent'](), keys: '⇧ Tab' }
		];
	}

	const KEYS: Record<string, PartAction> = { Delete: 'remove', Backspace: 'remove' };

	function onkeydown(event: KeyboardEvent) {
		const part = selected && selected.path !== null ? selected : null;
		const action: PartAction | undefined =
			part && event.altKey && event.key === 'ArrowUp' ? 'up'
			: part && event.altKey && event.key === 'ArrowDown' ? 'down'
			: part && event.key === 'Tab' && part.path!.length ? (event.shiftKey ? 'outdent' : 'indent')
			: part ? KEYS[event.key]
			: undefined;
		if (part && action) {
			event.preventDefault();
			onpart(part, action);
			return;
		}
		if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
		event.preventDefault();
		const at = refs.findIndex((r) => sameRef(r, selected));
		const next = refs[Math.min(refs.length - 1, Math.max(0, at + (event.key === 'ArrowDown' ? 1 : -1)))];
		if (next) onselect(next);
	}
</script>

<div class="tree-tab">
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div class="tree" role="tree" aria-label={m['shell.panel_tree']()} tabindex="0" {onkeydown} data-testid="experience-tree">
		{#if !rows.length}<p class="sc-empty">{m['creator.experiences_scenes_none']()}</p>{/if}
		{#each rows as r (JSON.stringify([r.kind, 'ref' in r ? r.ref : r.id]))}
			{@const ref = r.kind === 'target' || r.kind === 'node' ? r.ref : null}
			<EditorTreeRow
				depth={r.depth}
				label={r.label}
				icon={icon(r)}
				hint={r.kind === 'node' ? r.type : r.kind === 'target' && r.shared ? m['creator.experiences_shows']({ entity: r.shared }) : undefined}
				selected={sameRef(ref, selected)}
				onpick={ref ? () => onselect(ref) : undefined}
				fold={r.kind === 'node' && r.children ? { expanded: !folded.has(foldKey(r.ref)), label: m['creator.fold_panel'](), toggle: () => fold(r.ref) } : undefined}
				actions={r.kind === 'node' && moves(r).length ? menu : undefined}
				data-testid="tree-row"
			/>
			{#snippet menu()}
				{#if r.kind === 'node'}
					<Menu label={m['creator.experiences_part_menu']({ name: r.label })} align="end">
						{#snippet trigger()}<Icon name="more-horizontal" size="0.95em" />{/snippet}
						{#each moves(r) as move (move.action)}
							<button type="button" onclick={() => onpart(r.ref, move.action)} data-testid="part-{move.action}">{move.label}<span class="keys">{move.keys}</span></button>
						{/each}
					</Menu>
				{/if}
			{/snippet}
		{/each}
	</div>
	<ExperienceTreeFooter {configuration} {selected} {files} {onadd} {onpart} />
</div>

<style>
	/* A page-style stage split normally grows with its contents. Bound the tree to its cell so only its rows scroll. */
	:global([data-stage-box='tree'] .page-body):has(.tree-tab) {
		display: flex;
		flex-direction: column;
		flex: 1;
		min-height: 0;
	}
	:global([data-stage-box='tree'] .page-col):has(.tree-tab) {
		flex: 1;
		min-height: 0;
		width: 100%;
	}
	.tree-tab {
		display: flex;
		flex-direction: column;
		flex: 1;
		min-height: 0;
		min-width: 0;
	}
	:global([data-stage-box='tree']) .tree-tab,
	:global([data-float]) .tree-tab {
		container-type: size;
	}
	.tree {
		display: flex;
		flex-direction: column;
		flex: 1;
		overflow: auto;
		outline: none;
		min-width: 0;
	}
	.keys {
		margin-left: auto;
		padding-left: 1rem;
		color: var(--tool-muted);
		font-size: var(--editor-label);
	}
</style>
