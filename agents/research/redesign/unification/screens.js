/* Deck Editor Unification (epic #1069) – the screens. unification/draft.html loads this after lap 2's and lap 3's helpers.
   Drawn in the deck's own 1600-wide frame, scaled .9 like lap 2's deck screens; night first. The shots, their lengths and the place are
   sb-25's (Cat Pope · chapter 3); figures, keys, curves and lens names are made up for the picture. */
Object.assign(SECTIONS, { U: 'U · One editor: the story in the deck editor (#1069)' });

const uFrame = (body) => `<div class="abs" data-theme="${WS_TH}" style="left:0;top:0;width:1600px;height:951px;transform:scale(.9);transform-origin:0 0;background:var(--tool-ground);overflow:hidden">${body}</div>`;
const uBar = (o = {}) => deckBarNew({ tabs: [['film', 'Chapter 3'], ['user', 'catpope']], wsNames: ['Scene', 'Rigging', 'Show', 'Story'], wsOn: 3, ...o });
const uStatus = (msg) => `<div class="abs" style="left:8px;right:8px;top:917px;display:flex;z-index:40"><span class="kp status" style="flex:1;justify-content:space-between;padding:0 .7rem"><span><span class="sdot"></span>${msg}</span><span>asio 48000 Hz <span class="muted">|</span> <span class="sdot" style="margin:0"></span>0 <span class="sdot" style="background:var(--tool-warn);border-color:var(--tool-warn);margin:0"></span>2</span></span></div>`;

/* the timeline: t (s) → px, in the 1600 frame */
const UK = 16.6, UX = 168;
const uSecs = (() => { let t = 0; return S25.slice(0, 5).map(([id, asp, w, st, len]) => { const d = parseFloat(len), r = { id: id.replace('sb-', ''), st, a: t, b: t + d }; t += d; return r; }); })();
const uText = ['', '', 'PLF geht durch das Dorf. Niemand. Nur Rauch aus einem Kamin.'];
/* a shot's preview on its clip: the furthest state it has */
const uFace = ({ st }, k, w, h) => st === 'blocked' ? `<span style="position:absolute;inset:0;background:#fff"></span>${[...Array(Math.ceil(w / (h * .62)))].map((_, i) => `<span style="position:absolute;left:${i * h * .62}px;top:0;width:${h * .62 - 1}px;height:100%;overflow:hidden;border-right:1px solid #bbb">${schem(h * .62, h, k ? 70 : 0)}</span>`).join('')}`
  : st === 'sketched' ? `<span style="position:absolute;inset:0;background:repeating-linear-gradient(135deg,transparent 0 7px,color-mix(in srgb,var(--tool-text) 9%,transparent) 7px 8px)"></span>`
  : st === 'made' ? `<span style="position:absolute;inset:0;background:linear-gradient(160deg,color-mix(in srgb,var(--sig-picture) 38%,var(--tool-ground)),color-mix(in srgb,var(--sig-scene) 24%,var(--tool-ground)))"></span>`
  : `<span style="position:absolute;left:.5rem;right:.5rem;top:1.35rem;font-size:.8rem;line-height:1.35;color:var(--tool-muted)">${uText[k] || ''}</span>`;
const uClip = (s, k, y, h, pick) => { const w = (s.b - s.a) * UK - 3, dark = s.st === 'blocked';
  return `<div class="abs" style="left:${UX + s.a * UK}px;top:${y}px;width:${w}px;height:${h}px;border:${pick ? '2px solid var(--tool-text)' : '1px solid var(--tool-line)'};border-radius:.4rem;overflow:hidden;background:var(--tool-control)">${uFace(s, k, w, h)}<span style="position:absolute;left:.4rem;top:.2rem;padding:0 .35rem;border-radius:.6rem;font-size:var(--editor-label);white-space:nowrap;${dark ? 'background:#fff;color:#111' : 'color:var(--tool-text);text-shadow:var(--tool-halo)'}">${s.id} <span style="opacity:.65">· ${ST[s.st]}</span></span></div>`; };
const uLane = (y, h, name, o = {}) => `<div class="abs" style="left:30px;top:${y}px;width:${UX - 40}px;height:${h}px;display:flex;align-items:center;gap:.3rem;font-size:var(--editor-small);${o.d ? `padding-left:${o.d}rem;` : ''}${o.muted ? 'color:var(--tool-muted)' : ''}">${o.fold === undefined ? '' : `<span class="fold ${o.fold ? '' : 'shut'}" style="height:auto;margin:0 -.2rem 0 -.3rem"></span>`}<span style="flex:1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${name}</span>${o.eye === false ? '' : qi('eye', { muted: true })}</div>${o.line === false ? '' : `<span class="abs" style="left:${UX}px;right:14px;top:${y + h}px;height:1px;background:var(--tool-line);opacity:.6"></span>`}`;
/* a key: a small diamond on its time; picked = filled in the text colour with a ring */
const uKey = (t, y, o = {}) => `<span class="abs" style="left:${UX + t * UK - 5}px;top:${y - 5}px;width:10px;height:10px;transform:rotate(45deg);border:1.5px solid ${o.c || 'var(--tool-text)'};background:${o.pick ? 'var(--tool-text)' : o.fill ? (o.c || 'var(--tool-text)') : 'var(--tool-ground)'};${o.pick ? 'box-shadow:0 0 0 3px color-mix(in srgb,var(--tool-text) 30%,transparent);' : ''}z-index:3"></span>`;
const uSpan = (t0, t1, y, c = 'var(--tool-muted)') => `<span class="abs" style="left:${UX + t0 * UK}px;top:${y}px;width:${(t1 - t0) * UK}px;height:1px;background:${c};opacity:.7"></span>`;
const uKeys = (y, ts, o = {}) => ts.map((t, i) => (i ? uSpan(ts[i - 1], t, y, o.c) : '') + uKey(t, y, { c: o.c, pick: o.pick === i, fill: o.fill })).join('');
const uRuler = (y) => `<div class="abs" style="left:${UX}px;right:14px;top:${y}px;height:20px;border-bottom:1px solid var(--tool-line)">${[0, 10, 20, 30, 40, 50, 60, 70, 80].map(s => `<span class="abs muted mono" style="left:${s * UK + 4}px;top:1px;font-size:var(--editor-label)">${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}</span><span class="abs" style="left:${s * UK}px;top:11px;width:1px;height:9px;background:var(--tool-line)"></span>`).join('')}${uSecs.slice(1).map(s => `<span class="abs" style="left:${s.a * UK}px;top:15px;width:1px;height:5px;background:var(--tool-text)"></span>`).join('')}</div>`;
const uHead = (t, y0, y1) => `<span class="abs" style="left:${UX + t * UK}px;top:${y0}px;height:${y1 - y0}px;width:1.5px;background:var(--tool-text);z-index:5"></span><span class="abs" style="left:${UX + t * UK - 5}px;top:${y0 - 2}px;border:6px solid transparent;border-top:8px solid var(--tool-text);z-index:5"></span>`;
const uTransport = (o = {}) => `<div style="position:absolute;left:14px;right:14px;top:34px;height:34px;display:flex;align-items:center;gap:.6rem">${qi('play')}<span class="mono">0:24.6</span><span class="muted mono">/ 1:24.2</span><span class="muted small" style="margin-left:.6rem">bar 13 · beat 2</span><span style="flex:1"></span>${o.mid || ''}<span style="flex:1"></span><span class="kp" style="--kit-h:1.7rem;height:2.2rem">${['Time', 'Beats', 'Both'].map(n => uTool(n, { on: n === (o.ruler || 'Time') })).join('')}</span><span class="fld quiet sel" style="height:1.7rem">Snap: beats</span><span class="rng"></span></div>`;
/* a curve drawn through keys [t, v 0..1] with Bezier handles; y0..y1 the lane */
const uCurve = (pts, y0, y1, c, o = {}) => { const X = (t) => UX + t * UK, Y = (v) => y1 - 6 - v * (y1 - y0 - 12); let d = `M${X(pts[0][0])} ${Y(pts[0][1])}`, hs = '';
  for (let i = 1; i < pts.length; i++) { const [t0, v0] = pts[i - 1], [t1, v1, mode] = pts[i], dx = (t1 - t0) * (o.ease ?? .42);
    if (mode === 'step') d += ` H${X(t1)} V${Y(v1)}`; else if (mode === 'lin') d += ` L${X(t1)} ${Y(v1)}`; else d += ` C${X(t0 + dx)} ${Y(v0)}, ${X(t1 - dx)} ${Y(v1)}, ${X(t1)} ${Y(v1)}`;
    if (o.handles === i) hs = `<line x1="${X(t1 - dx)}" y1="${Y(v1)}" x2="${X(t1 + dx * .8)}" y2="${Y(v1)}" stroke="var(--tool-text)" stroke-width="1"/><circle cx="${X(t1 - dx)}" cy="${Y(v1)}" r="3.5" fill="var(--tool-ground)" stroke="var(--tool-text)" stroke-width="1.3"/><circle cx="${X(t1 + dx * .8)}" cy="${Y(v1)}" r="3.5" fill="var(--tool-ground)" stroke="var(--tool-text)" stroke-width="1.3"/>`; }
  return `<svg class="abs" style="left:0;top:0;width:1600px;height:951px;pointer-events:none;z-index:2" viewBox="0 0 1600 951"><path d="${d}" fill="none" stroke="${c}" stroke-width="${o.w || 1.6}" ${o.dash ? 'stroke-dasharray="4 4"' : ''} opacity="${o.op || 1}"/>${hs}</svg>` + (o.keys === false ? '' : pts.map(([t, v], i) => uKey(t, Y(v), { c, pick: o.pick === i, fill: !o.hollow })).join('')); };

/* the Shots filmstrip (lap 2 C3): the chapter's shots in order, each drawn in the furthest state it has */
const uStripRow = ({ id, st }, k, pick) => `<div class="lrow" style="gap:.55rem;min-height:44px;padding:0 .35rem;border-radius:var(--editor-radius);${pick ? 'background:var(--tool-selected);' : ''}"><span style="position:relative;flex:none;width:68px;height:40px;border:1px solid var(--tool-line);border-radius:.3rem;overflow:hidden;background:var(--tool-ground)">${uFace({ st }, k, 68, 40).replace('top:1.35rem;font-size:.8rem', 'top:.25rem;font-size:.55rem')}</span><span style="flex:1;min-width:0"><span style="display:block">${id}</span><span class="muted" style="font-size:var(--editor-label)">${ST[st]}</span></span><span class="muted mono" style="font-size:var(--editor-label)">${(uSecs[k].b - uSecs[k].a).toFixed(1)} s</span></div>`;
const uShots = (x, y, w, h) => `<div class="fp" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px">${dkHead('film', { name: 'Story' })}<div class="bd" style="font-size:var(--editor-small)"><div style="display:flex;margin:0 0 .45rem"><span class="kp" style="--kit-h:1.5rem;height:1.9rem;font-size:var(--editor-label)">${uTool('Canon', { on: true })}${uTool('Webtoon')}${uTool('Experience')}${uTool('Show')}</span></div><div class="fold label" style="white-space:nowrap;overflow:hidden">Cat Pope</div><div class="fold label" style="white-space:nowrap;overflow:hidden;margin-left:.4rem">Season 1</div><div class="fold label" style="white-space:nowrap;overflow:hidden;margin-left:.8rem">Chapter 3</div><div class="fold shut label" style="white-space:nowrap;overflow:hidden;margin-left:1.1rem">24 &nbsp;Die Fahrt</div><div class="fold label" style="white-space:nowrap;overflow:hidden;margin-left:1.1rem">25 &nbsp;Winterliches Bergdorf</div>${uSecs.map((s, k) => uStripRow(s, k, k === 1)).join('')}<div class="fold shut label" style="white-space:nowrap;overflow:hidden;margin-left:1.1rem">26 &nbsp;Hinter der Wegkreuzung</div><div style="position:absolute;left:.5rem;right:.5rem;bottom:.5rem">${treeFoot()}</div></div></div>`;

