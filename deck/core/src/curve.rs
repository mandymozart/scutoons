//! The one curve: a value over time through keys, each with an in and an out handle and the mode of the way to the next
//! key – Step (holds until the next key), Linear, Bezier (through the two handles) or Ease (slow out, slow in; handles
//! not used). Every keyed value (an Inspector field, a camera's channel) is one curve of one number.
//!
//! - **Keys** lie strictly in time order, each with an id that stays the same for the curve's life: a removed key's id is
//!   never given again (`next`), so whatever names a key by its id never lands on another one.
//! - **Handles** are offsets from their key in (time, value). The in handle points back in time, the out handle forward.
//!   On a way of length `span` the out handle of its first key and the in handle of its last together reach at most
//!   `span` in time; beyond that both are shortened in proportion, their slopes kept (`way_handles`). So the curve stays
//!   one value per time. The limit applies when the curve is read; the stored handles stay as set.
//! - **Outside the keys** the curve holds the first key's value before it and the last key's after it.
//!
//! Stored as serde data the way the scene format stores its parts; a parse refuses a malformed curve with words.
use crate::units::Unit;
use serde::{Deserialize, Serialize};

pub mod tools;

/// what the keys' times count
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeBase {
    #[default]
    Seconds,
    /// on the tempo clock
    Beats,
    Bars,
}

impl TimeBase {
    /// the unit of the units catalogue the times are in
    pub fn unit(self) -> Unit {
        match self {
            TimeBase::Seconds => Unit::Seconds,
            TimeBase::Beats => Unit::Beats,
            TimeBase::Bars => Unit::Bars,
        }
    }
}

/// how the curve goes from a key to the next one
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Step,
    Linear,
    #[default]
    Bezier,
    Ease,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Step, Mode::Linear, Mode::Bezier, Mode::Ease];
}

/// A handle as an offset from its key: `[time, value]`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "[f64; 2]", into = "[f64; 2]")]
pub struct Handle {
    pub time: f64,
    pub value: f64,
}

impl Handle {
    pub const FLAT: Handle = Handle { time: 0.0, value: 0.0 };

    pub fn new(time: f64, value: f64) -> Handle {
        Handle { time, value }
    }

    fn is_flat(&self) -> bool {
        *self == Handle::FLAT
    }

    fn finite(&self) -> bool {
        self.time.is_finite() && self.value.is_finite()
    }

    fn scaled(self, k: f64) -> Handle {
        Handle { time: self.time * k, value: self.value * k }
    }
}

impl From<[f64; 2]> for Handle {
    fn from([time, value]: [f64; 2]) -> Handle {
        Handle { time, value }
    }
}

impl From<Handle> for [f64; 2] {
    fn from(h: Handle) -> [f64; 2] {
        [h.time, h.value]
    }
}

/// A key: its id, when, its value, the way to the next key and its two handles.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub id: u32,
    pub time: f64,
    pub value: f64,
    #[serde(default)]
    pub mode: Mode,
    /// points back in time (its time ≤ 0)
    #[serde(default, rename = "in", skip_serializing_if = "Handle::is_flat")]
    pub in_handle: Handle,
    /// points forward in time (its time ≥ 0)
    #[serde(default, rename = "out", skip_serializing_if = "Handle::is_flat")]
    pub out_handle: Handle,
}

/// The stored form of a curve, as it is parsed before it is checked.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    #[serde(default)]
    time: TimeBase,
    /// the id the next new key takes
    #[serde(default)]
    next: u32,
    #[serde(default, rename = "key", skip_serializing_if = "Vec::is_empty")]
    keys: Vec<Key>,
}

/// A value over time (see the module's text).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(try_from = "Stored", into = "Stored")]
pub struct Curve {
    stored: Stored,
}

impl TryFrom<Stored> for Curve {
    type Error = String;

