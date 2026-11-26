import type { Spores } from '@scutoons/api';
import type { FlowEdge, FlowNode } from '@scutoons/content';

type Weave = Spores.Weave;
type Spore = Spores.Spore;
type Thread = Spores.Thread;
export type StoryNode = Omit<FlowNode, 'kind'> & { kind: FlowNode['kind'] | 'season' };
export type StoryGraph = { nodes: readonly StoryNode[]; edges: readonly FlowEdge[] };

/** what a level adds: its address (the weave's context) and the breadcrumb, root first */
export interface StoryLevel {
	context: string;
	levels: Spores.Level[];
	nextChapter?: number;
	problemText?: (status: StoryNode['status']) => string;
}

const CONTAINERS = new Set(['group', 'slice', 'chapter', 'season', 'toon']);
const RULES = new Set(['choices', 'trigger', 'step']);

function family(n: StoryNode): Spores.Family {
	if (CONTAINERS.has(n.kind)) return 'container';
	if (RULES.has(n.kind)) return 'rule';
	return 'action';
}

/** a way's signal: what takes the reader to another place is a scene, everything else happens on the way – an event */
function signal(e: FlowEdge, to: StoryNode | undefined): Spores.Signal {
	if (e.kind === 'jump' || e.kind === 'end' || to?.kind === 'exit') return 'scene';
	return 'event';
}

/** the words a way shows: a choice's text, else its kind where it says more than "on" */
function words(e: FlowEdge): string | undefined {
	if (e.label) return e.label;
	return e.kind === 'then' || e.kind === 'continues' || e.kind === 'follow' || e.kind === 'order' ? undefined : e.kind;
}

export const ROOT_LEVEL: Spores.Level = { address: 'network', label: 'SCUTOONS' };
export const chapterAddress = (toon: string, chapter: number, season?: number) =>
	`chapter:${toon}/${season === undefined ? chapter : `${season}/${chapter}`}`;

function toonAt(at: StoryLevel): string | undefined {
	return at.levels.find((level) => level.address.startsWith('toon:'))?.address.slice(5);
}

function inside(n: StoryNode, at: StoryLevel): string | undefined {
	const toon = n.toon ?? toonAt(at);
	if (n.kind === 'toon' && toon) return `toon:${toon}`;
	if (n.kind === 'season' && toon && n.season !== undefined) return `season:${toon}/${n.season}`;
	if (n.kind === 'chapter' && toon && n.chapter !== undefined) return chapterAddress(toon, n.chapter, n.season);
	const chapter = at.levels.find((level) => level.address.startsWith('chapter:') && !/\/g\d+$/.test(level.address));
	if (n.kind === 'group' && chapter && n.group !== undefined) return `${chapter.address}/g${n.group}`;
}

function farOf(n: StoryNode, at: StoryLevel): string {
	const target = n.target;
	const toon = target?.toon ?? toonAt(at);
	if (n.next && toon && at.nextChapter !== undefined) return chapterAddress(toon, at.nextChapter);
	if (!target) return inside(n, at) ?? n.id;
	if (target.type === 'chapter' && toon && Number.isInteger(Number(target.value))) {
		return chapterAddress(toon, Number(target.value), n.season);
	}
	return `${target.type}:${target.toon ? `${target.toon}/` : ''}${target.value}`;
}

/** a box's detail line: its kind and, where it has one, its count or status */
function detail(n: StoryNode): string {
	const parts: string[] = [n.kind];
	if (n.count !== undefined) parts.push(String(n.count));
	if (n.status && n.status !== 'reachable') parts.push(String(n.status));
	return parts.join(' · ');
}

/** Project the story's existing graph into the widget's weave. */
export function storyWeave(flow: StoryGraph, at: StoryLevel): Weave {
	const byId = new Map(flow.nodes.map((node) => [node.id, node]));
	const ports = new Map<string, Spores.Port[]>();
	const threads: Thread[] = [];
	const stubs: Spores.Stub[] = [];
	const isOutside = (node: StoryNode) => node.kind === 'exit' || (node.stub && node.kind === 'group');
	const end = (node: StoryNode, dir: Spores.Direction, type: Spores.Signal): Spores.End => {
		const id = dir === 'in' ? `in:${type}` : type;
		const list = ports.get(node.id) ?? [];
		if (!list.some((port) => port.id === id)) {
			list.push({ id, signal: type, dir, label: dir === 'in' ? 'enter' : type === 'scene' ? 'leads to' : 'on', ...(dir === 'in' ? { many: true } : {}) });
			ports.set(node.id, list);
		}
		return { spore: node.id, port: id };
	};

	for (const e of flow.edges) {
		const from = byId.get(e.from);
		const to = byId.get(e.to);
		if (!from || !to) continue;
		const type = signal(e, to);
		const label = words(e);
		const fromOutside = isOutside(from);
		const toOutside = isOutside(to);
		if (fromOutside && toOutside) continue;
		if (fromOutside || toOutside) {
			const outside = fromOutside ? from : to;
			const side = fromOutside ? 'in' : 'out';
			const local = end(fromOutside ? to : from, side, type);
			const far = farOf(outside, at);
			stubs.push({ thread: e.id, side, signal: type, local, far, label: outside.name ?? far, crosses: outside.kind === 'exit' ? 'navigation' : 'same' });
		} else {
			threads.push({
				id: e.id, from: end(from, 'out', type), to: end(to, 'in', type), signal: type,
				...(label ? { label } : {}), ...(e.count && e.count > 1 ? { count: e.count } : {})
			});
		}
	}

	const local = flow.nodes.filter((node) => !isOutside(node));
	const spores: Spore[] = local.map((node) => {
		const target = inside(node, at);
		const enter = target === at.context ? undefined : target;
		const pins = (ports.get(node.id) ?? []).sort((a, b) => a.dir.localeCompare(b.dir));
		return {
			id: node.id, kind: node.kind, family: family(node), label: node.name ?? node.kind,
			detail: detail(node), address: enter ?? `${at.context}/${node.id}`, driver: 'reader',
			ports: pins, ...(enter ? { enter } : {})
		};
	});
	const problems: Spores.Problem[] = local.filter((node) => ['never', 'stuck', 'loop', 'unreachable'].includes(node.status))
		.map((node) => ({ at: node.id, severity: node.status === 'stuck' ? 'error' : 'warning', text: at.problemText?.(node.status) ?? node.status }));
	return { scope: 'story', context: at.context, levels: at.levels, spores, threads, stubs, problems };
}
