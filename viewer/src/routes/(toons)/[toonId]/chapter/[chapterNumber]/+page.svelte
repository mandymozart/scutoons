<script lang="ts">
	import MembershipBlocker from '$lib/components/chapter/membership-blocker.svelte';
	import NextBar from '$lib/components/chapter/next-bar.svelte';
	import ChapterTeaser from '$lib/components/chapter/chapter-teaser.svelte';
	import {
		chainOf,
		chainSlices,
		chapterCheckpointUri,
		checkpointPosition,
		checkpointSpot,
		hasVisualNovel,
		hidesSensitive,
		isSensitive,
		seasonMusic,
		seasonMusicDownload,
		webtoonScenes,
		type ReadingSpotRef,
		type WebtoonScene
	} from '@scutoons/content';
	import { getInventoryContext } from '$lib/contexts/inventory.svelte.ts';
	import { getCurrentAudioContext } from '$lib/contexts/audio.svelte.ts';
	import { getMembershipContext } from '$lib/contexts/membership.svelte.ts';
	import Group from '$lib/components/toon/group.svelte';
	import { stripScroll } from '$lib/components/toon/renderer/strip-scroll.ts';
	import { framesWidth } from '$lib/components/toon/renderer/strip-dom.ts';
	import { STRIP_SHOW } from '$lib/components/toon/renderer/strip-drag.ts';
	import VnPage from '$lib/components/toon/interactions/vn-page.svelte';
	import { m } from '$lib/paraglide/messages.js';
	import { audio } from '$lib/actions/audio/index.ts';
	import type { PageProps } from './$types.js';
	import { page } from '$app/state';
	import { afterNavigate, goto, preloadData, replaceState } from '$app/navigation';
	import { onDestroy, tick, untrack } from 'svelte';
	import { creatorLink } from '$lib/creator-link.svelte.ts';
	import { getLocale, localizeHref } from '$lib/paraglide/runtime.js';
	import { getGameContext } from '$lib/contexts/game.svelte.ts';
	import { ENDLESS_BAND, trackReading, type ReadingSpot } from '$lib/reading/track-reading.ts';
	import { chapterName } from '$lib/utils/chapter-name.ts';
	import { showDrafts } from '$lib/draft-preview.svelte.ts';
	import { getVisualNovelContext } from '$lib/contexts/visual-novel.svelte.ts';
	import { savedChapters } from '$lib/offline/saved-chapters.svelte.ts';
	import { accessEnd, autoSaveChapter } from '$lib/offline/auto-save.svelte.ts';
	import { getSessionContext } from '$lib/contexts/session.svelte.ts';
	import { isReadable } from '$lib/draft-preview.svelte.ts';
	import { wakeLock } from '$lib/wake-lock.svelte.ts';
	import { atIdle, observeChapterEnd, prepareImage, setPreparedScenes, sliceImage, sliceSounds } from '$lib/lookahead.ts';
	import { chapterSequence, letteringFn, loadSequenceCore, type ReaderSequence, type SequenceModule } from '$lib/sequence-core.ts';
	import { provideLettering } from '@scutoons/reader';
	import { firstScreenFor } from '$lib/reading/first-slices.ts';
	import { followingChapter, nextAction } from '$lib/reading/next-action.ts';
	import { mediaQuality } from '$lib/media-quality.svelte.ts';

	let { data }: PageProps = $props();
	// the next-bar's music link: the season's album (related items; older seasons: download.music)
	const inventory = getInventoryContext();
	
	const currentLabel = $derived(page.url.searchParams.get('label') || null);

	// where the page is: a jump into a group of this chapter that isn't there stays (no dead end – jump-to.ts)
	const vn = getVisualNovelContext();
	// the screen stays on while the reader reads (PWA phase 4, lib/wake-lock.svelte.ts – lapses when idle)
	$effect(() => (data.chapter ? wakeLock.hold('chapter', { idle: true }) : undefined));
	$effect(() => {
		const chapter = data.chapter;
		vn?.setPlace(chapter ? { toon: page.params.toonId ?? '', chapter: chapter.number, labels: scenes.flatMap((g) => (g.id ? [g.id] : [])) } : null);
	});
	
	// the webtoon scenes the webtoon reads, in reading order (the server serves only its picks)
	const scenes = $derived(webtoonScenes<WebtoonScene>(data.chapter));

	let group = $derived(
		!data.chapter
			? undefined
			: currentLabel && scenes.find((g) => g.id === currentLabel)
			? scenes.find((g) => g.id === currentLabel)
			: scenes[0]
	);

	// linked groups (owner 2026-10-06, @scutoons/content chains.ts): the shown group's whole chain is one page, its slices
	// numbered on across it; the follow-up bar comes after its last group
	const chain = $derived.by(() => {
		const groups = scenes;
		const at = group ? groups.indexOf(group) : -1;
		if (at < 0) return null;
		const { start, end } = chainOf(groups, at);
		const { offsets, count } = chainSlices(groups, { start, end });
		return {
			start,
			end,
			at,
			count,
			groups: groups.slice(start, end + 1).map((g, i) => ({ group: g, offset: offsets[i], index: start + i }))
		};
	});
	const lastGroup = $derived(chain ? chain.groups[chain.groups.length - 1].group : undefined);
	// a VN anywhere on the page (a script or slice events): one box, one script line (vn-page.svelte)
	const pageVn = $derived(!!chain?.groups.some((linked) => hasVisualNovel(linked.group)));

	// `?label=` of a group further down a chain: the chain from its top, scrolled to that group (instant) – on arrival
	// only (not on "Nochmal", not on back / forward: the browser restores the place). On a full page load too: the page
	// may not be there yet when the navigation ends (the membership check, the chain's groups mount) – it waits for the
	// group's first slice (up to WAIT_MS). Kept aligned while the page above settles (a strip measures its sideways
	// travel after it mounted, images load) until the reader scrolls themselves.
	const SETTLE_MS = 2000;
	const WAIT_MS = 10000;
	/** stops the current arrival (a new navigation, the page closing, the reader's own scrolling) */
	let arrival: (() => void) | null = null;
	onDestroy(() => arrival?.());
	afterNavigate(async ({ type, from, to }) => {
		arrival?.();
		arrival = null;
		if (type === 'popstate') return;
		// a jump (a script, a choice, an end) to the very page the reader is on: it starts again, like "Nochmal"
		if (type === 'goto' && from?.url.href === to?.url.href) replays++;
		// "continue" (the start button): the spot the reader stopped at instead (BACKLOG 10.69)
		const chapter = data.chapter;
		if (to?.url.searchParams.has('resume') && chapter) return void resume(chapter.number, scenes);
		const c = chain;
		if (!c || c.at === c.start) return;
		const offset = c.groups[c.at - c.start].offset;
		await tick();
		arrival = arriveAt(offset);
	});
	function arriveAt(offset: number): () => void {
		const target = () => document.querySelector(`.chapter-view [data-slice-index="${offset}"]`);
		const align = () => {
			const el = target();
			if (!el) return;
			// a strip's slice sits in its pinned track: its section's top is the group's top, the page scroll below it moves
			// the track sideways (strip.svelte: the pinned range mapped onto the travel) – a later slice is further down
			const strip = el.closest('.strip');
			const frame = el.closest('.frame');
			const track = frame?.parentElement;
			// an endless band's slice: the band at the top, the slice's frame at its left (strip-endless.svelte)
			const band = el.closest(ENDLESS_BAND);
			if (band) el.dispatchEvent(new CustomEvent(STRIP_SHOW, { bubbles: true }));
			let top = (strip ?? band ?? el).getBoundingClientRect().top;
			if (strip && frame && track) {
				const pin = track.parentElement ?? strip;
				const x = frame.getBoundingClientRect().left - track.getBoundingClientRect().left;
				const travel = Math.max(0, framesWidth(track as HTMLElement) - pin.clientWidth);
				top += stripScroll(x, (strip as HTMLElement).offsetHeight - (pin as HTMLElement).offsetHeight, travel);
			}
			if (Math.abs(top) >= 1) window.scrollTo({ top: window.scrollY + top, behavior: 'instant' });
		};
		let observer: ResizeObserver | null = null;
		let frame = 0;
		let timer: ReturnType<typeof setTimeout> | undefined;
		let done = false;
		const events = ['wheel', 'touchstart', 'keydown', 'pointerdown'] as const;
		const stop = () => {
			done = true;
			cancelAnimationFrame(frame);
			observer?.disconnect();
			clearTimeout(timer);
			for (const name of events) window.removeEventListener(name, stop, true);
		};
		for (const name of events) window.addEventListener(name, stop, { capture: true, passive: true });
		const settle = () => {
			align();
			const view = document.querySelector('.chapter-view');
			if (view && typeof ResizeObserver !== 'undefined') {
				observer = new ResizeObserver(align);
				observer.observe(view);
			}
			timer = setTimeout(stop, SETTLE_MS);
		};
		const until = Date.now() + WAIT_MS;
		const wait = () => {
			if (done) return;
			if (target()) return settle();
			if (Date.now() > until) return stop();
			frame = requestAnimationFrame(wait);
		};
		wait();
		return stop;
	}

	// the creator's dock Reader (BACKLOG 10.49, lib/creator-link.svelte.ts): "show group / slice" – a group of the chain
	// on the page is scrolled to; another chain is opened at the group's `?label=` (or the label of a group above it in its
	// chain; the chapter's first chain needs none), then scrolled. Each request once; a group the saved draft hasn't got:
	// nothing happens.
	let shown = 0;
	$effect(() => {
		const r = creatorLink.request;
		const chapter = data.chapter;
		if (!r || r.seq === shown || !chapter || r.toon !== page.params.toonId || r.chapter !== chapter.number) return;
		shown = r.seq;
		untrack(() => void showSpot(r, scenes, () => creatorLink.request?.seq === r.seq));
	});

	// "continue" (the toon page's start button, BACKLOG 10.69): an arrival with `?resume` opens the chapter at the furthest
	// spot of the current read-through (its checkpoint's group / slice); the parameter leaves the URL. A chapter read to
	// its end, or a checkpoint without a spot (from before), opens at its top as before.
	let resumes = 0;
	async function resume(number: number, groups: WebtoonScene[]) {
		const seq = ++resumes;
		const checkpoint = game.state.progress.find((c) => c.uri === chapterCheckpointUri(page.params.toonId ?? '', number));
		const spot = checkpoint && checkpointPosition(checkpoint) < 1 ? checkpointSpot(checkpoint) : null;
		await tick();
		const url = new URL(location.href);
		url.searchParams.delete('resume');
		try {
			replaceState(url.pathname + url.search + url.hash, page.state);
		} catch {
			// the router not ready yet: the parameter stays, harmless (a reload resumes again)
		}
		if (spot) await showSpot(spot, groups, () => seq === resumes && data.chapter?.number === number);
	}

	/** Scrolls to a group / slice of the chapter, opening its chain first when it is another one; `current` = still wanted */
	async function showSpot(r: ReadingSpotRef, groups: WebtoonScene[], current: () => boolean) {
		if (!groups[r.group]) return;
		const inChain = () => !!chain && r.group >= chain.start && r.group <= chain.end;
		if (!inChain()) {
			const { start } = chainOf(groups, r.group);
			const label = groups.slice(start, r.group + 1).findLast((g) => g.id)?.id ?? null;
			if (!label && start !== 0) return;
			const url = new URL(location.href);
			url.searchParams.delete('resume');
			if (label) url.searchParams.set('label', label);
			else url.searchParams.delete('label');
			await goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
			await tick();
			if (!inChain() || !current()) return;
		}
		const c = chain!;
		arrival?.();
		// the page's first slice: its very top (the header above it too)
		if (r.group === c.start && r.slice <= 0) {
			arrival = null;
			window.scrollTo({ top: 0, behavior: 'instant' });
			return;
		}
		arrival = arriveAt(c.groups[r.group - c.start].offset + Math.max(0, r.slice));
	}

	// reading progress for the toon page's start button: how far into the chapter (all its groups' slices), finished at
	// the last slice of its last group (agents/DESIGN.md "Start button")
	const game = getGameContext();
	let visiting = 0;
	const spot = $derived.by((): ReadingSpot | null => {
		const chapter = data.chapter;
		const c = chain;
		if (!chapter || !c) return null;
		const count = (g: WebtoonScene) => g.slices?.length ?? 0;
		const number = chapter.number;
		// the page = the chain: its slices count from the chain's first group, its end is the chapter's end with the last group
		return {
			offset: scenes.slice(0, c.start).reduce((sum, g) => sum + count(g), 0),
			count: c.count,
			total: scenes.reduce((sum, g) => sum + count(g), 0),
			last: c.end === scenes.length - 1,
			onRead: (position, index) => {
				const fresh = visiting !== number;
				visiting = number;
				// the spot: the chain's group that slice is in (its index in the chapter) and the slice in that group
				const at = c.groups.findLast((g) => g.offset <= index) ?? c.groups[0];
				game.readChapter(number, position, fresh, { group: at.index, slice: Math.max(0, index - at.offset) });
			}
		};
	});

	// what follows this group (the follow-up bar, agents/DESIGN.md "Follow-up bar")
	const membership = getMembershipContext();
	const session = getSessionContext();
	// "Save chapters on this device" (account setting, lib/offline/auto-save.svelte.ts): a chapter the reader may read is
	// saved by itself once its first screen is there
	$effect(() => {
		const chapter = data.chapter;
		const toon = page.params.toonId ?? '';
		if (!chapter || !toon || !savedChapters.supported) return;
		const listed = data.sequence?.find((item) => item.number === chapter.number);
		if (!isReadable(listed ?? chapter) || !(chapter.isPreview || membership.isValid)) return;
		untrack(() =>
			void autoSaveChapter({
				toon,
				number: chapter.number,
				title: chapter.title ?? '',
				label: chapterName(chapter.number),
				toonTitle: data.toon?.title ?? toon,
				locale: getLocale(),
				accessUntil: accessEnd(membership, session)
			})
		);
	});
	const following = $derived(data.chapter
		? followingChapter(data.chapter.number, data.season?.sequence ?? data.sequence ?? [])
		: undefined);
	const nextChapter = $derived(following ? Number(following.number) : undefined);
	let sequence = $state.raw<ReaderSequence | null>(null);
	let revealRetry = $state.raw<(() => void) | null>(null);
	function coreBehind(node: HTMLElement) {
		const chapter = data.chapter;
		if (!chapter) return;
		const lifetime = new AbortController();
		let owned: ReaderSequence | null = null;
		// the slice text boxes' lettering, the core's (#1112): the same Parley layout the Story cells
		// draw; the reader lays its DOM lines to it once the wasm is there
		let lettering: { free: () => void } | null = null;
		let resolveModule!: (module: SequenceModule | null) => void;
		const ready = new Promise<SequenceModule | null>((resolve) => (resolveModule = resolve));
		vn.prepareReveals(ready);
		async function start() {
			if (lifetime.signal.aborted) return;
			revealRetry = null;
			try {
				const mod = await loadSequenceCore();
				if (lifetime.signal.aborted) return;
				const provided = letteringFn(mod);
				lettering = provided;
				provideLettering(provided.fn as Parameters<typeof provideLettering>[0]);
				resolveModule(mod);
			} catch {
				if (!lifetime.signal.aborted) revealRetry = start;
			}
		}
		void firstScreenFor(node).then(() => atIdle(() => void start()));
		void chapterSequence({ number: chapter.number, language: chapter.language, scenes: chapter.scenes, nextChapter }, {
			firstScreen: () => firstScreenFor(node),
			idle: atIdle,
			load: async () => {
				const module = await ready;
				if (!module) throw new Error('Reader page closed');
				return module;
			},
			signal: lifetime.signal
		}).then((built) => {
			if (lifetime.signal.aborted) built?.free();
			else sequence = owned = built;
		});
		return () => {
			lifetime.abort();
			resolveModule(null);
			revealRetry = null;
			owned?.free();
			lettering?.free();
			provideLettering(null);
			sequence = null;
		};
	}
	const cursor = $derived(group?.id ? sequence?.step(group.id) ?? null : null);
	const next = $derived(cursor === null ? null : sequence?.next(cursor) ?? null);
	const step = $derived.by(() => {
		if (!next || !sequence) return null;
		const core = sequence;
		const details = data.sequence?.find((item) => item.number === nextChapter);
		return nextAction(next, (at) => core.label(at), lastGroup?.end?.target, following, details, membership.isValid, showDrafts());
	});
	const preparation = $derived(cursor === null ? null : sequence?.window(cursor, { ahead: 1, behind: 0 }) ?? null);
	const prepared = $derived(new Set(preparation?.prepare.flatMap((at) => {
		const label = sequence?.label(at);
		return label ? [label] : [];
	})));
	setPreparedScenes(() => prepared);
	const audioContext = getCurrentAudioContext();
	function prepareEnd(node: HTMLElement) {
		const plan = preparation;
		if (!plan || !chain) return;
		const mounted = new Set(chain.groups.map(({ group }) => group.id));
		const slices = [...prepared]
			.flatMap((label) => mounted.has(label) ? [] : scenes.find((scene) => scene.id === label)?.slices ?? [])
			.slice(0, 2);
		const chapter = step?.kind === 'chapter' && plan.away === `chapter:${step.chapter}` ? step.chapter : null;
		const toon = page.params.toonId;
		const member = session?.isLoggedIn ? session.me?.user : null;
		if (!slices.length && chapter === null) return;
		return observeChapterEnd(node, () => {
			for (const slice of slices) {
				prepareImage(sliceImage(slice, toon, mediaQuality.level), slice.width, slice.height);
				audioContext?.want(sliceSounds(slice, isSensitive(slice) && hidesSensitive(member)));
			}
			if (chapter !== null) void preloadData(localizeHref(`/${toon}/chapter/${chapter}`)).catch(() => {});
		});
	}
	// "Nochmal": the group (linked groups: from the first one, the page's top) from its start (every script of the page
	// again, the stage cleared – groups above a `?label=` target stay read)
	let replays = $state(0);
	function replay() {
		window.scrollTo({ top: 0 });
		replays++;
	}

	/** YYYY-MM-DD → a date in the reader's language (as written, no time zone shift) */
	function formatRelease(release: string) {
		const date = new Date(`${release}T00:00:00Z`);
		if (Number.isNaN(date.getTime())) return release;
		return new Intl.DateTimeFormat(getLocale(), { dateStyle: 'long', timeZone: 'UTC' }).format(date);
	}

	// the tab title (BACKLOG 10.41): the toon, the chapter's label ("Staffel 2 · Kapitel 1" / "Kapitel 2" / "Prolog"), its title
	const tabTitle = $derived.by(() => {
		const number = data.chapter?.number ?? data.gate?.number ?? Number(page.params.chapterNumber);
		const title = data.chapter?.title || data.gate?.title || data.sequence?.find((item) => item.number === number)?.title || '';
		return [data.toon?.title, `${chapterName(number)}${title ? `: ${title}` : ''}`].filter(Boolean).join(' · ');
	});
