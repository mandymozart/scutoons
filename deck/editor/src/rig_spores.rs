use deck_kit::base::{draw::DrawList, tokens::Tokens};
use deck_kit::editor::controls::Rect;
use deck_space::rig::{Bundle, weave::rig_weave};
use deck_spores::{
    Hit, State,
    hand::{Hand, WireDrag, WireIntent},
    input::{Event, Gesture},
    view,
    weave::{self, Drawn},
};

#[derive(Default)]
pub struct RigSpores {
    state: State,
    basis: Option<Bundle>,
    drawn: Option<Drawn>,
    context: String,
    area: Option<Rect>,
    hits: Vec<(Rect, Hit)>,
    hand: WireDrag,
    last_press: Option<(Hit, std::time::Instant)>,
}

impl RigSpores {
    pub fn clear_area(&mut self) {
        self.area = None;
    }

    pub fn at(&self, cursor: (f32, f32)) -> bool {
        self.area.is_some_and(|area| area.has(cursor.0, cursor.1))
    }

    fn refresh_ports(&mut self) {
        if let Some(drawn) = &mut self.drawn {
            *drawn = weave::graph_with_hidden(&drawn.weave, &self.state.opened_ports);
        }
    }

    fn navigate(&mut self, address: &str) {
        let Some(drawn) = &self.drawn else { return };
        if !drawn.weave.levels.iter().any(|level| level.address == address)
            && !drawn.weave.spores.iter().any(|spore| spore.enter.as_deref() == Some(address)) {
            return;
        }
        self.context = if let Some(track) = address.strip_prefix("rig/track:") {
            track.to_string()
        } else {
            address.strip_prefix("rig/module:").unwrap_or_default().to_string()
        };
        self.state = State::default();
        self.hand.cancel();
        self.basis = None;
    }

    pub fn draw(&mut self, d: &mut DrawList, t: &Tokens, bundle: &Bundle, area: Rect, cursor: (f32, f32), secs: f32) {
        if self.basis.as_ref() != Some(bundle) {
            self.hand.cancel();
            self.basis = Some(bundle.clone());
            self.drawn = bundle.play(None, None).and_then(|played| {
                played.wire_view(&self.context).or_else(|_| {
                    self.context.clear();
                    played.wire_view("")
                })
            }).ok().map(|w| weave::graph_with_hidden(&rig_weave(&w), &self.state.opened_ports));
        }
        self.area = Some(area);
        self.hits.clear();
        let Some(drawn) = &self.drawn else { return };
        let head = Rect { h: t.size.row.min(area.h), ..area };
        let canvas = Rect { y: area.y + head.h, h: (area.h - head.h).max(0.0), ..area };
        let empty = protocol::spore_network::Canvas::default();
        let doc = drawn.weave.canvas.as_ref().unwrap_or(&empty);
        self.state.secs = secs;
        d.clip(Some(area));
        self.hits = view::head(d, t, &self.state, (&drawn.graph, &drawn.weave.levels), head, cursor);
        let laid = view::lay(t, &mut self.state, (&drawn.graph, &drawn.frames, doc, Some(&drawn.weave)), cursor, canvas);
        let lent = view::Lent {
            weave: Some(&drawn.weave), german: false, flow: Some(secs),
            lifted: self.hand.hand().and_then(|hand| hand.lifted), marked: &[], editing: &|_| None,
        };
        self.hits.extend(view::paint(d, t, &mut self.state, (&drawn.graph, &laid, doc), lent, cursor));
        if let Some(hand) = self.hand.hand() {
            let ink = t.color.signals.of(hand.signal);
            if let Some((_, pin)) = self.state.pins.iter().find(|(at, _)| *at == hand.from) {
                let from = (pin.x + pin.w * 0.5, pin.y + pin.h * 0.5);
                let step = laid.cam.unit * laid.cam.view.zoom;
                let wire = if laid.cam.dir == deck_kit::base::graph::Direction::Lr {
                    deck_kit::base::wire::Wire::hang(from, cursor, step)
                } else {
                    deck_kit::base::wire::Wire::drop(from, cursor, step)
                };
                d.wire(&wire, 1.6 * laid.cam.view.zoom * hand.signal.weight(), ink, &[]);
            }
        }
        d.clip(None);
    }

