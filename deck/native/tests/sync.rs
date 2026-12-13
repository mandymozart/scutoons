//! The deck's sync (#195) against a stub of scutoons.com in-process (127.0.0.1, 7000–7099): one server answers
//! `/api/library/scene-content` and serves the CDN files, counting every request. A scene's needs → one API request →
//! the set's 3D and the portraits in the cache; a second run skips what is cached; a changed path is fetched again; a
//! broken file is refused (the old one stays); offline plays from the cache; a character wanted later is asked for then;
//! a background's image is fetched by its CDN path.
#![cfg(feature = "sync")]
mod common;

use common::*;
use deck_native::sync::{Config, DeckSync, Needs, Want};
use std::time::{Duration, Instant};

#[test]
fn a_scene_s_needs_land_in_the_cache_once() {
    let stub = stub_with_files();
    let cache = dir("once");
    let sync = DeckSync::start(stub.config(&cache));
    sync.prepare(scene());
    settle(&sync, &scene());
    // one request for the whole scene, with the token; then the CDN files (the mood without a sprite: nothing)
    let api = stub.hits("/api/");
    assert_eq!(api.len(), 1, "{api:?}");
    assert!(api[0].contains("sets=cathedral&characters=catpope") && api[0].ends_with("+token"), "{}", api[0]);
    let mut cdn = stub.hits("/cdn/");
    cdn.sort();
    assert_eq!(
        cdn,
        ["/cdn/catpope/map/sets/cathedral.low.v1.glb", "/cdn/characters/catpope/catpope_portrait-happy.png", "/cdn/characters/catpope/catpope_portrait-neutral.png"],
        "only the wanted quality, no token to the CDN"
    );
    let set = cache.join("sets/cathedral/cathedral.low.glb");
    assert_eq!(std::fs::read(&set).unwrap(), glb("low"));
    assert_eq!(deck_native::cache::set_file(&cache.join("sets"), "cathedral", "low"), set, "where the space node reads it");
    assert!(cache.join("portraits/catpope/catpope_portrait-neutral.png").is_file());
    assert!(cache.join("sync/index.json").is_file());
    assert_eq!(sync.line(), "SYNC OK 3 NEW 0 CACHED");
    drop(sync);

    // the next start: asked again, nothing fetched
    let sync = DeckSync::start(stub.config(&cache));
    sync.prepare(scene());
    settle(&sync, &scene());
    assert_eq!((stub.hits("/api/").len(), stub.hits("/cdn/").len()), (2, 3), "cached files are skipped");
    assert_eq!(sync.line(), "SYNC OK 0 NEW 3 CACHED");
    drop(sync);

    // a changed file has a new path: only it is fetched again
    let files = stub.files.lock().unwrap().clone();
    *stub.api.lock().unwrap() = answer(&files, LOW, "characters/catpope/catpope_portrait-neutral.v2.png", HAPPY, None);
    let sync = DeckSync::start(stub.config(&cache));
    sync.prepare(scene());
    settle(&sync, &scene());
    assert_eq!(stub.hits("/cdn/").last().unwrap(), "/cdn/characters/catpope/catpope_portrait-neutral.v2.png");
    assert_eq!(stub.hits("/cdn/").len(), 4);
    assert_eq!(sync.line(), "SYNC OK 1 NEW 2 CACHED");
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn a_broken_file_is_refused_and_the_old_one_stays() {
    let stub = stub_with_files();
    let cache = dir("broken");
    let sync = DeckSync::start(stub.config(&cache));
    sync.prepare(scene());
    settle(&sync, &scene());
    drop(sync);
    // v2 of the set arrives truncated (the API's size says more), v2 of a portrait is an error page
    {
        let mut files = stub.files.lock().unwrap();
        files.insert("catpope/map/sets/cathedral.low.v2.glb".into(), glb("lo"));
        files.insert("characters/catpope/catpope_portrait-happy.v2.png".into(), b"<html>502</html>".to_vec());
    }
    let files = stub.files.lock().unwrap().clone();
    let (low2, happy2) = ("catpope/map/sets/cathedral.low.v2.glb", "characters/catpope/catpope_portrait-happy.v2.png");
    *stub.api.lock().unwrap() = answer(&files, low2, NEUTRAL, happy2, Some((low2, glb("low").len())));
    let sync = DeckSync::start(stub.config(&cache));
    sync.prepare(scene());
    settle(&sync, &scene());
    assert!(stub.hits("/cdn/").iter().any(|h| h.ends_with("cathedral.low.v2.glb")), "it was tried");
    assert_eq!(std::fs::read(cache.join("sets/cathedral/cathedral.low.glb")).unwrap(), glb("low"), "the old set stays");
    assert_eq!(std::fs::read(cache.join("portraits/catpope/catpope_portrait-happy.png")).unwrap(), png(), "the old sprite stays");
    assert!(!cache.join("sets/cathedral/cathedral.low.part").exists());
    let line = sync.line();
    assert!(line.starts_with("SYNC ERR"), "{line}");
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn offline_the_stage_plays_from_the_cache() {
    let cache = dir("offline");
    {
        let stub = stub_with_files();
        let sync = DeckSync::start(stub.config(&cache));
        sync.prepare(scene());
        settle(&sync, &scene());
    }
    // nothing listens there any more
    let gone = listen();
    let port = gone.local_addr().unwrap().port();
    drop(gone);
    let cfg = Config {
        api: format!("http://127.0.0.1:{port}/api"),
        cdn: format!("http://127.0.0.1:{port}/cdn"),
        cache: cache.clone(),
        sets: Some(cache.join("sets")),
        portraits: Some(cache.join("portraits")),
        token: deck_link::TokenSource::None,
        quality: "low".into(),
    };
    let sync = DeckSync::start(cfg);
    let t = Instant::now();
    sync.prepare(scene());
    settle(&sync, &scene());
    assert!(t.elapsed() < Duration::from_secs(8), "settled at once, not after timeouts: {:?}", t.elapsed());
    assert_eq!(sync.line(), "SYNC OFFLINE - FROM THE CACHE");
    assert!(cache.join("sets/cathedral/cathedral.low.glb").is_file(), "the cache is untouched");
    // a character wanted later doesn't wait either
    assert!(sync.wait(Want::Portrait { character: "yellowmouse".into(), mood: "neutral".into() }, PATIENCE));
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn a_character_wanted_later_is_asked_for_then() {
    let stub = stub_with_files();
    let cache = dir("later");
    let sync = DeckSync::start(stub.config(&cache));
    // a deck joins the conductor: its head asks for catpope's neutral sprite; no prepare named it
    assert!(sync.wait(Want::Portrait { character: "catpope".into(), mood: "neutral".into() }, PATIENCE));
    let api = stub.hits("/api/");
    assert_eq!(api.len(), 1);
    assert!(api[0].contains("sets=&characters=catpope"), "{}", api[0]);
    assert!(cache.join("portraits/catpope/catpope_portrait-neutral.png").is_file());
    // an unknown set is named an error, the stage keeps going
    *stub.api.lock().unwrap() = r#"{"sets":{},"characters":{},"missing":{"sets":["crypt"],"characters":[]}}"#.into();
    assert!(sync.wait(Want::Set { id: "crypt".into(), quality: "low".into() }, PATIENCE));
    let until = Instant::now() + PATIENCE;
    while sync.board.lock().unwrap().busy && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(sync.line(), "SYNC ERR SET CRYPT IS UNKNOWN TO THE API");
    let _ = std::fs::remove_dir_all(&cache);
}

/// a card's full view and the 3D model come like the portraits; a member without art gets the default character's
/// files under its own name
#[test]
fn full_views_and_models_land_beside_the_portraits() {
    let stub = stub_with_files();
    let (full, model, mantis) = ("characters/catpope/catpope_full-neutral.png", "characters/catpope/catpope-regular.v2.glb", "characters/mellowmantis/mellowmantis_full-neutral.png");
    {
        let mut files = stub.files.lock().unwrap();
        files.insert(full.into(), png());
        files.insert(model.into(), glb("pope"));
        files.insert(mantis.into(), png());
    }
    *stub.api.lock().unwrap() = format!(
        r#"{{"characters":{{"catpope":{{"portraits":{{}},"full":{{"neutral":{{"path":"{full}"}}}},"form":"card","model":{{"path":"{model}"}}}},
            "boy":{{"portraits":{{}},"full":{{}},"form":null,"model":null}},
            "mellowmantis":{{"portraits":{{}},"full":{{"neutral":{{"path":"{mantis}"}}}},"model":null}}}}}}"#
    );
    let cache = dir("full");
    let sync = DeckSync::start(stub.config(&cache));
    let want_full = |c: &str| Want::Full { character: c.into(), mood: "neutral".into() };
    assert!(sync.wait(want_full("catpope"), PATIENCE));
    assert!(sync.wait(Want::Model { character: "catpope".into() }, PATIENCE));
    assert!(sync.wait(want_full("boy"), PATIENCE));
    let portraits = cache.join("portraits");
    assert_eq!(std::fs::read(portraits.join("catpope/catpope_full-neutral.png")).unwrap(), png());
    assert_eq!(std::fs::read(portraits.join("catpope/catpope_model.glb")).unwrap(), glb("pope"));
    assert!(portraits.join("boy/boy_full-neutral.png").is_file(), "the default character's full view, under the member's name");
    assert!(stub.hits("/cdn/").iter().any(|h| h.ends_with("mellowmantis_full-neutral.png")));
    let _ = std::fs::remove_dir_all(&cache);
}

