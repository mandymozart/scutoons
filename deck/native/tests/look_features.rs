//! The full-tier look feature as the native deck carries it: Ink where the build has it, refused by name where it has not.

use deck_native::scene::{Scene, TEST_PATTERN_SCENE};

#[test]
fn ink_matches_this_builds_feature_and_is_refused_by_name_without_it() {
    assert_eq!(deck_native::modules::built("ink"), Some(cfg!(feature = "ink")));
    let reference = deck_space::published::SceneRef::parse("scene:test").unwrap().unwrap();
    let ink = deck_space::story::Look::parse(deck_space::story::INK).unwrap();
    let pick = deck_space::pick_play::Picked::drawn(reference, ink.clone());
    let mut scene = Scene::parse(TEST_PATTERN_SCENE).unwrap();
    let applied = pick.apply(&mut scene);
    if cfg!(feature = "ink") {
        assert!(applied.is_ok(), "{applied:?}");
        assert_eq!(scene.stage.pick_look, Some(ink));
    } else {
        assert_eq!(applied, Err("The look Ink is not built into this deck.".into()));
        assert_eq!(scene.stage.pick_look, None, "no silent fallback to another look");
    }
}
