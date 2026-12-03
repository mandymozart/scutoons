/* lap 3 draft – ST · the strip: one renderer for sections, the stage stays the host (THE-STRIP.md; the owner's prompt
   2026-11-30 "a film strip can go both ways … a timeline … events we place fire related content"). Loaded after
   screens-3.js: reuses its S25 sections, secTile, schem, laneHead, clip and wave helpers. Direction, lengths and the
   manifest in these pictures are made up to show the model; the cells are the same sections as in S. */
Object.assign(SECTIONS, { ST: 'ST · The strip – one renderer for sections (THE-STRIP.md)' });

const ST_WS = ['Toon', 'Chapter', 'Flow', 'Scenes', 'Catalog', 'Map'];
const ST_ITEMS = [['book', 'Cat Pope'], ['layout', 'Chapter 3']];
const stV = ([id, asp, w, state, len], k) => { const ww = 150, hh = Math.round(300 / w * ww); return `<div style="position:relative;width:${ww}px;height:${hh}px;border:1px solid var(--tool-line);border-radius:var(--editor-radius);overflow:hidden;background:${state === 'blocked' ? '#fff' : 'var(--tool-ground)'};${k === 1 ? 'outline:2px solid var(--tool-text);outline-offset:1px;' : ''}">${secFace(state, ww, hh, k)}<span class="abs small" style="left:.4rem;bottom:.25rem;text-shadow:var(--tool-halo)">${id.replace('sb-', '')}</span></div>`; };

/* ── ST1: the same strip, two directions ── */
add('ST', 'ST1', 'One strip, two directions', 'code: strip-canvas.svelte (the chapter\'s slices, vertical) · the storyboard\'s filmstrip (horizontal); StoryboardGroup.renderer.type vertical|horizontal + endless (types.ts) already says a run of sections has a direction',
  ['one strip component renders a run of sections; direction is a property of the view (and the group\'s renderer), never of the workspace',
   'vertical = reading order (the webtoon); horizontal = playing order (the filmstrip, the animatic, the timeline)',
   'the same section picked in both; the cell draws its furthest state (S1) – the strip knows nothing about states',
   'the stage is still the host: the strip is a view inside a cell, with the picked section\'s tools on the stage toolbar'],
  () => `${cbar({ chevron: true, wsOn: 'Chapter', ws: ST_WS, items: ST_ITEMS, front: 1 })}
  ${fp(14, 60, 240, 500, [['Tree', 1], ['Shots', 0]], [tr(0, 'book', 'Chapter 3 · Das Kloster', { fold: true }), tr(1, '', '25 &nbsp;EXT. WINTERLICHES BERGDORF', { fold: false, meta: '7' }), ...S25.slice(0, 3).map(([id]) => tr(2, '', id, { sel: id === 'sb-25-2' })), tr(0, '', '26 &nbsp;EXT. HINTER DER WEGKREUZUNG', { fold: true, meta: '3' }), tr(0, '', '27 &nbsp;EXT. WALDPFAD – TAG', { fold: true, meta: '5' })].join(''))}
  <div class="abs" style="left:280px;top:60px;width:660px;bottom:44px;border-left:1px solid var(--tool-line);overflow:hidden">
    ${cellName(16, 8, 'Strip · reading')}
    <div class="abs" style="left:500px;top:8px">${toolbar([tgroup(['pointer', 'film'], 0), tgroup(['rows', 'cols'], 0)])}</div>
    <div class="abs" style="left:60px;top:52px;display:flex;flex-direction:column;gap:10px">${S25.slice(0, 4).map((s, k) => stV(s, k + 1)).join('')}</div>
    <div class="abs" style="left:240px;top:52px;display:flex;flex-direction:column;gap:10px;opacity:.35">${S25.slice(4, 6).map((s, k) => stV(s, k)).join('')}</div></div>
  <div class="abs" style="left:954px;top:60px;width:472px;bottom:44px;border-left:1px solid var(--tool-line);overflow:hidden">
    ${cellName(16, 8, 'Strip · playing')}
    <div class="abs" style="left:24px;top:52px;display:flex;gap:8px;align-items:flex-start">${S25.slice(0, 5).map((s, k) => secTile(s, k + 1, { h: 150, noPick: k !== 1 })).join('')}</div>
    <div class="abs" style="left:24px;top:270px;display:flex;gap:8px;align-items:flex-start;opacity:.35">${S25.slice(0, 5).map((s, k) => secTile(s, k, { h: 150, noPick: true })).join('')}</div></div>
  <div class="abs label" style="left:280px;top:810px">group 25 · renderer: vertical</div>
  <div class="abs label" style="left:954px;top:810px">the same group · view: horizontal</div>
  ${mk(1, 620, 80)}${mk(2, 930, 80)}${mk(3, 380, 300)}${mk(4, 970, 420)}
  ${cstatus('No messages yet', '0 errors <span class="warn">62 warnings</span>')}`);

