// flow-types.ts (#1169 flag day): the story flow's types and the variable rules' – the algorithms are the core's
// (deck-story `flow` / `reach`, reached through core-getters.ts). These interfaces mirror the wire JSON the
// `flow_*` / `reach_*` getters return; `Set`s appear only in caller-side options and decoded facts.
import type { JumpToTarget, RendererParams } from './content.ts';
import type { Renderer } from './enums.ts';
import type { RepeatMode } from './recurrence.ts';
import type { Path } from './paths.ts';

// ── reach.ts ─────────────────────────────────────────────────────────────────────────────────────────────────

export type Reach = 'reachable' | 'conditional' | 'unreachable';

/**
 * what the whole toon tells about a chapter (`toonFacts` over every document of the toon the caller has) – and, since
 * story variables are ONE save game for every toon (owner 2026-10-06, DATA.md "The save game"), what the OTHER toons do
 * with variables (`elsewhere`, from the server's flow index)
 */
export interface ToonFacts {
	/** the toon the facts are about: names as written there resolve to storage keys (variables.ts); none: keys = names */
	toon?: string;
	/**
	 * variables something sets (setVariable, a choice's set / add, a picked-up item's id, an askText's answer) – in this
	 * toon or in any other (`global.x` set in toptoy is the one catpope reads) – as storage keys (`catpope/x`, `x`)
	 */
	variables: ReadonlySet<string>;
	/** variables OTHER toons read (a test, an expression, a text's `{…}`), as storage keys: set here, read there = used */
	reads?: ReadonlySet<string>;
	/** group labels a jump target, an end, a random list or a map place refers to (entry points `?label=`) */
	labels: ReadonlySet<string>;
}

/** what `toonFacts` needs besides the documents */
export interface ToonFactsOptions {
	/**
	 * the toon the documents belong to: a chapter target naming another toon (`target.toon`) is no entry here. None: every
	 * target that names a toon counts as another toon's
	 */
	toon?: string;
	/** labels of this toon that OTHER toons' jumps lead to (`incomingJumps` over the server's flow index) */
	incoming?: Iterable<string>;
	/** story variables other toons set / read (`variablesElsewhere` over the server's flow index) */
	elsewhere?: { sets?: Iterable<string>; reads?: Iterable<string> };
}

export interface ChapterReach {
	/** per group */
	groups: Reach[];
	/** per group, per slice */
	slices: Reach[][];
	/** per group, per event of its script */
	events: Reach[][];
	/** events whose `if` can never be true (paths from the chapter: groups.g.events.i, …slices.s.events.j, …items.x.events.j) */
	neverTrue: Path[];
	/** diverts / questions caught in a loop with no way out (no end, no jump) */
	loops: Path[];
	/**
	 * slice trigger runs and item taps that run once for good (`repeat.mode` once – the save game checks them off): the
	 * path of the run's first event (…slices.s.events.j, …slices.s.items.x.events.0)
	 */
	once: Path[];
	/**
	 * questions where the reader may get stuck (stuck.ts `stuckPoints`: every choice conditional) – the showChoices'
	 * path; validation refuses them, the Flow graph marks them "may get stuck"
	 */
	stuck: Path[];
}

// ── flow.ts ──────────────────────────────────────────────────────────────────────────────────────────────────

/**
 * a node's state: the reach of its item, or a condition that can never be true / a loop with no way out at it / a
 * question where the reader may get stuck (stuck.ts: every choice conditional – the save refuses it)
 */
export type FlowStatus = Reach | 'never' | 'loop' | 'stuck';

export type FlowNodeKind =
	/** a group of the chapter (a scene in place of its ref) */
	| 'group'
	/** a named point of a script (`label` event) */
	| 'label'
	/** a question: the choices before a `showChoices` */
	| 'choices'
	/** a `divert` event (to a named point of the same script) */
	| 'divert'
	/** a `jumpTo` event */
	| 'jump'
	/** a slice's trigger run (click / hover / scroll) or a placed item's tap that branches (a divert, a jump, a question) */
	| 'trigger'
	/** a place outside the chapter (`target`), or the next chapter (`next`) */
	| 'exit'
	/** group / slice level: plain events in a row (messages, joins / leaves, variables, text boxes) */
	| 'run'
	/** group / slice level: one plain event that runs only if its test holds */
	| 'step'
	/** slice level: the slice */
	| 'slice'
	/** season / toon level: a chapter */
	| 'chapter'
	/** SCUTOONS level: a toon */
	| 'toon';

