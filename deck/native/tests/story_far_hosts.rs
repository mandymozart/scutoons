//! Canvas events between two decks over the real relay on 127.0.0.1 (#1194 unit 3): each deck hosts a chapter
//! (deck-spores `story::far::Host`) on its link. `left`'s chapter has a listener on `deck:right/…/blocking#<event>`
//! wired to Render's start; `right` runs its By-hand and the event it publishes travels `deck.events` to `left` (it asked
//! with `deck.listen`), where the listener starts Render and the chapter's results grow. Ports 7170–7189 only;
//! everything stops with the test.
#![cfg(all(feature = "live", feature = "space"))]

use deck_native::space::link::Link;
use deck_native::space::Join;
use deck_spores::results::story::{self, far};
use protocol::spore_network::{End, Point};
use serde_json::Value;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::{Duration, Instant};

const FIXTURE: &str = include_str!("../../ui/src/story_editor/fixtures/far.json");
const CHAPTER: &str = "chapter:catpope:3";
const PATIENCE: Duration = Duration::from_secs(30);

fn relay() -> (tokio::runtime::Runtime, u16) {
    let start = 7170 + (std::process::id() % 20) as u16;
    let std_listener = (start..7190).chain(7170..start).find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok()).expect("a free port in 7170–7189");
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let port = std_listener.local_addr().unwrap().port();
    std_listener.set_nonblocking(true).unwrap();
    let listener = {
        let _in = rt.enter();
        tokio::net::TcpListener::from_std(std_listener).unwrap()
    };
    rt.spawn(relay::serve(listener, Arc::new(relay::Relay::new())));
    (rt, port)
}

fn fire() -> End {
    End { spore: "by-hand".into(), port: "events".into() }
}

fn run(doc: &mut Value, slot: &str) -> Result<bool, String> {
    story::run(doc, CHAPTER, "story-25", slot, &fire(), Point { x: 0.0, y: 0.0 })
}

/// the chapter document inside the editor's fixture (the server's payload around it is not the deck's)
fn chapter(fixture: &str) -> Value {
    serde_json::from_str::<Value>(fixture).unwrap()["chapters"][CHAPTER].clone()
}

/// the fixture as `right` holds it: with its prompt values a Render run waits for a generation (which publishes when it
/// ends), without them it fails at once and says `canvas.failed`
fn right_doc(values: bool) -> Value {
    let mut doc = chapter(FIXTURE);
    if !values {
        doc["own_values"] = serde_json::json!({});
    }
    doc
}

/// how many things Render made on the blocking slot
fn made(doc: &Value) -> usize {
    story::results(doc, CHAPTER, "story-25", "blocking").ok().flatten().map_or(0, |results| results.items().len())
}

#[test]
fn a_canvas_event_of_one_hosted_chapter_starts_the_listener_of_the_other_over_the_relay() {
    // what `right`'s By-hand publishes, found on copies: a slot, the fixture with or without its values, an event; the
    // listener of `left` takes that event's address
    let blocking = "deck:right/story:chapter:catpope:3/story-25/blocking#canvas.finished";
    let mut found = None;
    let mut tried = Vec::new();
    for slot in ["blocking", "render"] {
        for values in [true, false] {
            let mut probe = right_doc(values);
            let (ran, published) = far::linked("right", || run(&mut probe, slot));
            tried.push(format!("{slot} values={values}: {ran:?} {}", published.len()));
            let prefix = format!("deck:right/story:chapter:catpope:3/story-25/{slot}#");
            let names: Vec<String> = published.iter().filter_map(|event| event.address.strip_prefix(&prefix).map(str::to_string)).collect();
            if found.is_none() && !names.is_empty() {
                let name = if names.iter().any(|n| n == "canvas.finished") { "canvas.finished".to_string() } else { names[0].clone() };
                found = Some((slot, values, format!("{prefix}{name}")));
            }
        }
    }
    let (slot, values, address) = found.unwrap_or_else(|| panic!("no By-hand run publishes an event: {tried:?}"));
    // the fixture's far listener is off (the editor's replay switches it on): left switches it on, it asks for nothing before
    let mut left_doc = chapter(&FIXTURE.replace(blocking, &address));
    assert!(far::listens(&left_doc, CHAPTER).unwrap().is_empty(), "a listener that is off asks for nothing");
    assert!(story::switch_listener(&mut left_doc, CHAPTER, "story-25", "blocking", "far").unwrap());
    assert_eq!(far::listens(&left_doc, CHAPTER).unwrap(), std::slice::from_ref(&address), "left listens to right's event");
    let before = made(&left_doc);

    let (_rt, port) = relay();
    let url = format!("ws://127.0.0.1:{port}/live/STORY");
    let (left_host, left) = far::Host::new("left", CHAPTER, left_doc);
    let (right_host, right) = far::Host::new("right", CHAPTER, right_doc(values));
    let left_link = Link::start(&url, Join::Deck, None, Some("left".into()), None, None, None, None, None).unwrap();
    let right_link = Link::start(&url, Join::Deck, None, Some("right".into()), None, None, None, None, None).unwrap();
    left_link.chapter(Box::new(left_host));
    right_link.chapter(Box::new(right_host));

    // `right` plays its By-hand until the other side has heard it: the ask may land after the first run, and an event
    // nobody asked for goes nowhere
    let t0 = Instant::now();
    while made(&left.doc()) <= before {
        right.edit(|doc| {
            let _ = run(doc, slot);
        });
        assert!(t0.elapsed() < PATIENCE, "no far event started left's Render within 30 s – left: {} · right: {}", wire(&left_link), wire(&right_link));
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(made(&left.doc()) > before, "the far event started the listener's Render on left");
    drop(left_link);
    drop(right_link);
}

fn wire(link: &Link) -> String {
    use deck_space::space::wire::Wire;
    link.status()
}