/* ── ST2: lengths turn the horizontal strip into a timeline ── */
const stTL = (secs, k0 = 0) => { let t = 0; return secs.map(([id, asp, w, st, len]) => { const d = parseFloat(len), r = [id, st, t, t + d]; t += d; return r; }).map(([id, st, a, b], k) =>
  clip(0, a, b, `${st === 'blocked' ? `<span style="position:absolute;inset:0;background:#fff;opacity:.9"></span><span style="position:absolute;left:0;top:0;width:52px;height:100%;overflow:hidden">${schem(52, 44, k ? 40 : 0)}</span>` : st === 'sketched' ? '<span style="position:absolute;inset:0;background:repeating-linear-gradient(135deg,transparent 0 7px,color-mix(in srgb,var(--tool-text) 7%,transparent) 7px 8px)"></span>' : st === 'made' ? '<span style="position:absolute;inset:0;background:linear-gradient(160deg,color-mix(in srgb,var(--sig-picture) 34%,var(--tool-ground)),color-mix(in srgb,var(--sig-scene) 22%,var(--tool-ground)))"></span>' : ''}${clipName(id.replace('sb-', ''), st === 'blocked' ? '#111' : undefined).replace('text-shadow:var(--tool-halo);', st === 'blocked' ? '' : 'text-shadow:var(--tool-halo);')}`, { pick: k === 1, h: 44 })).join(''); };

