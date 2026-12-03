/* Deck Editor Unification (epic #1069) – U10 onward: transformations (#1121, TRANSFORMS.md). Loaded after unification/screens.js, uses its helpers.
   The owner, 2026-12-03: every representation can be made from another one; the only way to make one is a spore canvas; a renderer is a spore
   (the built-in Render, a renderer written as a Rust module, a gen-AI chain), its output picked automatically and versioned on the canvas. */

const TW = 'var(--tool-line)';
/* a spore on the canvas: head (icon, name, a delicate badge), a muted line, setting rows; o.inlet draws the ⚡ inlet on its left edge */
const tTag = (t) => `<span style="margin-left:auto;padding:0 .45rem;height:1.05rem;line-height:1rem;border:1px solid var(--tool-line);border-radius:999px;font-size:var(--editor-label);color:var(--tool-muted)">${t}</span>`;
const tSpore = (x, y, w, name, sub, kind, o = {}) => `<div class="abs" style="left:${x}px;top:${y}px;width:${w}px;border:${o.pick ? '1.5px solid var(--tool-text)' : `1px solid color-mix(in srgb,var(--sig-${kind}) 55%,transparent)`};border-radius:.54rem;background:var(--tool-panel);font-size:var(--editor-small);z-index:3;${o.dim ? 'opacity:.45;' : ''}">
  <div style="display:flex;align-items:center;gap:.4rem;height:2rem;padding:0 .6rem;border-radius:.5rem .5rem 0 0;background:color-mix(in srgb,var(--sig-${kind}) 9%,transparent);border-bottom:1px solid color-mix(in srgb,var(--sig-${kind}) 22%,transparent);white-space:nowrap">${o.icon ? ics(o.icon, .9) : ''}<span style="overflow:hidden;text-overflow:ellipsis">${name}</span>${o.tag ? tTag(o.tag) : ''}</div>
  ${sub ? `<div class="muted" style="padding:.3rem .6rem ${o.rows ? '.1rem' : '.4rem'};white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${sub}</div>` : ''}
  ${o.rows ? `<div style="padding:.1rem .6rem .45rem">${o.rows.map(([k, v]) => `<div style="display:flex;gap:.5rem;line-height:1.45;font-size:var(--editor-label)"><span class="muted" style="width:4.6rem;flex:none">${k}</span><span style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${v}</span></div>`).join('')}</div>` : ''}
  ${o.body || ''}
  ${o.inlet !== undefined ? `<span class="abs" style="left:-11px;top:6px;width:20px;height:20px;border-radius:50%;border:1px solid ${o.inlet ? 'var(--sig-event)' : 'var(--tool-line)'};background:var(--tool-ground);display:grid;place-items:center;color:${o.inlet ? 'var(--sig-event)' : 'var(--tool-muted)'}">${ics('zap', .62)}</span>` : ''}</div>`;
/* wires: [x1, y1, x2, y2, kind, dashed] */
const tWires = (list) => `<svg class="abs" style="left:0;top:0;width:1600px;height:951px;pointer-events:none;z-index:2" viewBox="0 0 1600 951">${list.map(([x1, y1, x2, y2, k = 'picture', d]) => `<path d="M${x1} ${y1} C ${x1 + 60} ${y1}, ${x2 - 60} ${y2}, ${x2} ${y2}" fill="none" stroke="var(--sig-${k})" stroke-width="1.6" opacity=".85" ${d ? 'stroke-dasharray="5 4"' : ''}/><rect x="${x1 - 3.5}" y="${y1 - 3.5}" width="7" height="7" fill="var(--sig-${k})"/><rect x="${x2 - 3.5}" y="${y2 - 3.5}" width="7" height="7" fill="var(--sig-${k})"/>`).join('')}</svg>`;
/* the canvas: the stage under the bar, dotted, the spores on it */
const tStage = (body) => `<div class="abs" style="left:0;top:50px;width:1600px;height:901px;${dotsGround(45)}">${body}</div>`;
const tVidFace = `repeating-linear-gradient(90deg,color-mix(in srgb,var(--sig-picture) 34%,var(--tool-ground)) 0 22px,color-mix(in srgb,var(--sig-picture) 20%,var(--tool-ground)) 22px 24px)`;
/* the output's versions, sitting on the canvas: [label, sub, picked] */
const tVersions = (x, y, title, list, o = {}) => `<div class="abs" style="left:${x}px;top:${y}px;z-index:3"><div class="label" style="margin-bottom:.35rem">${title}</div><div style="display:flex;gap:.45rem">${list.map(([v, sub, pick]) => `<div style="width:${o.w || 78}px"><div style="height:46px;box-sizing:border-box;border:${pick ? '2px solid var(--tool-text)' : '1px solid var(--tool-line)'};border-radius:.4rem;background:${o.face || tVidFace};${pick ? '' : 'opacity:.7;'}"></div><div style="font-size:var(--editor-label);margin-top:.2rem;white-space:nowrap">${v}${pick ? ' <span class="muted">picked</span>' : ''}</div><div class="muted" style="font-size:var(--editor-label);white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${sub}</div></div>`).join('')}</div></div>`;
const tPanel = (x, y, w, h, head, body) => `<div class="fp" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px">${head}<div class="bd" style="font-size:var(--editor-small)">${body}</div></div>`;
const tInspHead = (on = 'Inspector') => dkHead('sliders', { tabs: ['Inspector', 'Spores', 'Log'].map(t => `<span class="tab ${t === on ? 'on' : ''}">${t}</span>`).join('') });
const tRow = (k, v, o = {}) => `<div style="display:flex;gap:.6rem;align-items:center;min-height:1.75rem;${o.warn ? 'color:var(--tool-warn);' : ''}"><span class="muted" style="width:5.4rem;flex:none">${k}</span><span style="flex:1;min-width:0">${v}</span></div>`;
const tBtn = (t, o = {}) => `<span class="kb ${o.primary ? 'primary' : o.pressed ? 'pressed' : 'framed'}" style="height:1.75rem;border-radius:.9rem;font-size:var(--editor-small)">${o.icon ? ic(o.icon) : ''}${t}</span>`;
/* the canvas tab in the bar: the story scene's video slot, its canvas */
const tBar = (name) => uBar({ tabs: [['node', name], ['film', 'Chapter 3'], ['user', 'catpope']] });
/* the video lane in the Story timeline: a clip made on a canvas, or the slot's empty stretch with Upload and Library */
const tClip = (t0, t1, y, h, text, o = {}) => `<div class="abs" style="left:${UX + t0 * UK}px;top:${y}px;width:${(t1 - t0) * UK - 3}px;height:${h}px;box-sizing:border-box;border:${o.pick ? '2px solid var(--tool-text)' : '1px solid var(--tool-line)'};border-radius:.3rem;overflow:hidden;background:${tVidFace};font-size:var(--editor-label);line-height:${h - 3}px;padding:0 .4rem;white-space:nowrap;text-shadow:var(--tool-halo)">${text}</div>${o.mark ? uMark(t0 + .4, y + 4) : ''}`;
const tGap = (t0, t1, y, h, o = {}) => `<div class="abs" style="left:${UX + t0 * UK}px;top:${y}px;width:${(t1 - t0) * UK - 3}px;height:${h}px;box-sizing:border-box;border:1px dashed var(--tool-line);border-radius:.3rem;display:flex;align-items:center;gap:.3rem;padding:0 .3rem;font-size:var(--editor-label)">${o.buttons === false ? '' : `${qi('upload', { muted: true, title: 'Upload' })}${qi('book', { muted: !o.pressed, pressed: o.pressed, title: 'Library' })}`}${o.text ? `<span class="muted" style="display:flex;align-items:center;gap:.3rem;white-space:nowrap;overflow:hidden">${o.text}</span>` : ''}</div>`;
/* the Story timeline under a canvas or a scene: ruler, scenes, shots dimmed, the video lane (y 758), the song */
const tTimeline = (video, o = {}) => `${uTimeline(o)}<div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">${uRuler(650)}${uScenesLane()}${uShotsDim(694, 52)}${uLane(752, o.rows2 ? 50 : 26, 'Video', { line: false })}${video}${uSongLane()}${uHead(24.6, 652, 900)}</div>`;

