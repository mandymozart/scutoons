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

add('U', 'U1', 'The Story workspace in the deck editor: a story scene\'s canon', 'your words of 2026-12-02 (canon, storyfront, the chapter as root, "The canon\'s scene") · U3, the schema ·the deck editor today (lap2 assets/deck: bar, floating panels, the 3D stage, the DOP) · lap 3 S1–S3 (decided, drawn for the creator) · lap 2 C3 (the Shots filmstrip) · EDITOR-UNIFICATION.md',
  ['Story is a fourth workspace of the deck editor, beside Scene · Rigging · Show (your word of 2026-12-02: "Yes, Story"); the chapter is the open item and the story\'s root',
   'the stage is the canon\'s own scene of the picked story scene, in the plain blocking look; its cameras live here and a shot points at one – "through the camera" beside it',
   'the timeline holds the chapter: the scenes in reading order, the open one\'s shots as previews, each at its furthest step of the canon – script, blocking, sketch, still',
   'the canon\'s keys, a row per entity of the scene tree that moves; the picked row opens as a curve. The ruler shows time, beats or both, and snapping follows it',
   'the Story panel: Canon or a storyfront – Webtoon, Experience, Show – says what you work on; under it the tree – toon, season, chapter, the story scenes, the open scene\'s shots (your words: "dont we have the tree view for this?"). The Inspector: the shot\'s slot, the canon\'s pieces with the song, and each storyfront with its scenes',
   'the song is a piece of the canon (your word of 2026-12-02) and lies under the shots as a lane; nothing is derived from it yet',
   'going in and out: right-click "Go inside" on a thing, right-click on empty timeline space "Go outside" – your words. The deck editor has no right-click menu today; it comes with this',
   'a rendered video is a lane like the song – your words of 2026-12-02: "i am missing a rendered video lane … we can capture any previs work to a generator and get a video sequence from any of the other canonical media"',
   'the creator shows this same workspace through wasm, as it shows the Spores canvas today; no Svelte copy'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:790px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Canon · blocking · 25-2')}
  <div class="abs" style="left:520px;width:420px;top:60px;display:flex;justify-content:center;z-index:30">${toolbar([tgroup(['pointer', 'expand', 'refresh'], 0), tgroup(['users', 'film', 'zap']), tgroup(['eye', 'grid']), tgroup(['search', 'plus', 'full'])])}</div>
  <div class="abs" style="left:1040px;top:58px;width:226px;height:512px;border-left:1px solid var(--tool-line);background:var(--tool-ground)">${cellName(8, 6, 'Through the camera')}<div class="abs" style="left:38px;top:44px;width:150px;height:447px;overflow:hidden;background:#fff;border:1px solid var(--tool-line)">${schem(150, 447)}</div></div>
  ${uShots(14, 58, 236, 506)}
  ${uInspector(1280, 58, 306, 506)}
  <div class="fp" style="left:14px;top:578px;width:1572px;height:330px">${dkHead('clock', { name: 'Timeline' })}
    ${uTransport()}</div>
  <div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">
  ${uRuler(650)}
  ${uLane(672, 20, 'Scenes', { eye: false })}<div class="abs" style="left:${UX}px;top:674px;width:${uSecs[4].b * UK - 3}px;height:16px;border:1px solid var(--tool-line);border-radius:.35rem;background:color-mix(in srgb,var(--sig-scene) 22%,var(--tool-ground));font-size:var(--editor-label);line-height:15px;padding:0 .5rem;box-sizing:border-box;display:flex;justify-content:space-between"><span>▾ 25 · Winterliches Bergdorf</span><span class="muted">◂ 24 &nbsp;·&nbsp; 26 ▸</span></div>
  ${uLane(694, 52, 'Shots · canon', { fold: undefined })}${uSecs.map((s, k) => uClip(s, k, 696, 48, k === 1)).join('')}
  ${uLane(748, 26, 'Keys · canon', { fold: true, eye: false, line: false })}
  ${uLane(774, 24, 'camera wide', { d: 1.1 })}${uKeys(786, uCamKeys, { pick: 1 })}${uKeys(786, [0, 6.4, 19.9], {})}${uKeys(786, [56.7, 63, 71], {})}
  ${uLane(798, 24, 'PLF', { d: 1.1 })}${uKeys(810, uPlfKeys)}${uKeys(810, [2.5, 11, 17], {})}${uKeys(810, [71, 78, 84.2], {})}
  ${uLane(822, 36, 'distance', { d: 2.2, muted: true, eye: false })}
  ${uCurve([[19.9, .2], [23.2, .78], [27.6, .55], [31.4, .12]], 824, 858, 'var(--sig-control)', { pick: 1, handles: 1 })}
  ${uLane(860, 20, 'Video · rendered', { line: false })}<div class="abs" style="left:${UX}px;top:862px;width:${31.4 * UK - 3}px;height:16px;box-sizing:border-box;border:1px solid var(--tool-line);border-radius:.3rem;overflow:hidden;background:repeating-linear-gradient(90deg,color-mix(in srgb,var(--sig-picture) 34%,var(--tool-ground)) 0 22px,color-mix(in srgb,var(--sig-picture) 20%,var(--tool-ground)) 22px 24px);font-size:var(--editor-label);line-height:14px;padding:0 .4rem;text-shadow:var(--tool-halo)">previs render · take 2 · from the blocking, by a generator</div><div class="abs muted" style="left:${UX + 31.4 * UK}px;top:862px;width:${25.3 * UK - 3}px;height:16px;box-sizing:border-box;border:1px dashed var(--tool-line);border-radius:.3rem;font-size:var(--editor-label);line-height:14px;padding:0 .4rem">not rendered</div>${uLane(880, 20, 'Song · canon', { muted: true, line: false })}<div class="abs" style="left:${UX}px;top:882px;width:${56.9 * UK}px;height:16px;border:1px solid var(--tool-line);border-radius:.35rem;overflow:hidden;opacity:.6">${wave(190, 'var(--sig-audio)')}</div>
  ${uHead(24.6, 652, 900)}</div>
  ${uStatus('Chapter 3 · canon draft saved')}
  <div class="abs" style="left:800px;top:736px;width:200px;z-index:35;border:1px solid var(--tool-line);border-radius:.6rem;background:var(--tool-ground);padding:.25rem;font-size:var(--editor-small)"><div class="lrow sel" style="min-height:1.7rem;padding:0 .55rem;display:flex;align-items:center;background:var(--tool-selected);border-radius:.4rem"><span style="flex:1">Go inside</span><span class="muted mono" style="font-size:var(--editor-label)">Enter</span></div><div class="lrow" style="min-height:1.7rem;padding:0 .55rem;display:flex;align-items:center"><span style="flex:1">Go outside</span><span class="muted mono" style="font-size:var(--editor-label)">Exit</span></div></div>
  ${mk(1, 1142, 14)}${mk(2, 640, 300)}${mk(3, 0, 700)}${mk(4, 0, 778)}${mk(5, 1262, 180)}${mk(6, 0, 884)}${mk(7, 1008, 740)}${mk(8, 124, 858)}`));

/* U2: the timeline taken full – the keyframe layer as curves, and the curve tools */
const uTool = (name, o = {}) => `<span class="kt ${o.on ? 'on' : ''}" style="${o.on ? 'background:var(--tool-selected);' : ''}">${name}</span>`;
const uTrack = (y, name, val, o = {}) => `<div class="lrow ${o.sel ? 'sel' : ''}" style="position:absolute;left:22px;top:${y}px;width:${UX - 34}px;min-height:26px;height:26px;padding:0 .4rem 0 ${.4 + (o.d || 0)}rem;border-radius:var(--editor-radius);font-size:var(--editor-small);gap:.35rem;${o.muted ? 'color:var(--tool-muted);' : ''}">${o.c ? `<span style="flex:none;width:.55rem;height:.55rem;border-radius:50%;background:${o.c}"></span>` : ''}<span style="flex:1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${name}</span><span class="mono muted" style="font-size:var(--editor-label)">${val || ''}</span></div>`;
const uBeats = (y) => `<span class="abs muted" style="left:30px;top:${y + 3}px;font-size:var(--editor-label)">bars · 120 bpm</span><div class="abs" style="left:${UX}px;right:14px;top:${y}px;height:18px;border-bottom:1px solid var(--tool-line)">${[...Array(43)].map((_, i) => `<span class="abs" style="left:${i * 2 * UK}px;top:${i % 4 ? 12 : 8}px;width:1px;height:${i % 4 ? 6 : 10}px;background:var(--tool-line)"></span>${i % 4 ? '' : `<span class="abs muted mono" style="left:${i * 2 * UK + 4}px;top:1px;font-size:var(--editor-label)">${i + 1}</span>`}`).join('')}</div>`;
const uDense = (t0, t1, n, y0, y1, c) => { const pts = [...Array(n)].map((_, i) => { const u = i / (n - 1); return [t0 + (t1 - t0) * u, .5 + .32 * Math.sin(u * 5.2) + .07 * Math.sin(i * 2.9) + .04 * Math.sin(i * 7.3)]; });
  return pts.map(([t, v]) => `<span class="abs" style="left:${UX + t * UK - 2}px;top:${y1 - 6 - v * (y1 - y0 - 12) - 2}px;width:4px;height:4px;transform:rotate(45deg);background:${c};opacity:.55;z-index:2"></span>`).join(''); };

add('U', 'U2', 'The one timeline: the canon\'s keys, a storyfront\'s on top, curves and their tools', 'your words of 2026-12-02: "start from the canon … a certain overwrite mentality" · "Single keys" · "Holds, with a mark" · "Setting per kind" · "syncronised bpm beat counts at any timeline interpretation" ·deck code: Bezier and easing only inside the camera (deck/space/src/space/dop: track.rs bezier, warp · moves.rs · take.rs keys); no curve type, no curve editor, no timeline widget in deck-kit · your words: "timelines and bezier curves … a few tools for curve interpolation and normalisation"',
  ['the timeline taken full, here on the Webtoon storyfront of story scene 25; time and beats both on the ruler, snapping to the one in use (a switch Time · Beats · Both, opening on Both – agreed 2026-12-02)',
   'tracks at the left are the scene tree – any entity, every field its Inspector shows; a storyfront starts from the canon\'s keys',
   'single keys are overwritten: a hollow key is taken from the canon, a filled one is overwritten here, the dashed curve is the canon\'s; a dot marks a key whose canon key changed or went – yours holds, until you clear the mark: "take the canon\'s" or "keep mine"',
   'the modes Step · Linear · Bezier · Ease and the tools Normalise, Reduce, Smooth, Retime',
   'a storyfront adds entities with their own independent keys (a speech bubble here); a handheld take is a curve like any other, reduced',
   'when the canon advances the storyfront takes the changes by a setting per kind: follow, ask me, never – "it follows" is the default. Five kinds: pieces, keys, cameras, script, timing. This is scene 1 of the webtoon\'s 2 in story scene 25 – your words: "first build n many scenes is crucial for my architecture"'],
  () => uFrame(`
  ${uBar()}
  <div class="abs" style="left:0;top:50px;width:1600px;height:901px;backdrop-filter:blur(6px)"></div>
  <div class="fp" style="left:14px;top:58px;width:1572px;height:850px">${dkHead('clock', { name: 'Timeline' })}
    ${uTransport({ ruler: 'Both', mid: `<span class="kp" style="--kit-h:1.7rem;height:2.2rem">${uTool('Canon')}${uTool('Webtoon', { on: true })}${uTool('Experience')}${uTool('Show')}</span><span class="kp" style="--kit-h:1.7rem;height:2.2rem">${uTool('Step')}${uTool('Linear')}${uTool('Bezier', { on: true })}${uTool('Ease')}</span><span class="kp" style="--kit-h:1.7rem;height:2.2rem">${uTool('Normalise')}${uTool('Reduce')}${uTool('Smooth')}${uTool('Retime')}</span>` })}</div>
  <div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">
  ${uRuler(132)}${uBeats(152)}
  ${uLane(172, 36, 'Shots · canon')}${uSecs.map((s, k) => uClip(s, k, 174, 32, k === 1)).join('')}
  ${uLane(208, 22, 'Slices · webtoon', { eye: false })}${[0, 3].map(k => [0, 1, 2].map(i => { const w = (uSecs[k].b - uSecs[k].a) * UK / 3; return `<span class="abs" style="left:${UX + uSecs[k].a * UK + i * w}px;top:211px;width:${w - 3}px;height:16px;border:1px solid var(--tool-line);border-radius:.3rem;background:linear-gradient(160deg,color-mix(in srgb,var(--sig-picture) 38%,var(--tool-ground)),color-mix(in srgb,var(--sig-scene) 24%,var(--tool-ground)))"></span>`; }).join('')).join('')}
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
  <div class="abs label" style="left:26px;top:700px">Webtoon · added here</div>${uTrack(718, 'bubble 1', 'own keys', { c: 'var(--sig-vote)', d: .6 })}
  ${uCurve([[36, .25], [44, .7], [52, .4]], 690, 880, 'var(--sig-vote)', { w: 1.6 })}
  <div class="abs small muted" style="left:${UX + 36 * UK}px;top:850px">bubble 1: added in the Webtoon, its own keys</div>
  <span class="abs" style="left:${UX}px;right:14px;top:500px;height:1px;background:var(--tool-line)"></span>
  ${[.25, .5, .75].map(v => `<span class="abs" style="left:${UX}px;right:14px;top:${490 - 6 - v * 228}px;height:1px;background:var(--tool-line);opacity:.35"></span>`).join('')}
  ${uCurve([[0, .5], [6.4, .5, 'lin'], [19.9, .2], [23.2, .78], [27.6, .55], [31.4, .12], [56.7, .12, 'step'], [63, .6], [71, .3]], 250, 490, 'var(--sig-control)', { keys: false, dash: true, op: .55, w: 1.2 })}
  ${uCurve([[0, .5], [6.4, .5, 'lin'], [19.9, .2], [23.2, .6], [27.6, .55], [31.4, .12], [56.7, .12, 'step'], [63, .82], [71, .3]], 250, 490, 'var(--sig-control)', { keys: false, handles: 3, w: 2 })}
  ${[[0, .5], [6.4, .5], [19.9, .2], [27.6, .55], [31.4, .12], [56.7, .12], [71, .3]].map(([t, v]) => uKey(t, 484 - v * 228, { c: 'var(--sig-control)' })).join('')}${uKey(23.2, 484 - .6 * 228, { pick: true })}${uKey(63, 484 - .82 * 228, { c: 'var(--sig-control)', fill: true })}<span class="abs" style="left:${UX + 63 * UK - 3}px;top:${484 - .82 * 228 - 16}px;width:6px;height:6px;border-radius:50%;background:var(--tool-warn);z-index:4"></span><div class="abs" style="left:${UX + 63 * UK + 14}px;top:${484 - .82 * 228 - 34}px;z-index:6"><span class="kp status" style="padding:0 .5rem;gap:.4rem"><span class="kc">take the canon's</span><span class="kc">keep mine</span></span></div>
  ${uCurve([[0, .7], [19.9, .7, 'lin'], [31.4, .42], [56.7, .42, 'lin'], [71, .66]], 250, 490, 'var(--sig-picture)', { op: .7, w: 1.2, hollow: true })}
  ${uCurve([[19.9, .34], [25.1, .46, 'lin'], [31.4, .9]], 250, 490, 'var(--sig-scene)', { op: .7, w: 1.2, hollow: true })}
  ${uCurve([[19.9, .3], [31.4, .3, 'step'], [45.2, .62, 'step'], [56.7, .62, 'step']], 250, 490, 'var(--sig-event)', { op: .6, w: 1.2, hollow: true })}
  ${uDense(19.9, 31.4, 70, 516, 880, 'var(--sig-audio)')}
  ${uCurve([[19.9, .5], [22.2, .78], [24.5, .78], [26.8, .5], [29.1, .23], [31.4, .22]], 516, 880, 'var(--sig-audio)', { w: 2, ease: .36, hollow: true })}
  <div class="abs small muted" style="left:${UX + 32.2 * UK}px;top:560px;line-height:1.5;width:300px">Reduce: the take's 412 recorded keys (faint) become 6 keys with Bezier handles; the path stays inside the tolerance.</div>
  <div class="abs" style="left:${UX + 23.2 * UK + 14}px;top:304px;z-index:6"><span class="kp status" style="padding:0 .6rem;gap:.5rem"><span class="mono">0:23.2</span><span class="mono">5.30 m</span><span class="muted">Bezier · overwritten · canon 6.10 m</span></span></div>
  ${uHead(24.6, 134, 892)}</div>
  ${uStatus('Chapter 3 · scene 25 · Webtoon · scene 1 of 2 · draft saved')}
  ${mk(1, 0, 150)}${mk(2, 0, 262)}${mk(3, 520, 330)}${mk(4, 1010, 68)}${mk(5, 150, 740)}${mk(6, 1166, 566)}
  <div class="fp" style="left:1196px;top:566px;width:330px;height:266px;z-index:30">${dkHead('sliders', { name: 'Webtoon 1 of 2 · from the canon' })}<div class="bd" style="font-size:var(--editor-small)">${[['pieces', 'follow'], ['keys', 'ask me'], ['cameras', 'never'], ['script', 'follow'], ['timing', 'follow']].map(([k, v]) => `<div style="display:flex;align-items:center;gap:.5rem;margin:.25rem 0"><span style="flex:1">${k}</span><div class="fld sel" style="width:8rem">${v}</div></div>`).join('')}<div class="muted" style="margin-top:.5rem;line-height:1.4">the canon is 2 changes ahead &nbsp;<span class="kc">Review</span></div></div></div>
  <div class="abs small" style="left:${UX + 32.2 * UK}px;top:640px;width:330px;line-height:1.5;z-index:30;color:var(--tool-muted)">hollow key: taken from the canon · filled: overwritten here · dashed curve: the canon's · dot: the canon changed under your key</div>`));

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
add('U', 'U3', 'Schema: story, scene, shot, slice, show – and what a pick lays on the timeline', 'the code today: Chapter.groups → slices (a slice points at its shot) · the storyboard\'s scenes (a place, a light) → groups → shots · a show\'s rows fire a scene and pick a camera shot · your words: "scenes are a child of our new stories, but also will be children of shows" · "a shot can consists of multiple slices" · on the card of the first drawing, 2026-12-02: "It is a scene" · on the second: "No, two things" · "the story scene is a container, that holds the various variations of that story moment for each manifestation" · "made is the stage depending on the consumption outlets"',
  ['the story\'s root is the chapter: it holds scenes in reading order; above it toon › seasons › chapters, each level holding the next – levels of the one tree; right-click "Go inside", and "Go outside" on empty timeline space (today two documents: the chapter and its storyboard)',
   'your words 2026-12-02: a story\'s section is a scene, and the story scene is a container – it holds the variations of one story moment, one per manifestation. A story that comes back to the same place with its state changed is read as a second story scene on that place',
   'the story scene holds the canon: its shots, each as far as the script, the blocking, the sketch or a still, and a song – what the story depends on. A shot is not a camera shot; it points at one – the camera shot lives in the canon\'s own plain scene',
   'the storyfronts – what faces the audience: the webtoon (the chapter\'s group, slices stacked or side by side), an experience (XR), the show (a deck scene with its tree and camera shots). Each holds as many scenes as it likes, from the first build. More can be added',
   'a show holds rows; a row fires the show\'s scene of a story scene and picks one of its camera shots (the reading; as built a row fires a deck scene)',
   'one timeline holds the whole story at once and opens inside it: chapter → scenes → shots → slices, the keys under them; a pick says what is open and in view. A show lays the same scenes on its own clock'],
  () => uFrame(`
  <div class="abs label" style="left:30px;top:22px">What holds what</div>
  ${uNote(1200, 22, 370, 'a schema, not a screen · an arrow = holds, in its own order', { right: true })}
  ${uBox(30, 166, 330, 50, 'Chapter <span style="opacity:.6;text-transform:none;letter-spacing:0">· the story\'s root</span>', 'Cat Pope · Chapter 3', { c: 'var(--sig-picture)' })}
  ${uLevel(54, 'Toon', [['Cat Pope', 1]])}${uLevel(80, 'Seasons', [['season 1', 1], ['season 2']])}${uLevel(106, 'Chapters', [['ch 1'], ['ch 2'], ['ch 3', 1], ['ch 4'], ['ch 5']])}
  ${uNote(30, 134, 300, 'each level holds the next; levels of the one tree: right-click Go inside · Go outside')}
  ${uArrows([['M345 128 V164', 1]])}
  ${uNote(30, 226, 330, 'the story is the chapter: it holds scenes in reading order, 24 · 25 · 26<br>today two documents – the chapter (groups → slices) and its storyboard (scenes → groups → shots)')}
  ${uBox(430, 112, 630, 40, 'Scene 24', 'Die Fahrt', { c: 'var(--sig-scene)', muted: true })}
  ${uBox(430, 166, 630, 262, 'Story scene 25 <span style="opacity:.6;text-transform:none;letter-spacing:0">· a container: one story moment – its canon, and the storyfronts</span>', 'Winterliches Bergdorf', { c: 'var(--sig-scene)', pick: true })}
  ${uBox(430, 442, 630, 40, 'Scene 26', 'Hinter der Wegkreuzung', { c: 'var(--sig-scene)', muted: true })}
  <div class="abs label" style="left:446px;top:214px">Canon <span style="opacity:.6;text-transform:none;letter-spacing:0">· what the story depends on: the script, the blocking, the sketch, a still, a song</span></div>
  ${uSecs.map((s, k) => uChip(s, k, 446 + k * 98, 234, 92, 56, { pick: k === 1, name: k === 3 ? `${s.id} <span style="opacity:.65">· Still</span>` : undefined })).join('')}
  ${uNote(948, 236, 100, 'the canon\'s scene: blocking, cameras')}
  <div class="abs label" style="left:446px;top:298px">Storyfronts <span style="opacity:.6;text-transform:none;letter-spacing:0">· what faces the audience: the canon\'s pieces or assets made from them – follow, ask or never: set per kind</span></div>
  ${uBox(446, 318, 194, 102, 'Webtoon', '1…n scenes · groups of slices', { c: 'var(--sig-picture)' })}
  ${[0, 1, 2].map(i => uChip({ st: 'made' }, 0, 456, 366 + i * 16, 70, 14, { face: uMadeFace, name: '' })).join('')}
  ${[0, 1, 2].map(i => uChip({ st: 'made' }, 0, 540 + i * 27, 366, 26, 46, { face: uMadeFace, name: '' })).join('')}
  ${uBox(648, 318, 194, 102, 'Experience', '1…n experience scenes', { c: 'var(--sig-scene)' })}
  ${uNote(658, 366, 174, 'the same moment, walked through')}
  ${uBox(850, 318, 194, 102, 'Show', '1…n deck scenes', { c: 'var(--sig-clock)' })}
  ${uNote(860, 364, 180, 'cameras placed as it likes')}
  ${['wide', 'close', 'track'].map((n, i) => `<span class="abs mono" style="left:${860 + i * 60}px;top:392px;width:56px;height:18px;line-height:17px;box-sizing:border-box;text-align:center;border:1px solid ${i === 0 ? 'var(--sig-clock)' : 'var(--tool-line)'};border-radius:999px;font-size:var(--editor-label)">${n}</span>`).join('')}
  ${uArrows([['M932 262 H946', 1]])}
  ${uBox(1130, 52, 440, 50, 'Show', 'Feilchen live <span class="muted">– rows on the show clock</span>', { c: 'var(--sig-clock)' })}
  ${uBox(1130, 166, 440, 44, 'Row 1 · bar 1', 'scene 25 › show › scene 1 · camera shot wide')}
  ${uBox(1130, 220, 440, 44, 'Row 2 · bar 9', 'scene 25 › show › scene 2 · camera shot close')}
  ${uBox(1130, 274, 440, 44, 'Row 3 · bar 17', 'scene 26 › show · a camera shot')}
  ${uNote(1130, 328, 440, 'a row fires the scene made for the show in a story scene and picks one of its camera shots (the reading; as built a row fires a deck scene)')}
  ${uArrows([['M360 191 H428'], ['M360 185 C395 185, 395 132, 428 132'], ['M360 197 C395 197, 395 462, 428 462'],
    ['M1350 102 V164'], ['M1130 188 C1095 188, 1100 360, 1046 360'], ['M1130 242 C1100 242, 1105 376, 1046 376'], ['M1130 296 C1095 296, 1100 462, 1062 462']])}
  <div class="abs" style="left:30px;top:356px;width:360px;font-size:var(--editor-small);line-height:1.45"><span class="kc" style="margin-bottom:.4rem">Your words 2026-12-02</span><br>The story scene is a container. The canon is what the story depends on: script, blocking, sketch, still. The storyfronts face the audience: webtoon, experience, show. A storyfront takes the canon's keys, overwrites what it needs and adds its own. It holds as many scenes as it likes. A song can be a piece of the canon. A story can come back to a place, its state changed.</div>
  <span class="abs" style="left:30px;right:30px;top:496px;height:1px;background:var(--tool-line)"></span>
  <div class="abs label" style="left:30px;top:510px">The timeline holds the whole story and opens inside it</div>
  ${uTL(540, 'Chapter', 'the root: the whole story', uChip({}, 0, MX, 542, 657, 22, { face: `<span style="position:absolute;inset:0;background:color-mix(in srgb,var(--sig-picture) 20%,var(--tool-ground))"></span>`, name: 'Chapter 3' }))}
  ${uTL(572, 'Scenes', 'in reading order; one is open', uChip({}, 0, MX, 574, 40 * TK - 3, 26, { face: uSceneFace, name: '▸ 24' }) + uChip({}, 0, MX + 40 * TK, 574, T25 * TK - 3, 26, { face: uSceneFace, name: '▾ 25 · Winterliches Bergdorf', pick: true }) + uChip({}, 0, MX + (40 + T25) * TK, 574, 50 * TK - 3, 26, { face: uSceneFace, name: '▸ 26' }))}
  ${uTL(608, 'Shots', 'the canon of the open scene, each in its state', uSecs.map((s, k) => uChip(s, k, MX + (40 + s.a) * TK, 610, (s.b - s.a) * TK - 3, 52, { name: s.id, face: k === 2 ? '' : undefined })).join('') + uFold(MX, 610, 40 * TK - 3, 52, '4 shots') + uFold(MX + (40 + T25) * TK, 610, 50 * TK - 3, 52, '6 shots'))}
  ${uTL(670, 'Slices', 'a storyfront: the webtoon\'s slices (lengths: proposal)', [0, 3].map(k => [0, 1, 2].map(i => { const w = (uSecs[k].b - uSecs[k].a) * TK / 3; return uChip({ st: 'made' }, 0, MX + (40 + uSecs[k].a) * TK + i * w, 672, w - 3, 24, { face: uMadeFace, name: '' }); }).join('')).join(''))}
  ${uTL(704, 'Keys · canon', 'any entity of the open scene', uKeyRow(716, [44, 52, 61, 70, 78, 90, 104, 118]))}
  ${uTL(734, 'Keys · webtoon', 'dim: the canon\'s · filled: overwritten · dot: the canon changed', uKeys3(746, [[44], [52], [61, 2], [70, 2], [78], [90], [104, 2], [118]]) + `<span class="abs" style="left:${MX + 104 * TK - 3}px;top:733px;width:6px;height:6px;border-radius:50%;background:var(--tool-warn)"></span>`)}
  ${uTL(764, '+ an entity of the webtoon', 'added on top: its own, independent keys', uKeys3(776, [[48, 1], [66, 1], [84, 1], [110, 1]]))}
  <span class="abs muted mono" style="left:${MX + 664}px;top:716px;font-size:var(--editor-label);white-space:nowrap">sec ⇄ beats</span>
  ${uNote(MX, 796, 660, 'One timeline for the whole chapter. A scene opens into its shots, a shot into its slices, the keys lie under them: the canon\'s, and each storyfront\'s on top; closed scenes stay as one block. A pick – a scene, several shots, a group of slices – says what is open and in view, it does not swap the timeline.')}
  ${uCase(846, 'Show', 'a show', 'the same scenes on the show clock; each row a scene and one of its camera shots', uRun(846, [[176, uRow('row 1 · scene 25 · wide')], [176, uRow('row 2 · scene 25 · close')], [240, uRow('row 3 · scene 26')]]), 'bars · beats')}
  ${mk(1, 6, 150)}${mk(2, 440, 92)}${mk(3, 1040, 196)}${mk(4, 1040, 290)}${mk(5, 1096, 48)}${mk(6, 6, 500)}
  ${qcard(1120, 520, 'a storyfront holds n scenes in one story scene: what orders or picks among them (#1088)', ['the container picks – a show\'s row, an experience\'s target, the chapter\'s reading; their order is the fallback (recommended)', 'always in their order', 'by the state alone – the story variables'], 'Answered 2026-12-02 and drawn here: n scenes per storyfront from the first build · a song among the canon\'s pieces · levels are the tree\'s, right-click Go inside and Go outside · the plan is agreed, tickets #1073–#1116. Rows, keys, camera shots and the slices are made up; the shots are sb-25\'s.', '27rem')}`));

/* U4: the shared sequence core and the one model for the data – asked for by the owner 2026-12-02
   ("In my mind the sequence core is still very much present … sketch how we can have a shared core and the on model for data").
   The core's words (sequence, step, cursor, next, window, driver, lane) are scenes/CONCEPT.md §3's, of 2026-11-20. */
const uDrv = (y, who, how) => `<div class="abs" style="left:580px;top:${y}px;width:500px;height:34px;display:flex;align-items:center;gap:.8rem;border-bottom:1px solid var(--tool-line);font-size:var(--editor-small)"><span style="flex:none;width:10.5rem">${who}</span><span class="muted" style="flex:1;line-height:1.3">${how}</span></div>`;
add('U', 'U4', 'Schema: one model for the data, one core that moves through it', 'scenes/CONCEPT.md §3 and §5 of 2026-11-20 (the sequence core: sequence, step, lane, window, cursor, driver, next, window – dropped then) · today\'s model (U3) · your words of 2026-12-02: "One model !" · "In my mind the sequence core is still very much present" · "An experience has surfaces which are unique to them for the moment"',
  ['one model for the data: a chapter is a sequence of story scenes; a story scene holds its canon and one part per storyfront. In the concept of 2026-11-20 this was the "step" with a "lane" per output – page, stage, target: the same shape',
   'each part starts from the canon: takes, overwrites, adds (today\'s rules). A part holds as many scenes as it likes – your words: "first build n many scenes is crucial for my architecture"',
   'the containers keep their own order and their own rules: the chapter reads in order, a show fires rows on its clock, an experience has its surfaces and targets and no order. A show and an experience point at story scenes\' parts, they do not copy them',
   'the shared core: one cursor per driver, one next(), one window() – one definition for the reader\'s next step, the conductor\'s GO, XR\'s prepared scenes and the editor\'s playhead',
   'why it was dropped on 2026-11-20: your words then – "perhaps i was going too far … the container is media specific" – and the agent cut the core together with the renaming. Nothing of it was built',
   'what stays of 2026-11-20: a player draws only its own part and keeps its own rules of play'],
  () => uFrame(`
  <div class="abs label" style="left:30px;top:22px">The data: one model</div>
  <div class="abs label" style="left:840px;top:22px">The containers: their own order, their own rules</div>
  ${uNote(1200, 22, 370, 'a schema, not a screen', { right: true })}
  ${uBox(30, 52, 730, 50, 'Chapter <span style="opacity:.6;text-transform:none;letter-spacing:0">· the story\'s root · a sequence</span>', 'Cat Pope · Chapter 3 – story scenes in reading order', { c: 'var(--sig-picture)' })}
  ${uBox(30, 116, 730, 38, 'Story scene 24', 'Die Fahrt', { c: 'var(--sig-scene)', muted: true })}
  ${uBox(30, 166, 730, 232, 'Story scene 25 <span style="opacity:.6;text-transform:none;letter-spacing:0">· a step of the sequence</span>', 'Winterliches Bergdorf', { c: 'var(--sig-scene)', pick: true })}
  ${uBox(30, 410, 730, 38, 'Story scene 26', 'Hinter der Wegkreuzung', { c: 'var(--sig-scene)', muted: true })}
  ${uBox(46, 216, 216, 166, 'Canon', 'what the story depends on')}
  ${uNote(56, 262, 196, 'script · blocking · sketch · still · song<br>the canon\'s scene and its cameras<br>the canon\'s keys<br>a timing, carried down')}
  ${uBox(500, 216, 246, 50, 'Webtoon part', '1…n scenes · groups of slices', { c: 'var(--sig-picture)' })}
  ${uBox(500, 274, 246, 50, 'Experience part', '1…n experience scenes', { c: 'var(--sig-scene)' })}
  ${uBox(500, 332, 246, 50, 'Show part', '1…n deck scenes', { c: 'var(--sig-clock)' })}
  ${uNote(292, 276, 180, 'starts from the canon:<br>takes · overwrites · adds')}
  ${uArrows([['M262 241 H498', 1], ['M262 299 H286', 1], ['M476 299 H498', 1], ['M262 357 H498', 1]])}
  ${uBox(840, 216, 730, 50, 'Chapter <span style="opacity:.6;text-transform:none;letter-spacing:0">· the webtoon</span>', 'reading order 24 → 25 → 26 <span class="muted">– driver: the reader\'s scroll</span>', { c: 'var(--sig-picture)' })}
  ${uBox(840, 274, 730, 50, 'Experience', 'its surfaces and targets, no order <span class="muted">– driver: a found target</span>', { c: 'var(--sig-scene)' })}
  ${uBox(840, 332, 730, 50, 'Show', 'rows on the show clock <span class="muted">– driver: the conductor: GO, an event, a moment</span>', { c: 'var(--sig-clock)' })}
  ${uArrows([['M840 241 H748'], ['M840 299 H748'], ['M840 357 H748']])}
  ${uNote(840, 62, 730, 'A container points at the story scenes\' parts; it does not copy them. The chapter\'s order is the story\'s. A show and an experience are sequences of their own.')}
  ${uNote(840, 394, 730, 'Your words: an experience\'s surfaces are its own for the moment; later they sit in the network map, for a venue or a real place.')}
  <span class="abs" style="left:30px;right:30px;top:470px;height:1px;background:var(--tool-line)"></span>
  <div class="abs label" style="left:30px;top:484px">The core: one definition of moving through a sequence</div>
  ${uBox(30, 514, 500, 60, 'The sequence core <span style="opacity:.6;text-transform:none;letter-spacing:0">· in the Rust core, no screen, no IO</span>', 'sequence · step · cursor · next() · window()')}
  ${uNote(30, 586, 500, '<b>cursor</b> – where a driver stands: a story scene and a place inside it<br><b>next()</b> – the authored end, else the next in order, else the sequence\'s own end, which may be a step of another sequence<br><b>window()</b> – what to prepare, keep and release around the cursor, nearest first; the budget is the player\'s')}
  ${uNote(30, 700, 500, 'Today each has its own: the reader\'s nextStep() and lookahead in TypeScript, the conductor\'s GO and the deck\'s "fetch every piece first" in Rust, OSCT\'s prepared scenes in TypeScript.')}
  <div class="abs label" style="left:580px;top:514px">Drivers move the cursor</div>
  ${uDrv(536, 'the reader\'s scroll', 'continuous; reaching a story scene')}
  ${uDrv(570, 'the conductor', 'GO, a hand fire, an event, a moment on the clock')}
  ${uDrv(604, 'a story event', 'from the reader, the script or a vote: jumps to the step it fires')}
  ${uDrv(638, 'the XR tracker', 'a found target: random access')}
  ${uDrv(672, 'the editor\'s playhead', 'time or beats on the one timeline <span style="color:var(--tool-warn)">(new with today\'s model)</span>')}
  ${uNote(580, 720, 500, 'A player draws only its own part: the reader its page, a deck its stage, the XR viewer its target. Each keeps its own rules of play.')}
  ${mk(1, 6, 48)}${mk(2, 372, 250)}${mk(3, 816, 196)}${mk(4, 6, 510)}${mk(5, 556, 700)}
  ${qcard(1120, 490, 'a song is a piece of the canon: what does it give the other pieces', ['nothing in the first build – it is attached and plays under the shots (recommended)', 'its tempo becomes the canon\'s tempo', 'tempo and a first cut of the shots\' lengths'], 'Answered 2026-12-02: "All stages" – 44 tickets, #1073–#1116, under #1069 · n scenes per storyfront from the first build · the reader runs the core as wasm, its first page drawn before the core arrives · #1069 owns the scene format\'s extension · the core is built after the one model. Nothing is built.', '27rem')}`));

/* U5–U8: the four screens not drawn before (#1101, #1102), asked for by the owner 2026-12-02 ("Yes, draw them").
   Story on a webtoon storyfront, on an experience storyfront, on the show storyfront beside Show and Scene, and the review of the
   canon's changes. Everything on them beyond the owner's rules (n scenes, start from the canon, overwrite, mark, setting per kind,
   published stays published, an experience's own surfaces) is the agent's proposal for his answer. */
const uFoldRow = (name, d, shut) => `<div class="fold ${shut ? 'shut ' : ''}label" style="white-space:nowrap;overflow:hidden;margin-left:${d}rem">${name}</div>`;
const uTreeTop = () => uFoldRow('Cat Pope', 0) + uFoldRow('Season 1', .4) + uFoldRow('Chapter 3', .8) + uFoldRow('24 &nbsp;Die Fahrt', 1.1, 1) + uFoldRow('25 &nbsp;Winterliches Bergdorf', 1.1);
const uSceneRow = (name, sub, o = {}) => `<div class="lrow" style="gap:.55rem;min-height:44px;padding:0 .35rem;margin-left:.6rem;border-radius:var(--editor-radius);${o.pick ? 'background:var(--tool-selected);' : ''}${o.muted ? 'color:var(--tool-muted);' : ''}"><span style="position:relative;flex:none;width:56px;height:34px;border:1px ${o.add ? 'dashed' : 'solid'} var(--tool-line);border-radius:.3rem;overflow:hidden;background:var(--tool-ground)">${o.face || ''}</span><span style="flex:1;min-width:0"><span style="display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${name}</span><span class="muted" style="font-size:var(--editor-label)">${sub}</span></span></div>`;
const uStory = (on, rows) => `<div class="fp" style="left:14px;top:58px;width:236px;height:506px">${dkHead('film', { name: 'Story' })}<div class="bd" style="font-size:var(--editor-small)"><div style="display:flex;margin:0 0 .45rem"><span class="kp" style="--kit-h:1.5rem;height:1.9rem;font-size:var(--editor-label)">${['Canon', 'Webtoon', 'Experience', 'Show'].map((n, i) => uTool(n, { on: i === on })).join('')}</span></div>${uTreeTop()}${rows}${uFoldRow('Shots · canon &nbsp;5', 1.7, 1)}${uFoldRow('26 &nbsp;Hinter der Wegkreuzung', 1.1, 1)}<div style="position:absolute;left:.5rem;right:.5rem;bottom:.5rem">${treeFoot()}</div></div></div>`;
const uInsp = (title, body) => `<div class="fp" style="left:1280px;top:58px;width:306px;height:506px">${dkHead('sliders', { tabs: `<span class="tab on">Inspector</span><span class="tab">Spores</span><span class="tab">Log</span>` })}<div class="bd" style="font-size:var(--editor-small)"><div class="label" style="margin:.1rem 0 .35rem">${title}</div>${body}</div></div>`;
const uLbl = (t) => `<div class="label" style="margin:.6rem 0 .2rem">${t}</div>`;
const uTimeline = (o = {}) => `<div class="fp" style="left:14px;top:578px;width:1572px;height:330px">${dkHead('clock', { name: 'Timeline' })}${uTransport(o)}</div>`;
const uScenesLane = () => `${uLane(672, 20, 'Scenes', { eye: false })}<div class="abs" style="left:${UX}px;top:674px;width:${uSecs[4].b * UK - 3}px;height:16px;border:1px solid var(--tool-line);border-radius:.35rem;background:color-mix(in srgb,var(--sig-scene) 22%,var(--tool-ground));font-size:var(--editor-label);line-height:15px;padding:0 .5rem;box-sizing:border-box;display:flex;justify-content:space-between"><span>▾ 25 · Winterliches Bergdorf</span><span class="muted">◂ 24 &nbsp;·&nbsp; 26 ▸</span></div>`;
const uCanonShots = (y, h) => `${uLane(y, h, 'Shots · canon', { muted: true, eye: false })}<div class="abs" style="left:0;top:0;width:1600px;height:951px;opacity:.5">${uSecs.map((s, k) => uClip(s, k, y + 2, h - 4, false)).join('')}</div>`;
const uSongLane = () => `${uLane(868, 30, 'Song · canon', { muted: true, line: false })}<div class="abs" style="left:${UX}px;top:872px;width:${56.9 * UK}px;height:24px;border:1px solid var(--tool-line);border-radius:.35rem;overflow:hidden;opacity:.6">${wave(190, 'var(--sig-audio)')}</div>`;
const uMade = `linear-gradient(160deg,color-mix(in srgb,var(--sig-picture) 38%,var(--tool-ground)),color-mix(in srgb,var(--sig-scene) 24%,var(--tool-ground)))`;
const uSliceClip = (t0, t1, y, h, name, o = {}) => `<div class="abs" style="left:${UX + t0 * UK}px;top:${y}px;width:${(t1 - t0) * UK - 3}px;height:${h}px;box-sizing:border-box;border:${o.pick ? '2px solid var(--tool-text)' : `1px ${o.own ? 'dashed' : 'solid'} var(--tool-line)`};border-radius:.35rem;overflow:hidden;background:${o.own ? 'var(--tool-control)' : uMade};font-size:var(--editor-label);padding:.1rem .4rem;white-space:nowrap;text-shadow:var(--tool-halo)">${name}</div>`;
const uMark = (t, y) => `<span class="abs" style="left:${UX + t * UK - 3}px;top:${y - 15}px;width:6px;height:6px;border-radius:50%;background:var(--tool-warn);z-index:4"></span>`;
const uPageSlice = (y, h, o = {}) => `<div class="abs" style="left:930px;top:${y}px;width:210px;height:${h}px;box-sizing:border-box;border:${o.pick ? '2px solid var(--tool-text)' : '1px solid var(--tool-line)'};overflow:hidden;background:${o.sk ? '#fff' : uMade}">${o.sk ? schem(210, h) : ''}${o.inner || ''}</div>`;

add('U', 'U5', 'Story on a webtoon storyfront: a scene of its own, based on the canon', 'your words of 2026-12-02: "start from the canon … i can overwrite them for my specific application … add entities that have their own indepentend keys" · "storyfront can place cameras how they like" · "first build n many scenes" · agreed as recommended: a slice without a shot is allowed and shows as added · U1, U2 · ticket #1101',
  ['Story with the switch on Webtoon. Under story scene 25 the tree lists the webtoon\'s scenes – two here – and a new one is added "based on the canon"; the canon\'s shots stay one row below, closed',
   'the stage is this webtoon scene: the canon\'s scene with what the webtoon changed – its own camera "close", a speech bubble added here. What follows the canon is drawn plain, what is the webtoon\'s own in its colour',
   'beside it the page: the scene\'s slices stacked at the reader\'s width, the picked slice framed. The slice editor\'s work (order, heights, lettering) happens here – stage G',
   'the timeline: the canon\'s shots dimmed above, the webtoon\'s slices under them. A slice lies under a shot, or stands alone – "added here", no shot under it',
   'the webtoon\'s keys: hollow taken from the canon, filled overwritten, the dot a mark; the bubble has its own',
   'the Inspector says for the picked slice what it has from the canon and how: follows, made from, overwritten, added here – and how far the canon is ahead',
   'made up for the picture: the slices, their lengths, the camera "close", the bubble. Open: does a webtoon scene always show the page beside the stage, or is the page the stage'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:560px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Webtoon · scene 1 of 2 · based on the canon')}
  <div class="abs" style="left:470px;top:300px;width:150px;height:44px;border:1.5px solid var(--sig-vote);border-radius:1.2rem;background:var(--tool-ground);display:flex;align-items:center;justify-content:center;font-size:var(--editor-small);z-index:6">Es war bitterkalt.</div>
  <span class="abs" style="left:470px;top:278px;font-size:var(--editor-label);color:var(--sig-vote);z-index:6">bubble 1 · added here</span>
  <span class="abs kc" style="left:262px;top:100px;z-index:30;border-color:var(--sig-picture)">camera close · the webtoon's own</span>
  <span class="abs kc muted" style="left:262px;top:130px;z-index:30">camera wide · the canon's, follows</span>
  <div class="abs" style="left:810px;top:58px;width:456px;height:512px;border-left:1px solid var(--tool-line);background:var(--tool-ground)">${cellName(8, 6, 'The page · reader width')}</div>
  ${uPageSlice(104, 138, { sk: true })}${uPageSlice(246, 176, { pick: true, inner: `<span style="position:absolute;left:18px;top:22px;width:120px;padding:.3rem .5rem;border-radius:1rem;background:#fff;color:#111;font-size:var(--editor-label);line-height:1.3">Es war bitterkalt.</span>` })}${uPageSlice(426, 128)}
  <span class="abs muted" style="left:1152px;top:112px;font-size:var(--editor-label)">s1</span><span class="abs" style="left:1152px;top:254px;font-size:var(--editor-label)">s2 · picked</span><span class="abs muted" style="left:1152px;top:434px;font-size:var(--editor-label)">s3</span>
  ${uStory(1, uSceneRow('Webtoon scene 1', '3 slices · 2 keys overwritten', { pick: true, face: `<span style="position:absolute;inset:0;background:${uMade}"></span>` }) + uSceneRow('Webtoon scene 2', '3 slices · follows', { face: `<span style="position:absolute;inset:0;background:${uMade}"></span>` }) + uSceneRow('Add a scene', 'based on the canon', { add: true, muted: true }))}
  ${uInsp('Slice · 25 · s2', `
    <div style="display:flex;gap:.6rem;align-items:flex-start"><div class="slot" style="position:relative;flex:none;width:86px;height:98px;border-style:solid;border-color:var(--tool-line);overflow:hidden;background:${uMade}"></div>
    <div style="flex:1;min-width:0"><div class="fld" style="margin-bottom:.4rem">${ic('film')}panel p2<span style="flex:1"></span><span class="muted">2 bars</span></div><span class="kc">${ic('sparkles')}generator · noir panel</span><div class="muted" style="margin-top:.45rem;line-height:1.4">made from the canon's still</div></div></div>
    ${uLbl('From the canon')}
    ${layerRow('Shot', '25-2 · lies under it')}${layerRow('Still', 'made from · take t1')}${layerRow('PLF', 'follows')}${layerRow('Camera', 'close · the webtoon\'s own', { sel: true })}${layerRow('Keys', '2 overwritten · 1 marked')}
    ${uLbl('Added here')}
    ${layerRow('bubble 1', 'own keys')}
    <div class="muted" style="margin-top:.6rem;line-height:1.4">the canon is 2 changes ahead &nbsp;<span class="kc">Review</span></div>`)}
  ${uTimeline({ ruler: 'Both' })}
  <div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">
  ${uRuler(650)}${uScenesLane()}
  ${uCanonShots(694, 30)}
  ${uLane(728, 40, 'Slices · webtoon 1')}
  ${uSliceClip(0, 6.6, 730, 36, 's1')}${uSliceClip(6.6, 13.3, 730, 36, '')}${uSliceClip(13.3, 19.9, 730, 36, '')}${uSliceClip(19.9, 25.6, 730, 36, '')}${uSliceClip(25.6, 31.4, 730, 36, 's2', { pick: true })}${uSliceClip(36, 44, 730, 36, 'added here · no shot', { own: true })}${uSliceClip(56.7, 63.8, 730, 36, 's3')}${uSliceClip(63.8, 71, 730, 36, '')}
  ${uLane(772, 22, 'Keys · webtoon', { fold: true, eye: false, line: false })}
  ${uLane(794, 24, 'camera close', { d: 1.1 })}${uKeys(806, [19.9, 23.2, 27.6, 31.4], {})}${uKey(23.2, 806, { fill: true })}${uKey(27.6, 806, { fill: true })}${uMark(27.6, 806)}
  ${uLane(818, 24, 'PLF', { d: 1.1 })}${uKeys(830, [19.9, 25.1, 31.4], {})}
  ${uLane(842, 24, 'bubble 1', { d: 1.1 })}${uKeys(854, [21, 24.5, 29], { c: 'var(--sig-vote)', fill: true })}
  ${uSongLane()}
  ${uHead(26.4, 652, 900)}</div>
  ${uStatus('Chapter 3 · scene 25 · Webtoon · scene 1 of 2 · draft saved')}
  ${mk(1, 0, 258)}${mk(2, 640, 200)}${mk(3, 1166, 180)}${mk(4, 0, 736)}${mk(5, 0, 800)}${mk(6, 1262, 250)}`));

add('U', 'U6', 'Story on an experience storyfront: the same moment, walked through', 'your words of 2026-12-02: "also for live performance alternative live or reader or experience scenes can be attached to a story scene" · "An experience has surfaces which are unique to them for the moment eventually we have them in our network map. For a venue or irl place." · "some slots … only unlock if game state holds a certain amount of cucumbers" · U4 (the experience has no order; its driver is a found target) · ticket #1101',
  ['Story with the switch on Experience: story scene 25 has one experience scene, based on the canon; more can be added',
   'the stage is the experience scene: the canon\'s figures and place, without the canon\'s cameras – the viewer is the camera. What the experience left out is drawn faint',
   'your words of 2026-12-02: an experience scene is "just scenes with two special experience items. if one is placed it is becoming a xr scene" – the target and the surface, "or a geo location marker". Drawn so: a plain scene, a target placed in it. Today\'s code is not built this way (OSCT\'s model: surfaces, entries, each entry\'s target)',
   'through the phone: what a visitor sees at the target, in place of "through the camera"',
   'the timeline: an experience scene has no place in the reading order – it plays when its target is found and loops; its keys start from the canon\'s like any storyfront\'s',
   'the Inspector: what follows the canon, what is hidden here, the target, and a condition on the story variables – unlocks come after the first build',
   'made up for the picture: the experience "Winterdorf walk", its target, the loop, the condition. Open: is an experience scene edited here in Story, or does Story only attach it and the XR editor (#482) edits it'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:790px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Experience · scene 1 · based on the canon')}
  <div class="abs" style="left:560px;top:250px;width:150px;height:210px;border:1.5px dashed var(--sig-scene);border-radius:.4rem;z-index:6"></div>
  <span class="abs" style="left:560px;top:228px;font-size:var(--editor-label);color:var(--sig-scene);z-index:6">target · poster, 60 × 84 cm · an experience item</span>
  <span class="abs kc muted" style="left:262px;top:100px;z-index:30">no camera · the viewer is the camera</span>
  <span class="abs kc muted" style="left:262px;top:130px;z-index:30">villager · hidden here</span>
  <div class="abs" style="left:1040px;top:58px;width:226px;height:512px;border-left:1px solid var(--tool-line);background:var(--tool-ground)">${cellName(8, 6, 'Through the phone')}<div class="abs" style="left:43px;top:52px;width:140px;height:290px;border:2px solid var(--tool-text);border-radius:1.2rem;overflow:hidden"><div style="position:absolute;left:-330px;top:-130px;width:790px;height:520px">${blockView()}</div></div><div class="abs muted" style="left:16px;right:16px;top:360px;font-size:var(--editor-label);line-height:1.4">at the target, in the visitor's hand. The scene is anchored on the poster; the visitor walks around PLF.</div></div>
  ${uStory(2, uSceneRow('Experience scene 1', 'target: poster · loops', { pick: true, face: uSceneFace }) + uSceneRow('Add a scene', 'based on the canon', { add: true, muted: true }))}
  ${uInsp('Experience scene 1 · story scene 25', `
    ${uLbl('From the canon')}
    ${layerRow('Blocking', 'the canon\'s scene · follows')}${layerRow('PLF', 'follows · 1 key overwritten', { sel: true })}${layerRow('villager', 'hidden here', { none: true })}${layerRow('Cameras', 'not used', { none: true })}${layerRow('Song', 'follows')}
    ${uLbl('Experience items · placed here')}
    ${layerRow('Target', 'poster · 60 × 84 cm')}${layerRow('Surface', '–', { none: true })}${layerRow('Geo marker', '–', { none: true })}
    ${uLbl('Plays when')}
    <div style="display:flex;gap:.4rem"><div class="fld sel" style="flex:1">the target is found</div></div>
    <div class="muted" style="margin-top:.4rem;line-height:1.4">and: cucumbers ≥ 3 &nbsp;<span class="kc">later</span></div>`)}
  ${uTimeline({ ruler: 'Both' })}
  <div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">
  ${uRuler(650)}${uScenesLane()}
  ${uCanonShots(694, 30)}
  ${uLane(728, 40, 'Experience scene 1')}
  <div class="abs" style="left:${UX + 19.9 * UK}px;top:730px;width:${11.5 * UK - 3}px;height:36px;box-sizing:border-box;border:2px solid var(--tool-text);border-radius:.35rem;background:color-mix(in srgb,var(--sig-scene) 22%,var(--tool-ground));font-size:var(--editor-label);padding:.1rem .4rem;display:flex;justify-content:space-between"><span>from shot 25-2 · 11.5 s</span><span>↻ loops</span></div>
  <span class="abs muted" style="left:${UX + 32.2 * UK}px;top:740px;font-size:var(--editor-label)">no place in the reading order · plays when its target is found</span>
  ${uLane(772, 22, 'Keys · experience', { fold: true, eye: false, line: false })}
  ${uLane(794, 24, 'PLF', { d: 1.1 })}${uKeys(806, [19.9, 25.1, 31.4], {})}${uKey(25.1, 806, { fill: true })}
  ${uLane(818, 24, 'camera wide', { d: 1.1, muted: true, eye: false })}<span class="abs muted" style="left:${UX + 19.9 * UK}px;top:822px;font-size:var(--editor-label)">the canon's camera keys are not taken</span>
  ${uSongLane()}
  ${uHead(24.6, 652, 900)}</div>
  ${uStatus('Chapter 3 · scene 25 · Experience · scene 1 · draft saved')}
  ${mk(1, 0, 258)}${mk(2, 760, 150)}${mk(3, 532, 226)}${mk(4, 1238, 120)}${mk(5, 0, 736)}${mk(6, 1262, 250)}`));

add('U', 'U7', 'Story on the show storyfront – beside the Show and Scene workspaces', 'your words: "scenes are a child of our new stories, but also will be children of shows" · "storyfront can place cameras how they like" · U3 (a show\'s row fires the show scene of a story scene and picks a camera shot) · the deck editor today: Scene (a deck scene\'s tree and wiring), Show (rows on the show clock) · ticket #1102',
  ['Story with the switch on Show: story scene 25 has two deck scenes for the show, each based on the canon. This is the same deck scene the Scene workspace opens – one document, not a copy',
   'the stage is the deck scene with the show\'s own cameras; Story changes what the scene takes, overwrites and adds against the canon',
   'the show\'s rows that fire this scene are listed beside it, read only: the order and the clock are the Show workspace\'s. A click goes there, to the row',
   '"Open in Scene" goes to the same scene in the Scene workspace: its tree, its modules, its wiring to the decks. Story does not show wiring',
   'the timeline is the story\'s: the canon\'s shots, the show scene\'s keys over the canon\'s. The rows lie above as marks on the show\'s bars – the story does not move them',
   'so three workspaces, one scene: Story – what it is against the canon; Scene – how it is built and wired; Show – when it fires',
   'made up for the picture: the show "Feilchen live", its rows and bars, the cameras. Open: a deck scene that belongs to no story scene still exists (a show without a story) – it simply has no canon'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:790px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Show · deck scene 1 · based on the canon')}
  <div class="abs" style="left:262px;top:100px;display:flex;gap:.35rem;z-index:30">${['wide', 'close', 'track'].map((n, i) => `<span class="mono" style="padding:0 .7rem;height:1.5rem;line-height:1.45rem;border:1px solid ${i === 0 ? 'var(--sig-clock)' : 'var(--tool-line)'};border-radius:999px;font-size:var(--editor-label);background:var(--tool-ground)">${n}</span>`).join('')}<span class="muted" style="font-size:var(--editor-label);line-height:1.5rem">the show's own cameras</span></div>
  <div class="abs" style="left:1040px;top:58px;width:226px;height:512px;border-left:1px solid var(--tool-line);background:var(--tool-ground)">${cellName(8, 6, 'Show · Feilchen live')}</div>
  ${uBox(1050, 104, 206, 46, 'Row 1 · bar 1', 'this scene · wide', { pick: true, c: 'var(--sig-clock)' })}
  ${uBox(1050, 158, 206, 46, 'Row 2 · bar 9', 'deck scene 2 · close', { c: 'var(--sig-clock)' })}
  ${uBox(1050, 212, 206, 46, 'Row 3 · bar 17', 'scene 26 · a camera', { c: 'var(--sig-clock)', muted: true })}
  <div class="abs muted" style="left:1056px;top:270px;width:196px;font-size:var(--editor-label);line-height:1.4">the rows that fire this story scene – read only here. Their order and clock are the Show workspace's.</div>
  <div class="abs" style="left:1056px;top:346px;display:flex;flex-direction:column;gap:.4rem;z-index:6"><span class="kc">${ic('clock')}Open in Show · row 1</span><span class="kc">${ic('grid')}Open in Scene · tree and wiring</span></div>
  ${uStory(3, uSceneRow('Deck scene 1', 'cameras wide · close · track', { pick: true, face: uSceneFace }) + uSceneRow('Deck scene 2', 'camera close · 1 light added', { face: uSceneFace }) + uSceneRow('Add a scene', 'based on the canon', { add: true, muted: true }))}
  ${uInsp('Deck scene 1 · story scene 25', `
    ${uLbl('From the canon')}
    ${layerRow('Blocking', 'the canon\'s scene · follows')}${layerRow('PLF', 'follows')}${layerRow('Cameras', '3 of its own', { sel: true })}${layerRow('Keys', '1 overwritten')}${layerRow('Song', 'follows · on the show clock')}
    ${uLbl('Added here')}
    ${layerRow('light · stage wash', 'own keys')}
    ${uLbl('Used by')}
    ${layerRow('Feilchen live', 'row 1 · bar 1')}
    ${uLbl('The same scene in')}
    <div style="display:flex;gap:.4rem"><span class="kc">Scene</span><span class="kc">Show</span></div>`)}
  ${uTimeline({ ruler: 'Beats' })}
  <div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">
  ${uRuler(650)}${uScenesLane()}
  ${uLane(694, 22, 'Rows · Feilchen live', { muted: true, eye: false })}
  ${[[0, 16, 'row 1 · this scene · wide'], [16, 32, 'row 2 · deck scene 2 · close'], [32, 48, 'row 3 · scene 26']].map(([a, b, n], i) => `<div class="abs" style="left:${UX + a * UK}px;top:696px;width:${(b - a) * UK - 3}px;height:18px;box-sizing:border-box;border:1px dashed var(--sig-clock);border-radius:.35rem;font-size:var(--editor-label);line-height:16px;padding:0 .4rem;opacity:${i === 0 ? 1 : .6};white-space:nowrap;overflow:hidden">${n}</div>`).join('')}
  <span class="abs muted" style="left:${UX + 49 * UK}px;top:698px;font-size:var(--editor-label)">on the show's bars · read only</span>
  ${uCanonShots(720, 30)}
  ${uLane(756, 22, 'Keys · show 1', { fold: true, eye: false, line: false })}
  ${uLane(778, 24, 'camera wide', { d: 1.1 })}${uKeys(790, [0, 6.4, 19.9, 23.2, 27.6, 31.4], {})}${uKey(23.2, 790, { fill: true })}
  ${uLane(802, 24, 'PLF', { d: 1.1 })}${uKeys(814, [2.5, 11, 17, 19.9, 25.1, 31.4], {})}
  ${uLane(826, 24, 'light · stage wash', { d: 1.1 })}${uKeys(838, [0, 8, 16], { c: 'var(--sig-clock)', fill: true })}
  ${uSongLane()}
  ${uHead(4.2, 652, 900)}</div>
  ${uStatus('Chapter 3 · scene 25 · Show · deck scene 1 · draft saved')}
  ${mk(1, 0, 258)}${mk(2, 640, 300)}${mk(3, 1022, 112)}${mk(4, 1022, 372)}${mk(5, 0, 700)}${mk(6, 1262, 420)}`));

const uChg = (kind, what, effect, acts, o = {}) => `<div class="lrow" style="min-height:3.5rem;padding:.25rem .6rem;gap:.8rem;border-radius:var(--editor-radius);align-items:center;${o.pick ? 'background:var(--tool-selected);' : ''}${o.dim ? 'opacity:.6;' : ''}"><span class="label" style="flex:none;width:4.6rem">${kind}</span><span style="flex:1;min-width:0"><span style="display:block">${what}</span><span class="muted" style="font-size:var(--editor-label)">${effect}</span></span><span style="flex:none;display:flex;gap:.35rem">${acts.map(([n, on]) => `<span class="kc" style="${on ? 'border-color:var(--tool-text);' : ''}">${n}</span>`).join('')}</span></div>`;
add('U', 'U8', 'The review: what a storyfront takes of the canon\'s changes', 'your words of 2026-12-02: "if a canon advances, the storyfront scenes does get a asked which of the changes it wants to update automatically. or none at all." · "Setting per kind" · "Holds, with a mark" · "Stays, with the mark" · "publish agreed" (published stays published until the next publish) · agreed as recommended: five kinds; a mark is cleared by "take the canon\'s" or "keep mine"; the canon advances change by change · U2 (the panel "from the canon") · ticket #1102',
  ['opened from "Review" in a storyfront: here the first webtoon scene of story scene 25, the canon six changes ahead',
   'the setting per kind stands at the top and can be changed here: take automatically, ask me, never. "It follows" is the default',
   'a change of a kind set to "ask me" waits with two answers. Under an overwritten key the answers are the mark\'s: "take the canon\'s" or "keep mine" – either clears the mark',
   'a kind set to "never" is listed, not taken; "take once" brings one change over without changing the setting',
   'what was taken automatically is listed too, so nothing arrives unseen; each line can be undone',
   'the picked change is shown before and after – here the canon\'s curve against yours',
   'the readers keep the published webtoon until you publish again; taking a change touches the draft only',
   'made up for the picture: the six changes and their values. Open: does the review list one storyfront scene at a time, or all scenes of a storyfront at once'],
  () => uFrame(`
  ${uBar()}
  <div class="abs" style="left:0;top:50px;width:1600px;height:901px;backdrop-filter:blur(6px)"></div>
  <div class="fp" style="left:150px;top:86px;width:1300px;height:540px;z-index:20">${dkHead('sliders', { name: 'Webtoon 1 of 2 · the canon\'s changes · story scene 25' })}<div class="bd" style="font-size:var(--editor-small)">
    <div class="label" style="margin:.2rem 0 .4rem">When the canon changes, this storyfront</div>
    <div style="display:flex;gap:1.2rem;flex-wrap:wrap;margin-bottom:.9rem">${[['pieces', 'takes it'], ['keys', 'asks me'], ['cameras', 'never'], ['script', 'takes it'], ['timing', 'takes it']].map(([k, v]) => `<div style="display:flex;align-items:center;gap:.5rem"><span>${k}</span><div class="fld sel" style="width:7.5rem">${v}</div></div>`).join('')}</div>
    <div style="display:flex;gap:1.4rem">
    <div style="flex:1;min-width:0">
      <div class="label" style="margin:.2rem 0 .3rem">Waiting for you · 2</div>
      ${uChg('keys', 'camera wide · distance at 0:23.2 – 6.10 m → 5.40 m', 'under your overwritten key (5.30 m): yours holds, with a mark', [['take the canon\'s'], ['keep mine', 1]], { pick: true })}
      ${uChg('keys', 'PLF · place: the key at 0:25.1 moved to 0:26.0', 'you use this key as it is', [['take'], ['leave']])}
      <div class="label" style="margin:.9rem 0 .3rem">Not taken · 1</div>
      ${uChg('cameras', 'camera wide · 35 mm → 28 mm', 'cameras are set to "never"; your camera close is untouched', [['take once']], { dim: true })}
      <div class="label" style="margin:.9rem 0 .3rem">Taken automatically · 3</div>
      ${uChg('pieces', 'still 25-4 · a new take, t3', 'slice s3 is made from it: marked to make again', [['undo']], { dim: true })}
      ${uChg('script', 'shot 25-3 · the line changed', 'no slice of this scene uses it', [['undo']], { dim: true })}
      ${uChg('timing', 'tempo 120 → 112 bpm', 'your slice lengths hold in beats: the scene is 5.6 s longer', [['undo']], { dim: true })}
      <div style="display:flex;gap:.5rem;margin-top:1rem;align-items:center"><span class="kc">take all waiting</span><span class="kc">leave all waiting</span><span style="flex:1"></span><span class="muted" style="font-size:var(--editor-label)">the canon advances change by change; a publish is its named point</span></div>
    </div>
    <div style="flex:none;width:400px">
      <div class="label" style="margin:.2rem 0 .3rem">The picked change</div>
      <div style="position:relative;height:230px;border:1px solid var(--tool-line);border-radius:var(--editor-radius);overflow:hidden"><svg viewBox="0 0 400 230" style="position:absolute;inset:0;width:100%;height:100%"><path d="M20 170 C90 170, 110 60, 180 60 S 300 190, 380 190" fill="none" stroke="var(--sig-control)" stroke-width="1.2" stroke-dasharray="4 4" opacity=".45"/><path d="M20 170 C90 170, 110 92, 180 92 S 300 190, 380 190" fill="none" stroke="var(--sig-control)" stroke-width="1.4" stroke-dasharray="4 4"/><path d="M20 170 C90 170, 110 100, 180 100 S 300 190, 380 190" fill="none" stroke="var(--sig-control)" stroke-width="2.2"/><rect x="175" y="95" width="10" height="10" transform="rotate(45 180 100)" fill="var(--tool-text)" stroke="var(--tool-text)"/><circle cx="180" cy="82" r="3.5" fill="var(--tool-warn)"/></svg>
        <span class="abs muted" style="left:262px;top:44px;font-size:var(--editor-label)">the canon before · 6.10 m</span><span class="abs" style="left:262px;top:76px;font-size:var(--editor-label)">the canon now · 5.40 m</span><span class="abs" style="left:262px;top:104px;font-size:var(--editor-label)">yours · 5.30 m</span></div>
      <div class="muted" style="margin-top:.6rem;line-height:1.45">"Keep mine" leaves your key and clears the mark. "Take the canon's" removes your overwrite; the key follows the canon again.</div>
      <div class="label" style="margin:1.1rem 0 .3rem">Published</div>
      <div style="line-height:1.45">Readers see the webtoon as published on 2026-11-28. Nothing here reaches them until you publish again.</div>
    </div></div></div></div>
  ${uStatus('Chapter 3 · scene 25 · Webtoon · scene 1 of 2 · the canon is 6 changes ahead')}
  ${mk(1, 126, 92)}${mk(2, 126, 150)}${mk(3, 126, 240)}${mk(4, 126, 380)}${mk(5, 126, 470)}${mk(6, 1004, 200)}${mk(7, 1012, 496)}`));

/* U9: the owner's thought of 2026-12-02 as a schema, for him to check the agent's reading ("Yes, draw it"):
   a story scene holds representations in any medium, canon is a mark, each storyfront picks who represents the story scene. */
const uPill = (t, c) => `<span style="display:inline-block;margin:.3rem .3rem 0 0;padding:0 .5rem;height:1.15rem;line-height:1.1rem;border:1px solid ${c || 'var(--tool-line)'};border-radius:999px;font-size:var(--editor-label);${c ? `color:${c};` : 'color:var(--tool-muted);'}white-space:nowrap">${t}</span>`;
const uCanon = uPill('★ canon', 'var(--tool-warn)'), uPickW = uPill('webtoon', 'var(--sig-picture)'), uPickS = uPill('show', 'var(--sig-clock)');
const uRep = (x, y, kind, name, pills, o = {}) => uBox(x, y, 200, 76, kind, name, { ...o, body: `<div>${pills}</div>` });
const uStep = (x, y, kind, name, pills = '') => uBox(x, y, 180, 62, kind, name, { body: `<div>${pills}</div>` });
add('U', 'U9', 'Schema: a story scene holds representations – canon is a mark, a storyfront picks', 'your words of 2026-12-02: "each of the canoicals can also be a perfectly valid storyfront" · "even a text on screen can be absolute valid for a tiny showcase or demo" · "how about a scene can also exists as the canon, wouldnt this make it even easier? so we got just a switcher of which role we use as storyfront (who is representing this story scene. A Creative can start in any media, and we can fill the gap if we need any other on demand." · "a video sequence from any of the other canonical media which as I realize now is every possible role of story scene" · thought aloud, not decided – this is the agent\'s reading for your check',
  ['a story scene holds representations in any medium: a script, a song, a sketch, a still, a rendered video, and scenes – a blocking, a deck scene, webtoon scenes, an experience scene. One list; none has to exist before another',
   'canon is a mark on what the others start from. It can sit on a scene – here on the script and on the blocking. Whether it may sit on more than one is the agent\'s guess',
   '"based on" runs from any representation to any other (dashed, pointing at the base): take, overwrite, add – the rules of today, no longer only from the canon',
   'each storyfront has a pick: who represents this story scene there. A list (your "n many"). The show picks the script – text on screen – and a deck scene; nothing was made for it that did not exist',
   'a gap is filled on demand: the experience has no pick yet. Your words: an experience scene is a plain scene that becomes one when an experience item is placed in it – a target, a surface or a geo location marker. So the blocking itself could be picked once it holds one',
   'start anywhere: three ways the same story scene can begin. The mark goes on what was there first, or where you put it',
   'what this replaces: the canon box and the storyfront boxes of U3 and U4 as two layers; pieces, scenes and entries as three things. U3–U8 are not redrawn'],
  () => uFrame(`
  <div class="abs label" style="left:30px;top:22px">One story scene · its representations</div>
  <div class="abs label" style="left:990px;top:22px">The storyfronts · who represents it</div>
  ${uNote(1200, 22, 370, 'a schema, not a screen', { right: true })}
  ${uBox(30, 52, 900, 424, 'Story scene 25 <span style="opacity:.6;text-transform:none;letter-spacing:0">· representations in any medium, in any order</span>', 'Winterliches Bergdorf', { c: 'var(--sig-scene)', pick: true })}
  ${uRep(50, 112, 'Script <span style="opacity:.6;text-transform:none;letter-spacing:0">· text</span>', 'PLF steigt aus. Es war bitterkalt.', uCanon + uPickS)}
  ${uRep(262, 112, 'Song <span style="opacity:.6;text-transform:none;letter-spacing:0">· sound</span>', 'demo · phone recording', '')}
  ${uRep(474, 112, 'Sketch <span style="opacity:.6;text-transform:none;letter-spacing:0">· picture</span>', 'take t1 · hand camera', '')}
  ${uRep(686, 112, 'Still <span style="opacity:.6;text-transform:none;letter-spacing:0">· picture</span>', 'noir still · take t3', '')}
  ${uRep(50, 250, 'Blocking <span style="opacity:.6;text-transform:none;letter-spacing:0">· a scene</span>', 'figures, place, cameras', uCanon, { c: 'var(--sig-scene)' })}
  ${uRep(262, 250, 'Deck scene <span style="opacity:.6;text-transform:none;letter-spacing:0">· a scene</span>', 'cameras wide · close · track', uPickS, { c: 'var(--sig-scene)' })}
  ${uRep(474, 250, 'Webtoon scene 1 <span style="opacity:.6;text-transform:none;letter-spacing:0">· a scene</span>', '3 slices · camera close', uPickW, { c: 'var(--sig-scene)' })}
  ${uRep(686, 250, 'Webtoon scene 2 <span style="opacity:.6;text-transform:none;letter-spacing:0">· a scene</span>', '3 slices', uPickW, { c: 'var(--sig-scene)' })}
  <div class="abs muted" style="left:686px;top:388px;width:200px;height:62px;box-sizing:border-box;border:1px dashed var(--tool-line);border-radius:.5rem;padding:.3rem .6rem;font-size:var(--editor-label);line-height:1.4"><span class="label">Experience scene · not made</span><br>a gap: a scene + a target, a surface or a geo marker</div>
  ${uArrows([['M686 150 H678', 1], ['M150 250 V192', 1], ['M262 288 H254', 1], ['M574 326 C574 366, 150 366, 150 330', 1], ['M686 288 H678', 1]])}
  ${uNote(560, 194, 160, 'made from the sketch')}${uNote(160, 210, 200, 'made from the script')}${uNote(300, 372, 300, 'based on the blocking: takes · overwrites · adds')}
  ${uRep(474, 396, 'Video <span style="opacity:.6;text-transform:none;letter-spacing:0">· rendered</span>', 'previs render · by a generator', '')}
  ${uNote(50, 400, 400, '★ canon = what the others start from. A mark, not a kind of thing: it can sit on a scene. Dashed arrow = based on, pointing at the base.')}
  ${uBox(990, 112, 580, 76, 'Webtoon <span style="opacity:.6;text-transform:none;letter-spacing:0">· the chapter, reading order</span>', 'picks', { c: 'var(--sig-picture)', body: `<div>${uPill('Webtoon scene 1', 'var(--tool-text)')}${uPill('Webtoon scene 2', 'var(--tool-text)')}</div>` })}
  ${uBox(990, 200, 580, 76, 'Show <span style="opacity:.6;text-transform:none;letter-spacing:0">· Feilchen live, rows on the show clock</span>', 'picks', { c: 'var(--sig-clock)', body: `<div>${uPill('Script · as text on screen', 'var(--tool-text)')}${uPill('Deck scene', 'var(--tool-text)')}</div>` })}
  ${uBox(990, 288, 580, 76, 'Experience <span style="opacity:.6;text-transform:none;letter-spacing:0">· Winterdorf walk, a found target</span>', 'picks', { c: 'var(--sig-scene)', body: `<div>${uPill('nothing yet · fill the gap')}</div>` })}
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
  ${mk(1, 6, 48)}${mk(2, 26, 244)}${mk(3, 536, 366)}${mk(4, 966, 196)}${mk(5, 662, 384)}${mk(6, 6, 502)}
  ${qcard(1120, 520, 'when the canon mark moves to another representation: what happens to what was based on the old one', ['nothing moves – "based on" stays where it is; the mark only says what new work starts from and whose changes are reviewed first (recommended)', 'everything is re-based on the new canon', 'the mark cannot move once something is based on it'], 'Is this your thought? Also open: a storyfront\'s pick is drawn as a list; the mark is drawn on two representations at once. If the reading is right, #1081 (the one model on paper) is written this way and U3–U8 are redrawn. Thought aloud, not decided; nothing is built.', '27rem')}`));
