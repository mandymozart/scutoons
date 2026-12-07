// The creator's tabs, declared once (research/redesign/panels.html): every section is a tab; the presets (which
// panels, their tabs, places, which tab is main) are presets.ts.
import type { TabSpec } from '@scutoons/ui/editor';
import { m } from '$lib/paraglide/messages.js';
import type { WorkspaceKind } from './address.ts';

export * from './presets.ts';

/** the Filmstrip's name where it shows one kind of part */
const FILMSTRIP_NAMES: Partial<Record<string, () => string>> = {
	chapter: () => m['shell.filmstrip_slices']()
};

/** the tabs, named for the workspace `kind` where a tab's name depends on it (the Filmstrip) */
export function tabSpecs(kind?: WorkspaceKind | 'home' | string): TabSpec[] {
	return [
		{
			id: 'filmstrip',
			name: (kind ? FILMSTRIP_NAMES[kind]?.() : undefined) ?? m['shell.panel_filmstrip'](),
			icon: 'film',
			about: m['shell.panel_filmstrip_about']()
		},
		{ id: 'toon', name: m['shell.panel_toon'](), icon: 'book', about: m['shell.panel_toon_about']() },
		{ id: 'tree', name: m['shell.panel_tree'](), icon: 'list', about: m['shell.panel_tree_about']() },
		{ id: 'inspector', name: m['creator.inspector'](), icon: 'sliders', about: m['shell.panel_inspector_about']() },
		{ id: 'sheet', name: m['character.view_sheet'](), icon: 'user', about: m['character.view_sheet_about']() },
		{ id: '3d', name: m['character.view_3d'](), icon: 'box', about: m['character.view_3d_about']() },
		{ id: 'kanon', name: m['creator.kanon'](), icon: 'file-text', about: m['shell.panel_kanon_about']() },
		{ id: 'outline', name: m['shell.panel_outline'](), icon: 'list', about: m['shell.panel_outline_about']() },
		kind === 'scene'
			? { id: 'facts', name: m['shell.panel_scene'](), icon: 'box', about: m['shell.panel_scene_about']() }
			: { id: 'facts', name: m['shell.panel_facts'](), icon: 'info', about: m['shell.panel_facts_about']() },
		{ id: 'expressions', name: m['character.expressions'](), icon: 'smile', about: m['character.expressions_about']() },
		{ id: 'rig', name: m['character.rig'](), icon: 'box', about: m['character.rig_about']() },
		{ id: 'voice', name: m['character.voice'](), icon: 'mic', about: m['character.voice_about']() },
		{ id: 'cast', name: m['character.cast'](), icon: 'users', about: m['character.cast_about']() },
		{ id: 'generations', name: m['character.generations'](), icon: 'zap', about: m['character.generations_about']() },
		{ id: 'weave', name: m['shell.panel_spores'](), icon: 'share-2', about: m['shell.panel_spores_about']() },
		{ id: 'preview', name: m['shell.panel_preview'](), icon: 'smartphone', about: m['shell.panel_preview_about']() },
		{ id: 'log', name: m['shell.panel_log'](), icon: 'list', about: m['shell.panel_log_about'](), aliases: ['problems'] },
		{ id: 'info', name: m['shell.panel_info'](), icon: 'info', about: m['shell.panel_info_about']() },
		{ id: 'history', name: m['shell.history_menu'](), icon: 'clock', about: m['shell.history_about']() },
		{ id: 'library', name: m['shell.library'](), icon: 'grid', about: m['shell.library_about']() },
		{ id: 'settings', name: m['shell.settings'](), icon: 'settings', about: m['shell.settings_about']() }
	];
}
