import type { FlowImage, FlowIndex, FlowOptions } from '@scutoons/content';
import { chapterFlow, groupFlow, sliceFlow, toonFlow, universeFlow } from '@scutoons/content/core-getters';
import type { Spores } from '@scutoons/api';
import { goto } from '$app/navigation';
import { toonUrl } from '$lib/utils/cdn.ts';
import { api } from '$lib/api.ts';
import { loadToonFlow, pickText } from '$lib/editor/toon-flow.ts';
import { m } from '$lib/paraglide/messages.js';
import { getLocale } from '$lib/paraglide/runtime.js';
import type { Offer } from './scope.svelte.ts';
import { ROOT_LEVEL, chapterAddress, parseStoryChapter, parseStoryLevel, seasonAddress, storyEditorHref, storyLevelAddress, toonAddress, storyWeave as weaveStory, type StoryGraph, type StoryLevel, type StoryNode } from './story.ts';

const toonLevel = (toon: string, label = toon): Spores.Level => ({ address: toonAddress(toon), label });
const seasonLevel = (toon: string, number: number): Spores.Level => ({ address: seasonAddress(toon, number), label: m['creator.season']({ number }) });

const storyWords: Record<string, () => string> = {
	"enter": m['creator.spores_word_enter'],
	"leads to": m['creator.spores_word_leads_to'],
	"on": m['creator.spores_word_on'],
	"toon": m['creator.spores_word_toon'],
	"chapter": m['creator.spores_word_chapter'],
	"season": m['creator.spores_word_season'],
	"group": m['creator.spores_word_group'],
	"slice": m['creator.spores_word_slice'],
	"trigger": m['creator.spores_word_trigger'],
	"choices": m['creator.spores_word_choices'],
	"step": m['creator.spores_word_step'],
	"jump": m['creator.spores_word_jump'],
	"end": m['creator.spores_word_end'],
	"exit": m['creator.spores_word_exit'],
	"run": m['creator.spores_word_run'],
	"reveal": m['creator.spores_word_reveal'],
	"divert": m['creator.spores_word_divert'],
	"label": m['creator.spores_word_label'],
	"choice": m['creator.spores_word_choice'],
	"random": m['creator.spores_word_random'],
};

function storyPicture(image: FlowImage, toon?: string): string | undefined {
	if (image.kind === 'slice' || image.kind === 'thumbnail') return toonUrl(image.toon ?? toon, image.path) || undefined;
}

function storyWeave(graph: StoryGraph, level: StoryLevel): Spores.Weave {
	return weaveStory(graph, { ...level, picture: level.picture ?? storyPicture, word: (word) => storyWords[word]?.() ?? word, problemText: (status) => {
		switch (status) {
			case 'unreachable': return m['creator.reach_unreachable']();
			case 'never': return m['creator.reach_never']();
			case 'loop': return m['creator.reach_loop']();
			case 'stuck': return m['creator.reach_stuck']();
			default: return status;
		}
	} });
}

export async function findStorySeason(
	toon: string,
	chapter: number
): Promise<{ season?: number; nextChapter?: number }> {
	const index = await api.get<FlowIndex>('/creator/flow-index');
	const candidates = index.toons.find((entry) => entry.id === toon)?.seasons;
	const season = candidates?.find((entry) => entry.chapters.some((item) => item.number === chapter));
	const at = season?.chapters.findIndex((item) => item.number === chapter) ?? -1;
	return season ? { season: season.number, nextChapter: season.chapters[at + 1]?.number } : {};
}

export function projectStoryChapter(
	toon: string,
	season: number | undefined,
	chapter: number,
	groups: readonly unknown[],
	options: FlowOptions,
	group?: number,
	label = String(chapter),
	slice?: number
): Spores.Weave {
	const address = chapterAddress(toon, chapter, season);
	const levels = [ROOT_LEVEL, toonLevel(toon), ...(season === undefined ? [] : [seasonLevel(toon, season)]), { address, label }];
	if (group === undefined) return storyWeave(chapterFlow(groups, options), { context: address, levels, nextChapter: options.nextChapter });

	const context = storyLevelAddress({ kind: 'chapter', toon, season, chapter, group });
	const flow = groupFlow(groups, group, { ...options, sliceCards: true });
	levels.push({ address: context, label: flow.nodes.find((n) => n.group === group && n.kind === 'group')?.name ?? String(group + 1) });
	if (slice === undefined) return storyWeave(flow, { context, levels, nextChapter: options.nextChapter });
	const addressOfSlice = storyLevelAddress({ kind: 'chapter', toon, season, chapter, group, slice });
	levels.push({ address: addressOfSlice, label: String(slice + 1) });
	return storyWeave(sliceFlow(groups, group, slice, options), { context: addressOfSlice, levels, nextChapter: options.nextChapter });
}

