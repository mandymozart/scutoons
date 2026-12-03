<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';

	type Props = { label: string; add: Snippet; children?: Snippet } & Omit<HTMLAttributes<HTMLDivElement>, 'children'>;
	let { label, add, children, ...rest }: Props = $props();
</script>

<div {...rest} class="footer {rest.class ?? ''}" role="toolbar" aria-label={label}>
	{@render add()}
	<span class="spacer"></span>
	{@render children?.()}
</div>

<style>
	/* at the panel's foot however far the tree scrolls (the panel's body is the scroller); on the stage, pills only */
	.footer {
		position: sticky;
		bottom: 0;
		z-index: 1;
		flex: none;
		margin-top: auto;
		display: flex;
		align-items: center;
		gap: var(--kit-gap);
		padding: 0.25rem 0;
	}
	.spacer {
		flex: 1;
	}
</style>
