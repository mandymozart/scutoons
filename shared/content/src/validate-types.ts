// validate-types.ts (#1169 flag day): the validator's types – the algorithms they describe are the core's
// (deck-story `validate`, reached through core-getters.ts). `Problem` / `Level` / `StageProblem` mirror the
// wire JSON the `validate_*` getters return; `ValidateContext` / `JumpTargets` are the caller-side context the
// getters take in their plain-data form (`CoreValidateContext`, core-getters.ts).
import type { CollagePreset } from './collage.ts';
import type { Path } from './paths.ts';
import type { ItemRespawn } from './respawn.ts';
import type { ToonFacts } from './flow-types.ts';

export type Level = 'error' | 'warning' | 'info';

export interface Problem {
	level: Level;
	/** file path of the doc, e.g. chapter1.json */
	file: string;
	/** null = every locale / cross-locale */
	locale: string | null;
	path: Path;
	message: string;
	/** a stable code for problems that have one (`expr:<code>` – expressions in texts; the creator translates by it) */
	code?: string;
	/** `expr:*` problems: where in the text (UTF-16 offsets, end exclusive; `line` = a text box's line in a string[]) and
	 *  the analyser's `args` / `suggestion` – the creator jumps to the range and words the message in its language */
	expr?: { start: number; end: number; line?: number; args?: string[]; suggestion?: string };
}

/**
 * A locale text more than this much longer than the source warns (`validate_locales` / `validate_neutral`, the same
 * ratio in the core). Declared for the field's own gauge; the check itself is the core's.
 */
export const LENGTH_WARNING_RATIO = 1.3;

export interface ValidateContext {
	file: string;
	/** chapter audio config (for slice music/sample ids) */
	audio?: any;
	/** character names of the legacy characters.json (when the toon has no cast in the store) */
	characters?: string[];
	/** the season's cast: character id → persona ids (`castIndex` in characters.ts) */
	cast?: Record<string, string[]>;
	/** the registry: character id → persona → { defaultLook, looks: look → moods with a portrait } (`expressionIndex`) */
	expressions?: Record<string, Record<string, { defaultLook: string; looks: Record<string, string[]> }>>;
	/** the mood vocabulary's ids */
	moods?: string[];
	/** the custom collage presets (`colorations`.presets, COLLAGE.md §12): a piece naming none of them nor a code look warns; none = not judged */
	presets?: readonly CollagePreset[];
	/**
	 * chapter files: the status of this chapter in the season of the same locale (the source of its visibility);
	 * null = the season's sequence doesn't have the chapter; undefined = season not known (no check)
	 */
	seasonStatus?: string | null;
	/** the item catalog's ids (a season's `related_items` are checked against them; none = no check) */
	items?: string[];
	/** the world map's place ids (unlockLocation events are checked against them; none = no check) */
	places?: string[];
	/** of those, the places that list this toon in their `toons` (the others show as plain markers here) */
	toonPlaces?: string[];
	/** the world map's region ids (migrate events are checked against them; none = no check) */
	regions?: string[];
	/** the catalog items' variant ids (gives / pickups may name one) */
	itemVariants?: Record<string, string[]>;
	/** the catalog's respawn rules by item id (null = never reappears): placed items' `respawn` is checked against them */
	itemRespawn?: Record<string, ItemRespawn | null>;
	/**
	 * chapter files: what the whole toon says (`toonFacts` over its documents – the creator loads them): which labels
	 * something jumps to, which variables something sets. None: every group counts as reachable by a jump and no
	 * condition is judged (reach.ts)
	 */
	facts?: ToonFacts;
	/** jump targets: what the caller knows about the places a jump can lead to – none: not checked (`checkTargetPlace`) */
	targets?: JumpTargets;
	/**
	 * seasons: the `sequence` of the last PUBLISHED version (the creator loads it): a listed chapter there keeps its
	 * position (`frozenSequenceProblems`, BACKLOG 10.41); none / null = never published (no check)
	 */
	publishedSequence?: readonly { number: number | string; status?: unknown }[] | null;
}

/**
 * The places jumps can lead to, as far as the caller knows them (the creator: the toons, this toon's chapters and the
 * chapters it loaded for the target editor). `undefined` from a function = not known (no check).
 */
export interface JumpTargets {
	/** the toon of the document being checked (a chapter target without `toon` leads here) */
	toon: string;
	/** every toon id */
	toons?: readonly string[];
	/** a toon's chapter numbers */
	chapters?: (toon: string) => readonly number[] | undefined;
	/** a chapter's group ids (its scenes' included) */
	labels?: (toon: string, chapter: number) => readonly string[] | undefined;
}

/** one stage problem of a group: `event` = the event's path relative to the group, `at` = the field the warning is on */
export type StageProblem = { kind: 'speaks' | 'leaves'; id: string; event: Path; at: Path };
