import { fileURLToPath } from 'node:url';
import { validateNeutral, type ValidateContext } from '../shared/content/src/index.ts';
import type { NeutralLanguages } from '../shared/content/src/neutral.ts';

export function context(ctx: any): ValidateContext {
	// The core boundary takes the vectors' plain data as is.
	return { ...ctx };
}
export function expected(kind: string, doc: any, languages: NeutralLanguages, ctx: any) {
	// Live adapter result for comparison against the frozen vectors, not regeneration.
	return validateNeutral(kind, doc, languages, context(ctx));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
	throw new Error('frozen oracle: vectors were generated from the TS twins pre-flag-day; regeneration would compare the core to itself. If regeneration is truly needed, restore the TS implementation first.');
}
