<script lang="ts">
	import { confirmRemove } from '$lib/editor/ask.ts';
	import { Icon, SortGrip, region, sortable } from '@scutoons/ui';
	import { Button, IconButton, Menu, MenuItem, TreeFooter, TreeRow, treeActionHints } from '@scutoons/ui/editor';
	import { untrack } from 'svelte';
	import { isGroupId, linksToNext, previewText, type Path } from '@scutoons/content';
	import { deckLink } from '@scutoons/api';
	import { onDeckLink } from '$lib/shell/deck.ts';
	import { m } from '$lib/paraglide/messages.js';
	import type { ContentDoc } from '$lib/editor/doc.svelte.ts';
	import type { ChapterView } from '$lib/editor/chapter-state.svelte.ts';
	import { clickSelect, moveMany } from '$lib/editor/multi-select.ts';
	import { useClipHandler } from '$lib/editor/clipboard.svelte.ts';
	import { groupsClipHandler } from '$lib/editor/groups-clip.svelte.ts';
	import { addWebtoonScene, webtoonList, writeWebtoonScenes } from '$lib/editor/webtoon-edit.ts';
	import { newGroup } from '$lib/editor/defaults.ts';
	import { newGroupId } from '@scutoons/content';
	import SliceList from '$lib/components/chapter/slice-list.svelte';
	import ReachChip, { type ReachMark } from '$lib/components/chapter/reach-chip.svelte';
	import Marks from '$lib/components/chapter/marks.svelte';
	import { groupMarks } from '$lib/editor/slice-marks.ts';

	let {
		view,
		chapter,
		groups,
		groupName,
		activeDoc,
		groupPath,
		chapterNumber,
		sceneLanguages,
		stories = [],
		markAt = () => null
	}: {
		view: ChapterView;
		chapter: ContentDoc;
		groups: any[];
		groupName: (g: any, i: number) => string;
		/** the open group's file (the chapter) */
		activeDoc: ContentDoc | null;
		groupPath: Path;
		chapterNumber: number;
		sceneLanguages: string[];
		/** per webtoon scene: its story scene's id and name, and whether it is the story scene's first */
		stories?: { id: string; name: string; first: boolean }[];
		/** the reachability mark at a chapter path (groups.g, groups.g.slices.s – @scutoons/content reach.ts) */
		markAt?: (...path: (string | number)[]) => ReachMark;
	} = $props();
	/** a group's slice count */
	const sliceCount = (g: any) => (g ? String(g.slices?.length ?? 0) : '');

	let picked = $state<number[]>([]);
	let anchor = $state<number | null>(null);
	// the open group is selected (a jump from the Flow / Problems too); meta, audio or a slice open: no group is
	$effect(() => {
		const section = view.section;
		const index = view.groupIndex;
		untrack(() => {
			if (section !== 'group') picked = [];
			else if (!picked.includes(index)) {
				picked = [index];
				anchor = index;
			}
		});
	});

	function clickGroup(index: number, event: MouseEvent) {
		const next = clickSelect(picked, anchor, index, event);
		picked = next.selected;
		anchor = next.anchor;
		// a plain click opens / folds it; Shift / Ctrl only pick
		if (!event.shiftKey && !event.ctrlKey && !event.metaKey) view.toggleGroup(index);
	}
	/** the shared Sortable's move: the row at `from` (and every other picked one with it) goes to `to` */
	function moveGroups(from: number, to: number) {
		const moving = picked.length > 1 && picked.includes(from) ? [...picked] : [from];
		let map = new Map<number, number>();
		chapter.edit((file) => {
			const result = moveMany(webtoonList(file), moving, from, to);
			map = result.map;
			writeWebtoonScenes(file, result.list);
		});
		picked = moving.map((i) => map.get(i) ?? i).sort((a, b) => a - b);
		anchor = map.get(anchor ?? -1) ?? picked[0];
		view.groupIndex = map.get(view.groupIndex) ?? view.groupIndex;
	}
	async function removeGroup(index: number) {
		const g = groups[index];
		if (!(await confirmRemove(m['creator.remove_confirm']({ what: `${m['creator.webtoon_scene']()} ${g?.id || index + 1}` })))) return;
		chapter.edit((file) => writeWebtoonScenes(file, webtoonList(file).filter((_, i) => i !== index)));
		view.groupIndex = Math.max(0, index - 1);
		view.section = 'meta';
	}
	// ── copy / cut / paste (BACKLOG 10.39 step 5): the picked groups (else the open one); a paste goes after the last picked / the open group (else at the
	// end), fresh ids, unique labels, media of another toon referenced; Shift+V puts the copied group's renderer, end and
	// `continues` onto every picked group of the chapter ──
	useClipHandler(
		() => 'tree',
		groupsClipHandler({
			chapter: () => chapter,
			groups: () => groups,
			chapterNumber: () => chapterNumber,
			picked: () => (picked.length ? picked : view.inGroup ? [view.groupIndex] : []),
			pick: (next) => {
				picked = next;
				anchor = next[0] ?? null;
			},
			onremove: (gone) => {
				view.groupIndex = Math.max(0, gone[0] - 1);
				view.section = 'meta';
			},
			onpaste: (at) => view.selectGroup(at)
		})
	);

	/** one "Add group" (owner 2026-10-03: "Add separate scene" was a storage detail); new groups live in the chapter */
	function addGroup() {
		chapter.edit((file) => addWebtoonScene(file, newGroup(newGroupId(webtoonList(file)))));
		view.selectGroup(groups.length - 1);
	}

	let sliceList = $state<ReturnType<typeof SliceList>>();
	let addSlice = $state<(() => void) | null>(null);
	const canCopySlices = $derived(view.section === 'slice' && !!sliceList?.treeCommand('duplicate'));
	const removeSlice = $derived(view.section === 'slice' ? sliceList?.treeCommand('remove') : null);
