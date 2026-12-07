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
   'the Inspector on a picked shot holds the story\'s own words. Camera and length as today; new under them the action, in the chapter\'s languages, and the view: whose perspective the shot is. A canvas reads both as variables',
   'the shot\'s picture is a slot like every other. Upload and Library stay its two ways in. Here it holds its canvas, an instance of "Shot picture" (U17), and the version its pick spore points at. No prompt and no picture settings here: they are spores on the canvas',
   'review (ok or change, with a note) and the shot\'s note',
   'the action reads under its shot on the timeline',
   'the light is the scene\'s, and a shot can overwrite it: an element like any other. Gone from the shot: size, angle and move (the camera and its keys say it), figures (the blocking\'s), the prompt and the light\'s words (the prompt spore), source and status (the representations), format, aspect and dialog (the webtoon slices). The stored values stay as they are'],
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
    ${tRow('View', xPills(['real', 'belief', 'narration', 'memory'], 0))}
    ${xLbl('Picture')}
    <div style="display:flex;gap:.6rem;align-items:center"><div style="flex:none;width:96px;height:56px;border:1px solid var(--tool-line);border-radius:.4rem;background:${xPicFace}"></div><div style="flex:1;min-width:0"><span style="display:flex;gap:.35rem;align-items:center"><span class="kc">${ic('node')}Shot picture</span>${xInst()}</span><div class="muted" style="font-size:var(--editor-label);margin-top:.3rem">take 2 of run 1, picked by its pick spore</div></div><span style="display:flex;flex:none">${qi('upload', { muted: true, title: 'Upload' })}${qi('book', { muted: true, title: 'Library' })}</span></div>
    ${xLbl('Light', xPills(['the scene\'s', 'its own'], 1))}
    ${tRow('Direction', xPair(xVal('-80°', { right: true }), xVal('30°', { right: true })))}
    ${tRow('Soft, rim', xPair(xVal('0.3', { right: true }), `<div style="flex:1;display:flex;align-items:center">${xTog(true)}</div>`))}
    ${xLbl('Review', xPills(['ok', 'change'], 1))}
    ${xText('Kutsche weiter links, sonst gut.', 1)}
    ${xLbl('Note')}
    ${xText('Sein Atem ist zu sehen.', 1)}`)}
  ${xLanes(1)}
  ${uStatus('Chapter 3, scene 25, shot 25-2')}
  ${mk(1, 124, 250)}${mk(2, 1218, 150)}${mk(3, 1218, 250)}${mk(4, 1218, 470)}${mk(5, 124, 756)}${mk(6, 1218, 372)}`));

/* ── U17: a new shot's picture, made on an instance of a master canvas ──
   Round 4 (owner, 2026-12-07: "more conclusive and less techy. and no duplicates"): a spore is its name and one line; the Inspector shows
   what is selected and says nothing the canvas or the tab already says. */
