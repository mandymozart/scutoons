<script lang="ts">
	import { Chip } from '@scutoons/ui/editor';
	import { usePageNav } from '$lib/nav.svelte.ts';
	import { useTabs } from '$lib/shell/shell.svelte.ts';
	import { goto } from '$app/navigation';
	import { formatName, hookNote, sporeName } from '$lib/components/generate/spore-names.ts';
	import { m } from '$lib/paraglide/messages.js';
	import { generateWeave, GENERATE_LEVEL } from '$lib/spores/generate.ts';
	import { sporeScope } from '$lib/spores/scope.svelte.ts';
	import { ROOT_LEVEL } from '$lib/spores/story.ts';

	usePageNav({ fill: true });
	useTabs(() => ({ runs: runsTab }));
	$effect(() => {
		sporeScope.set({
			address: GENERATE_LEVEL,
			weave: () => generateWeave({ title: m['shell.ws_generate'](), name: sporeName, format: formatName }),
			level(address) {
				if (address === ROOT_LEVEL.address) void goto('/spores');
			}
		});
		return () => sporeScope.drop(GENERATE_LEVEL);
	});
</script>

{#snippet runsTab()}
	<div class="runs" data-testid="generate-runs">
		<p class="sc-empty">{m['shell.gen_runs_none']()}</p>
		<span title={hookNote('driver')}><Chip label={m['shell.gen_hook_driver']()} icon="zap" testid="hook-driver" /></span>
	</div>
{/snippet}

<div class="generate" data-testid="generate"></div>

<style>
	.generate {
		flex: 1;
	}
	.runs {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 0.5rem;
		padding: 0 var(--editor-pad) var(--editor-pad);
	}
	.runs .sc-empty {
		margin: 0;
	}
</style>
