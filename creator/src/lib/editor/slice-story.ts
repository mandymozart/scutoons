import { webtoonSpots } from '@scutoons/content';
import { sliceOfShot } from '@scutoons/content/storyboard';
import { deckLink } from '@scutoons/api';

/** Old group / slice / shot URLs open their authored scene in Story, or the chapter for a stale target. */
export function sliceStoryLink(toon: string, chapter: number, search: string, data: any): string | null {
	const params = new URLSearchParams(search);
	if (!['group', 'slice', 'shot'].some((key) => params.has(key)) && !['group', 'slice'].includes(params.get('section') ?? '')) return null;
	const spots = webtoonSpots<any>(data);
	const group = params.get('group');
	let index = spots.findIndex((spot, i) => String(spot.scene?.id || i + 1) === group);
	if (index < 0 && group && /^\d+$/.test(group)) index = Number(group) - 1;
	const shot = params.get('shot');
	if (shot) index = sliceOfShot({ groups: spots.map((spot) => spot.scene) }, shot)?.group ?? -1;
	const id = data?.scenes?.[spots[index]?.story]?.id;
	return deckLink('story', `chapter:${toon}:${chapter}${id ? `.${id}` : ''}`);
}