add('ST', 'ST2', 'A section with a length is a clip: the same strip, measured', 'code: the storyboard\'s own timeline (storyboard-timeline.svelte, one Clips lane) · every section cell already knows a length where a medium gives it one (shot length, take length, reading-time estimate)',
  ['time is a property of the cell, not of the strip: a horizontal strip that knows lengths draws cells by length – that is a timeline',
   'lanes are parallel strips locked to one scroll origin: sections · sound · events, each a strip filtered by kind',
   'the timeline\'s own tools (split · trim · lane pick) join the stage toolbar as tools of the staged view',
   'the same lane cells serve the animatic: play the strip, the sections run with their lengths'],
  () => `${cbar({ chevron: true, wsOn: 'Chapter', ws: ST_WS, items: ST_ITEMS, front: 1 })}
  <div class="abs" style="left:280px;top:60px;right:14px;height:270px;border-left:1px solid var(--tool-line)">
    ${cellName(16, 8, 'Strip · playing order')}
    <div class="abs" style="left:24px;top:56px;display:flex;gap:8px">${S25.slice(0, 5).map((s, k) => secTile(s, k, { h: 130, noPick: k !== 1 })).join('')}</div>
    <div class="abs label" style="left:24px;top:236px">cells in order · no lengths</div></div>
  <div class="abs" style="left:660px;top:300px">${ics('d', 1.4)}</div>
  <div class="abs" style="left:280px;top:340px;right:14px;bottom:44px;border-left:1px solid var(--tool-line);position:absolute">
    ${cellName(16, 8, 'The same strip · measured')}
    <div class="abs" style="left:150px;top:44px;width:560px;height:18px;border-bottom:1px solid var(--tool-line)">${[0, 10, 20, 30, 40, 50].map(s => `<span class="abs muted mono" style="left:${s * 11.4}px;top:1px;font-size:var(--editor-label)">${s} s</span>`).join('')}</div>
    <span class="abs label" style="left:16px;top:82px">sections</span>
    <div class="abs" style="left:150px;top:70px;position:relative;height:46px;width:700px">${(() => { const k2 = 11.4; let t = 0; return S25.slice(0, 5).map(([id, asp, w, st, len]) => { const d = parseFloat(len), r = [id, st, t, t + d, len]; t += d; return r; }).map(([id, st, a, b, len], k) => `<div class="abs" style="left:${a * k2}px;top:0;width:${(b - a) * k2 - 2}px;height:44px;border:1px solid ${k === 1 ? 'var(--tool-text)' : 'var(--tool-line)'};border-radius:.35rem;overflow:hidden">${st === 'blocked' ? `<span style="position:absolute;inset:0;background:#fff;opacity:.9"></span>` : st === 'sketched' ? '<span style="position:absolute;inset:0;background:repeating-linear-gradient(135deg,transparent 0 7px,color-mix(in srgb,var(--tool-text) 7%,transparent) 7px 8px)"></span>' : st === 'made' ? '<span style="position:absolute;inset:0;background:linear-gradient(160deg,color-mix(in srgb,var(--sig-picture) 34%,var(--tool-ground)),color-mix(in srgb,var(--sig-scene) 22%,var(--tool-ground)))"></span>' : ''}${clipName(id.replace('sb-', '') + ' · ' + len, st === 'blocked' ? '#111' : undefined).replace('text-shadow:var(--tool-halo);', st === 'blocked' ? '' : 'text-shadow:var(--tool-halo);')}</div>`).join(''); })()}</div>
    <span class="abs label" style="left:16px;top:152px">sound</span>
    <div class="abs" style="left:150px;top:144px;width:700px;position:relative;height:30px"><div class="abs" style="left:0;top:4px;width:${19.9 * 11.4}px;height:22px;border:1px solid var(--tool-line);border-radius:.3rem;overflow:hidden">${clipName('bells')}${wave(80, 'var(--sig-audio)')}</div><div class="abs" style="left:${45.2 * 11.4}px;top:4px;width:${13.7 * 11.4}px;height:22px;border:1px solid var(--tool-line);border-radius:.3rem;overflow:hidden">${clipName('wind')}${wave(50, 'var(--sig-audio)')}</div></div>
    <span class="abs label" style="left:16px;top:194px">events</span>
    <div class="abs" style="left:150px;top:190px;width:700px;position:relative;height:26px">${[[19.9, 'Station reached'], [45.2, 'door opens']].map(([s, n]) => `<span class="abs" style="left:${s * 11.4 - 5}px;top:8px;width:10px;height:10px;transform:rotate(45deg);background:var(--sig-event)"></span><span class="abs small" style="left:${s * 11.4 + 12}px;top:4px;white-space:nowrap">${n}</span>`).join('')}</div>
    <span class="abs" style="left:${150 + 24.6 * 11.4}px;top:44px;bottom:8px;width:1.5px;background:var(--tool-text)"></span>
    <div class="abs label" style="left:150px;top:262px">cells by length · three lanes, one scroll origin</div></div>
  ${mk(1, 690, 74)}${mk(2, 690, 354)}${mk(3, 660, 300)}${mk(4, 950, 540)}
  ${cstatus('No messages yet', '0 errors <span class="warn">62 warnings</span>')}`);

