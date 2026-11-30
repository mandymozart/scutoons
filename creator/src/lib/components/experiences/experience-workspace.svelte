<script lang="ts">
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { askDialog, Icon } from '@scutoons/ui';
	import { Button, StageToolbar, type StageToolGroup } from '@scutoons/ui/editor';
	import { NEUTRAL_LOCALE } from '@scutoons/content';
	import type { ContentDoc } from '$lib/editor/doc.svelte.ts';
	import { DocSession, useAutosave } from '$lib/editor/doc-session.svelte.ts';
	import { experienceFacts, experienceHref, experienceKey, experienceOutline, pluginRows, titleIn } from '$lib/editor/experiences.ts';
	import { entityOf, entitySlot, experienceFiles, nodeDocPath, targetDocPath, targetPlace, targetsSharing, type NodeRef, type PartAction, type XrFile } from '$lib/editor/xr-nodes.ts';
	import { editXrInspectorFace, editXrWire, projectXr, xrInspectorSpore } from '@scutoons/xr-engine/network';
	import type { Spores } from '@scutoons/api';
	import { saveXrSporeEdit } from '$lib/spores/xr-edits.ts';
	import { sporeScope } from '$lib/spores/scope.svelte.ts';
	import {
		xrAddNode,
		xrAddSurface,
		xrDefaultAddPlace,
		xrDuplicateNode,
		xrGroupNode,
		xrIndentNode,
		xrNewNode,
		xrNodeAt,
		xrOutdentNode,
		xrRemoveNode,
		xrShiftNode,
		type XrNode,
		type XrTreeAdd
	} from '@scutoons/xr-engine/tree';
	import { neutralDoc } from '$lib/editor/languages.ts';
	import { createPoster } from '$lib/editor/experience-create.ts';
	import { textLanguage } from '$lib/editor/text-language.svelte.ts';
	import { toast } from '$lib/toasts.ts';
	import { publishOutcome } from '$lib/editor/scenes.ts';
	import type { PublishRefusal } from '$lib/editor/publish-report.ts';
	import { STAGE_LOADING, STAGE_TOOLS, STAGE_VIEWS, type StagePlacement, type StageTool, type StageView } from '$lib/editor/xr-stage.ts';
	import { getCreatorNav, usePageNav } from '$lib/nav.svelte.ts';
	import { shell, usePageDoc, useTabs } from '$lib/shell/shell.svelte.ts';
	import { stageItemCell } from '$lib/shell/item-cell.svelte.ts';
	import { getLocale } from '$lib/paraglide/runtime.js';
	import { m } from '$lib/paraglide/messages.js';
	import ExperienceMeta from '$lib/components/experiences/experience-meta.svelte';
	import ExperienceInspector from '$lib/components/experiences/experience-inspector.svelte';
	import ExperienceTree from '$lib/components/experiences/experience-tree.svelte';
	import ExperienceScenes from '$lib/components/experiences/experience-scenes.svelte';
	import ExperienceStage from '$lib/components/experiences/experience-stage.svelte';
	import NotFound from '$lib/components/page/not-found.svelte';

	/**
	 * The XR editor's workspace (#482): the stage is the experience and fills the whole workspace; the panels lie over it –
	 * the outline in the Tree, the meta in the Experience tab, the scenes strip in the Scenes tab and the stage tools on
	 * the stage toolbar; Publish and History are the bar's, as everywhere. Experiences are opened from the Library. Parts and surfaces are added
	 * with the Tree's footer, moved, duplicated, grouped and removed in the Tree, placed with the gizmo.
	 */
	let { id }: { id: string | null } = $props();

	const nav = getCreatorNav();
	const locale = getLocale();
	let doc = $state.raw<ContentDoc | null>(null);
	let picked = $state('');
	let view = $state<StageView>('reader');
	let tool = $state<StageTool>('select');
	let run = $state(0);
	let shown = $state(STAGE_LOADING);
	let problems = $state<string[]>([]);
	/** the one selection: the Tree, the stage and the Inspector share it */
	let selected = $state.raw<NodeRef | null>(null);
	/** the last edit's trees for the stage (each target whose entity changed) */
	let edited = $state.raw<{ at: number; trees: Record<string, object | null> } | null>(null);
	/** the last moved target's place for the stage */
	let moved = $state.raw<{ at: number; target: string; place: NonNullable<ReturnType<typeof targetPlace>> } | null>(null);

	$effect(() => {
		const current = id;
		untrack(() => {
			problems = [];
			picked = '';
			selected = null;
			edited = null;
			moved = null;
			doc = current ? neutralDoc(experienceKey(current)) : null;
			void doc?.load();
		});
	});

	const content = $derived(doc && !doc.loading ? (doc.data[NEUTRAL_LOCALE] ?? null) : null);
	function onface(face: Spores.Faces | null) {
		if (!doc || !content || !id || !scene || !selected?.path) return;
		const result = editXrInspectorFace({ ...($state.snapshot(content) as object), id }, scene, selected.target, selected.path, face);
		if (result.ok) saveXrSporeEdit(doc, result);
		else problems = [result.reason];
	}
	const unknown = $derived(!!doc && !doc.loading && !doc.error && doc.source[NEUTRAL_LOCALE] === 'missing');

	/** a new poster: its title asked, its first draft saved, then it opens */
	let making = $state(false);
	async function makePoster() {
		const title = (await askDialog({ title: m['creator.experiences_new_title'](), label: m['creator.experiences_new_label'](), confirmLabel: m['creator.experiences_new']() }))?.trim();
		if (!title) return;
		making = true;
		try {
			await goto(experienceHref(await createPoster(title, textLanguage.names || locale)));
		} catch (e) {
			toast(m['creator.experiences_new_failed']({ reason: e instanceof Error ? e.message : String(e) }), { type: 'error' });
		} finally {
			making = false;
		}
	}
	const facts = $derived(content && id ? experienceFacts(content, id) : null);
	const scenes = $derived(experienceOutline((content as { configuration?: unknown } | null)?.configuration).scenes);
	const scene = $derived(scenes.find((s) => s.id === picked)?.id ?? scenes[0]?.id ?? '');
	const faceSpore = $derived(content && id && scene && selected?.path
		? xrInspectorSpore({ ...($state.snapshot(content) as object), id }, scene, selected.target, selected.path)
		: null);
	const configuration = $derived((content as { configuration?: unknown } | null)?.configuration);
	const plugins = $derived(pluginRows((content as { plugins?: unknown } | null)?.plugins));
	const base = $derived(doc?.base[NEUTRAL_LOCALE] ?? null);
	const unpublished = $derived(!!doc && base !== null && doc.published[NEUTRAL_LOCALE] !== base);

	const viewName: Record<StageView, () => string> = {
		reader: m['creator.experiences_stage_view_reader'],
		top: m['creator.experiences_stage_view_top'],
		low: m['creator.experiences_stage_view_low'],
		far: m['creator.experiences_stage_view_far']
	};
	const viewIcon: Record<StageView, string> = { reader: 'smartphone', top: 'arrow-down', low: 'minus', far: 'maximize' };
	const toolName: Record<StageTool, () => string> = {
		select: m['creator.experiences_tool_select'],
		translate: m['creator.experiences_tool_move'],
		rotate: m['creator.experiences_tool_rotate'],
		scale: m['creator.experiences_tool_scale']
	};
	const toolIcon: Record<StageTool, string> = { select: 'mouse-pointer', translate: 'move', rotate: 'rotate-cw', scale: 'maximize-2' };
	const stageCell = $derived(stageItemCell());
	const stageGroups = $derived.by((): StageToolGroup[] => {
		const idle = shown.phase !== 'playing';
		return [
			{
				id: 'tools',
				label: m['creator.experiences_stage_tool'](),
				kind: 'radio',
				testid: 'experience-tools',
				tools: STAGE_TOOLS.map((t) => ({ id: t, icon: toolIcon[t], name: toolName[t](), on: tool === t, disabled: idle, run: () => (tool = t), testid: `experience-tool-${t}` }))
			},
			{
				id: 'views',
				label: m['creator.experiences_stage_view'](),
				kind: 'radio',
				testid: 'experience-views',
				tools: STAGE_VIEWS.map((v) => ({ id: v, icon: viewIcon[v], name: viewName[v](), on: view === v, disabled: idle, run: () => (view = v), testid: `experience-view-${v}` }))
			},
			{
				id: 'actions',
				label: m['creator.experiences_stage_replay'](),
				kind: 'actions',
				icon: 'rotate-ccw',
				testid: 'experience-stage-actions',
				tools: [{ id: 'replay', icon: 'rotate-ccw', name: m['creator.experiences_stage_replay'](), run: () => ((run += 1), (view = 'reader')), testid: 'experience-stage-replay' }]
			}
		];
	});

	const TYPES: Record<string, () => string> = {
		book: () => m['creator.experiences_type_book'](),
		record: () => m['creator.experiences_type_record'](),
		poster: () => m['creator.experiences_type_poster'](),
		exhibition: () => m['creator.experiences_type_exhibition'](),
		'concert-reading': () => m['creator.experiences_type_concert_reading']()
	};

	/** the creator's one autosave (#760): the document is saved 1.2 s after the last edit, one save at a time, a Log line each */
	const session = new DocSession({ docs: () => (doc ? [doc] : []) });
	useAutosave(session);

	/** the bar's one Publish (RULES H18): a pending save first; after it, this experience's refusal shown at its facts */
	const prepare = () => session.flush();
	async function published(result: { published: string[]; refused: PublishRefusal[] }) {
		if (!doc) return;
		const open = doc;
		const outcome = publishOutcome(open.key(NEUTRAL_LOCALE), result);
		if (!outcome) return;
		problems =
			outcome.kind === 'problems' ? outcome.problems
			: outcome.kind === 'error' ? [outcome.message]
			: outcome.kind === 'unreachable' ? [m['creator.experiences_unreachable']()]
			: [];
		await open.load();
	}

	/**
	 * An Inspector field changed: the document takes it (one undo step per field, ContentDoc), the stage shows every
	 * target of the edited entity at once, and the shared autosave (#760) saves the draft a moment after the last change.
	 */
	function onedit(at: (string | number)[], value: string | number | boolean) {
		const ref = selected;
		if (doc && ref && ref.path === null) {
			// a target: its place on the surface (mm); the stage lays it out there at once
			const target = targetDocPath(configuration, ref.target);
			if (!target || at[0] !== 'place') return;
			doc.set([...target, ...at], value);
			showPlace(ref.target);
			return;
		}
		const node = ref ? nodeDocPath(configuration, ref) : null;
		if (!doc || !ref || !node) return;
		doc.set([...node, ...at], value);
		showEdits(ref.target);
	}

	/**
	 * A gizmo drag on the stage: the node's placement goes into the document (one undo step per drag: the edits of one
	 * drag merge), saved like an Inspector edit; the stage already shows it, so nothing is sent back while it lasts.
	 */
	function onplace(ref: NodeRef, placement: StagePlacement) {
		const node = nodeDocPath(configuration, ref);
		if (!doc || !node) return;
		const before = doc.get(NEUTRAL_LOCALE, [...node, 'params', 'scale']);
		const scale = typeof placement.scale === 'number' && Array.isArray(before) ? [placement.scale, placement.scale, placement.scale] : placement.scale;
		doc.set([...node, 'params'], { ...((doc.get(NEUTRAL_LOCALE, [...node, 'params']) as object | undefined) ?? {}), position: placement.position, rotation: placement.rotation, scale }, `gizmo:${node.join('.')}`);
	}

	function showEdits(target: string) {
		const now = (content as { configuration?: unknown } | null)?.configuration;
		const entries = ((now as { entries?: { target?: { id?: string } }[] } | undefined)?.entries ?? []).map((e) => e.target);
		const trees: Record<string, object | null> = {};
		for (const id of new Set([target, ...targetsSharing(now, target)])) {
			const tree = entityOf(now, entries.find((t) => t?.id === id));
			trees[id] = tree ? ($state.snapshot(tree) as object) : null;
		}
		edited = { at: Date.now(), trees };
	}

	/**
	 * A target's tree changed (a part added, removed, moved or duplicated): the document takes the whole tree as one undo
	 * step – the shared entity when the target shows one, so every target that shows it changes – the stage shows it, the
	 * selection follows the part. No tree: the target's content is removed (a shared entity stays for the others).
	 */
	function setTree(target: string, tree: XrNode | null, path: number[] | null) {
		const slot = entitySlot(configuration, target);
		if (!doc || !slot) return;
		if (tree) doc.set(slot.at, tree);
		else doc.set(slot.own, undefined);
		selected = { target, path: tree ? path : null };
		showEdits(target);
	}

	/** the tree of a target as it is now, a plain copy (the document's own objects stay untouched) */
	const treeOf = (target: string) => {
		const slot = entitySlot(configuration, target);
		return slot?.tree ? ($state.snapshot(slot.tree) as unknown as XrNode) : null;
	};

	/**
	 * The Tree's row menu, keys and footer on a part: moves keep it and its children; duplicate copies it right after it
	 * (its names free ones, its ids gone), group puts it into a new group in its place; the root's removal clears the
	 * target's content.
	 */
	function onpart(ref: NodeRef, action: PartAction) {
		const root = treeOf(ref.target);
		if (!root) return;
		const path = ref.path ?? [];
		if (action === 'remove') {
			if (!path.length) setTree(ref.target, null, null);
			else setTree(ref.target, xrRemoveNode(root, path), path.slice(0, -1));
			return;
		}
		const edit =
			action === 'up' ? xrShiftNode(root, path, -1)
			: action === 'down' ? xrShiftNode(root, path, 1)
			: action === 'indent' ? xrIndentNode(root, path)
			: action === 'outdent' ? xrOutdentNode(root, path)
			: action === 'duplicate' ? xrDuplicateNode(root, path)
			: action === 'group' ? xrGroupNode(root, path)
			: null;
		if (edit) setTree(ref.target, edit.tree, edit.path);
	}

	/**
	 * The footer's +: a part of the type (with its file) where OSCT's editor puts it – the target's root when it shows
	 * nothing yet, else next to a part that holds a file or inside the selected part; a surface of a preset beside the
	 * scene's row (the stage opens the scene anew to lay it out).
	 */
	function onadd(add: XrTreeAdd, file: XrFile | null) {
		if (add.add === 'surface') {
			const scenes = (configuration as { scenes?: { id?: string; surfaces?: unknown[] }[] } | undefined)?.scenes ?? [];
			const index = scenes.findIndex((s) => s.id === scene);
			if (!doc || index < 0) return;
			const { surfaces } = xrAddSurface(add.preset, $state.snapshot(scenes[index].surfaces ?? []) as unknown[]);
			doc.set(['configuration', 'scenes', index, 'surfaces'], surfaces);
			run += 1;
			return;
		}
		const ref = selected;
		if (add.add !== 'node' || !ref) return;
		const root = treeOf(ref.target);
		const node = xrNewNode(add.type, file ? { id: `${ref.target}-${Date.now().toString(36)}`, assetType: file.assetType, src: file.src } : undefined);
		const path = ref.path ?? [];
		const edit = xrAddNode(root, path, node, xrDefaultAddPlace(root ? xrNodeAt(root, path) : undefined));
		setTree(ref.target, edit.tree, edit.path);
	}

	function showPlace(target: string) {
		const place = targetPlace((content as { configuration?: unknown } | null)?.configuration, target);
		if (place) moved = { at: Date.now(), target, place };
	}

	/** the open scene's surfaces as a key: an undo or redo that changes them opens the stage anew to lay them out */
	const surfacesKey = () => JSON.stringify(((content as { configuration?: { scenes?: { id?: string; surfaces?: unknown }[] } } | null)?.configuration?.scenes ?? []).find((s) => s.id === scene)?.surfaces ?? null);

	function step(back: boolean) {
		if (!doc) return;
		const before = surfacesKey();
		if (back) doc.undo();
		else doc.redo();
		if (surfacesKey() !== before) run += 1;
		if (selected) {
			showEdits(selected.target);
			showPlace(selected.target);
		}
	}

	// The Spores tab follows the current context within this experience.
	const sporesAddress = $derived(id ? `experience:${id}` : '');
	let sporeLocation = $state<{ root: string; target: string }>();
	$effect(() => {
		const address = sporesAddress;
		if (!address) return;
		const weave = () => content && id ? projectXr(
			{ ...($state.snapshot(content) as object), id },
			sporeLocation?.root === address ? sporeLocation.target : address
		) : null;
		const navigate = (target: string) => {
			const current = weave();
			if (current?.levels.some((level) => level.address === target) ||
				current?.spores.some((spore) => spore.enter === target)) {
				sporeLocation = { root: address, target };
			}
		};
		sporeScope.set({
			address, weave, enter: navigate, level: navigate,
			apply: (edit) => {
				if (!doc || !content || edit.kind === 'set' || edit.kind === 'fire' || edit.kind === 'group') return;
				const current = weave();
				if (!current) return;
				const result = editXrWire({ ...($state.snapshot(content) as object), id }, current.context, edit);
				if (!result.ok) {
					problems = [result.reason];
					return;
				}
				saveXrSporeEdit(doc, result);
				problems = [];
				for (const target of result.targets) showEdits(target);
			}
		});
		return () => sporeScope.drop(address);
	});

	usePageNav({ fill: true, extra: () => (facts ? [{ href: experienceHref(facts.id), label: titleIn(facts.title, locale, facts.id) }] : []) });
	usePageDoc(() =>
		doc ? { prepare, published, docs: [doc], unpublished, errors: problems.length, saving: session.saving, undo: () => step(true), redo: () => step(false) } : null
	);
	useTabs(() => ({ tree: facts ? tree : null, inspector: facts ? inspector : null, experience: facts ? meta : null, scenes: facts && scenes.length ? strip : null }));
