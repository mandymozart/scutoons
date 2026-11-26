<script lang="ts">
	import { onMount } from 'svelte';
	import { loadRigRules, loadRigSpores } from '@scutoons/live-deck/assign';
	import type { Spores } from '@scutoons/api';
	import type { RigDoc } from '@scutoons/rig-designer';
	import { getDraft, putDraft } from '$lib/api.ts';
	import { bundleRequest, rigKey } from '$lib/editor/rig-assign.ts';
	import type { RigSession } from '$lib/editor/rig-session.svelte.ts';
	import { cableEdit, faceEdit, type FaceEdit, type SporeOp } from '$lib/spores/dispatch.ts';
	import { sporeScope } from '$lib/spores/scope.svelte.ts';
	import { m } from '$lib/paraglide/messages.js';
	import { toast } from '$lib/toasts.ts';

	let { session, address }: { session: RigSession; address: string } = $props();
	let rules = $state.raw<Awaited<ReturnType<typeof loadRigRules>> | null>(null);
	let editor = $state.raw<Awaited<ReturnType<typeof loadRigSpores>> | null>(null);
	let context = $state('');
	let busy = $state(false);
	const bundle = $derived.by(() => {
		try {
			return rules && session.rig ? rules.bundle(bundleRequest($state.snapshot(session.rig), session.lists)) : null;
		} catch {
			return null;
		}
	});
	const weave = $derived.by(() => {
		try {
			return bundle && editor ? JSON.parse(editor.project(bundle, context)) as Spores.Weave : null;
		} catch {
			return null;
		}
	});

	onMount(async () => {
		try {
			[rules, editor] = await Promise.all([loadRigRules('/live/'), loadRigSpores('/live/')]);
		} catch (e) {
			toast(String(e), { type: 'error' });
		}
	});

	function enter(level: string) {
		if (!weave?.levels.some((entry) => entry.address === level) && !weave?.spores.some((spore) => spore.enter === level)) return;
		context = level === 'rig' ? '' : level.replace(/^rig\/(?:track:|module:)?/, '');
	}

	async function apply(operation: SporeOp | FaceEdit) {
		if (!bundle || !editor || !weave || busy) return;
		busy = true;
		try {
			const source = bundle;
			const edit = cableEdit(weave, operation);
			if (!edit) return;
			const changed = JSON.parse(editor.edit(source, context, JSON.stringify(edit))) as { key: string; content: RigDoc } | null;
			if (!changed) return;
			if (changed.key === rigKey(session.subject)) {
				session.change(changed.content);
				const saved = await session.flush();
				if (!saved.ok) throw new Error(saved.message);
			} else {
				const draft = await getDraft(changed.key);
				const catalog = [...session.lists.instrumentDocs, ...session.lists.presetDocs];
				if (bundle !== source || !catalog.some((entry) => JSON.stringify(entry) === JSON.stringify(draft.content))) {
					throw new Error(m['shell.spores_stale']());
				}
				await putDraft(changed.key, changed.content, draft.version.id, 'Spores cable edit');
				await session.reload();
			}
		} catch (e) {
			toast(e instanceof Error ? e.message : String(e), { type: 'error' });
		} finally {
			busy = false;
		}
	}

	$effect(() => {
		const owner = address;
		sporeScope.set({ address: owner, weave: () => weave, enter, level: enter, apply, busy, editFace: (spore, face) => void apply(faceEdit(spore, face)) });
		return () => sporeScope.drop(owner);
	});
</script>
