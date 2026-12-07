<script lang="ts">
	import { onMount } from 'svelte';
	import { loadRigRules, loadRigSpores } from '@scutoons/live-deck/assign';
	import type { Spores } from '@scutoons/api';
	import { getDraft, putDraft } from '$lib/api.ts';
	import { bundleRequest } from '$lib/editor/rig-assign.ts';
	import type { RigSession } from '$lib/editor/rig-session.svelte.ts';
	import { faceEdit, type FaceEdit, type SporeOp } from '$lib/spores/dispatch.ts';
	import { applyRigSporeEdit, rigWireOptions } from '$lib/spores/rig-edits.ts';
	import { sporeScope } from '$lib/spores/scope.svelte.ts';
	import { m } from '$lib/paraglide/messages.js';
	import { getLocale } from '$lib/paraglide/runtime.js';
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
			return bundle && editor ? JSON.parse(editor.project(bundle, context, getLocale())) as Spores.Weave : null;
		} catch {
			return null;
		}
	});
	const wireOptions = $derived(rigWireOptions(editor, weave ? bundle : null, context, getLocale()));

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

	async function apply(operation: SporeOp | FaceEdit | (() => Promise<void>)) {
		if (!bundle || !editor || !weave || busy) return;
		busy = true;
		try {
			if (typeof operation === 'function') {
				await operation();
				return;
			}
			const undo = await applyRigSporeEdit(bundle, context, weave, operation, {
				editor, session, getDraft, putDraft, currentBundle: () => bundle, staleMessage: m['shell.spores_stale']()
			});
			if (undo) toast(m['creator.saved'](), { type: 'success', action: { label: m['creator.undo'](), run: apply.bind(null, undo) } });
		} catch (e) {
			toast(e instanceof Error ? e.message : String(e), { type: 'error' });
		} finally {
			busy = false;
		}
	}

	$effect(() => {
		const owner = address;
		sporeScope.set({ address: owner, weave: () => weave, enter, level: enter, apply, wireOptions, busy, editFace: (spore, face) => void apply(faceEdit(spore, face)) });
		return () => sporeScope.drop(owner);
	});
</script>