add('U', 'U17', 'A new shot\'s picture: an instance of the master canvas "Shot picture"', 'your words of 2026-12-07: "a scene output with a canon input and a prompt spore on it", "one mechanism for all. not a second layer of generation.", "we can prepare a spore canvas preset. for new shots", "generated from mcp but also manually assemble with adding spores with character references, canonical and additional prompts that feed in to a driver or just a set of instructions for a deisgner, and than outputs a pick. also scenes can just be uploaded as well", "a canvas each with a pre configured canvas we can built upon … once we change something on the canvas it needs ot become a copy, before it is just an instance of a bunch of \"master\" canvases we keep across the univers, in a bundle" , "more conclusive and less techy. and no duplicates", "wildcard spores! or variables for the text prompts. we got a system already for text boxes and such" and "we need a mechanism to turn a canvas not just to an instance a clone but also a new master"; TRANSFORMS.md 2, 3, 6 and 6a; U11b, U11c, U12; ticket #1173',
  ['the tab says what this canvas is, and its menu changes that. An instance follows its master: a new shot\'s picture slot starts as one. A copy is its own, and a change on the canvas makes it one. A new master goes into the universe\'s bundle, for other slots to start from',
   'a wildcard spore: "this shot" stands for whatever shot the canvas is used for. Here it is shot 25-5: the canon through its camera, and its action',
   'Frame: one frame of the scene through the shot\'s camera',
   'what feeds the picture: a character reference, the canon prompt all shots share, and a prompt. Prompts take variables in braces, the same ones text boxes take: {action} is this shot\'s action',
   'the driver makes the picture: here external gen-AI tools hook in',
   'or no driver: instructions for a designer, who uploads the picture. It lands on the canvas like a take',
   'a run starts by hand. A new shot never runs by itself',
   'the pick, and the output, a wildcard too: this slot, here the shot\'s picture',
   'the canvas is put together by hand, spore by spore, or by your own Claude through the MCP. A picture can also simply be uploaded into the slot, with no canvas'],
  () => uFrame(`
  ${tStage(`
    ${tSpore(370, 60, 220, 'This shot', 'here: 25-5, through wide', 'scene', { icon: 'cube' })}
    ${tSpore(650, 30, 220, 'Frame', 'one frame through the camera', 'scene', { icon: 'node' })}
    ${tSpore(650, 160, 220, 'Reference', 'Cat Pope, the Kanon\'s look', 'picture', { icon: 'image' })}
    ${tSpore(650, 240, 220, 'Canon prompt', 'noir ink, hard light, snow', 'address', { icon: 'edit' })}
    ${tSpore(650, 320, 220, 'Prompt', '{action}. {extra}', 'address', { icon: 'edit' })}
    ${tEvent(650, 410, 220, 'By hand', 'the hand\'s press')}
    ${tSpore(940, 150, 230, 'Driver', 'frame and prompts to a picture', 'picture', { icon: 'sparkles', tag: 'gen-AI' })}
    ${tSpore(940, 340, 230, 'Instructions', 'a brief for a designer, who uploads', 'address', { icon: 'file' })}
    ${tPickSpore(1210, 200, 130, 'the latest')}
    ${tSpore(1380, 200, 200, 'This slot', 'here: shot 25-5, picture', 'picture', { icon: 'image' })}
    ${tVer(1224, 380, 'upload 1', '', false)}
  `)}
  ${tWires([[590, 143, 650, 113, 'scene'], [590, 150, 650, 403, 'address'], [870, 113, 940, 222, 'picture'], [870, 243, 940, 230, 'picture'], [870, 323, 940, 238, 'address'], [870, 403, 940, 246, 'address'], [870, 493, 940, 254, 'event'], [870, 323, 940, 418, 'address', 1], [870, 403, 940, 428, 'address', 1], [1170, 233, 1210, 280, 'picture'], [1170, 423, 1210, 290, 'picture', 1], [1340, 283, 1380, 283, 'picture']])}
  ${tBar(`Shot picture&nbsp;${xInst()}`)}
  ${tMenu(14, 52, 250, [['Instance', 'follows its master', 1, 'node'], ['Copy', 'its own from here on', 0, 'copy'], ['New master', 'into the universe\'s bundle', 0, 'package']])}
  ${xLanes(4)}
  ${uStatus('Chapter 3, scene 25, shot 25-5: no picture yet')}
  ${mk(1, 270, 66)}${mk(2, 346, 126)}${mk(3, 626, 76)}${mk(4, 626, 286)}${mk(5, 916, 196)}${mk(6, 916, 386)}${mk(7, 626, 456)}${mk(8, 1356, 246)}${mk(9, 1440, 440)}`));

