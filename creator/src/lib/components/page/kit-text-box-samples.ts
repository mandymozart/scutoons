// Sample text boxes of the /kit page's Stage workspace (dev only): every look the model has, nothing sent or kept.
import { DIALOG_TAILS, defaultTail, type Dialog, type DialogTail } from '@scutoons/content';
import { TEXT_PRESETS, applyTextPreset, type TextPresetId } from '../../editor/text-presets.ts';

export type TextBoxGroup = 'preset' | 'variant' | 'shape' | 'frame' | 'tail' | 'font' | 'look' | 'fit' | 'line';

export interface TextBoxRow {
	/** the row's name key: a preset's id, else the kit's own (`kit-text-boxes.svelte` names it) */
	id: string;
	group: TextBoxGroup;
	dialog: Dialog;
	/** the text's language (the canvas' locale: hyphenation, line breaking) */
	lang: string;
}

const RECT = { x: 10, y: 30, width: 80, height: 12 };
const TAIL_BOX = { left: RECT.x, top: RECT.y, width: RECT.width, height: RECT.height };
const BUBBLE: Partial<Dialog> = { variant: 'bubble', frame: true, font: 'mono', align: 'left', valign: 'middle', size: 4 };

const GERMAN = 'Die Donaudampfschifffahrtsgesellschaftskapitänsmütze liegt seit gestern Abend unter der Kirchenbank.';
const KOREAN = '어디 가는 거야? 오늘 밤 대성당 앞에서 기다릴게.';
const MIXED = 'Catpope sagt: „Komm mit!“ – 같이 가자 ♪ 3 Uhr';

/** `words(id)`: a preset's sample words (the creator's own, as "+ Add text" shows them); `say` the other rows' words */
export function textBoxRows(words: (preset: TextPresetId) => string, say: string): TextBoxRow[] {
	const box = (id: string, group: TextBoxGroup, look: Partial<Dialog>, text = say, lang = 'en'): TextBoxRow => ({
		id,
		group,
		dialog: { rect: { ...RECT }, text, ...structuredClone(look) } as Dialog,
		lang
	});
	const presets = TEXT_PRESETS.map((preset): TextBoxRow => {
		const dialog: Record<string, unknown> = { rect: { ...preset.rect }, text: words(preset.id) };
		applyTextPreset(dialog, preset);
		return { id: preset.id, group: 'preset', dialog: dialog as unknown as Dialog, lang: 'en' };
	});
	const fixedTails = DIALOG_TAILS.filter((t): t is Exclude<DialogTail, 'none'> => t !== 'none').map((tail) =>
		box(`tail_${tail.replace('-', '_')}`, 'tail', { ...BUBBLE, tail })
	);
	return [
		...presets,
		box('variant_bubble', 'variant', { variant: 'bubble' }),
		box('variant_caption', 'variant', { variant: 'caption' }),
		box('variant_narration', 'variant', { variant: 'narration' }),
		box('variant_lyrics', 'variant', { variant: 'lyrics' }),
		box('shape_box', 'shape', { ...BUBBLE, shape: 'box', tail: 'none' }),
		box('shape_wobbly', 'shape', { ...BUBBLE, shape: 'wobbly' }),
		box('shape_oval', 'shape', { ...BUBBLE, shape: 'oval', tail: 'none' }),
		box('frame_on', 'frame', { variant: 'bubble', frame: true }),
		box('frame_off', 'frame', { variant: 'narration', frame: false }),
		box('tail_none', 'tail', { ...BUBBLE, tail: 'none' }),
		box('tail_speech', 'tail', { ...BUBBLE, tail: defaultTail('speech', TAIL_BOX) }),
		box('tail_thought', 'tail', { ...BUBBLE, tail: defaultTail('thought', TAIL_BOX) }),
		...fixedTails,
		box('font_lettering', 'font', { variant: 'caption', font: 'lettering' }),
		box('font_mono', 'font', { variant: 'caption', font: 'mono' }),
		box('look_outline', 'look', { variant: 'bubble', font: 'lettering', size: 9, color: '#ffffff', stroke: '#000000', strokeWidth: 0.1 }, 'BAM!'),
		box('look_fill_gradient', 'look', {
			variant: 'bubble',
			font: 'lettering',
			size: 9,
			color: { type: 'linear', angle: 180, stops: [{ at: 0, color: '#ffd400' }, { at: 100, color: '#ff3b6b' }] },
			stroke: '#000000',
			strokeWidth: 0.1
		}, 'WHOOSH'),
		box('look_outline_gradient', 'look', {
			variant: 'bubble',
			font: 'lettering',
			size: 9,
			color: '#ffffff',
			stroke: { type: 'radial', center: { x: 50, y: 50 }, radius: 70, stops: [{ at: 0, color: '#3b6bff' }, { at: 100, color: '#000000' }] },
			strokeWidth: 0.14
		}, 'ZAP'),
		box('look_rotation', 'look', { ...BUBBLE, tail: 'none', rotation: 12 }),
		box('look_scale', 'look', { ...BUBBLE, tail: 'none', scale: 1.3 }),
		box('fit_width', 'fit', { ...BUBBLE, tail: 'none', fit: 'width' }, 'Hey!'),
		box('fit_height', 'fit', { ...BUBBLE, tail: 'none', fit: 'height' }, GERMAN, 'de'),
		box('fit_fixed', 'fit', { ...BUBBLE, tail: 'none', fit: 'fixed' }, GERMAN, 'de'),
		box('line_german', 'line', { ...BUBBLE, tail: 'none', fit: 'height' }, GERMAN, 'de'),
		box('line_korean', 'line', { ...BUBBLE, tail: 'none', fit: 'height' }, KOREAN, 'ko'),
		box('line_mixed', 'line', { ...BUBBLE, tail: 'none', fit: 'height' }, MIXED, 'de')
	];
}
