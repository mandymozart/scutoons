use deck_space::relay::{Client, Options, Out, DECKS};
use protocol::{DeckEvent, Role};
use serde_json::{json, Value};

#[test]
fn disconnected_event_is_lost_on_rejoin() {
    let mut deck = Client::new(Options::new("ws://localhost:7700/live/TEST", Role::Musician, Some(DECKS))).unwrap();
    let join = |deck: &mut Client, at| {
        deck.opened(at);
        deck.text(at, &json!({ "v": 1, "seq": 1, "from": "relay", "kind": "welcome",
            "p": { "client": "c1", "snapshot": {}, "now": at as u64 } }).to_string());
        assert!(deck.joined(), "join at {at}: {}", deck.line());
    };
    let messages = |deck: &mut Client| deck.take().into_iter().filter_map(|out| match out {
        Out::Send(text) => serde_json::from_str::<Value>(&text).ok(),
        _ => None,
    }).filter(|m| m["kind"] == "deck.events").collect::<Vec<_>>();
    let event = DeckEvent { address: "/deck:left/character:catpope/lead:voice.notes".into(),
        name: "music.note".into(), props: Default::default(), dur_s: Some(0.25), origin: None, trail: None, rounds: None };
    deck.start(0.0);
    join(&mut deck, 1.0);
    assert!(deck.events("c2", vec![event.clone()]));
    assert_eq!(messages(&mut deck)[0]["to"], json!({ "client": "c2" }));
    deck.closed(2.0, "offline");
    assert!(!deck.events("c2", vec![event.clone()]));
    deck.tick(60000.0);
    join(&mut deck, 60001.0);
    assert!(messages(&mut deck).is_empty());
    assert!(deck.events("c2", vec![event]));
    assert_eq!(messages(&mut deck).len(), 1);
}