/* ── U18: a story scene's blocking, made from the canon and an optional sketch ── */
const xSceneFace = `color-mix(in srgb,var(--sig-scene) 26%,var(--tool-ground))`;
add('U', 'U18', 'A story scene\'s blocking: made from the canon and an optional sketch', 'your words of 2026-12-07: "think this through with canonical input optional hand drawn sketch uploaded and output a 3d blocked scene", "yes redraw after yout thought it through", "ehat id the compare picture for? keep it simple" and, on the Inspector, "here the ui is not convincing. please make it more conclusive and less techy. and no duplicates", "the inspector shows the preview only ? is that enough? because that could be seen when just opening the shot or scene", "do we have multiple output spores? … a scene consisting of n many shots … in each shot slot we can run a slightly diffferent prompt but need to keep persistency to the others" and "redraw before i make decisions"; TRANSFORMS.md 3 (a scene from a script) and 6a; U11c, U12, U17; ticket #1173',
  ['the Inspector on a selected spore shows what is set here without making a copy: the values of the master\'s variables. For the prompt that is one line for each shot',
   'a wildcard spore: the canon of whatever story scene the canvas is used for. Here it is the script of story 25, with its five shots',
   'its sketches, a wildcard too, and optional: drawn by hand and uploaded for a shot. The canvas runs without one',
   'cast and set, from the Library',
   'the canon prompt, how we block, and the prompt. Its variables are the text boxes\' braces: {action} comes from each shot, {extra} is your own line for a shot',
   'the driver goes shot by shot into one scene: one output, however many shots. A shot\'s run writes only its own stretch, its camera and the figures\' moves in that time. By hand runs the shot picked on the timeline, or all of them in order',
   'or no driver: instructions for a designer, who blocks the scene by hand. A finished scene can also simply be uploaded',
   'the pick, by hand, and the one output: this slot, here the story scene\'s Blocking',
   'each run is a version here. The pick points at the one the slot holds'],
  () => uFrame(`
  ${tStage(`
    ${tSpore(370, 10, 210, 'This scene\'s canon', 'here: story 25, 5 shots', 'address', { icon: 'file' })}
    ${tSpore(370, 85, 210, 'Its sketches', 'here: one, for shot 25-2', 'picture', { icon: 'image', tag: 'optional' })}
    ${tSpore(370, 160, 210, 'Cast and set', 'PLF, the villager, Bergdorf', 'scene', { icon: 'cube' })}
    ${tSpore(370, 235, 210, 'Canon prompt', 'how we block: scale, eye lines', 'address', { icon: 'edit' })}
    ${tSpore(370, 310, 210, 'Prompt', '{action}. {extra}', 'address', { icon: 'edit', pick: true })}
    ${tEvent(370, 385, 210, 'By hand', 'the picked shot, or all')}
    ${tSpore(700, 150, 240, 'Driver', 'shot by shot, into one scene', 'scene', { icon: 'sparkles', tag: 'gen-AI' })}
    ${tSpore(700, 330, 240, 'Instructions', 'a brief for a designer, who blocks it', 'address', { icon: 'file' })}
    ${tPickSpore(1000, 160, 130, 'by hand')}
    ${tSpore(1180, 160, 210, 'This slot', 'here: story 25, Blocking', 'scene', { icon: 'cube' })}
    ${tVer(1000, 330, 'v1', '', false, { face: xSceneFace })}${tVer(1106, 330, 'v2', '', true, { face: xSceneFace })}${tVer(1212, 330, 'v3', '', false, { face: xSceneFace })}
  `)}
  ${tWires([[580, 93, 700, 214, 'address'], [580, 168, 700, 222, 'picture', 1], [580, 243, 700, 230, 'scene'], [580, 318, 700, 238, 'address'], [580, 393, 700, 246, 'address'], [580, 468, 700, 254, 'event'], [580, 318, 700, 413, 'address', 1], [940, 233, 1000, 240, 'scene'], [940, 413, 1000, 250, 'scene', 1], [1130, 243, 1180, 243, 'scene']])}
  ${tPoint(1065, 268, 1152, 378)}
  ${tBar(`Script to scene&nbsp;${xInst()}`)}
  ${tPanel(14, 58, 330, 290, tInspHead(), `<div class="label" style="margin:.1rem 0 .4rem">Prompt</div>
    <div class="label" style="margin:.2rem 0 .3rem">extra, for each shot</div>
    ${[['25-1', ''], ['25-2', 'PLF keeps left of the well'], ['25-3', ''], ['25-4', 'the villager never looks at him'], ['25-5', '']].map(([id, v], k) => `<div style="display:flex;gap:.5rem;align-items:center;min-height:1.95rem"><span class="muted" style="width:2.4rem;flex:none">${id}</span><div class="fld" style="flex:1;min-width:0;${k === 2 ? 'outline:2px solid var(--tool-text);outline-offset:1px;' : ''}">${v}</div></div>`).join('')}`)}
  ${xLanes(2)}
  ${uStatus('Chapter 3, scene 25, blocking: shot 25-3 picked')}
  ${mk(1, 0, 150)}${mk(2, 346, 56)}${mk(3, 346, 131)}${mk(4, 346, 206)}${mk(5, 346, 318)}${mk(6, 676, 196)}${mk(7, 676, 376)}${mk(8, 1156, 206)}${mk(9, 976, 426)}`));