/* ── U10: the logic ── */
const tRep = (x, y, kind, name, o = {}) => uBox(x, y, 210, o.h || 70, kind, name, { c: o.c, pick: o.pick, body: o.body });
/* a canvas on an arrow: the canvas's name, its renderer or chain, what it is made from */
const tCanvasChip = (x, y, name, what, on) => `<div class="abs" style="left:${x}px;top:${y}px;z-index:6;padding:.25rem .65rem .3rem;border:1px solid var(--tool-text);border-radius:.9rem;background:var(--tool-panel);font-size:var(--editor-small);white-space:nowrap;text-shadow:var(--tool-halo)"><div style="display:flex;align-items:center;gap:.35rem">${ics('node', .8)}${name}</div><div class="muted" style="font-size:var(--editor-label)">${what}</div><div class="muted" style="font-size:var(--editor-label)">based on: ${on}</div></div>`;
add('U', 'U10', 'The logic: every representation can be made from another one, on a spore canvas', 'your words of 2026-12-03: "whatever content there is the rendering step to video or a transformation process from any type of source story scene can become also a 3d scene for the rows or slices" and "i see it like in blender, the eve renderer or a spore canvas or another one that is written with a module in rust … that renderer can just be a spore itself in the canvas"; TRANSFORMS.md',
  ['a story scene in the middle, its representations around it: script, sketch, still, a scene (here the blocking, the canon, with its three looks), the video, the webtoon scene\'s slices, and a deck scene for a show\'s rows. Blocking, previs and detail are looks of a scene, not representations of their own',
   'every arrow is a spore canvas, and nothing else makes a representation. The chip names the canvas, what weaves it, and what it is based on with the version it was made from',
   'a renderer is a spore. The built-in Render (3D to video, shipped because we need it), a renderer written as a Rust module (own prepasses, later a real-time generator), or a gen-AI chain sit on the same place in a canvas, as Blender lets a scene pick its render engine',
   'the default canvas: the source, Render, the output. Its output is picked automatically and versioned; the versions sit on the canvas as a generator\'s runs and takes do',
   'the direction is free: a video becomes a scene for a show\'s row (U15), a scene becomes slices. What is made is an ordinary representation; a storyfront picks it like any other',
   'a scene based on a scene is not a canvas: nothing is made, keys are read through with overwrites (MODEL.md 2.4)'],
  () => uFrame(`
  <div class="abs label" style="left:30px;top:22px">One story scene, its representations, and the canvases between them</div>
  ${uNote(1200, 22, 370, 'a schema, not a screen', { right: true })}
  <div class="abs" style="left:640px;top:376px;width:320px;height:120px;box-sizing:border-box;border:2px solid var(--tool-text);border-radius:60px;display:flex;flex-direction:column;align-items:center;justify-content:center;z-index:5;background:var(--tool-ground)"><div class="label" style="display:flex;align-items:center;gap:.35rem"><span style="width:.5rem;height:.5rem;border-radius:50%;background:var(--sig-scene)"></span>Story scene 25</div><div>Winterliches Bergdorf</div><div class="muted" style="font-size:var(--editor-label);margin-top:.2rem">every arrow is a spore canvas</div></div>
  ${tRep(70, 90, 'Script ' + uSub('text'), 'PLF steigt aus. Es war bitterkalt.')}
  ${tRep(695, 70, 'Sketch ' + uSub('picture'), 'take t1, hand camera')}
  ${tRep(1320, 90, 'Still ' + uSub('picture'), 'noir still v2')}
  ${tRep(70, 400, 'Blocking ' + uSub('a scene'), 'figures, place, cameras', { c: 'var(--sig-scene)', h: 96, body: `<div>${uPill('★ canon', 'var(--tool-warn)')}${uPill('blocking')}${uPill('previs', 'var(--tool-text)')}${uPill('detail')}</div>` })}
  ${tRep(1320, 400, 'Video ' + uSub('a video file'), 'v7, picked automatically', { c: 'var(--sig-picture)', pick: true })}
  ${tRep(70, 730, 'Webtoon scene ' + uSub('slices'), '3 slices, camera close', { c: 'var(--sig-picture)' })}
  ${tRep(695, 790, 'Deck scene ' + uSub('a scene, for the show\'s rows'), 'PLF and the camera, from the video', { c: 'var(--sig-scene)' })}
  ${uArrows([['M175 162 V396'], ['M280 430 C 560 300, 1040 300, 1318 430'], ['M175 498 V726'], ['M1425 162 V396'], ['M907 105 C 1080 105, 1200 120, 1318 122'], ['M1425 472 C 1425 700, 1100 825, 907 825']])}
  ${tCanvasChip(110, 238, 'Blocking from the script', 'a text spore places holders, set, cameras', 'script v2')}
  ${tCanvasChip(712, 262, 'Story 25 render', 'source, Render (built-in), output', 'blocking v4, previs')}
  ${tCanvasChip(110, 590, 'Slices', 'Frame (built-in) through each slice\'s camera', 'blocking v4')}
  ${tCanvasChip(1340, 240, 'Cat Pope walk', 'prompt, reference, image to video', 'still v2')}
  ${tCanvasChip(1010, 50, 'Restyle', 'Frame, then image to image', 'sketch v1')}
  ${tCanvasChip(1180, 640, 'Video to scene', 'pose solve, camera solve, scene', 'video v7')}
  <div class="abs" style="left:1010px;top:866px;width:560px;z-index:5"><div class="label" style="margin-bottom:.45rem">A renderer is a spore: one place, three sorts</div>
    <div style="display:flex;gap:.5rem">${['Render', 'Ink prepass', 'Image to video'].map((n, i) => `<div style="flex:1;border:1px solid color-mix(in srgb,var(--sig-${i === 2 ? 'picture' : 'scene'}) 55%,transparent);border-radius:.54rem;padding:.3rem .55rem;font-size:var(--editor-small);background:var(--tool-panel)"><div style="display:flex;align-items:center;gap:.3rem">${ics(i === 2 ? 'sparkles' : 'node', .8)}${n}</div><div class="muted" style="font-size:var(--editor-label)">${['built-in, 3D to video', 'a Rust module, own prepass', 'a gen-AI chain'][i]}</div></div>`).join('')}</div></div>
  ${mk(1, 46, 86)}${mk(2, 690, 250)}${mk(3, 980, 846)}${mk(4, 1302, 396)}${mk(5, 1160, 636)}${mk(6, 6, 396)}`));

