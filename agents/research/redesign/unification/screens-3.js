/* Deck Editor Unification (epic #1069) – U16: where a shot's fields are edited in Story (#1173). Loaded after unification/screens-2.js,
   uses its helpers. The creator's Storyboard is gone (#1110); a shot's fields stay stored in the chapter and Story reads only its camera,
   length and light. The draft puts the fields in the Inspector on a picked shot: no new panel, no new workspace. Round 2 (owner, 2026-12-07):
   no prompt in the Inspector; a prompt is a prompt spore on the canvas of a scene output with the canon as its input. Round 3 (the same day):
   "one mechanism for all. not a second layer of generation" and "we can prepare a spore canvas preset. for new shots": the shot keeps the story's
   own words only (U16); its picture is a slot whose canvas is an instance of a preset (U17). */

const xChev = `<svg class="i" style="width:.8rem;height:.8rem;margin-left:auto;color:var(--tool-muted)" viewBox="0 0 24 24"><path d="M6 9l6 6 6-6"/></svg>`;
/* a menu field, a value field, a text field of some lines, a row of pills (the kit's Pill with PillTabs), a toggle */
const xMenu = (v) => `<div class="fld" style="flex:1;min-width:0">${v}${xChev}</div>`;
const xVal = (v, o = {}) => `<div class="fld" style="flex:${o.flex || 1};min-width:0;justify-content:${o.right ? 'flex-end' : 'flex-start'}">${v}</div>`;
const xText = (t, lines = 3) => `<div class="fld" style="height:auto;min-height:${lines * 1.35 + .6}rem;align-items:flex-start;padding:.3rem var(--editor-pad);line-height:1.35">${t}</div>`;
const xPills = (names, on) => `<span class="kp" style="--kit-h:1.4rem;height:1.75rem;font-size:var(--editor-label)">${names.map((n, i) => uTool(n, { on: i === on })).join('')}</span>`;
const xTog = (on) => `<span style="display:inline-flex;align-items:center;width:2rem;height:1.15rem;border:1px solid var(--tool-line);border-radius:.6rem;background:${on ? 'var(--tool-pressed)' : 'var(--tool-control)'};padding:0 .12rem;justify-content:${on ? 'flex-end' : 'flex-start'}"><span style="width:.8rem;height:.8rem;border-radius:50%;background:${on ? 'var(--tool-pressed-text)' : 'var(--tool-muted)'}"></span></span>`;
const xPair = (a, b) => `<div style="display:flex;gap:.4rem;flex:1;min-width:0">${a}${b}</div>`;
/* a section's label, with something at its right end (the language pills, a chip) */
const xLbl = (t, right = '') => `<div style="display:flex;align-items:center;gap:.4rem;margin:.55rem 0 .25rem"><span class="label">${t}</span><span style="flex:1"></span>${right}</div>`;
/* a shot's row in the Story panel's Shots */
const xShotRow = (id, o = {}) => `<div class="lrow" style="min-height:23px;padding:0 .4rem;margin-left:2.1rem;gap:.35rem;border-radius:var(--editor-radius);${o.pick ? 'background:var(--tool-selected);' : ''}">${ics('film', .75)}<span style="flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${id}</span><span class="muted" style="font-size:var(--editor-label)">${o.len}</span></div>`;
/* the action under its shot on the timeline */
const xAct = (s, y, text, pick) => `<div class="abs" style="left:${UX + s.a * UK}px;top:${y}px;width:${(s.b - s.a) * UK - 3}px;height:22px;box-sizing:border-box;border:${pick ? '2px solid var(--tool-text)' : '1px solid var(--tool-line)'};border-radius:.3rem;background:var(--tool-panel);font-size:var(--editor-label);line-height:${pick ? 18 : 20}px;padding:0 .4rem;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;${pick ? '' : 'color:var(--tool-muted);'}">${text}</div>`;
const X_ACTS = ['Die Kutsche hält am Dorfrand.', 'PLF steigt aus. Es war bitterkalt.', uText[2], 'PLF bleibt stehen.', 'Er sieht den Kamin.'];

