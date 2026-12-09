// poster-order – a bridge command module (#1218). Puts the named children of a frame at the bottom of its stack, in the
// given order (first = lowest); everything else keeps its order above them. { frameId, names: [...] }
// Plugin-sandbox syntax: no `?.`, no object spread.
const frame = await figma.getNodeByIdAsync(args.frameId);
if (!frame || frame.type !== 'FRAME') throw new Error(`no frame "${args.frameId}"`);
let i = 0;
for (const name of args.names) {
	const n = frame.children.find((c) => c.name === name);
	if (n) { frame.insertChild(i, n); i += 1; }
}
return { moved: i, order: frame.children.map((c) => c.name) };