/* ── U11: a slot takes its asset through the Library; Weave sits next to Upload there ── */
const tRenderRows = [['look', 'previs'], ['stretch', '0:19.9 to 0:31.4'], ['cameras', 'the shots\''], ['size', '1280 x 720, 24 fps']];
/* a delicate mark (the kit's Chip): clone, example, the output's format */
const tChip = (t, o = {}) => `<span style="display:inline-block;flex:none;padding:0 .45rem;height:1.05rem;line-height:1rem;border:1px solid ${o.c || 'var(--tool-line)'};border-radius:999px;font-size:var(--editor-label);color:${o.c || 'var(--tool-muted)'};white-space:nowrap;${o.style || ''}">${t}</span>`;
/* a spore canvas's Library tile, a kind of its own: the weave as its picture, the output spore's format in the corner (old spores.html step 9) */
const tCanvasPic = (o = {}) => `<svg style="position:absolute;inset:0;width:100%;height:100%;stroke-width:1.3" viewBox="0 0 120 62" fill="none">${o.chain ? `<rect x="8" y="10" width="24" height="14" rx="3" stroke="var(--sig-address)"/><rect x="8" y="38" width="24" height="14" rx="3" stroke="var(--sig-picture)"/><path d="M32 17 C 40 17, 40 31, 48 31 M32 45 C 40 45, 40 31, 48 31" stroke="var(--sig-picture)"/>` : `<rect x="8" y="24" width="24" height="14" rx="3" stroke="var(--sig-scene)"/><path d="M32 31 H48" stroke="var(--sig-scene)"/>`}<rect x="48" y="24" width="24" height="14" rx="3" stroke="var(--sig-${o.chain ? 'picture' : 'scene'})"/><path d="M72 31 H88" stroke="var(--sig-picture)"/><rect x="88" y="24" width="24" height="14" rx="3" stroke="var(--tool-text)" stroke-width="1.8"/></svg><span style="position:absolute;right:.25rem;bottom:.25rem;display:flex">${tChip(o.out || 'MP4', { style: 'background:var(--tool-ground)' })}</span>${o.mark ? `<span style="position:absolute;left:.25rem;top:.25rem;display:flex">${tChip(o.mark, { c: 'var(--tool-text)', style: 'background:var(--tool-ground)' })}</span>` : ''}`;
const tFilePic = `<span style="position:absolute;inset:0;background:${tVidFace}"></span>`;
/* the Library's asset selection as drawn (lap 2 C12c "Pick for", lap 3 L1 and L3), with Weave next to Upload */
const tLibPick = (x, y, w, h, slot, tiles) => tPanel(x, y, w, h, dkHead('grid', { name: 'Library' }), `
  <div style="display:flex;align-items:center;gap:.45rem;margin:.1rem 0 .5rem">Pick for <span class="kc on">${slot}</span><span style="flex:1"></span><span class="kb plain" style="height:1.75rem" title="Esc">Cancel</span></div>
  <div style="display:flex;gap:.3rem;flex-wrap:wrap;margin-bottom:.5rem">${['This toon', 'This season\'s cast', 'Everything'].map((n, i) => `<span class="kc ${i ? '' : 'on'}">${n}</span>`).join('')}</div>
  <div style="display:flex;gap:.4rem;align-items:center;margin-bottom:.5rem"><span class="fld" style="flex:1">${ic('search')}<span class="ph">Find</span></span>${tBtn('Upload', { icon: 'upload' })}${tBtn('Weave', { icon: 'node' })}</div>
  <div style="display:flex;align-items:center;gap:.35rem;margin-bottom:.6rem"><span class="fld sel quiet" title="Type">Fits a video</span><span class="fld sel quiet" title="Sort">By name</span><span style="flex:1"></span><span class="kib muted" title="As a list">${ic('list')}</span></div>
  <div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:.6rem .55rem">${tiles.map(([n, m, pic, o = {}]) => libTile([n, m, pic, { ...o, pvH: 62 }])).join('')}</div>`);
