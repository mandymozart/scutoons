//! The full-tier look feature as the native deck carries it: Ink where the build has it, refused by name where it has not.

use deck_native::scene::{Scene, TEST_PATTERN_SCENE};

#[test]
fn ink_matches_this_builds_feature_and_is_refused_by_name_without_it() {
    // `cargo test --workspace` may unify deck-space's own `ink` into this test binary although deck-native's
    // forwarding feature is off. Judge the implementation really built in; the isolated no-ink harness exercises refusal.
    let built = deck_space::look::INK_BUILT;
    assert_eq!(deck_native::modules::built("ink"), Some(built));
    if cfg!(feature = "ink") {
        assert!(built, "deck-native's ink feature forwards deck-space's ink feature");
    }
    let reference = deck_space::published::SceneRef::parse("scene:test").unwrap().unwrap();
    let ink = deck_space::story::Look::parse(deck_space::story::INK).unwrap();
    let pick = deck_space::pick_play::Picked::drawn(reference, ink.clone());
    let mut scene = Scene::parse(TEST_PATTERN_SCENE).unwrap();
    let applied = pick.apply(&mut scene);
    if built {
        assert!(applied.is_ok(), "{applied:?}");
        assert_eq!(scene.stage.pick_look, Some(ink));
    } else {
        assert_eq!(applied, Err("The look Ink is not built into this deck.".into()));
        assert_eq!(scene.stage.pick_look, None, "no silent fallback to another look");
    }
}
