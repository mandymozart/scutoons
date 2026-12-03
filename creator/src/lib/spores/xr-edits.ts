import type { XrFaceResult, XrWireResult } from '@scutoons/xr-engine/network';
import type { ContentDoc } from '../editor/doc.svelte.ts';

/** Both XR host gestures save their accepted operation as a single standalone document edit. */
export function saveXrSporeEdit(doc: ContentDoc, result: XrFaceResult | XrWireResult) {
	if (!result.ok) return;
	doc.edit((file) => {
		file.configuration = result.configuration;
		if ('sporeFaces' in result) {
			if (Object.keys(result.sporeFaces).length) file.sporeFaces = result.sporeFaces;
			else delete file.sporeFaces;
		}
	});
}
