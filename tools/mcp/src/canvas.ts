// A story slot's canvas in the MCP (#1186, MASTERS.md §7 decision 2): the owner's own AI is the driver – no model is
// called by the app. It reads a slot's canvas (spores, wires, prompts per shot, own values, versions, the pick, what it
// is an instance of) and what a run would get, and writes what a driver writes: own values, a run by hand with its
// result as a new version, the pick, a master taken as an instance, a clone, a weave change. Every rule is deck-spores'
// (`results::story::driver`, through space-web's `story_canvas`); this file only reads the chapter draft, asks the core
// and saves its answer as a NEW draft (append-only, base / 409). The member checks it in the creator (RULES G2).
import type { McpServer } from '@modelcontextprotocol/server';
import * as z from 'zod';
import { createApiClient, createContentApi } from '@scutoons/api';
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
	const content = createContentApi(createApiClient({ baseUrl: config.api, getToken: () => config.token, fetch: options.fetch }));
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
		const note = config.token.startsWith('sct_') ? message : `${message} (agent)`;
		const r = await content.putDraft(key, doc, draft.version.id, note);
		return text({ saved: !r.unchanged, version: r.version.id, status: r.version.status, ...extra, open, publish: 'the member checks the draft in the creator (open) and publishes there' });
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
				"Reads a slot's canvas on the chapter's newest draft: the canvas it names and how it holds it (`use` home = it may change the weave, instance = shared and locked, `label` 'Instance of …' / 'clone of … v<n>'), the document (spores, threads, declared variables, version, clone_of), the output kind (`scene` is made of parts, the shots; a video / still / song is a file), the base, the shots, the use's own values, every prompt's text per shot and why one does not evaluate (`problems`), unresolved wildcards, the versions (each run and take with its result and provenance), the pick and the review mark.",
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
				"What a run by hand of the slot's canvas would get, read only: the producer the event starts, the canvas version and the base version it is made from, every prompt's resolved text (for `shot` only that shot's), for one shot the picked version it takes the rest from and its result, `shots` – every shot with `ready` and the `problems` of its own prompt (a run for one shot needs only that shot's own values, a whole run every shot's) – and `refusals`, the sentences why it would not run (a missing own value, an unknown variable, an unresolved wildcard, one shot on a file output, nothing picked yet). Run it outside the app, then hand the result to run_by_hand.",
			inputSchema: z.object({ ...slot, shot: z.string().optional().describe('one shot of the story scene (default: all shots, in order)'), fire }),
			annotations: read
		},
		guard(async ({ chapter, scene, representation, shot, fire: at }) => {
			const { key, draft, answer } = await ask(chapter, { op: 'inputs', scene, representation, shot, fire: at });
			return text({ chapter: key, version: draft.version.id, ...(answer as object) });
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
				"Writes a run by hand: you ran the slot's canvas outside the app (read_run gave its inputs) and hand its `results` – each a work you made (`work`: its address, e.g. the scene draft `scene:<id>@<n>` or a file, `preview` optional, `rejected` true for one you would not pick) or `failed` with why. They land as ONE new version (for `shot`: that shot only, the rest from the picked version), the canvas's pick spore picks by its rule and the canvas's events fire. Refused with the core's sentences, nothing saved, for every reason read_run names. Saved as a new chapter draft.",
			inputSchema: z.object({
				...slot,
				shot: z.string().optional().describe('one shot of the story scene (default: all shots)'),
				fire,
				results: z.array(z.object({ work: z.string().optional(), preview: z.string().optional(), rejected: z.boolean().optional(), failed: z.string().optional() })).min(1),
				base
			}),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, shot, fire: at, results, base: b }) => save(chapter, b, { op: 'drive', scene, representation, shot, fire: at, takes: takesOf(results) }, `run by hand${shot ? ` for ${shot}` : ''}`))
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
			description: "The slot takes a Library master as its instance: the master's document (read_master; `source` draft by default) lands in the chapter as it is and the slot's ref names it – shared and locked, its own values per use. Refused for a canvas that is no master, or while the chapter holds another version of it. Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, master: z.string().regex(/^generator:[a-z0-9][a-z0-9_.-]*$/), source: z.enum(['draft', 'published']).optional(), base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, master, source, base: at }) => {
			const w = source === 'published' ? await content.getPublished(master) : await content.getDraft(master);
			return save(chapter, at, { op: 'take_master', scene, representation, master: w.content }, `instance of ${master}`);
		})
	);

	server.registerTool(
		'clone_canvas',
		{
			description: "Clones the slot's canvas for the slot (\"Clone it first\"): the weave copied – never the runs, versions or pick – under a new `generator:<id>` named after the slot, its home this slot, with a 'clone of' note; the slot's ref points at it. Then edit_canvas may change it. Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, base: at }) => save(chapter, at, { op: 'clone', scene, representation }, 'canvas cloned for the slot'))
	);

	server.registerTool(
		'edit_canvas',
		{
			description:
				"One change of the slot's canvas weave, checked by the core (sockets, ids; its version bumps): `command` = { op: move | add | remove | connect | cut | reconnect | set_text | declare, … } (deck-spores authoring edit). Only at the canvas's home: an instance is refused with \"Clone it first.\" (clone_canvas). Saved as a new chapter draft.",
			inputSchema: z.object({ ...slot, command: z.object({ op: z.enum(['move', 'add', 'remove', 'connect', 'cut', 'reconnect', 'set_text', 'declare']) }).passthrough(), base }),
			annotations: write
		},
		guard(async ({ chapter, scene, representation, command, base: at }) => save(chapter, at, { op: 'edit', scene, representation, command }, `canvas ${command.op}`))
	);
}
