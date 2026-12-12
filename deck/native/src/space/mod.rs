//! The 3D space (#188): deck-space's (#198 – the same code draws in the browser, deck/space-web), here with what only
//! the deck has – the relay link on a thread (link.rs, the feature `live`) that `Connect::connect` attaches.
pub use deck_space::space::*;

/// the space's loaders and the cast's looks through the sync
pub mod figures;
#[cfg(feature = "live")]
mod deck;
#[cfg(feature = "live")]
pub mod link;
#[cfg(feature = "live")]
pub mod story;

/// Joining a Live session (deck-native's side of `Space::attach`).
#[cfg(feature = "live")]
pub trait Connect {
    /// Join the session at `relay` (`ws://host:port/live/<code>`; None = the hosted relay `HOSTED_RELAY`, #199) as the
    /// space node's `join` says – a deck streams its being, the conductor gathers the decks'. `token`: the conductor's
    /// session token (a dev relay takes any). `sync`: a deck's sync, which takes the conductor's pushes (#195; None = the
    /// deck doesn't answer them). `show`: the tempo clock's side of the link (#321). `far`: the engine's far world nodes
    /// and event outputs (#442, `far_table`; None = no engine). `sensors`: the deck's sensor readings, where a heard
    /// `hand.motion` lands (#1215 U12, U9's one writer); None = no engine. `story`: the canvas chapter a deck hosts on the
    /// link (#1194, story.rs; None = none).
    #[allow(clippy::too_many_arguments)]
    fn connect(
        &mut self,
        relay: Option<&str>,
        token: Option<String>,
        nick: Option<String>,
        sync: Option<Box<dyn link::Syncs>>,
        show: Option<std::sync::Arc<crate::tempo::relay::ShowLink>>,
        far: Option<deck_space::far::FarTable>,
        sensors: Option<std::sync::Arc<deck_engine::sensors::Sensors>>,
        story: Option<story::Story>,
    );
}

#[cfg(feature = "live")]
impl Connect for Space {
    #[allow(clippy::too_many_arguments)]
    fn connect(
        &mut self,
        relay: Option<&str>,
        token: Option<String>,
        nick: Option<String>,
        sync: Option<Box<dyn link::Syncs>>,
        show: Option<std::sync::Arc<crate::tempo::relay::ShowLink>>,
        far: Option<deck_space::far::FarTable>,
        sensors: Option<std::sync::Arc<deck_engine::sensors::Sensors>>,
        story: Option<story::Story>,
    ) {
        if self.join == Join::Alone {
            return;
        }
        // deck.toml's `relay = ""` = unset
        let relay = relay.filter(|r| !r.trim().is_empty()).unwrap_or(crate::live::config::HOSTED_RELAY);
        let graph = self.wire_graph();
        let sync = sync.filter(|_| self.join == Join::Deck);
        let link = link::Link::start(relay, self.join, token, nick, graph, sync, show, self.column.clone(), sensors);
        if let (Ok(link), Some(story)) = (&link, story.filter(|_| self.join == Join::Deck)) {
            story.host(link);
        }
        self.attach(link.map(|l| Box::new(l) as Box<dyn wire::Wire>));
        if let Some(t) = far {
            self.wire_far(t);
        }
    }
}

/// #442: the engine's side of far events for the link (deck-space far.rs): the far world nodes' rings and the event
/// outputs' rings out of `handles`, this deck's name from deck.toml, the rig it plays (`subject`). None when the engine
/// has neither.
#[cfg(all(feature = "live", feature = "events"))]
pub fn far_table(handles: &mut crate::audio::Handles, graph: &deck_space::graph::Graph, subject: &str) -> Option<deck_space::far::FarTable> {
    use deck_space::far::{FarInlet, FarOutlet, FarTable, FarValueInlet, FarValueOutlet};
    let tempo = handles.tempo.clone();
    let core = handles.core_mut();
    let events = &mut core.events;
    let far = events.take_far();
    let far_values = events.take_far_values();
    let outlets = events.take_outbox_slots();
    let names = events.names.clone();
    // #1159: every control output of the scene can be asked for by another deck; the newest value is read off the
    // block snapshots (control::Link::reader – never a lock, never a wait)
    let value_slots = core.control.as_ref().map(|link| {
        deck_engine::control::value_slots(graph)
            .into_iter()
            .map(|(slot, at)| {
                let mut reader = link.reader();
                FarValueOutlet::new(slot, Box::new(move || reader.get(at)))
            })
            .collect::<Vec<_>>()
    });
    if far.is_empty() && outlets.is_empty() && far_values.is_empty() && value_slots.as_ref().is_none_or(|v| v.is_empty()) {
        return None;
    }
    let name = crate::live::config::Settings::read(&crate::live::config::deck_toml()).name;
    if name.is_none() && !outlets.is_empty() {
        tracing::info!("far events: deck.toml names this deck not (`name = …`), so no other deck can address its outputs");
    }
    let inlets = far
        .into_iter()
        .map(|(address, listen, mut tx)| FarInlet { address, listen, push: Box::new(move |e| tx.push(e).is_ok()) })
        .collect();
    let value_inlets = far_values.into_iter().map(|(address, mut tx)| FarValueInlet { address, push: Box::new(move |v| tx.push(v).is_ok()) }).collect();
    let outlets = outlets.into_iter().map(|(slot, mut rx)| FarOutlet { slot, pop: Box::new(move || rx.pop().ok()) }).collect();
    Some(FarTable { name, subject: subject.to_string(), names, inlets, outlets, value_inlets, value_outlets: value_slots.unwrap_or_default(), tempo: Some(tempo) })
}

#[cfg(all(feature = "live", not(feature = "events")))]
pub fn far_table(_: &mut crate::audio::Handles, _: &deck_space::graph::Graph, _: &str) -> Option<deck_space::far::FarTable> {
    None
}
