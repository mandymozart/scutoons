<script lang="ts">
	import { isDrawnBubble } from '@scutoons/content';
	import { m } from '$lib/paraglide/messages.js';
	import KitTextBox, { TEXT_BOX_STATES, type TextBoxState } from '$lib/components/page/kit-text-box.svelte';
	import { textBoxRows, type TextBoxGroup, type TextBoxRow } from '$lib/components/page/kit-text-box-samples.ts';

	/**
	 * The slice editor's text boxes as stage elements: one row per preset and per look the model has, one column per state
	 * on the canvas (kit-text-box.svelte draws each cell on the editor's own canvas).
	 */
	const say = (key: string) => (m as unknown as Record<string, () => string>)[key]();
	const rows = textBoxRows((id) => say(`creator.preset_${id}_sample`), m['creator.preset_speech_sample']());
	const groups = [...new Set(rows.map((r) => r.group))];
	const inGroup = (group: TextBoxGroup) => rows.filter((r) => r.group === group);
	const label = (row: TextBoxRow) => (row.group === 'preset' ? say(`creator.preset_${row.id}`) : say(`kit.tb_${row.id}`));
	const stateName: Record<TextBoxState, () => string> = {
		rest: m['kit.state_rest'],
		hover: m['kit.state_hover'],
		selected: m['kit.state_selected'],
		editing: m['kit.state_editing'],
		tail: m['kit.state_tail'],
		dragged: m['kit.state_dragged']
	};
	/** the slice at half its 1x width: six states side by side on a desktop */
	const ZOOM = 0.5;
</script>

<div class="boxes" data-testid="kit-text-boxes">
	<span class="title" title={m['kit.text_boxes_hint']()}>{m['kit.text_boxes']()}</span>
	{#each TEXT_BOX_STATES as state (state)}
		<span class="head" title={state === 'hover' ? m['kit.live']() : undefined}>{stateName[state]()}</span>
	{/each}
	{#each groups as group (group)}
		<span class="group">{say(`kit.tb_group_${group}`)}</span>
		{#each inGroup(group) as row (row.id)}
			<span class="name">{label(row)}</span>
			{#each TEXT_BOX_STATES as state (state)}
				{#if state === 'tail' && !isDrawnBubble(row.dialog)}
					<span></span>
				{:else}
					<KitTextBox dialog={row.dialog} lang={row.lang} shown={state} zoom={ZOOM} />
				{/if}
			{/each}
		{/each}
	{/each}
</div>

<style>
	.boxes {
		display: grid;
		grid-template-columns: 8rem repeat(6, max-content);
		align-items: start;
		gap: 1rem 1.5rem;
		padding: 0 2rem 3rem;
		color: var(--tool-text);
	}
	.title {
		cursor: help;
	}
	.head,
	.group {
		color: var(--tool-muted);
		font-size: var(--editor-label);
		letter-spacing: var(--editor-label-spacing);
		text-transform: uppercase;
	}
	.group {
		grid-column: 1 / -1;
		padding-top: 1rem;
	}
	.name {
		color: var(--tool-muted);
		font-size: var(--editor-small);
	}
</style>
