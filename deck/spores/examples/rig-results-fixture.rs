use deck_space::rig::Bundle;
use deck_spores::results::{pick::PickSpore, Artifact, Results, RunSpec, Take};
use protocol::spore_network::Point;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut bundle = Bundle::core("character.catpope").ok_or("Missing fixture rig")??;
    let level = bundle.spores("drone")?.context;
    let mut results = Results::new(format!("rig:{}/{}", bundle.rig.subject, level));
    let artifact = |name| Artifact {
        work: format!("fixture/{name}.mp4"),
        preview: None,
    };
    let run = |results: &mut Results, takes: Vec<Take>| {
        let start = results
            .restart(Some(RunSpec {
                canvas: "generator:scene-to-video".into(),
                version: 3,
                from: 6,
                producer: "fixture-render".into(),
                near: Point { x: 8.0, y: 7.0 },
            }))
            .started
            .unwrap();
        results.finish(&start, takes, &PickSpore::default());
    };
    run(&mut results, vec![Take::Passed(artifact("version-1"))]);
    run(
        &mut results,
        vec![
            Take::Passed(artifact("take-1")),
            Take::Rejected(artifact("take-2")),
        ],
    );
    let v1 = results.items()[0].id;
    let t1 = results.items()[1].id;
    let t2 = results.items()[2].id;
    results.move_item(v1, Point { x: 0.0, y: 9.0 });
    results.move_item(t1, Point { x: 16.0, y: 9.0 });
    results.move_item(t2, Point { x: 32.0, y: 9.0 });
    results.pick_by_hand(v1);

    bundle
        .rig
        .spore_results
        .insert(level.clone(), serde_json::to_string(&results)?);
    println!(
        "{}",
        serde_json::json!({ "bundle": bundle, "context": "drone", "level": level })
    );
    Ok(())
}
