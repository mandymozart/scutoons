//! The DMX input adapter (#1213): channel-level packets of routed input universes → the universe state and live
//! `dmx.cross` events. The universe number is device-layer routing: it is handed in with each packet and carried as a
//! prop for filtering, never written into a rig address (`dmx:ch<n>` stays the channel only).
//!
//! A watch is `(universe, channel, threshold)` in DMX levels. A packet first updates the latest-value universe state;
//! when a watched channel changes side of its threshold, the watch pushes one trigger at `Time::Now`. Both directions
//! are crossings (`cross`, not `rise`): the event's `value` tells them apart (`value >= threshold` went up, the rest
//! went down). Repeating a level on the same side fires nothing.
use crate::event::Event;
use crate::names::{Names, Sym};
use protocol::DmxMessage;
use std::collections::HashMap;
use std::fmt;

/// channels in one DMX512 universe
pub const CHANNELS: usize = 512;
/// the threshold-crossing event's name; receivers route on this one name
pub const CROSS: &str = "dmx.cross";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmxError {
    /// channels are numbered 1 … 512
    Channel(u64),
    /// a range starting at `ch` runs past channel 512
    Range { ch: u64, len: usize },
}

impl fmt::Display for DmxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DmxError::Channel(ch) => write!(f, "dmx channel {ch} is outside 1…{CHANNELS}"),
            DmxError::Range { ch, len } => write!(
                f,
                "dmx range from channel {ch} with {len} values runs past {CHANNELS}"
            ),
        }
    }
}

impl std::error::Error for DmxError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Watch {
    id: u64,
    /// the routed universe it hears; None = every routed universe (a spore that makes no suggestion)
    universe: Option<u16>,
    ch: u16,
    threshold: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Universe {
    values: [u8; CHANNELS],
}

impl Default for Universe {
    fn default() -> Self {
        // a DMX line with nothing sent yet is black
        Universe {
            values: [0; CHANNELS],
        }
    }
}

/// A channel as a reader sees it: its latest level and whether any source frame has arrived. Before the first frame
/// the level reads as zero and `connected` is false (#1213: nothing connected is said, never mistaken for a live zero).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelState {
    pub value: u8,
    pub connected: bool,
}

/// Latest DMX input levels per universe, plus the threshold watches that make events. The adapter is control-thread
/// state: the platform / bridge resolves which routed universe an inbound packet belongs to and calls `feed`.
pub struct Dmx {
    cross: Sym,
    universe_key: Sym,
    ch_key: Sym,
    value_key: Sym,
    threshold_key: Sym,
    universes: HashMap<u16, Universe>,
    /// channel index → the routed universe whose newest frame carried it (an open reader follows the newest frame);
    /// u16::MAX = no frame yet. A fixed array: the input path never allocates after the adapter is built.
    latest: Box<[u16; 512]>,
    watches: Vec<Watch>,
    next_watch: u64,
    source: Option<String>,
}

fn check_range(ch: u64, len: usize) -> Result<usize, DmxError> {
    if !(1..=CHANNELS as u64).contains(&ch) {
        return Err(DmxError::Channel(ch));
    }
    if len > CHANNELS || ch - 1 + len as u64 > CHANNELS as u64 {
        return Err(DmxError::Range { ch, len });
    }
    Ok((ch - 1) as usize)
}

fn valid_ch(ch: u16) -> bool {
    (1..=CHANNELS as u16).contains(&ch)
}

fn above(value: u8, threshold: u8) -> bool {
    value >= threshold
}

impl Dmx {
    /// `source`: where the packets come from (`dmx-artnet:lights`); it is metadata on the events, not address grammar.
    pub fn new(names: &mut Names, source: Option<&str>) -> Dmx {
        let cross = names.event(CROSS).expect("a name");
        let mut key = |k: &str| names.key(k).expect("plain words");
        Dmx {
            cross,
            universe_key: key("universe"),
            ch_key: key("ch"),
            value_key: key("value"),
            threshold_key: key("threshold"),
            universes: HashMap::new(),
            latest: Box::new([u16::MAX; 512]),
            watches: Vec::new(),
            next_watch: 1,
            source: source.map(str::to_string),
        }
    }

    /// Watch one channel of one routed universe at `threshold` (a DMX level, 0 … 255). The answer is the watch's id
    /// for `unwatch`; asking for the same watch again returns its existing id rather than a duplicate event source.
    pub fn watch(&mut self, universe: u16, ch: u16, threshold: u8) -> Result<u64, DmxError> {
        self.watch_routed(Some(universe), ch, threshold)
    }

