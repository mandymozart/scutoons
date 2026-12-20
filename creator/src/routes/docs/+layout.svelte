<script lang="ts">
	// The docs' frame (design B, #1289): "SCUTOONS Docs", the way into the creator, a left nav on wide screens,
	// the same nav as a Sheet under a ☰ button on narrow ones. No sign-in, no paraglide (English for now).
	// Night is the default look; a system set to light gets the day variant.
	import type { Snippet } from 'svelte';
	import { Button, Chip, IconButton, ListRow } from '@scutoons/ui/editor';
	import { Sheet } from '@scutoons/ui';
	import { GROUPS, STARTS } from '$lib/docs/tutorials.ts';
	import { WHO, written, type Group } from '$lib/docs/catalog.ts';
	import { page } from '$app/state';

	let { children }: { children: Snippet } = $props();
	let navOpen = $state(false);

	const starts = $derived(Object.values(STARTS));
	const path = $derived(page.url.pathname);
	const inGroup = (g: Group) => g.cases.some((c) => path === `/docs/${c.slug}/`);
</script>

<svelte:head>
	<meta name="theme-color" content="#0b0b0b" />
</svelte:head>

{#snippet nav()}
	<div class="navgroup">
		<span class="navhead">Start here</span>
		{#each starts as start (start.role)}
			<ListRow dense label={WHO[start.role]} href="/docs/start/{start.role}/" selected={path === `/docs/start/${start.role}/`} />
		{/each}
	</div>
	<div class="navgroup">
		<span class="navhead">Tutorials</span>
		{#each GROUPS as group, i (group.key)}
			<details open={inGroup(group)}>
				<summary><a href="/docs/#{group.key}" onclick={(e) => e.stopPropagation()}>{i + 1} · {group.title}</a></summary>
				{#each group.cases.filter(written) as item (item.slug)}
					<ListRow dense label={item.title} href="/docs/{item.slug}/" selected={path === `/docs/${item.slug}/`} />
				{/each}
			</details>
		{/each}
	</div>
	<div class="navgroup">
		<span class="navhead">Words</span>
		<ListRow dense label="Glossary" href="/docs/glossary/" selected={path === '/docs/glossary/'} />
	</div>
{/snippet}

<div class="docs sc-tool">
	<header class="top">
		<span class="navbtn"><IconButton icon="menu" label="Docs menu" alone onclick={() => (navOpen = true)} /></span>
		<a class="home" href="/docs/"><img src="/SCUTOONS-logo.svg" alt="" /><span>SCUTOONS <span class="dim">Docs</span></span></a>
		<span class="flex"></span>
		<Button variant="framed" href="/" outward>Open the creator</Button>
	</header>
	<div class="body">
		<nav class="side" aria-label="Docs">{@render nav()}</nav>
		<main>{@render children()}</main>
	</div>
	<!-- inside .docs: the same nav and colours as the side bar, the modal <dialog> still escapes it visually -->
	<Sheet bind:open={navOpen} side="bottom" title="Docs" closeLabel="Close">
	<nav
		class="drawer"
		aria-label="Docs"
		{@attach (node: HTMLElement) => {
			// close the drawer once a link is followed (the folds stay open)
			const close = (e: Event) => {
				if ((e.target as Element).closest('a')) navOpen = false;
			};
			node.addEventListener('click', close);
			return () => node.removeEventListener('click', close);
		}}>{@render nav()}</nav
	>
	</Sheet>
</div>

<style>
	/* the docs in the tools' colours (RULES H11): the stage, its text, lines (night; day where the page says data-theme="day") */
	.docs {
		--d-bg: var(--tool-ground);
		--d-ink: var(--tool-text);
		--d-muted: var(--tool-muted);
		--d-line: var(--tool-line);
		--d-card: transparent;
		--d-hover: var(--tool-hover);
		--d-accent: var(--tool-text);
		--d-logo: invert(1);
		min-height: 100vh;
		background: var(--d-bg);
		color: var(--d-ink);
		font-family: var(--font-mono);
	}
	:global(html[data-theme='day']) .docs {
		--d-logo: none;
	}
	:global(body):has(.docs) {
		background: var(--tool-ground);
	}
	.top {
		display: flex;
		align-items: center;
		gap: 0.75rem;
		padding: 0.5rem 0.75rem;
		border-bottom: var(--editor-edge) solid var(--d-line);
	}
	.flex {
		flex: 1;
	}
	.home {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		color: inherit;
		text-decoration: none;
		font-size: 0.875rem;
	}
	.home .dim {
		color: var(--d-muted);
	}
	.home img {
		width: 2rem;
		height: 2rem;
		filter: var(--d-logo);
	}
	.navbtn {
		display: none;
	}
	.body {
		display: flex;
	}
	.side {
		display: none;
	}
	.navgroup {
		margin-bottom: 1rem;
	}
	.navhead {
		display: block;
		padding: 0 0.5rem 0.25rem;
		color: var(--d-muted);
		font-size: var(--editor-label);
		letter-spacing: var(--editor-label-spacing);
		text-transform: uppercase;
	}
	.docs nav summary a {
		color: inherit;
		text-decoration: none;
		text-transform: none;
		letter-spacing: 0;
		font-size: 0.875rem;
	}
	.drawer {
		max-height: 70dvh;
		overflow: auto;
	}
	/* one task row in every list (hub, start page): the title in full (mono like the nav), the summary one
	   quiet line next to it – under the title, untrimmed, on a phone; the chips at the end */
	.docs :global(.taskrow) {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0.15rem 0.75rem;
		box-sizing: border-box;
		width: 100%;
		min-height: var(--control-height);
		padding: 0.3rem 0.5rem;
		border-radius: var(--editor-radius);
		font-family: var(--font-mono);
		color: inherit;
		text-decoration: none;
	}
	.docs :global(a.taskrow:hover) {
		background: var(--d-hover);
	}
	.docs :global(.taskrow .ts) {
		flex: 1 1 14rem;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-family: var(--editor-sans);
		font-size: 0.875rem;
		color: var(--d-muted);
	}
	.docs :global(.taskrow .rowchips) {
		margin-left: auto;
	}
	@media (max-width: 59.99rem) {
		.docs :global(.taskrow .ts) {
			flex-basis: 100%;
			order: 3;
			white-space: normal;
		}
	}
	main {
		flex: 1;
		min-width: 0;
		padding: 1.5rem 1rem 5rem;
	}
	main :global(a) {
		color: inherit;
	}
	main :global(:focus-visible) {
		outline: 2px solid var(--d-accent);
		outline-offset: 2px;
	}
	@media (min-width: 60rem) {
		.side {
			display: block;
			flex: none;
			width: 16rem;
			padding: 1rem 0.75rem;
			border-right: var(--editor-edge) solid var(--d-line);
			font-size: 0.875rem;
		}
		main {
			padding: 2rem 2rem 5rem;
		}
	}
	@media (max-width: 59.99rem) {
		.navbtn {
			display: inline-grid;
		}
	}
</style>