</script>

<div class="tree" data-testid="chapter-tree" use:region={'tree'}>
	<Menu label={m['creator.open_story_in_deck']()} align="start" menuTestid="story-launch-menu">
		{#snippet trigger(open, toggle)}
			<Button variant="quiet" icon="external-link" aria-haspopup="menu" aria-expanded={open} onclick={toggle} data-testid="story-launch">{m['creator.open_story_in_deck']()}</Button>
		{/snippet}
		{#snippet children(close)}
			{@const launch = (event: MouseEvent) => { onDeckLink(event); close(); }}
			<MenuItem label={m['creator.entity_chapter']({ number: chapterNumber })} href={deckLink('story', chapter.entity) ?? undefined} onclick={launch} data-testid="story-launch-chapter" />
			{#each chapter.data[chapter.primary]?.scenes ?? [] as scene}
				{#if isGroupId(scene.id)}
					<MenuItem label={previewText(scene.title, sceneLanguages) || scene.id} href={deckLink('story', `${chapter.entity}.${scene.id}`) ?? undefined} onclick={launch} data-testid="story-launch-{scene.id}" />
				{/if}
			{/each}
		{/snippet}
	</Menu>
	<button class="node sc-nav-item" class:is-current={view.section === 'meta'} onclick={() => (view.section = 'meta')} data-drawer-pick data-testid="tree-meta">{m['creator.meta']()}</button>
	<button class="node sc-nav-item" class:is-current={view.section === 'audio'} onclick={() => (view.section = 'audio')} data-drawer-pick data-testid="tree-audio">{m['creator.audio']()}</button>
	<!-- the chapter's storyboard (#123): its own page, the shots as that page's list -->
	<a class="node sc-nav-item" href="/{chapter.toon}/chapter/{chapterNumber}/storyboard" data-drawer-pick data-testid="tree-storyboard">{m['storyboard.title']()}</a>
	<!-- the chapter's script (research/KANON.md §3, #81): its own page -->
	<a class="node sc-nav-item" href="/{chapter.toon}/chapter/{chapterNumber}/script" data-drawer-pick data-testid="tree-script">{m['creator.script']()}</a>
	<div class="sc-nav-head">{m['creator.groups']()}</div>
<div role="tree" aria-label={m['creator.groups']()} aria-multiselectable="true" use:sortable={{ onmove: moveGroups }}>
	{#each groups as g, gi (gi)}
		{@const name = groupName(g, gi)}
		{@const selected = picked.includes(gi)}
		{@const open = gi === view.groupIndex && view.inGroup && !view.collapsed}
		{@const story = stories[gi]}
		<div class="group" class:open data-sort-row>
			{#if story?.first}
				<div class="story sc-nav-head" title={m['creator.story_scene']()} data-testid="story-{story.id}">{story.name}</div>
			{/if}
			<TreeRow depth={0} label={name} {selected} onpick={(event) => clickGroup(gi, event)} actionsVisible={open}
				class={selected ? 'group-row sc-selected' : 'group-row'} aria-expanded={open} data-testid="group-row-{gi}"
				pickAttributes={{
					'aria-expanded': open,
					'data-drawer-pick': '',
					'data-control-exempt': 'a long group name wraps its count below',
					'data-nav-child': view.section === 'meta' || view.section === 'audio' ? '' : undefined,
					'data-testid': `group-${gi}`
				}}>
				{#snippet leading()}
					<SortGrip label={m['creator.sort_move']({ name })} title={m['creator.sort_hint']()} testid="group-grip-{gi}" />
				{/snippet}
				{#snippet details()}
					<ReachChip mark={markAt('webtoon', gi)} />
					<span class="hint">
						{#if linksToNext(groups, gi)}
							<span class="link" title={m['creator.group_linked']()} data-testid="group-linked-{gi}"><Icon name="link" size="0.875rem" label={m['creator.group_linked']()} /></span>
						{/if}
						{sliceCount(g)}
					</span>
					<span class="group-marks"><Marks marks={groupMarks(g)} testid="group-marks-{gi}" /></span>
				{/snippet}
				{#snippet actions()}
					<IconButton icon="x" tone="muted" label={m['creator.remove']()} onclick={() => removeGroup(gi)} />
				{/snippet}
			</TreeRow>
			{#if open}
				{#if activeDoc && !activeDoc.loading}
					<div class="slices" data-child-slices={view.section === 'group' ? '' : undefined}>
						<SliceList bind:this={sliceList} doc={activeDoc} group={g} {groupPath} {chapterNumber} markOf={(si) => markAt('webtoon', gi, 'slices', si)} selected={view.section === 'slice' ? view.sliceIndex : -1} onselect={(i) => view.selectSlice(i)} />
					</div>
				{:else}
					<p class="hint pad">{m['creator.loading']()}</p>
				{/if}
			{/if}
		</div>
	{/each}
	</div>
<TreeFooter label={m['shell.panel_tree']()} data-testid="chapter-tree-footer">
	{#snippet add()}
		<Menu label={m['creator.list_add']()} side="above" align="start" width="10rem" menuTestid="chapter-tree-add-menu">
			{#snippet trigger(open, toggle)}
				<Button variant="quiet" icon="plus" aria-haspopup="menu" aria-expanded={open} data-testid="chapter-tree-add"
					onclick={(event) => {
						if (!open) addSlice = view.section === 'slice' ? sliceList?.treeCommand('add') ?? null : null;
						toggle(event);
					}}>{m['creator.list_add']()}</Button>
			{/snippet}
			{#snippet children(close, focusTrigger)}
				<MenuItem label={m['creator.slice_tab']()} kbd={treeActionHints.add} disabled={!addSlice} data-testid="chapter-tree-add-slice"
					onclick={() => { close(); focusTrigger(); if (view.section === 'slice') addSlice?.(); }} />
				<MenuItem label={m['creator.add_group']()} onclick={() => { close(); focusTrigger(); addGroup(); }} />
			{/snippet}
		</Menu>
	{/snippet}
	<IconButton icon="copy" label={m['creator.clip_copy']()} title={`${m['creator.clip_copy']()} (${treeActionHints.duplicate})`}
		disabled={!canCopySlices} onclick={() => { if (view.section === 'slice') sliceList?.treeCommand('duplicate')?.(); }} data-testid="chapter-tree-copy" />
	<IconButton icon="trash-2" label={m['creator.slice_remove']()} title={`${m['creator.slice_remove']()} (${treeActionHints.remove})`}
		disabled={!removeSlice} onclick={() => removeSlice?.()} data-testid="chapter-tree-remove" />
</TreeFooter>
</div>

<style>
	.tree {
		padding: 0 0 var(--space-05);
	}
	.story {
		padding-top: var(--space-05);
	}
	.hint {
		margin-left: auto;
		color: inherit;
		white-space: nowrap;
	}
	.link {
		display: inline-flex;
		vertical-align: -0.125rem;
		margin-right: 0.25rem;
	}
	.group-marks {
		flex-basis: 100%;
		display: flex;
	}
	.group-marks:empty {
		display: none;
	}
	.group.open {
		border-top: var(--border-width-regular) solid var(--tool-text);
		border-bottom: var(--border-width-regular) solid var(--tool-text);
	}
	.pad {
		padding: 1rem;
	}
</style>
