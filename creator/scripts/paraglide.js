// Compiles the paraglide messages (src/lib/paraglide) with the same options as the vite plugin, so
// `svelte-check` works without a dev server / build having run first (fresh clone, CI). Locale modules like the dev
// server (vite.config.ts), so a check next to a running dev server doesn't swap in ~200-380 per-message files.
import { readFile } from 'node:fs/promises';
import ts from 'typescript';
import { compile } from '@inlang/paraglide-js';
import options from '../paraglide.config.js';

function checkObjectKeys(node, source) {
	if (ts.isObjectLiteralExpression(node)) {
		const names = new Set();
		for (const property of node.properties) {
			if (!ts.isPropertyAssignment(property) || !ts.isStringLiteral(property.name)) continue;
			const name = property.name.text;
			if (names.has(name)) {
				const { line } = source.getLineAndCharacterOfPosition(property.name.getStart(source));
				throw new Error(`${source.fileName}:${line + 1}: duplicate catalog key ${JSON.stringify(name)}`);
			}
			names.add(name);
		}
	}
	ts.forEachChild(node, (child) => checkObjectKeys(child, source));
}

for (const locale of ['en', 'de']) {
	const name = `messages/${locale}.json`;
	const content = await readFile(new URL(`../${name}`, import.meta.url), 'utf8');
	JSON.parse(content);
	const source = ts.parseJsonText(name, content);
	checkObjectKeys(source, source);
}

await compile({ ...options, outputStructure: 'locale-modules' });
