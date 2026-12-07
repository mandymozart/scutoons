//! A horizontal editing surface. Hosts supply lanes and timed clips and read back the edits.
use crate::base::draw::{DrawList, Rect};
use crate::base::tokens::Tokens;
use crate::editor::controls::fit_sans;
use std::collections::BTreeMap;

mod head;
mod input;
mod cut;
mod keys;
mod media;
mod ruler;
#[cfg(test)]
mod tests;

pub use input::{Event, TrimEdge};
pub use cut::CutEdit;
pub use keys::{CurveEdit, KeyRow, KeyStyle, MarkChoice};
pub use media::{waveform_peaks, Media, MediaLane, VideoFrame, NOT_RENDERED};
pub use ruler::RulerMode;

#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub lane: usize,
    pub label: String,
    pub start: f64,
    pub end: f64,
}

/// A text read along a lane (a story shot's action under its shot): drawn where its span is, never picked,
/// dragged or trimmed – the lane is read only. `bright` marks the one that belongs to the picked clip.
#[derive(Debug, Clone, PartialEq)]
pub struct LaneText {
    pub lane: usize,
    pub label: String,
    pub start: f64,
    pub end: f64,
    pub bright: bool,
}

pub struct Timeline {
    lanes: Vec<String>,
    clips: Vec<Clip>,
    texts: Vec<LaneText>,
    media: Vec<MediaLane>,
    key_rows: BTreeMap<usize, KeyRow>,
    open_keys: Option<usize>,
    graph_open: bool,
    mark_choice: Option<MarkChoice>,
    layer_choice: Option<usize>,
    duration: f64,
    playhead: f64,
    selected: Option<usize>,
    zoom: f64,
    first: f64,
    scroll_y: f32,
    drag: Option<input::Drag>,
    trim_only: bool,
    trim_asset_span: Option<(f64, f64)>,
    ruler: ruler::Ruler,
    head: head::Head,
    cut: cut::Cut,
}