/* the Inspector on the picked shot: its slot (lap 3 L3 – a file, an upload or a spore generator), its states as layers (S1), its camera */
const uInspector = (x, y, w, h) => `<div class="fp" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px">${dkHead('sliders', { tabs: `<span class="tab on">Inspector</span><span class="tab">Spores</span><span class="tab">Log</span>` })}<div class="bd" style="font-size:var(--editor-small)">
  <div class="label" style="margin:.1rem 0 .35rem">Shot · 25-2</div>
  <div style="display:flex;gap:.6rem;align-items:flex-start"><div class="slot" style="position:relative;flex:none;width:86px;height:98px;border-style:solid;border-color:var(--tool-line);overflow:hidden;background:repeating-linear-gradient(135deg,transparent 0 7px,color-mix(in srgb,var(--tool-text) 9%,transparent) 7px 8px)"><span class="label">take t1</span></div>
    <div style="flex:1;min-width:0"><div class="fld" style="margin-bottom:.4rem">${ic('film')}take t1<span style="flex:1"></span><span class="muted">11.5 s</span></div><span class="kc">${ic('sparkles')}generator · noir still</span><div class="muted" style="margin-top:.45rem;line-height:1.4">3 takes to pick from</div></div></div>
  <div class="label" style="margin:.8rem 0 .2rem">Canon</div>
  ${layerRow('Script', 'PLF steigt aus. Es war bitterkalt.')}${layerRow('Blocking', 'the canon\'s scene · 2 figures')}${layerRow('Sketch', 'take t1 · hand camera', { sel: true })}${layerRow('Still', '–', { none: true })}${layerRow('Song', 'demo · phone recording')}
  <div class="label" style="margin:.6rem 0 .2rem">Storyfronts</div>
  ${layerRow('Webtoon', '2 scenes · 3 slices')}${layerRow('Experience', '–', { none: true })}${layerRow('Show', '1 scene · row 2')}
  <div class="label" style="margin:.6rem 0 .3rem">Camera · wide</div><div style="display:flex;gap:.4rem"><div class="fld sel" style="flex:1">35 mm</div><div class="fld sel" style="flex:1">tilt down · 2 bars</div></div></div></div>`;

const uCamKeys = [19.9, 23.2, 27.6, 31.4], uPlfKeys = [19.9, 25.1, 31.4];

