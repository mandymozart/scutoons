use deck_headless::deck::Deck;
use deck_space::rig::Bundle;
use deck_space::scene_document::SceneDocument;
use deck_space::scene_targets::{TargetEvent, TargetEventKind, TargetInput, Tracking};
use protocol::spore_checks::SporeAddition;
use protocol::spore_network::End;

const RIG: &str = r#"
[rig]
subject = "character.poster"
track = [{ id = "lead", instrument = "lead" }]

[[instrument]]
id = "lead"
kind = "pad"
out = "voice"
node = [
  { id = "patch", kind = "events", start = "notes.notes", out = "notes.notes", generator = [{ id = "notes", kind = "arp", rate = 4.0 }] },
  { id = "voice", kind = "osc", gain = 0.12 },
]
link = [{ from = "patch.cv", to = "voice.cv" }]
"#;

#[test]
fn finding_the_authored_scene_target_starts_the_rig_patch() {
    let rig: Bundle = toml::from_str(RIG).unwrap();
    let context = "lead";
    let rig = rig
        .add_spore(
            context,
            &SporeAddition {
                spore_kind: "event:address:scene:poster/targets/print#target.found".into(),
                wire: None,
            },
        )
        .unwrap();
    let rig = rig
        .connect_spore_wire(
            context,
            &End {
                spore: "target".into(),
                port: "events".into(),
            },
            &End {
                spore: "patch".into(),
                port: "start".into(),
            },
        )
        .unwrap();
    let scene = rig.play(None, None).unwrap().engine.scene;
    let mut deck = Deck::new(48_000.0, 2);
    deck.load(&scene).unwrap();

    let doc = SceneDocument::parse_json(
        r#"{
        "format": 2, "id": "poster", "item": [
            {"id":"print", "kind":"target", "width":1, "height":1, "image":"image:poster/pic.png"}
        ]
    }"#,
    )
    .unwrap();
    let found = Tracking::default()
        .apply(
            &doc,
            TargetInput::Found {
                target: "print".into(),
                pose: None,
            },
        )
        .expect("the tracker emits a found event for the enabled target");
    for event in [
        TargetEvent {
            scene: "elsewhere".into(),
            ..found.clone()
        },
        TargetEvent {
            target: "other".into(),
            ..found.clone()
        },
        TargetEvent {
            kind: TargetEventKind::Lost,
            ..found.clone()
        },
    ] {
        assert_eq!(deck.target_input(&event).unwrap(), 0, "{event:?}");
    }
    assert!(deck.run(250.0).peak < 1e-4);

    assert_eq!(deck.target_input(&found).unwrap(), 1);
    let heard = deck.run(250.0);
    assert!(
        heard.peak > 1e-4,
        "the target starts the patch's default note, peak {}",
        heard.peak
    );
}
