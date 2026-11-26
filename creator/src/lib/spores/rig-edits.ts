import type { Spores } from '@scutoons/api';
import type { RigDoc } from '@scutoons/rig-designer';
import { rigKey } from '../editor/rig-assign.ts';
import type { RigSession } from '../editor/rig-session.svelte.ts';
import type { getDraft, putDraft } from '../api.ts';
import { cableEdit, type FaceEdit, type SporeOp } from './dispatch.ts';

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
	const edit = cableEdit(weave, operation);
	if (!edit) return;
	const changed = JSON.parse(host.editor.edit(source, context, JSON.stringify(edit))) as { key: string; content: RigDoc } | null;
	if (!changed) return;
	const { session } = host;
	if (changed.key === rigKey(session.subject)) {
		session.change(changed.content);
		const saved = await session.flush();
		if (!saved.ok) throw new Error(saved.message);
		return;
	}
	const [kind, id] = changed.key.split(':');
	const catalog = kind === 'instrument' ? session.lists.instrumentDocs : kind === 'preset' ? session.lists.presetDocs : [];
	const owner = catalog.find((entry) => entry && typeof entry === 'object' && 'id' in entry && entry.id === id);
	if (!owner) throw new Error(host.staleMessage);
	const draft = await host.getDraft(changed.key);
	if (host.currentBundle() !== source || JSON.stringify(owner) !== JSON.stringify(draft.content)) throw new Error(host.staleMessage);
	await host.putDraft(changed.key, changed.content, draft.version.id, 'Spores cable edit');
	await session.reload();
}
