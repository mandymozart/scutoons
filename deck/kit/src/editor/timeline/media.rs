use super::{clipped, fit_sans, DrawList, Layout, Rect, Timeline, Tokens};
use crate::editor::controls::dashed;

pub const NOT_RENDERED: &str = "Not rendered";
pub(super) const ROWS: f32 = 2.0;

#[derive(Clone, Copy, Debug)]
pub struct VideoFrame {
    /// Presentation time in source seconds.
    pub time: f64,
    /// Key in the screen's pictures.
    pub picture: u64,
}

pub enum Media {
    /// Evenly spaced peak amplitudes across the file.
    Audio(Vec<f32>),
    Video {
        aspect: f32,
        frames: Vec<VideoFrame>,
    },
}

pub struct MediaLane {
    label: String,
    pub(super) start: f64,
    duration: f64,
    media: Media,
}

impl MediaLane {
    /// The file starts at `start` on the timeline and covers `duration` seconds.
    pub fn new(label: String, start: f64, duration: f64, mut media: Media) -> Option<Self> {
        let end = start + duration;
        if !start.is_finite() || duration < 0.0 || !end.is_finite() {
            return None;
        }
        if let Media::Video { aspect, frames } = &mut media {
            if !aspect.is_finite() || *aspect <= 0.0 {
                return None;
            }
            frames.retain(|f| f.time.is_finite() && f.time >= 0.0 && f.time < duration);
            frames.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        Some(Self {
            label,
            start,
            duration,
            media,
        })
    }

    pub fn source_time(&self, playhead: f64) -> Option<f64> {
        (playhead >= self.start && playhead < self.start + self.duration)
            .then_some(playhead - self.start)
    }

    pub fn start(&self) -> f64 {
        self.start
    }

    pub fn has_waveform(&self) -> bool {
        matches!(&self.media, Media::Audio(peaks) if !peaks.is_empty())
    }

    pub fn frame_at(&self, playhead: f64) -> Option<VideoFrame> {
        let time = self.source_time(playhead)?;
        let Media::Video { frames, .. } = &self.media else {
            return None;
        };
        let i = frames.partition_point(|frame| frame.time <= time);
        frames.get(i.saturating_sub(1)).copied()
    }

    fn draw(&self, d: &mut DrawList, t: &Tokens, l: Layout, row: Rect, track: Rect, playhead: f64) {
        let Some(visible) = clipped(row, Some(track)).filter(|_| l.span > 0.0) else {
            return;
        };
        let x = l.x(self.start).clamp(visible.x, visible.x + visible.w);
        let end = l
            .x(self.start + self.duration)
            .clamp(visible.x, visible.x + visible.w);
        let contents = Rect {
            x,
            w: end - x,
            ..row
        };
        d.clip(Some(visible));
        if contents.w > 0.0 {
            d.rect(
                contents.x,
                contents.y,
                contents.w,
                contents.h,
                t.color.control,
            );
            match &self.media {
                Media::Audio(peaks) => self.wave(d, t, l, contents, peaks, playhead),
                Media::Video { aspect, .. } => self.strip(d, t, l, contents, *aspect),
            }
        }
        let right = visible.x + visible.w;
        if contents.w == 0.0 {
            gap(
                d,
                t,
                Rect {
                    x: visible.x,
                    w: visible.w,
                    ..row
                },
            );
        } else {
            gap(
                d,
                t,
                Rect {
                    x: visible.x,
                    w: x - visible.x,
                    ..row
                },
            );
            gap(
                d,
                t,
                Rect {
                    x: end,
                    w: right - end,
                    ..row
                },
            );
        }
    }

    fn wave(&self, d: &mut DrawList, t: &Tokens, l: Layout, r: Rect, peaks: &[f32], playhead: f64) {
        if peaks.is_empty() {
            return;
        }
        let count = (r.w / t.size.rem(0.13)).ceil().max(1.0) as usize;
        let step = r.w / count as f32;
        let selected = self.source_time(playhead).map(|_| l.x(playhead));
        let bin = |x| {
            let fraction = ((l.time(x) - self.start) / self.duration).clamp(0.0, 1.0);
            (fraction * peaks.len() as f64) as usize
        };
        for i in 0..count {
            let x = r.x + i as f32 * step;
            let a = bin(x).min(peaks.len() - 1);
            let b = bin(x + step).max(a + 1).min(peaks.len());
            let peak = peaks[a..b]
                .iter()
                .copied()
                .fold(0.0, f32::max)
                .clamp(0.0, 1.0);
            let h = (r.h * peak).max(t.size.edge).min(r.h);
            let ink = if selected.is_some_and(|point| point >= x && point < x + step) {
                t.color.text
            } else {
                t.color.signals.audio
            };
            d.rect(
                x,
                r.y + (r.h - h) * 0.5,
                (step * 0.75).max(t.size.edge).min(step),
                h,
                ink,
            );
        }
    }

    fn strip(&self, d: &mut DrawList, t: &Tokens, l: Layout, r: Rect, aspect: f32) {
        let tile = (r.h * aspect).max(t.size.rem(1.0));
        let start = l.x(self.start);
        let end = l.x(self.start + self.duration);
        let left = r.x - (r.x - start).rem_euclid(tile);
        let count = ((r.x + r.w - left) / tile).ceil() as usize;
        if let Some(clip) = clipped(r, d.current_clip()) {
            let previous = d.current_clip();
            d.clip(Some(clip));
            for i in 0..count {
                let x = left + i as f32 * tile;
                let sample = x + (end - x).min(tile) * 0.5;
                let time = l.time(sample).max(self.start);
                if let Some(frame) = self.frame_at(time) {
                    d.picture(x, r.y, tile - t.size.edge, r.h, frame.picture);
                }
            }
            d.clip(previous);
        }
    }
}

impl Timeline {
    pub(super) fn draw_media(
        &self,
        d: &mut DrawList,
        t: &Tokens,
        l: Layout,
        area: Rect,
        body: Rect,
    ) {
        let row_h = l.row * ROWS;
        let top = l.lane_y(self.lanes.len());
        for (i, lane) in self.media.iter().enumerate() {
            let y = top + i as f32 * row_h;
            if y + row_h <= body.y || y >= body.y + body.h {
                continue;
            }
            d.clip(Some(body));
            let width = l.track.x - area.x - 2.0 * t.size.pad;
            let label = fit_sans(d, t.size.small, &lane.label, width);
            let length = fit_sans(d, t.size.small, &format!("{:.2} s", lane.duration), width);
            d.sans(
                area.x + t.size.pad,
                y + l.row - t.size.small,
                t.size.small,
                &label,
                t.color.text,
            );
            d.sans(
                area.x + t.size.pad,
                y + l.row + t.size.gap * 0.5,
                t.size.small,
                &length,
                t.color.muted,
            );
            d.rect(
                area.x,
                y + row_h - t.size.edge,
                area.w,
                t.size.edge,
                t.color.line,
            );
            if let Some(track) = clipped(l.body(l.track.x), Some(body)) {
                let row = Rect {
                    x: track.x,
                    y: y + l.pad,
                    w: track.w,
                    h: row_h - 2.0 * l.pad,
                };
                lane.draw(d, t, l, row, track, self.playhead);
                if let Some(grip) = self.media_grip(l, i) {
                    d.rect(grip.x, grip.y, grip.w, grip.h, t.color.pressed);
                }
            }
        }
    }
}

fn gap(d: &mut DrawList, t: &Tokens, r: Rect) {
    if r.w <= t.size.edge || r.h <= t.size.edge {
        return;
    }
    dashed(d, r, t.size.rem(0.3), t.size.edge, t.color.line);
    let label = fit_sans(d, t.size.small, NOT_RENDERED, r.w - 2.0 * t.size.pad);
    d.sans(
        r.x + t.size.pad,
        r.y + (r.h - t.size.small) * 0.5,
        t.size.small,
        &label,
        t.color.muted,
    );
}

/// Peak amplitude of each column of interleaved PCM.
pub fn waveform_peaks(samples: &[f32], channels: usize, columns: usize) -> Vec<f32> {
    let channels = channels.max(1);
    let frames = samples.len() / channels;
    if frames == 0 {
        return Vec::new();
    }
    (0..columns)
        .map(|column| {
            let a = column * frames / columns;
            let b = ((column + 1) * frames / columns).max(a + 1).min(frames);
            samples[a * channels..b * channels]
                .iter()
                .fold(0.0f32, |peak, sample| peak.max(sample.abs()))
                .min(1.0)
        })
        .collect()
}