    fn try_from(stored: Stored) -> Result<Curve, String> {
        let curve = Curve { stored };
        match curve.problems().first() {
            Some(p) => Err(p.clone()),
            None => Ok(curve),
        }
    }
}

impl From<Curve> for Stored {
    fn from(c: Curve) -> Stored {
        c.stored
    }
}

impl Curve {
    /// an empty curve counting `time`
    pub fn new(time: TimeBase) -> Curve {
        Curve { stored: Stored { time, ..Stored::default() } }
    }

    pub fn time_base(&self) -> TimeBase {
        self.stored.time
    }

    /// the keys in time order
    pub fn keys(&self) -> &[Key] {
        &self.stored.keys
    }

    pub fn key(&self, id: u32) -> Option<&Key> {
        self.stored.keys.iter().find(|k| k.id == id)
    }

    pub fn is_empty(&self) -> bool {
        self.stored.keys.is_empty()
    }

    fn index(&self, id: u32) -> Option<usize> {
        self.stored.keys.iter().position(|k| k.id == id)
    }

    /// What is wrong with it, in words; empty = a valid curve.
    pub fn problems(&self) -> Vec<String> {
        let s = &self.stored;
        let mut out = Vec::new();
        if s.keys.iter().any(|k| !k.time.is_finite() || !k.value.is_finite() || !k.in_handle.finite() || !k.out_handle.finite()) {
            out.push("a curve's keys and handles are numbers".to_string());
        }
        if s.keys.windows(2).any(|w| w[1].time.partial_cmp(&w[0].time) != Some(std::cmp::Ordering::Greater)) {
            out.push("a curve's keys follow each other in time".to_string());
        }
        if s.keys.iter().any(|k| k.in_handle.time > 0.0 || k.out_handle.time < 0.0) {
            out.push("a key's in handle points back in time and its out handle forward".to_string());
        }
        let mut ids: Vec<u32> = s.keys.iter().map(|k| k.id).collect();
        ids.sort_unstable();
        if ids.windows(2).any(|w| w[0] == w[1]) {
            out.push("a curve's keys have ids of their own".to_string());
        }
        if ids.last().is_some_and(|&max| max >= s.next) {
            out.push("a curve's next id lies above every key's".to_string());
        }
        out
    }

    /// A key of `value` at `time`; a key already at that time takes the value and keeps its id. Returns the key's id;
    /// none for a time or value that is not a number.
    pub fn insert(&mut self, time: f64, value: f64) -> Option<u32> {
        if !time.is_finite() || !value.is_finite() {
            return None;
        }
        let keys = &mut self.stored.keys;
        let i = keys.partition_point(|k| k.time < time);
        if let Some(k) = keys.get_mut(i).filter(|k| k.time == time) {
            k.value = value;
            return Some(k.id);
        }
        let id = self.stored.next;
        self.stored.next = id.checked_add(1)?;
        keys.insert(i, Key { id, time, value, mode: Mode::default(), in_handle: Handle::FLAT, out_handle: Handle::FLAT });
        Some(id)
    }

    /// Removes the key; its id is not given again. False: no such key.
    pub fn remove(&mut self, id: u32) -> bool {
        let Some(i) = self.index(id) else { return false };
        self.stored.keys.remove(i);
        true
    }

    pub fn set_value(&mut self, id: u32, value: f64) -> bool {
        match self.index(id) {
            Some(i) if value.is_finite() => {
                self.stored.keys[i].value = value;
                true
            }
            _ => false,
        }
    }

    pub fn set_mode(&mut self, id: u32, mode: Mode) -> bool {
        let Some(i) = self.index(id) else { return false };
        self.stored.keys[i].mode = mode;
        true
    }

    /// Sets a key's handles; a handle pointing the wrong way in time is turned flat in time (its time 0, its value kept).
    pub fn set_handles(&mut self, id: u32, in_handle: Handle, out_handle: Handle) -> bool {
        let Some(i) = self.index(id) else { return false };
        if !in_handle.finite() || !out_handle.finite() {
            return false;
        }
        let k = &mut self.stored.keys[i];
        k.in_handle = Handle { time: in_handle.time.min(0.0), ..in_handle };
        k.out_handle = Handle { time: out_handle.time.max(0.0), ..out_handle };
        true
    }

