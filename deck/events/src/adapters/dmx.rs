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
    universe: u16,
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

/// Latest DMX input levels per universe, plus the threshold watches that make events. The adapter is control-thread
/// state: the platform / bridge resolves which routed universe an inbound packet belongs to and calls `feed`.
pub struct Dmx {
    cross: Sym,
    universe_key: Sym,
    ch_key: Sym,
    value_key: Sym,
    threshold_key: Sym,
    universes: HashMap<u16, Universe>,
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
            watches: Vec::new(),
            next_watch: 1,
            source: source.map(str::to_string),
        }
    }

    /// Watch one channel of one routed universe at `threshold` (a DMX level, 0 … 255). The answer is the watch's id
    /// for `unwatch`; asking for the same watch again returns its existing id rather than a duplicate event source.
    pub fn watch(&mut self, universe: u16, ch: u16, threshold: u8) -> Result<u64, DmxError> {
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
        let first = check_range(msg.ch, msg.values.len())?;
        let (cross, universe_key, ch_key, value_key, threshold_key) = (
            self.cross,
            self.universe_key,
            self.ch_key,
            self.value_key,
            self.threshold_key,
        );
        let state = self.universes.entry(universe).or_default();
        let before = out.len();
        for (offset, &new) in msg.values.iter().enumerate() {
            let index = first + offset;
            let ch = (index + 1) as u16;
            let old = std::mem::replace(&mut state.values[index], new);
            if old == new {
                continue;
            }
            for watch in self
                .watches
                .iter()
                .filter(|w| w.universe == universe && w.ch == ch)
            {
                if above(old, watch.threshold) == above(new, watch.threshold) {
                    continue;
                }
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