impl Timeline {
    /// Clip bounds are seconds within the span. Existing overlaps are preserved.
    pub fn new(duration: f64, lanes: Vec<String>, mut clips: Vec<Clip>) -> Self {
        let duration = if duration.is_finite() {
            duration.max(0.0)
        } else {
            0.0
        };
        clips.retain(|c| {
            c.lane < lanes.len()
                && c.start.is_finite()
                && c.end.is_finite()
                && c.start >= 0.0
                && c.start < c.end
                && c.end <= duration
        });
        Self {
            lanes,
            clips,
            texts: Vec::new(),
            media: Vec::new(),
            key_rows: BTreeMap::new(),
            open_keys: None,
            graph_open: false,
            mark_choice: None,
            layer_choice: None,
            duration,
            playhead: 0.0,
            selected: None,
            zoom: 1.0,
            first: 0.0,
            scroll_y: 0.0,
            drag: None,
            trim_only: false,
            trim_asset_span: None,
            ruler: ruler::Ruler::default(),
            head: head::Head::default(),
            cut: cut::Cut::default(),
        }
    }

    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }

    /// Keep the viewport and curve controls when the host acknowledges an edit.
    pub fn sync_content(&mut self, duration: f64, lanes: Vec<String>, clips: Vec<Clip>) {
        if self.dragging() {
            return;
        }
        let next = Self::new(duration, lanes, clips);
        if self.lanes != next.lanes {
            self.clear_key_rows();
        }
        self.selected = self.selected.and_then(|index| self.clips.get(index))
            .and_then(|old| next.clips.iter().position(|clip| clip.lane == old.lane && clip.label == old.label));
        self.lanes = next.lanes;
        self.texts.retain(|text| text.lane < self.lanes.len());
        self.clips = next.clips;
        self.duration = next.duration;
        self.set_playhead(self.playhead);
        self.first = self.first.min(self.duration - self.duration / self.zoom);
    }

    /// The read-only texts along the lanes (`LaneText`); one on a lane the timeline lacks or out of its span is
    /// left out.
    pub fn set_lane_texts(&mut self, mut texts: Vec<LaneText>) {
        texts.retain(|text| {
            text.lane < self.lanes.len() && text.start.is_finite() && text.end.is_finite() && text.start < text.end
        });
        self.texts = texts;
    }

    pub fn lane_texts(&self) -> &[LaneText] {
        &self.texts
    }

    /// where each lane text is drawn, none where it is out of view
    pub fn lane_text_rects(&self, t: &Tokens, area: Rect) -> Vec<Option<Rect>> {
        let l = self.layout(t, area);
        let body = clipped(l.body(l.track.x), Some(area));
        self.texts.iter().map(|text| body.and_then(|body| clipped(l.span_rect(text.lane, text.start, text.end), Some(body)))).collect()
    }

    pub fn clear_key_rows(&mut self) {
        self.key_rows.clear();
        self.open_keys = None;
        self.graph_open = false;
        self.head.clear_curve();
    }

    pub fn clip_rects(&self, t: &Tokens, area: Rect) -> Vec<Option<Rect>> {
        let l = self.layout(t, area);
        let body = clipped(l.body(l.track.x), Some(area));
        self.clips.iter().map(|clip| body.and_then(|body| clipped(l.clip(clip), Some(body)))).collect()
    }

    pub fn ruler_rect(&self, t: &Tokens, area: Rect) -> Rect {
        let l = self.layout(t, area);
        Rect { h: l.ruler_h, ..l.track }
    }

    pub fn visible_span(&self) -> (f64, f64) {
        (self.first, self.duration / self.zoom)
    }

    pub fn key_header_rect(&self, t: &Tokens, area: Rect, lane: usize) -> Option<Rect> {
        self.key_rows.get(&lane)?;
        self.lane_header_rect(t, area, lane)
    }

    pub fn lane_header_rect(&self, t: &Tokens, area: Rect, lane: usize) -> Option<Rect> {
        if lane >= self.lanes.len() {
            return None;
        }
        let l = self.layout(t, area);
        let header = Rect { x: area.x, y: l.lane_y(lane), w: l.track.x - area.x, h: l.row };
        clipped(header, Some(l.body(area.x)))
    }

    /// A source clip whose edges can be trimmed and whose body scrubs.
    pub fn for_trim(duration: f64, lane: String, clip: Clip, view: (f64, f64)) -> Self {
        let mut line = Self::new(duration, vec![lane], vec![clip]);
        line.set_view(view);
        line.trim_only = true;
        line
    }

    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// Update the span of a curve-only timeline when beat or bar length is read at a new tempo.
    pub fn set_curve_duration(&mut self, duration: f64) {
        if self.dragging()
            || !self.clips.is_empty()
            || !self.media.is_empty()
            || !duration.is_finite()
            || duration <= 0.0
            || duration == self.duration
        {
            return;
        }
        let ratio = if self.duration > 0.0 {
            duration / self.duration
        } else {
            1.0
        };
        self.duration = duration;
        self.first *= ratio;
        self.set_playhead(self.playhead * ratio);
    }

    pub fn set_view(&mut self, view: (f64, f64)) {
        let (first, last) = view;
        if first >= 0.0 && last <= self.duration && last > first {
            self.first = first;
            self.zoom = self.duration / (last - first);
        }
    }

    /// Show the source asset's kept span beneath the trim of a use.
    pub fn set_trim_asset_span(&mut self, span: Option<(f64, f64)>) {
        self.trim_asset_span = span.filter(|&(start, end)| {
            self.trim_only && start >= 0.0 && start < end && end <= self.duration
        });
    }

    /// Reflect the host's effective source bounds and playback position.
    pub fn sync_trim(&mut self, (start, end): (f64, f64), playhead: f64) {
        if let Some(clip) = self.clips.first_mut() {
            clip.start = start;
            clip.end = end;
        }
        self.set_playhead(playhead);
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn trim_drag(&self) -> Option<(TrimEdge, f64)> {
        let Some(input::Drag::Clip { index, handle, .. }) = &self.drag else {
            return None;
        };
        let clip = &self.clips[*index];
        match handle {
            input::Handle::Start => Some((TrimEdge::Start, clip.start)),
            input::Handle::End => Some((TrimEdge::End, clip.end)),
            input::Handle::Body => None,
        }
    }

    pub fn add_media_lane(&mut self, lane: MediaLane) {
        self.media.push(lane);
    }

    pub fn set_media_lanes(&mut self, lanes: Vec<MediaLane>) {
        self.media = lanes;
    }

    pub fn media_lanes(&self) -> &[MediaLane] {
        &self.media
    }

    pub fn playhead(&self) -> f64 {
        self.playhead
    }

    pub fn set_playhead(&mut self, time: f64) {
        if time.is_finite() {
            self.playhead = time.clamp(0.0, self.duration);
        }
    }

    pub fn ruler_mode(&self) -> RulerMode {
        self.ruler.mode()
    }

    pub fn set_ruler_mode(&mut self, mode: RulerMode) {
        self.ruler.set_mode(mode);
    }

    pub fn bpm(&self) -> f64 {
        self.ruler.bpm()
    }

    pub fn set_bpm(&mut self, bpm: f64) {
        self.ruler.set_bpm(bpm);
    }

    /// Use the host clock's BPM and beats per bar, or show seconds alone.
    pub fn set_clock_tempo(&mut self, tempo: Option<(f64, u32)>) {
        self.ruler.set_clock_tempo(tempo);
    }

    /// Whose keys the rows show, as pills in the head: the names and the one on. Fewer than two: no pills.
    pub fn set_layers(&mut self, names: Vec<String>, on: usize) {
        self.head.layers = (names, on);
    }

    pub fn take_layer_choice(&mut self) -> Option<usize> {
        self.layer_choice.take()
    }

    /// The host may lock tempo editing while its clock is controlled elsewhere.
    pub fn set_tempo_editable(&mut self, editable: bool) {
        self.ruler.set_editable(editable);
    }

    /// A BPM entered or tapped on a host-clock timeline. The host applies it to its clock.
    pub fn take_tempo_change(&mut self) -> Option<f64> {
        self.ruler.take_change()
    }

    pub fn tap_tempo(&mut self, now_ns: u64) {
        self.ruler.tap_tempo(now_ns);
    }

    fn layout(&self, t: &Tokens, area: Rect) -> Layout {
        let head_h = self.head.height(t, self.graph_open);
        let area = Rect {
            y: area.y + head_h,
            h: (area.h - head_h).max(0.0),
            ..area
        };
        let gutter_rem = if self.key_rows.is_empty() { 8.0 } else { 10.5 };
        let header = t.size.rem(gutter_rem).min(area.w * 0.35);
        let ruler_h = self.ruler.height(t);
        let content_h = self.content_height(t);
        let track_h = (area.h - self.trim_overview_height(t)).max(0.0);
        Layout {
            track: Rect {
                x: area.x + header,
                y: area.y,
                w: (area.w - header).max(0.0),
                h: track_h,
            },
            row: t.size.row,
            ruler_h,
            content_h,
            scroll_y: self
                .scroll_y
                .min((content_h - (track_h - ruler_h).max(0.0)).max(0.0)),
            first: self.first,
            span: self.duration / self.zoom,
            grip: t.size.rem(0.45),
            pad: t.size.gap * 0.5,
            open_keys: self.open_keys,
            keys_h: self.keys_height(t),
        }
    }

    pub fn height(&self, t: &Tokens) -> f32 {
        self.head.height(t, self.graph_open)
            + self.ruler.height(t)
            + self.content_height(t)
            + self.trim_overview_height(t)
    }

    fn trim_overview_height(&self, t: &Tokens) -> f32 {
        if self.trim_only {
            t.size.rem(0.6)
        } else {
            0.0
        }
    }

    fn content_height(&self, t: &Tokens) -> f32 {
        (self.lanes.len() as f32 + media::ROWS * self.media.len() as f32) * t.size.row
            + self.keys_height(t)
    }

    fn keys_height(&self, t: &Tokens) -> f32 {
        if self.graph_open {
            6.0 * t.size.row
        } else if self.open_keys.is_some() {
            t.size.row
        } else {
            0.0
        }
    }

    pub fn draw(&self, d: &mut DrawList, t: &Tokens, area: Rect) {
        self.head.clear_hits();
        let l = self.layout(t, area);
        let previous = d.current_clip();
        let Some(outer) = clipped(area, previous) else {
            return;
        };
        d.clip(Some(outer));
        d.rect(area.x, area.y, area.w, area.h, t.color.panel());
        self.draw_head(d, t, area, outer);
        d.rect(area.x, l.track.y, area.w, l.ruler_h, t.color.surface_head);
        d.rect(l.track.x, l.track.y, t.size.edge, l.track.h, t.color.line);
        self.ruler.draw(d, t, l, area.x, self.playhead, outer);
        if self.trim_only && l.span > 0.0 && l.track.w > 0.0 {
            self.draw_trim_overview(d, t, l);
        }

        if let Some(body) = clipped(l.body(area.x), Some(outer)) {
            d.clip(Some(body));
            for (i, label) in self.lanes.iter().enumerate() {
                let y = l.lane_y(i);
                if y + l.row <= body.y || y >= body.y + body.h {
                    continue;
                }
                let mut x = area.x + t.size.pad;
                if self.key_rows.contains_key(&i) {
                    keys::draw_fold(d, t, x, y + l.row * 0.5, self.open_keys == Some(i));
                    x += t.size.rem(1.0);
                }
                let label = fit_sans(d, t.size.small, label, l.track.x - x - t.size.pad);
                d.sans(
                    x,
                    y + (l.row - t.size.small) * 0.5,
                    t.size.small,
                    &label,
                    t.color.muted,
                );
                d.rect(
                    area.x,
                    y + l.row - t.size.edge,
                    area.w,
                    t.size.edge,
                    t.color.line,
                );
            }
            if let Some(tracks) = clipped(l.body(l.track.x), Some(body)) {
                d.clip(Some(tracks));
                if let Some((start, end)) = self.trim_asset_span {
                    let x = l.x(start.max(l.first)).max(tracks.x);
                    let right = l.x(end.min(l.first + l.span)).min(tracks.x + tracks.w);
                    if right > x {
                        let h = l.pad.min(t.size.rem(0.18));
                        d.rect(x, l.lane_y(0) + l.row - l.pad, right - x, h, t.color.muted);
                    }
                }
                for text in &self.texts {
                    self.draw_lane_text(d, t, l, text, tracks);
                }
                for (i, clip) in self
                    .clips
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| Some(*i) != self.selected)
                {
                    self.draw_clip(d, t, l, i, clip, tracks);
                }
                if let Some(i) = self.selected {
                    self.draw_clip(d, t, l, i, &self.clips[i], tracks);
                }
            }
            self.draw_keys(d, t, l, area, body);
            self.draw_media(d, t, l, area, body);
        }

        if let Some(track) = clipped(l.track, Some(outer)).filter(|_| l.span > 0.0) {
            d.clip(Some(track));
            let x = l.x(self.playhead).min(l.track.x + l.track.w - t.size.edge);
            if self.playhead >= l.first && self.playhead <= l.first + l.span {
                d.rect(x, l.track.y, t.size.edge, l.track.h, t.color.text);
                let r = t.size.rem(0.28);
                d.round_rect(
                    x - r,
                    l.track.y,
                    r * 2.0 + t.size.edge,
                    r * 2.0,
                    r * 0.35,
                    t.color.text,
                );
            }
        }
        d.clip(previous);
    }

    fn draw_trim_overview(&self, d: &mut DrawList, t: &Tokens, l: Layout) {
        let h = t.size.rem(0.18);
        let y = l.track.y + l.track.h + (self.trim_overview_height(t) - h) * 0.5;
        let w = l.track.w;
        let width = (w * (l.span / self.duration) as f32).clamp(t.size.edge.min(w), w);
        let start = (w * (l.first / self.duration) as f32).clamp(0.0, w - width);
        d.rect(l.track.x, y, w, h, t.color.line);
        d.rect(l.track.x + start, y, width, h, t.color.muted);
    }

    /// a lane text: its span outlined, no ground (the stage shows through), the text inside; the picked one's line
    /// and words in the text colour, the others' muted
    fn draw_lane_text(&self, d: &mut DrawList, t: &Tokens, l: Layout, text: &LaneText, track: Rect) {
        let r = l.span_rect(text.lane, text.start, text.end);
        let Some(visible) = clipped(r, Some(track)) else {
            return;
        };
        let (border, ink) = if text.bright { (t.color.text, t.color.text) } else { (t.color.line, t.color.muted) };
        let radius = t.size.radius.min(r.h * 0.5).min(r.w * 0.5);
        d.outline(r.x, r.y, r.w, r.h, (radius, t.size.edge.min(r.w * 0.5)), border);
        let left = (r.x + t.size.pad).max(visible.x + t.size.pad);
        let right = (r.x + r.w - t.size.pad).min(visible.x + visible.w);
        let label = fit_sans(d, t.size.small, &text.label, right - left);
        d.sans(left, r.y + (r.h - t.size.small) * 0.5, t.size.small, &label, ink);
    }

    fn draw_clip(
        &self,
        d: &mut DrawList,
        t: &Tokens,
        l: Layout,
        i: usize,
        clip: &Clip,
        track: Rect,
    ) {
        let r = l.clip(clip);
        let Some(visible) = clipped(r, Some(track)) else {
            return;
        };
        let selected = self.selected == Some(i);
        let (border, ink) = if selected {
            (t.color.text, t.color.text)
        } else {
            (t.color.line, t.color.muted)
        };
        let radius = t.size.radius.min(r.h * 0.5).min(r.w * 0.5);
        let edge = t.size.edge.min(r.w * 0.5);
        d.round_rect(r.x, r.y, r.w, r.h, radius, t.color.control);
        d.outline(r.x, r.y, r.w, r.h, (radius, edge), border);
        let grip = l.grip.min(r.w / 3.0);
        let left = (r.x + grip + t.size.pad).max(visible.x + t.size.pad);
        let right = (r.x + r.w - grip).min(visible.x + visible.w);
        let label = fit_sans(d, t.size.small, &clip.label, right - left);
        d.sans(
            left,
            r.y + (r.h - t.size.small) * 0.5,
            t.size.small,
            &label,
            ink,
        );
        if r.w >= 4.0 * l.grip {
            let h = r.h * 0.34;
            let y = r.y + (r.h - h) * 0.5;
            for x in [r.x + grip * 0.5, r.x + r.w - grip * 0.5] {
                d.rect(x, y, t.size.edge, h, ink);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Layout {
    track: Rect,
    row: f32,
    ruler_h: f32,
    content_h: f32,
    scroll_y: f32,
    first: f64,
    span: f64,
    grip: f32,
    pad: f32,
    open_keys: Option<usize>,
    keys_h: f32,
}

impl Layout {
    fn body(self, x: f32) -> Rect {
        Rect {
            x,
            y: self.track.y + self.ruler_h,
            w: self.track.x + self.track.w - x,
            h: (self.track.h - self.ruler_h).max(0.0),
        }
    }

    fn x(self, time: f64) -> f32 {
        self.track.x + ((time - self.first) / self.span) as f32 * self.track.w
    }

    fn time(self, x: f32) -> f64 {
        self.first + f64::from((x - self.track.x) / self.track.w) * self.span
    }

    fn lane_y(self, lane: usize) -> f32 {
        let keys_h = self
            .open_keys
            .filter(|&open| lane > open)
            .map_or(0.0, |_| self.keys_h);
        self.track.y + self.ruler_h + lane as f32 * self.row + keys_h - self.scroll_y
    }

    fn lane_at(self, y: f32, count: usize) -> Option<usize> {
        if !self.body(self.track.x).has(self.track.x, y) {
            return None;
        }
        let mut offset = y - self.lane_y(0);
        if let Some(open) = self.open_keys {
            let keys_start = (open + 1) as f32 * self.row;
            if offset >= keys_start {
                if offset < keys_start + self.keys_h {
                    return None;
                }
                offset -= self.keys_h;
            }
        }
        let lane = (offset / self.row) as usize;
        (lane < count).then_some(lane)
    }

    /// the place of a span on a lane, as a clip there would take it
    fn span_rect(self, lane: usize, start: f64, end: f64) -> Rect {
        self.clip(&Clip { lane, label: String::new(), start, end })
    }

    fn clip(self, clip: &Clip) -> Rect {
        let x = self.x(clip.start);
        Rect {
            x,
            y: self.lane_y(clip.lane) + self.pad,
            w: self.x(clip.end) - x,
            h: self.row - 2.0 * self.pad,
        }
    }
}

fn clipped(r: Rect, bounds: Option<Rect>) -> Option<Rect> {
    let (x, y, right, bottom) = bounds.map_or((r.x, r.y, r.x + r.w, r.y + r.h), |b| {
        (
            r.x.max(b.x),
            r.y.max(b.y),
            (r.x + r.w).min(b.x + b.w),
            (r.y + r.h).min(b.y + b.h),
        )
    });
    (right > x && bottom > y).then_some(Rect {
        x,
        y,
        w: right - x,
        h: bottom - y,
    })
}

pub mod ordered;