const tSlotRows = `${tRow('Story scene', '25, Winterliches Bergdorf')}${tRow('From', 'the canon: blocking')}${tRow('Takes', 'a video, MP4')}`;
const tStoryBack = (name, pick = 'Video') => `<div class="abs" style="left:250px;top:50px;width:566px;height:520px;overflow:hidden">${blockView()}</div>${uBar()}${cellName(262, 62, name)}${uReps(0, uRepList(pick))}`;
add('U', 'U11', 'A slot takes its asset through the Library: Upload and Weave side by side, the spore canvases among the assets', 'your words of 2026-12-03: "the add spore canvas from my point of view is added from within the library hierachical the same level as upload select... so can reuse the library asset selection we already got. no need to reinvent the wheel. just add weave next to the upload. select works as is" and "all canvases appear in the library like modules do and rigs etc."; lap 2 C12c (the pick), lap 3 L1 and L3 (a slot takes its content one way); old spores.html step 9 (a canvas\'s tile)',
  ['the video slot of story scene 25, empty: its slot in the Inspector and its stretch on the Video lane carry Upload and Library, nothing else. There is no third button. Library is pressed',
   'the Library\'s asset selection as it is: "Pick for" and the slot, the places, Find, only what fits the slot. Selecting works as it does today',
   'Weave sits next to Upload, on the same level: it makes a new spore canvas for this slot, with the required output spore placed (U11b)',
   'all spore canvases are in the Library, like modules and rigs, among the assets: a tile kind of their own, the weave as the picture and the output spore\'s format in the corner. Only those whose output fits the slot are listed here',
   'the example that ships: "Scene to video", the built-in Render canvas (a scene\'s blocking to a video, its output picked and versioned). A collaborator can open it, run it, and pick it for a slot',
   'picking a canvas that was made earlier gives the slot a clone of it (U11c); picking a file puts the file in'],
  () => uFrame(`
  ${tStoryBack('Video, empty')}
  ${tLibPick(826, 58, 404, 506, 'Story 25, Video', [
    ['Cat Pope walk', 'Spore canvas, in 1 slot', tCanvasPic({ chain: true })],
    ['s1-trailer-loop.mp4', 'Video, 0:12', tFilePic],
    ['Scene to video', 'Spore canvas, Render', tCanvasPic({ mark: 'example' })],
    ['Story 24, video', 'Spore canvas, in 1 slot', tCanvasPic()],
    ['story-24-video-1.mp4', 'Video, 0:19', tFilePic]])}
  ${tPanel(1240, 58, 346, 250, tInspHead(), `<div class="label" style="margin:.1rem 0 .4rem">Video, empty</div>
    <div class="slot" style="height:84px;display:flex;align-items:center;justify-content:center;gap:.4rem">${tBtn('Upload', { icon: 'upload' })}${tBtn('Library', { icon: 'book', pressed: true })}</div>
    ${tSlotRows}`)}
  ${tTimeline(tGap(19.9, 56.7, 756, 20, { pressed: true }))}
  ${uStatus('Chapter 3, scene 25, video: pick for the slot')}
  ${mk(1, 1218, 110)}${mk(2, 804, 96)}${mk(3, 1196, 132)}${mk(4, 804, 250)}${mk(5, 1206, 298)}${mk(6, 804, 350)}`));

/* ── U11b: Weave made the slot's canvas ── */
add('U', 'U11b', 'Weave: a new spore canvas for the slot, the required output spore placed; here the default render canvas', 'your words of 2026-12-03: "behind the button is not the upload button, but a spore canvas is created" and "a built in default that renders a 3d into a video … a single output that gets selected automatically and versioned"; AI-HOOKS §0 (the required output spore); U11 (Weave, next to Upload in the Library\'s selection)',
  ['Weave was pressed in the Library\'s selection (U11): the slot holds its new canvas as its stand-in, and the picked version shows in the slot',
   'the canvas is named after the slot and opens as a tab of its own in the bar, on the Story workspace\'s stage; it is in the Library from now on',
   'the source is woven in: the story scene\'s canon, the blocking, version 4',
   'the renderer spore, the built-in Render, with its settings: the look, the stretch, the shots\' cameras, the size. A scene to a video is what it makes, so the canvas starts as the default',
   'the required output spore, placed by the slot and locked to what it takes: a video, MP4. Its pick is automatic',
   'the run\'s versions sit on the canvas beside the output: v1, picked automatically, and the slot holds it (the lane, under)',
   'the ⚡ inlet: empty, so the canvas runs by hand. U13 wires it'],
  () => uFrame(`
  ${tStage(`
    ${tSpore(380, 150, 230, 'Blocking', 'story-25-blocking, v4', 'scene', { icon: 'cube', rows: [['as', 'a scene'], ['canon', '★']] })}
    ${tSpore(700, 140, 250, 'Render', 'a scene to a video', 'scene', { icon: 'node', tag: 'built-in', inlet: false, rows: tRenderRows })}
    ${tSpore(1040, 150, 220, 'Output: video', 'MP4, set by the slot', 'picture', { icon: 'film', pick: true, rows: [['pick', 'automatically'], ['to', 'story 25, Video']] })}
    ${tVersions(1040, 300, 'Versions', [['v1', 'run 1, now', true]])}
  `)}
  ${tWires([[610, 233, 700, 233, 'scene'], [950, 233, 1040, 233, 'picture']])}
  ${tBar('Story 25, video')}
  ${tPanel(14, 58, 330, 290, tInspHead(), `<div class="label" style="margin:.1rem 0 .4rem">Video</div>
    <div style="display:flex;gap:.6rem;align-items:center;margin-bottom:.4rem"><div style="flex:none;width:96px;height:56px;border:1px solid var(--tool-line);border-radius:.4rem;background:${tVidFace}"></div><div style="flex:1;min-width:0"><span class="kc">${ic('node')}Story 25, video</span><div class="muted" style="font-size:var(--editor-label);margin-top:.3rem">v1, picked automatically</div></div></div>
    ${tSlotRows}${tRow('Made by', 'this canvas, v1, run 1')}`)}
  ${tTimeline(`${tClip(19.9, 31.4, 756, 20, 'v1, made from the blocking v4 by Render', { pick: true })}${tGap(31.4, 56.7, 756, 20)}`)}
  ${uStatus('Chapter 3, scene 25, video: canvas made, run 1 done')}
  ${mk(1, 0, 54)}${mk(2, 14, 14)}${mk(3, 360, 196)}${mk(4, 960, 150)}${mk(5, 1270, 196)}${mk(6, 1270, 340)}${mk(7, 676, 154)}`));