/**
 * A box's picture as data (the creator resolves it to a small image URL – never a big one): paths relative to the toon's
 * folder like the documents store them (`s1/c2/…`, `../catpope/…`); `toon` none = the flow's own toon.
 */
export type FlowImage =
	/** a slice's image, already its low variant (1x) */
	| { kind: 'slice'; path: string; toon?: string; group?: number; slice: number }
	/** a chapter's thumbnail (the toon / season level reads it from the chapter's document) */
	| { kind: 'thumbnail'; path: string; toon?: string; chapter: number }
	/**
	 * a chapter elsewhere (another chapter / toon, the next chapter): its thumbnail, or with `label` the first slice of
	 * the group that label names (where the jump lands) – the creator looks both up (the server's flow index)
	 */
	| { kind: 'chapter'; chapter: number; toon?: string; label?: string }
	/** a toon's avatar (its entry's `avatar`) */
	| { kind: 'toon'; toon: string }
	/** a catalog item's image (an item tap) */
	| { kind: 'item'; item: string };

/** a character's face as the script names it: the registry id (legacy ids resolved) and the persona / look / mood when given */
export interface FlowFace {
	character: string;
	/** none = the regular persona */
	persona?: string;
	look?: string;
	mood?: string;
}

/**
 * how a group's slices read (FEATURES 10.100 §8): one under the other; side by side in the pinned strip (a horizontal
 * group); or side by side in the endless band (a horizontal group with `endless`) – `groupLayout` / `rendererOf`
 */
export type FlowLayout = 'vertical' | 'strip' | 'endless';

export interface FlowNode {
	id: string;
	kind: FlowNodeKind;
	status: FlowStatus;
	/** the group the node belongs to (exits: none) */
	group?: number;
	/** where it lives in the chapter (groups.g, …events.i, …slices.s.events.j, …slices.s.items.x.events.j): what to open */
	path?: (string | number)[];
	/** group: its id (or the caller's `name`); label / divert: the point's name; chapter / toon: its title */
	name?: string;
	/** group: slice count; choices: the number of choices; chapter: its groups; toon: its chapters */
	count?: number;
	/** group: slices that can't be reached (indices) while the group itself can */
	deadSlices?: number[];
	/** group: it has a script */
	script?: boolean;
	/** trigger: `intersect` / `click` / `hover` / `item` */
	trigger?: string;
	/** trigger: how often it runs when not every time (`once` = once for good: at most once per reader) */
	repeat?: Exclude<RepeatMode, 'every'>;
	/** trigger / slice: the slice index */
	slice?: number;
	/** jump / exit: where to */
	target?: JumpToTarget;
	/** exit: the next chapter (the follow-up bar after the last chain) */
	next?: boolean;
	/** group / slice level: drawn for context only (another group, a point of the group's script) */
	stub?: boolean;
	/** run / step: the events it stands for (first, last index in their list) */
	events?: [number, number];
	/** run / step: messages shown */
	messages?: number;
	/** run / step: who speaks / joins / leaves (character id, `id·persona` for a persona other than regular) */
	speakers?: string[];
	joins?: string[];
	leaves?: string[];
	/** run / step: variables set */
	sets?: string[];
	/** run / step: catalog items given (`cucumber`, `cucumber ×2` – BACKLOG 10.38) */
	gives?: string[];
	/** run / step: map places unlocked (unlockLocation) */
	unlocks?: string[];
	/** run / step: catalog items taken (`cucumber ×5`) */
	takes?: string[];
	/** run / step: text boxes revealed */
	boxes?: string[];
	/** run / step: the first message (as `text` shows it) */
	first?: string;
	/** step: its event type and the test it runs under */
	event?: string;
	condition?: string;
	/** step (askText): where the answer goes – the story variable, or `reader.name` */
	asks?: string;
	/** chapter: its number; chapter / exit: the season it belongs to */
	chapter?: number;
	season?: number;
	/** chapter: its status in the season (draft / coming-soon / published); toon: the toon's status */
	state?: string;
	/** chapter: groups nothing reaches */
	dead?: number;
	/** toon: its id */
	toon?: string;
	/** toon: its seasons' numbers */
	seasons?: number[];
	/** its picture: a group's first slice, a slice, a jump's / exit's landing place, a chapter's thumbnail, a toon's avatar, an item */
	image?: FlowImage;
	/** a small second picture: the target toon's avatar when a jump leads into another toon */
	badge?: FlowImage;
	/**
	 * the faces to show, in order of appearance: a group – everyone acting in its script (joins, speakers, askText); a
	 * run / step – its speakers; a question – who asks it (the last speaker before it)
	 */
	faces?: FlowFace[];
	/** group: how its slices read */
	layout?: FlowLayout;
	/** group: an entry point – a jump, an end or a random list from outside leads to its label (`?label=`) */
	entry?: boolean;
	/** trigger (an item tap): the catalog item */
	item?: string;
}

