// poster-layers – a bridge command module (#1218). Places one picture layer into a frame, at a place and size given
// in the frame's own coordinates: { frameId, name, x, y, w, h, image (base64 PNG), locked?, replaces?, above? }. A layer of the same
// name in the frame is replaced in its place in the stack, so a re-run updates and never climbs over what the owner
// put on top since. `replaces` names an older layer whose place the new one takes (a layer split into parts);
// `above` puts a new layer right over the named one. Otherwise a new layer is appended: call back to front.
// Plugin-sandbox syntax: no `?.`, no object spread.
const frame = await figma.getNodeByIdAsync(args.frameId);
if (!frame || frame.type !== 'FRAME') throw new Error(`no frame "${args.frameId}"`);
// `replaces` names an older layer whose place the new one takes (a layer split into parts); `above` puts a new
// layer right over the named one.
const old = frame.children.find((n) => n.name === args.name) || frame.children.find((n) => n.name === args.replaces);
const under = old ? null : frame.children.find((n) => n.name === args.above);
const at = old ? frame.children.indexOf(old) : under ? frame.children.indexOf(under) + 1 : -1;
if (old) old.remove();
const r = figma.createRectangle();
r.name = args.name;
if (at >= 0) frame.insertChild(at, r); else frame.appendChild(r);
r.x = args.x; r.y = args.y;
r.resize(args.w, args.h);
r.fills = [{ type: 'IMAGE', scaleMode: 'FILL', imageHash: figma.createImage(figma.base64Decode(args.image)).hash }];
if (args.locked) r.locked = true;
return { id: r.id, name: r.name, children: frame.children.length };