    /// The handles of the way from key `i` to key `i + 1` as it is read: the first key's out handle and the second's in
    /// handle, shortened in proportion when together they reach further in time than the way is long. None: no such way.
    pub fn way_handles(&self, i: usize) -> Option<(Handle, Handle)> {
        let (a, b) = (self.stored.keys.get(i)?, self.stored.keys.get(i + 1)?);
        Some(limit(b.time - a.time, a.out_handle, b.in_handle))
    }

    /// The value at `time`; none for an empty curve or a time that is not a number.
    pub fn value_at(&self, time: f64) -> Option<f64> {
        let keys = &self.stored.keys;
        let (first, last) = (keys.first()?, keys.last()?);
        if time.is_nan() {
            return None;
        }
        if time <= first.time {
            return Some(first.value);
        }
        if time >= last.time {
            return Some(last.value);
        }
        let i = keys.partition_point(|k| k.time <= time) - 1;
        Some(way_at(&keys[i], &keys[i + 1], time))
    }
}

/// The value at `time` (between the two keys' times) on the way from key `a` to key `b`, by `a`'s mode and the two handles –
/// one way read alone, without a curve around it.
pub fn way_at(a: &Key, b: &Key, time: f64) -> f64 {
    let span = b.time - a.time;
    if span <= 0.0 {
        return b.value;
    }
    let u = (time - a.time) / span;
    match a.mode {
        Mode::Step => a.value,
        Mode::Linear => a.value + (b.value - a.value) * u,
        Mode::Ease => a.value + (b.value - a.value) * ease(u),
        Mode::Bezier => {
            let (o, n) = limit(span, a.out_handle, b.in_handle);
            let s = solve(o.time / span, 1.0 + n.time / span, u);
            bernstein(a.value, a.value + o.value, b.value + n.value, b.value, s)
        }
    }
}

/// slow out, slow in: 0 and 1 kept, flat at both ends (the quintic smootherstep)
pub fn ease(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * u * (u * (u * 6.0 - 15.0) + 10.0)
}

/// the handle limit of a way `span` long: out and in together reach at most `span` in time
fn limit(span: f64, out: Handle, inn: Handle) -> (Handle, Handle) {
    let reach = out.time - inn.time;
    if reach > span && reach > 0.0 {
        let k = span / reach;
        (out.scaled(k), inn.scaled(k))
    } else {
        (out, inn)
    }
}

fn bernstein(p0: f64, p1: f64, p2: f64, p3: f64, s: f64) -> f64 {
    let r = 1.0 - s;
    r * r * r * p0 + 3.0 * r * r * s * p1 + 3.0 * r * s * s * p2 + s * s * s * p3
}

