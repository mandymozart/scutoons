<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';
	import Icon from '../icon.svelte';

	type Props = {
		depth: number;
		label: string;
		icon?: string;
		hint?: string;
		selected?: boolean;
		onpick?: () => void;
		fold?: { expanded: boolean; label: string; toggle: () => void };
		actions?: Snippet;
	} & Omit<HTMLAttributes<HTMLDivElement>, 'children'>;

	let { depth, label, icon, hint, selected = false, onpick, fold, actions, ...rest }: Props = $props();
</script>

<div {...rest} class="row {rest.class ?? ''}" class:on={selected} class:plain={!onpick} style:--depth={depth}
	role="treeitem" aria-level={depth + 1} aria-selected={selected} aria-expanded={fold?.expanded}>
	<span class="chevron">
		{#if fold}
			<button type="button" class="fold" onclick={fold.toggle} aria-label={fold.label}>
				<Icon name={fold.expanded ? 'chevron-down' : 'chevron-right'} size="0.9em" />
			</button>
		{/if}
	</span>
	<button type="button" class="pick" disabled={!onpick} onclick={onpick}>
		{#if icon}<Icon name={icon} size="0.95em" />{/if}
		<span class="name">{label}</span>
		{#if hint}<span class="hint">{hint}</span>{/if}
	</button>
	{#if actions}<span class="more">{@render actions()}</span>{/if}
</div>

<style>
	/* the kit's tree row (ListRow dense): the hover ground under the pointer, selected = the pressed fill (no hue) */
	.row {
		display: flex;
		align-items: center;
		min-height: var(--editor-tree-row);
		padding-left: calc(var(--depth) * 0.85rem);
		border-radius: var(--editor-radius);
		background: var(--kit-list-row-rest-ground);
		color: var(--kit-list-row-rest-text);
	}
	@media (hover: hover) {
		.row:hover:not(.on) {
			background: var(--kit-list-row-hover-ground);
		}
	}
	.row.on {
		background: var(--kit-list-row-selected-ground);
		color: var(--kit-list-row-selected-text);
		text-shadow: none;
	}
	.row.on .hint {
		color: inherit;
	}
	.row.plain {
		color: var(--tool-muted);
	}
	.chevron {
		flex: none;
		width: 1.25rem;
		display: flex;
		justify-content: center;
	}
	.fold,
	.pick {
		margin: 0;
		padding: 0;
		border: 0;
		background: none;
		color: inherit;
		min-height: 0;
	}
	.pick {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 0.4rem;
		text-align: left;
		cursor: pointer;
	}
	.pick:disabled {
		cursor: default;
		opacity: 1;
	}
	.name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.more {
		flex: none;
		opacity: 0;
	}
	.row:hover .more,
	.row.on .more,
	.more:focus-within {
		opacity: 1;
	}
	.hint {
		margin-left: auto;
		padding-right: 0.4rem;
		color: var(--tool-muted);
		font-size: var(--editor-label);
		white-space: nowrap;
	}
</style>