</script>

<svelte:head>
	<title>{tabTitle}</title>
</svelte:head>

{#if data.gate || !data.chapter}
	<!-- visibility comes from the season status (the load gates drafts in production and coming-soon chapters); the URL stays valid -->
	<div class="chapter-view chapter-gate" data-testid="chapter-gate">
		{#if data.gate?.reason === 'coming-soon'}
			{@const gate = data.gate}
			{#snippet text()}
				<p class="gate-badge">{m['chapter.coming_soon']()}</p>
				<h1>{chapterName(gate.number)}{gate.title ? `: ${gate.title}` : ''}</h1>
				{#if gate.release}
					<p class="gate-release">{m['chapter.release']({ date: formatRelease(gate.release) })}</p>
				{/if}
			{/snippet}
			<!-- with a key visual: the fullscreen teaser loop, the text on top (owner 2026-10-05) -->
			{#if gate.keyvisual}
				<ChapterTeaser toonId={page.params.toonId ?? ''} keyvisual={gate.keyvisual} children={text} />
			{:else}
				{@render text()}
			{/if}
		{:else}
			<!-- not published yet: in the middle of the screen, with a word of patience (owner 2026-10-18) -->
			<div class="gate-draft" data-testid="chapter-not-public">
				<p>{m['chapter.not_public']()}</p>
				<p>{m['chapter.not_public_patience']()}</p>
			</div>
		{/if}
	</div>
{:else}
{#key `${page.params.toonId}:${data.chapter.number}`}
<MembershipBlocker isPreview={data.chapter.isPreview} saved={savedChapters.readable(page.params.toonId ?? '', data.chapter.number)}>
	<!-- data-highlight: how "Show hints" marks the tap areas (the chapter's highlighter – components/toon/fireflies.ts) -->
	<div class="chapter-view" data-highlight={data.chapter.highlight ?? 'fireflies'} data-sequence={next?.why} use:audio={data.chapter.audio} {@attach trackReading(spot)} {@attach coreBehind}>
		{#if revealRetry}
			<div role="alert" class="reveal-retry"><button onclick={revealRetry}>{m['pwa.retry']()}</button></div>
		{/if}
		<!-- another chain, another group of it (`?label=` – also a jump back into the same chain) or another chapter starts
		     the page from scratch (scripts, stage, the follow-up bar) -->
		{#key `${data.chapter.number}:${chain?.start ?? currentLabel}:${chain?.at ?? ''}:${replays}`}
			{#if chain && lastGroup}
				<VnPage vn={pageVn}>
					<!-- linked groups (owner 2026-10-06): every script starts when its group's first slice is seen, one after
					     another; a lone group's on mount. Groups above the `?label=` target count as read (`done`): no
					     script, no triggers, their text boxes shown -->
					{#each chain.groups as linked (linked.index)}
						<Group
							group={linked.group}
							sliceOffset={linked.offset}
							scope={String(linked.index)}
							deferScript={chain.end > chain.start}
							required={linked.index >= chain.at}
							done={linked.index < chain.at}
						/>
					{/each}
				</VnPage>
				<NextBar
					{step}
					prepare={prepareEnd}
					group={lastGroup}
					count={chain.count}
					toonId={page.params.toonId ?? ''}
					chapter={data.chapter.number}
					season={data.season?.number ?? 1}
					sequence={data.sequence ?? []}
					download={!!seasonMusicDownload(inventory.catalog, seasonMusic(inventory.catalog, data.season, page.params.toonId ?? ''), {
						owned: inventory.entries.map((e) => e.item_id),
						member: membership.isValid
					})}
					onreplay={replay}
				/>
			{:else}
				<p>Group not found for label: {currentLabel}</p>
			{/if}
		{/key}
	</div>
</MembershipBlocker>
{/key}
{/if}

<style>
	.reveal-retry { position: sticky; top: 0; z-index: 20; text-align: center; }
	.chapter-gate {
		padding: 6rem 1rem 2rem;
		text-align: center;
		h1 {
			font-size: 1.25rem;
			margin: 0.5rem 0;
		}
		/* "Coming soon" as a comic stamp (owner 2026-10-06, BACKLOG M.7): the lettering font, a solid ink block, slightly
		   tilted – on the page and over the teaser's picture */
		.gate-badge {
			display: inline-block;
			margin: 0 0 0.5rem;
			padding: 0.125rem 0.625rem 0;
			border: var(--border-width-regular) solid currentColor;
			background: var(--ink);
			color: var(--paper);
			font-family: var(--font-lettering);
			font-size: 1.5rem;
			line-height: 1.25;
			letter-spacing: 0.04em;
			text-transform: uppercase;
			transform: rotate(-3deg);
		}
		.gate-release {
			margin: 0;
		}
		/* grey on the page; over the teaser it stays white on the scrim */
		> .gate-release {
			color: #6b6b6b;
		}
	}
	/* vertically centred in the screen (below the fixed header, which floats over the page) */
	.chapter-gate:has(.gate-draft) {
		display: flex;
		align-items: center;
		justify-content: center;
		box-sizing: border-box;
		min-height: 100dvh;
		padding-top: 2rem;
	}
	.gate-draft p {
		margin: 0;
	}
	.gate-draft p + p {
		margin-top: 0.5rem;
	}
	.chapter-view {
		max-width: 500px;
		margin: 0 auto;
	}
</style>
