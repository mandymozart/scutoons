/* Deck Editor Unification (epic #1069) – U16: where a shot's fields are edited in Story (#1173). Loaded after unification/screens-2.js,
   uses its helpers. The creator's Storyboard is gone (#1110); a shot's fields stay stored in the chapter and Story reads only its camera,
   length and light. The draft puts the fields in the Inspector on a picked shot: no new panel, no new workspace. */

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

add('U', 'U16', 'A shot\'s fields in Story: the Inspector on a picked shot', 'your words of 2026-12-07: "Yes, draft it"; #1110\'s audit: the creator\'s Storyboard is gone, a shot\'s fields stay stored in the chapter and Story reads only camera, length and light; U1 and U14 (the Inspector); LOOKS.md (a shot\'s light); ticket #1173',
  ['the Story panel: a shot picked in the scene\'s Shots, or on the timeline\'s Shots lane. Nothing new here',
   'the Inspector on a picked shot. Camera and length as today. New under them: the action, in the chapter\'s languages',
   'direction: size, angle and move as menus, the view (whose perspective) as pills. They say what the shot intends; what plays is the camera\'s keys',
   'light: as the scene, or the shot\'s own. Direction, soft and rim are what the stage already lights by; source and shadow are words for the prompt',
   'the same Inspector, scrolled on. The prompt, in English: the gen-AI hook. A prompt spore on the shot\'s slot canvas reads it and the canvas opens from here. Your own Claude can write action and prompt as a draft through the MCP',
   'review (ok or change, with a note) and the shot\'s note',
   'a question: the action reads under its shot on the timeline. Wanted, or only in the Inspector?',
   'not shown, the stored values stay as they are: figures (the blocking places them), source and status (the representations say what exists), format and aspect (a webtoon slice\'s size), dialog (the slices\' text boxes), the old free camera (the scene\'s cameras and takes)'],
  () => uFrame(`
  <div class="abs" style="left:250px;top:50px;width:630px;height:520px;overflow:hidden">${blockView()}</div>
  ${uBar()}
  ${cellName(262, 62, 'Through wide, shot 25-2')}
  ${uGoal(0)}
  ${uReps(0, uRepRow('Script', 'text') + uRepRow('Blocking', 'scene', { star: 1 }) + uRepRow('Webtoon scene 1', 'slices')).replace(uFoldRow('Shots &nbsp;5', 1.7, 1), uFoldRow('Shots &nbsp;5', 1.7) + uSecs.map((s, k) => xShotRow(s.id, { pick: k === 1, len: (s.b - s.a).toFixed(1) + ' s' })).join(''))}
  ${tPanel(1240, 58, 346, 506, tInspHead(), `<div class="label" style="margin:.1rem 0 .3rem">Shot 25-2</div>
    ${tRow('Camera', xPair(xMenu('wide'), xVal('11.5 s', { right: true })))}
    ${xLbl('Action', xPills(['de', 'en'], 0))}
    ${xText(X_ACTS[1], 2)}
    ${xLbl('Direction')}
    ${tRow('Size, angle', xPair(xMenu('wide'), xMenu('low')))}
    ${tRow('Move', xMenu('tilt down'))}
    ${tRow('View', xPills(['real', 'belief', 'narration', 'memory'], 0))}
    ${xLbl('Light', xPills(['as the scene', 'its own'], 1))}
    ${tRow('Direction', xPair(xVal('-80°', { right: true }), xVal('30°', { right: true })))}
    ${tRow('Soft, rim', xPair(xVal('0.3', { right: true }), `<div style="flex:1;display:flex;align-items:center">${xTog(true)}</div>`))}
    ${tRow('Source', xPair(xMenu('sun'), xMenu('long shadow')))}`)}
  <div class="abs label" style="left:894px;top:66px;z-index:30;text-shadow:var(--tool-halo)">scrolled on</div>
  ${tPanel(880, 88, 346, 318, tInspHead(), `
    ${xLbl('Prompt', `<span class="kc">${ic('sparkles')}prompt spore</span>`)}
    ${xText('Wide shot from low. A lone figure steps out of a coach at the edge of a snowed-in mountain village. Hard low sun from the left, long shadows.', 4)}
    ${tRow('Canvas', `<span style="display:flex;gap:.4rem;align-items:center"><span class="kc">${ic('node')}Story 25 still</span>${tBtn('Open')}</span>`)}
    ${xLbl('Review', xPills(['ok', 'change'], 1))}
    ${xText('Kutsche weiter links, sonst gut.', 1)}
    ${xLbl('Note')}
    ${xText('Sein Atem ist zu sehen.', 2)}`)}
  ${uTimeline()}<div class="abs" style="left:0;top:0;width:1600px;height:951px;z-index:25">${uRuler(650)}${uScenesLane()}${uLane(694, 52, 'Shots', { eye: false })}${uSecs.map((s, k) => uClip(s, k, 696, 48, k === 1)).join('')}${uLane(752, 28, 'Action', { line: false, eye: false })}${uSecs.map((s, k) => xAct(s, 755, X_ACTS[k], k === 1)).join('')}${uSongLane()}${uHead(24.6, 652, 900)}</div>
  ${uStatus('Chapter 3, scene 25, shot 25-2')}
  ${mk(1, 124, 250)}${mk(2, 1218, 150)}${mk(3, 1218, 262)}${mk(4, 1218, 400)}${mk(5, 858, 150)}${mk(6, 858, 330)}${mk(7, 124, 756)}${mk(8, 1400, 500)}`));