/* ── U11c: an earlier canvas picked: the slot holds its clone ── */
add('U', 'U11c', 'An earlier canvas picked: the slot holds a clone, named after the slot, without the original\'s runs', 'your words of 2026-12-03: "if someone selects a spore canvas that has been created earlier, it will create a clone with the name of the slot and some indication for now and it will be without the data of the canvas it was cloned from"; U11 (the Library\'s selection); U12 (the original, "Cat Pope walk", a gen-AI chain)',
  ['"Cat Pope walk" was picked in the Library\'s selection (U11). The slot does not take that canvas: it gets a clone of it, a canvas of its own',
   'the clone is named after the slot, "Story 25, video", and carries a mark that it is a clone ("some indication for now"): here a small chip, on the tab, in the Inspector and on its Library tile',
   'the weave comes along: the spores, their wires and settings as they stood in the original',
   'the data does not: no runs, no takes, no versions. The runs list is empty until this canvas runs; the output spore is the slot\'s',
   'the slot holds the canvas as its stand-in and stays empty on the lane until a run yields',
   'the Inspector says which canvas it was cloned from. The original keeps its own runs and its own slot'],
  () => uFrame(`
  ${tStage(`
    ${tSpore(380, 70, 220, 'Still', 'story-25-still, v2', 'picture', { icon: 'image' })}
    ${tSpore(380, 190, 220, 'Prompt', 'Cat Pope walks, snow, noir', 'address', { icon: 'edit' })}
    ${tSpore(380, 290, 220, 'Skills', 'Kanon: how Cat Pope moves', 'address', { icon: 'file' })}
    ${tSpore(690, 150, 250, 'Image to video', 'Runway gen4_turbo', 'picture', { icon: 'sparkles', tag: 'gen-AI', inlet: false, rows: [['length', '11.5 s'], ['takes', '3 a run']] })}
    ${tSpore(1030, 160, 220, 'Output: video', 'MP4, set by the slot', 'picture', { icon: 'film', pick: true, rows: [['pick', 'by hand'], ['to', 'story 25, Video']] })}
    <div class="abs" style="left:1030px;top:310px;z-index:3"><div class="label" style="margin-bottom:.35rem">Runs</div><div class="slot" style="width:220px;height:46px"></div></div>
  `)}
  ${tWires([[600, 153, 690, 235, 'picture'], [600, 273, 690, 250, 'address'], [600, 373, 690, 265, 'address'], [940, 243, 1030, 243, 'picture']])}
  ${tBar(`Story 25, video&nbsp;${tChip('clone', { c: 'var(--tool-text)' })}`)}
  ${tPanel(14, 58, 330, 330, tInspHead(), `<div class="label" style="margin:.1rem 0 .4rem">Video, no run yet</div>
    <div class="slot" style="height:64px;display:flex;align-items:center;justify-content:center;gap:.45rem"><span class="kc">${ic('node')}Story 25, video</span>${tChip('clone', { c: 'var(--tool-text)' })}</div>
    ${tSlotRows}
    ${uLbl('This canvas')}
    ${tRow('Clone of', `<span class="kc">${ic('node')}Cat Pope walk</span>`)}${tRow('Runs', '<span class="muted">none</span>')}${tRow('Versions', '<span class="muted">none</span>')}`)}
  ${tTimeline(tGap(19.9, 56.7, 756, 20, { buttons: false, text: `${ics('node', .7)} Story 25, video, clone, no run yet` }))}
  ${uStatus('Chapter 3, scene 25, video: clone of Cat Pope walk, no run yet')}
  ${mk(1, 0, 54)}${mk(2, 14, 14)}${mk(3, 356, 116)}${mk(4, 1260, 356)}${mk(5, 1112, 754)}${mk(6, 0, 278)}`));

