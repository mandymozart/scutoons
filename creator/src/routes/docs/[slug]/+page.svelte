<script lang="ts">
	// One tutorial (design B, #1289): breadcrumb, the meta row (who · where · how often + Baseline or Checked),
	// Before you begin · Facts · Steps (anchored, a copy-link per step) · You are done when · If it doesn't work ·
	// Note · Next, then Previous / Next within the phase.
	import { Button, Chip, IconButton } from '@scutoons/ui/editor';
	import { OFTEN, WHERE, WHO } from '$lib/docs/catalog.ts';
	import type { PageProps } from './$types.js';

	let { data }: PageProps = $props();
	const item = $derived(data.item);

	const sections = $derived(
		[
			item.before?.length && 'Before you begin',
			item.facts?.length && 'Facts',
			'Steps',
			item.doneWhen && 'You are done when',
			item.recovery?.length && 'If it doesn’t work',
			item.note && 'Note',
			data.next && 'Next'
		].filter(Boolean) as string[]
	);

	function copyStep(i: number) {
		void navigator.clipboard?.writeText(`${location.origin}/docs/${item.slug}/#step-${i + 1}`);
	}
</script>

<svelte:head>
	<title>{item.title} · Docs · SCUTOONS</title>
	<meta name="description" content={item.summary} />
</svelte:head>

