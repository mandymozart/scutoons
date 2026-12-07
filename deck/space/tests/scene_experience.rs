use deck_catalog::library::Kind;
use deck_space::scene_based;
use deck_space::scene_document::SceneDocument;
use deck_space::scene_edit::SceneEdit;
use deck_space::scene_parts::PartContent;
use deck_space::scene_resolve::{no_rigs, no_sets};
use serde_json::{json, Value};

const POSTER: &str = include_str!("../../headless/documents/poster-targets.json");

fn scene(items: Value) -> SceneDocument {
    SceneDocument::from_value(json!({"format":2,"id":"test","item":items})).unwrap()
}

#[test]
fn experience_anchors_are_authored_content_and_round_trip() {
    let ordinary = SceneDocument::parse_json(r#"{"format":2,"id":"ordinary"}"#).unwrap();
    assert!(!ordinary.is_experience());
    assert!(ordinary.parts.is_empty());
    assert!(serde_json::to_value(&ordinary)
        .unwrap()
        .get("item")
        .is_none());
    let poster = SceneDocument::parse_json(POSTER).unwrap();
    assert!(poster.check().is_empty(), "{:?}", poster.check());
    let back = SceneDocument::parse_json(&poster.to_json().unwrap()).unwrap();
    assert_eq!(back.parts, poster.parts);
    assert_eq!(back.parts[1].parent.as_deref(), Some("sheet"));
    assert!(matches!(
        back.parts[1].content,
        PartContent::Target {
            width: 0.297,
            height: 0.42,
            enabled: true,
            ..
        }
    ));
    assert!(back.is_experience());
    for row in [
        json!({"id":"sheet","kind":"surface","width":1,"height":1}),
        json!({"id":"print","kind":"target","width":1,"height":1,"image":"image:poster/pic.png","enabled":false}),
        json!({"id":"street","kind":"geo","latitude":48.2,"longitude":16.37,"at":[1,0,2],"height":0,"facing":90}),
    ] {
        let doc = scene(json!([row]));
        assert!(doc.check().is_empty(), "{:?}", doc.check());
        assert!(doc.is_experience());
        assert_eq!(
            SceneDocument::parse_json(&doc.to_json().unwrap()).unwrap(),
            doc
        );
    }
}

#[test]
fn derived_scene_reads_an_inherited_target_after_overwriting_its_width() {
    let base = SceneDocument::parse_json(POSTER).unwrap();
    let row = SceneDocument::from_value(json!({
        "format":2,"id":"new-print","based":{"on":"poster-wall"},
        "overwrite":[{"at":["item","catpope","width"],"value":0.2}],
        "item":[{"id":"street","kind":"geo","latitude":48.2,"longitude":16.37,"target":"catpope"}],
        "holder":[{"id":"pope","ref":"character:catpope","parent":"catpope","at":[0,0.012,0]}]
    }))
    .unwrap();
    assert!(row.check().is_empty(), "{:?}", row.check());
    let complete = scene_based::resolve(&row, &|id| (id == base.id).then(|| base.clone()))
        .unwrap()
        .doc;
    assert!(complete.check().is_empty(), "{:?}", complete.check());
    assert!(complete.is_experience());
    assert_eq!(complete.parts[1].id, "catpope");
    assert!(matches!(
        complete.parts[1].content,
        PartContent::Target { width: 0.2, .. }
    ));
    assert_eq!(complete.holders[0].parent.as_deref(), Some("catpope"));
    let inherited_only =
        SceneDocument::parse_json(r#"{"format":2,"id":"inherited","based":{"on":"poster-wall"}}"#)
            .unwrap();
    assert!(!inherited_only.is_experience());
    assert!(
        scene_based::resolve(&inherited_only, &|_| Some(base.clone()))
            .unwrap()
            .doc
            .is_experience()
    );
}

#[test]
fn placement_problems_name_the_item_and_field() {
    let doc = scene(json!([
        {"id":"sheet","kind":"surface","width":0,"height":-1},
        {"id":"sheet","kind":"surface","width":1,"height":1},
        {"id":"box","kind":"group","parent":"gone"},
        {"id":"no-sheet","kind":"target","width":1,"height":1,"corner":[0,0],"image":"image:poster/pic.png"},
        {"id":"wrong-image","kind":"target","width":1,"height":1,"image":"model:poster/body.glb"},
        {"id":"street","kind":"geo","latitude":91,"longitude":-181,"target":"gone"},
        {"id":"room","kind":"geo","latitude":0,"longitude":0,"target":"sheet"}
    ]));
    let problems = doc.check().join("\n");
    for field in [
        "sheet: duplicate id",
        "sheet: width",
        "sheet: height",
        "no-sheet: corner",
        "wrong-image: image",
        "street: latitude",
        "street: longitude",
        "street: target",
        "room: target",
    ] {
        assert!(problems.contains(field), "{field}: {problems}");
    }
    let mut missing = scene(json!([{"id":"box","kind":"group","parent":"gone"}]));
    assert!(missing.check()[0].contains("box: parent 'gone' is missing"));
    missing.parts[0].transform.position[0] = f32::NAN;
    assert!(missing
        .check()
        .iter()
        .any(|p| p.contains("box: at must be finite")));
    let cyclic = scene(
        json!([{"id":"one","kind":"group","parent":"two"},{"id":"two","kind":"group","parent":"one"}]),
    );
    assert!(cyclic.check()[0].contains("one: parent forms a cycle"));
    let conflict = SceneDocument::parse_json(r#"{"format":2,"id":"test","item":[{"id":"print","kind":"target","width":1,"height":1,"image":"image:poster/pic.png","parent":"sheet","corner":[0,0],"at":[0,0,0]}]}"#).unwrap_err();
    assert!(format!("{conflict:#}").contains("print: corner cannot be combined with at or turn"));
    let holder = SceneDocument::parse_json(r#"{"format":2,"id":"test","holder":[{"id":"pope","ref":"character:catpope","parent":"sheet","spot":"spot_left"}]}"#).unwrap();
    assert!(holder.check()[0].contains("pope: parent cannot be combined with spot"));
}

#[test]
fn recognition_uses_available_preparation_and_clears_it_when_the_print_changes() {
    let mut doc = scene(json!([{
        "id":"print","kind":"target","width":1,"height":1,"image":"image:poster/old.png",
        "recognition":{"image":"poster/prepared.png","sourceWidthPx":100,"sourceHeightPx":200}
    }]));
    assert_eq!(
        doc.parts[0].content.tracking_image(|_| true),
        Some("poster/prepared.png")
    );
    assert_eq!(
        doc.parts[0].content.tracking_image(|_| false),
        Some("poster/old.png")
    );
    let PartContent::Target {
        recognition_off, ..
    } = &mut doc.parts[0].content
    else {
        unreachable!()
    };
    *recognition_off = true;
    assert_eq!(
        doc.parts[0].content.tracking_image(|_| true),
        Some("poster/old.png")
    );
    let problems =
        doc.check_target_images(|path| (path == "poster/prepared.png").then_some(Kind::Model));
    assert!(problems[0].contains("print: image") && problems[0].contains("missing"));
    assert!(
        problems[1].contains("print: recognition.image") && problems[1].contains("expected image")
    );
    let (mut edit, _) = SceneEdit::open(doc.clone(), None, &no_rigs, &no_sets).unwrap();
    edit.set_target_image(0, "image:poster/new.png".into())
        .unwrap();
    assert!(matches!(
        edit.doc.parts[0].content,
        PartContent::Target {
            recognition: None,
            recognition_off: true,
            ..
        }
    ));
    let based = SceneDocument::from_value(json!({
        "format":2,"id":"new","based":{"on":"test"},
        "overwrite":[{"at":["item","print","image"],"value":"image:poster/new.png"}]
    }))
    .unwrap();
    let resolved = scene_based::resolve(&based, &|_| Some(doc.clone()))
        .unwrap()
        .doc;
    assert!(matches!(
        resolved.parts[0].content,
        PartContent::Target {
            recognition: None,
            ..
        }
    ));
}

#[test]
fn publish_validation_consumes_the_library_lookup_when_supplied() {
    let request = json!({
        "kind":"scenes","id":"poster",
        "document":{"format":2,"id":"poster","item":[
            {"id":"print","kind":"target","width":1,"height":1,"image":"image:poster/print-v1.webp",
             "recognition":{"image":"poster/missing.webp","sourceWidthPx":100,"sourceHeightPx":200}}
        ]},
        "files":{"poster/print-v1.webp":"image"}
    });
    let request: deck_space::rig::validate::Request = serde_json::from_value(request).unwrap();
    assert_eq!(request.problems().unwrap(), [
        "scene poster: item print: recognition.image 'poster/missing.webp' is missing from the Library"
    ]);
}

#[cfg(feature = "being")]
#[test]
fn sightings_replace_the_authored_target_frame_and_move_its_children() {
    use deck_space::scene_parts::PartTransform;
    use deck_space::scene_play::Playing;
    use deck_space::scene_targets::TargetInput;
    use glam::Vec3;

    let doc = SceneDocument::parse_json(POSTER).unwrap();
    let (target, child) = (1, 2);
    let mut playing = Playing::start(doc, Default::default(), &no_rigs, &no_sets).unwrap();
    let origin = |p: &Playing, index: usize| {
        p.item_frames().unwrap()[index]
            .0
            .transform_point3(Vec3::ZERO)
    };
    assert!(origin(&playing, child).abs_diff_eq(Vec3::Z * 0.012, 1e-6));
    playing.target(
        TargetInput::Found {
            target: "catpope".into(),
            pose: None,
        },
        &[],
        |_, _| {},
    );
    let pose = PartTransform {
        position: [1., 2., 3.],
        ..Default::default()
    };
    playing.target(
        TargetInput::Pose {
            target: "catpope".into(),
            pose,
        },
        &[],
        |_, _| {},
    );
    assert_eq!(origin(&playing, target), Vec3::new(1., 2., 3.));
    assert!(origin(&playing, child).abs_diff_eq(Vec3::new(1., 2.012, 3.), 1e-6));
    playing.target(
        TargetInput::Lost {
            target: "catpope".into(),
        },
        &[],
        |_, _| {},
    );
    assert!(origin(&playing, child).abs_diff_eq(Vec3::Z * 0.012, 1e-6));
}

#[cfg(feature = "being")]
#[test]
fn holder_placement_and_taps_inherit_the_printed_target() {
    use deck_space::graph::Graph;
    use deck_space::scene_play::Playing;
    use deck_space::scene_targets::{TargetEventKind, TargetHit, TargetInput, TargetListener};
    use deck_space::space::{portrait::Portraits, Space};
    use glam::Vec3;
    use std::path::Path;

    let mut source: Value = serde_json::from_str(POSTER).unwrap();
    source["holder"] =
        json!([{"id":"pope","ref":"character:catpope","parent":"catpope","at":[0,0.012,0]}]);
    let doc = SceneDocument::from_value(source).unwrap();
    let mut playing = Playing::start(doc, Default::default(), &no_rigs, &no_sets).unwrap();
    let scene = &playing.resolved().scene;
    let graph = Graph::build(scene).unwrap();
    let node = graph.first(deck_space::graph::Kind::Space).unwrap();
    let mut space = Space::new(
        &graph,
        node,
        &scene.being,
        Path::new("/nowhere"),
        Portraits::manual(),
    );
    space.set_scene(scene);
    assert!(space.cast[0].feet.abs_diff_eq(Vec3::Z * 0.012, 1e-6));

    let listeners = [TargetListener {
        scene: "poster-wall".into(),
        target: "catpope".into(),
        on: TargetEventKind::Tap,
    }];
    playing.target(
        TargetInput::Found {
            target: "catpope".into(),
            pose: None,
        },
        &[],
        |_, _| {},
    );
    let mut heard = Vec::new();
    playing.target(
        TargetInput::Tap {
            hit: Some(TargetHit::Holder("pope".into())),
        },
        &listeners,
        |_, event| heard.push(event.kind),
    );
    playing.target(TargetInput::Tap { hit: None }, &listeners, |_, event| {
        heard.push(event.kind)
    });
    assert_eq!(heard, [TargetEventKind::Tap]);
}