    /// `watch` with the routed universe open (`None`): a spore that makes no universe suggestion hears the channel of
    /// whichever input universes the device layer routes to the core. The universe number itself stays routing metadata.
    pub fn watch_routed(&mut self, universe: Option<u16>, ch: u16, threshold: u8) -> Result<u64, DmxError> {
        if !valid_ch(ch) {
            return Err(DmxError::Channel(u64::from(ch)));
        }
        if let Some(w) = self
            .watches
            .iter()
            .find(|w| w.universe == universe && w.ch == ch && w.threshold == threshold)
        {
            return Ok(w.id);
        }
        let id = self.next_watch;
        self.next_watch += 1;
        self.watches.push(Watch {
            id,
            universe,
            ch,
            threshold,
        });
        Ok(id)
    }

    /// remove a watch; false when it was already gone
    pub fn unwatch(&mut self, id: u64) -> bool {
        let Some(k) = self.watches.iter().position(|w| w.id == id) else {
            return false;
        };
        self.watches.remove(k);
        true
    }

    /// Apply one input range to `universe` and push every crossing it causes. `fade` is output-only and ignored.
    /// The answer is how many events were pushed; a malformed range changes nothing.
    pub fn feed(
        &mut self,
        universe: u16,
        msg: &DmxMessage,
        out: &mut Vec<Event>,
    ) -> Result<usize, DmxError> {
        self.feed_range(universe, msg.ch, &msg.values, out)
    }

    /// `feed` without a heap message: `ch` is the first 1-based channel of `values`.
    pub fn feed_range(
        &mut self,
        universe: u16,
        ch: u64,
        values: &[u8],
        out: &mut Vec<Event>,
    ) -> Result<usize, DmxError> {
        let first = check_range(ch, values.len())?;
        let (cross, universe_key, ch_key, value_key, threshold_key) = (
            self.cross,
            self.universe_key,
            self.ch_key,
            self.value_key,
            self.threshold_key,
        );
        let state = self.universes.entry(universe).or_default();
        let before = out.len();
        for (offset, &new) in values.iter().enumerate() {
            let index = first + offset;
            let ch = (index + 1) as u16;
            self.latest[index] = universe;
            let old = std::mem::replace(&mut state.values[index], new);
            if old == new {
                continue;
            }
            for watch in self
                .watches
                .iter()
                .filter(|w| w.universe.is_none_or(|u| u == universe) && w.ch == ch)
            {
                if above(old, watch.threshold) == above(new, watch.threshold) {
                    continue;
                }
                // An open-universe watch overlaps the specific watches it contains. Their crossing is one physical
                // event, not one copy per watch: receivers filter the same props, so duplicates would double their notes.
                let duplicate = out[before..].iter().any(|e|
                    e.props.get(ch_key) == Some(f32::from(ch)) && e.props.get(threshold_key) == Some(f32::from(watch.threshold)));
                if duplicate { continue; }
                let mut e = Event::now(cross)
                    .with(universe_key, f32::from(universe))
                    .with(ch_key, f32::from(ch))
                    .with(value_key, f32::from(new))
                    .with(threshold_key, f32::from(watch.threshold));
                e.source = self.source.clone();
                out.push(e);
            }
        }
        Ok(out.len() - before)
    }

    /// the latest level of one channel, zero until its universe first carries it; None for a channel outside 1 … 512
    pub fn value(&self, universe: u16, ch: u16) -> Option<u8> {
        if !valid_ch(ch) {
            return None;
        }
        Some(
            self.universes
                .get(&universe)
                .map_or(0, |u| u.values[usize::from(ch - 1)]),
        )
    }

