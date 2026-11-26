use super::*;
use adapters_dmx_usbpro::{mock::Widget, DmxUsbProAdapter};

fn check_frame(scene: &str, venue: &str, level: f32, rate: f32, expected: &[(usize, u8)]) {
    let scene = scene.parse().unwrap();
    let venue = venue.parse().unwrap();
    let nodes = "[[node]]\nid='level'\nkind='add'\n[[node]]\nid='rate'\nkind='add'";
    let graph = Graph::build(&crate::scene::Scene::parse(nodes).unwrap()).unwrap();
    let mut controls = Controls::new(&graph, None);
    assert!(controls.set_path(&graph, "level.a", level));
    assert!(controls.set_path(&graph, "rate.a", rate));
    controls.update(0.025, 0, &Default::default());

    // A cut keeps the mock port open through the normal scene-start path.
    let widget = Widget::default();
    let ports = Ports {
        dmx: Some(Box::new(DmxUsbProAdapter::with_opener("venue", None, widget.opener()))),
        ..Ports::default()
    };
    let devices = (Some(String::new()), None, false);
    let mut before = Some(Outputs::launch(Plan::default(), ports, vec![], None, String::new(), Arc::default(), devices).unwrap());
    let switch = Switch { transition: deck_space::scene::SceneTransition::Cut, secs: 0.0 };
    let (outputs, note) = start_scene(Some((&scene, None)), Some((&venue, None)), &graph, Arc::default(), &mut before, switch);
    assert_eq!(note, None);
    let outputs = outputs.expect("scene and venue outputs started");
    outputs.update(&controls);
    assert!(widget.wait_frame(std::time::Duration::from_secs(5), |frame| {
        expected.iter().all(|&(channel, value)| frame[channel - 1] == value)
    }).is_some(), "expected {expected:?}, last frame {:?}", widget.last_frame().map(|f| f[..16].to_vec()));
}

#[test]
fn venue_supplies_the_device_for_scene_and_venue_mappings() {
    check_frame(
        "map = [{from='level.out',to=[{dmx=1}]}]",
        "dmx = 'auto'\nmap = [{from='rate.out',to=[{dmx=12}]}]",
        1.0, 0.5, &[(1, 255), (12, 128)],
    );
}
