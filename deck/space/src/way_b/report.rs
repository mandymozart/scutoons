//! What one run measures, and how it reads against the limits of XR-DECK-RENDERER.md §9.4. Times are the page's clock (ms).
use serde::Serialize;

/// the least drawn frames a second
pub const FPS: f64 = 30.0;
/// the longest interval 95 of 100 frames keep (ms)
pub const P95_MS: f64 = 33.3;
/// the farthest a drawn picture may lie from its pose (ms): more is another camera picture
pub const SKEW_MS: f64 = 8.0;
/// an interval from here on is a stall (ms)
pub const STALL_MS: f64 = 100.0;
/// the first picture's shader and texture work is not the run's (ms)
pub const SETTLE_MS: f64 = 3000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// the deck alone: the camera picture and the primitive, its pose the deck's own stand-in
    Deck,
    /// 8th Wall alone: it tracks and draws the camera picture itself
    Tracking,
    /// way B: 8th Wall tracks, the deck draws
    Combined,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        [(Mode::Deck, "deck"), (Mode::Tracking, "tracking"), (Mode::Combined, "combined")].into_iter().find(|(_, n)| *n == s).map(|(m, _)| m)
    }
}

/// mean, the middle, 95 and 99 of 100, the largest; one decimal
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Spread {
    pub mean: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

impl Spread {
    /// none: nothing measured
    pub fn of(values: &[f32]) -> Option<Spread> {
        let mut v = values.to_vec();
        v.sort_unstable_by(f32::total_cmp);
        let at = |share: f64| tenth(f64::from(v[((v.len() as f64 * share).ceil() as usize).clamp(1, v.len()) - 1]));
        let sum: f64 = v.iter().copied().map(f64::from).sum();
        (!v.is_empty()).then(|| Spread { mean: tenth(sum / v.len() as f64), p50: at(0.5), p95: at(0.95), p99: at(0.99), max: at(1.0) })
    }
}

/// A frame the deck drew with a tracked pose.
#[derive(Debug, Clone, Copy)]
pub struct Drawn {
    pub skew: f64,
    pub behind: f64,
    /// from the camera taking the picture to the deck drawing it
    pub age: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Run {
    pub mode: Mode,
    length: f64,
    /// the run's first frame, once the first picture has settled
    from: Option<f64>,
    picture: Option<f64>,
    last: Option<f64>,
    /// the time the page was hidden, not the run's
    away: f64,
    /// the intervals, each with the minute it fell into
    intervals: Vec<f32>,
    minutes: Vec<usize>,
    found: usize,
    poses: usize,
    unmatched: usize,
    skew: Vec<f32>,
    behind: Vec<f32>,
    age: Vec<f32>,
    camera: Option<(f64, f64)>,
    camera_now: f64,
    starts: Vec<(String, f64)>,
    events: Vec<(String, f64)>,
    facts: serde_json::Map<String, serde_json::Value>,
}

#[derive(Serialize)]
struct Check {
    name: &'static str,
    value: Option<f64>,
    limit: f64,
    ok: bool,
}

impl Run {
    pub fn new(mode: Mode, minutes: f64) -> Run {
        Run {
            mode,
            length: minutes.clamp(0.1, 60.0) * 60_000.0,
            from: None,
            picture: None,
            last: None,
            away: 0.0,
            intervals: Vec::new(),
            minutes: Vec::new(),
            found: 0,
            poses: 0,
            unmatched: 0,
            skew: Vec::new(),
            behind: Vec::new(),
            age: Vec::new(),
            camera: None,
            camera_now: 0.0,
            starts: Vec::new(),
            events: Vec::new(),
            facts: Default::default(),
        }
    }

    /// the first time something of the start was there
    pub fn mark(&mut self, name: &str, now: f64) {
        if !self.starts.iter().any(|(n, _)| n == name) {
            self.starts.push((name.into(), now));
        }
        if name == "picture" {
            self.picture.get_or_insert(now);
        }
    }

    /// a lost context, the page hidden (`hidden`, then `shown`), an error
    pub fn event(&mut self, name: &str, now: f64) {
        if name == "shown" && !self.done() {
            if let (Some(_), Some((_, left))) = (self.from, self.events.iter().rev().find(|(n, _)| n == "hidden")) {
                self.away += now - left;
            }
            self.last = None;
        }
        self.events.push((name.into(), now));
    }

    pub fn fact(&mut self, name: &str, value: serde_json::Value) {
        self.facts.insert(name.into(), value);
    }

    fn running(&self) -> bool {
        self.from.is_some() && !self.done()
    }

    /// one animation frame; `found`: the target is in view
    pub fn frame(&mut self, now: f64, found: bool) {
        if self.done() {
            return;
        }
        if self.from.is_none() && self.picture.is_some_and(|p| now - p >= SETTLE_MS) {
            self.from = Some(now);
            self.last = None;
        }
        if let (Some(from), Some(last)) = (self.from, self.last) {
            self.intervals.push((now - last) as f32);
            self.minutes.push(((last - self.away - from) / 60_000.0) as usize);
            self.found += usize::from(found);
        }
        self.last = Some(now);
    }

    /// the camera's count of pictures shown
    pub fn camera(&mut self, count: f64, now: f64) {
        if self.running() && count.is_finite() {
            self.camera.get_or_insert((count, now));
            self.camera_now = count;
        }
    }

    /// a new pose, with the picture it is drawn with (none: its picture is gone, the pose dropped)
    pub fn pose(&mut self, drawn: Option<Drawn>) {
        if !self.running() {
            return;
        }
        self.poses += 1;
        let Some(d) = drawn else {
            // the tracker draws its own picture when it runs alone
            self.unmatched += usize::from(self.mode != Mode::Tracking);
            return;
        };
        self.skew.push(d.skew as f32);
        self.behind.push(d.behind as f32);
        self.age.extend(d.age.map(|a| a as f32));
    }

    fn seconds(&self) -> f64 {
        self.intervals.iter().copied().map(f64::from).sum::<f64>() / 1000.0
    }

    pub fn done(&self) -> bool {
        self.from.zip(self.last).is_some_and(|(f, l)| l - f - self.away >= self.length)
    }

    /// how far it is, without counting anything up
    pub fn line(&self) -> String {
        match self.from.zip(self.last) {
            _ if self.done() => "done".into(),
            Some((f, l)) => format!("{:.0} of {:.0} s", (l - f - self.away) / 1000.0, self.length / 1000.0),
            None => "starting".into(),
        }
    }

    pub fn report(&self) -> serde_json::Value {
        let per_second = |n: usize| (self.seconds() > 0.0).then(|| tenth(n as f64 / self.seconds()));
        let share = |n: usize, of: usize| (of > 0).then(|| tenth(n as f64 * 100.0 / of as f64));
        let count = |over: f64| self.intervals.iter().filter(|v| f64::from(**v) > over).count();
        let (fps, interval, skew) = (per_second(self.intervals.len()), Spread::of(&self.intervals), Spread::of(&self.skew));
        let lost = self.events.iter().filter(|(n, _)| n.starts_with("lost")).count();
        let mut checks = vec![
            Check { name: "frames a second", value: fps, limit: FPS, ok: fps.is_some_and(|v| v >= FPS) },
            Check { name: "interval p95 (ms)", value: interval.map(|s| s.p95), limit: P95_MS, ok: interval.is_some_and(|s| s.p95 <= P95_MS) },
            Check { name: "contexts lost", value: Some(lost as f64), limit: 0.0, ok: lost == 0 },
        ];
        if self.mode == Mode::Combined {
            checks.push(Check { name: "picture to pose p95 (ms)", value: skew.map(|s| s.p95), limit: SKEW_MS, ok: skew.is_some_and(|s| s.p95 <= SKEW_MS) });
        }
        let by_minute: Vec<_> = (0..self.minutes.last().map_or(0, |m| m + 1))
            .filter_map(|m| Spread::of(&self.intervals.iter().zip(&self.minutes).filter(|(_, at)| **at == m).map(|(v, _)| *v).collect::<Vec<_>>()))
            .collect();
        serde_json::json!({
            "mode": self.mode,
            "done": self.done(),
            "seconds": tenth(self.seconds()),
            "of": self.length / 1000.0,
            "checks": checks,
            "interval": interval,
            "byMinute": by_minute,
            "late": count(1000.0 / FPS + 0.05),
            "stalls": count(STALL_MS),
            "foundShare": share(self.found, self.intervals.len()),
            "cameraFps": self.camera.zip(self.last).and_then(|((c, at), now)| (now - self.away > at).then(|| tenth((self.camera_now - c) * 1000.0 / (now - self.away - at)))),
            "posesPerSecond": per_second(self.poses),
            "skew": skew,
            "skewOfTheNewestPicture": Spread::of(&self.behind),
            "cameraToDraw": Spread::of(&self.age),
            "posesWithoutPicture": share(self.unmatched, self.poses),
            "starts": self.starts.iter().map(|(n, t)| serde_json::json!([n, t.round()])).collect::<Vec<_>>(),
            "events": self.events.iter().map(|(n, t)| serde_json::json!([n, t.round()])).collect::<Vec<_>>(),
            "facts": self.facts,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a run of `n` frames `every` ms after the settling, the first picture at 1000
    fn run(mode: Mode, n: usize, every: f64) -> (Run, f64) {
        let mut r = Run::new(mode, 5.0);
        r.mark("picture", 1000.0);
        let mut now = 1000.0 + SETTLE_MS;
        for _ in 0..=n {
            r.frame(now, true);
            now += every;
        }
        (r, now - every)
    }

    fn check(r: &Run, name: &str) -> serde_json::Value {
        r.report()["checks"].as_array().unwrap().iter().find(|c| c["name"] == name).cloned().unwrap()
    }

    #[test]
    fn a_spread_is_by_rank() {
        let v: Vec<f32> = (1..=100).map(|v| v as f32).collect();
        assert_eq!(Spread::of(&v), Some(Spread { mean: 50.5, p50: 50.0, p95: 95.0, p99: 99.0, max: 100.0 }));
        assert_eq!(Spread::of(&[]), None);
    }

    #[test]
    fn the_start_is_not_measured() {
        let mut r = Run::new(Mode::Deck, 5.0);
        r.frame(0.0, false);
        r.mark("picture", 500.0);
        r.frame(900.0, false);
        assert!(r.report()["interval"].is_null() && !check(&r, "frames a second")["ok"].as_bool().unwrap(), "nothing measured passes nothing");
    }

    #[test]
    fn the_limits_are_the_plans() {
        let (r, _) = run(Mode::Deck, 600, 1000.0 / 60.0);
        assert!(check(&r, "frames a second")["ok"] == true && check(&r, "interval p95 (ms)")["ok"] == true);
        let (r, _) = run(Mode::Deck, 600, 1000.0 / 30.0);
        assert!(check(&r, "frames a second")["ok"] == true && check(&r, "interval p95 (ms)")["ok"] == true, "a steady 30 passes");
        let (r, _) = run(Mode::Deck, 600, 40.0);
        assert!(check(&r, "frames a second")["ok"] == false && check(&r, "interval p95 (ms)")["ok"] == false);
        assert_eq!(r.report()["late"], 600);
    }

    #[test]
    fn it_ends_by_itself_and_takes_nothing_more() {
        let (mut r, now) = run(Mode::Combined, 5 * 60 * 30, 1000.0 / 30.0 + 1e-6);
        assert!(r.done());
        let seconds = r.report()["seconds"].clone();
        r.frame(now + 5000.0, true);
        assert_eq!(r.report()["seconds"], seconds);
        assert_eq!(r.report()["byMinute"].as_array().unwrap().len(), 5);
    }

    #[test]
    fn a_hidden_page_is_an_event_and_no_stall() {
        let (mut r, now) = run(Mode::Deck, 60, 16.0);
        r.event("hidden", now);
        r.event("shown", now + 60_000.0);
        r.frame(now + 60_010.0, true);
        r.frame(now + 60_026.0, true);
        let report = r.report();
        assert_eq!((report["stalls"].as_u64(), report["interval"]["max"].as_f64()), (Some(0), Some(16.0)));
        assert_eq!(report["events"].as_array().unwrap().len(), 2);
        assert!(!r.done(), "the time away is not the run's");
    }

    #[test]
    fn poses_say_how_far_their_picture_is() {
        let (mut r, _) = run(Mode::Combined, 60, 16.0);
        for _ in 0..9 {
            r.pose(Some(Drawn { skew: 0.0, behind: 33.0, age: Some(70.0) }));
        }
        r.pose(None);
        let report = r.report();
        assert_eq!(report["posesWithoutPicture"], 10.0);
        assert_eq!((report["skew"]["p95"].as_f64(), report["skewOfTheNewestPicture"]["p95"].as_f64(), report["cameraToDraw"]["mean"].as_f64()), (Some(0.0), Some(33.0), Some(70.0)));
        assert_eq!(check(&r, "picture to pose p95 (ms)")["ok"], true);
        r.event("lost: the deck's canvas", 9000.0);
        assert_eq!(check(&r, "contexts lost")["ok"], false);
    }
}
