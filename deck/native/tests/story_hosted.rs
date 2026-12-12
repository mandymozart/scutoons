//! The shipped deck's path to a hosted chapter (#1194 unit 4), over the real relay on 127.0.0.1: deck.toml names the deck
//! `left` and its `story = "chapter:catpope:3"`; the API cannot be reached, so the cached draft plays. `left` is a stage
//! whose space joins as a deck (`Connect::connect` with `Story::wanted`, as main.rs does); its chapter's listener waits for
//! `right`'s canvas event. `right` hosts the editor's far fixture on a link and runs its By-hand until `left`'s chapter
//! (`story::hosted`) has a new Render result. Ports 7250–7269 only; everything stops with the test.
#![cfg(all(feature = "live", feature = "space", feature = "story"))]

use deck_native::graph::{Graph, Kind};
use deck_native::scene::{Scene, CATHEDRAL_SCENE};
use deck_native::space::link::Link;
use deck_native::space::portrait::Portraits;
use deck_native::space::story::{self as hosting, Story};
use deck_native::space::{Connect, Join, Space};
use deck_spores::results::story::{self, far};
use protocol::spore_network::{End, Point};
use serde_json::Value;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const FIXTURE: &str = include_str!("../../ui/src/story_editor/fixtures/far.json");
const CHAPTER: &str = "chapter:catpope:3";
const PATIENCE: Duration = Duration::from_secs(45);

fn relay() -> (tokio::runtime::Runtime, u16) {
    let start = 7250 + (std::process::id() % 20) as u16;
    let std_listener = (start..7270).chain(7250..start).find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok()).expect("a free port in 7250–7269");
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

fn run(doc: &mut Value, slot: &str) -> Result<bool, String> {
    story::run(doc, CHAPTER, "story-25", slot, &End { spore: "by-hand".into(), port: "events".into() }, Point { x: 0.0, y: 0.0 })
}

fn chapter(fixture: &str) -> Value {
    serde_json::from_str::<Value>(fixture).unwrap()["chapters"][CHAPTER].clone()
}

fn right_doc(values: bool) -> Value {
    let mut doc = chapter(FIXTURE);
    if !values {
        doc["own_values"] = serde_json::json!({});
    }
    doc
}

fn made(doc: &Value) -> usize {
    story::results(doc, CHAPTER, "story-25", "blocking").ok().flatten().map_or(0, |results| results.items().len())
}

/// the slot, the fixture's values and the far address of an event `right`'s By-hand publishes (found on copies)
fn published() -> (&'static str, bool, String) {
    for slot in ["blocking", "render"] {
        for values in [true, false] {
            let mut probe = right_doc(values);
            let (_, out) = far::linked("right", || run(&mut probe, slot));
            let prefix = format!("deck:right/story:{CHAPTER}/story-25/{slot}#");
            let names: Vec<&str> = out.iter().filter_map(|event| event.address.strip_prefix(&prefix)).collect();
            if let Some(name) = names.iter().find(|n| **n == "canvas.finished").or(names.first()) {
                return (slot, values, format!("{prefix}{name}"));
            }
        }
    }
    panic!("no By-hand run of the fixture publishes an event");
}

#[test]
fn a_deck_that_names_its_story_in_deck_toml_hears_a_far_canvas_event_on_its_chapter() {
    let (slot, values, address) = published();
    let mut left_doc = chapter(&FIXTURE.replace("deck:right/story:chapter:catpope:3/story-25/blocking#canvas.finished", &address));
    assert!(story::switch_listener(&mut left_doc, CHAPTER, "story-25", "blocking", "far").unwrap());
    assert_eq!(far::listens(&left_doc, CHAPTER).unwrap(), std::slice::from_ref(&address), "left listens to right's event");
    let before = made(&left_doc);

    // the deck's files: deck.toml with its name and story, the draft in the cache (the API is not there)
    let root = std::env::temp_dir().join(format!("deck-story-hosted-{}", std::process::id()));
    let cache = root.join("cache");
    std::fs::create_dir_all(cache.join("stories")).unwrap();
    std::fs::write(root.join("deck.toml"), format!("name = \"left\"\nstory = \"{CHAPTER}\"\n")).unwrap();
    std::fs::write(cache.join("stories").join("catpope-3.json"), serde_json::to_string(&left_doc).unwrap()).unwrap();
    std::env::set_var("DECK_TOML", root.join("deck.toml"));
    let wanted = Story::wanted("http://127.0.0.1:9/api", Some(&cache));
    assert!(wanted.is_some(), "deck.toml's story and name make a hosted chapter");

    let (_rt, port) = relay();
    let url = format!("ws://127.0.0.1:{port}/live/STORY");
    // `left`: a stage whose space joins as a deck, connected the way main.rs connects it
    let scene = deck_native::modules::carried_part(&Scene::parse(CATHEDRAL_SCENE).unwrap());
    let graph = Graph::build(&scene).unwrap();
    let nowhere = Path::new("/nowhere");
    let mut space = Space::new(&graph, graph.first(Kind::Space).unwrap(), &scene.being, nowhere, Portraits::local(nowhere));
    assert_eq!(space.join, Join::Deck);
    space.connect(Some(&url), None, Some("left".into()), None, None, None, None, wanted);
    // `right`: a link that hosts the fixture and runs its By-hand
    let (right_host, right) = far::Host::new("right", CHAPTER, right_doc(values));
    let right_link = Link::start(&url, Join::Deck, None, Some("right".into()), None, None, None, None, None).unwrap();
    right_link.chapter(Box::new(right_host));

    let t0 = Instant::now();
    let heard = loop {
        if let Some(doc) = hosting::hosted().filter(|doc| made(doc) > before) {
            break doc;
        }
        right.edit(|doc| {
            let _ = run(doc, slot);
        });
        assert!(t0.elapsed() < PATIENCE, "no far event reached left's hosted chapter within 45 s (hosted: {})", hosting::hosted().is_some());
        std::thread::sleep(Duration::from_millis(200));
    };
    assert!(made(&heard) > before, "the far event started the listener's Render on the hosted chapter");
    drop(right_link);
    drop(space);
    let _ = std::fs::remove_dir_all(&root);
}