/// the space side: the set loader's gate fetches before it reads, the heads' Source fetches then decodes
#[cfg(feature = "space")]
#[test]
fn the_space_node_s_loaders_go_through_the_sync() {
    use deck_native::space::portrait::Source;
    let stub = stub_with_files();
    let cache = dir("space");
    let sync = DeckSync::start(stub.config(&cache));
    let file = deck_native::cache::set_file(&cache.join("sets"), "cathedral", "low");
    assert!(!file.exists());
    (sync.gate())(&file);
    assert_eq!(std::fs::read(&file).unwrap(), glb("low"), "the gate returned once the file was there");
    let faces = sync.portraits().unwrap();
    let head = |m: &str| deck_space::cast::Picture::character("catpope", deck_space::cast::PORTRAIT_VIEW, m);
    assert_eq!(faces.load(&head("happy")).unwrap().dimensions(), (4, 4));
    assert!(faces.load(&head("dizzy")).unwrap_err().contains("catpope_portrait-dizzy"), "no sprite: the head falls back");
    let _ = std::fs::remove_dir_all(&cache);
}

/// a stage background's image: an empty cache fetches it by its CDN path (the API is not asked), the next scene load
/// finds it cached, and with the server gone it plays from the cache
#[cfg(feature = "space")]
#[test]
fn a_background_image_is_fetched_once_then_plays_offline() {
    use deck_native::space::portrait::Source;
    use deck_space::cast::Picture;
    const WIDE: &str = "backgrounds/wide.v1.png";
    let stub = stub_with_files();
    stub.files.lock().unwrap().insert(WIDE.into(), png());
    let cache = dir("background");
    let sync = DeckSync::start(stub.config(&cache));
    assert_eq!(sync.portraits().unwrap().load(&Picture::media(WIDE)).unwrap().dimensions(), (4, 4), "the stage's loader waited for it");
    assert!(stub.hits("/api/").is_empty(), "a media path is its own version");
    assert_eq!(stub.hits("/cdn/"), ["/cdn/backgrounds/wide.v1.png"]);
    assert_eq!(std::fs::read(cache.join("portraits/backgrounds/wide.v1.png")).unwrap(), png());
    drop(sync);

    let needs = Needs { media: vec![WIDE.into()], ..Needs::default() };
    let sync = DeckSync::start(stub.config(&cache));
    sync.prepare(needs.clone());
    settle(&sync, &needs);
    assert_eq!(stub.hits("/cdn/").len(), 1, "cached: not fetched again");
    assert_eq!(sync.line(), "SYNC OK 0 NEW 1 CACHED");
    drop(sync);

    let gone = listen();
    let port = gone.local_addr().unwrap().port();
    drop(gone);
    let cfg = Config {
        api: format!("http://127.0.0.1:{port}/api"),
        cdn: format!("http://127.0.0.1:{port}/cdn"),
        cache: cache.clone(),
        sets: Some(cache.join("sets")),
        portraits: Some(cache.join("portraits")),
        token: deck_link::TokenSource::None,
        quality: "low".into(),
    };
    let sync = DeckSync::start(cfg);
    let pictures = sync.portraits().unwrap();
    let t = Instant::now();
    assert_eq!(pictures.load(&Picture::media(WIDE)).unwrap().dimensions(), (4, 4), "offline: from the cache");
    assert!(pictures.load(&Picture::media("backgrounds/never.png")).is_err(), "not cached: black, no wait");
    assert!(t.elapsed() < Duration::from_secs(8), "{:?}", t.elapsed());
    assert!(pictures.load(&Picture::media("../outside.png")).is_err(), "never above the cache");
    let _ = std::fs::remove_dir_all(&cache);
}
