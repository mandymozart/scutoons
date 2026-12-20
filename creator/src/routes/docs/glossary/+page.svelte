<script lang="ts">
	// The glossary: the project's words, one paragraph each; linked as #<term> from tasks and the hub.
	import { GLOSSARY } from '$lib/docs/tutorials.ts';
</script>

<svelte:head>
	<title>Glossary · Docs · SCUTOONS</title>
	<meta name="description" content="The words SCUTOONS uses – rig, module, deck and the rest." />
</svelte:head>

<div class="cols">
	<article>
		<nav class="crumb"><a href="/docs/">Docs</a> <span class="sep">/</span> Glossary</nav>
		<h1>Glossary</h1>
		{#each GLOSSARY as t (t.anchor)}
			<h2 id={t.anchor}><a href="#{t.anchor}">{t.term}</a></h2>
			<p>{t.text}</p>
		{/each}
	</article>
	<aside class="otp" aria-label="On this page">
		<span class="otph">On this page</span>
		{#each GLOSSARY as t (t.anchor)}<a href="#{t.anchor}">{t.term}</a>{/each}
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
	h2 {
		margin: 1.5rem 0 0.25rem;
		font-size: 1.125rem;
		scroll-margin-top: 1rem;
	}
	h2 a {
		text-decoration: none;
	}
	p {
		margin: 0;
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
