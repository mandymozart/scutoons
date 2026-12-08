import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { deckTarget } from '@scutoons/live-core/wasm-path';

const modules = new Map([
	['--relay', 'relay_web'],
	['--spores', 'spores_web'],
	['--sequence', 'sequence_web']
]);
const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/** Keep the opt-in Creator sample, the way-B measurement and the deployable modules in separate Cargo and bindgen directories. */
export function wasmBuildPaths(args: string[]) {
	const kitTimeline = args.includes('--kit-timeline');
	const wayB = args.includes('--way-b');
	const selected = wayB ? 'space_web' : kitTimeline ? 'spores_web' : [...modules].find(([flag]) => args.includes(flag))?.[1];
	const crates = selected ? [selected] : ['relay_web', 'space_web', 'spores_web', 'sequence_web'];
	const target = kitTimeline ? join(deckTarget(), 'kit-timeline') : deckTarget();
	const out = here(kitTimeline ? '../wasm/kit/' : wayB ? '../wasm/way-b/' : '../wasm/');
	const apps = kitTimeline || wayB ? [] : ['viewer', 'creator', 'admin'].map((app) => here(`../../../${app}/static/live/`));
	return { crates, target, out, apps, kitTimeline, wayB };
}
