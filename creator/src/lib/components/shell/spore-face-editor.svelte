<script lang="ts">
	import type { Spores } from '@scutoons/api';
	import { Button, IconButton, Section, Select, Toggle } from '@scutoons/ui/editor';
	import { m } from '$lib/paraglide/messages.js';

	let { spore, onedit, inspectorOnly = false }: { spore: Spores.Spore; onedit: (face: Spores.Faces | null) => void; inspectorOnly?: boolean } = $props();
	let selectedSlot = $state<'spore' | 'inspector'>('spore');
	const slot = $derived(inspectorOnly ? 'inspector' : selectedSlot);
	const items = $derived(spore.interface?.items ?? []);
	const defaults = $derived(items.map((item): Spores.FaceEntry => ({ item: item.id, port: true, ...(item.signal === 'control' && item.dir === 'in' ? { control: 'knob' } : {}) })));
	const face: Spores.Faces = $derived(spore.faces ?? { body: [] });
	const rows = $derived(face[slot] ?? defaults);

	function reset() {
		const next = { ...face };
		delete next[slot];
		onedit(next.spore || next.inspector || next.body.length ? next : null);
	}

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
		const choices: ('scrub' | 'toggle' | 'knob')[] = item.signal === 'control' && item.dir === 'in' ? ['scrub', 'toggle', 'knob'] : [];
		return [{ value: '', label: m['shell.spore_face_none']() }, ...choices.map((choice) => ({ value: choice, label: m[`shell.spores_${choice}`]() }))];
	}
</script>

<Section id="spores-face-editor" label={slot === 'spore' ? m['shell.spores_face']() : m['shell.spores_inspector']()}>
	<div class="face-editor">
		<div class="face-actions">
			{#if !inspectorOnly}<Select label={m['shell.spores_face']()} value={slot} options={[{ value: 'spore', label: m['shell.spores_face']() }, { value: 'inspector', label: m['shell.spores_inspector']() }]} onchange={(next) => (selectedSlot = next === 'inspector' ? 'inspector' : 'spore')} />{/if}
			<Button variant="quiet" disabled={!face[slot]} onclick={reset}>{m['shell.spores_reset']()}</Button>
		</div>
		{#each rows as row, index (row.item)}
			{@const item = items.find((entry) => entry.id === row.item)}
			{#if item}
				<div class="face-actions">
					<span>{item.label}</span>
					<Toggle label={m['shell.spores_port']()} on={row.port} onchange={(port) => replace(index, { ...row, port })} />
					<Select label={m['shell.spores_control']()} value={row.control ?? ''} options={controls(item)} onchange={(control) => replace(index, { ...row, control: control ? control as Spores.Control : undefined })} />
					<IconButton icon="arrow-up" label={m['shell.spores_up']()} disabled={index === 0} onclick={() => move(index)} />
					<IconButton icon="x" label={m['shell.spores_remove']()} onclick={() => onedit({ ...face, [slot]: rows.filter((_, at) => at !== index) })} />
				</div>
			{/if}
		{/each}
		<Select label={m['shell.spores_add']()} value="" options={[{ value: '', label: m['shell.spores_add']() }, ...items.filter((item) => !rows.some((row) => row.item === item.id)).map((item) => ({ value: item.id, label: item.label }))]} onchange={(item) => item && onedit({ ...face, [slot]: [...rows, { item, port: true }] })} />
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