/// The parameter `s` at which the way's time, a cubic from 0 to 1 through `x1` ≤ `x2` (both in 0..1, so it only rises),
/// reaches `u`: Newton's steps, kept inside a shrinking bracket.
fn solve(x1: f64, x2: f64, u: f64) -> f64 {
    let (mut lo, mut hi, mut s) = (0.0f64, 1.0f64, u);
    for _ in 0..64 {
        let x = bernstein(0.0, x1, x2, 1.0, s) - u;
        if x.abs() < 1e-12 {
            break;
        }
        if x > 0.0 {
            hi = s;
        } else {
            lo = s;
        }
        let r = 1.0 - s;
        let d = 3.0 * r * r * x1 + 6.0 * r * s * (x2 - x1) + 3.0 * s * s * (1.0 - x2);
        let next = s - x / d;
        s = if d > 1e-12 && next > lo && next < hi { next } else { 0.5 * (lo + hi) };
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// keys at 0, 1, 2 with values 0, 10, 4, all in `mode`
    fn three(mode: Mode) -> Curve {
        let mut c = Curve::new(TimeBase::Beats);
        for (t, v) in [(0.0, 0.0), (1.0, 10.0), (2.0, 4.0)] {
            let id = c.insert(t, v).unwrap();
            c.set_mode(id, mode);
        }
        c
    }

    #[test]
    fn every_mode_meets_its_keys_and_holds_outside() {
        for mode in Mode::ALL {
            let c = three(mode);
            assert_eq!(c.value_at(0.0), Some(0.0), "{mode:?}");
            assert_eq!(c.value_at(1.0), Some(10.0), "{mode:?}");
            assert_eq!(c.value_at(2.0), Some(4.0), "{mode:?}");
            assert_eq!(c.value_at(-3.0), Some(0.0), "{mode:?} before the first key");
            assert_eq!(c.value_at(7.5), Some(4.0), "{mode:?} after the last key");
        }
        assert_eq!(Curve::default().value_at(0.0), None);
        assert_eq!(three(Mode::Linear).value_at(f64::NAN), None);
    }

    #[test]
    fn step_holds_until_the_next_key() {
        let c = three(Mode::Step);
        assert_eq!(c.value_at(0.999), Some(0.0));
        assert_eq!(c.value_at(1.5), Some(10.0));
        assert_eq!(c.value_at(1.999_999), Some(10.0));
    }

    #[test]
    fn linear_goes_straight() {
        let c = three(Mode::Linear);
        assert!(near(c.value_at(0.25).unwrap(), 2.5));
        assert!(near(c.value_at(1.5).unwrap(), 7.0));
    }

    #[test]
    fn a_zero_length_way_is_finite() {
        for mode in Mode::ALL {
            let a = Key { id: 0, time: 1.0, value: 2.0, mode, in_handle: Handle::FLAT, out_handle: Handle::FLAT };
            let b = Key { id: 1, time: 1.0, value: 5.0, mode, in_handle: Handle::FLAT, out_handle: Handle::FLAT };
            assert_eq!(way_at(&a, &b, 1.0), 5.0, "{mode:?}");
        }
    }

    #[test]
    fn ease_is_slow_at_both_ends_and_halfway_at_half() {
        let c = three(Mode::Ease);
        assert!(near(c.value_at(0.5).unwrap(), 5.0));
        assert!(c.value_at(0.05).unwrap() < 0.5 * 0.05 * 10.0, "slow out of the key");
        assert!(10.0 - c.value_at(0.95).unwrap() < 0.5 * 0.05 * 10.0, "slow into the next");
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
    }

    #[test]
    fn bezier_with_straight_handles_is_linear() {
        // handles on the line from (0, 0) to (3, 3) at a third and two thirds: the straight way, evenly in time
        let mut c = Curve::new(TimeBase::Seconds);
        let a = c.insert(0.0, 0.0).unwrap();
        let b = c.insert(3.0, 3.0).unwrap();
        c.set_handles(a, Handle::FLAT, Handle::new(1.0, 1.0));
        c.set_handles(b, Handle::new(-1.0, -1.0), Handle::FLAT);
        for i in 0..=30 {
            let t = i as f64 * 0.1;
            assert!(near(c.value_at(t).unwrap(), t), "at {t}: {:?}", c.value_at(t));
        }
    }

    #[test]
    fn bezier_follows_its_handles() {
        // flat handles: an ease, halfway at half by symmetry
        let mut c = Curve::new(TimeBase::Seconds);
        let a = c.insert(0.0, 0.0).unwrap();
        let b = c.insert(2.0, 1.0).unwrap();
        c.set_handles(a, Handle::FLAT, Handle::new(0.5, 0.0));
        c.set_handles(b, Handle::new(-0.5, 0.0), Handle::FLAT);
        assert!(near(c.value_at(1.0).unwrap(), 0.5));
        assert!(c.value_at(0.2).unwrap() < 0.1, "flat out of the first key");
        // an out handle pointing up overshoots: the way rises above the next key before it settles
        c.set_handles(a, Handle::FLAT, Handle::new(0.6, 4.0));
        let peak = (1..20).map(|i| c.value_at(i as f64 * 0.1).unwrap()).fold(f64::MIN, f64::max);
        assert!(peak > 1.0, "overshoot {peak}");
        // the value at a time inside the way matches the Bezier's point whose time is that time
        let (o, n) = c.way_handles(0).unwrap();
        for s in [0.1, 0.37, 0.5, 0.81] {
            let t = bernstein(0.0, o.time, 2.0 + n.time, 2.0, s);
            let v = bernstein(0.0, o.value, 1.0 + n.value, 1.0, s);
            assert!((c.value_at(t).unwrap() - v).abs() < 1e-9, "s {s}");
        }
    }

    #[test]
    fn handles_are_limited_to_their_way() {
        let mut c = Curve::new(TimeBase::Seconds);
        let a = c.insert(0.0, 0.0).unwrap();
        let b = c.insert(1.0, 1.0).unwrap();
        // together 3 s on a 1 s way: both shortened to a third, slopes kept
        c.set_handles(a, Handle::FLAT, Handle::new(2.0, 1.0));
        c.set_handles(b, Handle::new(-1.0, 0.0), Handle::FLAT);
        let (o, n) = c.way_handles(0).unwrap();
        assert!(near(o.time, 2.0 / 3.0) && near(o.value, 1.0 / 3.0), "{o:?}");
        assert!(near(n.time, -1.0 / 3.0) && near(n.value, 0.0), "{n:?}");
        assert!(near(o.time - n.time, 1.0));
        // the stored handles stay as set
        assert_eq!(c.key(a).unwrap().out_handle, Handle::new(2.0, 1.0));
        // one value per time: the curve never runs back in time, so it is read without a jump
        let mut last = c.value_at(0.0).unwrap();
        for i in 1..=1000 {
            let v = c.value_at(i as f64 * 0.001).unwrap();
            assert!((v - last).abs() < 0.02, "a jump at {i}: {last} → {v}");
            last = v;
        }
        // within the limit nothing changes
        c.set_handles(a, Handle::FLAT, Handle::new(0.4, 0.2));
        c.set_handles(b, Handle::new(-0.6, 0.0), Handle::FLAT);
        assert_eq!(c.way_handles(0), Some((Handle::new(0.4, 0.2), Handle::new(-0.6, 0.0))));
        // a handle pointing the wrong way is turned flat in time
        c.set_handles(b, Handle::new(0.5, 2.0), Handle::new(-0.5, 2.0));
        assert_eq!(c.key(b).unwrap().in_handle, Handle::new(0.0, 2.0));
        assert_eq!(c.key(b).unwrap().out_handle, Handle::new(0.0, 2.0));
        assert!(!c.set_handles(b, Handle::new(f64::NAN, 0.0), Handle::FLAT));
        assert_eq!(c.way_handles(1), None);
    }

    #[test]
    fn modes_are_per_way_from_the_key_before() {
        let mut c = three(Mode::Linear);
        let first = c.keys()[0].id;
        c.set_mode(first, Mode::Step);
        assert_eq!(c.value_at(0.5), Some(0.0), "step from the first key");
        assert!(near(c.value_at(1.5).unwrap(), 7.0), "linear from the second");
    }

    #[test]
    fn keys_keep_their_ids() {
        let mut c = Curve::new(TimeBase::Seconds);
        let a = c.insert(2.0, 1.0).unwrap();
        let b = c.insert(0.0, 5.0).unwrap();
        assert_eq!(c.keys().iter().map(|k| k.id).collect::<Vec<_>>(), [b, a], "in time order");
        assert_eq!(c.insert(2.0, 9.0), Some(a), "a key at the same time keeps its id");
        assert_eq!(c.key(a).unwrap().value, 9.0);
        assert!(c.remove(a));
        assert!(!c.remove(a));
        let d = c.insert(2.0, 1.0).unwrap();
        assert!(d != a && d != b, "a removed key's id is not given again");
        assert_eq!(c.insert(f64::INFINITY, 0.0), None);
        assert!(!c.set_value(d, f64::NAN));
        assert!(c.set_value(d, 3.0));
    }

    #[test]
    fn round_trips_through_its_stored_form() {
        let mut c = three(Mode::Bezier);
        let id = c.keys()[1].id;
        c.set_handles(id, Handle::new(-0.25, 1.5), Handle::new(0.3, -2.0));
        c.set_mode(c.keys()[0].id, Mode::Step);
        c.set_mode(c.keys()[2].id, Mode::Ease);
        c.remove(c.keys()[2].id);
        c.insert(2.5, 1.0);
        let text = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Curve>(&text).unwrap(), c, "{text}");
        assert!(text.contains("\"time\":\"beats\"") && text.contains("\"in\":[-0.25,1.5]") && text.contains("\"out\":[0.3,-2.0]"), "{text}");
        assert!(text.contains("\"next\":4"), "{text}");
        // the scene format's other store, TOML
        let toml_text = toml::to_string(&c).unwrap();
        assert_eq!(toml::from_str::<Curve>(&toml_text).unwrap(), c, "{toml_text}");
        // flat handles and the defaults may be left out
        let short: Curve = serde_json::from_str(r#"{"next":1,"key":[{"id":0,"time":0,"value":2}]}"#).unwrap();
        assert_eq!(short.time_base(), TimeBase::Seconds);
        assert_eq!(short.keys()[0].mode, Mode::Bezier);
        assert_eq!(serde_json::from_str::<Curve>("{}").unwrap(), Curve::default());
    }

    #[test]
    fn a_malformed_stored_curve_is_refused_with_words() {
        let bad = [
            (r#"{"next":2,"key":[{"id":0,"time":1,"value":0},{"id":1,"time":0,"value":0}]}"#, "follow each other"),
            (r#"{"next":2,"key":[{"id":0,"time":0,"value":0},{"id":1,"time":0,"value":0}]}"#, "follow each other"),
            (r#"{"next":2,"key":[{"id":1,"time":0,"value":0},{"id":1,"time":1,"value":0}]}"#, "ids of their own"),
            (r#"{"next":1,"key":[{"id":1,"time":0,"value":0}]}"#, "next id"),
            (r#"{"next":1,"key":[{"id":0,"time":0,"value":0,"in":[0.5,0]}]}"#, "points back"),
            (r#"{"next":1,"key":[{"id":0,"time":0,"value":0,"out":[-0.5,0]}]}"#, "points back"),
            (r#"{"next":1,"key":[{"id":0,"time":0,"value":0,"mode":"cubic"}]}"#, "unknown variant"),
            (r#"{"next":1,"keys":[]}"#, "unknown field"),
        ];
        for (text, words) in bad {
            let e = serde_json::from_str::<Curve>(text).unwrap_err().to_string();
            assert!(e.contains(words), "{text}: {e}");
        }
    }

    #[cfg(feature = "schema")]
    #[test]
    fn its_schema_is_the_stored_form() {
        let text = serde_json::to_string(&schemars::schema_for!(Curve)).unwrap();
        assert!(text.contains("\"key\"") && text.contains("\"next\"") && text.contains("\"bezier\""), "{text}");
    }

    #[test]
    fn its_times_are_a_unit_of_the_catalogue() {
        assert_eq!(TimeBase::Beats.unit(), Unit::Beats);
        assert_eq!(TimeBase::Bars.unit(), Unit::Bars);
        assert_eq!(TimeBase::Seconds.unit(), Unit::Seconds);
    }
}
