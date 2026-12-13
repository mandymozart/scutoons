// #1194 unit 2: every canvas event is exposed as `deck:<deck>/story:<chapter>/<scene>/<rep>#<event>`. Two decks, each its
// own chapter document of the same shape, move events by hand the way the relay's `deck.events` do: what `linked` collects
// on one is what `far::hear` takes on the other.
use protocol::spore_network::{End, Point};
use protocol::DeckEvent;

use super::story::{self, far};
use super::tests::two_uses;
use crate::authoring::edit::Command;
use crate::builtin;

const CHAPTER: &str = "chapter:catpope:3";

fn fire() -> End {
    End { spore: "by-hand".into(), port: "events".into() }
}

/// The deck's own chapter (story-25 and story-26, each render on a clone of its own) and, for each `(far deck, scene
/// here, its scene there, event)`, a listener on the scene's render of that far address, wired to Render's start.
fn deck(listens_to: &[(&str, &str, &str, &str)]) -> serde_json::Value {
    let (mut doc, first, second) = two_uses(CHAPTER);
    for (index, (far_deck, mine, theirs, event)) in listens_to.iter().enumerate() {
        let canvas = if *mine == "story-25" { &first } else { &second };
        let candidate = builtin::address_candidate(&far::address(far_deck, CHAPTER, theirs, "render", event), "far");
        let id = format!("far-{index}");
        assert!(story::canvas_edit(&mut doc, CHAPTER, mine, "render", &Command::Add {
            spore: Box::new(builtin::candidate_spore(&candidate, &id, canvas)),
            at: Point { x: 10.0, y: 0.0 },
            join: None,
        }).unwrap());
        assert!(story::canvas_edit(&mut doc, CHAPTER, mine, "render", &Command::Connect {
            from: End { spore: id, port: "events".into() },
            to: End { spore: "render".into(), port: "start".into() },
        }).unwrap());
    }
    doc
}

fn count(doc: &serde_json::Value, scene: &str) -> usize {
    story::results(doc, CHAPTER, scene, "render").unwrap().map_or(0, |results| results.items().len())
}

/// the events one deck sent move to the other until nothing is left (the relay: in order, to who asked)
fn pump(left: &mut serde_json::Value, right: &mut serde_json::Value, mut mail: Vec<(bool, DeckEvent)>) -> usize {
    let mut rounds = 0;
    while let Some((to_right, event)) = (!mail.is_empty()).then(|| mail.remove(0)) {
        rounds += 1;
        assert!(rounds < 40, "the chain never ended");
        let (doc, name) = if to_right { (&mut *right, "right") } else { (&mut *left, "left") };
        let (_, out) = far::hear(doc, CHAPTER, name, &event).unwrap();
        mail.extend(out.into_iter().map(|event| (!to_right, event)));
    }
    rounds
}

#[test]
fn every_event_a_run_publishes_leaves_with_its_far_address_and_only_ids_of_its_trail() {
    let mut left = deck(&[]);
    let (done, out) = far::linked("left", || story::run(&mut left, CHAPTER, "story-25", "render", &fire(), Point { x: 0.0, y: 0.0 }));
    assert!(done.unwrap());
    assert!(!out.is_empty(), "a run publishes events and every one is exposed without a setting");
    let failed = out.iter().find(|event| event.name == "canvas.failed").expect("the run's own event");
    assert_eq!(failed.address, "deck:left/story:chapter:catpope:3/story-25/render#canvas.failed");
    assert_eq!(failed.origin.as_deref(), Some("left"));
    let ids = failed.trail.as_ref().unwrap();
    assert!(!ids.is_empty() && ids.iter().all(|id| id.len() == 16 && id.chars().all(|c| c.is_ascii_hexdigit())), "{ids:?}");
    let wire = serde_json::to_string(failed).unwrap();
    assert!(!wire.contains("by-hand") && !wire.contains("story-26"), "no canvas or spore name rides along: {wire}");
    // without a link nothing is collected and the chapter plays on as before
    let mut alone = deck(&[]);
    assert!(story::run(&mut alone, CHAPTER, "story-25", "render", &fire(), Point { x: 0.0, y: 0.0 }).unwrap());
}

#[test]
fn a_far_event_starts_the_listener_here_and_what_it_publishes_leaves_again() {
    let mut left = deck(&[]);
    let mut right = deck(&[("left", "story-26", "story-25", "canvas.failed")]);
    let (_, out) = far::linked("left", || story::run(&mut left, CHAPTER, "story-25", "render", &fire(), Point { x: 0.0, y: 0.0 }));
    let failed = out.into_iter().find(|event| event.name == "canvas.failed").unwrap();
    assert_eq!(count(&right, "story-26"), 0);
    let (heard, sent) = far::hear(&mut right, CHAPTER, "right", &failed).unwrap();
    assert!(heard && count(&right, "story-26") == 1, "the far event ran the listener's Render");
    assert!(sent.iter().all(|event| event.address.starts_with("deck:right/story:chapter:catpope:3/story-26/render#")), "{sent:?}");
    // an event of this deck's own name, one nobody listens to and a local address do nothing
    let own = DeckEvent { address: far::address("right", CHAPTER, "story-25", "render", "canvas.failed"), ..failed.clone() };
    assert!(!far::hear(&mut right, CHAPTER, "right", &own).unwrap().0);
    let other = DeckEvent { address: far::address("left", CHAPTER, "story-25", "render", "canvas.finished"), ..failed.clone() };
    assert!(!far::hear(&mut right, CHAPTER, "right", &other).unwrap().0);
    let local = DeckEvent { address: story::listen_address(CHAPTER, "story-25", "render", "canvas.failed"), ..failed };
    assert!(!far::hear(&mut right, CHAPTER, "right", &local).unwrap().0);
    assert_eq!(count(&right, "story-26"), 1);
}

