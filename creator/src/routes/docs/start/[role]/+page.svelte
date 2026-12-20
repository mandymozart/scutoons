<script lang="ts">
	// A role's start page (design B, #1289): what you need, the first tasks in order as linked cards, the
	// observable outcome, a practice line, and where next.
	import { Card } from '@scutoons/ui/editor';
	import { WHO } from '$lib/docs/catalog.ts';
	import type { PageProps } from './$types.js';

	let { data }: PageProps = $props();
	const start = $derived(data.start);
</script>

<svelte:head>
	<title>{start.title} · Docs · SCUTOONS</title>
	<meta name="description" content={start.summary} />
</svelte:head>

<div class="cols">
	<article>
		<nav class="crumb"><a href="/docs/">Docs</a> <span class="sep">/</span> Start here <span class="sep">/</span> {WHO[start.role]}</nav>
		<h1>{start.title}</h1>
		<p class="summary">{start.summary}.</p>

		{#if start.before.length}
			<h2 id="before">Before you begin</h2>
			<ul>{#each start.before as need (need)}<li>{need}</li>{/each}</ul>
		{/if}

		<h2 id="first">Your first 15 minutes</h2>
		<ol class="path">
			{#each data.first as task (task.slug)}
				<li>
					<a class="taskcard" href="/docs/{task.slug}/">
						<span class="t">{task.title}</span>
						<span class="s">{task.summary}</span>
					</a>
				</li>
			{/each}
		</ol>

		{#if start.doneWhen}
			<h2 id="done">You are done when</h2>
			<p>{start.doneWhen}</p>
		{/if}

		{#if start.practice}
			<h2 id="practice">Practice</h2>
			<div class="practice"><Card><p>{start.practice}</p></Card></div>
		{/if}

		{#if data.next.length}
			<h2 id="next">Next</h2>
			{#each data.next as task (task.slug)}
				<a class="taskrow" href="/docs/{task.slug}/"><span class="tt">{task.title}</span><span class="ts">{task.summary}</span></a>
			{/each}
		{/if}
	</article>

	<aside class="otp" aria-label="On this page">
		<span class="otph">On this page</span>
		<a href="#before">Before you begin</a>
		<a href="#first">Your first 15 minutes</a>
		{#if start.doneWhen}<a href="#done">You are done when</a>{/if}
		{#if start.practice}<a href="#practice">Practice</a>{/if}
		{#if data.next.length}<a href="#next">Next</a>{/if}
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
	.crumb,
	h2 {
		font-family: var(--font-mono);
	}
	.crumb {
		font-size: 0.875rem;
	}
	.crumb a,
	.crumb .sep {
		color: var(--d-muted);
		text-decoration: none;
	}
	h1 {
		margin: 0.75rem 0 0.25rem;
		font-size: 1.75rem;
	}
	.summary {
		color: var(--d-muted);
	}
	h2 {
		margin: 1.75rem 0 0.5rem;
		font-size: 1.125rem;
	}
	ul {
		margin: 0;
		padding-left: 1.25rem;
	}
	li {
		margin: 0.3rem 0;
	}
	.path {
		margin: 0;
		padding: 0;
		list-style: none;
		counter-reset: path;
	}
	.path li {
		counter-increment: path;
		display: flex;
		align-items: flex-start;
		gap: 0.75rem;
		margin: 0.5rem 0;
	}
	.path li::before {
		content: counter(path);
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
	.taskcard {
		text-shadow: var(--tool-halo);
		display: flex;
		flex: 1;
		flex-direction: column;
		gap: 0.15rem;
		padding: 0.6rem 0.9rem;
		border: var(--editor-edge) solid var(--d-line);
		border-radius: var(--kit-radius-box, 0.5rem);
		background: var(--tool-panel);
		text-decoration: none;
	}
	.taskcard:hover {
		background: var(--d-hover);
	}
	.taskcard .t {
		font-family: var(--font-mono);
		font-size: 1.05rem;
	}
	.taskcard .s {
		color: var(--d-muted);
		font-size: 0.875rem;
	}
	.practice p {
		margin: 0;
		padding: 0.25rem 0.5rem;
		color: var(--d-muted);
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