    pub fn press(&mut self, cursor: (f32, f32), shift: bool, edit: bool) -> bool {
        if !self.at(cursor) { return false; }
        let Some(drawn) = &self.drawn else { return true };
        let hit = self.hits.iter().rev().find(|(r, _)| r.has(cursor.0, cursor.1)).map(|(_, hit)| *hit).unwrap_or(Hit::Canvas);
        if edit && shift && hit == Hit::Canvas {
            let near = self.state.wires.iter()
                .map(|(thread, wire)| (*thread, deck_kit::base::canvas::to_line(&wire.points(), cursor)))
                .filter(|(_, distance)| *distance < 5.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some(hand) = near.and_then(|(thread, _)| Hand::lift(&drawn.graph, thread)) {
                self.hand.start(Some(hand), cursor);
                return true;
            }
        }
        let now = std::time::Instant::now();
        let double = self.last_press.take().is_some_and(|(prior, at)| prior == hit && now.duration_since(at).as_millis() <= 350);
        let event = if double && matches!(hit, Hit::Node(_)) {
            Event::DoublePress { hit }
        } else {
            self.last_press = Some((hit, now));
            Event::Press { hit, at: cursor }
        };
        self.state.handle(Event::Shift(shift));
        let (_, gesture) = self.state.handle_weave(event, Some(&drawn.weave));
        match gesture {
            Some(Gesture::Enter(address) | Gesture::Level(address)) => self.navigate(&address),
            Some(Gesture::TakePin(pin)) if edit => self.hand.start(Hand::take(&drawn.graph, pin), cursor),
            _ => {}
        }
        if matches!(hit, Hit::HiddenPorts(_)) {
            self.refresh_ports();
        }
        true
    }

    pub fn pointer(&mut self, cursor: (f32, f32)) -> bool {
        if !self.at(cursor) && self.hand.hand().is_none() { return false; }
        self.state.handle(Event::Drag { at: cursor });
        true
    }

    pub fn escape(&mut self) -> bool {
        if !self.hand.cancel() { return false; }
        self.state.handle(Event::Release);
        true
    }

    pub fn wheel(&mut self, cursor: (f32, f32), delta: (f32, f32), fingers: bool, pinch: bool) -> bool {
        if !self.at(cursor) { return false; }
        self.state.handle(Event::Wheel { at: cursor, delta, fingers, pinch });
        true
    }

    pub fn release(&mut self, cursor: (f32, f32), bundle: &Bundle) -> (bool, Option<Result<Bundle, String>>) {
        let took = self.at(cursor) || self.hand.hand().is_some();
        self.state.handle(Event::Release);
        if !self.at(cursor) {
            self.hand.cancel();
            return (took, None);
        }
        let change = (|| {
            let drawn = self.drawn.as_ref()?;
            let target = self.state.pins.iter().rev().find(|(_, rect)| rect.has(cursor.0, cursor.1)).map(|(pin, _)| *pin);
            let intent = self.hand.finish(&drawn.graph, target, cursor)?.intent(drawn, &self.state.opened_ports)?;
            if self.basis.as_ref() != Some(bundle) {
                return Some(Err("The rig changed while the wire was held.".into()));
            }
            let thread = |id: &str| drawn.weave.threads.iter().find(|thread| thread.id == id).ok_or_else(|| "The cable is no longer projected.".to_string());
            Some(match intent {
                WireIntent::Connect { from, to } => bundle.connect_spore_wire(&self.context, &from, &to),
                WireIntent::Cut { thread: id } => thread(&id).and_then(|thread| bundle.cut_spore_wire(&self.context, thread)),
                WireIntent::Reconnect { thread: id, to } => thread(&id).and_then(|thread| bundle.reconnect_spore_wire(&self.context, thread, &to)),
            })
        })();
        (took, change)
    }
}