#[test]
fn a_loop_through_two_decks_stops_where_it_closes_and_says_it() {
    // left's story-25 reruns on right's story-26 failing, and right's story-26 on left's story-25 failing
    let mut left = deck(&[("right", "story-25", "story-26", "canvas.failed")]);
    let mut right = deck(&[("left", "story-26", "story-25", "canvas.failed")]);
    let (_, out) = far::linked("left", || story::run(&mut left, CHAPTER, "story-25", "render", &fire(), Point { x: 0.0, y: 0.0 }));
    let heard = pump(&mut left, &mut right, out.into_iter().filter(|event| event.name == "canvas.failed").map(|event| (true, event)).collect());
    assert!(heard >= 2, "the event went there and the answer came back");
    assert_eq!((count(&left, "story-25"), count(&right, "story-26")), (1, 1), "each ran once, the chain did not go round again");
    let stops = story::results(&left, CHAPTER, "story-25", "render").unwrap().unwrap();
    let said = stops.event_stops().iter().map(|stop| stop.text.as_str()).find(|text| text.contains("a loop through")).expect("the closing end says why");
    assert!(said.contains("deck:right/story:chapter:catpope:3/story-26/render#canvas.failed"), "{said}");
}

#[test]
fn the_card_of_a_far_listener_is_unreachable_until_the_host_says_the_relay_is_up() {
    let doc = deck(&[("left", "story-26", "story-25", "canvas.failed")]);
    let detail = |doc: &serde_json::Value| story::project(doc, CHAPTER, "story-26", "render", "Render").unwrap().spores.iter().find(|spore| spore.id == "far-0").unwrap().detail.clone().unwrap();
    assert!(detail(&doc).contains("source unreachable"));
    far::set_relay(true);
    assert_eq!(detail(&doc), "Listener on", "the relay is up: a far listener on a deck address has a way to hear");
    far::set_relay(false);
    assert!(detail(&doc).contains("source unreachable"), "after a drop it says so again");
}

#[test]
fn the_chapter_asks_for_the_far_addresses_it_listens_to_and_not_for_one_switched_off() {
    let mut doc = deck(&[("left", "story-26", "story-25", "canvas.failed")]);
    assert_eq!(far::listens(&doc, CHAPTER).unwrap(), [far::address("left", CHAPTER, "story-25", "render", "canvas.failed")]);
    assert!(story::switch_listener(&mut doc, CHAPTER, "story-26", "render", "far-0").unwrap());
    assert!(far::listens(&doc, CHAPTER).unwrap().is_empty(), "a listener switched off asks for nothing");
}

#[test]
fn every_event_of_a_far_use_is_offered_as_a_listener() {
    use crate::registry::{candidates, Chapter, FarUse, Place, Sources};
    let doc = deck(&[]);
    let uses = [FarUse { deck: "left".into(), chapter: CHAPTER.into(), scene: "story-25".into(), representation: "render".into() }];
    let sources = Sources { chapter: Some(Chapter { doc: &doc, address: CHAPTER, targets: &|_| Vec::new() }), rig: None, library: &[], far: &uses, scenes: &[] };
    let all = candidates(&sources, &Place::Slot { chapter: CHAPTER, scene: "story-26", representation: "render" });
    let far_ones: Vec<_> = all.iter().filter(|c| c.id.starts_with("event:address:deck:left/")).collect();
    assert_eq!(far_ones.len(), protocol::canvas_events::ALL.len(), "no setting says which events: every one is there");
    assert!(far_ones.iter().all(|c| c.relevance == protocol::spore_checks::Relevance::Here));
    let spore = builtin::candidate_spore(far_ones[0], "x", "canvas");
    assert!(crate::menu::is_outside_event(&spore) && spore.address.starts_with("deck:left/story:"));
}

#[test]
fn the_editors_far_fixture_runs_its_render_when_the_far_event_comes() {
    // deck/ui/src/story_editor/fixtures/far.json: the by-hand fixture's blocking canvas with a listener of
    // `deck:right/story:chapter:catpope:3/story-25/blocking#canvas.finished` wired to Render's start (the far replay)
    let story: serde_json::Value = serde_json::from_str(include_str!("../../../ui/src/story_editor/fixtures/far.json")).unwrap();
    let mut doc = story["chapters"][CHAPTER].clone();
    let address = "deck:right/story:chapter:catpope:3/story-25/blocking#canvas.finished";
    assert_eq!(far::listens(&doc, CHAPTER).unwrap(), Vec::<String>::new(), "an instance's listener is off until it is switched on");
    assert!(story::switch_listener(&mut doc, CHAPTER, "story-25", "blocking", "far").unwrap());
    assert_eq!(far::listens(&doc, CHAPTER).unwrap(), [address]);
    let event = DeckEvent { address: address.into(), name: "canvas.finished".into(), props: Default::default(), dur_s: None, origin: Some("right".into()), trail: Some(vec!["00000000000000aa".into()]), rounds: None };
    let (heard, sent) = far::hear(&mut doc, CHAPTER, "left", &event).unwrap_or_else(|why| panic!("the far event is refused: {why}"));
    assert!(heard, "the listener fired");
    let items = story::results(&doc, CHAPTER, "story-25", "blocking").unwrap().map_or(0, |results| results.items().len());
    assert!(items >= 1, "Render ran and made a version: {items} items, sent {sent:?}");
}
