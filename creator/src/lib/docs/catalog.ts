// The creators' docs (/docs, public): the use cases grouped by phase, one tutorial each. The data is tutorials.ts.

export type Who = 'all' | 'writer' | 'artist' | 'sound' | 'performer' | 'lead';
/** creator = creator.scutoons.com · editor = the deck editor · deck = the native deck */
export type Where = 'creator' | 'editor' | 'deck';
/** 3 = every session · 2 = weekly / per scene · 1 = per project / once */
export type Often = 1 | 2 | 3;

export interface Step {
	text: string;
	/** a short name of the step for lists; falls back to the text */
	label?: string;
}

export interface Fact {
	label: string;
	text: string;
}

/** the page predates the current UI ("baseline") or was checked against it ("current", with `checked`) */
export type Status = 'current' | 'baseline';

export interface Case {
	slug: string;
	title: string;
	summary: string;
	who: Who[];
	where: Where[];
	often: Often;
	status: Status;
	checked?: string;
	/** built only in part: the tutorial says what works today */
	partly?: boolean;
	/** "## Before you begin": what the reader needs first (a list or one paragraph) */
	before?: string[];
	facts?: Fact[];
	/** no steps yet = listed in the index, its tutorial is still to be written */
	steps?: Step[];
	/** "## Done when" (shown as "You are done when"): the observable result */
	doneWhen?: string;
	/** "## If it doesn't work": recovery lines */
	recovery?: string[];
	note?: string;
}

/** a role's start page (creator/src/docs/start/<role>.md): the ordered first path through written tasks */
export interface StartPage {
	role: Who;
	title: string;
	summary: string;
	before: string[];
	/** ordered task slugs (## First 15 minutes) */
	first: string[];
	doneWhen?: string;
	practice?: string;
	/** task slugs (## Next) */
	next: string[];
}

/** a glossary term (creator/src/docs/glossary.md); `anchor` = the term, lowercased and hyphenated */
export interface GlossaryTerm {
	term: string;
	anchor: string;
	text: string;
}

/** words that name a docs area: no task slug may equal one */
export const RESERVED = ['start', 'glossary', 'guide', 'reference', 'api', 'changes', 'de'];

export interface Group {
	key: string;
	title: string;
	intro: string;
	cases: Case[];
}

export const WHO: Record<Who, string> = {
	all: 'Every creator',
	writer: 'Writer',
	artist: 'Artist',
	sound: 'Sound designer',
	performer: 'Performer',
	lead: 'Lead'
};

export const WHERE: Record<Where, string> = {
	creator: 'Creator',
	editor: 'Deck editor',
	deck: 'Deck'
};

export const OFTEN: Record<Often, string> = {
	3: 'Every session',
	2: 'Often',
	1: 'Now and then'
};

export function allCases(groups: Group[]): Case[] {
	return groups.flatMap((g) => g.cases);
}

export function findCase(groups: Group[], slug: string): { group: Group; item: Case } | undefined {
	for (const group of groups) {
		const item = group.cases.find((c) => c.slug === slug);
		if (item) return { group, item };
	}
	return undefined;
}

/** a tutorial is written when it has its steps */
export function written(item: Case): boolean {
	return (item.steps?.length ?? 0) > 0;
}

/** the next written tutorial of the same phase; none after the phase's last */
export function nextCase(groups: Group[], slug: string): Case | undefined {
	const found = findCase(groups, slug);
	if (!found) return undefined;
	const at = found.group.cases.findIndex((c) => c.slug === slug);
	return found.group.cases.slice(at + 1).find(written);
}

/** the written tutorial before this one in the same phase; none before the first */
export function prevCase(groups: Group[], slug: string): Case | undefined {
	const found = findCase(groups, slug);
	if (!found) return undefined;
	const at = found.group.cases.findIndex((c) => c.slug === slug);
	return found.group.cases.slice(0, at).findLast(written);
}
