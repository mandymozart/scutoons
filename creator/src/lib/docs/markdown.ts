// The docs' source is Markdown: a task (creator/src/docs/tutorials/<NN-phase>/<NN-slug>.md, a _group.md per phase) is
// front matter plus "## Before you begin", "## Facts", "## Steps", "## Done when", "## If it doesn't work", "## Note"
// (a file without steps is a listed template); a start page (docs/start/<role>.md) and the glossary (docs/glossary.md)
// parse with the same front matter + "##" sections.
import type { Case, Fact, GlossaryTerm, Group, Often, StartPage, Step, Where, Who } from './catalog.ts';

function split(text: string): { meta: Record<string, string>; body: string } {
	const m = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?([\s\S]*)$/.exec(text);
	if (!m) throw new Error('no front matter');
	const meta: Record<string, string> = {};
	for (const line of m[1].split(/\r?\n/)) {
		const at = line.indexOf(':');
		if (at > 0) meta[line.slice(0, at).trim()] = line.slice(at + 1).trim();
	}
	return { meta, body: m[2].replace(/<!--[\s\S]*?-->/g, '') };
}

function sections(body: string): Record<string, string[]> {
	const out: Record<string, string[]> = {};
	let at = '';
	for (const line of body.split(/\r?\n/)) {
		const head = /^##\s+(.+)$/.exec(line);
		if (head) out[(at = head[1].trim().toLowerCase())] = [];
		else if (at && line.trim()) out[at].push(line.trim());
	}
	return out;
}

const list = (v: string | undefined) =>
	(v ?? '')
		.split(',')
		.map((s) => s.trim())
		.filter(Boolean);

export function parseCase(text: string): Case {
	const { meta, body } = split(text);
	const s = sections(body);
	const steps: Step[] = (s.steps ?? []).flatMap((l) => {
		const m = /^\d+\.\s+(.+)$/.exec(l);
		return m ? [{ text: m[1] }] : [];
	});
	const facts: Fact[] = (s.facts ?? []).flatMap((l) => {
		const m = /^-\s+([^:]+):\s+(.+)$/.exec(l);
		return m ? [{ label: m[1].trim(), text: m[2] }] : [];
	});
	const item: Case = {
		slug: meta.slug,
		title: meta.title,
		summary: meta.summary,
		who: list(meta.who) as Who[],
		where: list(meta.where) as Where[],
		often: Number(meta.often) as Often,
		status: meta.status === 'current' ? 'current' : 'baseline'
	};
	if (meta.checked) item.checked = meta.checked;
	if (meta.partly === 'true') item.partly = true;
	const b = before(s);
	if (b.length) item.before = b;
	if (facts.length) item.facts = facts;
	if (steps.length) item.steps = steps;
	const dw = doneWhen(s);
	if (dw) item.doneWhen = dw;
	const rec = recovery(s);
	if (rec.length) item.recovery = rec;
	if (s.note?.length) item.note = s.note.join(' ');
	return item;
}

/** a section's lines as a "- "-list when every line is one, else the paragraph as one line */
function linesOrParagraph(lines: string[] | undefined): string[] {
	if (!lines?.length) return [];
	return lines.every((l) => l.startsWith('- ')) ? lines.map((l) => l.slice(2)) : [lines.join(' ')];
}

/** "## Before you begin" · "## Done when" · "## If it doesn't work" of a task file */
const before = (s: Record<string, string[]>) => linesOrParagraph(s['before you begin']);
const doneWhen = (s: Record<string, string[]>) => s['done when']?.join(' ') ?? s['you are done when']?.join(' ');
const recovery = (s: Record<string, string[]>) => linesOrParagraph(s["if it doesn't work"]);

/** a role's start page (creator/src/docs/start/<role>.md); first/next hold task slugs, resolved by the pages */
export function parseStart(text: string): StartPage {
	const { meta, body } = split(text);
	const s = sections(body);
	return {
		role: meta.role as Who,
		title: meta.title,
		summary: meta.summary,
		before: linesOrParagraph(s['before you begin']),
		first: (s['first 15 minutes'] ?? []).flatMap((l) => {
			const m = /^\d+\.\s*(\S+)$/.exec(l);
			return m ? [m[1]] : [];
		}),
		doneWhen: doneWhen(s),
		practice: s.practice?.join(' ') || undefined,
		next: (s.next ?? []).flatMap((l) => {
			const m = /^-\s+(\S+)$/.exec(l);
			return m ? [m[1]] : [];
		})
	};
}

const anchor = (term: string) => term.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');

/** the glossary (creator/src/docs/glossary.md): "## <Term>" + one paragraph each; the page anchors are #<anchor> */
export function parseGlossary(text: string): GlossaryTerm[] {
	const body = /^---/.test(text) ? split(text).body : text;
	const out: GlossaryTerm[] = [];
	for (const line of body.split(/\r?\n/)) {
		const head = /^##\s+(.+)$/.exec(line);
		if (head) out.push({ term: head[1].trim(), anchor: anchor(head[1].trim()), text: '' });
		else if (out.length && line.trim()) out[out.length - 1].text += (out[out.length - 1].text ? ' ' : '') + line.trim();
	}
	return out;
}

/** files: path → text, as import.meta.glob gives them; folders and files are ordered by their NN- prefix */
export function parseGroups(files: Record<string, string>): Group[] {
	const byDir = new Map<string, { group?: string; cases: [string, string][] }>();
	for (const [path, text] of Object.entries(files)) {
		const parts = path.replace(/\\/g, '/').split('/');
		const dir = parts[parts.length - 2];
		const name = parts[parts.length - 1];
		const entry = byDir.get(dir) ?? { cases: [] };
		if (name === '_group.md') entry.group = text;
		else entry.cases.push([name, text]);
		byDir.set(dir, entry);
	}
	return [...byDir.entries()]
		.sort(([a], [b]) => a.localeCompare(b))
		.map(([dir, entry]) => {
			if (!entry.group) throw new Error(`${dir}: no _group.md`);
			const { meta, body } = split(entry.group);
			return {
				key: meta.key,
				title: meta.title,
				intro: body.trim(),
				cases: entry.cases.sort(([a], [b]) => a.localeCompare(b)).map(([, text]) => parseCase(text))
			};
		});
}