<div class="cols">
	<article>
		<nav class="crumb" aria-label="Breadcrumb"><a href="/docs/">Docs</a> <span class="sep">/</span> <a href="/docs/#{data.group.key}">{data.group.title}</a></nav>
		<h1>{item.title}</h1>
		<p class="summary">{item.summary}.</p>

		<p class="meta">
			<Chip label={item.who.map((w) => WHO[w]).join(', ')} on />
			<Chip label={item.where.map((w) => WHERE[w]).join(', ')} on />
			<Chip label={OFTEN[item.often]} title="How often" />
			{#if item.status === 'current' && item.checked}
				<Chip label="Checked {item.checked}" tone="ok" />
			{:else}
				<Chip label="Baseline" tone="warning" title="Written before the current UI – not checked against it yet" />
			{/if}
		</p>

		{#if item.before?.length}
			<h2 id="before">Before you begin</h2>
			{#if item.before.length === 1}
				<p>{item.before[0]}</p>
			{:else}
				<ul>{#each item.before as need (need)}<li>{need}</li>{/each}</ul>
			{/if}
		{/if}

		{#if item.facts?.length}
			<h2 id="facts">Facts</h2>
			<ul>{#each item.facts as fact (fact.label)}<li><strong class="sc-emphasis">{fact.label}:</strong> {fact.text}</li>{/each}</ul>
		{/if}

		<h2 id="steps">Steps</h2>
		<ol class="steps">
			{#each item.steps ?? [] as step, i (i)}
				<li id="step-{i + 1}" tabindex="-1">
					<p>{step.text}</p>
					<IconButton class="steplink" icon="link" label="Copy a link to this step" title="Copy a link to this step" onclick={() => copyStep(i)} />
				</li>
			{/each}
		</ol>

		{#if item.doneWhen}
			<h2 id="done">You are done when</h2>
			<p>{item.doneWhen}</p>
		{/if}

		{#if item.recovery?.length}
			<h2 id="recovery">If it doesn’t work</h2>
			{#if item.recovery.length === 1}
				<p>{item.recovery[0]}</p>
			{:else}
				<ul>{#each item.recovery as fix (fix)}<li>{fix}</li>{/each}</ul>
			{/if}
		{/if}

		{#if item.note}
			<h2 id="note">Note</h2>
			<p>{item.note}</p>
		{/if}

		{#if item.partly}
			<p class="note" data-tone="part">Built in part: these steps show what works today; more is coming.</p>
		{/if}

		{#if data.next}
			<h2 id="next">Next</h2>
			<a class="nextcard" href="/docs/{data.next.slug}/" data-testid="docs-next">
				<span class="title">{data.next.title}</span>
				<span class="sum">{data.next.summary}</span>
			</a>
		{/if}

		<nav class="prevnext" aria-label="Previous and next">
			{#if data.prev}<Button variant="framed" href="/docs/{data.prev.slug}/" icon="arrow-left">{data.prev.title}</Button>{:else}<span></span>{/if}
			{#if data.next}<Button variant="framed" href="/docs/{data.next.slug}/" icon="arrow-right">{data.next.title}</Button>{/if}
		</nav>
	</article>

	<aside class="otp" aria-label="On this page">
		<span class="otph">On this page</span>
		{#each sections as s (s)}
			<a href={'#' + (s === 'You are done when' ? 'done' : s === 'If it doesn’t work' ? 'recovery' : s === 'Before you begin' ? 'before' : s.toLowerCase())}>{s}</a>
		{/each}
	</aside>
</div>

<style>
	.cols {
		display: flex;
		gap: 2rem;
	}
	article {
		max-width: 70ch;
		min-width: 0;
		font-family: var(--editor-sans);
	}
	/* chrome stays in the mono face: the breadcrumb, the section labels, the meta chips, the task title */
	.crumb,
	.meta,
	h2 {
		font-family: var(--font-mono);
	}
	.crumb {
		font-size: 0.875rem;
	}
	.crumb a {
		color: var(--d-muted);
		text-decoration: none;
	}
	.crumb .sep {
		color: var(--d-muted);
	}
	h1 {
		margin: 0.75rem 0 0.25rem;
		font-size: 1.75rem;
		line-height: 1.15;
	}
	.summary {
		color: var(--d-muted);
	}
	.meta {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.4rem;
		margin: 1rem 0 0;
	}
	h2 {
		margin: 1.75rem 0 0.5rem;
		font-size: 1.125rem;
		scroll-margin-top: 1rem;
	}
	ul {
		margin: 0;
		padding-left: 1.25rem;
	}
	li {
		margin: 0.3rem 0;
	}
	.steps {
		margin: 0;
		padding: 0;
		list-style: none;
		counter-reset: step;
	}
	.steps li {
		counter-increment: step;
		display: flex;
		align-items: flex-start;
		gap: 0.75rem;
		padding: 0.75rem 0;
		border-bottom: 1px solid var(--d-line);
		scroll-margin-top: 1rem;
	}
	.steps li::before {
		content: counter(step);
		display: grid;
		flex: none;
		place-items: center;
		width: 1.75rem;
		height: 1.75rem;
		border: var(--editor-edge) solid var(--d-line);
		border-radius: 50%;
		background: var(--tool-control);
		font-size: 0.875rem;
	}
	.steps li:target {
		background: var(--d-hover);
	}
	.steps p {
		flex: 1;
		margin: 0.2rem 0 0;
		line-height: 1.5;
	}
	.steps :global(.steplink) {
		opacity: 0.4;
	}
	.steps li:hover :global(.steplink) {
		opacity: 1;
	}
	.note {
		margin: 1.5rem 0 0;
		color: var(--d-muted);
	}
	.nextcard {
		text-shadow: var(--tool-halo);
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		padding: 0.75rem 1rem;
		border: var(--editor-edge) solid var(--d-line);
		border-radius: var(--kit-radius-box, 0.5rem);
		background: var(--tool-panel);
		text-decoration: none;
	}
	.nextcard:hover {
		background: var(--d-hover);
	}
	.nextcard .title {
		font-family: var(--font-mono);
		font-size: 1.05rem;
	}
	.nextcard .sum {
		color: var(--d-muted);
		font-size: 0.875rem;
	}
	.prevnext {
		display: flex;
		justify-content: space-between;
		gap: 1rem;
		margin-top: 2.5rem;
	}
	.otp {
		display: none;
	}
	@media (min-width: 75rem) {
		.otp {
			display: flex;
			flex-direction: column;
			flex: none;
			width: 11rem;
			gap: 0.35rem;
			font-size: 0.875rem;
		}
		.otp a {
			color: var(--d-muted);
			text-decoration: none;
		}
		.otph {
			color: var(--d-muted);
			font-size: var(--editor-label);
			letter-spacing: var(--editor-label-spacing);
			text-transform: uppercase;
		}
	}
</style>
