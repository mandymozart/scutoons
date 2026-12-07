import { isItemPublic, Status, type JumpToTarget } from '@scutoons/content';
import type { Next } from '../sequence-core.ts';

export type NextAction =
	| { kind: 'jump'; target: JumpToTarget; auto: boolean }
	| { kind: 'group'; label: string }
	| { kind: 'chapter'; chapter: number }
	| { kind: 'members'; chapter: number }
	| { kind: 'coming-soon'; chapter: number; release?: string }
	| { kind: 'season-end' };

type ChapterEntry = { number: number | string; status?: string };
type ChapterDetails = { number: number; isPreview?: boolean; release?: string | null };

export function followingChapter<T extends ChapterEntry>(chapter: number, season: readonly T[]): T | undefined {
	const at = season.findIndex((item) => Number(item.number) === chapter);
	return at >= 0 ? season[at + 1] : season.find((item) => Number(item.number) > chapter);
}

/** Present the core's destination using the reader's access and release information. */
export function nextAction(
	next: Next,
	label: (at: number) => string | undefined,
	authoredTarget: JumpToTarget | undefined,
	following: ChapterEntry | undefined,
	details: ChapterDetails | undefined,
	member: boolean,
	includeDrafts: boolean
): NextAction | null {
	if (next.why === 'authored') {
		return authoredTarget ? { kind: 'jump', target: authoredTarget, auto: next.auto } : null;
	}
	if (next.to === 'end') return { kind: 'season-end' };
	if ('step' in next.to) {
		const id = label(next.to.step);
		return id ? { kind: 'group', label: id } : null;
	}
	const chapter = Number(following?.number);
	if (!following || next.to.away !== `chapter:${chapter}`) return null;
	if (following.status === Status.COMING_SOON) {
		return { kind: 'coming-soon', chapter, ...(details?.release ? { release: details.release } : {}) };
	}
	if (!isItemPublic(following, includeDrafts)) return { kind: 'coming-soon', chapter };
	return details?.isPreview || member ? { kind: 'chapter', chapter } : { kind: 'members', chapter };
}
