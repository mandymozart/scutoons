import type { Spores } from '@scutoons/api';
import { GEN_SPORES, type OutputFormat } from '../editor/spores.ts';
import { ROOT_LEVEL } from './story.ts';

export const GENERATE_LEVEL = 'generator:canvas';

export function generateWeave(labels: { title: string; name: (kind: string) => string; format: (format: OutputFormat) => string }): Spores.Weave {
	const spores: Spores.Spore[] = GEN_SPORES.map((kind) => ({
		id: kind.id,
		kind: 'generator',
		family: 'free',
		label: labels.name(kind.id),
		address: `generator:${kind.id}`,
		driver: 'server',
		ports: [
			...kind.inputs.map((id): Spores.Port => ({ id, label: id, signal: 'asset', dir: 'in' })),
			{ id: 'out', label: labels.format(kind.output), signal: 'asset', dir: 'out' }
		]
	}));
	return { scope: 'creator', context: GENERATE_LEVEL, levels: [ROOT_LEVEL, { address: GENERATE_LEVEL, label: labels.title }], spores, threads: [], stubs: [], problems: [] };
}