/* ── ST3: the rendered film keeps its events ── */
add('ST', 'ST3', 'The film keeps its events', 'code: VNSliceEvent on slices (content.ts), SbEvent on shots/groups (types.ts), slice items already run VN events on tap · spores wake things by events (spore_network.rs) · STORY-TO-FINISHED §9',
  ['export/render emits the pictures <i>and an event manifest</i>: a time-coded list of the sections\' events beside the film',
   'the manifest is a document – kept, editable, versioned like a subtitle track; fix an event after render without re-rendering',
   'whoever plays the film (reader, deck, a show) fires the manifest at its times: sound, flashes, outlets, votes, related content',
   'section start/end are implicit events; a played film is literally a weave of timed events – the Levels map could show it as one'],
  () => `${cbar({ chevron: true, wsOn: 'Chapter', ws: ST_WS, items: ST_ITEMS, front: 1 })}
  <div class="abs" style="left:280px;top:60px;width:660px;bottom:44px;border-left:1px solid var(--tool-line)">
    ${cellName(16, 8, 'Player · catpope c3 film (rendered)')}
    <div class="abs" style="left:60px;top:52px;width:520px;height:293px;border:1px solid var(--tool-line);background:linear-gradient(160deg,color-mix(in srgb,var(--sig-picture) 30%,var(--tool-ground)),color-mix(in srgb,var(--sig-scene) 20%,var(--tool-ground)))">
      <span class="abs" style="left:50%;top:50%;transform:translate(-50%,-50%)">${qi('play', { style: 'width:3rem;height:3rem;--kit-icon-in:2rem' })}</span>
      <span class="abs mono" style="left:.6rem;bottom:.4rem">0:24.6 / 1:24.2</span>
      <span class="abs" style="left:0;bottom:0;height:3px;width:${24.6 / 84.2 * 100}%;background:var(--tool-text)"></span></div>
    <div class="abs" style="left:60px;top:370px;width:520px;position:relative;height:44px">${[[19.9, 's1c1-bells', 0], [24.6, 'vote: which path', 1], [45.2, 'flash: door', 0], [56.9, 'outlet: monastery', 0]].map(([s, n, r]) => `<span class="abs" style="left:${s / 84.2 * 100}%;top:${8 + r * 18}px;width:9px;height:9px;transform:rotate(45deg);background:var(--sig-event)"></span><span class="abs muted small" style="left:calc(${s / 84.2 * 100}% + 14px);top:${4 + r * 18}px;white-space:nowrap">${n}</span>`).join('')}
      <span class="abs" style="left:${24.6 / 84.2 * 100}%;top:0;bottom:0;width:1.5px;background:var(--tool-text)"></span></div>
    <div class="abs label" style="left:60px;top:440px">now firing · vote: which path (sb-25-2, its placed event)</div>
    <div class="abs" style="left:60px;top:470px;width:520px;display:flex;gap:10px">${['a vote opens on the reader\'s page', 'the deck wakes the branch spore', 'sound: door knock .4 s'].map(t => `<div style="flex:1;border:1px dashed var(--tool-line);border-radius:var(--editor-radius);padding:.5rem .6rem" class="small">${t}</div>`).join('')}</div></div>
  ${fp(968, 60, 458, 500, [['Manifest · film.events', 1], ['Log', 0]], `<div class="label" style="margin:.2rem 0 .4rem">a document beside the film · editable</div>
    ${[['0:00.0', 'section start · sb-25-1', 'implicit'], ['0:00.0', 'sound · s1c1-bells.320.mp3', 'from the section'], ['0:19.9', 'event · Station reached', 'from the section'], ['0:24.6', 'vote · which path', 'from sb-25-2'], ['0:45.2', 'flash · door', 'from sb-25-6'], ['0:56.9', 'outlet · monastery', 'from the section'], ['1:24.2', 'section end · credits', 'implicit']].map(([t, n, src], k) => `<div class="lrow" style="min-height:1.9rem;padding:0 .3rem;border-radius:var(--editor-radius);${k === 3 ? 'background:var(--tool-selected)' : ''}"><span class="mono muted" style="width:4.2rem;flex:none">${t}</span><span style="flex:1">${n}</span><span class="muted small">${src}</span></div>`).join('')}
    <div class="muted small" style="margin-top:.6rem">fires while the film plays – the same events the deck fires when a spore wakes a clip</div>`)}
  ${mk(1, 560, 80)}${mk(2, 700, 390)}${mk(3, 1380, 80)}${mk(4, 700, 480)}
  ${qcard(480, 640, 'the manifest: a document or a by-product?', ['a document beside the film (recommended): kept, versioned, fixable after render – "fire related content" wants editing', 'computed at play from the sections: nothing to keep, but a render is only as good as the sections still are'], 'Events and times are made up for the picture; the mechanism is today\'s VN events plus a playhead.', '30rem')}
  ${cstatus('Playing · catpope c3 film', '0 errors <span class="warn">62 warnings</span>')}`);

