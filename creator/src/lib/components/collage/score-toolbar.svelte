<script lang="ts">
	import { StageToolbar, itemCell, type StageToolGroup } from '@scutoons/ui/editor';
	import type { CharacterRegistry, CollagePiece, MoodVocabulary } from '@scutoons/content';
	import { pieceLabel } from '$lib/editor/collage-words.ts';
	import type { Screen } from '$lib/editor/screens.ts';
	import { shell } from '$lib/shell/shell.svelte.ts';
	import { ITEM_VIEW } from '$lib/shell/stage.ts';
	import { m } from '$lib/paraglide/messages.js';

	/**
	 * The collage stage's tools on the stage toolbar (T2), at the top centre of the cell the score shows through.
	 * **Screen**: the phone / desktop preview, the same `shown.screen` the bar switched. **Pieces**: the piece selection –
	 * the same selection the list's rows and the overlay's boxes drive (the stage turns to the piece's page). All of it is
	 * view state – nothing here edits the document.
	 */
	let {
		screen,
		pieces,
		selected,
		registry = null,
		moods = null,
		onscreen,
		onselect
	}: {
		screen: Screen;
		pieces: CollagePiece[];
		selected: string | null;
		registry?: CharacterRegistry | null;
		moods?: MoodVocabulary | null;
		onscreen: (screen: Screen) => void;
		onselect: (id: string) => void;
	} = $props();

	let winW = $state(1440);
	let winH = $state(900);
	const cell = $derived(shell.floats && shell.full !== ITEM_VIEW ? itemCell(shell.floats.stage, { x: 0, y: 0, w: winW, h: winH }, (v) => shell.available.has(v) && v !== shell.full) : null);

	const groups = $derived.by((): StageToolGroup[] => {
		const out: StageToolGroup[] = [
			{
				id: 'screen',
				label: m['creator.strip_preview_screen'](),
				kind: 'radio',
				testid: 'tools-screen',
				tools: [
					{ id: 'phone', icon: 'smartphone', name: m['creator.strip_preview_phone'](), on: screen === 'phone', run: () => onscreen('phone'), testid: 'stage-phone' },
					{ id: 'desktop', icon: 'monitor', name: m['creator.strip_preview_desktop'](), on: screen === 'desktop', run: () => onscreen('desktop'), testid: 'stage-desktop' }
				]
			}
		];
		// keyed by place, not id: two pieces may share an id (the list keys its rows the same way)
		if (pieces.length)
			out.push({
				id: 'pieces',
				label: m['creator.collage_tool_pieces'](),
				kind: 'radio',
				icon: 'shapes',
				testid: 'tools-pieces',
				tools: pieces.map((p, i) => ({
					id: `piece-${i}`,
					icon: 'shapes',
					name: pieceLabel(p, registry, moods),
					on: selected !== null && p.id === selected,
					run: () => onselect(p.id),
					testid: `tool-piece-${i}`
				}))
			});
		return out;
	});
</script>

<svelte:window bind:innerWidth={winW} bind:innerHeight={winH} />

<StageToolbar label={m['creator.collage_tool_tools']()} {groups} {cell} />
