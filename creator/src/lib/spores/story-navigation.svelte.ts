import { chapterFlow, groupFlow, toonFlow, universeFlow, toonFlowKeys, type FlowIndex, type FlowOptions } from '@scutoons/content';
import type { Spores } from '@scutoons/api';
import { api, contentIndex, getDraft } from '$lib/api.ts';
import { loadToonFlow, pickText } from '$lib/editor/toon-flow.ts';
import { m } from '$lib/paraglide/messages.js';
import { getLocale } from '$lib/paraglide/runtime.js';
import type { Offer } from './scope.svelte.ts';
import { ROOT_LEVEL, chapterAddress, storyWeave as weaveStory, type StoryGraph, type StoryLevel, type StoryNode } from './story.ts';

const TOON = /^toon:([^/]+)$/;
const SEASON = /^season:([^/]+)\/(\d+)$/;
const CHAPTER = /^chapter:([^/]+)\/(?:(\d+)\/)?(\d+)(?:\/g(\d+))?$/;

const toonLevel = (toon: string, label = toon): Spores.Level => ({ address: `toon:${toon}`, label });
const seasonLevel = (toon: string, number: number): Spores.Level => ({ address: `season:${toon}/${number}`, label: m['creator.season']({ number }) });

function storyWeave(graph: StoryGraph, level: StoryLevel): Spores.Weave {
	return weaveStory(graph, { ...level, problemText: (status) => {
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
	const keys = toonFlowKeys((await contentIndex(toon)).entities.filter((entity) => entity.kind === 'season'));
	const candidates = await Promise.all([...keys].map(async ([entity, key]) => {
		const number = Number(entity.split(':').at(-1));
		const { content } = await getDraft(key);
		const sequence = (content as { sequence?: { type?: string; number?: number }[] } | null)?.sequence;
		const chapters = Array.isArray(sequence)
			? sequence.filter((item) => (item?.type ?? 'chapter') === 'chapter').map((item) => Number(item?.number))
			: [];
		return { number, chapters };
	}));
	const season = candidates.sort((a, b) => a.number - b.number).find((item) => item.chapters.includes(chapter));
	return season ? { season: season.number, nextChapter: season.chapters[season.chapters.indexOf(chapter) + 1] } : {};
}

export function projectStoryChapter(
	toon: string,
	season: number | undefined,
	chapter: number,
	groups: readonly unknown[],
	options: FlowOptions,
	group?: number,
	label = String(chapter)
): Spores.Weave {
	const address = chapterAddress(toon, chapter, season);
	const levels = [ROOT_LEVEL, toonLevel(toon), ...(season === undefined ? [] : [seasonLevel(toon, season)]), { address, label }];
	if (group === undefined) return storyWeave(chapterFlow(groups, options), { context: address, levels, nextChapter: options.nextChapter });

	const context = `${address}/g${group}`;
	const flow = groupFlow(groups, group, options);
	levels.push({ address: context, label: flow.nodes.find((n) => n.group === group && n.kind === 'group')?.name ?? String(group + 1) });
	return storyWeave(flow, { context, levels, nextChapter: options.nextChapter });
}

export function storyOffer(address: string, start: string, local?: (address: string) => Spores.Weave | null): Offer {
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
			return storyWeave(universeFlow(await index, { text: (value) => pickText(value, locale) }), { context: target, levels: [ROOT_LEVEL] });
		}
		const toonMatch = TOON.exec(target);
		const seasonMatch = SEASON.exec(target);
		const chapterMatch = CHAPTER.exec(target);
		const toon = (toonMatch ?? seasonMatch ?? chapterMatch)?.[1];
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
		if (toonMatch) {
			const nodes: StoryNode[] = input.seasons.map(({ number, chapters }) => ({
				id: `s${number}`, kind: 'season', status: 'reachable', season: number, toon, name: seasonLevel(toon, number).label, count: chapters.length
			}));
			for (const chapter of input.chapters.filter((c) => !input.seasons.some((s) => s.chapters.includes(c.number)))) {
				nodes.push({ id: `c${chapter.number}`, kind: 'chapter', status: 'reachable', chapter: chapter.number, toon, name: chapter.title ?? String(chapter.number) });
			}
			return storyWeave({ nodes, edges: [] }, { context: target, levels });
		}
		if (seasonMatch) {
			const number = Number(seasonMatch[2]);
			levels.push(seasonLevel(toon, number));
			return storyWeave(toonFlow(input, { season: number }), { context: target, levels });
		}
		if (!chapterMatch) return null;
		const [, , , number, group] = chapterMatch;
		const chapter = input.chapters.find((c) => c.number === Number(number));
		if (!chapter || (group !== undefined && !chapter.groups[Number(group)])) return null;
		const season = input.seasons.find((s) => s.chapters.includes(chapter.number));
		const nextChapter = season?.chapters[season.chapters.indexOf(chapter.number) + 1];
		return projectStoryChapter(toon, season?.number, chapter.number, chapter.groups,
			{ chapter: chapter.number, toon, facts: input.facts, text: input.text, nextChapter },
			group === undefined ? undefined : Number(group), chapter.title);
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

	if (!local) enter(start);
	return { address, weave: () => loaded ?? local?.(active) ?? null, enter, level: enter };
}