    /// One channel as a reader sees it. `universe` is the spore's device-layer suggestion; `None` follows the newest
    /// routed frame that carried the channel. An unread channel is zero; `connected` is the explicit absence flag.
    pub fn channel_state(&self, universe: Option<u16>, ch: u16) -> Option<ChannelState> {
        if !valid_ch(ch) {
            return None;
        }
        let index = usize::from(ch - 1);
        let state = match universe {
            Some(u) => ChannelState {
                value: self.universes.get(&u).map_or(0, |u| u.values[index]),
                connected: self.universes.contains_key(&u),
            },
            None => match self.universes.get(&self.latest[index]) {
                Some(state) => ChannelState { value: state.values[index], connected: true },
                None => ChannelState { value: 0, connected: !self.universes.is_empty() },
            },
        };
        Some(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(ch: u64, values: &[u8]) -> DmxMessage {
        DmxMessage {
            ch,
            values: values.to_vec(),
            fade: None,
        }
    }

    #[test]
    fn watches_cross_in_both_directions_and_an_open_universe_hears_every_routed_universe() {
        let mut n = Names::new();
        let mut d = Dmx::new(&mut n, Some("dmx-artnet:test"));
        let specific = d.watch(2, 12, 128).unwrap();
        assert_eq!(d.watch(2, 12, 128), Ok(specific), "the same watch is not duplicated");
        let open = d.watch_routed(None, 13, 64).unwrap();
        assert_ne!(open, specific);
        let universe_key = n.key("universe").unwrap();
        let ch_key = n.key("ch").unwrap();
        let value_key = n.key("value").unwrap();
        let threshold_key = n.key("threshold").unwrap();
        let mut out = Vec::new();
        assert_eq!(d.feed_range(1, 12, &[255], &mut out), Ok(0), "universe 1 is not the specific watch's universe");
        assert_eq!(d.feed_range(2, 12, &[255], &mut out), Ok(1));
        assert_eq!(d.feed_range(2, 12, &[200], &mut out), Ok(0), "still above: no second trigger");
        assert_eq!(d.feed_range(2, 12, &[100], &mut out), Ok(1), "the downward crossing is a trigger too");
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].props.get(universe_key), Some(2.0));
        assert_eq!(out[0].props.get(ch_key), Some(12.0));
        assert_eq!(out[0].props.get(value_key), Some(255.0));
        assert_eq!(out[0].props.get(threshold_key), Some(128.0));
        assert_eq!(out[1].props.get(value_key), Some(100.0));
        assert_eq!(out[0].source.as_deref(), Some("dmx-artnet:test"));
        out.clear();
        assert_eq!(d.feed_range(9, 13, &[100], &mut out), Ok(1), "an open routed universe hears universe 9");
        assert_eq!(out[0].props.get(universe_key), Some(9.0));
        assert!(d.unwatch(open));
        out.clear();
        assert_eq!(d.feed_range(9, 13, &[0], &mut out), Ok(0), "unwatched: no trigger, although the level is kept");
        assert_eq!(d.value(9, 13), Some(0));
    }

    #[test]
    fn overlapping_open_and_specific_watches_make_one_crossing_event() {
        let mut n = Names::new();
        let mut d = Dmx::new(&mut n, None);
        d.watch(2, 12, 128).unwrap();
        d.watch_routed(None, 12, 128).unwrap();
        let mut out = Vec::new();
        assert_eq!(d.feed_range(2, 12, &[255], &mut out), Ok(1), "the same physical crossing is emitted once");
        assert_eq!(out.len(), 1);
        let mut d = Dmx::new(&mut n, None);
        d.watch(2, 12, 128).unwrap();
        d.watch_routed(None, 12, 64).unwrap();
        out.clear();
        assert_eq!(d.feed_range(2, 12, &[255], &mut out), Ok(2), "different thresholds are different crossings");
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn an_absent_channel_reads_zero_with_the_connected_flag_down() {
        let mut n = Names::new();
        let mut d = Dmx::new(&mut n, None);
        assert_eq!(d.channel_state(Some(2), 12), Some(ChannelState { value: 0, connected: false }));
        assert_eq!(d.channel_state(None, 12), Some(ChannelState { value: 0, connected: false }));
        let mut out = Vec::new();
        d.feed_range(1, 1, &[255], &mut out).unwrap();
        assert_eq!(d.channel_state(Some(2), 12), Some(ChannelState { value: 0, connected: false }), "another universe is not this source");
        assert_eq!(d.channel_state(None, 12), Some(ChannelState { value: 0, connected: true }), "open routing hears that a source is live, but the channel is still zero");
        d.feed_range(2, 12, &[200], &mut out).unwrap();
        assert_eq!(d.channel_state(Some(2), 12), Some(ChannelState { value: 200, connected: true }));
        assert_eq!(d.channel_state(None, 12), Some(ChannelState { value: 200, connected: true }));
    }

    #[test]
    fn ranges_are_checked_before_the_state_changes() {
        let mut n = Names::new();
        let mut d = Dmx::new(&mut n, None);
        let mut out = Vec::new();
        assert!(matches!(
            d.feed(0, &msg(0, &[1]), &mut out),
            Err(DmxError::Channel(0))
        ));
        assert!(matches!(
            d.feed(0, &msg(513, &[1]), &mut out),
            Err(DmxError::Channel(513))
        ));
        assert!(matches!(
            d.feed(0, &msg(511, &[1, 2, 3]), &mut out),
            Err(DmxError::Range { ch: 511, len: 3 })
        ));
        assert_eq!(d.value(0, 511), Some(0), "a refused range changes nothing");
        assert_eq!(d.value(0, 0), None);
        assert!(matches!(d.watch(0, 0, 100), Err(DmxError::Channel(0))));
    }
}
