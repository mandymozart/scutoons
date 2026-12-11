// A story slot's canvas in the MCP (#1186, MASTERS.md §7 decision 2): the owner's own AI is the driver – no model is
// called by the app. It reads a slot's canvas (spores, wires, prompts per shot, own values, versions, the pick, what it
// is an instance of) and what a run would get, and writes what a driver writes: own values, a run by hand with its
// result as a new version, the pick, a master taken as an instance, a copy, a weave change, an instance's overwrites
// and their take-back. Unit 2: a Library master's weave (catalog `generator:<id>`), a master added to or taken out of a
// bundle (`canvas-bundle:<id>`), and a run for one shot of a blocked scene merged into the picked scene version. Every
// rule is deck-spores' (`results::story::driver`, through space-web's `story_canvas`); this file only reads the drafts,
// asks the core and saves its answer as a NEW draft (append-only, base / 409). The member checks and publishes in the
// creator (RULES G2) – never here.
import type { McpServer } from '@modelcontextprotocol/server';
import * as z from 'zod';
import { createApiClient, createContentApi, createScenesApi } from '@scutoons/api';
import { parseEntityKey, type CanvasRequest, type CanvasTake, type CanvasView, type CanvasWritten } from '@scutoons/content';
import type { Config } from './config.ts';
import { apiMessage } from './server.ts';
import { creatorHref, type AppLinks } from './services.ts';

type Result = { content: { type: 'text'; text: string }[]; isError?: boolean };
const text = (value: unknown): Result => ({ content: [{ type: 'text', text: typeof value === 'string' ? value : JSON.stringify(value, null, 1) }] });
const fail = (message: string): Result => ({ ...text(message), isError: true });

/** `chapter:catpope:3` → itself; null: no chapter key (a chapter is one language-neutral document) */
export function chapterKey(given: string): string | null {
	const ref = parseEntityKey(given);
	return ref?.kind === 'chapter' && !ref.locale ? given : null;
}

/** `scene:blocking-25@2` → { id: blocking-25, stamp: 2 }; `scene:blocking-25` → the newest draft; null: no scene */
export function sceneWork(work: string): { id: string; stamp: number | null } | null {
	const m = /^scene:([a-z0-9][a-z0-9_-]{0,63})(?:@(\d+))?$/.exec(work);
	return m ? { id: m[1], stamp: m[2] ? Number(m[2]) : null } : null;
}

const MASTER = /^generator:[a-z0-9][a-z0-9_.-]{0,63}$/;
const BUNDLE = /^canvas-bundle:[a-z0-9][a-z0-9_.-]{0,63}$/;

/** the driver's results as the core takes them: a work it made (a rejected one marked), or why it failed */
export function takesOf(results: { work?: string; preview?: string; rejected?: boolean; failed?: string }[]): CanvasTake[] {
	return results.map((r) => {
		if (r.failed !== undefined) return { failed: r.failed };
		const artifact = { work: r.work ?? '', preview: r.preview ?? null };
		return r.rejected ? { rejected: artifact } : { passed: artifact };
	});
}

const slot = {
	chapter: z.string().describe('the chapter key (`chapter:catpope:3`)'),
	scene: z.string().describe("the story scene's id (`story-25`)"),
	representation: z.string().describe("the slot's path: a representation id (`blocking`), `shots/<shot>/asset` or `<rep>/slices/<i>/image`")
};
const base = z.number().int().optional().describe('the chapter version the change starts from (default: the newest draft; a newer save in between → 409)');
const fire = z.object({ spore: z.string(), port: z.string() }).optional().describe('the event spore outlet it fires (default the "by hand" one: by-hand/events)');