export type FlowEdgeKind =
	/** a linked group flows straight on (same page) */
	| 'continues'
	/** the follow-up bar leads to the next group */
	| 'follow'
	/** on through the script (or past a point) */
	| 'then'
	/** a choice of a question */
	| 'choice'
	| 'divert'
	| 'jump'
	/** one of a random list (`anyOf`) */
	| 'random'
	/** the group's authored end (`Group.end`) */
	| 'end'
	/** a slice trigger / item tap of the group */
	| 'trigger'
	/** slice level: a script event reveals one of the slice's text boxes */
	| 'reveal'
	/** season / toon level: the next chapter of the season (the follow-up bar) */
	| 'order';

export interface FlowEdge {
	id: string;
	from: string;
	to: string;
	kind: FlowEdgeKind;
	/** a choice's text */
	label?: string;
	/** on after a test that failed (`else`), a question whose choices may all be hidden (`none`), an end that goes at once (`auto`) */
	branch?: 'else' | 'none' | 'auto';
	/** the test on the way ("coins >= 3") */
	condition?: string;
	/** the test can never pass (its variable is set nowhere in the toon) */
	never?: boolean;
	/** the status of the node it leaves from (an edge out of something unreachable is dead too) */
	status: FlowStatus;
	/** season / toon / SCUTOONS: how many ways it stands for (more than one: merged) */
	count?: number;
}

export interface ChapterFlow {
	nodes: FlowNode[];
	edges: FlowEdge[];
	reach: ChapterReach;
}

export interface FlowOptions {
	/** Give each slice a card in the group weave so it can be entered. */
	sliceCards?: boolean;
	/** the chapter's number: a jump to this chapter leads to its groups instead of an exit */
	chapter?: number;
	/** the chapter's toon: a chapter target naming another toon (`target.toon`) is an exit; none = any toon-named one is */
	toon?: string;
	/** the toon's facts (`toonFacts`), passed to `chapterReach` */
	facts?: ToonFacts;
	/** the reach the caller computed already (same groups and facts) – else computed here */
	reach?: ChapterReach;
	/** a group's name (default its id, else "#n") */
	name?: (group: any, index: number) => string;
	/** a text (a choice's label: a string or a locale map) as shown – default the string or the map's first text */
	text?: (value: unknown) => string;
	/** the chapter the follow-up bar leads to after the last group (the season's next one): the next-chapter exit's picture */
	nextChapter?: number;
}

export interface FlowChapter {
	number: number;
	/** its groups with each scene in place of its ref */
	groups: readonly any[];
	/** its status in its season (source language): draft / coming-soon / published */
	status?: string;
	title?: string;
	/** its thumbnail (`Chapter.thumbnail`, relative to the toon's folder) */
	thumbnail?: string;
}
/** a season and its chapters in reading order (`sequence`) */
export interface FlowSeason {
	number: number;
	chapters: number[];
}
export interface ToonFlowInput {
	toon: string;
	chapters: readonly FlowChapter[];
	seasons: readonly FlowSeason[];
	/** the toon's facts (`toonFacts` over its documents + the map) */
	facts?: ToonFacts;
	/** chapters of this toon other toons jump into (`incomingJumps` over the server's flow index): entries */
	incoming?: readonly number[];
	/** a text (a choice's label) as shown */
	text?: (value: unknown) => string;
}

/** a way out of a chapter: another chapter / season / toon … (`target`) or the next chapter of the season (`next`) */
export interface ChapterExit {
	target?: JumpToTarget;
	next?: boolean;
	kind: FlowEdgeKind;
	/** the choice's text (a choice that jumps) */
	label?: string;
	/** how sure the way is: reachable, only through a condition, or not at all */
	status: Reach;
}

export interface ToonChapterReach {
	/** reachable in the toon: the season order or a jump leads there (or the reader opens it from the overview) */
	reach: Reach;
	/** groups of the chapter nothing reaches (`chapterReach`) */
	dead: number;
	flow: ChapterFlow;
	exits: ChapterExit[];
}

// ── SCUTOONS level (the server's flow index) ─────────────────────────────────────────────────────────────────