/* a shot's picture face */
const xPicFace = `linear-gradient(160deg,color-mix(in srgb,var(--sig-picture) 38%,var(--tool-ground)),color-mix(in srgb,var(--sig-scene) 24%,var(--tool-ground)))`;
const xInst = () => tChip('instance', { c: 'var(--tool-text)' });
const xLanes = (pick) => `${uTimeline()}<div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">${uRuler(650)}${uScenesLane()}${uLane(694, 52, 'Shots', { eye: false })}${uSecs.map((s, k) => uClip(s, k, 696, 48, k === pick)).join('')}${uLane(752, 28, 'Action', { line: false, eye: false })}${uSecs.map((s, k) => xAct(s, 755, X_ACTS[k], k === pick)).join('')}${uSongLane()}${uHead(24.6, 652, 900)}</div>`;
const xStory = (pick) => uReps(0, uRepRow('Script', 'text') + uRepRow('Blocking', 'scene', { star: 1 }) + uRepRow('Webtoon scene 1', 'slices')).replace(uFoldRow('Shots &nbsp;5', 1.7, 1), uFoldRow('Shots &nbsp;5', 1.7) + uSecs.map((s, k) => xShotRow(s.id, { pick: k === pick, len: (s.b - s.a).toFixed(1) + ' s' })).join(''));

