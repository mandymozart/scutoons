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
  ${uLane(822, 46, 'distance', { d: 2.2, muted: true, eye: false })}
  ${uCurve([[19.9, .2], [23.2, .78], [27.6, .55], [31.4, .12]], 824, 866, 'var(--sig-control)', { pick: 1, handles: 1 })}
  ${uLane(868, 30, 'Song · canon', { muted: true, line: false })}<div class="abs" style="left:${UX}px;top:872px;width:${56.9 * UK}px;height:24px;border:1px solid var(--tool-line);border-radius:.35rem;overflow:hidden;opacity:.6">${wave(190, 'var(--sig-audio)')}</div>
  ${uHead(24.6, 652, 900)}</div>
  ${uStatus('Chapter 3 · canon draft saved')}
  <div class="abs" style="left:800px;top:736px;width:200px;z-index:35;border:1px solid var(--tool-line);border-radius:.6rem;background:var(--tool-ground);padding:.25rem;font-size:var(--editor-small)"><div class="lrow sel" style="min-height:1.7rem;padding:0 .55rem;display:flex;align-items:center;background:var(--tool-selected);border-radius:.4rem"><span style="flex:1">Go inside</span><span class="muted mono" style="font-size:var(--editor-label)">Enter</span></div><div class="lrow" style="min-height:1.7rem;padding:0 .55rem;display:flex;align-items:center"><span style="flex:1">Go outside</span><span class="muted mono" style="font-size:var(--editor-label)">Exit</span></div></div>
  ${mk(1, 1142, 14)}${mk(2, 640, 300)}${mk(3, 0, 700)}${mk(4, 0, 778)}${mk(5, 1262, 180)}${mk(6, 0, 872)}${mk(7, 1008, 740)}`));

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
  ${uBox(648, 318, 194, 102, 'Experience', '1…n XR scenes', { c: 'var(--sig-scene)' })}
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
  ${uBox(500, 274, 246, 50, 'Experience part', '1…n XR scenes', { c: 'var(--sig-scene)' })}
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