export function storyOffer(address: string, start: string, local?: (address: string) => Spores.Weave | null, localGroups?: () => readonly unknown[]): Offer {
	let active = $state(start);
	let loaded = $state.raw<Spores.Weave | null>(null);
	let request = 0;
	let index: Promise<FlowIndex> | undefined;
	const toons = new Map<string, ReturnType<typeof loadToonFlow>>();
	const locale = getLocale();

	async function load(target: string): Promise<Spores.Weave | null> {
		if (target === ROOT_LEVEL.address) {
			index ??= api.get<FlowIndex>('/creator/flow-index').catch((error) => {
				index = undefined;
				throw error;
			});
			const data = await index;
			return storyWeave(universeFlow(data, { text: (value) => pickText(value, locale) }), {
				context: target, levels: [ROOT_LEVEL], picture: (image, toon) => {
					if (image.kind !== 'toon') return storyPicture(image, toon);
					return toonUrl(image.toon, data.toons.find((entry) => entry.id === image.toon)?.avatar) || undefined;
				}
			});
		}
		const level = parseStoryLevel(target);
		const toon = level?.toon;
		if (!toon) return null;

		let pending = toons.get(toon);
		if (!pending) {
			pending = loadToonFlow(toon, locale).catch((error) => {
				toons.delete(toon);
				throw error;
			});
			toons.set(toon, pending);
		}
		const { input } = await pending;
		const levels = [ROOT_LEVEL, toonLevel(toon)];
		if (level.kind === 'toon') {
			const nodes: StoryNode[] = input.seasons.map(({ number, chapters }) => ({
				id: `s${number}`, kind: 'season', status: 'reachable', season: number, toon, name: seasonLevel(toon, number).label, count: chapters.length
			}));
			for (const chapter of input.chapters.filter((c) => !input.seasons.some((s) => s.chapters.includes(c.number)))) {
				nodes.push({ id: `c${chapter.number}`, kind: 'chapter', status: 'reachable', chapter: chapter.number, toon, name: chapter.title ?? String(chapter.number), ...(chapter.thumbnail ? { image: { kind: 'thumbnail', toon, path: chapter.thumbnail, chapter: chapter.number } } : {}) });
			}
			return storyWeave({ nodes, edges: [] }, { context: target, levels });
		}
		if (level.kind === 'season') {
			const number = level.season!;
			levels.push(seasonLevel(toon, number));
			return storyWeave(toonFlow(input, { season: number }), { context: target, levels });
		}
		if (level.kind !== 'chapter') return null;
		const { chapter: number, group, slice } = level;
		const chapter = input.chapters.find((c) => c.number === Number(number));
		if (!chapter || (group !== undefined && !chapter.groups[Number(group)])) return null;
		if (slice !== undefined && !chapter.groups[Number(group)]?.slices?.[Number(slice)]) return null;
		const season = input.seasons.find((s) => s.chapters.includes(chapter.number));
		const nextChapter = season?.chapters[season.chapters.indexOf(chapter.number) + 1];
		return projectStoryChapter(toon, season?.number, chapter.number, chapter.groups,
			{ chapter: chapter.number, toon, facts: input.facts, text: input.text, nextChapter },
			group === undefined ? undefined : Number(group), chapter.title, slice === undefined ? undefined : Number(slice));
	}

	function enter(target: string) {
		const revision = ++request;
		if (local?.(target)) {
			active = target;
			loaded = null;
			return;
		}
		void load(target).then((weave) => {
			if (revision === request && weave) {
				active = target;
				loaded = weave;
			}
		}).catch((error) => {
			if (revision === request) console.warn('Spores story scope:', error);
		});
	}

	async function openEditor(target: string) {
		const location = parseStoryChapter(target);
		let groupId: string | undefined;
		if (location?.group !== undefined) {
			const here = parseStoryChapter(start);
			const groups = here?.toon === location.toon && here.chapter === location.chapter && localGroups
				? localGroups()
				: (await (toons.get(location.toon) ?? loadToonFlow(location.toon, locale))).input.chapters.find((c) => c.number === location.chapter)?.groups;
			groupId = (groups?.[location.group] as { id?: string } | undefined)?.id;
		}
		const href = storyEditorHref(target, groupId);
		if (href) await goto(href, parseStoryLevel(target)?.kind === 'season' ? { state: { seasonFromSpores: true } } : {});
	}

	if (!local) enter(start);
	const inside = async (target: string) => local?.(target) ?? load(target);
	return { address, weave: () => loaded ?? local?.(active) ?? null, inside, enter, level: enter, openEditor: (target) => { void openEditor(target).catch((error) => console.warn('Spores editor:', error)); } };
}
