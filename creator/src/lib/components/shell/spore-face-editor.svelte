<script lang="ts">
	import type { Spores } from '@scutoons/api';
	import { Button, IconButton, Section, Select, Toggle } from '@scutoons/ui/editor';
	import { getLocale } from '$lib/paraglide/runtime.js';

	let { spore, onedit, inspectorOnly = false }: { spore: Spores.Spore; onedit: (face: Spores.Faces | null) => void; inspectorOnly?: boolean } = $props();
	const german = getLocale() === 'de';
	const words = german
		? { face: 'Sporenfläche', inspector: 'Inspektorfläche', add: 'Eintrag hinzufügen', port: 'Anschluss', control: 'Bedienung', none: 'Keine', remove: 'Entfernen', up: 'Nach oben', reset: 'Zurücksetzen' }
		: { face: 'Spore face', inspector: 'Inspector face', add: 'Add item', port: 'Port', control: 'Control', none: 'None', remove: 'Remove', up: 'Move up', reset: 'Reset' };
	let selectedSlot = $state<'spore' | 'inspector'>('spore');
	const slot = $derived(inspectorOnly ? 'inspector' : selectedSlot);
	const items = $derived(spore.interface?.items ?? []);
	const defaults = $derived(items.map((item): Spores.FaceEntry => ({ item: item.id, port: true, ...(item.signal === 'control' && item.dir === 'in' ? { control: 'knob' } : {}) })));
	const face = $derived(spore.faces ?? { spore: defaults, inspector: defaults, body: [] });
	const rows = $derived(face[slot]);

	function replace(index: number, entry: Spores.FaceEntry) {
		onedit({ ...face, [slot]: rows.map((row, at) => at === index ? entry : row) });
	}

	function move(index: number) {
		if (index < 1) return;
		const ordered = [...rows];
		[ordered[index - 1], ordered[index]] = [ordered[index], ordered[index - 1]];
		onedit({ ...face, [slot]: ordered });
	}

	function controls(item: Spores.InterfaceItem) {
		const choices: Spores.Control[] = item.signal === 'control' && item.dir === 'in' ? ['scrub', 'toggle', 'knob'] : [];
		return [{ value: '', label: words.none }, ...choices.map((choice) => ({ value: choice, label: choice }))];
	}
</script>

<Section id="spores-face-editor" label={slot === 'spore' ? words.face : words.inspector}>
	<div class="face-editor">
		<div class="face-actions">
			{#if !inspectorOnly}<Select label={words.face} value={slot} options={[{ value: 'spore', label: words.face }, { value: 'inspector', label: words.inspector }]} onchange={(next) => (selectedSlot = next === 'inspector' ? 'inspector' : 'spore')} />{/if}
			<Button variant="quiet" disabled={!spore.faces} onclick={() => onedit(face.body.length ? { ...face, [slot]: defaults } : null)}>{words.reset}</Button>
		</div>
		{#each rows as row, index (row.item)}
			{@const item = items.find((entry) => entry.id === row.item)}
			{#if item}
				<div class="face-actions">
					<span>{item.label}</span>
					<Toggle label={words.port} on={row.port} onchange={(port) => replace(index, { ...row, port })} />
					<Select label={words.control} value={row.control ?? ''} options={controls(item)} onchange={(control) => replace(index, { ...row, control: control ? control as Spores.Control : undefined })} />
					<IconButton icon="arrow-up" label={words.up} disabled={index === 0} onclick={() => move(index)} />
					<IconButton icon="x" label={words.remove} onclick={() => onedit({ ...face, [slot]: rows.filter((_, at) => at !== index) })} />
				</div>
			{/if}
		{/each}
		<Select label={words.add} value="" options={[{ value: '', label: words.add }, ...items.filter((item) => !rows.some((row) => row.item === item.id)).map((item) => ({ value: item.id, label: item.label }))]} onchange={(item) => item && onedit({ ...face, [slot]: [...rows, { item, port: true }] })} />
	</div>
</Section>

<style>
	.face-editor {
		display: grid;
		gap: 0.375rem;
		max-height: 15rem;
		overflow: auto;
	}
	.face-actions {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 0.375rem;
	}
	.face-actions > span {
		flex: 1;
	}
</style>