/* ── U12: the same canvas, the renderer swapped ── */
const tMenu = (x, y, w, rows) => `<div class="abs" style="left:${x}px;top:${y}px;width:${w}px;z-index:35;border:1px solid var(--tool-line);border-radius:.6rem;background:var(--tool-panel);padding:.25rem;font-size:var(--editor-small)">${rows.map(r => r ? `<div class="lrow" style="min-height:2.1rem;padding:.15rem .55rem;display:flex;align-items:center;gap:.5rem;border-radius:.4rem;${r[2] ? 'background:var(--tool-selected);' : ''}">${ics(r[3] || 'node', .85)}<span style="flex:1"><span style="display:block">${r[0]}</span><span class="muted" style="font-size:var(--editor-label)">${r[1]}</span></span>${r[2] ? '<span class="muted">✓</span>' : ''}</div>` : '<div style="height:1px;margin:.25rem .3rem;background:var(--tool-line)"></div>').join('')}</div>`;
/* the canvas's +: every kind of spore and node, by family (the list is open) */
const tAddMenu = (x, y, w) => `<div class="abs" style="left:${x}px;top:${y}px;width:${w}px;z-index:35;border:1px solid var(--tool-line);border-radius:.6rem;background:var(--tool-panel);padding:.35rem .5rem .4rem;font-size:var(--editor-label)"><div style="display:flex;align-items:center;gap:.35rem;font-size:var(--editor-small);margin-bottom:.2rem">${ics('plus', .8)}Add a spore</div>${[['Renderers', 'Render, Frame, Ink prepass'], ['Gen-AI', 'image to video, video to scene'], ['Conditions', 'a condition, a judge'], ['Sources', 'Library, prompt, skills, reference'], ['Story', 'a chapter, a choice, an event'], ['Listen', 'MIDI, DMX, a far deck'], ['Show, XR', 'a row, a vote, an XR rule'], ['Modules', 'osc, cathedral_voice, a clock'], ['Rig', 'a pose, a camera\'s move']].map(([f, e]) => `<div style="display:flex;gap:.4rem;line-height:1.55;white-space:nowrap"><span style="width:4.6rem;flex:none">${f}</span><span class="muted" style="overflow:hidden;text-overflow:ellipsis">${e}</span></div>`).join('')}</div>`;
add('U', 'U12', 'The same canvas, the renderer swapped: a Rust renderer, or a gen-AI chain with takes', 'your words of 2026-12-03: "i see it like in blender, the eve renderer or a spore canvas or another one that is written with a module in rust"; "there you can wire together a workflow select the driver spores, prompt spores, etc. … one gets selected either automatically or manually"; AI-HOOKS §0 (takes, conditions, runs kept)',
  ['the Render spore\'s renderer, opened from its head: the built-in Render, a renderer written as a Rust module (here an ink prepass, your module slot for looks), or a gen-AI chain. Swapping keeps the source and the output',
   'here the chain: Render stays the first step, and a video-to-video spore restyles its frames with a prompt',
   'a prompt spore, a skills spore (the Kanon text) and a reference spore (the still v2) are woven into the gen-AI spore',
   'a condition spore checks each take; take 3 fails with the core\'s sentence',
   'a run yields several takes, so the output\'s pick is by hand here: take 2 picked. The earlier versions of the default render stay on the canvas',
   'the gen-AI spore\'s cost and licence go to the generation record, noted and never blocking. No budget is set on a canvas for now (your word of 2026-12-03: "keep it simple")',
   'the canvas\'s +: this is the one Spores canvas, so it offers every kind of spore and node we have, by family, and any of them can be placed and wired. The list is open (your word of 2026-12-03: "it can also take any other spore or nodes we got")'],
  () => uFrame(`
  ${tStage(`
    ${tSpore(80, 60, 210, 'Blocking', 'story-25-blocking, v4', 'scene', { icon: 'cube' })}
    ${tSpore(350, 50, 230, 'Render', 'a scene to a video', 'scene', { icon: 'node', tag: 'built-in', rows: tRenderRows.slice(0, 2) })}
    ${tSpore(80, 200, 210, 'Prompt', 'snow, cold breath, noir light', 'address', { icon: 'edit' })}
    ${tSpore(80, 290, 210, 'Skills', 'Kanon: how Cat Pope moves', 'address', { icon: 'file' })}
    ${tSpore(80, 380, 210, 'Reference', 'still v2, noir', 'picture', { icon: 'image' })}
    ${tSpore(660, 190, 250, 'Video to video', 'Runway aleph2, a keyframe at 0', 'picture', { icon: 'sparkles', tag: 'gen-AI', rows: [['length', '11.5 s'], ['takes', '3 a run']] })}
    ${tSpore(990, 200, 200, 'Condition', 'PLF stays in frame', 'control', { icon: 'check' })}
    ${tSpore(1260, 190, 220, 'Output: video', 'MP4, set by the slot', 'picture', { icon: 'film', pick: true, rows: [['pick', 'by hand'], ['to', 'story 25, Video']] })}
    ${tVersions(1010, 330, 'Run 3, takes', [['take 1', 'passed', false], ['take 2', 'passed', true], ['take 3', 'PLF leaves the frame', false]], { w: 104 })}
    ${tVersions(660, 370, 'Earlier versions', [['v1', 'Render, run 1', false], ['v2', 'Render, run 2', false]])}
  `)}
  ${tWires([[290, 143, 350, 143, 'scene'], [580, 143, 660, 280, 'picture'], [290, 283, 660, 295, 'address'], [290, 373, 660, 310, 'address'], [290, 463, 660, 325, 'picture'], [910, 283, 990, 283, 'picture'], [1190, 283, 1260, 283, 'picture']])}
  ${tMenu(350, 175, 280, [['Render', 'built-in, a scene to a video', 1, 'node'], ['Ink prepass', 'a Rust module, own prepass', 0, 'cpu'], ['Real-time generator', 'a Rust module, later', 0, 'cpu'], null, ['Render, then a gen-AI chain', 'as woven here', 0, 'sparkles']])}
  ${tAddMenu(1346, 344, 242)}
  ${tBar('Story 25, video canvas')}
  ${tTimeline(`${tClip(19.9, 31.4, 756, 20, 'take 2 of run 3, Video to video on the Render', { pick: true })}${tGap(31.4, 56.7, 756, 20, { buttons: false })}`)}
  ${uStatus('Chapter 3, scene 25, video canvas: run 3, 3 takes, take 2 picked')}
  ${mk(1, 330, 180)}${mk(2, 640, 232)}${mk(3, 56, 244)}${mk(4, 970, 244)}${mk(5, 1240, 374)}${mk(6, 900, 236)}${mk(7, 1324, 340)}`));

