// The creators' use cases and their tutorials (/docs), read from creator/src/docs/tutorials/<phase>/*.md at build time.
// The roles' start pages (docs/start/<role>.md) and the glossary (docs/glossary.md) are read the same way.
import { parseGroups, parseGlossary, parseStart } from './markdown.ts';

const files = import.meta.glob('../../docs/tutorials/*/*.md', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

export const GROUPS = parseGroups(files);

const startFiles = import.meta.glob('../../docs/start/*.md', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

/** role → its start page; only roles with a file have /docs/start/<role>/ */
export const STARTS = Object.fromEntries(
	Object.entries(startFiles).map(([path, text]) => {
		const page = parseStart(text);
		return [page.role, page];
	})
);

const glossaryFiles = import.meta.glob('../../docs/glossary.md', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

export const GLOSSARY = parseGlossary(Object.values(glossaryFiles)[0] ?? '');