export function registerCanvasTools(server: McpServer, config: Config, options: { write: boolean; links: AppLinks; core: () => Promise<CanvasView>; fetch?: typeof fetch }): void {
	const client = createApiClient({ baseUrl: config.api, getToken: () => config.token, fetch: options.fetch });
	const content = createContentApi(client);
	const scenes = createScenesApi(client);
	const read = { readOnlyHint: true, openWorldHint: false };
	const write = { readOnlyHint: false, destructiveHint: false, idempotentHint: false, openWorldHint: false };
	const guard =
		<A>(fn: (args: A) => Promise<Result>) =>
		async (args: A): Promise<Result> => {
			try {
				return await fn(args);
			} catch (error) {
				return fail(apiMessage(error));
			}
		};
	const keyOf = (given: string) => {
		const key = chapterKey(given);
		if (!key) throw new Error(`"${given}" is no chapter key (chapter:<toon>:<n>)`);
		return key;
	};
	/** the core's answer on the chapter's newest draft */
	const ask = async (given: string, request: CanvasRequest) => {
		const key = keyOf(given);
		const draft = await content.getDraft(key);
		return { key, draft, answer: (await options.core()).ask(draft.content, key, request) };
	};
	/** a write: the core changes the newest draft, its answer is saved as a NEW draft (never a publish) */
	const save = async (given: string, at: number | undefined, request: CanvasRequest, message: string) => {
		const key = keyOf(given);
		const draft = await content.getDraft(key);
		if (at !== undefined && draft.version.id !== at) return fail(`409 conflict: the newest draft of ${key} is version ${draft.version.id}, not ${at} – read it again and redo the change on it.`);
		const { changed, doc, ...extra } = (await options.core()).ask(draft.content, key, request) as CanvasWritten;
		const open = creatorHref(options.links, key);
		if (!changed) return text({ saved: false, unchanged: true, version: draft.version.id, ...extra, open });
		const r = await content.putDraft(key, doc, draft.version.id, signed(message));
		return text({ saved: !r.unchanged, version: r.version.id, status: r.version.status, ...extra, open, publish: 'the member checks the draft in the creator (open) and publishes there' });
	};
	/** a personal token: the API signs the save "(AI: <connection name>)"; a copied session gets "(agent)" */
	const signed = (message: string) => (config.token.startsWith('sct_') ? message : `${message} (agent)`);
	/** a catalog document's write (a master, a bundle): the core changes its newest draft, saved as a NEW draft */
	const saveDoc = async (key: string, at: number | undefined, change: (doc: unknown) => Promise<CanvasWritten>, message: string) => {
		const draft = await content.getDraft(key);
		if (at !== undefined && draft.version.id !== at) return fail(`409 conflict: the newest draft of ${key} is version ${draft.version.id}, not ${at} – read it again and redo the change on it.`);
		const { changed, doc } = await change(draft.content);
		const open = creatorHref(options.links, key);
		if (!changed) return text({ key, saved: false, unchanged: true, version: draft.version.id, open });
		const r = await content.putDraft(key, doc, draft.version.id, signed(message));
		return text({ key, saved: !r.unchanged, version: r.version.id, status: r.version.status, content: doc, open, publish: 'the member checks the draft in the creator and publishes there' });
	};
	/**
	 * A run for one shot of a blocked scene (#1182, MASTERS.md rule 11): the driver's scene for `shot` merged by the core
	 * into the picked version the rest comes from (read_run `rest_result`), saved as a NEW draft of that scene – its work
	 * is the take's. Refused before anything is saved for every reason read_run names.
	 */
	const mergedWork = async (key: string, scene: string, representation: string, shot: string, run: unknown, at?: { spore: string; port: string }) => {
		const draft = await content.getDraft(key);
		const inputs = (await options.core()).ask(draft.content, key, { op: 'inputs', scene, representation, shot, fire: at }) as { refusals: string[]; rest_result?: { work: string } | null };
		if (inputs.refusals.length) throw new Error(inputs.refusals.join(' '));
		const rest = sceneWork(inputs.rest_result?.work ?? '');
		if (!rest) throw new Error(`The picked version's result ${inputs.rest_result?.work ?? '(none)'} is no scene: a scene result merges only into a picked scene.`);
		const picked = rest.stamp !== null ? (await scenes.atStamp(rest.id, rest.stamp)).scene : (await scenes.draft(rest.id)).content;
		const { doc } = (await options.core()).ask(null, key, { op: 'merge_shot', picked, shot, run }) as CanvasWritten;
		const newest = await scenes.draft(rest.id);
		await scenes.save(rest.id, doc, newest.version.id, signed(`run by hand for ${shot} (merged into ${inputs.rest_result?.work})`));
		const stamp = (await scenes.draft(rest.id)).content?.version;
		return typeof stamp === 'number' ? `scene:${rest.id}@${stamp}` : `scene:${rest.id}`;
	};

	server.registerTool(
		'list_canvas_slots',
		{
			description: "The slots of a chapter that hold a canvas (`generator:<id>`): scene, representation path, canvas. Read one with read_canvas.",
			inputSchema: z.object({ chapter: slot.chapter }),
			annotations: read
		},
		guard(async ({ chapter }) => {
			const { key, draft, answer } = await ask(chapter, { op: 'slots' });
			return text({ chapter: key, version: draft.version.id, slots: answer, open: creatorHref(options.links, key) });
		})
	);

	server.registerTool(
		'read_canvas',
		{
			description:
				"Reads a slot's canvas on the chapter's newest draft: the canvas it names and how it holds it (`use` home = it changes the weave itself, instance = it shares its master's: `overwrites` lists what it changed of it – `at`, the spore, its `value`, the master's value it saw (`seen`) and its `mark`: changed (the master moved under it since, `now`) or gone (its spore left the master); `additions` lists the spores and wires it adds over it – the id (`spore` or `thread`), the thing itself (`value`) and its `mark`: clash (the master took that id since, so it is kept but not laid over) or broken (a wire with an end that left the master); `left_out` names the master's spores and wires it did not take with a newer version; take_back gives one back; `label` 'Instance of …' / 'copy of … v<n>'), the document (the master's, without overwrites and additions: spores, threads, declared variables, version, clone_of), the output kind (`scene` is made of parts, the shots; a video / still / song is a file), the base, the shots, the use's own values, every prompt's text per shot and why one does not evaluate (`problems`), unresolved wildcards, the versions (each run and take with its result and provenance), the pick and the review mark.",
			inputSchema: z.object({ chapter: slot.chapter, scene: slot.scene, representation: slot.representation }),
			annotations: read
		},
		guard(async ({ chapter, scene, representation }) => {
			const { key, draft, answer } = await ask(chapter, { op: 'view', scene, representation });
			return text({ chapter: key, version: draft.version.id, ...(answer as object), open: creatorHref(options.links, key) });
		})
	);

	server.registerTool(
		'read_run',
		{
			description:
				"What a run by hand of the slot's canvas would get, read only: the producer the event starts, the canvas version and the base version it is made from, every prompt's resolved text (for `shot` only that shot's), `fed` – each input of the producer and the address that reaches it (a wildcard what it stands for in this slot, a Frame the still it makes: the shot's scene through its camera, `scene:<id>@<n> > shot:<camera>`), for one shot the picked version it takes the rest from and its result, `shots` – every shot with `ready` and the `problems` of its own prompt (a run for one shot needs only that shot's own values, a whole run every shot's) – and `refusals`, the sentences why it would not run (a missing own value, an unknown variable, an unresolved wildcard, one shot on a file output, nothing picked yet). Run it outside the app, then hand the result to run_by_hand.",
			inputSchema: z.object({ ...slot, shot: z.string().optional().describe('one shot of the story scene (default: all shots, in order)'), fire }),
			annotations: read
		},
		guard(async ({ chapter, scene, representation, shot, fire: at }) => {
			const { key, draft, answer } = await ask(chapter, { op: 'inputs', scene, representation, shot, fire: at });
			return text({ chapter: key, version: draft.version.id, ...(answer as object) });
		})
	);

	server.registerTool(
		'read_bundle',
		{
			description: 'Reads a bundle of masters from the Library (`canvas-bundle:<id>`, a catalog document): its name, its masters (`generator:<id>`) and which master a new slot of each kind starts with. `source` draft (default) or published. Change it with bundle_master.',
			inputSchema: z.object({ bundle: z.string().regex(BUNDLE).describe("the bundle's address"), source: z.enum(['draft', 'published']).optional() }),
			annotations: read
		},
		guard(async ({ bundle, source }) => {
			const w = source === 'published' ? await content.getPublished(bundle) : await content.getDraft(bundle);
			return text({ key: bundle, version: w.version.id, status: w.version.status, content: w.content });
		})
	);

	server.registerTool(
		'read_master',
		{
			description: 'Reads a master canvas from the Library (`generator:<id>`, a catalog document): its spores, threads, declared variables, version. `source` draft (default) or published. Take it into a slot with use_master.',
			inputSchema: z.object({ master: z.string().regex(/^generator:[a-z0-9][a-z0-9_.-]*$/).describe('the master\'s address'), source: z.enum(['draft', 'published']).optional() }),
			annotations: read
		},
		guard(async ({ master, source }) => {
			const w = source === 'published' ? await content.getPublished(master) : await content.getDraft(master);
			return text({ key: master, version: w.version.id, status: w.version.status, content: w.content });
		})
	);

	if (!options.write) return;

	server.registerTool(
		'set_own_value',
		{
			description: "Sets one own value on the slot's use (an overwrite on this instance, never a copy of the master): a variable the master declares, for the whole output or one shot (`part`). Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, name: z.string().describe('the declared variable (`extra`)'), part: z.string().optional().describe("a shot's id; default the whole output"), text: z.string(), base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, name, part, text: value, base: at }) => save(chapter, at, { op: 'set_own', scene, representation, name, part, text: value }, `own value {${name}}${part ? ` for ${part}` : ''}`))
	);

	server.registerTool(
		'clear_own_value',
		{
			description: "Takes one own value back on the slot's use (the master's again): the whole variable or one shot's (`part`). Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, name: z.string(), part: z.string().optional(), base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, name, part, base: at }) => save(chapter, at, { op: 'clear_own', scene, representation, name, part }, `own value {${name}} cleared`))
	);

	server.registerTool(
		'run_by_hand',
		{
			description:
				"Writes a run by hand: you ran the slot's canvas outside the app (read_run gave its inputs) and hand its `results` – each a work you made (`work`: its address, e.g. the scene draft `scene:<id>@<n>` or a file, `preview` optional, `rejected` true for one you would not pick) or `failed` with why. For `shot` of a blocked scene you may hand the whole scene document you made as `scene` instead of `work`: the core merges that shot (its camera and the moves onto it) into the picked version the rest comes from, every other shot byte for byte, and saves it as a new draft of that scene, which is the take's work. They land as ONE new version (for `shot`: that shot only, the rest from the picked version), the canvas's pick spore picks by its rule and the canvas's events fire. Refused with the core's sentences, nothing saved, for every reason read_run names. Saved as a new chapter draft.",
			inputSchema: z.object({
				...slot,
				shot: z.string().optional().describe('one shot of the story scene (default: all shots)'),
				fire,
				results: z
					.array(z.object({ work: z.string().optional(), scene: z.record(z.string(), z.unknown()).optional().describe('for `shot`: the scene document of this run (format 2), merged into the picked version'), preview: z.string().optional(), rejected: z.boolean().optional(), failed: z.string().optional() }))
					.min(1),
				base
			}),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, shot, fire: at, results, base: b }) => {
			const key = keyOf(chapter);
			if (results.some((r) => r.scene !== undefined)) {
				if (!shot) return fail('A scene document is merged for one shot: give `shot`, or hand the scene as `work` for a run of all shots.');
				if (b !== undefined && (await content.getDraft(key)).version.id !== b) return fail(`409 conflict: the newest draft of ${key} is not version ${b} – read it again and redo the change on it.`);
				for (const r of results) if (r.scene !== undefined) r.work = await mergedWork(key, scene, representation, shot, r.scene, at);
			}
			return save(chapter, b, { op: 'drive', scene, representation, shot, fire: at, takes: takesOf(results) }, `run by hand${shot ? ` for ${shot}` : ''}`);
		})
	);

	server.registerTool(
		'run_canvas',
		{
			description:
				"Presses an event spore's play on the slot's canvas in the app, as the canvas's play button does (default the \"by hand\" one): a producer the app makes its result with – the built-in Frame, one frame of the shot through its camera in the blocking – lands its result as a new version with no driver and the pick picks by its rule; any other producer leaves the stub's marked version (hand a driver's result with run_by_hand instead). Answers `refusals` (the core's sentences why it did not run, e.g. a shot that is not blocked yet), `picked` and what the slot `shown` now. Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, shot: z.string().optional().describe('one shot of the story scene (default: all shots)'), fire, base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, shot, fire: at, base: b }) => save(chapter, b, { op: 'press', scene, representation, shot, fire: at }, `run${shot ? ` for ${shot}` : ''} in the app`))
	);

	server.registerTool(
		'pick_version',
		{
			description: "Picks a version of the slot by hand (read_canvas `versions`: `run`, and `take` for a run with several). A version without a result is refused. Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, run: z.number().int().min(1), take: z.number().int().min(1).optional(), base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, run, take, base: at }) => save(chapter, at, { op: 'pick', scene, representation, run, take }, `pick result.${run}${take ? `.${take}` : ''}`))
	);

	server.registerTool(
		'use_master',
		{
			description: "The slot takes a Library master as its instance: its ref names the master, shared and locked, its own values per use. `source` published (default): the slot is pinned to the master's newest published version (read_canvas `pin`) and stays on it when the master moves on; on a slot that is this master's instance already, a newer version is reviewed first: without an answer for every change nothing is saved and `review` lists them (`changes`: `at`, `what` added / removed / changed, `label`, the master's value `was` and `now`, `yours` where the slot overwrote it, `fate`; `dropped`: own values the master would no longer read, kept). Show them to the member, then call again with `answers` (one change taken or left) and / or `rest` (take or leave the others): what is left stays as the slot reads it, additions, own values and versions are kept, and the pin moves. `source` draft: the master's unpublished draft, which has no version to pin; refused while the chapter holds another draft of it. Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, master: z.string().regex(/^generator:[a-z0-9][a-z0-9_.-]*$/), source: z.enum(['draft', 'published']).optional(), answers: z.array(z.object({ at: z.array(z.string()).describe('`review.changes[].at`'), take: z.boolean() })).optional(), rest: z.enum(['take', 'leave']).optional().describe('every change without an answer of its own'), base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, master, source, answers, rest, base: at }) => {
			if (source === 'draft') return save(chapter, at, { op: 'take_master', scene, representation, master: (await content.getDraft(master)).content }, `instance of ${master} (draft)`);
			const { placements } = await client.get<{ placements?: Record<string, unknown> }>(`/library/scene-content?placements=${encodeURIComponent(master)}`);
			const placement = placements?.[master];
			if (!placement) return fail(`${master} has no published version to pin: the member publishes it in the creator, or take its draft with source "draft".`);
			return save(chapter, at, { op: 'take_version', scene, representation, placement, answers: { changes: answers ?? [], rest: rest && rest === 'take' } }, `instance of ${master}`);
		})
	);

	server.registerTool(
		'clone_canvas',
		{
			description: "Makes the slot's canvas a copy of its own: the weave copied with the instance's overwrites and additions folded in – never the runs, versions or pick – under a new `generator:<id>` named after the slot, its home this slot, with a 'copy of' note; the slot's ref points at it. edit_canvas makes the copy itself on a weave change; this is for a copy without one. Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, base: at }) => save(chapter, at, { op: 'clone', scene, representation }, 'canvas copied for the slot'))
	);

	server.registerTool(
		'weave_canvas',
		{
			description: "Weaves a new canvas for a slot, as the Library pick's Weave does: the by-hand event, the pick and the output locked to what the slot takes (a blocking slot: a scene), under a new `generator:<id>` named after the slot, its home this slot; the slot's ref points at it (what it held before stays as it was, a canvas as an orphan). Build it with edit_canvas, keep it as a master with new_master. Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, base: at }) => save(chapter, at, { op: 'weave', scene, representation }, 'canvas woven for the slot'))
	);

	/** the universe's bundles (their drafts) and the masters there are */
	const universe = async (without?: string) => {
		const { entities } = await content.contentIndex('');
		const others = await Promise.all(entities.filter((e) => BUNDLE.test(e.key) && e.key !== without).map(async (e) => (await content.getDraft(e.key)).content));
		return { others, masters: entities.filter((e) => MASTER.test(e.key)).map((e) => e.key) };
	};

	server.registerTool(
		'new_bundle',
		{
			description: 'Makes a new bundle of masters (`canvas-bundle:<id>`, the id made from its name) for the universe, empty; fill it with new_master or bundle_master. Names are unique regardless of case. Saved as a new draft – the member publishes it in the creator.',
			inputSchema: z.object({ name: z.string().min(1).describe('what the Library shows ("Cat Pope noir")') }),
			annotations: write
		},
		guard(async ({ name }) => {
			const { others } = await universe();
			const { doc } = (await options.core()).ask(null, 'canvas-bundle', { op: 'new_bundle', name, others }) as CanvasWritten;
			const key = `canvas-bundle:${(doc as { id: string }).id}`;
			const r = await content.putDraft(key, doc, null, signed(`New bundle ${name}`));
			return text({ key, saved: !r.unchanged, version: r.version.id, status: r.version.status, content: doc, open: creatorHref(options.links, key), publish: 'the member checks the draft in the creator and publishes there' });
		})
	);

	server.registerTool(
		'new_master',
		{
			description: "Keeps a slot's canvas as a new master `generator:<id>` named `name` in a bundle (`canvas-bundle:<id>`, not a shipped one), as the canvas tab's New master does: the weave as the slot reads it, overwrites and additions folded in, its home the Library; the slot becomes its first instance (on the master's draft, no pin until the member publishes it – then use_master pins it). Saves three drafts: the master, the bundle, the chapter.",
			inputSchema: z.object({ ...slot, id: z.string().regex(/^[a-z0-9][a-z0-9_.-]{0,63}$/).describe("the master's id (`script-to-scene`)"), name: z.string().min(1), bundle: z.string().regex(BUNDLE), base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, id, name, bundle, base: at }) => {
			const key = keyOf(chapter);
			const draft = await content.getDraft(key);
			if (at !== undefined && draft.version.id !== at) return fail(`409 conflict: the newest draft of ${key} is version ${draft.version.id}, not ${at} – read it again and redo the change on it.`);
			const held = await content.getDraft(bundle);
			const { others, masters } = await universe(bundle);
			const made = (await options.core()).ask(draft.content, key, { op: 'new_master', scene, representation, id, name, bundle: held.content, others, masters }) as CanvasWritten & { master: { id: string }; bundle: unknown };
			const master = await content.putDraft(made.master.id, made.master, null, signed('New master'));
			await content.putDraft(bundle, made.bundle, held.version.id, signed(`${made.master.id} added`));
			const r = await content.putDraft(key, made.doc, draft.version.id, signed(`New master ${made.master.id}`));
			return text({ master: made.master.id, master_version: master.version.id, bundle, version: r.version.id, open: creatorHref(options.links, key), publish: 'the member publishes the master and the bundle in the creator; then use_master pins the slot to it' });
		})
	);

	server.registerTool(
		'edit_canvas',
		{
			description:
				"One change of the slot's canvas, checked by the core (sockets, ids), as the editor takes it: `command` = { op: move | add | remove | connect | cut | reconnect | set_text | declare, … } (deck-spores authoring edit). At the canvas's home it changes the weave (its version bumps). On an instance (MASTERS.md rule 7) a place, a prompt's text or a declared name is the instance's overwrite over its master (read_canvas `overwrites`), an added spore with its wires is its addition (read_canvas `additions`) – both given back with take_back, the master never moves – and a change of the master's own spores or wires makes the canvas a copy for the slot (`copy` names it), overwrites and additions folded in, on which it lands. A command that changes nothing or is refused makes no copy. Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, command: z.object({ op: z.enum(['move', 'add', 'remove', 'connect', 'cut', 'reconnect', 'set_text', 'declare']) }).passthrough(), base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, command, base: at }) => save(chapter, at, { op: 'edit', scene, representation, command }, `canvas ${command.op}`))
	);

	server.registerTool(
		'take_back',
		{
			description: "Gives back what an instance lays over its master (MASTERS.md rule 7): the overwrite at `at` (read_canvas `overwrites[].at`), everything of `spore` (its overwrites; an added spore goes with its wires) or the added wire `thread` (read_canvas `additions[]`); a spore or wire of `left_out` comes back. The slot reads the master's there again. Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, at: z.array(z.string()).optional().describe("one overwrite's place (`overwrites[].at`)"), spore: z.string().optional().describe('every overwrite on this spore, or this added spore with its wires'), thread: z.string().optional().describe('this added wire'), base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, at, spore, thread, base: b }) => {
			if ([at, spore, thread].filter((one) => one !== undefined).length !== 1) return fail('give one of `at`, `spore` or `thread`');
			return save(chapter, b, { op: 'take_back', scene, representation, at, spore, thread }, `take back${spore ? ` ${spore}` : thread ? ` ${thread}` : ''}`);
		})
	);

	server.registerTool(
		'edit_master',
		{
			description:
				"One change of a Library master's weave at its home (`generator:<id>`, a catalog document; read_master), checked by the core like edit_canvas at a slot's home: `command` = { op: move | add | remove | connect | cut | reconnect | set_text | declare, … }; its version bumps. A shipped canvas is read only (change a copy). Instances in chapters keep the version they took. Saved as a new draft of the master – the member publishes it in the creator.",
			inputSchema: z.object({ master: z.string().regex(MASTER).describe("the master's address"), command: z.object({ op: z.enum(['move', 'add', 'remove', 'connect', 'cut', 'reconnect', 'set_text', 'declare']) }).passthrough(), base: z.number().int().optional().describe("the master's draft version the change starts from (a newer save in between → 409)") }),
			annotations: write
		},
		guard(async ({ master, command, base: at }) =>
			saveDoc(master, at, async (doc) => (await options.core()).ask(null, master, { op: 'edit_master', master: doc, command }) as CanvasWritten, `master ${command.op}`)
		)
	);

	server.registerTool(
		'bundle_master',
		{
			description:
				"Adds a master to a bundle of masters (`canvas-bundle:<id>`, a catalog document) or takes it out (`remove`, and out of the starts it was). The core checks the bundle as the catalog stores it: a bundle holds a master once and a master is in one bundle of the universe – a bundle that would hold a master twice is refused – the master must exist, a shipped bundle is read only. Saved as a new draft of the bundle – the member publishes it in the creator.",
			inputSchema: z.object({ bundle: z.string().regex(BUNDLE).describe("the bundle's address"), master: z.string().regex(MASTER), remove: z.boolean().optional().describe('take it out (default: add it)'), base: z.number().int().optional() }),
			annotations: write
		},
		guard(async ({ bundle, master, remove, base: at }) => {
			const { others, masters } = await universe(bundle);
			return saveDoc(bundle, at, async (doc) => (await options.core()).ask(null, bundle, { op: 'bundle_master', bundle: doc, master, add: !remove, others, masters }) as CanvasWritten, `${remove ? 'take' : 'add'} ${master} ${remove ? 'out of' : 'to'} the bundle`);
		})
	);
}
