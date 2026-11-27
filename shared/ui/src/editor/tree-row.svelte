<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes, HTMLButtonAttributes } from 'svelte/elements';
	import Icon from '../icon.svelte';

	type Props = {
		depth: number;
		label: string;
		icon?: string;
		hint?: string;
		selected?: boolean;
		onpick?: (event: MouseEvent) => void;
		pickAttributes?: HTMLButtonAttributes;
		fold?: { expanded: boolean; label: string; toggle: () => void };
		leading?: Snippet;
		details?: Snippet;
		actions?: Snippet;
		actionsVisible?: boolean;
	} & Omit<HTMLAttributes<HTMLDivElement>, 'children'>;

	let { depth, label, icon, hint, selected = false, onpick, pickAttributes, fold, leading, details, actions, actionsVisible = false, ...rest }: Props = $props();
</script>

<div {...rest} class="row {rest.class ?? ''}" class:on={selected} class:plain={!onpick} style:--depth={depth}
	role="treeitem" aria-level={depth + 1} aria-selected={selected} aria-expanded={fold?.expanded ?? rest['aria-expanded']}>
	{#if leading}
		{@render leading()}
	{:else}
		<span class="chevron">
			{#if fold}
				<button type="button" class="fold" onclick={fold.toggle} aria-label={fold.label}>
					<Icon name={fold.expanded ? 'chevron-down' : 'chevron-right'} size="0.9em" />
				</button>
			{/if}
		</span>
	{/if}
	<button {...pickAttributes} type="button" class="pick" class:with-details={details} disabled={!onpick} onclick={onpick}>
		{#if icon}<Icon name={icon} size="0.95em" />{/if}
		<span class="name">{label}</span>
		{#if hint}<span class="hint">{hint}</span>{/if}
		{@render details?.()}
	</button>
	{#if actions}<span class="more" class:visible={actionsVisible}>{@render actions()}</span>{/if}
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
	.pick.with-details {
		flex-wrap: wrap;
		column-gap: var(--space-05);
		row-gap: 0;
		padding-block: var(--space-025);
	}
	.name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.with-details .name {
		flex: 1 1 0;
		min-width: min(6rem, 100%);
		white-space: normal;
		overflow-wrap: anywhere;
	}
	.more {
		flex: none;
		opacity: 0;
	}
	.row:hover .more,
	.row.on .more,
	.more.visible,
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
