//! The curve's tools: Normalise, Reduce, Smooth, Retime (and Rebase, Retime between time bases). Each one is pure: it
//! takes a curve and gives a new one, on the whole curve or on a selection of key ids. A key that stays keeps its id;
//! a removed key's id is not given again. A parameter or a selection that does not fit is refused with words.
use super::{way_at, Curve, Key, TimeBase};
use crate::units::{convert, Refs};

/// which keys a tool works on
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Selection<'a> {
    All,
    Ids(&'a [u32]),
}

/// the selected keys' indices in time order; an id the curve lacks is refused
fn picked(c: &Curve, sel: Selection) -> Result<Vec<usize>, String> {
    match sel {
        Selection::All => Ok((0..c.keys().len()).collect()),
        Selection::Ids(ids) => {
            let mut out = Vec::with_capacity(ids.len());
            for id in ids {
                out.push(c.index(*id).ok_or_else(|| format!("the curve has no key {id}"))?);
            }
            out.sort_unstable();
            out.dedup();
            Ok(out)
        }
    }
}

fn number(v: f64, what: &str) -> Result<f64, String> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(format!("{what} is a number"))
    }
}

/// Normalise: the selected keys' values moved linearly from their lowest and highest onto `lo` and `hi` (`lo` above `hi`
/// turns them upside down); their handles' values scale with them. Keys of one value all go to the middle of the range.
pub fn normalise(c: &Curve, sel: Selection, lo: f64, hi: f64) -> Result<Curve, String> {
    let (lo, hi) = (number(lo, "a range's low end")?, number(hi, "a range's high end")?);
    let idx = picked(c, sel)?;
    let mut out = c.clone();
    let keys = &mut out.stored.keys;
    let values = idx.iter().map(|&i| keys[i].value);
    let (min, max) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    if idx.is_empty() {
        return Ok(out);
    }
    if max == min {
        for &i in &idx {
            keys[i].value = 0.5 * (lo + hi);
        }
        return Ok(out);
    }
    let k = (hi - lo) / (max - min);
    for &i in &idx {
        let key = &mut keys[i];
        key.value = lo + (key.value - min) * k;
        key.in_handle.value *= k;
        key.out_handle.value *= k;
    }
    Ok(out)
}

/// Reduce: the fewest keys that keep the curve within `tolerance` (in its values) of what it was – a recorded take to a few
/// keys. In each run of selected keys that follow each other, the run's ends stay; of the keys between, one stays where
/// leaving it out would move the curve more than the tolerance, measured on the way that would replace it (its first key's
/// mode and handles) at the keys' times and inside the ways (Ramer–Douglas–Peucker over time). The keys kept are unchanged.
pub fn reduce(c: &Curve, sel: Selection, tolerance: f64) -> Result<Curve, String> {
    let tol = number(tolerance, "a tolerance")?;
    if tol < 0.0 {
        return Err("a tolerance is not below zero".to_string());
    }
    let idx = picked(c, sel)?;
    let keys = c.keys();
    let mut keep = vec![true; keys.len()];
    for run in idx.chunk_by(|a, b| b == &(a + 1)) {
        let (first, last) = (run[0], run[run.len() - 1]);
        if last < first + 2 {
            continue;
        }
        for k in &mut keep[first + 1..last] {
            *k = false;
        }
        let mut todo = vec![(first, last)];
        while let Some((a, b)) = todo.pop() {
            if b <= a + 1 {
                continue;
            }
            if let Some(m) = worst(c, a, b, tol) {
                keep[m] = true;
                todo.push((a, m));
                todo.push((m, b));
            }
        }
    }
    let mut out = c.clone();
    let mut i = 0;
    out.stored.keys.retain(|_| {
        i += 1;
        keep[i - 1]
    });
    Ok(out)
}