</script>

{#snippet tree()}
	{#if facts}<ExperienceTree {configuration} {scene} {selected} onselect={(ref) => (selected = ref)} {onpart} {onadd} files={experienceFiles(configuration)} />{/if}
{/snippet}

{#snippet inspector()}
	<ExperienceInspector {configuration} {selected} {onedit} {faceSpore} {onface} />
{/snippet}

{#snippet meta()}
	{#if facts}<ExperienceMeta {facts} typeName={TYPES[facts.type]?.() ?? facts.type} toons={facts.toons.map((t) => nav.toonName(t)).join(' · ')} {problems} {plugins} />{/if}
{/snippet}

{#snippet strip()}
	{#if facts}<ExperienceScenes {scenes} current={scene} assets={facts.assets} onpick={(s) => ((picked = s), (view = 'reader'), (selected = null))} />{/if}
{/snippet}

<div class="xr-workspace" data-testid="experience-workspace">
	{#if facts && scene}
		<ExperienceStage {content} assets={facts.assets} {scene} {view} {run} {selected} onpick={(ref) => (selected = ref)} {edited} {moved} {tool} handles={shell.settings.gizmoAlways} {onplace} bind:shown />
		<StageToolbar label={m['creator.experiences_stage_tool']()} groups={stageGroups} cell={stageCell} />
	{:else}
		<div class="empty">
			{#if !id}
				<p>{m['creator.experiences_from_library']()}</p>
				<Button icon="plus" disabled={making} onclick={makePoster} data-testid="experience-new">{m['creator.experiences_new']()}</Button>
			{:else if unknown}
				<NotFound what={m['creator.experiences_unknown']()} />
			{:else if doc?.error}
				<p role="alert">{doc.error}</p>
			{:else if doc && !doc.loading}
				<p>{m['creator.experiences_stage_none']()}</p>
			{:else}
				<p role="status">{m['creator.experiences_stage_loading']()}</p>
			{/if}
		</div>
	{/if}
</div>

<style>
	/* the host's stage holds the page full-bleed (usePageNav fill, preset clear off): the workspace fills it */
	.xr-workspace {
		position: relative;
		flex: 1;
		min-height: 0;
		background: var(--tool-ground);
	}
	.empty {
		position: absolute;
		inset: 0;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 0.75rem;
		color: var(--text-muted);
	}
	.empty p {
		margin: 0;
	}
</style>
