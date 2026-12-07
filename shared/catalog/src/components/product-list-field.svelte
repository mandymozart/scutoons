<script lang="ts">
	import { parseList } from '../kinds.ts';
	import CatalogField from './catalog-field.svelte';

	let { label, hint, value, lines = false, onchange }: {
		label: string;
		hint: string;
		value: string[] | null | undefined;
		lines?: boolean;
		onchange: (values: string[]) => void;
	} = $props();

	const separator = $derived(lines ? '\n' : ', ');
	const displayed = $derived((value ?? []).join(separator));
	let typed = $state<{ raw: string; formatted: string } | null>(null);

	function input(raw: string) {
		const values = parseList(raw, lines ? '\n' : ',');
		// Keep the separator under the cursor while the stored list already reflects the edit.
		typed = { raw, formatted: values.join(separator) };
		onchange(values);
	}
</script>

<CatalogField {label} {hint} type={lines ? 'textarea' : 'text'} value={typed?.formatted === displayed ? typed.raw : displayed} onchange={input} />
