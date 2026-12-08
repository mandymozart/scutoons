//! The last camera pictures, so that a pose is drawn with the picture it was computed from. The tracker answers a frame or
//! more after it read it; the newest picture would swim against the pose. A pose without its picture is dropped, never
//! kept waiting.

/// The pictures kept: the tracker's frames on their way, and the one on screen.
pub const SLOTS: usize = 5;
/// Two readings of the camera's clock within this are the same picture (ms): under half a frame at 60 pictures a second.
const SAME_MS: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    /// the camera's clock (ms)
    pub time: f64,
    /// when the camera took it, on the page's clock (ms); none: the browser does not say
    pub taken: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Ring {
    slots: [Option<Picture>; SLOTS],
    newest: Option<usize>,
    shown: Option<usize>,
    /// the tracker's textures: which one holds the picture of which time
    textures: Vec<(u32, f64)>,
}

/// A pose's picture: its slot, and how far it lies from what the pose was computed from (ms).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Match {
    pub slot: usize,
    pub skew: f64,
    /// how far behind the newest picture the pose is (ms)
    pub behind: f64,
}

impl Ring {
    /// The slot a picture goes into; none: it is the newest one already. Never the slot on screen.
    pub fn offer(&mut self, picture: Picture) -> Option<usize> {
        if self.newest().is_some_and(|p| p.time == picture.time) {
            return None;
        }
        let time = |i: &usize| self.slots[*i].map_or(f64::NEG_INFINITY, |p| p.time);
        let slot = (0..SLOTS).filter(|i| Some(*i) != self.shown).min_by(|a, b| time(a).total_cmp(&time(b)))?;
        self.slots[slot] = Some(picture);
        self.newest = Some(slot);
        Some(slot)
    }

    /// the tracker read the picture of `time` into its texture
    pub fn filled(&mut self, texture: u32, time: f64) {
        match self.textures.iter_mut().find(|(t, _)| *t == texture) {
            Some(t) => t.1 = time,
            None => self.textures.push((texture, time)),
        }
    }

    /// the camera's clock of the picture the tracker's texture holds
    pub fn time(&self, texture: u32) -> Option<f64> {
        self.textures.iter().find(|(t, _)| *t == texture).map(|(_, time)| *time)
    }

    /// the picture the tracker's texture holds
    pub fn find(&self, texture: u32) -> Option<Match> {
        let time = self.time(texture)?;
        let off = |p: &Picture| (p.time - time).abs();
        let (slot, picture) = self.slots.iter().enumerate().filter_map(|(i, p)| Some((i, (*p)?))).min_by(|a, b| off(&a.1).total_cmp(&off(&b.1)))?;
        (off(&picture) < SAME_MS).then(|| Match { slot, skew: off(&picture), behind: self.newest().map_or(0.0, |n| n.time - time) })
    }

    pub fn newest(&self) -> Option<Picture> {
        self.newest.and_then(|i| self.slots[i])
    }

    pub fn newest_slot(&self) -> Option<usize> {
        self.newest
    }

    pub fn show(&mut self, slot: usize) {
        self.shown = Some(slot);
    }

    pub fn shown(&self) -> Option<(usize, Picture)> {
        self.shown.and_then(|i| Some((i, self.slots[i]?)))
    }

    /// another camera, or another size of its pictures
    pub fn clear(&mut self) {
        *self = Ring::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(time: f64) -> Picture {
        Picture { time, taken: None }
    }

    /// pictures every 33 ms, read into three textures in turn, each answered `late` pictures later
    fn run(late: usize) -> Vec<Match> {
        let (mut ring, mut out) = (Ring::default(), Vec::new());
        for i in 0..40usize {
            if i >= late {
                if let Some(m) = ring.find(((i - late) % 4) as u32) {
                    assert_eq!(ring.slots[m.slot], Some(at((i - late) as f64 * 33.0)), "the pose's own picture");
                    ring.show(m.slot);
                    out.push(m);
                }
            }
            ring.offer(at(i as f64 * 33.0)).expect("a new picture");
            ring.filled((i % 4) as u32, i as f64 * 33.0);
        }
        out
    }

    #[test]
    fn a_pose_gets_the_picture_it_was_computed_from() {
        for late in 1..=3 {
            let m = run(late);
            assert_eq!(m.len(), 40 - late, "{late} late: none dropped");
            assert!(m.iter().all(|m| m.skew == 0.0 && m.behind == (late - 1) as f64 * 33.0));
        }
    }

    #[test]
    fn the_same_picture_is_taken_once() {
        let mut ring = Ring::default();
        assert!(ring.offer(at(10.0)).is_some());
        assert_eq!(ring.offer(at(10.0)), None);
    }

    #[test]
    fn the_picture_on_screen_is_not_written_over() {
        let mut ring = Ring::default();
        let first = ring.offer(at(0.0)).unwrap();
        ring.show(first);
        for i in 1..20 {
            assert_ne!(ring.offer(at(i as f64 * 33.0)), Some(first));
        }
        assert_eq!(ring.shown(), Some((first, at(0.0))));
    }

    #[test]
    fn a_pose_whose_picture_is_gone_or_unknown_has_none() {
        let mut ring = Ring::default();
        ring.offer(at(0.0));
        assert_eq!(ring.find(7), None, "a texture never filled");
        ring.filled(7, 33.0);
        assert_eq!(ring.find(7), None, "the browser moved on before the deck took that picture");
        ring.filled(7, 3.0);
        assert_eq!(ring.find(7).map(|m| m.skew), Some(3.0), "a clock read twice, a little apart");
    }
}