/* ── U13: a start event wired from another address ── */
const tPick = (x, y, w, scope, rows) => `<div class="abs" style="left:${x}px;top:${y}px;width:${w}px;z-index:35;border:1px solid var(--tool-line);border-radius:.6rem;background:var(--tool-panel);padding:.4rem;font-size:var(--editor-small)"><div class="fld" style="margin-bottom:.35rem">${ic('search')}<span class="ph">Find</span></div><div style="display:flex;gap:.2rem;margin-bottom:.3rem">${['Here', 'Chapter', 'Toon', 'Universe', 'Network'].map(n => `<span class="kc ${n === scope ? 'on' : ''}" style="padding:0 .45rem">${n}</span>`).join('')}</div>${rows.map(r => `<div class="lrow" style="min-height:1.95rem;padding:.05rem .45rem;display:flex;align-items:center;gap:.45rem;border-radius:.4rem;${r[2] ? 'background:var(--tool-selected);' : ''}">${ics(r[3] || 'zap', .85)}<span style="flex:1;min-width:0"><span style="display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${r[0]}</span><span class="muted" style="display:block;font-size:var(--editor-label);white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${r[1]}</span></span>${r[4] ? tChip('far', { style: 'border-style:dashed' }) : ''}${r[2] ? '<span class="muted">✓</span>' : ''}</div>`).join('')}</div>`;
add('U', 'U13', 'A start event from any address, here or across the network: the blocking changed, the canvas renders again', 'your words of 2026-12-03: "it can also take any other spore or nodes we got and get events from anywhere in the universe and network" and "running any spore can rerender the slots media. spores also can take their start events from other addresses. we did establish that already."; lap2 SPORES-VIEW (the ⚡ inlet and its picker, the same inlet on a row, a listen spore, a generator\'s run, an XR rule); lap3 SPORES-FACES point 6 (every end of an event wire is an address)',
  ['the Render spore\'s ⚡ inlet, pressed: the one picker opens under it, as at a show\'s row: Find, the scope pills that widen it (here, this chapter, this toon, the universe, the network), and every line an address that sends events',
   'picked: the blocking\'s "changed". The wire comes in from the far address as its stub, named by its far end',
   'the start can come from anywhere in the universe and across the network (your word of 2026-12-03): a story event of another chapter, a show row\'s GO here or on a far deck over the relay, a found XR target, a generator\'s run elsewhere, a MIDI input. A far end carries the dashed mark. A sound never crosses the relay',
   'the blocking moved from v4 to v6: the canvas ran by itself, v7 is picked automatically and the slot holds it. Nothing to review; seen moves with the run',
   'the canvas\'s rules in the Inspector: what starts it and how the output is picked. A wired canvas simply runs when its start event fires; there is no budget setting for now (your word of 2026-12-03). The same outward: the canvas\'s own events (run started, succeeded, failed, a version picked) are addresses others can listen to'],
  () => uFrame(`
  ${tStage(`
    ${tSpore(70, 150, 230, 'Blocking: changed', 'story-25-blocking, from v4 to v6', 'event', { icon: 'zap', rows: [['far end', 'chapter:3.story-25-blocking']] })}
    ${tSpore(380, 150, 220, 'Blocking', 'story-25-blocking, v6', 'scene', { icon: 'cube' })}
    ${tSpore(700, 140, 250, 'Render', 'a scene to a video', 'scene', { icon: 'node', tag: 'built-in', inlet: true, rows: tRenderRows })}
    ${tSpore(1040, 150, 220, 'Output: video', 'MP4, set by the slot', 'picture', { icon: 'film', pick: true, rows: [['pick', 'automatically'], ['to', 'story 25, Video']] })}
    ${tVersions(1000, 330, 'Versions, on the canvas', [['v1', 'by hand', false], ['v2', 'by hand', false], ['v3', 'blocking v2', false], ['v4', 'blocking v3', false], ['v5', 'by hand', false], ['v6', 'blocking v4', false], ['v7', 'blocking v6', true]], { w: 74 })}
  `)}
  ${tWires([[300, 205, 689, 206, 'event', 1], [600, 233, 700, 250, 'scene'], [950, 233, 1040, 233, 'picture']])}
  ${tPick(676, 262, 292, 'Network', [['the blocking: changed', 'here, story scene 25', 1, 'cube'], ['ch5.dialog-start', 'this toon, chapter 5, a story event', 0, 'book', 1], ['Feilchen live, row 04: GO', 'this toon, the show', 0, 'play', 1], ['XR target found: the cathedral door', 'the universe, a reader\'s phone', 0, 'map', 1], ['Katzenpapst, rigged GLB: run succeeded', 'the universe, a generator\'s run', 0, 'sparkles', 1], ['Feilchen live, row 02: GO', 'deck:left, over the relay', 0, 'play', 1], ['MIDI note C3', 'deck:stage, its listen spore, over the relay', 0, 'zap', 1], ['manual', 'clears the inlet', 0, 'x']])}
  ${tBar('Story 25, video canvas')}
  ${tPanel(1286, 58, 300, 300, tInspHead(), `<div class="label" style="margin:.1rem 0 .4rem">Canvas, story 25 render, v1</div>
    ${tRow('Starts on', `<span class="kc on">${ic('zap')}the blocking: changed</span>`)}${tRow('Output pick', 'automatically')}${tRow('Slot', 'auto-accept')}${tRow('Runs', '7, kept until deleted')}${tRow('Sends', 'run started, succeeded, failed, a version picked')}`)}
  ${tTimeline(`${tClip(19.9, 31.4, 756, 20, 'v7, made from the blocking v6 by Render, run 7', { pick: true })}${tGap(31.4, 56.7, 756, 20, { buttons: false })}`)}
  ${uStatus('Chapter 3, scene 25: the blocking changed, the video canvas ran, v7 in the slot')}
  ${mk(1, 676, 120)}${mk(2, 46, 148)}${mk(3, 1000, 330)}${mk(4, 980, 376)}${mk(5, 1262, 54)}`));