/** one way somewhere, as the server's flow index lists it (`GET /api/creator/flow-index`) */
export interface FlowIndexEdge {
	source: { toon: string; chapter: number; group?: string | null };
	target: JumpToTarget;
	kind: 'jump' | 'choice' | 'end';
	label?: string;
}
export interface FlowIndexToon {
	id: string;
	title?: unknown;
	status?: string;
	seasons: { number: number; chapters: { number: number; status?: unknown }[] }[];
	/** its avatar (the toon entry's `avatar`, relative to the toon's folder) */
	avatar?: string | null;
	/**
	 * per chapter number: its thumbnail and, per group label, the low variant of the group's first slice (where a jump to
	 * that label lands) – the Flow's pictures of places in other chapters / toons (`chapterPictures`)
	 */
	chapters?: Record<string, ChapterPictures>;
}
/** a chapter's pictures as the flow index lists them (paths relative to the toon's folder) */
export interface ChapterPictures {
	thumbnail?: string;
	/** group label → its first slice's low variant */
	labels?: Record<string, string>;
	/** the first group's first slice (a jump to the chapter without a label lands there) */
	first?: string;
}

/**
 * one story event a chapter fires, as `GET /api/creator/story-events` lists it (#521; server Domain\Content\FlowIndex::storyEvents).
 * `id` is null when the creator gave the event none: it is listed, a listener can only name it by type and character.
 */
export interface StoryEventEntry {
	id: string | null;
	/** a VNEvent type (server Generated\StoryEventTypes = deck protocol::story_events) */
	type: string;
	/** the characters it names: showMessage's `character`, joinScene / leaveScene's `characters` */
	characters: string[];
	/** the first text of the event, at most 80 characters; null without text */
	excerpt: string | null;
	/** the group's id */
	group: string | null;
	groupIndex: number;
}
/**
 * one question of a chapter's published version, as `GET /api/creator/story-events` lists it (#550; server
 * Domain\Content\FlowIndex::storyEvents): a `showChoices` with the `addChoice`s before it. `event` is the showChoices' id –
 * null when the creator gave it none: listed, a show's vote cannot name it. Every option is listed, also one with an "Only if".
 */
export interface StoryChoiceEntry {
	event: string | null;
	/** the group's id */
	group: string | null;
	/** each option's id (null: none) and its whole label by locale */
	options: { id: string | null; label: Record<string, string> }[];
	/** the chapter version (entity_versions id) the choice was read from */
	version: number;
}
/**
 * the story events every toon's chapters fire (`GET /api/creator/story-events`, #521): per toon and chapter, in document
 * order; per chapter also the questions of its published version (`choices`, #550; none while never published)
 */
export interface StoryEventsIndex {
	status: 'success';
	toons: { id: string; chapters: { number: number; events: StoryEventEntry[]; choices: StoryChoiceEntry[] }[] }[];
}

export interface FlowIndex {
	toons: FlowIndexToon[];
	edges: FlowIndexEdge[];
	/** per toon: its dead things (the same rules as `deadThings`, variables judged across every toon) */
	dead?: Record<string, DeadThings>;
	/** every story variable of SCUTOONS by storage key (`catpope/x`, `x` = global – variables.ts): the toons that set it,
	 *  the toons that read it (one save game for all toons) */
	variables?: Record<string, { set: string[]; read: string[] }>;
	/** place id → the documents whose unlockLocation events unlock it (agents/MAP.md §8.5b) */
	placeUnlocks?: Record<string, string[]>;
}

// ── Dead things ──────────────────────────────────────────────────────────────────────────────────────────────

/** where something dead is: chapter, group (index), its id */
export interface DeadPlace {
	chapter: number;
	group: number;
	id?: string;
}
export interface DeadItem {
	name: string;
	at: DeadPlace[];
}
export interface DeadThings {
	/**
	 * variables something sets (setVariable, a choice's set / add, an askText's answer) that nothing reads – in no toon:
	 * a simple test, an expression condition (`if.expr`) or a text's `{…}` (the expression analyser's names of one part)
	 */
	unread: DeadItem[];
	/** variables tested or shown that nothing sets – in no toon (their tests are never true) */
	unset: DeadItem[];
	/** named points of a group's script nothing diverts to */
	points: DeadItem[];
	/** group labels nothing jumps to (no jump / end / random list / map place, and the follow-up bar doesn't lead there) */
	labels: DeadItem[];
}

// ── variables.ts ─────────────────────────────────────────────────────────────────────────────────────────────

/** the domain prefix of a global variable */
export const GLOBAL_VARIABLES = 'global';

export type VariableDomain = 'toon' | 'global' | 'other';

export interface VariableRef {
	domain: VariableDomain;
	/** the toon the variable belongs to (none for a global one) */
	toon?: string;
	/** the plain name */
	name: string;
	/** the storage key */
	key: string;
}