/// The key between `a` and `b` that must stay when the way from `a` straight to `b` strays more than `tol` from the curve;
/// none when it does not.
fn worst(c: &Curve, a: usize, b: usize, tol: f64) -> Option<usize> {
    let keys = c.keys();
    let (ka, kb) = (&keys[a], &keys[b]);
    let off = |t: f64| (c.value_at(t).unwrap_or(0.0) - way_at(ka, kb, t)).abs();
    let (mut at, mut most) = (None, tol);
    for (m, key) in keys.iter().enumerate().take(b).skip(a + 1) {
        let e = off(key.time);
        if e > most {
            (at, most) = (Some(m), e);
        }
    }
    // inside the ways too (an overshoot between keys): the key nearer in time to the worst point stays
    for m in a..b {
        let (t0, t1) = (keys[m].time, keys[m + 1].time);
        for q in 1..=8 {
            let f = q as f64 / 9.0;
            let e = off(t0 + (t1 - t0) * f);
            if e > most {
                let near = if f <= 0.5 { m } else { m + 1 };
                let near = near.clamp(a + 1, b - 1);
                (at, most) = (Some(near), e);
            }
        }
    }
    at
}

/// Smooth: each selected key's value becomes the mean of the values around it, weighted by a triangle `width` long to each
/// side in the curve's time (a key at the edge of the triangle weighs nothing). Every key's value counts, selected or not,
/// as it was before; the curve's first and last key keep theirs, so a move starts and ends where it did.
pub fn smooth(c: &Curve, sel: Selection, width: f64) -> Result<Curve, String> {
    let width = number(width, "a width")?;
    if width <= 0.0 {
        return Err("a width is above zero".to_string());
    }
    let idx = picked(c, sel)?;
    let keys = c.keys();
    let mut out = c.clone();
    let last = keys.len().saturating_sub(1);
    for &i in idx.iter().filter(|&&i| i != 0 && i != last) {
        let t = keys[i].time;
        let (mut sum, mut weight) = (0.0, 0.0);
        for k in keys.iter().filter(|k| (k.time - t).abs() < width) {
            let w = 1.0 - (k.time - t).abs() / width;
            sum += w * k.value;
            weight += w;
        }
        out.stored.keys[i].value = sum / weight;
    }
    Ok(out)
}

/// Retime: the selected keys' times stretched by `scale` around the first selected key's time, then moved by `offset`; their
/// handles' times stretch with them. Refused when it would turn the keys' order or bring two onto one time.
pub fn retime(c: &Curve, sel: Selection, scale: f64, offset: f64) -> Result<Curve, String> {
    let (scale, offset) = (number(scale, "a time scale")?, number(offset, "a time offset")?);
    if scale <= 0.0 {
        return Err("a time scale is above zero".to_string());
    }
    let idx = picked(c, sel)?;
    let Some(&first) = idx.first() else { return Ok(c.clone()) };
    let pivot = c.keys()[first].time;
    let mut out = c.clone();
    for &i in &idx {
        let k = &mut out.stored.keys[i];
        k.time = pivot + (k.time - pivot) * scale + offset;
        k.in_handle.time *= scale;
        k.out_handle.time *= scale;
    }
    checked(out, "a retime keeps the keys in their order, each on a time of its own")
}

/// Rebase: the whole curve's times in another time base (a curve has one): seconds and beats need the tempo in `refs`, beats
/// and bars only the beats a bar (its default when not known). The key and handle times convert; values stay.
pub fn rebase(c: &Curve, to: TimeBase, refs: &Refs) -> Result<Curve, String> {
    let from = c.time_base();
    let on_clock = |b: TimeBase| b != TimeBase::Seconds;
    // between beats and bars the tempo cancels out: any tempo converts them alike
    let refs = if on_clock(from) && on_clock(to) && refs.bpm.is_none() { Refs { bpm: Some(60.0), ..*refs } } else { *refs };
    let k = convert(1.0, from.unit(), to.unit(), &refs).ok_or_else(|| format!("{from:?} to {to:?} needs the tempo"))?;
    let mut out = c.clone();
    out.stored.time = to;
    for key in &mut out.stored.keys {
        scale_time(key, k);
    }
    checked(out, "a rebase keeps the keys apart in time")
}

fn scale_time(key: &mut Key, k: f64) {
    key.time *= k;
    key.in_handle.time *= k;
    key.out_handle.time *= k;
}