/* ── ST4: where the work lands ── */
add('ST', 'ST4', 'What merges, what stays', 'a sheet over today\'s code – the question card from THE-STRIP.md',
  ['<b>one strip component</b>: strip-canvas (vertical) and the storyboard\'s filmstrip (horizontal) become one view staged on the stage – direction a view/group property',
   '<b>one cell component</b>: a section draws its furthest state; the strip serves script, storyboard (Blocked lens), animatic and film without knowing states',
   '<b>length on the medium</b>: a section in a film carries in/out; a section in a webtoon carries none (reading-time estimate) – the medium is an order, not a copy (§7)',
   '<b>the stage is untouched</b>: cells, staged/panel/folded, stage toolbar – the strip is a guest; timeline tools are view tools, not workspace tools',
   '<b>events stay on the section</b>: VNSliceEvent / SbEvent as today; the manifest collects them per rendered film'],
  () => `${cbar({ chevron: true, wsOn: 'Chapter', ws: ST_WS, items: ST_ITEMS, front: 1 })}
  ${sheetHead('What merges, what stays', 'the same section everywhere; the renderers merge into one strip staged as a view – the stage, the documents and the deck\'s firing keep their jobs')}
  ${colAt(40, 120, 420, 'merges into one', [tr(0, 'film', 'strip-canvas · vertical').replace('lrow', 'lrow'), tr(0, 'film', 'storyboard filmstrip · horizontal'), tr(0, 'film', 'storyboard timeline · one Clips lane'), tr(0, 'grid', '→ the strip, staged: direction, length, lanes').replace('muted">→', 'muted">→')].join('') + `<div class="muted small" style="margin-top:.5rem">three renderers of "sections in order" – one component, direction and measure as view properties</div>`)}
  ${colAt(500, 120, 420, 'stays as it is', [tr(0, 'layers', 'the stage: cells · states · toolbar'), tr(0, 'doc', 'the documents: section, storyboard, chapter'), tr(0, 'zap', 'the deck: spores wake clips by events'), tr(0, 'book', 'S1 lenses: the strip draws what the lens asks')].join('') + `<div class="muted small" style="margin-top:.5rem">no new workspace, no status fields, no schema change for direction – renderer.type already carries it</div>`)}
  ${colAt(960, 120, 430, 'the two open questions', `<div style="border:1px solid var(--tool-line);border-radius:var(--editor-radius);padding:.8rem 1rem;margin-bottom:.8rem"><b>1 · where a length lives</b><div class="small" style="margin-top:.3rem">on the section (one truth, shared by its media) – or on the section-in-a-medium: a clip\'s in/out, a slice\'s reading time (recommended; §7 puts order on the medium)</div></div><div style="border:1px solid var(--tool-line);border-radius:var(--editor-radius);padding:.8rem 1rem"><b>2 · the manifest\'s form</b><div class="small" style="margin-top:.3rem">a document beside the film, editable like a subtitle track (recommended) – or computed at play from the sections, nothing to keep</div></div>`)}
  ${mk(1, 60, 176)}${mk(2, 60, 240)}${mk(3, 520, 176)}${mk(4, 520, 240)}${mk(5, 980, 176)}
  ${cstatus('No messages yet', '0 errors <span class="warn">62 warnings</span>')}`);