/* ── U19: bundles, named sets of master canvases ── */
const xBundle = (name, n, open) => `<div class="fold ${open ? '' : 'shut '}label" style="margin-top:.55rem;white-space:nowrap">${name}<span style="flex:1"></span><span class="muted">${n}</span></div>`;
const xMaster = (name, makes, uses, o = {}) => `<div class="lrow ${o.sel ? 'sel' : ''}" style="min-height:30px;padding:0 .5rem;margin-left:1rem;gap:.6rem;border-radius:var(--editor-radius)">${ics('node', .85)}<span style="width:11rem;flex:none">${name}</span><span class="muted" style="flex:1;min-width:0">${makes}</span><span class="muted" style="width:5rem;flex:none;text-align:right">${uses}</span><span style="width:9.5rem;flex:none;display:flex;justify-content:flex-end">${o.start ? tChip('new slots start here', { c: 'var(--tool-text)' }) : ''}</span></div>`;
add('U', 'U19', 'Bundles: named sets of master canvases, kept across the universe', 'your words of 2026-12-07: "a bunch of \"master\" canvases we keep across the univers, in a bundle", "we need a mechanism to turn a canvas not just to an instance a clone but also a new master" and "bundles have to be definable. so we can organize them over time"; TRANSFORMS.md 6 (all spore canvases are in the Library); U11, U17; ticket #1173',
  ['the Library lists the canvases by bundle. A bundle is a named set of masters: the plus makes one, and a master is dragged from one bundle to another',
   'a master: what it makes, and in how many slots it is used',
   'for each kind of slot, one master of the bundle is where new slots start',
   'the Inspector on a bundle: its name, and which toons use it',
   'the shipped examples are a bundle too'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:1000px;height:520px;overflow:hidden;opacity:.35">${blockView()}</div>
  ${uBar()}
  ${xStory(-1)}
  ${tPanel(262, 58, 966, 506, dkHead('book', { name: 'Library', right: xPills(['Assets', 'Rigs', 'Modules', 'Canvases'], 3) }), `
    ${xBundle('Cat Pope noir', '5 masters', 1)}
    ${xMaster('Script to scene', 'a scene from a script', 'in 6 slots', { start: 1, sel: 1 })}
    ${xMaster('Sketch to scene', 'a scene from a sketch', 'in 1 slot')}
    ${xMaster('Shot picture', 'a picture from a scene', 'in 31 slots', { start: 1 })}
    ${xMaster('Scene to video', 'a video from a scene', 'in 6 slots', { start: 1 })}
    ${xMaster('Still to video', 'a video from a still', 'in 2 slots')}
    ${xBundle('Animatic, rough', '4 masters', 0)}
    ${xBundle('Shipped', '3 masters', 0)}
    <div style="position:absolute;left:.6rem;bottom:.6rem">${tBtn('New bundle')}</div>`)}
  ${tPanel(1240, 58, 346, 170, tInspHead(), `<div class="label" style="margin:.1rem 0 .4rem">Bundle</div>
    <div class="fld" style="margin-bottom:.4rem">Cat Pope noir</div>
    ${tRow('Used by', `<span class="kc">${ic('user')}Cat Pope</span>`)}`)}
  ${xLanes(-1)}
  ${uStatus('Library, canvases: Cat Pope noir')}
  ${mk(1, 240, 104)}${mk(2, 240, 136)}${mk(3, 1150, 164)}${mk(4, 1540, 150)}${mk(5, 240, 322)}`));
