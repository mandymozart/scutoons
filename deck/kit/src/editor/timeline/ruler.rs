use super::{clipped, fit_sans, DrawList, Layout, Rect, Tokens};
use deck_core::tempo::{position, Config, Quantize, Tap, TempoMap};
use deck_core::units::Refs;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RulerMode {
    Time,
    Beats,
    #[default]
    Both,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tempo {
    Local,
    Clock,
    Unavailable,
}

pub(super) struct Ruler {
    mode: RulerMode,
    map: TempoMap,
    taps: Tap,
    tempo: Tempo,
    editable: bool,
    requested_bpm: Option<f64>,
}

impl Default for Ruler {
    fn default() -> Self {
        let config = Config::default();
        Self {
            mode: RulerMode::default(),
            // The editing axis is in seconds, with beat zero at the start.
            map: TempoMap::new(config.bpm, config.per_bar, 1.0),
            taps: Tap::default(),
            tempo: Tempo::Local,
            editable: true,
            requested_bpm: None,
        }
    }
}

impl Ruler {
    pub(super) fn units(&self) -> Refs {
        Refs {
            bpm: Some(self.map.bpm),
            per_bar: Some(self.map.per_bar),
            ..Refs::default()
        }
    }

    pub(super) fn bpm(&self) -> f64 {
        self.map.bpm
    }

    pub(super) fn mode(&self) -> RulerMode {
        if self.tempo_known() {
            self.mode
        } else {
            RulerMode::Time
        }
    }

    pub(super) fn set_mode(&mut self, mode: RulerMode) {
        self.mode = mode;
    }

    pub(super) fn tempo_known(&self) -> bool {
        self.tempo != Tempo::Unavailable
    }

    pub(super) fn editable(&self) -> bool {
        self.editable && self.tempo_known()
    }

    pub(super) fn set_editable(&mut self, editable: bool) {
        if !editable && self.editable {
            self.taps = Tap::default();
            self.requested_bpm = None;
        }
        self.editable = editable;
    }

    pub(super) fn set_bpm(&mut self, bpm: f64) {
        if self.editable() && bpm.is_finite() {
            self.change_bpm(bpm);
            self.taps = Tap::default();
        }
    }

    fn change_bpm(&mut self, bpm: f64) {
        if self.tempo == Tempo::Clock {
            self.requested_bpm = Some(deck_core::tempo::clamp_bpm(bpm));
        } else {
            self.map = self.map.with_bpm(0.0, bpm);
        }
    }

    pub(super) fn take_change(&mut self) -> Option<f64> {
        self.requested_bpm.take()
    }

    pub(super) fn set_clock_tempo(&mut self, tempo: Option<(f64, u32)>) {
        if let Some((bpm, per_bar)) = tempo {
            self.tempo = Tempo::Clock;
            self.map = TempoMap::new(bpm, per_bar, 1.0);
        } else {
            self.tempo = Tempo::Unavailable;
            self.taps = Tap::default();
            self.requested_bpm = None;
        }
    }

    pub(super) fn tap_tempo(&mut self, now_ns: u64) {
        if self.editable() {
            if let Some(bpm) = self.taps.tap(now_ns) {
                self.change_bpm(bpm);
            }
        }
    }

    pub(super) fn height(&self, t: &Tokens) -> f32 {
        let rows = if self.mode() == RulerMode::Both {
            2.0
        } else {
            1.0
        };
        rows * t.size.row
    }

    fn grids(&self, t: &Tokens, l: Layout) -> [Option<Grid>; 2] {
        let seconds_per_point = l.span / f64::from(l.track.w);
        let time = (self.mode() != RulerMode::Beats).then(|| Grid {
            step: time_step(seconds_per_point * f64::from(t.size.rem(2.25))),
            map: None,
        });
        let beats = (self.mode() != RulerMode::Time).then(|| {
            let beat = Quantize::Beat.unit(self.map.per_bar).unwrap_or(1.0);
            let bar = Quantize::Bar.unit(self.map.per_bar).unwrap_or(beat);
            let minimum = self
                .map
                .beat_at(seconds_per_point * f64::from(t.size.rem(0.4)));
            let step = if minimum <= beat {
                beat
            } else {
                bar * (minimum / bar).ceil()
            };
            Grid {
                step,
                map: Some(self.map),
            }
        });
        [time, beats]
    }

    pub(super) fn snap(&self, t: &Tokens, l: Layout, time: f64) -> f64 {
        self.grids(t, l)
            .into_iter()
            .flatten()
            .filter_map(|grid| grid.nearest(time))
            .min_by(|a, b| (a - time).abs().total_cmp(&(b - time).abs()))
            .unwrap_or(time)
    }

    pub(super) fn draw(
        &self,
        d: &mut DrawList,
        t: &Tokens,
        l: Layout,
        left: f32,
        playhead: f64,
        outer: Rect,
    ) {
        let mut y = l.track.y;
        for grid in self.grids(t, l).into_iter().flatten() {
            let label = grid.map.map_or_else(
                || format!("{playhead:.2} s"),
                |map| {
                    let p = map.position(playhead);
                    format!("{}.{}", p.bar.saturating_add(1), p.beat_in_bar + 1)
                },
            );
            let label = fit_sans(d, t.size.small, &label, l.track.x - left - 2.0 * t.size.pad);
            let text_y = y + (l.row - t.size.small) * 0.36;
            d.sans(
                left + t.size.pad,
                text_y,
                t.size.small,
                &label,
                t.color.text,
            );
            let bottom = y + l.row;
            d.rect(
                left,
                bottom - t.size.edge,
                l.track.x + l.track.w - left,
                t.size.edge,
                t.color.line,
            );
            if let Some(track) = clipped(l.track, Some(outer)).filter(|_| l.span > 0.0) {
                d.clip(Some(track));
                grid.draw(d, t, l, text_y, bottom);
                d.clip(Some(outer));
            }
            y = bottom;
        }
    }
}

#[derive(Clone, Copy)]
struct Grid {
    step: f64,
    map: Option<TempoMap>,
}

impl Grid {
    fn units(self, time: f64) -> f64 {
        self.map.map_or(time, |map| map.beat_at(time))
    }

    fn seconds(self, units: f64) -> Option<f64> {
        self.map
            .map_or(Some(units), |map| map.frame_of(units))
            .filter(|value| value.is_finite())
    }

    fn nearest(self, time: f64) -> Option<f64> {
        self.seconds((self.units(time) / self.step).round() * self.step)
    }

    fn marks(self, start: f64, end: f64) -> impl Iterator<Item = (f64, f64)> {
        let first = (self.units(start) / self.step).ceil();
        let last = (self.units(end) / self.step).floor();
        let count = if first.is_finite() && last >= first && last.is_finite() {
            (last - first) as usize + 1
        } else {
            0
        };
        (0..count).filter_map(move |i| {
            let units = (first + i as f64) * self.step;
            Some((self.seconds(units)?, units))
        })
    }

    fn draw(self, d: &mut DrawList, t: &Tokens, l: Layout, text_y: f32, bottom: f32) {
        let mut label_right = l.track.x;
        for (time, units) in self.marks(l.first, l.first + l.span) {
            let x = l.x(time);
            let musical = self.map.map(|map| position(units, map.per_bar));
            let major = musical.is_none_or(|p| p.beat_in_bar == 0);
            let tick = l.row * if major { 0.28 } else { 0.15 };
            d.rect(
                x,
                bottom - tick,
                t.size.edge,
                tick,
                if major { t.color.muted } else { t.color.line },
            );
            if major {
                let body = l.body(l.track.x);
                d.rect(x, body.y, t.size.edge, body.h, t.color.line);
                let label = musical.map_or_else(
                    || {
                        let decimals = (-self.step.log10().floor()).clamp(0.0, 3.0) as usize;
                        format!("{time:.decimals$}")
                    },
                    |p| p.bar.saturating_add(1).to_string(),
                );
                let label_x = x + t.size.gap * 0.5;
                let right = label_x + d.sans_width(t.size.small, &label);
                if label_x >= label_right && right <= l.track.x + l.track.w {
                    d.sans(label_x, text_y, t.size.small, &label, t.color.muted);
                    label_right = right + t.size.gap;
                }
            }
        }
    }
}

fn time_step(minimum: f64) -> f64 {
    let minimum = minimum.max(0.001);
    let decade = 10.0_f64.powf(minimum.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|factor| factor * decade)
        .find(|&step| step >= minimum)
        .unwrap_or(minimum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::tokens::{Theme, BASE};
    use crate::editor::timeline::Timeline;

    #[test]
    fn the_retained_ruler_tracks_clock_tempo_meter_and_availability() {
        let t = Tokens::new(Theme::Night, BASE);
        let mut line = Timeline::new(10.0, Vec::new(), Vec::new());
        let area = Rect {
            w: 1240.0,
            h: 140.0,
            ..Rect::default()
        };
        let bars = |line: &Timeline| {
            let grid = line.ruler.grids(&t, line.layout(&t, area))[1]?;
            let map = grid.map.unwrap();
            Some(
                grid.marks(0.0, 6.01)
                    .filter(|&(_, beat)| position(beat, map.per_bar).beat_in_bar == 0)
                    .map(|(time, _)| time)
                    .collect::<Vec<_>>(),
            )
        };

        line.set_clock_tempo(Some((60.0, 3)));
        assert_eq!(bars(&line).unwrap(), [0.0, 3.0, 6.0]);
        line.set_clock_tempo(Some((120.0, 3)));
        assert_eq!(bars(&line).unwrap(), [0.0, 1.5, 3.0, 4.5, 6.0]);
        line.set_clock_tempo(Some((120.0, 5)));
        assert_eq!(bars(&line).unwrap(), [0.0, 2.5, 5.0]);

        line.set_clock_tempo(None);
        assert_eq!(line.ruler_mode(), RulerMode::Time);
        assert_eq!(line.ruler.height(&t), t.size.row);
        assert!(bars(&line).is_none());

        line.set_clock_tempo(Some((60.0, 5)));
        assert_eq!(line.ruler_mode(), RulerMode::Both);
        assert_eq!(line.ruler.height(&t), 2.0 * t.size.row);
        assert_eq!(bars(&line).unwrap(), [0.0, 5.0]);
    }

    #[test]
    fn the_visible_bar_grid_uses_the_entered_or_tapped_tempo() {
        let t = Tokens::new(Theme::Night, BASE);
        let timeline = Timeline::new(30.0, Vec::new(), Vec::new());
        let l = timeline.layout(
            &t,
            Rect {
                w: 1240.0,
                h: 140.0,
                ..Rect::default()
            },
        );
        let mut ruler = Ruler::default();
        let bars = |ruler: &Ruler| {
            let grid = ruler.grids(&t, l)[1].unwrap();
            let map = grid.map.unwrap();
            grid.marks(0.0, 6.01)
                .filter(|&(_, beat)| position(beat, map.per_bar).beat_in_bar == 0)
                .map(|(time, _)| time)
                .collect::<Vec<_>>()
        };

        assert_eq!(ruler.bpm(), 120.0);
        assert_eq!(bars(&ruler), [0.0, 2.0, 4.0, 6.0]);
        ruler.set_bpm(60.0);
        assert_eq!(bars(&ruler), [0.0, 4.0]);
        ruler.tap_tempo(1_000_000_000);
        assert_eq!(ruler.bpm(), 60.0);
        ruler.tap_tempo(1_750_000_000);
        assert_eq!(ruler.bpm(), 80.0);
        assert_eq!(bars(&ruler), [0.0, 3.0, 6.0]);
        ruler.set_bpm(120.0);
        ruler.tap_tempo(2_500_000_000);
        assert_eq!(ruler.bpm(), 120.0);
    }

    #[test]
    fn a_dense_beat_ruler_snaps_to_the_bars_it_can_display() {
        let t = Tokens::new(Theme::Night, BASE);
        let mut timeline = Timeline::new(120.0, Vec::new(), Vec::new());
        timeline.set_ruler_mode(RulerMode::Beats);
        let l = timeline.layout(
            &t,
            Rect {
                w: 600.0,
                h: 140.0,
                ..Rect::default()
            },
        );
        let grid = timeline.ruler.grids(&t, l)[1].unwrap();
        assert_eq!(
            grid.marks(1.0, 5.0).collect::<Vec<_>>(),
            [(2.0, 4.0), (4.0, 8.0)]
        );
        assert_eq!(timeline.ruler.snap(&t, l, 3.2), 4.0);
    }
}
