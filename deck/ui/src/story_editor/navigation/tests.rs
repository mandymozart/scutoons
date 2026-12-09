use super::super::{tests::vector_story, ChapterKey};
use super::*;
use deck_kit::base::tokens::{Theme, BASE};

const AREA: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 1000.0,
    h: 700.0,
};
const SCENE: &str = "story-25";
const SHOT: &str = "sb-25-1";

fn chapter() -> Story {
    let mut story = vector_story();
    story.open_chapter(ChapterKey::parse("chapter:catpope:3").unwrap());
    story
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn native_link_opens_the_authored_scene_and_canon_in_the_chapter_tab() {
    let mut story = chapter();
    let key = ChapterKey::parse("chapter:catpope:3").unwrap();
    for _ in 0..2 {
        story.open_linked_scene(&key, SCENE).unwrap();
        assert_eq!(story.level(), &Level::Shots(SCENE.into()));
        assert_eq!(story.stage_scene(), Some("scene:catpope-3-25-blocking"));
    }
    let other = ChapterKey::parse("chapter:catpope:2").unwrap();
    story.open_chapter(other);
    story.open_linked_scene(&key, SCENE).unwrap();
    assert_eq!(story.level(), &Level::Scenes, "a late reply cannot select a scene in another chapter");
    story.open_chapter(key.clone());
    assert!(story.open_linked_scene(&key, "scene-25").is_err(), "a webtoon representation is not the story scene");
    assert_eq!(story.level(), &Level::Scenes);
    assert!(story.stage_scene().is_none());
}

fn draw(story: &Story, controls: &mut Controls) {
    let mut d = DrawList::new(0.6);
    let t = Tokens::new(Theme::Night, BASE);
    let room = controls.draw_timeline(story, &mut d, &t, AREA, (-1.0, -1.0));
    story.draw_tree(
        &mut d,
        &t,
        (Rect { w: 360.0, ..room }, room),
        (-1.0, -1.0),
        &mut controls.tree,
    );
    controls.draw_menu(&mut d, &t, AREA, (-1.0, -1.0));
}

fn middle(r: Rect) -> (f32, f32) {
    (r.x + r.w * 0.5, r.y + r.h * 0.5)
}

fn at(hits: &Hits, pick: &Pick) -> (f32, f32) {
    middle(
        hits.iter()
            .find(|(_, p)| p == pick)
            .expect("item must be drawn")
            .0,
    )
}

fn empty(controls: &Controls) -> (f32, f32) {
    let r = controls.timeline_area().unwrap();
    (r.x + r.w - 8.0, r.y + r.h - 8.0)
}

fn scene_pick() -> Pick {
    Pick::Scene(SCENE.into())
}

fn shot_key() -> ShotKey {
    ShotKey {
        scene: SCENE.into(),
        shot: SHOT.into(),
    }
}

fn choose_menu(
    story: &mut Story,
    controls: &mut Controls,
    at: (f32, f32),
    panel: bool,
    label: &str,
) {
    assert!(controls.context(story, at, panel));
    assert_eq!(controls.menu.as_ref().unwrap().actions[0].label(), label);
    draw(story, controls);
    let row = controls.menu.as_ref().unwrap().rows[0];
    assert_eq!(controls.menu_press(story, middle(row)), Some(None));
    draw(story, controls);
}

#[test]
fn chapter_scene_shot_and_back_through_the_context_menu() {
    let mut story = chapter();
    let mut controls = Controls::default();
    draw(&story, &mut controls);
    assert_eq!(controls.items.len(), 2);
    assert!(!controls.context(&story, empty(&controls), false));

    let scene = at(&controls.tree, &scene_pick());
    choose_menu(&mut story, &mut controls, scene, true, "Go inside (Enter)");
    assert_eq!(story.level(), &Level::Shots(SCENE.into()));
    assert_eq!(controls.items.len(), 1);
    let shot = at(&controls.items, &Pick::Shot(shot_key()));
    choose_menu(&mut story, &mut controls, shot, false, "Go inside (Enter)");
    assert_eq!(story.level(), &Level::Slices(shot_key()));
    assert_eq!(story.shot_key(), Some(&shot_key()));
    assert_eq!(story.camera(), Some(SHOT));
    assert!(controls.items.is_empty()); // The vector's slice has no shot assignment.

    let blank = empty(&controls);
    choose_menu(&mut story, &mut controls, blank, false, "Go outside (Exit)");
    assert_eq!(story.level(), &Level::Shots(SCENE.into()));
    assert_eq!(story.focused, Some(Pick::Shot(shot_key())));
    let blank = empty(&controls);
    choose_menu(&mut story, &mut controls, blank, false, "Go outside (Exit)");
    assert_eq!(story.level(), &Level::Scenes);
    assert_eq!(controls.items.len(), 2);
    assert_eq!(story.focused, Some(scene_pick()));
    assert!(story.shot_key().is_none());
}

#[test]
fn chapter_scene_shot_and_back_with_enter_and_escape() {
    let mut story = chapter();
    let mut controls = Controls::default();
    draw(&story, &mut controls);
    assert_eq!(controls.key(&mut story, Key::Enter, false), None);
    assert_eq!(controls.key(&mut story, Key::Escape, false), None);

    assert_eq!(
        controls.press(&mut story, at(&controls.items, &scene_pick()), false),
        Some(None)
    );
    assert_eq!(story.level(), &Level::Scenes);
    assert_eq!(controls.key(&mut story, Key::Enter, false), Some(None));
    assert_eq!(story.level(), &Level::Shots(SCENE.into()));
    story.pick(Pick::Representation("scene-25".into()));
    story.pick(Pick::Shots);
    draw(&story, &mut controls);

    let shot = at(&controls.tree, &Pick::Shot(shot_key()));
    assert_eq!(controls.press(&mut story, shot, true), Some(None));
    assert_eq!(story.shot_key(), Some(&shot_key()));
    assert_eq!(story.camera(), Some(SHOT));
    assert_eq!(controls.key(&mut story, Key::Enter, false), Some(None));
    assert_eq!(story.level(), &Level::Slices(shot_key()));
    assert_eq!(story.selection().unwrap().1.id(), "scene-25");
    draw(&story, &mut controls);

    assert!(controls.context(&story, empty(&controls), false));
    assert_eq!(controls.key(&mut story, Key::Escape, false), Some(None));
    assert_eq!(story.level(), &Level::Slices(shot_key()));
    assert!(controls.menu.is_none());
    assert_eq!(controls.key(&mut story, Key::Escape, false), Some(None));
    assert_eq!(story.level(), &Level::Shots(SCENE.into()));
    assert_eq!(controls.key(&mut story, Key::Escape, true), Some(None));
    assert_eq!(story.level(), &Level::Shots(SCENE.into()));
    assert_eq!(controls.key(&mut story, Key::Escape, false), Some(None));
    assert_eq!(story.level(), &Level::Scenes);
    assert_eq!(controls.key(&mut story, Key::Escape, false), None);
}

/// the keys fixture with three shots: 4 s through wide, 2.5 s through close at its own 90 bpm, then the still length
#[cfg(not(target_arch = "wasm32"))]
fn three_shots() -> Story {
    let mut fixture: serde_json::Value = serde_json::from_str(include_str!("../fixtures/keys.json")).unwrap();
    fixture["chapters"]["chapter:catpope:3"]["scenes"][0]["shots"] = serde_json::json!([
        { "id": "first", "camera": "wide", "length": 4 },
        { "id": "second", "camera": "close", "length": 2.5, "timing": { "tempo": 90 } },
        { "id": "third", "camera": "wide" }
    ]);
    let mut story = Story::default();
    story.load_native_fixture(&fixture.to_string()).unwrap();
    story.open_chapter(ChapterKey::parse("chapter:catpope:3").unwrap());
    story
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn a_story_scene_times_its_shots_as_the_animatic_plays_them() {
    let story = three_shots();
    let times = story.scene_times(SCENE).unwrap();
    let starts: Vec<(&str, Option<&str>, f64)> =
        times.shots.iter().map(|s| (s.shot.as_str(), s.camera.as_deref(), s.at)).collect();
    assert_eq!(starts, [("first", Some("wide"), 0.0), ("second", Some("close"), 4.0), ("third", Some("wide"), 6.5)]);
    assert_eq!(times.until, 11.5);
    assert_eq!(times.shots[1].bpm, 90.0);
    assert_ne!(times.shots[0].bpm, 90.0);
    // Frame's moment for a shot is its start in these times, at its own tempo
    for shot in &times.shots {
        assert_eq!(story.shot_moment(SCENE, &shot.shot), Some((shot.at, shot.bpm, times.per_bar)));
    }
    // the animatic plays each shot from its start up to the next one's
    let scene = story.scene_by_id(SCENE).unwrap();
    for (at, shot) in [(0.0, "first"), (3.99, "first"), (4.0, "second"), (6.49, "second"), (6.5, "third"), (99.0, "third")] {
        assert_eq!(crate::story_editor::timeline::origin_shot(&story, scene, at).map(|s| s.id.as_str()), Some(shot), "at {at}");
    }
    assert_eq!(story.scene_times("no-such-scene"), None);
}