add('U', 'U1', 'The Story workspace in the deck editor: a story scene and its representations', 'your words of 2026-12-02 (canon, storyfront, the chapter as root, "The canon\'s scene") · U3, the schema ·the deck editor today (lap2 assets/deck: bar, floating panels, the 3D stage, the DOP) · lap 3 S1–S3 (decided, drawn for the creator) · lap 2 C3 (the Shots filmstrip) · EDITOR-UNIFICATION.md',
  ['Story is a fourth workspace of the deck editor, beside Scene · Rigging · Show (your word of 2026-12-02: "Yes, Story"); the chapter is the open item and the story\'s root',
   'the stage is the picked representation – here the blocking, a scene, in the blocking look; its cameras live here and a shot points at one – "through the camera" beside it. The pills switch how the scene is drawn: blocking, previs or detail. The same choice is saved with a pick, for what the audience gets (your word of 2026-12-03: "Yes, both")',
   'the timeline holds the chapter: the story scenes in reading order, the open one\'s shots as previews, each in its furthest state',
   'the keys of the open representation, a row per entity that moves; the picked row opens as a curve. The ruler shows time, beats or both, and snapping follows it',
   'the Story panel is the tree – toon, season, chapter, story scenes – and under the open story scene its representations, one list in any medium; the star is the canon mark. The filter is one icon in the tree\'s footer – the same in every tree of the editor, its entries filled from what the context holds (your words of 2026-12-03); here it is open: all, the origin, what a storyfront picks, or one type. The Inspector: what this representation is based on, what is based on it, who picks it',
   'the song and the video are representations that play in time: they lie under the shots as lanes. A video is one kind, whatever made it (TRANSFORMS.md, 2026-12-03)',
   'going in and out: right-click "Go inside" on a thing, right-click on empty timeline space "Go outside" – your words. The deck editor has no right-click menu today; it comes with this',
   'the video lane – your words of 2026-12-02: "i am missing a rendered video lane", and of 2026-12-03: "for me both are just video files the origin should be clear by based". Its clip says what it was made from and on which canvas; the empty stretch is a slot with its buttons, the last one creates a spore canvas (U11)',
   'the creator shows this same workspace through wasm, as it shows the Spores canvas today; no Svelte copy'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:790px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Blocking ★ · shot 25-2')}
  ${uGoal(0)}
  <div class="abs" style="left:520px;width:420px;top:60px;display:flex;justify-content:center;z-index:30">${toolbar([tgroup(['pointer', 'expand', 'refresh'], 0), tgroup(['users', 'film', 'zap']), tgroup(['eye', 'grid']), tgroup(['search', 'plus', 'full'])])}</div>
  <div class="abs" style="left:1040px;top:58px;width:226px;height:512px;border-left:1px solid var(--tool-line);background:var(--tool-ground)">${cellName(8, 6, 'Through the camera')}<div class="abs" style="left:38px;top:44px;width:150px;height:447px;overflow:hidden;background:#fff;border:1px solid var(--tool-line)">${schem(150, 447)}</div></div>
  ${uReps(0, uRepList('Blocking'))}
  ${uFilterMenu(150, 296)}
  ${uInsp('Blocking · a scene', `
    ${uLbl('This representation')}
    ${layerRow('★ Canon', 'others start from it', { sel: true })}${layerRow('Based on', 'the script')}${layerRow('Rendering', 'blocking')}
    ${uLbl('Based on this')}
    ${layerRow('Deck scene', '1 key overwritten')}${layerRow('Webtoon scene 1', '2 overwritten · 1 marked')}${layerRow('Video', 'made by Story 25 render, run 7')}
    ${uLbl('Picked by')}
    ${layerRow('–', 'no storyfront', { none: true })}
    ${uLbl('Shot 25-2 · camera wide')}<div style="display:flex;gap:.4rem"><div class="fld sel" style="flex:1">35 mm</div><div class="fld sel" style="flex:1">tilt down · 2 bars</div></div>`)}
  <div class="fp" style="left:14px;top:578px;width:1572px;height:330px">${dkHead('clock', { name: 'Timeline' })}
    ${uTransport()}</div>
  <div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">
  ${uRuler(650)}
  ${uLane(672, 20, 'Scenes', { eye: false })}<div class="abs" style="left:${UX}px;top:674px;width:${uSecs[4].b * UK - 3}px;height:16px;border:1px solid var(--tool-line);border-radius:.35rem;background:color-mix(in srgb,var(--sig-scene) 22%,var(--tool-ground));font-size:var(--editor-label);line-height:15px;padding:0 .5rem;box-sizing:border-box;display:flex;justify-content:space-between"><span>▾ 25 · Winterliches Bergdorf</span><span class="muted">◂ 24 &nbsp;·&nbsp; 26 ▸</span></div>
  ${uLane(694, 52, 'Shots', { fold: undefined })}${uSecs.map((s, k) => uClip(s, k, 696, 48, k === 1)).join('')}
  ${uLane(748, 26, 'Keys · blocking', { fold: true, eye: false, line: false })}
  ${uLane(774, 24, 'camera wide', { d: 1.1 })}${uKeys(786, uCamKeys, { pick: 1 })}${uKeys(786, [0, 6.4, 19.9], {})}${uKeys(786, [56.7, 63, 71], {})}
  ${uLane(798, 24, 'PLF', { d: 1.1 })}${uKeys(810, uPlfKeys)}${uKeys(810, [2.5, 11, 17], {})}${uKeys(810, [71, 78, 84.2], {})}
  ${uLane(822, 36, 'distance', { d: 2.2, muted: true, eye: false })}
  ${uCurve([[19.9, .2], [23.2, .78], [27.6, .55], [31.4, .12]], 824, 858, 'var(--sig-control)', { pick: 1, handles: 1 })}
  ${uLane(860, 20, 'Video', { line: false })}<div class="abs" style="left:${UX}px;top:862px;width:${31.4 * UK - 3}px;height:16px;box-sizing:border-box;border:1px solid var(--tool-line);border-radius:.3rem;overflow:hidden;background:repeating-linear-gradient(90deg,color-mix(in srgb,var(--sig-picture) 34%,var(--tool-ground)) 0 22px,color-mix(in srgb,var(--sig-picture) 20%,var(--tool-ground)) 22px 24px);font-size:var(--editor-label);line-height:14px;padding:0 .4rem;text-shadow:var(--tool-halo)">v7, made from the blocking v6 by Story 25 render, run 7</div><div class="abs muted" style="left:${UX + 31.4 * UK}px;top:862px;width:${25.3 * UK - 3}px;height:16px;box-sizing:border-box;border:1px dashed var(--tool-line);border-radius:.3rem;font-size:var(--editor-label);line-height:14px;padding:0 .4rem;display:flex;align-items:center;gap:.6rem">${ics('upload', .7)}${ics('book', .7)}${ics('node', .7)}<span>the slot: upload, Library, new spore canvas</span></div>${uLane(880, 20, 'Song', { muted: true, line: false })}<div class="abs" style="left:${UX}px;top:882px;width:${56.9 * UK}px;height:16px;border:1px solid var(--tool-line);border-radius:.35rem;overflow:hidden;opacity:.6">${wave(190, 'var(--sig-audio)')}</div>
  ${uHead(24.6, 652, 900)}</div>
  ${uStatus('Chapter 3 · scene 25 · blocking · draft saved')}
  <div class="abs" style="left:800px;top:736px;width:200px;z-index:35;border:1px solid var(--tool-line);border-radius:.6rem;background:var(--tool-ground);padding:.25rem;font-size:var(--editor-small)"><div class="lrow sel" style="min-height:1.7rem;padding:0 .55rem;display:flex;align-items:center;background:var(--tool-selected);border-radius:.4rem"><span style="flex:1">Go inside</span><span class="muted mono" style="font-size:var(--editor-label)">Enter</span></div><div class="lrow" style="min-height:1.7rem;padding:0 .55rem;display:flex;align-items:center"><span style="flex:1">Go outside</span><span class="muted mono" style="font-size:var(--editor-label)">Exit</span></div></div>
  ${mk(1, 1142, 14)}${mk(2, 640, 300)}${mk(3, 0, 700)}${mk(4, 0, 778)}${mk(5, 262, 262)}${mk(6, 0, 884)}${mk(7, 1008, 740)}${mk(8, 124, 858)}`));

/* U2: the timeline taken full – the keyframe layer as curves, and the curve tools */
const uTool = (name, o = {}) => `<span class="kt ${o.on ? 'on' : ''}" style="${o.on ? 'background:var(--tool-selected);' : ''}">${name}</span>`;
const uTrack = (y, name, val, o = {}) => `<div class="lrow ${o.sel ? 'sel' : ''}" style="position:absolute;left:22px;top:${y}px;width:${UX - 34}px;min-height:26px;height:26px;padding:0 .4rem 0 ${.4 + (o.d || 0)}rem;border-radius:var(--editor-radius);font-size:var(--editor-small);gap:.35rem;${o.muted ? 'color:var(--tool-muted);' : ''}">${o.c ? `<span style="flex:none;width:.55rem;height:.55rem;border-radius:50%;background:${o.c}"></span>` : ''}<span style="flex:1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${name}</span><span class="mono muted" style="font-size:var(--editor-label)">${val || ''}</span></div>`;
const uBeats = (y) => `<span class="abs muted" style="left:30px;top:${y + 3}px;font-size:var(--editor-label)">bars · 120 bpm</span><div class="abs" style="left:${UX}px;right:14px;top:${y}px;height:18px;border-bottom:1px solid var(--tool-line)">${[...Array(43)].map((_, i) => `<span class="abs" style="left:${i * 2 * UK}px;top:${i % 4 ? 12 : 8}px;width:1px;height:${i % 4 ? 6 : 10}px;background:var(--tool-line)"></span>${i % 4 ? '' : `<span class="abs muted mono" style="left:${i * 2 * UK + 4}px;top:1px;font-size:var(--editor-label)">${i + 1}</span>`}`).join('')}</div>`;
const uDense = (t0, t1, n, y0, y1, c) => { const pts = [...Array(n)].map((_, i) => { const u = i / (n - 1); return [t0 + (t1 - t0) * u, .5 + .32 * Math.sin(u * 5.2) + .07 * Math.sin(i * 2.9) + .04 * Math.sin(i * 7.3)]; });
  return pts.map(([t, v]) => `<span class="abs" style="left:${UX + t * UK - 2}px;top:${y1 - 6 - v * (y1 - y0 - 12) - 2}px;width:4px;height:4px;transform:rotate(45deg);background:${c};opacity:.55;z-index:2"></span>`).join(''); };

add('U', 'U2', 'The one timeline: a representation\'s keys over its base\'s, curves and their tools', 'your words of 2026-12-02: "start from the canon … a certain overwrite mentality" · "Single keys" · "Holds, with a mark" · "Setting per kind" · "syncronised bpm beat counts at any timeline interpretation" ·deck code: Bezier and easing only inside the camera (deck/space/src/space/dop: track.rs bezier, warp · moves.rs · take.rs keys); no curve type, no curve editor, no timeline widget in deck-kit · your words: "timelines and bezier curves … a few tools for curve interpolation and normalisation"',
  ['the timeline taken full, here on webtoon scene 1 of story scene 25, based on the blocking; time and beats both on the ruler, snapping to the one in use (a switch Time · Beats · Both, opening on Both – agreed 2026-12-02)',
   'tracks at the left are the scene tree – any entity, every field its Inspector shows; a representation starts from its base\'s keys',
   'single keys are overwritten: a hollow key is taken from the base, a filled one is overwritten here, the dashed curve is the base\'s; a dot marks a key whose base key changed or went – yours holds, until you clear the mark: take the base\'s, or keep mine',
   'the modes Step · Linear · Bezier · Ease and the tools Normalise, Reduce, Smooth, Retime',
   'a representation adds entities with their own independent keys (a speech bubble here); a handheld take is a curve like any other, reduced',
   'when its base advances a representation takes the changes by a setting per kind: follow, ask me, never – "it follows" is the default. Five kinds: pieces, keys, cameras, script, timing. The pills at the top say whose keys you see: the base\'s, or this scene\'s over them'],
  () => uFrame(`
  ${uBar()}
  <div class="abs" style="left:0;top:50px;width:1600px;height:901px;backdrop-filter:blur(6px)"></div>
  <div class="fp" style="left:14px;top:58px;width:1572px;height:850px">${dkHead('clock', { name: 'Timeline' })}
    ${uTransport({ ruler: 'Both', mid: `<span class="kp" style="--kit-h:1.7rem;height:2.2rem">${uTool('★ Blocking')}${uTool('Webtoon scene 1', { on: true })}</span><span class="kp" style="--kit-h:1.7rem;height:2.2rem">${uTool('Step')}${uTool('Linear')}${uTool('Bezier', { on: true })}${uTool('Ease')}</span><span class="kp" style="--kit-h:1.7rem;height:2.2rem">${uTool('Normalise')}${uTool('Reduce')}${uTool('Smooth')}${uTool('Retime')}</span>` })}</div>
  <div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">
  ${uRuler(132)}${uBeats(152)}
  ${uLane(172, 36, 'Shots')}${uSecs.map((s, k) => uClip(s, k, 174, 32, k === 1)).join('')}
  ${uLane(208, 22, 'Slices', { eye: false })}${[0, 3].map(k => [0, 1, 2].map(i => { const w = (uSecs[k].b - uSecs[k].a) * UK / 3; return `<span class="abs" style="left:${UX + uSecs[k].a * UK + i * w}px;top:211px;width:${w - 3}px;height:16px;border:1px solid var(--tool-line);border-radius:.3rem;background:linear-gradient(160deg,color-mix(in srgb,var(--sig-picture) 38%,var(--tool-ground)),color-mix(in srgb,var(--sig-scene) 24%,var(--tool-ground)))"></span>`; }).join('')).join('')}
  ${uSecs.slice(1).map(s => `<span class="abs" style="left:${UX + s.a * UK - 1}px;top:232px;height:660px;width:1px;background:var(--tool-line);opacity:.7"></span>`).join('')}
  <div class="abs label" style="left:26px;top:244px">camera wide</div>
  ${uTrack(264, 'distance', '4.82 m', { c: 'var(--sig-control)', sel: true, d: .6 })}${uTrack(292, 'height', '1.60 m', { c: 'var(--sig-picture)', d: .6 })}${uTrack(320, 'pan', '−12°', { c: 'var(--sig-clock)', d: .6 })}${uTrack(348, 'focal length', '35 mm', { c: 'var(--sig-event)', d: .6 })}${uTrack(376, 'focus', 'PLF', { muted: true, d: .6 })}
  <div class="abs label" style="left:26px;top:406px">PLF</div>
  ${uTrack(422, 'place', '−0.4 · 6.2', { c: 'var(--sig-scene)', d: .6 })}${uTrack(448, 'pose', 'stands', { muted: true, d: .6 })}
  ${uTrack(474, 'villager', 'no keys', { muted: true })}
  <div class="abs label" style="left:26px;top:508px">hand camera · take t1</div>
  ${uTrack(528, 'path', '412 keys → 6', { c: 'var(--sig-audio)', d: .6 })}
  <div class="abs label" style="left:26px;top:572px">Lights</div>${uTrack(590, 'key · low sun', 'no keys', { muted: true })}
  <div class="abs label" style="left:26px;top:632px">Place</div>${uTrack(650, 'Winterliches Bergdorf', 'no keys', { muted: true })}
  <div class="abs label" style="left:26px;top:700px">Added in this scene</div>${uTrack(718, 'bubble 1', 'own keys', { c: 'var(--sig-vote)', d: .6 })}
  ${uCurve([[36, .25], [44, .7], [52, .4]], 690, 880, 'var(--sig-vote)', { w: 1.6 })}
  <div class="abs small muted" style="left:${UX + 36 * UK}px;top:850px">bubble 1: added in this scene, its own keys</div>
  <span class="abs" style="left:${UX}px;right:14px;top:500px;height:1px;background:var(--tool-line)"></span>
  ${[.25, .5, .75].map(v => `<span class="abs" style="left:${UX}px;right:14px;top:${490 - 6 - v * 228}px;height:1px;background:var(--tool-line);opacity:.35"></span>`).join('')}
  ${uCurve([[0, .5], [6.4, .5, 'lin'], [19.9, .2], [23.2, .78], [27.6, .55], [31.4, .12], [56.7, .12, 'step'], [63, .6], [71, .3]], 250, 490, 'var(--sig-control)', { keys: false, dash: true, op: .55, w: 1.2 })}
  ${uCurve([[0, .5], [6.4, .5, 'lin'], [19.9, .2], [23.2, .6], [27.6, .55], [31.4, .12], [56.7, .12, 'step'], [63, .82], [71, .3]], 250, 490, 'var(--sig-control)', { keys: false, handles: 3, w: 2 })}
  ${[[0, .5], [6.4, .5], [19.9, .2], [27.6, .55], [31.4, .12], [56.7, .12], [71, .3]].map(([t, v]) => uKey(t, 484 - v * 228, { c: 'var(--sig-control)' })).join('')}${uKey(23.2, 484 - .6 * 228, { pick: true })}${uKey(63, 484 - .82 * 228, { c: 'var(--sig-control)', fill: true })}<span class="abs" style="left:${UX + 63 * UK - 3}px;top:${484 - .82 * 228 - 16}px;width:6px;height:6px;border-radius:50%;background:var(--tool-warn);z-index:4"></span><div class="abs" style="left:${UX + 63 * UK + 14}px;top:${484 - .82 * 228 - 34}px;z-index:6"><span class="kp status" style="padding:0 .5rem;gap:.4rem"><span class="kc">take the blocking's</span><span class="kc">keep mine</span></span></div>
  ${uCurve([[0, .7], [19.9, .7, 'lin'], [31.4, .42], [56.7, .42, 'lin'], [71, .66]], 250, 490, 'var(--sig-picture)', { op: .7, w: 1.2, hollow: true })}
  ${uCurve([[19.9, .34], [25.1, .46, 'lin'], [31.4, .9]], 250, 490, 'var(--sig-scene)', { op: .7, w: 1.2, hollow: true })}
  ${uCurve([[19.9, .3], [31.4, .3, 'step'], [45.2, .62, 'step'], [56.7, .62, 'step']], 250, 490, 'var(--sig-event)', { op: .6, w: 1.2, hollow: true })}
  ${uDense(19.9, 31.4, 70, 516, 880, 'var(--sig-audio)')}
  ${uCurve([[19.9, .5], [22.2, .78], [24.5, .78], [26.8, .5], [29.1, .23], [31.4, .22]], 516, 880, 'var(--sig-audio)', { w: 2, ease: .36, hollow: true })}
  <div class="abs small muted" style="left:${UX + 32.2 * UK}px;top:560px;line-height:1.5;width:300px">Reduce: the take's 412 recorded keys (faint) become 6 keys with Bezier handles; the path stays inside the tolerance.</div>
  <div class="abs" style="left:${UX + 23.2 * UK + 14}px;top:304px;z-index:6"><span class="kp status" style="padding:0 .6rem;gap:.5rem"><span class="mono">0:23.2</span><span class="mono">5.30 m</span><span class="muted">Bezier · overwritten · the blocking's 6.10 m</span></span></div>
  ${uHead(24.6, 134, 892)}</div>
  ${uStatus('Chapter 3 · scene 25 · webtoon scene 1 · draft saved')}
  ${mk(1, 0, 150)}${mk(2, 0, 262)}${mk(3, 520, 330)}${mk(4, 1010, 68)}${mk(5, 150, 740)}${mk(6, 1166, 566)}
  <div class="fp" style="left:1196px;top:566px;width:330px;height:266px;z-index:30">${dkHead('sliders', { name: 'Webtoon scene 1 · from the blocking ★' })}<div class="bd" style="font-size:var(--editor-small)">${[['pieces', 'follow'], ['keys', 'ask me'], ['cameras', 'never'], ['script', 'follow'], ['timing', 'follow']].map(([k, v]) => `<div style="display:flex;align-items:center;gap:.5rem;margin:.25rem 0"><span style="flex:1">${k}</span><div class="fld sel" style="width:8rem">${v}</div></div>`).join('')}<div class="muted" style="margin-top:.5rem;line-height:1.4">the blocking is 2 changes ahead &nbsp;<span class="kc">Review</span></div></div></div>
  <div class="abs small" style="left:${UX + 32.2 * UK}px;top:640px;width:330px;line-height:1.5;z-index:30;color:var(--tool-muted)">hollow key: taken from the base · filled: overwritten here · dashed curve: the base's · dot: the base changed under your key</div>`));

/* (U2's card of 2026-12-01 – what the keyframe layer holds first – is answered and folded into the legend:
   any entity of the scene tree, every Inspector field) */

/* U3: a schema, not a screen – how stories, sections, scenes, shots, slices and shows hold each other, and what a pick lays on the timeline.
   Read from the code: Chapter.groups → slices (Slice.shot) · the storyboard's scenes (a place, a light) → groups → shots · a show's row fires
   a scene and picks a camera shot. The links section → scene and shot → camera shot are the proposal. */
const uBox = (x, y, w, h, kind, name, o = {}) => `<div class="abs" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;box-sizing:border-box;border:${o.pick ? '2px solid var(--tool-text)' : '1px solid var(--tool-line)'};border-radius:.5rem;background:var(--tool-control);padding:.3rem .6rem;overflow:hidden;${o.muted ? 'opacity:.55;' : ''}"><div class="label" style="display:flex;align-items:center;gap:.35rem;white-space:nowrap">${o.c ? `<span style="flex:none;width:.5rem;height:.5rem;border-radius:50%;background:${o.c}"></span>` : ''}${kind}</div><div style="font-size:var(--editor-small);white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${name}</div>${o.body || ''}</div>`;
const uChip = (s, k, x, y, w, h, o = {}) => `<div class="abs" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;box-sizing:border-box;border:${o.pick ? '2px solid var(--tool-text)' : '1px solid var(--tool-line)'};border-radius:.4rem;overflow:hidden;background:var(--tool-control)">${o.face ?? uFace(s, k, w, h).replace('top:1.35rem;font-size:.8rem', 'top:1.2rem;font-size:.55rem')}<span style="position:absolute;left:.3rem;top:.15rem;padding:0 .3rem;border-radius:.6rem;font-size:var(--editor-label);white-space:nowrap;${s.st === 'blocked' && o.face === undefined ? 'background:#fff;color:#111' : 'color:var(--tool-text);text-shadow:var(--tool-halo)'}">${o.name ?? `${s.id} <span style="opacity:.65">· ${ST[s.st]}</span>`}</span></div>`;
const uArrows = (list) => `<svg class="abs" style="left:0;top:0;width:1600px;height:951px;pointer-events:none;z-index:4" viewBox="0 0 1600 951"><defs><marker id="uah" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" fill="var(--tool-text)"/></marker></defs>${list.map(([d, dash]) => `<path d="${d}" fill="none" stroke="var(--tool-text)" stroke-width="1.3" opacity=".8" ${dash ? 'stroke-dasharray="5 4"' : ''} marker-end="url(#uah)"/>`).join('')}</svg>`;
const uNote = (x, y, w, text, o = {}) => `<div class="abs muted" style="left:${x}px;top:${y}px;width:${w}px;font-size:var(--editor-label);line-height:1.4;${o.right ? 'text-align:right;' : ''}z-index:5">${text}</div>`;
const uTree = (rows) => rows.map(([name, c]) => `<div style="display:flex;align-items:center;gap:.35rem;height:1.45rem;font-size:var(--editor-small)">${c ? `<span style="width:.5rem;height:.5rem;border-radius:50%;background:${c}"></span>` : ''}${name}</div>`).join('');
const uSceneFace = `<span style="position:absolute;inset:0;background:color-mix(in srgb,var(--sig-scene) 22%,var(--tool-ground))"></span>`;
const uMadeFace = uFace({ st: 'made' }, 0, 1, 1);
const MK = 660 / uSecs[4].b, MX = 356;
const uCase = (y, n, pick, sub, clips, unit) => `<div class="abs" style="left:30px;top:${y}px;width:310px"><div style="font-size:var(--editor-small)"><span class="mono muted">${n}</span> &nbsp;${pick}</div><div class="muted" style="font-size:var(--editor-label);line-height:1.4;margin-top:.15rem">${sub}</div></div><span class="abs" style="left:${MX}px;top:${y + 58}px;width:670px;height:1px;background:var(--tool-line)"></span>${clips}<span class="abs muted mono" style="left:${MX + 676}px;top:${y + 50}px;font-size:var(--editor-label);white-space:nowrap">${unit}</span>`;
const uRun = (y, items) => { let x = MX; return items.map(([w, html]) => { const r = html(x, y + 2, w - 3); x += w; return r; }).join(''); };
const uSl = (n) => (x, y, w) => uChip({ st: 'made' }, 0, x, y, w, 52, { face: uMadeFace, name: 's' + n });
const uRow = (name) => (x, y, w) => uChip({}, 0, x, y, w, 52, { face: uSceneFace, name });

const T25 = uSecs[4].b, TK = 660 / (90 + T25);
const uTL = (y, name, sub, clips) => `<div class="abs" style="left:30px;top:${y}px;width:316px"><div style="font-size:var(--editor-small)">${name}</div><div class="muted" style="font-size:var(--editor-label);line-height:1.3">${sub}</div></div>${clips}`;
const uFold = (x, y, w, h, text) => `<div class="abs muted" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;box-sizing:border-box;border:1px dashed var(--tool-line);border-radius:.4rem;display:flex;align-items:center;justify-content:center;font-size:var(--editor-label)">${text}</div>`;
const uKeyRow = (y, ts) => `<span class="abs" style="left:${MX + 40 * TK}px;top:${y}px;width:${T25 * TK - 3}px;height:1px;background:var(--tool-line)"></span>` + ts.map(t => `<span class="abs" style="left:${MX + t * TK - 4}px;top:${y - 4}px;width:8px;height:8px;transform:rotate(45deg);border:1.5px solid var(--tool-text);background:var(--tool-ground)"></span>`).join('');
const uKeys3 = (y, ts) => `<span class="abs" style="left:${MX + 40 * TK}px;top:${y}px;width:${T25 * TK - 3}px;height:1px;background:var(--tool-line)"></span>` + ts.map(([t, k]) => `<span class="abs" style="left:${MX + t * TK - 4}px;top:${y - 4}px;width:8px;height:8px;transform:rotate(45deg);border:1.5px solid var(--tool-text);background:${k === 2 ? 'var(--tool-text)' : 'var(--tool-ground)'};opacity:${k ? 1 : .35}"></span>`).join('');
const uLevel = (y, name, items) => `<div class="abs" style="left:30px;top:${y}px;width:330px;height:22px;display:flex;align-items:center;gap:.3rem;font-size:var(--editor-label)"><span class="label" style="width:4.6rem">${name}</span>${items.map(([t, on]) => `<span style="padding:.05rem .5rem;border-radius:1rem;border:1px solid ${on ? 'var(--tool-text)' : 'var(--tool-line)'};${on ? '' : 'color:var(--tool-muted);'}white-space:nowrap">${t}</span>`).join('')}</div>`;
add('U', 'U3', 'Schema: story, scene, shot, slice, show – and what a pick lays on the timeline', 'the code today: Chapter.groups → slices (a slice points at its shot) · the storyboard\'s scenes (a place, a light) → groups → shots · a show\'s rows fire a scene and pick a camera shot · round 2 of the model, accepted 2026-12-02 ("all other lines i accept"): a story scene holds representations, canon is a mark, a storyfront picks · "a webtoon scene has slices renderers horizontal and vertical" · "Its own kind" · U9',
  ['the story\'s root is the chapter: it holds story scenes in reading order; above it toon › seasons › chapters – levels of the one tree, right-click "Go inside" and "Go outside"',
   'a story scene holds representations in any medium, one list; none has to exist before another. A story that comes back to a place with its state changed is a second story scene on that place',
   'the pieces: a song, a sketch, a still, a rendered video, a script. The star is the canon mark – what the others start from; exactly one per story scene, here on the blocking, a scene',
   'the scenes: the one scene format (a blocking, a deck scene, an experience scene) and the webtoon scene, a kind of its own – slices, rendered vertically or horizontally. "Based on" runs from any to any',
   'a show holds rows; a row picks a representation of a story scene – a deck scene with a camera shot, or a piece as it is: the script as text on screen',
   'one timeline holds the whole story at once and opens inside it: chapter → story scenes → shots → slices, the keys under them; a pick says what is open and in view'],
  () => uFrame(`
  <div class="abs label" style="left:30px;top:22px">What holds what</div>
  ${uNote(1200, 22, 370, 'a schema, not a screen · an arrow = picks or holds', { right: true })}
  ${uBox(30, 166, 330, 50, 'Chapter <span style="opacity:.6;text-transform:none;letter-spacing:0">· the story\'s root</span>', 'Cat Pope · Chapter 3', { c: 'var(--sig-picture)' })}
  ${uLevel(54, 'Toon', [['Cat Pope', 1]])}${uLevel(80, 'Seasons', [['season 1', 1], ['season 2']])}${uLevel(106, 'Chapters', [['ch 1'], ['ch 2'], ['ch 3', 1], ['ch 4'], ['ch 5']])}
  ${uNote(30, 134, 300, 'each level holds the next; levels of the one tree: right-click Go inside · Go outside')}
  ${uArrows([['M345 128 V164', 1]])}
  ${uNote(30, 226, 330, 'the story is the chapter: it holds story scenes in reading order, 24 · 25 · 26<br>today two documents – the chapter (groups → slices) and its storyboard (scenes → groups → shots)')}
  ${uBox(430, 112, 630, 40, 'Story scene 24', 'Die Fahrt', { c: 'var(--sig-scene)', muted: true })}
  ${uBox(430, 166, 630, 262, 'Story scene 25 <span style="opacity:.6;text-transform:none;letter-spacing:0">· one story moment – its representations, in any medium</span>', 'Winterliches Bergdorf', { c: 'var(--sig-scene)', pick: true })}
  ${uBox(430, 442, 630, 40, 'Story scene 26', 'Hinter der Wegkreuzung', { c: 'var(--sig-scene)', muted: true })}
  <div class="abs label" style="left:446px;top:214px">Pieces <span style="opacity:.6;text-transform:none;letter-spacing:0">· any medium</span></div>
  ${[['Song', 'sound'], ['Sketch', 'picture'], ['Still', 'picture'], ['Video', 'rendered'], ['Script', 'text']].map(([k, n], i) => uBox(446 + i * 100, 234, 96, 42, k, n)).join('')}
  <div class="abs label" style="left:446px;top:292px">Scenes <span style="opacity:.6;text-transform:none;letter-spacing:0">· the one scene format, and the webtoon scene, a kind of its own · ★ canon: one mark</span></div>
  ${uBox(446, 312, 194, 108, 'Blocking <span style="color:var(--tool-warn)">★</span>', 'figures, place, cameras', { c: 'var(--sig-scene)' })}
  ${uNote(456, 362, 174, 'others are based on it:<br>take · overwrite · add')}
  ${uBox(648, 312, 194, 108, 'Webtoon scene 1 · 2', 'slices · based on the blocking', { c: 'var(--sig-picture)' })}
  ${[0, 1, 2].map(i => uChip({ st: 'made' }, 0, 658, 362 + i * 16, 70, 14, { face: uMadeFace, name: '' })).join('')}
  ${[0, 1, 2].map(i => uChip({ st: 'made' }, 0, 742 + i * 27, 362, 26, 46, { face: uMadeFace, name: '' })).join('')}
  ${uBox(850, 312, 194, 108, 'Deck scene', 'based on the blocking', { c: 'var(--sig-clock)' })}
  ${uNote(860, 360, 180, 'cameras placed as it likes')}
  ${['wide', 'close', 'track'].map((n, i) => `<span class="abs mono" style="left:${860 + i * 60}px;top:390px;width:56px;height:18px;line-height:17px;box-sizing:border-box;text-align:center;border:1px solid ${i === 0 ? 'var(--sig-clock)' : 'var(--tool-line)'};border-radius:999px;font-size:var(--editor-label)">${n}</span>`).join('')}
  ${uBox(1130, 52, 440, 50, 'Show', 'Feilchen live <span class="muted">– rows on the show clock</span>', { c: 'var(--sig-clock)' })}
  ${uBox(1130, 166, 440, 44, 'Row 1 · bar 1', 'scene 25 › deck scene · camera shot wide')}
  ${uBox(1130, 220, 440, 44, 'Row 2 · bar 9', 'scene 25 › script · as text on screen')}
  ${uBox(1130, 274, 440, 44, 'Row 3 · bar 17', 'scene 26 › a pick')}
  ${uNote(1130, 328, 440, 'a row picks a representation of a story scene: a deck scene and one of its camera shots, or a piece as it is (as built a row fires a deck scene)')}
  ${uArrows([['M360 191 H428'], ['M360 185 C395 185, 395 132, 428 132'], ['M360 197 C395 197, 395 462, 428 462'],
    ['M1350 102 V164'], ['M1130 188 C1095 188, 1100 372, 1046 372'], ['M1130 242 C1090 242, 1010 256, 944 256'], ['M1130 296 C1095 296, 1100 462, 1062 462']])}
  <div class="abs" style="left:30px;top:356px;width:360px;font-size:var(--editor-small);line-height:1.45"><span class="kc" style="margin-bottom:.4rem">Round 2 · accepted 2026-12-02</span><br>A story scene holds representations in any medium. Canon is a mark on what the others start from. Based on: take, overwrite, add. A storyfront picks who represents the scene. A webtoon scene is its own kind: slices. A story can come back to a place, its state changed.</div>
  <span class="abs" style="left:30px;right:30px;top:496px;height:1px;background:var(--tool-line)"></span>
  <div class="abs label" style="left:30px;top:510px">The timeline holds the whole story and opens inside it</div>
  ${uTL(540, 'Chapter', 'the root: the whole story', uChip({}, 0, MX, 542, 657, 22, { face: `<span style="position:absolute;inset:0;background:color-mix(in srgb,var(--sig-picture) 20%,var(--tool-ground))"></span>`, name: 'Chapter 3' }))}
  ${uTL(572, 'Story scenes', 'in reading order; one is open', uChip({}, 0, MX, 574, 40 * TK - 3, 26, { face: uSceneFace, name: '▸ 24' }) + uChip({}, 0, MX + 40 * TK, 574, T25 * TK - 3, 26, { face: uSceneFace, name: '▾ 25 · Winterliches Bergdorf', pick: true }) + uChip({}, 0, MX + (40 + T25) * TK, 574, 50 * TK - 3, 26, { face: uSceneFace, name: '▸ 26' }))}
  ${uTL(608, 'Shots', 'the story\'s items of the open scene, each in its state', uSecs.map((s, k) => uChip(s, k, MX + (40 + s.a) * TK, 610, (s.b - s.a) * TK - 3, 52, { name: s.id, face: k === 2 ? '' : undefined })).join('') + uFold(MX, 610, 40 * TK - 3, 52, '4 shots') + uFold(MX + (40 + T25) * TK, 610, 50 * TK - 3, 52, '6 shots'))}
  ${uTL(670, 'Slices', 'a webtoon scene\'s slices (lengths: proposal)', [0, 3].map(k => [0, 1, 2].map(i => { const w = (uSecs[k].b - uSecs[k].a) * TK / 3; return uChip({ st: 'made' }, 0, MX + (40 + uSecs[k].a) * TK + i * w, 672, w - 3, 24, { face: uMadeFace, name: '' }); }).join('')).join(''))}
  ${uTL(704, 'Keys · blocking', 'any entity of the open scene', uKeyRow(716, [44, 52, 61, 70, 78, 90, 104, 118]))}
  ${uTL(734, 'Keys · webtoon scene 1', 'dim: its base\'s · filled: overwritten · dot: the base changed', uKeys3(746, [[44], [52], [61, 2], [70, 2], [78], [90], [104, 2], [118]]) + `<span class="abs" style="left:${MX + 104 * TK - 3}px;top:733px;width:6px;height:6px;border-radius:50%;background:var(--tool-warn)"></span>`)}
  ${uTL(764, '+ an entity added there', 'its own, independent keys', uKeys3(776, [[48, 1], [66, 1], [84, 1], [110, 1]]))}
  <span class="abs muted mono" style="left:${MX + 664}px;top:716px;font-size:var(--editor-label);white-space:nowrap">sec ⇄ beats</span>
  ${uNote(MX, 796, 660, 'One timeline for the whole chapter. A story scene opens into its shots, a shot into its slices, the keys lie under them: a scene\'s keys over its base\'s; closed scenes stay as one block. A pick – a scene, several shots, a group of slices – says what is open and in view, it does not swap the timeline.')}
  ${uCase(846, 'Show', 'a show', 'the same story scenes on the show clock; each row a pick', uRun(846, [[176, uRow('row 1 · scene 25 · deck scene')], [176, uRow('row 2 · scene 25 · script')], [240, uRow('row 3 · scene 26')]]), 'bars · beats')}
  ${mk(1, 6, 150)}${mk(2, 440, 92)}${mk(3, 1040, 206)}${mk(4, 1040, 290)}${mk(5, 1096, 48)}${mk(6, 6, 500)}
  ${qcard(1120, 520, 'what the three looks are in the renderer: blocking, previs, detail (#1120)', ['one page on paper first: which lights, materials, figures and effects each look has, and how it sits with the render tiers (recommended)', 'no paper: blocking is today\'s view, the other two come with the first scene that needs them'], 'Answered 2026-12-03: which of several picks plays answers itself, #1088 is closed. Redrawn on round 2 of the model. Rows, keys, camera shots and the slices are made up; the shots are sb-25\'s.', '27rem')}`));

/* U4: the shared sequence core and the one model for the data – redrawn 2026-12-02 on round 2 */
const uDrv = (y, who, how) => `<div class="abs" style="left:580px;top:${y}px;width:500px;height:34px;display:flex;align-items:center;gap:.8rem;border-bottom:1px solid var(--tool-line);font-size:var(--editor-small)"><span style="flex:none;width:10.5rem">${who}</span><span class="muted" style="flex:1;line-height:1.3">${how}</span></div>`;
add('U', 'U4', 'Schema: one model for the data, one core that moves through it', 'scenes/CONCEPT.md §3 and §5 of 2026-11-20 (the sequence core: sequence, step, lane, window, cursor, driver, next, window – dropped then) · round 2 of the model, accepted 2026-12-02 (U9) · your words of 2026-12-02: "One model !" · "In my mind the sequence core is still very much present" · "Wasm in the reader"',
  ['one model for the data: a chapter is a sequence of story scenes; a story scene holds its representations, one list',
   'each storyfront picks from the list who represents the story scene there – a scene, or a piece as it is',
   'the containers keep their own order and their own rules: the chapter reads in order, a show fires rows on its clock, an experience has its targets and no order. They point at picks, they do not copy them',
   'the shared core: one cursor per driver, one next(), one window() – one definition for the reader\'s next step, the conductor\'s GO, the experience\'s prepared scenes and the editor\'s playhead. The reader runs it as wasm',
   'what stays of 2026-11-20: a player draws only what it picked and keeps its own rules of play'],
  () => uFrame(`
  <div class="abs label" style="left:30px;top:22px">The data: one model</div>
  <div class="abs label" style="left:840px;top:22px">The containers: their own order, their own rules</div>
  ${uNote(1200, 22, 370, 'a schema, not a screen', { right: true })}
  ${uBox(30, 52, 730, 50, 'Chapter <span style="opacity:.6;text-transform:none;letter-spacing:0">· the story\'s root · a sequence</span>', 'Cat Pope · Chapter 3 – story scenes in reading order', { c: 'var(--sig-picture)' })}
  ${uBox(30, 116, 730, 38, 'Story scene 24', 'Die Fahrt', { c: 'var(--sig-scene)', muted: true })}
  ${uBox(30, 166, 730, 232, 'Story scene 25 <span style="opacity:.6;text-transform:none;letter-spacing:0">· a step of the sequence</span>', 'Winterliches Bergdorf', { c: 'var(--sig-scene)', pick: true })}
  ${uBox(30, 410, 730, 38, 'Story scene 26', 'Hinter der Wegkreuzung', { c: 'var(--sig-scene)', muted: true })}
  ${uBox(46, 216, 216, 166, 'Representations', 'one list, any medium')}
  ${uNote(56, 262, 196, 'script · song · sketch · still · video<br>scenes: blocking <span style="color:var(--tool-warn)">★</span>, deck scene, experience scene<br>webtoon scenes: slices<br>keys, and a timing carried down')}
  ${uBox(500, 216, 246, 50, 'Webtoon picks', 'webtoon scene 1 · 2', { c: 'var(--sig-picture)' })}
  ${uBox(500, 274, 246, 50, 'Experience picks', 'nothing yet', { c: 'var(--sig-scene)' })}
  ${uBox(500, 332, 246, 50, 'Show picks', 'the deck scene · the script', { c: 'var(--sig-clock)' })}
  ${uNote(292, 276, 180, 'a storyfront picks<br>from the list')}
  ${uArrows([['M498 241 H264', 1], ['M498 299 H478', 1], ['M288 299 H264', 1], ['M498 357 H264', 1]])}
  ${uBox(840, 216, 730, 50, 'Chapter <span style="opacity:.6;text-transform:none;letter-spacing:0">· the webtoon</span>', 'reading order 24 → 25 → 26 <span class="muted">– driver: the reader\'s scroll</span>', { c: 'var(--sig-picture)' })}
  ${uBox(840, 274, 730, 50, 'Experience', 'its targets, no order <span class="muted">– driver: a found target</span>', { c: 'var(--sig-scene)' })}
  ${uBox(840, 332, 730, 50, 'Show', 'rows on the show clock <span class="muted">– driver: the conductor: GO, an event, a moment</span>', { c: 'var(--sig-clock)' })}
  ${uArrows([['M840 241 H748'], ['M840 299 H748'], ['M840 357 H748']])}
  ${uNote(840, 62, 730, 'A container points at a story scene\'s picks; it does not copy them. The chapter\'s order is the story\'s. A show and an experience are sequences of their own.')}
  ${uNote(840, 394, 730, 'Your words: an experience scene is a plain scene with an experience item – a target, a surface or a geo location marker.')}
  <span class="abs" style="left:30px;right:30px;top:470px;height:1px;background:var(--tool-line)"></span>
  <div class="abs label" style="left:30px;top:484px">The core: one definition of moving through a sequence</div>
  ${uBox(30, 514, 500, 60, 'The sequence core <span style="opacity:.6;text-transform:none;letter-spacing:0">· in the Rust core, no screen, no IO</span>', 'sequence · step · cursor · next() · window()')}
  ${uNote(30, 586, 500, '<b>cursor</b> – where a driver stands: a story scene and a place inside it<br><b>next()</b> – the authored end, else the next in order, else the sequence\'s own end, which may be a step of another sequence<br><b>window()</b> – what to prepare, keep and release around the cursor, nearest first; the budget is the player\'s')}
  ${uNote(30, 700, 500, 'Today each has its own: the reader\'s nextStep() and lookahead in TypeScript, the conductor\'s GO and the deck\'s "fetch every piece first" in Rust, OSCT\'s prepared scenes in TypeScript.')}
  <div class="abs label" style="left:580px;top:514px">Drivers move the cursor</div>
  ${uDrv(536, 'the reader\'s scroll', 'continuous; reaching a story scene')}
  ${uDrv(570, 'the conductor', 'GO, a hand fire, an event, a moment on the clock')}
  ${uDrv(604, 'a story event', 'from the reader, the script or a vote: jumps to the step it fires')}
  ${uDrv(638, 'the tracker', 'a found target: random access')}
  ${uDrv(672, 'the editor\'s playhead', 'time or beats on the one timeline')}
  ${uNote(580, 720, 500, 'A player draws only what it picked: the reader its page, a deck its stage, a phone its target. Each keeps its own rules of play.')}
  ${mk(1, 6, 48)}${mk(2, 372, 250)}${mk(3, 816, 196)}${mk(4, 6, 510)}${mk(5, 556, 700)}
  ${qcard(1120, 490, 'a song is one of the representations: what does it give the others', ['nothing in the first build – it is attached and plays under the shots (recommended)', 'its tempo becomes the story scene\'s tempo', 'tempo and a first cut of the shots\' lengths'], 'Redrawn 2026-12-02 on round 2 of the model. 44 tickets, #1073–#1116; the core (#1089–#1093) does not depend on the model\'s shape. Nothing is built.', '27rem')}`));

/* Round 2 helpers (2026-12-02): the Story panel as one list of representations with a filter, the Inspector, shared lanes */
const uFoldRow = (name, d, shut) => `<div class="fold ${shut ? 'shut ' : ''}label" style="white-space:nowrap;overflow:hidden;margin-left:${d}rem">${name}</div>`;
const uTreeTop = () => uFoldRow('Cat Pope', 0) + uFoldRow('Season 1', .4) + uFoldRow('Chapter 3', .8) + uFoldRow('24 &nbsp;Die Fahrt', 1.1, 1) + uFoldRow('25 &nbsp;Winterliches Bergdorf', 1.1);
const uRepRow = (name, kind, o = {}) => `<div class="lrow" style="min-height:23px;padding:0 .4rem;margin-left:1.3rem;gap:.3rem;border-radius:var(--editor-radius);${o.pick ? 'background:var(--tool-selected);' : ''}${o.muted ? 'color:var(--tool-muted);' : ''}"><span style="flex:none;width:.8rem;color:var(--tool-warn);font-size:var(--editor-label)">${o.star ? '★' : ''}</span><span style="flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${name}</span><span class="muted" style="font-size:var(--editor-label);white-space:nowrap">${kind}</span></div>`;
const UREPS = [['Script', 'text'], ['Song', 'sound'], ['Sketch', 'picture'], ['Still', 'picture'], ['Video', 'video'], ['Blocking', 'scene', { star: 1 }], ['Deck scene', 'scene'], ['Webtoon scene 1', 'slices'], ['Webtoon scene 2', 'slices']];
const uRepList = (pick, only) => UREPS.filter(r => !only || only.includes(r[0])).map(([n, k, o]) => uRepRow(n, k, { ...o, pick: n === pick })).join('');
const uFunnel = `<svg viewBox="0 0 16 16" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"><path d="M2 3h12l-4.6 5.4V13l-2.8-1.4V8.4z"/></svg>`;
const UFILT = ['All', 'Origin', 'Webtoon', 'Experience', 'Show'];
/* the tree's actions footer with the universal filter (owner 2026-12-03): one icon, in every tree, its entries filled from what the context holds */
const uTreeFoot = (on) => `<div style="display:flex;gap:.3rem;align-items:center;padding-top:.45rem;margin-top:.35rem;border-top:1px solid var(--tool-line)"><span class="kp" style="--kit-bar:1.9rem;background:none">${qi('plus')}</span><span style="flex:1"></span>${on ? `<span class="muted" style="font-size:var(--editor-label);white-space:nowrap">${UFILT[on]}</span>` : ''}<span class="kp" style="--kit-bar:1.9rem;background:none"><span class="kib ${on ? 'pressed' : ''}" title="filter">${uFunnel}</span>${qi('copy')}${qi('layers')}${qi('trash')}</span></div>`;
const uFilterMenu = (x, y) => `<div class="abs" style="left:${x}px;top:${y}px;width:190px;z-index:35;border:1px solid var(--tool-line);border-radius:.6rem;background:var(--tool-ground);padding:.25rem;font-size:var(--editor-small)">${[['All', 1], ['The origin'], ['Picked by the webtoon'], ['Picked by the show'], ['Picked by the experience'], null, ['Pieces'], ['Scenes'], ['Webtoon scenes']].map(r => r ? `<div class="lrow" style="min-height:1.6rem;padding:0 .55rem;display:flex;align-items:center;border-radius:.4rem;${r[1] ? 'background:var(--tool-selected);' : ''}"><span style="flex:1">${r[0]}</span>${r[1] ? '<span class="muted">✓</span>' : ''}</div>` : '<div style="height:1px;margin:.25rem .3rem;background:var(--tool-line)"></div>').join('')}</div>`;
const uReps = (on, rows) => `<div class="fp" style="left:14px;top:58px;width:236px;height:506px">${dkHead('film', { name: 'Story' })}<div class="bd" style="font-size:var(--editor-small)">${uTreeTop()}${rows}${uFoldRow('Shots &nbsp;5', 1.7, 1)}${uFoldRow('26 &nbsp;Hinter der Wegkreuzung', 1.1, 1)}<div style="position:absolute;left:.5rem;right:.5rem;bottom:.5rem">${uTreeFoot(on)}</div></div></div>`;
const uInsp = (title, body) => `<div class="fp" style="left:1280px;top:58px;width:306px;height:506px">${dkHead('sliders', { tabs: `<span class="tab on">Inspector</span><span class="tab">Spores</span><span class="tab">Log</span>` })}<div class="bd" style="font-size:var(--editor-small)"><div class="label" style="margin:.1rem 0 .35rem">${title}</div>${body}</div></div>`;
const uLbl = (t) => `<div class="label" style="margin:.6rem 0 .2rem">${t}</div>`;
const uGoal = (on) => `<div class="abs" style="left:262px;top:98px;z-index:30"><span class="kp" style="--kit-h:1.5rem;height:1.9rem;font-size:var(--editor-label)">${['Blocking', 'Previs', 'Detail'].map((n, i) => uTool(n, { on: i === on })).join('')}</span></div>`;
const uTimeline = (o = {}) => `<div class="fp" style="left:14px;top:578px;width:1572px;height:330px">${dkHead('clock', { name: 'Timeline' })}${uTransport(o)}</div>`;
const uScenesLane = () => `${uLane(672, 20, 'Scenes', { eye: false })}<div class="abs" style="left:${UX}px;top:674px;width:${uSecs[4].b * UK - 3}px;height:16px;border:1px solid var(--tool-line);border-radius:.35rem;background:color-mix(in srgb,var(--sig-scene) 22%,var(--tool-ground));font-size:var(--editor-label);line-height:15px;padding:0 .5rem;box-sizing:border-box;display:flex;justify-content:space-between"><span>▾ 25 · Winterliches Bergdorf</span><span class="muted">◂ 24 &nbsp;·&nbsp; 26 ▸</span></div>`;
const uShotsDim = (y, h) => `${uLane(y, h, 'Shots', { muted: true, eye: false })}<div class="abs" style="left:0;top:0;width:1600px;height:951px;opacity:.5">${uSecs.map((s, k) => uClip(s, k, y + 2, h - 4, false)).join('')}</div>`;
const uSongLane = () => `${uLane(868, 30, 'Song', { muted: true, line: false })}<div class="abs" style="left:${UX}px;top:872px;width:${56.9 * UK}px;height:24px;border:1px solid var(--tool-line);border-radius:.35rem;overflow:hidden;opacity:.6">${wave(190, 'var(--sig-audio)')}</div>`;
const uMade = `linear-gradient(160deg,color-mix(in srgb,var(--sig-picture) 38%,var(--tool-ground)),color-mix(in srgb,var(--sig-scene) 24%,var(--tool-ground)))`;
const uSliceClip = (t0, t1, y, h, name, o = {}) => `<div class="abs" style="left:${UX + t0 * UK}px;top:${y}px;width:${(t1 - t0) * UK - 3}px;height:${h}px;box-sizing:border-box;border:${o.pick ? '2px solid var(--tool-text)' : `1px ${o.own ? 'dashed' : 'solid'} var(--tool-line)`};border-radius:.35rem;overflow:hidden;background:${o.own ? 'var(--tool-control)' : uMade};font-size:var(--editor-label);padding:.1rem .4rem;white-space:nowrap;text-shadow:var(--tool-halo)">${name}</div>`;
const uMark = (t, y) => `<span class="abs" style="left:${UX + t * UK - 3}px;top:${y - 15}px;width:6px;height:6px;border-radius:50%;background:var(--tool-warn);z-index:4"></span>`;
const uPageSlice = (y, h, o = {}) => `<div class="abs" style="left:930px;top:${y}px;width:210px;height:${h}px;box-sizing:border-box;border:${o.pick ? '2px solid var(--tool-text)' : '1px solid var(--tool-line)'};overflow:hidden;background:${o.sk ? '#fff' : uMade}">${o.sk ? schem(210, h) : ''}${o.inner || ''}</div>`;

add('U', 'U5', 'Story on a webtoon scene: slices, based on the blocking', 'round 2, accepted 2026-12-02 · your words: "a webtoon scene has slices renderers horizontal and vertical. that is a difference." · "Its own kind" · "start from the canon … i can overwrite them for my specific application … add entities that have their own indepentend keys" · agreed as recommended: a slice without a shot is allowed · ticket #1101',
  ['the list filtered to what the webtoon picks: two webtoon scenes here. A new one is added with the plus in the footer: it adds what fits the level picked in the tree (your words of 2026-12-03); no "add" rows in the list',
   'a webtoon scene is a kind of its own: slices. A slice shows another scene through a camera – here the blocking, with the webtoon\'s own camera "close" and a speech bubble added in this slice',
   'beside it the page: the slices in their renderer, vertical or horizontal – your words. The slice editor\'s work (order, heights, lettering) happens here – stage G',
   'the timeline: the story scene\'s shots dimmed above, this scene\'s slices under them. A slice lies under a shot, or stands alone – "added here"',
   'the keys of this scene over its base\'s: hollow taken from the blocking, filled overwritten, the dot a mark; the bubble has its own',
   'the Inspector says for the picked slice what it has from its base and how, and who picks this scene',
   'made up for the picture: the slices, their lengths, the camera "close", the bubble. Open: are vertical and horizontal two renderers of the same slices, or a choice per scene'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:560px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Webtoon scene 1 · slice s2 · through the blocking')}
  <div class="abs" style="left:470px;top:300px;width:150px;height:44px;border:1.5px solid var(--sig-vote);border-radius:1.2rem;background:var(--tool-ground);display:flex;align-items:center;justify-content:center;font-size:var(--editor-small);z-index:6">Es war bitterkalt.</div>
  <span class="abs" style="left:470px;top:278px;font-size:var(--editor-label);color:var(--sig-vote);z-index:6">bubble 1 · added here</span>
  <span class="abs kc" style="left:262px;top:100px;z-index:30;border-color:var(--sig-picture)">camera close · this scene's own</span>
  <span class="abs kc muted" style="left:262px;top:130px;z-index:30">camera wide · the blocking's, follows</span>
  <div class="abs" style="left:810px;top:58px;width:456px;height:512px;border-left:1px solid var(--tool-line);background:var(--tool-ground)">${cellName(8, 6, 'The page')}<span class="abs kp" style="right:10px;top:6px;--kit-h:1.5rem;height:1.9rem;font-size:var(--editor-label)">${uTool('Vertical', { on: true })}${uTool('Horizontal')}</span></div>
  ${uPageSlice(104, 138, { sk: true })}${uPageSlice(246, 176, { pick: true, inner: `<span style="position:absolute;left:18px;top:22px;width:120px;padding:.3rem .5rem;border-radius:1rem;background:#fff;color:#111;font-size:var(--editor-label);line-height:1.3">Es war bitterkalt.</span>` })}${uPageSlice(426, 128)}
  <span class="abs muted" style="left:1152px;top:112px;font-size:var(--editor-label)">s1</span><span class="abs" style="left:1152px;top:254px;font-size:var(--editor-label)">s2 · picked</span><span class="abs muted" style="left:1152px;top:434px;font-size:var(--editor-label)">s3</span>
  ${uReps(2, uRepList('Webtoon scene 1', ['Webtoon scene 1', 'Webtoon scene 2']))}
  ${uInsp('Slice s2 · webtoon scene 1', `
    <div style="display:flex;gap:.6rem;align-items:flex-start"><div class="slot" style="position:relative;flex:none;width:86px;height:98px;border-style:solid;border-color:var(--tool-line);overflow:hidden;background:${uMade}"></div>
    <div style="flex:1;min-width:0"><div class="fld" style="margin-bottom:.4rem">${ic('film')}panel p2<span style="flex:1"></span><span class="muted">2 bars</span></div><span class="kc">${ic('sparkles')}generator · noir panel</span><div class="muted" style="margin-top:.45rem;line-height:1.4">made from the still</div></div></div>
    ${uLbl('Based on · the blocking ★')}
    ${layerRow('Shot', '25-2 · lies under it')}${layerRow('PLF', 'follows')}${layerRow('Camera', 'close · this scene\'s own', { sel: true })}${layerRow('Keys', '2 overwritten · 1 marked')}
    ${uLbl('Added here')}
    ${layerRow('bubble 1', 'own keys')}
    ${uLbl('Picked by')}
    ${layerRow('Webtoon', 'the chapter · scene 25')}
    <div class="muted" style="margin-top:.5rem;line-height:1.4">the blocking is 2 changes ahead &nbsp;<span class="kc">Review</span></div>`)}
  ${uTimeline({ ruler: 'Both' })}
  <div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">
  ${uRuler(650)}${uScenesLane()}
  ${uShotsDim(694, 30)}
  ${uLane(728, 40, 'Slices')}
  ${uSliceClip(0, 6.6, 730, 36, 's1')}${uSliceClip(6.6, 13.3, 730, 36, '')}${uSliceClip(13.3, 19.9, 730, 36, '')}${uSliceClip(19.9, 25.6, 730, 36, '')}${uSliceClip(25.6, 31.4, 730, 36, 's2', { pick: true })}${uSliceClip(36, 44, 730, 36, 'added here · no shot', { own: true })}${uSliceClip(56.7, 63.8, 730, 36, 's3')}${uSliceClip(63.8, 71, 730, 36, '')}
  ${uLane(772, 22, 'Keys · this scene', { fold: true, eye: false, line: false })}
  ${uLane(794, 24, 'camera close', { d: 1.1 })}${uKeys(806, [19.9, 23.2, 27.6, 31.4], {})}${uKey(23.2, 806, { fill: true })}${uKey(27.6, 806, { fill: true })}${uMark(27.6, 806)}
  ${uLane(818, 24, 'PLF', { d: 1.1 })}${uKeys(830, [19.9, 25.1, 31.4], {})}
  ${uLane(842, 24, 'bubble 1', { d: 1.1 })}${uKeys(854, [21, 24.5, 29], { c: 'var(--sig-vote)', fill: true })}
  ${uSongLane()}
  ${uHead(26.4, 652, 900)}</div>
  ${uStatus('Chapter 3 · scene 25 · webtoon scene 1 · draft saved')}
  ${mk(1, 0, 258)}${mk(2, 640, 200)}${mk(3, 1166, 180)}${mk(4, 0, 736)}${mk(5, 0, 800)}${mk(6, 1262, 250)}`));

add('U', 'U6', 'Story on an experience scene: a scene with an experience item', 'round 2, accepted 2026-12-02 · your words: "xr scenes are experience scenes" · "i hope they are actually just scenes with two special experience items. if one is placed it is becoming a xr scene. that would be the target and the surface" · "or a geo location marker" · "the osct has entries … for our scenario we wont need those" · ticket #1101',
  ['the list filtered to what the experience picks: one experience scene, based on the blocking. Another is added with the plus in the footer',
   'it is a plain scene of the one format: the blocking\'s figures and place. What it leaves out is drawn faint; the blocking\'s cameras are not used – the viewer is the camera',
   'a target is placed in it: that makes it an experience scene. A surface or a geo location marker would do the same. No entries, no book index – other things that should happen are made with spores',
   'through the phone: what a visitor sees at the target',
   'the timeline: an experience scene has no place in the reading order – it plays when its target is found and loops; its keys start from its base\'s',
   'the Inspector: what follows the base, the experience items placed here, who picks it, and a condition on the story variables – unlocks come after the first build',
   'made up for the picture: the experience "Winterdorf walk", its target, the loop, the condition. Not how the code is today (OSCT\'s model, #482)'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:790px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Experience scene 1 · based on the blocking')}
  ${uGoal(2)}
  <div class="abs" style="left:560px;top:250px;width:150px;height:210px;border:1.5px dashed var(--sig-scene);border-radius:.4rem;z-index:6"></div>
  <span class="abs" style="left:560px;top:228px;font-size:var(--editor-label);color:var(--sig-scene);z-index:6">target · poster, 60 × 84 cm · an experience item</span>
  <span class="abs kc muted" style="left:262px;top:136px;z-index:30">no camera · the viewer is the camera</span>
  <span class="abs kc muted" style="left:262px;top:166px;z-index:30">villager · hidden here</span>
  <div class="abs" style="left:1040px;top:58px;width:226px;height:512px;border-left:1px solid var(--tool-line);background:var(--tool-ground)">${cellName(8, 6, 'Through the phone')}<div class="abs" style="left:43px;top:52px;width:140px;height:290px;border:2px solid var(--tool-text);border-radius:1.2rem;overflow:hidden"><div style="position:absolute;left:-330px;top:-130px;width:790px;height:520px">${blockView()}</div></div><div class="abs muted" style="left:16px;right:16px;top:360px;font-size:var(--editor-label);line-height:1.4">at the target, in the visitor's hand. The scene is anchored on the poster; the visitor walks around PLF.</div></div>
  ${uReps(3, uRepRow('Experience scene 1', 'scene', { pick: true }))}
  ${uInsp('Experience scene 1 · a scene', `
    ${uLbl('Based on · the blocking ★')}
    ${layerRow('PLF', 'follows · 1 key overwritten', { sel: true })}${layerRow('villager', 'hidden here', { none: true })}${layerRow('Cameras', 'not used', { none: true })}
    ${uLbl('Experience items · placed here')}
    ${layerRow('Target', 'poster · 60 × 84 cm')}${layerRow('Surface', '–', { none: true })}${layerRow('Geo marker', '–', { none: true })}
    ${uLbl('Picked by')}
    ${layerRow('Experience', 'Winterdorf walk')}
    ${uLbl('Plays when')}
    <div style="display:flex;gap:.4rem"><div class="fld sel" style="flex:1">the target is found</div></div>
    <div class="muted" style="margin-top:.4rem;line-height:1.4">and: cucumbers ≥ 3 &nbsp;<span class="kc">later</span></div>`)}
  ${uTimeline({ ruler: 'Both' })}
  <div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">
  ${uRuler(650)}${uScenesLane()}
  ${uShotsDim(694, 30)}
  ${uLane(728, 40, 'This scene')}
  <div class="abs" style="left:${UX + 19.9 * UK}px;top:730px;width:${11.5 * UK - 3}px;height:36px;box-sizing:border-box;border:2px solid var(--tool-text);border-radius:.35rem;background:color-mix(in srgb,var(--sig-scene) 22%,var(--tool-ground));font-size:var(--editor-label);padding:.1rem .4rem;display:flex;justify-content:space-between"><span>from shot 25-2 · 11.5 s</span><span>↻ loops</span></div>
  <span class="abs muted" style="left:${UX + 32.2 * UK}px;top:740px;font-size:var(--editor-label)">no place in the reading order · plays when its target is found</span>
  ${uLane(772, 22, 'Keys · this scene', { fold: true, eye: false, line: false })}
  ${uLane(794, 24, 'PLF', { d: 1.1 })}${uKeys(806, [19.9, 25.1, 31.4], {})}${uKey(25.1, 806, { fill: true })}
  ${uLane(818, 24, 'camera wide', { d: 1.1, muted: true, eye: false })}<span class="abs muted" style="left:${UX + 19.9 * UK}px;top:822px;font-size:var(--editor-label)">the blocking's camera keys are not taken</span>
  ${uSongLane()}
  ${uHead(24.6, 652, 900)}</div>
  ${uStatus('Chapter 3 · scene 25 · experience scene 1 · draft saved')}
  ${mk(1, 0, 258)}${mk(2, 760, 150)}${mk(3, 532, 226)}${mk(4, 1238, 120)}${mk(5, 0, 736)}${mk(6, 1262, 250)}`));

add('U', 'U7', 'Story on what a show picks – beside the Show and Scene workspaces', 'round 2, accepted 2026-12-02 · your words: "scenes are a child of our new stories, but also will be children of shows" · "even a text on screen can be absolute valid for a tiny showcase or demo" · "storyfront can place cameras how they like" · the deck editor today: Scene (a deck scene\'s tree and wiring), Show (rows on the show clock) · ticket #1102',
  ['the list filtered to what the show picks: a deck scene, and the script as it is – text on screen',
   'the stage is the deck scene with its own cameras, in the detailed look. The same deck scene the Scene workspace opens – one document, not a copy',
   'the show\'s rows that pick from this story scene are listed beside it, read only: row 1 the deck scene, row 2 the script. Their order and clock are the Show workspace\'s',
   '"Open in Scene" goes to the same scene in the Scene workspace: its tree, its modules, its wiring to the decks. Story does not show wiring',
   'the timeline is the story\'s: the shots, the deck scene\'s keys over its base\'s. The rows lie above as marks on the show\'s bars – the story does not move them',
   'so three workspaces, one scene: Story – what it is and what it is based on; Scene – how it is built and wired; Show – when it fires',
   'made up for the picture: the show "Feilchen live", its rows and bars, the cameras. A deck scene that belongs to no story scene still exists – a show without a story'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:790px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Deck scene · based on the blocking')}
  ${uGoal(2)}
  <div class="abs" style="left:262px;top:136px;display:flex;gap:.35rem;z-index:30">${['wide', 'close', 'track'].map((n, i) => `<span class="mono" style="padding:0 .7rem;height:1.5rem;line-height:1.45rem;border:1px solid ${i === 0 ? 'var(--sig-clock)' : 'var(--tool-line)'};border-radius:999px;font-size:var(--editor-label);background:var(--tool-ground)">${n}</span>`).join('')}<span class="muted" style="font-size:var(--editor-label);line-height:1.5rem">its own cameras</span></div>
  <div class="abs" style="left:1040px;top:58px;width:226px;height:512px;border-left:1px solid var(--tool-line);background:var(--tool-ground)">${cellName(8, 6, 'Show · Feilchen live')}</div>
  ${uBox(1050, 104, 206, 46, 'Row 1 · bar 1', 'this scene · wide', { pick: true, c: 'var(--sig-clock)' })}
  ${uBox(1050, 158, 206, 46, 'Row 2 · bar 9', 'the script · text on screen', { c: 'var(--sig-clock)' })}
  ${uBox(1050, 212, 206, 46, 'Row 3 · bar 17', 'scene 26 · a pick', { c: 'var(--sig-clock)', muted: true })}
  <div class="abs muted" style="left:1056px;top:270px;width:196px;font-size:var(--editor-label);line-height:1.4">the rows that pick from this story scene – read only here. Their order and clock are the Show workspace's.</div>
  <div class="abs" style="left:1056px;top:346px;display:flex;flex-direction:column;gap:.4rem;z-index:6"><span class="kc">${ic('clock')}Open in Show · row 1</span><span class="kc">${ic('grid')}Open in Scene · tree and wiring</span></div>
  ${uReps(4, uRepList('Deck scene', ['Script', 'Deck scene']))}
  ${uInsp('Deck scene · a scene', `
    ${uLbl('Based on · the blocking ★')}
    ${layerRow('PLF', 'follows')}${layerRow('Cameras', '3 of its own', { sel: true })}${layerRow('Keys', '1 overwritten')}
    ${uLbl('Added here')}
    ${layerRow('light · stage wash', 'own keys')}
    ${uLbl('Picked by')}
    ${layerRow('Show', 'Feilchen live · row 1')}
    ${uLbl('The same scene in')}
    <div style="display:flex;gap:.4rem"><span class="kc">Scene</span><span class="kc">Show</span></div>`)}
  ${uTimeline({ ruler: 'Beats' })}
  <div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">
  ${uRuler(650)}${uScenesLane()}
  ${uLane(694, 22, 'Rows · Feilchen live', { muted: true, eye: false })}
  ${[[0, 16, 'row 1 · this scene · wide'], [16, 32, 'row 2 · the script · text'], [32, 48, 'row 3 · scene 26']].map(([a, b, n], i) => `<div class="abs" style="left:${UX + a * UK}px;top:696px;width:${(b - a) * UK - 3}px;height:18px;box-sizing:border-box;border:1px dashed var(--sig-clock);border-radius:.35rem;font-size:var(--editor-label);line-height:16px;padding:0 .4rem;opacity:${i === 0 ? 1 : .6};white-space:nowrap;overflow:hidden">${n}</div>`).join('')}
  <span class="abs muted" style="left:${UX + 49 * UK}px;top:698px;font-size:var(--editor-label)">on the show's bars · read only</span>
  ${uShotsDim(720, 30)}
  ${uLane(756, 22, 'Keys · this scene', { fold: true, eye: false, line: false })}
  ${uLane(778, 24, 'camera wide', { d: 1.1 })}${uKeys(790, [0, 6.4, 19.9, 23.2, 27.6, 31.4], {})}${uKey(23.2, 790, { fill: true })}
  ${uLane(802, 24, 'PLF', { d: 1.1 })}${uKeys(814, [2.5, 11, 17, 19.9, 25.1, 31.4], {})}
  ${uLane(826, 24, 'light · stage wash', { d: 1.1 })}${uKeys(838, [0, 8, 16], { c: 'var(--sig-clock)', fill: true })}
  ${uSongLane()}
  ${uHead(4.2, 652, 900)}</div>
  ${uStatus('Chapter 3 · scene 25 · deck scene · draft saved')}
  ${mk(1, 0, 258)}${mk(2, 640, 300)}${mk(3, 1022, 112)}${mk(4, 1022, 372)}${mk(5, 0, 700)}${mk(6, 1262, 330)}`));

const uChg = (kind, what, effect, acts, o = {}) => `<div class="lrow" style="min-height:3.5rem;padding:.25rem .6rem;gap:.8rem;border-radius:var(--editor-radius);align-items:center;${o.pick ? 'background:var(--tool-selected);' : ''}${o.dim ? 'opacity:.6;' : ''}"><span class="label" style="flex:none;width:4.6rem">${kind}</span><span style="flex:1;min-width:0"><span style="display:block">${what}</span><span class="muted" style="font-size:var(--editor-label)">${effect}</span></span><span style="flex:none;display:flex;gap:.35rem">${acts.map(([n, on]) => `<span class="kc" style="${on ? 'border-color:var(--tool-text);' : ''}">${n}</span>`).join('')}</span></div>`;
add('U', 'U8', 'The review: what a representation takes of its base\'s changes', 'round 2, accepted 2026-12-02: "based on" runs from any representation to any other, and the review runs along it · your words: "if a canon advances, the storyfront scenes does get a asked which of the changes it wants to update automatically. or none at all." · "Setting per kind" · "Holds, with a mark" · "Stays, with the mark" · "publish agreed" · agreed as recommended: five kinds; two ways to clear a mark; change by change · ticket #1102',
  ['opened from "Review" on a representation: here webtoon scene 1, its base the blocking six changes ahead',
   'the setting per kind stands at the top and can be changed here: take automatically, ask me, never. "It follows" is the default',
   'a change of a kind set to "ask me" waits with two answers. Under an overwritten key the answers are the mark\'s: take the base\'s, or keep mine – either clears the mark',
   'a kind set to "never" is listed, not taken; "take once" brings one change over without changing the setting',
   'what was taken automatically is listed too, so nothing arrives unseen; each line can be undone',
   'the picked change is shown before and after – here the blocking\'s curve against yours',
   'the readers keep the published webtoon until you publish again; taking a change touches the draft only',
   'made up for the picture: the six changes and their values. The base of the blocking – the script – has its own review there. Open: one representation at a time, or everything based on the changed one at once'],
  () => uFrame(`
  ${uBar()}
  <div class="abs" style="left:0;top:50px;width:1600px;height:901px;backdrop-filter:blur(6px)"></div>
  <div class="fp" style="left:150px;top:86px;width:1300px;height:540px;z-index:20">${dkHead('sliders', { name: 'Webtoon scene 1 · changes of its base, the blocking ★' })}<div class="bd" style="font-size:var(--editor-small)">
    <div class="label" style="margin:.2rem 0 .4rem">When its base changes, this scene</div>
    <div style="display:flex;gap:1.2rem;flex-wrap:wrap;margin-bottom:.9rem">${[['pieces', 'takes it'], ['keys', 'asks me'], ['cameras', 'never'], ['script', 'takes it'], ['timing', 'takes it']].map(([k, v]) => `<div style="display:flex;align-items:center;gap:.5rem"><span>${k}</span><div class="fld sel" style="width:7.5rem">${v}</div></div>`).join('')}</div>
    <div style="display:flex;gap:1.4rem">
    <div style="flex:1;min-width:0">
      <div class="label" style="margin:.2rem 0 .3rem">Waiting for you · 2</div>
      ${uChg('keys', 'camera wide · distance at 0:23.2 – 6.10 m → 5.40 m', 'under your overwritten key (5.30 m): yours holds, with a mark', [['take the blocking\'s'], ['keep mine', 1]], { pick: true })}
      ${uChg('keys', 'PLF · place: the key at 0:25.1 moved to 0:26.0', 'you use this key as it is', [['take'], ['leave']])}
      <div class="label" style="margin:.9rem 0 .3rem">Not taken · 1</div>
      ${uChg('cameras', 'camera wide · 35 mm → 28 mm', 'cameras are set to "never"; your camera close is untouched', [['take once']], { dim: true })}
      <div class="label" style="margin:.9rem 0 .3rem">Taken automatically · 3</div>
      ${uChg('pieces', 'the still · a new take, t3', 'slice s3 is made from it: marked to make again', [['undo']], { dim: true })}
      ${uChg('script', 'shot 25-3 · the line changed', 'no slice of this scene uses it', [['undo']], { dim: true })}
      ${uChg('timing', 'tempo 120 → 112 bpm', 'your slice lengths hold in beats: the scene is 5.6 s longer', [['undo']], { dim: true })}
      <div style="display:flex;gap:.5rem;margin-top:1rem;align-items:center"><span class="kc">take all waiting</span><span class="kc">leave all waiting</span><span style="flex:1"></span><span class="muted" style="font-size:var(--editor-label)">a base advances change by change; a publish is its named point</span></div>
    </div>
    <div style="flex:none;width:400px">
      <div class="label" style="margin:.2rem 0 .3rem">The picked change</div>
      <div style="position:relative;height:230px;border:1px solid var(--tool-line);border-radius:var(--editor-radius);overflow:hidden"><svg viewBox="0 0 400 230" style="position:absolute;inset:0;width:100%;height:100%"><path d="M20 170 C90 170, 110 60, 180 60 S 300 190, 380 190" fill="none" stroke="var(--sig-control)" stroke-width="1.2" stroke-dasharray="4 4" opacity=".45"/><path d="M20 170 C90 170, 110 92, 180 92 S 300 190, 380 190" fill="none" stroke="var(--sig-control)" stroke-width="1.4" stroke-dasharray="4 4"/><path d="M20 170 C90 170, 110 100, 180 100 S 300 190, 380 190" fill="none" stroke="var(--sig-control)" stroke-width="2.2"/><rect x="175" y="95" width="10" height="10" transform="rotate(45 180 100)" fill="var(--tool-text)" stroke="var(--tool-text)"/><circle cx="180" cy="82" r="3.5" fill="var(--tool-warn)"/></svg>
        <span class="abs muted" style="left:250px;top:44px;font-size:var(--editor-label)">the blocking before · 6.10 m</span><span class="abs" style="left:250px;top:76px;font-size:var(--editor-label)">the blocking now · 5.40 m</span><span class="abs" style="left:250px;top:104px;font-size:var(--editor-label)">yours · 5.30 m</span></div>
      <div class="muted" style="margin-top:.6rem;line-height:1.45">"Keep mine" leaves your key and clears the mark. "Take the blocking's" removes your overwrite; the key follows its base again.</div>
      <div class="label" style="margin:1.1rem 0 .3rem">Published</div>
      <div style="line-height:1.45">Readers see the webtoon as published on 2026-11-28. Nothing here reaches them until you publish again.</div>
    </div></div></div></div>
  ${uStatus('Chapter 3 · scene 25 · webtoon scene 1 · its base is 6 changes ahead')}
  ${mk(1, 126, 92)}${mk(2, 126, 150)}${mk(3, 126, 240)}${mk(4, 126, 380)}${mk(5, 126, 470)}${mk(6, 1004, 200)}${mk(7, 1012, 496)}`));

/* U9: round 2 of the model as a schema – the owner's thought of 2026-12-02, accepted the same day ("all other lines i accept") */
const uPill = (t, c) => `<span style="display:inline-block;margin:.3rem .3rem 0 0;padding:0 .5rem;height:1.15rem;line-height:1.1rem;border:1px solid ${c || 'var(--tool-line)'};border-radius:999px;font-size:var(--editor-label);${c ? `color:${c};` : 'color:var(--tool-muted);'}white-space:nowrap">${t}</span>`;
const uCanon = uPill('★ canon', 'var(--tool-warn)'), uPickW = uPill('webtoon', 'var(--sig-picture)'), uPickS = uPill('show', 'var(--sig-clock)');
const uRep = (x, y, kind, name, pills, o = {}) => uBox(x, y, 200, 76, kind, name, { ...o, body: `<div>${pills}</div>` });
const uStep = (x, y, kind, name, pills = '') => uBox(x, y, 180, 62, kind, name, { body: `<div>${pills}</div>` });
const uSub = (t) => `<span style="opacity:.6;text-transform:none;letter-spacing:0">· ${t}</span>`;
add('U', 'U9', 'Schema: a story scene holds representations – canon is a mark, a storyfront picks', 'your words of 2026-12-02: "each of the canoicals can also be a perfectly valid storyfront" · "even a text on screen can be absolute valid for a tiny showcase or demo" · "how about a scene can also exists as the canon, wouldnt this make it even easier? so we got just a switcher of which role we use as storyfront (who is representing this story scene. A Creative can start in any media, and we can fill the gap if we need any other on demand." · "a video sequence from any of the other canonical media which as I realize now is every possible role of story scene" · "a webtoon scene has slices renderers horizontal and vertical" · "Its own kind" · "all other lines i accept"',
  ['a story scene holds representations in any medium: a script, a song, a sketch, a still, a video, and scenes. One list; none has to exist before another. Any of them can be made from another one on a spore canvas (U10, 2026-12-03)',
   'canon is a mark on what the others start from. It is the origin: exactly one per story scene, and it can move at any time (your words of 2026-12-03) – here on the blocking, a scene. The others can be altered, and follow it when they are set to',
   '"based on" runs from any representation to any other (dashed, pointing at the base): take, overwrite, add',
   'each storyfront has a pick: who represents this story scene there. A list. The show picks the script – text on screen – and a deck scene',
   'two kinds of scene: the one scene format – a blocking, a deck scene, an experience scene (a scene with a target, a surface or a geo location marker) – and the webtoon scene, a kind of its own: slices, rendered vertically or horizontally',
   'start anywhere: three ways the same story scene can begin. A gap is filled on demand'],
  () => uFrame(`
  <div class="abs label" style="left:30px;top:22px">One story scene · its representations</div>
  <div class="abs label" style="left:990px;top:22px">The storyfronts · who represents it</div>
  ${uNote(1200, 22, 370, 'a schema, not a screen', { right: true })}
  ${uBox(30, 52, 900, 424, 'Story scene 25 ' + uSub('representations in any medium, in any order'), 'Winterliches Bergdorf', { c: 'var(--sig-scene)', pick: true })}
  ${uRep(50, 112, 'Script ' + uSub('text'), 'PLF steigt aus. Es war bitterkalt.', uPickS)}
  ${uRep(262, 112, 'Song ' + uSub('sound'), 'demo · phone recording', '')}
  ${uRep(474, 112, 'Sketch ' + uSub('picture'), 'take t1 · hand camera', '')}
  ${uRep(686, 112, 'Still ' + uSub('picture'), 'noir still · take t3', '')}
  ${uRep(50, 250, 'Blocking ' + uSub('a scene'), 'figures, place, cameras', uCanon, { c: 'var(--sig-scene)' })}
  ${uRep(262, 250, 'Deck scene ' + uSub('a scene'), 'cameras wide · close · track', uPickS, { c: 'var(--sig-scene)' })}
  ${uRep(474, 250, 'Webtoon scene 1 ' + uSub('slices'), '3 slices · camera close', uPickW, { c: 'var(--sig-picture)' })}
  ${uRep(686, 250, 'Webtoon scene 2 ' + uSub('slices'), '3 slices', uPickW, { c: 'var(--sig-picture)' })}
  ${uRep(474, 396, 'Video ' + uSub('a video file'), 'made from the blocking on a canvas', '')}
  <div class="abs muted" style="left:686px;top:396px;width:200px;height:72px;box-sizing:border-box;border:1px dashed var(--tool-line);border-radius:.5rem;padding:.3rem .6rem;font-size:var(--editor-label);line-height:1.4"><span class="label">Experience scene · not made</span><br>a gap: a scene + a target, a surface or a geo marker</div>
  ${uArrows([['M686 150 H678', 1], ['M150 250 V192', 1], ['M262 288 H254', 1], ['M574 326 C574 366, 150 366, 150 330', 1], ['M686 288 H678', 1]])}
  ${uNote(560, 194, 160, 'made from the sketch')}${uNote(160, 210, 200, 'made from the script')}${uNote(300, 372, 300, 'based on the blocking: takes · overwrites · adds')}
  ${uNote(50, 400, 400, '★ canon = what the others start from. One mark per story scene; it can sit on a scene. Dashed arrow = based on, pointing at the base.')}
  ${uBox(990, 112, 580, 76, 'Webtoon ' + uSub('the chapter, reading order'), 'picks', { c: 'var(--sig-picture)', body: `<div>${uPill('Webtoon scene 1', 'var(--tool-text)')}${uPill('Webtoon scene 2', 'var(--tool-text)')}</div>` })}
  ${uBox(990, 200, 580, 76, 'Show ' + uSub('Feilchen live, rows on the show clock'), 'picks', { c: 'var(--sig-clock)', body: `<div>${uPill('Script · as text on screen', 'var(--tool-text)')}${uPill('Deck scene', 'var(--tool-text)')}</div>` })}
  ${uBox(990, 288, 580, 76, 'Experience ' + uSub('Winterdorf walk, a found target'), 'picks', { c: 'var(--sig-scene)', body: `<div>${uPill('nothing yet · fill the gap')}</div>` })}
  ${uNote(990, 380, 580, 'The switcher: per storyfront, who stands for the story scene. Anything in the list can be picked – a scene, or a piece as it is. Publishing and the setting per kind stay with the pick.')}
  <span class="abs" style="left:30px;right:30px;top:492px;height:1px;background:var(--tool-line)"></span>
  <div class="abs label" style="left:30px;top:506px">A creative starts in any medium · the gaps are filled on demand</div>
  <div class="abs" style="left:30px;top:548px;width:200px;font-size:var(--editor-small)">Starts as a script</div>
  ${uStep(240, 536, 'Script', 'written first', uCanon)}${uStep(450, 536, 'Blocking', 'made from the script')}${uStep(660, 536, 'Webtoon scene', 'based on the blocking', uPickW)}
  <div class="abs" style="left:30px;top:632px;width:200px;font-size:var(--editor-small)">Starts as a webtoon</div>
  ${uStep(240, 620, 'Webtoon scene', 'drawn first', uCanon + uPickW)}${uStep(450, 620, 'Blocking', 'made from it, for a show')}${uStep(660, 620, 'Deck scene', 'based on the blocking', uPickS)}
  <div class="abs" style="left:30px;top:716px;width:200px;font-size:var(--editor-small)">A tiny showcase</div>
  ${uStep(240, 704, 'Script', 'nothing else exists', uCanon + uPickS)}
  ${uNote(450, 716, 400, 'the show picks the script: text on screen. Valid as it is; a scene can come later, or never.')}
  ${uArrows([['M420 567 H448'], ['M630 567 H658'], ['M420 651 H448'], ['M630 651 H658']])}
  ${mk(1, 6, 48)}${mk(2, 26, 244)}${mk(3, 536, 366)}${mk(4, 966, 196)}${mk(5, 450, 244)}${mk(6, 6, 502)}
  ${qcard(1120, 520, 'the mark on what the others start from: is it called origin or canon on screen', ['origin, your word of 2026-12-03 (recommended)', 'canon, as drawn'], 'Answered 2026-12-03, your words: "Yes, close it" – which of several picks plays answers itself: the webtoon reads its picks in order, a show\'s row names one, an experience plays the one whose target is found. #1088 is closed. Nothing is built.', '27rem')}`));