/* ── U14: the result in Story ── */
add('U', 'U14', 'The result in Story: the video lane and the Inspector, based on and made by', 'your words of 2026-12-03: "for me both are just video files the origin should be clear by based and since a generator stays in place as wells as the rendered video of a 3d scene, there is no split"; U1 (the Story workspace); MODEL.md 2.4 (based on, seen, follow)',
  ['the Story panel: one Video kind in the list, whatever made it. Here two videos, each one representation',
   'the stage plays the picked video at the playhead',
   'the Inspector: the slot holds the video; based on says on what and which version; made by says which canvas, which run, which version or take. Open the canvas from here',
   'the base moved on (the blocking is at v6, this video was made from v4) and the canvas is not wired: the mark, with Run again and Keep',
   'the lane: one Video lane per story scene; two videos covering the same time stack as rows, each labelled by its base and its canvas, the stale one marked',
   'the other video: on the still v2, made on the canvas "Cat Pope walk", run 3, take 2. No split: both are video files on one lane'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:790px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Video 1, playing at 0:24.6')}
  ${uReps(0, ['Script|text', 'Song|sound', 'Still|picture', 'Video 1|video', 'Video 2|video'].map((r, i) => { const [n, k] = r.split('|'); return uRepRow(n, k, { pick: i === 3 }); }).join('') + uRepRow('Blocking', 'scene', { star: 1 }) + uRepRow('Webtoon scene 1', 'slices'))}
  ${tPanel(1240, 58, 346, 506, tInspHead(), `<div class="label" style="margin:.1rem 0 .4rem">Video 1</div>
    <div style="display:flex;gap:.6rem;align-items:center"><div style="flex:none;width:96px;height:56px;border:1px solid var(--tool-line);border-radius:.4rem;background:${tVidFace}"></div><div style="flex:1;min-width:0"><div>story-25-video-1.mp4</div><div class="muted" style="font-size:var(--editor-label)">11.5 s, 1280 x 720, silent</div></div></div>
    ${uLbl('Based on')}
    ${tRow('On', 'the blocking, previs v4')}
    ${tRow('Made by', `<span class="kc">${ic('node')}Story 25 render</span>`)}
    ${tRow('', '<span class="muted">run 4, version 4, Render built-in</span>')}
    <div style="margin:.5rem 0;padding:.45rem .6rem;border:1px solid var(--tool-warn);border-radius:.6rem;color:var(--tool-warn);font-size:var(--editor-small)">the blocking is at v6<div style="display:flex;gap:.4rem;margin-top:.4rem">${tBtn('Run again', { icon: 'refresh' })}${tBtn('Keep')}</div></div>
    ${uLbl('Also on this lane')}
    ${tRow('Video 2', 'on: still v2')}
    ${tRow('', '<span class="muted">made by: canvas "Cat Pope walk", run 3, take 2</span>')}
    ${uLbl('Picked by')}${tRow('Show', 'Feilchen live, row 03')}`)}
  ${tTimeline(`${tClip(19.9, 31.4, 754, 22, 'Video 1: on the blocking v4, made by Story 25 render, run 4', { pick: true, mark: true })}${tClip(31.4, 42.9, 778, 22, 'Video 2: on the still v2, made by Cat Pope walk, run 3, take 2')}${tGap(42.9, 56.7, 778, 22)}`, { rows2: true })}
  ${uStatus('Chapter 3, scene 25, video 1: its base moved on')}
  ${mk(1, 0, 154)}${mk(2, 640, 300)}${mk(3, 1218, 160)}${mk(4, 1218, 290)}${mk(5, 124, 752)}${mk(6, 1218, 420)}`));

/* ── U15: video to a scene, for a show's row ── */
add('U', 'U15', 'The other direction: a video becomes a scene for a show\'s row', 'your words of 2026-12-03: "a transformation process from any type of source story scene can become also a 3d scene for the rows or slices"; MODEL.md 2.6 (picks and the look); AI-HOOKS §0',
  ['the slot: the show Feilchen live, row 04, takes a scene. Weave in its Library selection made this canvas, with the source woven in: the video v7 of story scene 25',
   'pose solve and camera solve read the frames; the scene spore places PLF\'s and Cat Pope\'s holders with their keys and the camera\'s move in the blocking\'s place',
   'the output: a scene, a new scene row, based on the video v7 and made by this canvas (its row\'s based carries made by)',
   'the show\'s row picks it like any representation, with a look: previs. The story scene now lists a deck scene made from its video',
   'the canvas stays, so when the video moves on, the scene can be made again; the scene\'s own overwrites stay as keys over it'],
  () => uFrame(`
  ${tStage(`
    ${tSpore(70, 160, 220, 'Video', 'story-25-video-1, v7', 'picture', { icon: 'film' })}
    ${tSpore(370, 90, 230, 'Pose solve', 'figures\' keys from the frames', 'control', { icon: 'sparkles', tag: 'gen-AI' })}
    ${tSpore(370, 250, 230, 'Camera solve', 'the camera\'s move', 'control', { icon: 'node', tag: 'built-in' })}
    ${tSpore(370, 400, 230, 'Holders', 'PLF, Cat Pope (Library)', 'scene', { icon: 'users' })}
    ${tSpore(680, 200, 240, 'Scene', 'the blocking\'s place, keys as data', 'scene', { icon: 'cube', rows: [['place', 'from the blocking'], ['keys', '2 figures, 1 camera']] })}
    ${tSpore(1000, 210, 230, 'Output: scene', 'a scene row, set by the slot', 'scene', { icon: 'cube', pick: true, rows: [['pick', 'by hand'], ['to', 'Feilchen live, row 04']] })}
    ${tVersions(1000, 380, 'Runs', [['run 1', 'PLF only', false], ['run 2', 'both, camera', true]], { face: uSceneFace.match(/background:([^"]+)"/)[1] })}
  `)}
  ${tWires([[290, 243, 370, 173, 'picture'], [290, 243, 370, 333, 'picture'], [600, 173, 680, 280, 'control'], [600, 333, 680, 300, 'control'], [600, 483, 680, 320, 'scene'], [920, 290, 1000, 290, 'scene']])}
  ${tBar('Row 04, scene canvas')}
  ${tPanel(1286, 58, 300, 500, dkHead('play', { name: 'Show' }), `<div class="label" style="margin:.1rem 0 .4rem">Feilchen live, rows</div>
    ${[['01', 'opening', 'Script, as text'], ['02', 'dialog', 'Deck scene, previs'], ['03', 'walk', 'Video 1'], ['04', 'finale', 'Deck scene from the video']].map(([n, name, pick], i) => `<div class="lrow" style="min-height:2.6rem;padding:.2rem .4rem;border-radius:var(--editor-radius);${i === 3 ? 'background:var(--tool-selected);' : ''}"><span class="mono muted" style="width:1.6rem">${n}</span><span style="flex:1"><span style="display:block">${name}</span><span class="muted" style="font-size:var(--editor-label)">${pick}</span></span></div>`).join('')}
    ${uLbl('Row 04 picks')}${tRow('Story scene', '25')}${tRow('Picks', 'Deck scene 2')}${tRow('Look', `<span class="kp" style="--kit-h:1.4rem;height:1.8rem;font-size:var(--editor-label)">${['Blocking', 'Previs', 'Detail'].map((n, i) => uTool(n, { on: i === 1 })).join('')}</span>`)}
    ${uLbl('Based on')}${tRow('On', 'Video 1, v7')}${tRow('Made by', `<span class="kc">${ic('node')}Row 04 scene canvas</span>`)}${tRow('', '<span class="muted">run 2</span>')}`)}
  ${uStatus('Feilchen live, row 04: a scene made from story 25\'s video, run 2 picked')}
  ${mk(1, 46, 156)}${mk(2, 350, 84)}${mk(3, 1206, 206)}${mk(4, 1262, 54)}${mk(5, 980, 376)}`));