fn checked(c: Curve, words: &str) -> Result<Curve, String> {
    if c.problems().is_empty() {
        Ok(c)
    } else {
        Err(words.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::{Handle, Mode};

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn curve(base: TimeBase, mode: Mode, points: &[(f64, f64)]) -> Curve {
        let mut c = Curve::new(base);
        for &(t, v) in points {
            let id = c.insert(t, v).unwrap();
            c.set_mode(id, mode);
        }
        c
    }

    fn values(c: &Curve) -> Vec<f64> {
        c.keys().iter().map(|k| k.value).collect()
    }

    fn times(c: &Curve) -> Vec<f64> {
        c.keys().iter().map(|k| k.time).collect()
    }

    fn ids(c: &Curve) -> Vec<u32> {
        c.keys().iter().map(|k| k.id).collect()
    }

    #[test]
    fn normalise_maps_the_values_onto_the_range() {
        let mut c = curve(TimeBase::Seconds, Mode::Bezier, &[(0.0, 2.0), (1.0, 6.0), (2.0, 4.0)]);
        c.set_handles(1, Handle::new(-0.2, 1.0), Handle::new(0.2, -2.0));
        let n = normalise(&c, Selection::All, 0.0, 1.0).unwrap();
        assert_eq!(values(&n), [0.0, 1.0, 0.5]);
        assert_eq!(n.key(1).unwrap().in_handle, Handle::new(-0.2, 0.25));
        assert_eq!(n.key(1).unwrap().out_handle, Handle::new(0.2, -0.5));
        assert_eq!(ids(&n), ids(&c));
        // upside down
        assert_eq!(values(&normalise(&c, Selection::All, 10.0, -10.0).unwrap()), [10.0, -10.0, 0.0]);
        // a selection: only its keys, by their own lowest and highest
        let s = normalise(&c, Selection::Ids(&[1, 2]), 0.0, 100.0).unwrap();
        assert_eq!(values(&s), [2.0, 100.0, 0.0]);
        // one value: the middle
        assert_eq!(values(&normalise(&c, Selection::Ids(&[0]), 4.0, 8.0).unwrap()), [6.0, 6.0, 4.0]);
        assert!(normalise(&c, Selection::Ids(&[9]), 0.0, 1.0).unwrap_err().contains("no key 9"));
        assert!(normalise(&c, Selection::All, f64::NAN, 1.0).is_err());
        assert_eq!(normalise(&c, Selection::Ids(&[]), 0.0, 1.0).unwrap(), c);
    }

    #[test]
    fn reduce_drops_keys_on_the_way_and_keeps_corners() {
        // a ramp up, a corner, a ramp down: only the three corners stay
        let pts: Vec<(f64, f64)> = (0..=10).map(|i| (i as f64, if i <= 5 { i as f64 } else { 10.0 - i as f64 })).collect();
        let c = curve(TimeBase::Seconds, Mode::Linear, &pts);
        let r = reduce(&c, Selection::All, 0.01).unwrap();
        assert_eq!(ids(&r), [0, 5, 10]);
        assert_eq!(values(&r), [0.0, 5.0, 0.0]);
        // a wide tolerance takes the corner too
        assert_eq!(ids(&reduce(&c, Selection::All, 5.0).unwrap()), [0, 10]);
        // a selection: only between its ends, the rest untouched
        let s = reduce(&c, Selection::Ids(&[1, 2, 3, 4]), 0.01).unwrap();
        assert_eq!(ids(&s), [0, 1, 4, 5, 6, 7, 8, 9, 10]);
        // the next id stays: a removed key's id is not given again
        let mut r = r;
        assert_eq!(r.insert(2.5, 0.0), Some(11));
        assert!(reduce(&c, Selection::All, -1.0).is_err());
    }

    #[test]
    fn reduce_keeps_a_dense_recorded_take_within_the_tolerance() {
        // a take at 60 poses a second over 4 s: a slow swing with a quick wobble, keyed linear
        let pts: Vec<(f64, f64)> = (0..=240)
            .map(|i| {
                let t = i as f64 / 60.0;
                (t, 2.0 * (t * 1.3).sin() + 0.3 * (t * 7.0).sin())
            })
            .collect();
        let c = curve(TimeBase::Seconds, Mode::Linear, &pts);
        for tol in [0.001, 0.01, 0.05] {
            let r = reduce(&c, Selection::All, tol).unwrap();
            for i in 0..=4000 {
                let t = i as f64 * 0.001;
                let e = (r.value_at(t).unwrap() - c.value_at(t).unwrap()).abs();
                assert!(e <= tol + 1e-12, "tol {tol}: {e} at {t}");
            }
            assert!(r.keys().iter().all(|k| c.key(k.id) == Some(k)), "the keys kept are unchanged");
            assert!(r.problems().is_empty());
            if tol >= 0.01 {
                assert!(r.keys().len() <= 241 / 4, "tol {tol}: {} keys", r.keys().len());
            }
        }
        // 241 poses to 25 keys at 5 cm of a 2 m swing
        assert_eq!(reduce(&c, Selection::All, 0.05).unwrap().keys().len(), 25);
    }

    #[test]
    fn reduce_measures_on_the_curve_between_keys_too() {
        // eased keys: an eased way from the first to the last is not the same curve, so the middle stays
        let c = curve(TimeBase::Seconds, Mode::Ease, &[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)]);
        assert_eq!(ids(&reduce(&c, Selection::All, 0.01).unwrap()), [0, 1, 2]);
        // a step that holds what the next way would have held
        let s = curve(TimeBase::Seconds, Mode::Step, &[(0.0, 1.0), (1.0, 1.0), (2.0, 3.0)]);
        assert_eq!(ids(&reduce(&s, Selection::All, 0.0).unwrap()), [0, 2]);
    }

    #[test]
    fn reduce_keeps_dense_ease_and_bezier_curves_within_the_tolerance() {
        let pts: Vec<(f64, f64)> = (0..=80)
            .map(|i| {
                let t = i as f64 / 20.0;
                (t, 2.0 * (t * 1.3).sin() + 0.3 * (t * 7.0).sin())
            })
            .collect();
        for mode in [Mode::Ease, Mode::Bezier] {
            let mut c = curve(TimeBase::Seconds, mode, &pts);
            if mode == Mode::Bezier {
                for i in 0..pts.len() {
                    let before = i.saturating_sub(1);
                    let after = (i + 1).min(pts.len() - 1);
                    let slope = (pts[after].1 - pts[before].1) / (pts[after].0 - pts[before].0);
                    let back = if i == 0 { 0.0 } else { (pts[i].0 - pts[i - 1].0) / 3.0 };
                    let ahead = if i + 1 == pts.len() { 0.0 } else { (pts[i + 1].0 - pts[i].0) / 3.0 };
                    let id = c.keys()[i].id;
                    c.set_handles(id, Handle::new(-back, -slope * back), Handle::new(ahead, slope * ahead));
                }
            }
            let tol = 0.01;
            let r = reduce(&c, Selection::All, tol).unwrap();
            assert!(r.keys().len() < c.keys().len(), "{mode:?}: keys left out");
            for i in 0..=1600 {
                let t = i as f64 * 0.0025;
                let e = (r.value_at(t).unwrap() - c.value_at(t).unwrap()).abs();
                assert!(e <= tol + 1e-9, "{mode:?} tol {tol}: {e} at {t}");
            }
        }
    }

    #[test]
    fn smooth_takes_the_mean_around_each_key() {
        let c = curve(TimeBase::Beats, Mode::Linear, &[(0.0, 0.0), (1.0, 10.0), (2.0, 0.0), (3.0, 10.0), (4.0, 0.0)]);
        let s = smooth(&c, Selection::All, 1.5).unwrap();
        let v = values(&s);
        for (a, b) in v.iter().zip([0.0, 6.0, 4.0, 6.0, 0.0]) {
            assert!(near(*a, b), "{v:?}");
        }
        assert_eq!(ids(&s), ids(&c));
        assert_eq!(times(&s), times(&c));
        // a selection: only its keys move, the others still count
        let one = smooth(&c, Selection::Ids(&[2]), 1.5).unwrap();
        assert_eq!(values(&one)[1], 10.0);
        assert!(near(values(&one)[2], 4.0));
        // a straight line stays straight inside
        let line = curve(TimeBase::Seconds, Mode::Linear, &[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0), (3.0, 3.0)]);
        assert_eq!(values(&smooth(&line, Selection::All, 2.0).unwrap()), [0.0, 1.0, 2.0, 3.0]);
        // a width narrower than the keys lie apart changes nothing
        assert_eq!(smooth(&c, Selection::All, 1.0).unwrap(), c);
        assert!(smooth(&c, Selection::All, 0.0).is_err());
    }

    #[test]
    fn retime_stretches_and_moves() {
        let mut c = curve(TimeBase::Seconds, Mode::Bezier, &[(1.0, 0.0), (2.0, 5.0), (4.0, 1.0)]);
        c.set_handles(1, Handle::new(-0.5, 1.0), Handle::new(0.25, 0.0));
        let r = retime(&c, Selection::All, 2.0, 0.5).unwrap();
        assert_eq!(times(&r), [1.5, 3.5, 7.5]);
        assert_eq!(r.key(1).unwrap().in_handle, Handle::new(-1.0, 1.0));
        assert_eq!(r.key(1).unwrap().out_handle, Handle::new(0.5, 0.0));
        assert_eq!(values(&r), values(&c));
        assert_eq!(ids(&r), ids(&c));
        // the same shape, slower: the value at a stretched time is the value at the old one
        assert!(near(r.value_at(1.5 + 2.0 * 1.3).unwrap(), c.value_at(1.0 + 1.3).unwrap()));
        // a selection moves between its neighbours
        assert_eq!(times(&retime(&c, Selection::Ids(&[1]), 1.0, 1.5).unwrap()), [1.0, 3.5, 4.0]);
        assert!(retime(&c, Selection::Ids(&[1]), 1.0, 2.0).unwrap_err().contains("order"));
        assert!(retime(&c, Selection::Ids(&[1]), 1.0, -3.0).is_err());
        assert!(retime(&c, Selection::All, 0.0, 0.0).is_err());
        assert!(retime(&c, Selection::All, -1.0, 0.0).is_err());
    }

    #[test]
    fn rebase_converts_between_time_bases() {
        let mut c = curve(TimeBase::Seconds, Mode::Bezier, &[(0.0, 0.0), (1.0, 1.0), (3.0, 2.0)]);
        c.set_handles(1, Handle::new(-0.5, 0.0), Handle::new(0.5, 0.0));
        let tempo = Refs { bpm: Some(120.0), per_bar: Some(4), ..Refs::default() };
        let beats = rebase(&c, TimeBase::Beats, &tempo).unwrap();
        assert_eq!(beats.time_base(), TimeBase::Beats);
        assert_eq!(times(&beats), [0.0, 2.0, 6.0]);
        assert_eq!(beats.key(1).unwrap().out_handle, Handle::new(1.0, 0.0));
        let bars = rebase(&beats, TimeBase::Bars, &tempo).unwrap();
        assert_eq!(times(&bars), [0.0, 0.5, 1.5]);
        // beats and bars need no tempo; three beats a bar when it says so
        let waltz = Refs { per_bar: Some(3), ..Refs::default() };
        let w = times(&rebase(&beats, TimeBase::Bars, &waltz).unwrap());
        assert!(w.iter().zip([0.0, 2.0 / 3.0, 2.0]).all(|(a, b)| near(*a, b)), "{w:?}");
        assert_eq!(times(&rebase(&beats, TimeBase::Bars, &Refs::default()).unwrap()), [0.0, 0.5, 1.5]);
        // seconds and beats do
        assert!(rebase(&c, TimeBase::Beats, &Refs::default()).unwrap_err().contains("tempo"));
        // there and back
        let back = rebase(&bars, TimeBase::Seconds, &tempo).unwrap();
        assert!(times(&back).iter().zip(times(&c)).all(|(a, b)| near(*a, b)));
        assert_eq!(ids(&back), ids(&c));
    }
}
