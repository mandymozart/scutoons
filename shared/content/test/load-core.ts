// load-core.ts (#1169 flag day): every test that touches the story algorithms (validation, flow, reach, variables,
// expressions, the VN helpers) runs them through the installed wasm core – no TS fallback exists anymore. Import
// this module first (`import './load-core.ts';`): its top-level await installs the space-web getters before the
// importing test file's code runs.
import { readFileSync } from 'node:fs';
import { loadContentCore } from '../../live-deck/src/content-core.ts';

await loadContentCore({
	glue: new URL('../../live-deck/wasm/space_web.js', import.meta.url).href,
	bytes: readFileSync(new URL('../../live-deck/wasm/space_web_bg.wasm', import.meta.url))
});
