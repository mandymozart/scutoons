// Every VN event type the validator knows is also in the stored (language-neutral) documents' schema – the schema is
// what the API checks a save against. Two types were missing there once (fx, then giveItem / takeItem: the creator's
// save was refused with "doesn't fit its type"):
//   npm test -w shared/content
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const root = new URL('../', import.meta.url);
// the event vocabulary is the core's now (#1169: the TS validate.ts is deleted)
const validate = readFileSync(new URL('../../../deck/story/src/validate/group.rs', import.meta.url), 'utf8');
const known = [...validate.match(/EVENT_TYPES: \[&str; \d+\] = \[([\s\S]*?)\]/)![1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);

for (const doc of ['chapter-doc']) {
	test(`${doc}.schema.json has every event type`, () => {
		const schema = readFileSync(new URL(`schema/${doc}.schema.json`, root), 'utf8');
		const missing = known.filter((type) => !schema.includes(`"const": "${type}"`));
		assert.deepEqual(missing, [], `missing in ${doc}: ${missing.join(', ')} – add it to VNEventDoc (neutral.ts) and run npm run schema`);
	});
}