add('U', 'U16', 'A shot in Story: the story\'s own words in the Inspector, its picture a slot', 'your words of 2026-12-07: "prompt in the inspector is wrong. prompts are part of the spore canvas. a scene output with a canon input and a prompt spore on it.", "one mechanism for all. not a second layer of generation." and "we can prepare a spore canvas preset. for new shots"; #1110\'s audit (the creator\'s Storyboard is gone, a shot\'s fields stay stored); TRANSFORMS.md 6 (a shot\'s picture is a slot) and 6a (instance); U14 (the Inspector); ticket #1173',
  ['the Story panel: a shot picked in the scene\'s Shots, or on the timeline\'s Shots lane. Nothing new here',
   'the Inspector on a picked shot holds the story\'s own words. Camera and length as today; new under them the action, in the chapter\'s languages',
   'the shot\'s picture is a slot like every other. Upload and Library stay its two ways in. Here it holds its canvas, an instance of "Shot picture" (U17), and the version its pick spore points at. No prompt and no picture settings here: they are spores on the canvas',
   'review (ok or change, with a note) and the shot\'s note',
   'the action reads under its shot on the timeline',
   'gone from the shot: size, angle and move (the camera and its keys say it), the light (the scene\'s), figures (the blocking\'s), the prompt and the light\'s words (the prompt spore), source and status (the representations), format, aspect and dialog (the webtoon slices). The stored values stay as they are. Still to decide: the view (real, belief, narration, memory)'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:1000px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Through wide, shot 25-2')}
  ${uGoal(0)}
  ${xStory(1)}
  ${tPanel(1240, 58, 346, 506, tInspHead(), `<div class="label" style="margin:.1rem 0 .3rem">Shot 25-2</div>
    ${tRow('Camera', xPair(xMenu('wide'), xVal('11.5 s', { right: true })))}
    ${xLbl('Action', xPills(['de', 'en'], 0))}
    ${xText(X_ACTS[1], 2)}
    ${xLbl('Picture')}
    <div style="display:flex;gap:.6rem;align-items:center"><div style="flex:none;width:96px;height:56px;border:1px solid var(--tool-line);border-radius:.4rem;background:${xPicFace}"></div><div style="flex:1;min-width:0"><span style="display:flex;gap:.35rem;align-items:center"><span class="kc">${ic('node')}Shot picture</span>${xInst()}</span><div class="muted" style="font-size:var(--editor-label);margin-top:.3rem">take 2 of run 1, picked by its pick spore</div></div><span style="display:flex;flex:none">${qi('upload', { muted: true, title: 'Upload' })}${qi('book', { muted: true, title: 'Library' })}</span></div>
    ${tRow('Made from', 'the blocking v4, through wide')}
    ${xLbl('Review', xPills(['ok', 'change'], 1))}
    ${xText('Kutsche weiter links, sonst gut.', 1)}
    ${xLbl('Note')}
    ${xText('Sein Atem ist zu sehen.', 1)}`)}
  ${xLanes(1)}
  ${uStatus('Chapter 3, scene 25, shot 25-2')}
  ${mk(1, 124, 250)}${mk(2, 1218, 150)}${mk(3, 1218, 250)}${mk(4, 1218, 356)}${mk(5, 124, 756)}${mk(6, 1100, 520)}`));

/* ── U17: a new shot's picture, made on an instance of the preset canvas ── */
add('U', 'U17', 'A new shot\'s picture: an instance of the preset canvas "Shot picture"', 'your words of 2026-12-07: "a scene output with a canon input and a prompt spore on it", "one mechanism for all. not a second layer of generation.", "we can prepare a spore canvas preset. for new shots. we just need to figure out the exact flow that matches our slots canvas idea" and "generated from mcp but also manually assemble with adding spores with character references, canonical and additional prompts that feed in to a driver or just a set of instructions for a deisgner, and than outputs a pick. also scenes can just be uploaded as well"; TRANSFORMS.md 2, 3, 6 and 6a; U11b, U11c, U12; ticket #1173',
  ['a new shot was added in Shots. Its picture slot holds an instance of the canvas new shots take: "Shot picture", in the Library, shipped like "Scene to video". Nothing has run yet',
   'the source is this shot: the canon through the shot\'s camera, and the shot\'s action as text. With the runs, the versions and the pick it is the instance\'s own; the weave is the master\'s until something on it is changed: then this canvas becomes a copy of its own',
   'Frame, built-in: one frame of the scene through the shot\'s camera, in a look',
   'what feeds the picture, each a spore: a character reference, the canon prompt all shots share, an additional prompt with the shot\'s action wired in',
   'the driver: the gen-AI spore that makes the picture. Here external gen-AI tools hook in; it can be swapped for another',
   'or no driver: instructions for a designer, who makes the picture and uploads it. The upload lands on the canvas as a version, like a take',
   'a run starts at the event spore, by hand. A new shot never runs by itself',
   'the pick spore and the output, locked to what the slot takes: a picture',
   'the canvas is assembled by hand, spore by spore (the right-click menu, U12), or by your own Claude through the MCP; "Shot picture" is only where a new shot starts. The slot also keeps Upload: a picture, a video or a scene is simply uploaded, with no canvas. Your words of the same day: every slot has a canvas of its own, at first an instance of a master; the masters are kept across the universe in a bundle, and a change on the canvas makes it a copy. Proposed: the bundle also says which master a new slot of each kind starts with'],
  () => uFrame(`
  ${tStage(`
    ${tSpore(370, 60, 220, 'Shot 25-5', 'the blocking v4, the canon', 'scene', { icon: 'cube', rows: [['camera', 'wide'], ['action', X_ACTS[4]]] })}
    ${tSpore(650, 30, 220, 'Frame', 'a scene to a picture', 'scene', { icon: 'node', tag: 'built-in', rows: [['look', 'previs'], ['at', 'the shot\'s start']] })}
    ${tSpore(650, 160, 220, 'Reference', 'Cat Pope, the Kanon\'s look', 'picture', { icon: 'image' })}
    ${tSpore(650, 240, 220, 'Canon prompt', 'noir ink, hard light, snow', 'address', { icon: 'edit' })}
    ${tSpore(650, 320, 220, 'Prompt', '{action}, his breath shows', 'address', { icon: 'edit' })}
    ${tEvent(650, 410, 220, 'By hand', 'the hand\'s press')}
    ${tSpore(940, 120, 230, 'Driver', 'image to image, on our own GPU', 'picture', { icon: 'sparkles', tag: 'gen-AI', rows: [['takes', '3 a run']] })}
    ${tSpore(940, 340, 230, 'Instructions', 'a brief for a designer, who uploads', 'address', { icon: 'file' })}
    ${tPickSpore(1210, 200, 130, 'the latest')}
    ${tSpore(1380, 190, 200, 'Output: picture', 'locked by the slot', 'picture', { icon: 'image', pick: true, rows: [['to', 'shot 25-5, picture']] })}
    ${tVer(1224, 380, 'upload 1', 'from the designer', false)}
  `)}
  ${tWires([[590, 143, 650, 113, 'scene'], [590, 190, 650, 403, 'address'], [870, 113, 940, 203, 'picture'], [870, 243, 940, 218, 'picture'], [870, 323, 940, 233, 'address'], [870, 403, 940, 248, 'address'], [870, 493, 940, 265, 'event'], [870, 323, 940, 423, 'address', 1], [870, 403, 940, 438, 'address', 1], [1170, 203, 1210, 283, 'picture'], [1170, 423, 1210, 298, 'picture', 1], [1340, 283, 1380, 273, 'picture']])}
  ${tBar(`Shot picture&nbsp;${xInst()}`)}
  ${tPanel(14, 58, 330, 372, tInspHead(), `<div class="label" style="margin:.1rem 0 .4rem">Shot 25-5, picture, no result</div>
    <div class="slot" style="height:64px;display:flex;align-items:center;justify-content:center;gap:.45rem"><span class="kc">${ic('node')}Shot picture</span>${xInst()}</div>
    ${tRow('Shot', '25-5, new')}${tRow('From', 'the canon: blocking')}${tRow('Takes', 'a picture')}
    ${uLbl('This canvas')}
    ${tRow('Instance of', `<span class="kc">${ic('node')}Shot picture</span> <span class="muted">v2</span>`)}${tRow('Master in', 'the universe\'s bundle')}${tRow('Shared', 'the weave, until you change it')}${tRow('Its own', 'source, runs, versions, pick')}`)}
  ${xLanes(4)}
  ${uStatus('Chapter 3, scene 25, shot 25-5, picture: an instance of Shot picture, no result')}
  ${mk(1, 0, 110)}${mk(2, 346, 106)}${mk(3, 626, 76)}${mk(4, 626, 286)}${mk(5, 916, 166)}${mk(6, 916, 386)}${mk(7, 626, 456)}${mk(8, 1356, 236)}${mk(9, 1440, 440)}`));

/* ── U18: a story scene's blocking, made from the canon and an optional sketch ── */
const xSceneFace = `color-mix(in srgb,var(--sig-scene) 26%,var(--tool-ground))`;
add('U', 'U18', 'A story scene\'s blocking: made from the canon and an optional sketch, on an instance of a master canvas', 'your words of 2026-12-07: "think this through with canonical input optional hand drawn sketch uploaded and output a 3d blocked scene", "a canvas each with a pre configured canvas we can built upon … once we change something on the canvas it needs ot become a copy, before it is just an instance of a bunch of \"master\" canvases we keep across the univers, in a bundle" and "yes redraw after yout thought it through"; TRANSFORMS.md 3 (a scene from a script), 5 (when the base moves on) and 6a; U11c, U12, U17; the compare view (#1107); ticket #1173',
  ['the story scene\'s Blocking slot holds its canvas: an instance of the master "Script to scene". The unit is the story scene: one blocking serves all its shots, and each shot points at a camera in it',
   'the source is the canon, here the script scene: its heading, each shot\'s action, the dialog',
   'a sketch, optional: drawn by hand and uploaded for a shot. Where there is one it says where the camera and the figures stand. New: an input that may stay empty, the canvas runs without it',
   'cast and set: the characters\' rigs and a set from the Library. The driver places what exists and invents nothing',
   'the canon prompt, the house rules of blocking, and an additional prompt',
   'the driver writes the scene, started by hand. It names figures by character and cameras by shot, so picks, keys and what is based on the blocking hold across runs. When a shot was added it takes the picked scene and only adds to it',
   'or no driver: instructions for a designer, who blocks the scene by hand in the Scene workspace. Or a finished scene is simply uploaded into the slot',
   'the pick is by hand for a scene, and the output is locked to a scene. Blocking, previs and detail are looks of it, not part of the output',
   'a run never overwrites. It lands as a version beside the one you work on: v2 is picked and was edited by hand, v3 came from run 2 and adds shot 25-6. Compare the two and pick'],
  () => uFrame(`
  ${tStage(`
    ${tSpore(370, 10, 210, 'Script', 'story 25, the canon', 'address', { icon: 'file', rows: [['shots', '5, with their actions']] })}
    ${tSpore(370, 110, 210, 'Sketch', 'shot 25-2, drawn by hand', 'picture', { icon: 'image', tag: 'optional' })}
    ${tSpore(370, 185, 210, 'Cast and set', 'from the Library', 'scene', { icon: 'cube', rows: [['cast', 'PLF, the villager'], ['set', 'Bergdorf']] })}
    ${tSpore(370, 300, 210, 'Canon prompt', 'how we block: scale, eye lines', 'address', { icon: 'edit' })}
    ${tSpore(370, 370, 210, 'Prompt', 'PLF keeps left of the well', 'address', { icon: 'edit' })}
    ${tEvent(370, 440, 210, 'By hand', 'the hand\'s press')}
    ${tSpore(700, 150, 240, 'Driver', 'script and sketch to a scene', 'scene', { icon: 'sparkles', tag: 'gen-AI', rows: [['names', 'by character, by shot'], ['adds to', 'the picked scene']] })}
    ${tSpore(700, 350, 240, 'Instructions', 'a brief for a designer, who blocks it', 'address', { icon: 'file' })}
    ${tPickSpore(1000, 160, 130, 'by hand')}
    ${tSpore(1180, 150, 210, 'Output: scene', 'locked by the slot', 'scene', { icon: 'cube', pick: true, rows: [['to', 'story 25, Blocking']] })}
    ${tVer(1000, 340, 'v1', 'run 1', false, { face: xSceneFace })}${tVer(1106, 340, 'v2', 'picked, edited by hand', true, { w: 118, face: xSceneFace })}${tVer(1240, 340, 'v3', 'run 2, adds shot 25-6', false, { w: 118, face: xSceneFace })}
    <div class="abs" style="left:1376px;top:350px;z-index:3">${tBtn('Compare')}</div>
  `)}
  ${tWires([[580, 93, 700, 233, 'address'], [580, 193, 700, 248, 'picture', 1], [580, 268, 700, 263, 'scene'], [580, 383, 700, 278, 'address'], [580, 453, 700, 293, 'address'], [580, 523, 700, 310, 'event'], [580, 383, 700, 433, 'address', 1], [940, 233, 1000, 243, 'scene'], [940, 433, 1000, 258, 'scene', 1], [1130, 243, 1180, 233, 'scene']])}
  ${tPoint(1065, 272, 1165, 388)}
  ${tBar(`Script to scene&nbsp;${xInst()}`)}
  ${tPanel(14, 58, 330, 440, tInspHead(), `<div class="label" style="margin:.1rem 0 .4rem">Story 25, blocking</div>
    <div style="display:flex;gap:.6rem;align-items:center;margin-bottom:.3rem"><div style="flex:none;width:96px;height:56px;border:1px solid var(--tool-line);border-radius:.4rem;background:${xSceneFace}"></div><div style="flex:1;min-width:0"><span style="display:flex;gap:.35rem;align-items:center"><span class="kc">${ic('node')}Script to scene</span></span><div class="muted" style="font-size:var(--editor-label);margin-top:.3rem">v2, picked by hand</div></div></div>
    ${tRow('Story scene', '25, Winterliches Bergdorf')}${tRow('From', 'the canon: script')}${tRow('Takes', 'a scene')}
    <div style="margin:.4rem 0;padding:.45rem .6rem;border:1px solid var(--tool-warn);border-radius:.6rem;color:var(--tool-warn);font-size:var(--editor-small)">v3 waits: it adds shot 25-6<div style="display:flex;gap:.4rem;margin-top:.4rem">${tBtn('Compare')}${tBtn('Pick v3')}</div></div>
    ${uLbl('This canvas')}
    ${tRow('Instance of', `<span class="kc">${ic('node')}Script to scene</span> <span class="muted">v1</span>`)}${tRow('Master in', 'the universe\'s bundle')}${tRow('Shared', 'the weave, until you change it')}${tRow('Its own', 'source, runs, versions, pick')}`)}
  ${xLanes(-1)}
  ${uStatus('Chapter 3, scene 25, blocking: v3 from run 2 waits for your pick')}
  ${mk(1, 0, 110)}${mk(2, 346, 56)}${mk(3, 346, 156)}${mk(4, 346, 231)}${mk(5, 346, 346)}${mk(6, 676, 196)}${mk(7, 676, 396)}${mk(8, 1156, 196)}${mk(9, 976, 436)}`));
