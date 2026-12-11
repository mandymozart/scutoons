// Build the browser deck with Cargo's wasm-web profile and wasm-bindgen-cli 0.2.129.
// --relay, --spores and --sequence select individual modules. --sandbox adds dev scenes to space-web.
// --kit-timeline builds the opt-in Creator sample, --way-b the XR measurement's space-web (no app gets either). The normal build also copies the live-core audio module.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, statSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { buildCommand, wasmPath } from '@scutoons/live-core/wasm-path';
import { wasmBuildPaths } from './wasm-build-paths.ts';

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const deck = here('../../../deck/');
const { crates, target, out, apps, kitTimeline, wayB } = wasmBuildPaths(process.argv.slice(2));
const run = (cmd: string, args: string[], env = process.env) => execFileSync(cmd, args, { stdio: 'inherit', cwd: deck, env });
mkdirSync(out, { recursive: true });
const files: string[] = [];
for (const c of crates) {
	const dev = kitTimeline ? ['--features', 'timeline-sample', '--target-dir', target]
		: wayB ? ['--features', 'way-b'] : c === 'space_web' && process.argv.includes('--sandbox') ? ['--features', 'sandbox'] : [];
	run('cargo', ['build', '--profile', 'wasm-web', '--target', 'wasm32-unknown-unknown', '-p', c.replace('_', '-'), ...dev], c === 'relay_web' ? process.env : { ...process.env, RUSTC_WRAPPER: '' }); // #526: no sccache – it expands web-sys's @argfile past Windows' 32 K command line (GOTCHAS)
	const name = kitTimeline ? 'timeline_sample' : c;
	const rename = kitTimeline ? ['--out-name', name] : [];
	run('wasm-bindgen', ['--target', 'web', '--no-typescript', '--out-dir', out, ...rename, `${target}/wasm32-unknown-unknown/wasm-web/${c}.wasm`]);
	files.push(`${name}.js`, `${name}_bg.wasm`);
}
if (crates.includes('space_web') && !wayB) {
	const live = buildCommand();
	run(live.cmd, live.args, live.env);
	copyFileSync(wasmPath(), `${out}live_core.wasm`);
	files.push('live_core.wasm');
}
for (const dir of apps) {
	mkdirSync(dir, { recursive: true });
	for (const f of files) copyFileSync(`${out}${f}`, `${dir}${f}`);
}
const kb = (n: number) => `${(n / 1024).toFixed(0)} KB`;
for (const f of files) console.log(`${f}: ${kb(statSync(`${out}${f}`).size)} raw, ${kb(gzipSync(readFileSync(`${out}${f}`), { level: 9 }).length)} gzip`);
console.log(`→ ${[out, ...apps].join(' and ')}`);
