<script lang="ts">
	// The docs' hub (design B, #1289): three questions in order – where to start (roles), how to do a thing
	// (a filter over the written tutorials, then the phase index), what a word means (the glossary).
	import { Card, Chip, Field } from '@scutoons/ui/editor';
	import { onMount } from 'svelte';
	import { WHO, written, type Group } from '$lib/docs/catalog.ts';
	import { GLOSSARY, GROUPS, STARTS } from '$lib/docs/tutorials.ts';

	let query = $state('');
	// a prerendered page: the ?who=<role> / ?q= filters apply on the client only
	let who = $state('');
	onMount(() => {
		const params = new URL(location.href).searchParams;
		who = params.get('who') ?? '';
		query = params.get('q') ?? '';
	});

	const tasks = (g: Group) => g.cases.filter((c) => written(c) && (!who || c.who.includes(who as never) || c.who.includes('all')));
	const matches = $derived(
		GROUPS.flatMap((g) =>
			g.cases
				.filter(written)
				.filter((c) => {
					const q = query.trim().toLowerCase();
					if (q && !`${c.title} ${c.summary}`.toLowerCase().includes(q)) return false;
					if (who && !c.who.includes(who as never) && !c.who.includes('all')) return false;
					return true;
				})
				.map((c) => ({ ...c, group: g }))
		)
	);
	const filtering = $derived(!!(query.trim() || who));
</script>

<svelte:head>
	<title>Docs · SCUTOONS</title>
	<meta name="description" content="How to make a toon with SCUTOONS: short step-by-step guides for the creator and the deck." />
</svelte:head>

<section>
	<h2>Where do I start?</h2>
	<div class="roles">
		{#each (['writer', 'artist', 'sound', 'performer', 'lead'] as const) as role (role)}
			<Card class="role">
				<a class="rolelink" href={STARTS[role] ? `/docs/start/${role}/` : `/docs/?who=${role}#tutorials`}>
					<span class="rt">{WHO[role]}</span>
					{#if STARTS[role]}<span class="rs">Start page</span>{:else}<span class="rs dim">the tutorials for this role</span>{/if}
				</a>
			</Card>
		{/each}
	</div>
</section>

<section id="tutorials">
	<h2>How do I do this?</h2>
	<Field label="Filter the tutorials" bare bind:value={query} placeholder="A task, a word…" />
	{#if who}<p class="note">Tutorials for {WHO[who as never] ?? who} · <a href="/docs/">show all</a></p>{/if}
	{#if filtering}
		<div class="hits">
			{#each matches as item (item.slug)}
				<a class="taskrow" href="/docs/{item.slug}/"><span class="tt">{item.title}</span><span class="ts">{item.group.title}</span></a>
			{:else}
				<p class="note">Nothing matches.</p>
			{/each}
		</div>
	{:else}
		{#each GROUPS as group, i (group.key)}
			<div class="phase" id={group.key}>
				<h3><a href="/docs/#{group.key}">{i + 1} · {group.title}</a></h3>
				<p class="intro">{group.intro}</p>
				{#each group.cases as item (item.slug)}
					{#if written(item)}
						<a class="taskrow" href="/docs/{item.slug}/" data-testid="docs-case">
							<span class="tt">{item.title}</span><span class="ts">{item.summary}</span>
							<span class="rowchips">
								{#if item.partly}<Chip label="In part" title="Built in part: the guide says what works today" />{/if}
								{#if item.status === 'baseline'}<Chip label="Baseline" tone="warning" title="Written before the current UI – not checked against it yet" />{/if}
							</span>
						</a>
					{:else}
						<div class="taskrow" data-testid="docs-case-soon">
							<span class="tt">{item.title}</span><span class="ts">{item.summary}</span>
							<span class="rowchips"><Chip label="Guide soon" /></span>
						</div>
					{/if}
				{/each}
			</div>
		{/each}
	{/if}
</section>

<section>
	<h2>What does this mean?</h2>
	<p class="terms">
		{#each GLOSSARY as term (term.anchor)}<a href="/docs/glossary/#{term.anchor}">{term.term}</a>{/each}
	</p>
</section>

<style>
	section {
		max-width: 46rem;
		margin-bottom: 2.5rem;
		font-family: var(--editor-sans);
	}
	h2,
	h3 {
		font-family: var(--font-mono);
	}
	h2 {
		margin: 0 0 0.75rem;
		font-size: 1.25rem;
	}
	.roles {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr));
		gap: 0.75rem;
	}
	.roles :global(.role) {
		padding: 0;
	}
	.rolelink {
		display: flex;
		flex-direction: column;
		gap: 0.3rem;
		padding: 0.9rem 1rem;
		text-decoration: none;
	}
	.rolelink:hover {
		background: var(--d-hover);
	}
	.rt {
		font-family: var(--font-mono);
		text-decoration: underline;
		text-decoration-color: var(--d-line);
	}
	.rs {
		font-size: 0.8125rem;
		color: var(--d-muted);
	}
	.rs.dim {
		color: var(--d-muted);
	}
	.hits {
		margin-top: 0.5rem;
	}
	.phase {
		margin-top: 1.5rem;
		scroll-margin-top: 1rem;
	}
	.phase h3 {
		margin: 0;
		font-size: 1rem;
	}
	.phase h3 a {
		text-decoration: none;
	}
	.intro {
		margin: 0.25rem 0 0.5rem;
		color: var(--d-muted);
		font-size: 0.875rem;
	}
	.note {
		color: var(--d-muted);
		font-size: 0.875rem;
	}
	.terms {
		font-family: var(--font-mono);
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem 1.25rem;
	}
	.terms a {
		text-decoration: none;
		border-bottom: 1px solid var(--d-line);
	}
	.rowchips {
		display: inline-flex;
		gap: 0.3rem;
		margin-left: auto;
	}
</style>
