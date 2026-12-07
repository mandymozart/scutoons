import type { Spores } from '@scutoons/api';
import type { RigDoc } from '@scutoons/rig-designer';
import { rigKey } from '../editor/rig-assign.ts';
import type { RigSession } from '../editor/rig-session.svelte.ts';
import type { getDraft, putDraft } from '../api.ts';
import { cableEdit, type FaceEdit, type SporeOp } from './dispatch.ts';
import type { WireOptions } from './view.ts';

export function rigWireOptions(
	editor: { wireOptions(bundle: string, context: string, query: string, locale: string): string } | null,
	source: string | null, context: string, locale: string
): WireOptions | undefined {
	if (!source || !editor) return;
	return (query) => editor.wireOptions(source, context, query, locale);
}

export async function applyRigSporeEdit(
	source: string, context: string, weave: Spores.Weave, operation: SporeOp | FaceEdit,
	host: {
		editor: { edit(bundle: string, context: string, edit: string): string };
		session: Pick<RigSession, 'subject' | 'change' | 'flush' | 'lists' | 'reload'>;
		currentBundle: () => string | null;
		getDraft: typeof getDraft;
		putDraft: typeof putDraft;
		staleMessage: string;
	}
) {
	if (host.currentBundle() !== source) throw new Error(host.staleMessage);
	const edit = cableEdit(weave, operation);
	if (!edit) return;
	const changed = JSON.parse(host.editor.edit(source, context, JSON.stringify(edit))) as { key: string; content: RigDoc } | null;
	if (!changed) return;
	const { session } = host;
	const wireEdit = edit.kind === 'weave' || edit.kind === 'reconnect' || edit.kind === 'cut' || edit.kind === 'add_spore';
	if (changed.key === rigKey(session.subject)) {
		session.change(changed.content);
		const saved = await session.flush();
		if (!saved.ok) throw new Error(saved.message);
		if (!wireEdit) return;
		const after = await host.getDraft(changed.key).catch(() => null);
		if (!after || JSON.stringify(after.content) !== JSON.stringify(changed.content)) return;
		const before = (JSON.parse(source) as { rig: RigDoc }).rig;
		return async () => {
			const current = host.currentBundle();
			if (!current || JSON.stringify((JSON.parse(current) as { rig: RigDoc }).rig) !== JSON.stringify(changed.content)) {
				throw new Error(host.staleMessage);
			}
			const head = await host.getDraft(changed.key);
			if (head.version.id !== after.version.id || host.currentBundle() !== current) throw new Error(host.staleMessage);
			session.change(before);
			const reverted = await session.flush();
			if (!reverted.ok) throw new Error(reverted.message);
		};
	}
	const [kind, id] = changed.key.split(':');
	const catalog = kind === 'instrument' ? session.lists.instrumentDocs : kind === 'preset' ? session.lists.presetDocs : [];
	const owner = catalog.find((entry) => entry && typeof entry === 'object' && 'id' in entry && entry.id === id);
	if (!owner) throw new Error(host.staleMessage);
	const draft = await host.getDraft(changed.key);
	if (host.currentBundle() !== source || JSON.stringify(owner) !== JSON.stringify(draft.content)) throw new Error(host.staleMessage);
	const saved = await host.putDraft(changed.key, changed.content, draft.version.id, 'Spores cable edit');
	await session.reload();
	if (!wireEdit || saved.unchanged) return;
	return async () => {
		const head = await host.getDraft(changed.key);
		if (head.version.id !== saved.version.id) throw new Error(host.staleMessage);
		await host.putDraft(changed.key, draft.content, saved.version.id, 'Undo Spores cable edit');
		await session.reload();
	};
}
