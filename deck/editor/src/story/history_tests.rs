use super::*;
use crate::history::{Done, History, Remote, tests::Store};
use crate::show::api::{Api, Refusal, Route};
use deck_core::history;
use deck_story::{flow::slice_flow, json::Json, neutral::{NeutralLanguages, resolve_group}};
use deck_ui::story_editor::PagePress;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read as _, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

const CHAPTER: &str = "chapter:catpope:3";
const PAGE: &str = "/scenes/0/representations/2";
const FIRST_VERSION: u64 = 127_200;

fn fixture() -> Value {
    let mut fixture: Value = serde_json::from_str(include_str!("../../../ui/src/story_editor/fixtures/canvas.json")).unwrap();
    let vectors: Value = serde_json::from_str(include_str!("../../../../server/tests/fixtures/story/story.json")).unwrap();
    let template = fixture["chapters"][CHAPTER].clone();
    let doc = &mut fixture["chapters"][CHAPTER];
    *doc = vectors["cases"][0]["chapter"].clone();
    let mut slices = Vec::new();
    for (index, (id, en, es)) in [("a", "One", "Uno"), ("b", "Two", "Dos"), ("c", "Three", "Tres"), ("d", "Four", "Cuatro")].into_iter().enumerate() {
        let shot = format!("25-{}", index + 1);
        let mut slice = json!({"width":390,"height":624,"image":format!("{id}.webp"),"shot":shot,"dialog":[{"id":id,"text":{"en":en,"es":es}}]});
        if index >= 2 {
            let level = format!("story-25/scene-25/slices/{index}/image");
            let owner = format!("story:{CHAPTER}/{level}");
            let canvas = format!("generator:{id}");
            slice["image"] = json!(canvas);
            let mut stored: Value = serde_json::from_str(template["canvases"]["generator:scene-to-video"].as_str().unwrap()).unwrap();
            stored["home"] = json!(owner);
            stored["id"] = json!(canvas);
            doc["canvases"][&canvas] = json!(stored.to_string());
            let mut results: Value = serde_json::from_str(template["spore_results"]["story-25/render"].as_str().unwrap()).unwrap();
            results["owner"] = json!(owner);
            results["items"][0]["made_by"]["canvas"] = json!(canvas);
            results["items"][0]["take"]["passed"]["work"] = json!(format!("picture:{id}"));
            doc["spore_results"][&level] = json!(results.to_string());
            doc["own_values"][level] = json!({"extra":id});
        }
        slices.push(slice);
    }
    let page = doc.pointer_mut(PAGE).unwrap();
    page["slices"] = json!(slices);
    page["events"] = json!(["a", "b", "c", "d"].map(|id| json!({"type":"showTextBox","params":{"dialog":id}})));
    fixture
}

fn open(native: &mut Native) {
    native.story.open_chapter(ChapterKey::parse(CHAPTER).unwrap());
    native.story.pick(Pick::Scene("story-25".into()));
    native.story.pick(Pick::Representation("scene-25".into()));
    assert!(native.story.page().is_some(), "{:?}", native.story.status);
}

fn assert_document(native: &Native, expected: &Value) {
    let actual = native.story.canvas_doc().unwrap();
    let diff = history::changes(expected, actual);
    assert!(diff.is_empty(), "{diff:#?}");
    assert_eq!(actual, expected);
}

fn assert_reader(doc: &Value, order: &[(&str, &str, &str)]) {
    let group = Json::parse(&doc.pointer(PAGE).unwrap().to_string()).unwrap();
    let languages = NeutralLanguages { source: "en", languages: &["en".into(), "es".into()] };
    for (index, (id, en, es)) in order.iter().enumerate() {
        let flow = slice_flow(std::slice::from_ref(&group), 0, index, &Default::default());
        let boxes: Vec<_> = flow.get("nodes").unwrap().as_array().unwrap().iter()
            .filter_map(|node| node.get("boxes")?.as_array()?.first()?.as_str()).collect();
        assert_eq!(boxes, [*id]);
        for (locale, expected) in [("en", en), ("es", es)] {
            let served = resolve_group(&group, locale, &languages);
            let dialog = &served.get("slices").unwrap().as_array().unwrap()[index].get("dialog").unwrap().as_array().unwrap()[0];
            assert_eq!(dialog.get("id").unwrap().as_str(), Some(*id));
            assert_eq!(dialog.get("text").unwrap().as_str(), Some(*expected));
        }
    }
    for (index, id) in [(2, "c"), (3, "d")] {
        let slot = format!("scene-25/slices/{index}/image");
        let results = deck_spores::results::story::results(doc, CHAPTER, "story-25", &slot).unwrap().unwrap();
        assert_eq!(serde_json::to_value(results).unwrap()["items"][0]["take"]["passed"]["work"], format!("picture:{id}"));
        let own = deck_spores::results::story::own_values(doc, "story-25", &slot).unwrap();
        assert_eq!(serde_json::to_value(own).unwrap(), json!({"extra":id}));
    }
}

const ORIGINAL: [(&str, &str, &str); 4] = [("a", "One", "Uno"), ("b", "Two", "Dos"), ("c", "Three", "Tres"), ("d", "Four", "Cuatro")];
const SWAPPED: [(&str, &str, &str); 4] = [ORIGINAL[1], ORIGINAL[0], ORIGINAL[2], ORIGINAL[3]];

struct TempDraft(PathBuf);

impl TempDraft {
    fn new() -> Self {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("story-history-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDraft {
    fn drop(&mut self) {
        for name in ["source.json", "saved.json"] {
            let _ = std::fs::remove_file(self.0.join(name));
        }
        let _ = std::fs::remove_dir(&self.0);
    }
}

#[test]
fn story_history_saved_fixture_reopens_from_disk_with_both_canvas_owners_and_reader_targets() {
    let dir = TempDraft::new();
    let source = dir.0.join("source.json");
    let saved = dir.0.join("saved.json");
    let fixture = fixture();
    std::fs::write(&source, fixture.to_string()).unwrap();
    let mut native = Native::new(Some(&source));
    open(&mut native);
    native.story.page_press(PagePress::Move { index: 0, to: 1 });
    let mut expected = fixture["chapters"][CHAPTER].clone();
    expected.pointer_mut(PAGE).unwrap()["slices"].as_array_mut().unwrap().swap(0, 1);
    native.poll_timeline("");
    native.write_saved_fixture(&saved).unwrap();
    drop(native);
    let mut cold = Native::new(Some(&saved));
    open(&mut cold);
    assert_document(&cold, &expected);
    assert_reader(cold.story.canvas_doc().unwrap(), &SWAPPED);
    let mut whole = fixture;
    whole["chapters"][CHAPTER] = expected;
    assert_eq!(serde_json::from_str::<Value>(&std::fs::read_to_string(saved).unwrap()).unwrap(), whole);
}

#[test]
fn story_history_placement_round_trip_reopens_same_reader_items() {
    use deck_kit::base::draw::Rect;
    use deck_ui::story_editor::ComposePress;
    let dir = TempDraft::new();
    let source = dir.0.join("source.json");
    let saved = dir.0.join("saved.json");
    let fixture = fixture();
    std::fs::write(&source, fixture.to_string()).unwrap();
    let mut native = Native::new(Some(&source));
    open(&mut native);
    let art = Rect { x: 0.0, y: 0.0, w: 400.0, h: 800.0 };
    native.story.page_press(PagePress::Compose(ComposePress::Start));
    for at in [(80.0, 80.0), (240.0, 160.0)] {
        native.story.page_press(PagePress::Compose(ComposePress::Place("asset".into())));
        native.story.compose_pointer_press(&PagePress::Compose(ComposePress::Surface(0, art)), Some((0, art)), at);
    }
    native.story.compose_pointer_press(&PagePress::Compose(ComposePress::Item("asset-2".into())), Some((0, art)), (240.0, 160.0));
    native.story.compose_release((260.0, 176.0));
    let mut expected = fixture["chapters"][CHAPTER].clone();
    expected.pointer_mut(PAGE).unwrap()["slices"][0]["items"] = json!([
        {"id":"asset-1","item":"asset","rect":{"x":20.0,"y":10.0,"width":18,"height":10}},
        {"id":"asset-2","item":"asset","rect":{"x":65.0,"y":22.0,"width":18,"height":10}}
    ]);
    assert_document(&native, &expected);
    native.poll_timeline("");
    native.write_saved_fixture(&saved).unwrap();
    drop(native);
    let mut cold = Native::new(Some(&saved));
    open(&mut cold);
    assert_document(&cold, &expected);
    let group = Json::parse(&cold.story.canvas_doc().unwrap().pointer(PAGE).unwrap().to_string()).unwrap();
    let languages = NeutralLanguages { source: "en", languages: &["en".into(), "es".into()] };
    let served = resolve_group(&group, "es", &languages);
    let items = served.get("slices").unwrap().as_array().unwrap()[0].get("items").unwrap();
    assert_eq!(items, &Json::parse(&expected.pointer(PAGE).unwrap()["slices"][0]["items"].to_string()).unwrap());
}

#[test]
fn story_history_lettering_round_trip_preserves_link_and_locale() {
    use deck_ui::story_editor::ComposePress;
    let dir = TempDraft::new();
    let source = dir.0.join("source.json");
    let saved = dir.0.join("saved.json");
    let fixture = fixture();
    std::fs::write(&source, fixture.to_string()).unwrap();
    let mut native = Native::new(Some(&source));
    open(&mut native);
    let top = Rect { x: 0.0, y: 0.0, w: 400.0, h: 800.0 };
    let bottom = Rect { y: 800.0, ..top };
    native.story.page_press(PagePress::Compose(ComposePress::Start));
    native.story.page_press(PagePress::Compose(ComposePress::Place("asset".into())));
    native.story.compose_pointer_press(&PagePress::Compose(ComposePress::Surface(0, top)), Some((0, top)), (80.0, 80.0));
    native.story.page_press(PagePress::Compose(ComposePress::New));
    native.story.compose_pointer_press(&PagePress::Compose(ComposePress::Surface(0, top)), Some((0, top)), (160.0, 160.0));
    native.story.edit_text_field(|field| { field.preedit("\u{65e5}".into(), Some((0, 3))); });
    native.story.edit_text_field(|field| { field.insert("\u{65e5}\u{672c}"); });
    assert!(native.story.finish_lettering());
    native.story.compose_pointer_press(&PagePress::Compose(ComposePress::Box("line-1".into())), Some((0, top)), (180.0, 180.0));
    native.story.compose_release_on((200.0, 996.0), Some((1, bottom)));
    let expected = native.story.canvas_doc().unwrap().clone();
    let page = expected.pointer(PAGE).unwrap();
    let dialog = &page["slices"][1]["dialog"][1];
    assert_eq!(dialog["id"], "line-1");
    assert_eq!(dialog["rect"]["x"], 45.0);
    assert_eq!(dialog["rect"]["y"], 22.0);
    assert_eq!(page["slices"][0]["items"][0]["events"][0]["params"]["dialog"], "line-1");
    native.poll_timeline("");
    native.write_saved_fixture(&saved).unwrap();
    native.story.close_chapter();
    drop(native);
    let mut cold = Native::new(Some(&saved));
    open(&mut cold);
    assert_document(&cold, &expected);
    let bindings = deck_story::reveal::bindings(page, None, None);
    assert!(bindings.iter().any(|b| b.box_id == "line-1" && b.placement.as_deref() == Some("asset-1")));
    let group = Json::parse(&page.to_string()).unwrap();
    let languages = NeutralLanguages { source: "en", languages: &["en".into(), "es".into()] };
    let served = resolve_group(&group, "en", &languages);
    let moved = &served.get("slices").unwrap().as_array().unwrap()[1].get("dialog").unwrap().as_array().unwrap()[1];
    assert_eq!(moved.get("text").unwrap().as_str(), Some("\u{65e5}\u{672c}"));
}

struct Server {
    api: Api,
    store: Arc<Store>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Server {
    fn new(doc: Value, first: u64) -> Self {
        let store = Store::starting(first - 1);
        assert_eq!(store.save_in(CHAPTER, "other@test", 0, doc), first);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let api = Api::with_cache(format!("http://{}", listener.local_addr().unwrap()), PathBuf::new());
        let stop = Arc::new(AtomicBool::new(false));
        let (remote_store, remote_stop) = (store.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            let until = Instant::now() + Duration::from_secs(30);
            while !remote_stop.load(Ordering::Acquire) && Instant::now() < until {
                match listener.accept() {
                    Ok((socket, _)) => answer(socket, &remote_store, first),
                    Err(why) if why.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(2)),
                    Err(why) => panic!("{why}"),
                }
            }
        });
        Self { api, store, stop, thread: Some(thread) }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let joined = self.thread.take().unwrap().join();
        if !std::thread::panicking() {
            joined.unwrap();
        }
    }
}

fn answer(mut socket: TcpStream, store: &Store, first: u64) {
    socket.set_nonblocking(false).unwrap();
    socket.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
    socket.set_write_timeout(Some(Duration::from_secs(4))).unwrap();
    let mut reader = BufReader::new(&mut socket);
    let mut request = String::new();
    reader.read_line(&mut request).unwrap();
    let mut length = 0;
    loop {
        let mut line = String::new();
        assert!(reader.read_line(&mut line).unwrap() > 0);
        if line == "\r\n" { break; }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap();
            }
        }
    }
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes).unwrap();
    let body: Value = if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap() };
    let route = Route::Entity(CHAPTER.into());
    let versions = store.versions(&route).unwrap();
    let latest = versions[0].id;
    let mut words = request.split_whitespace();
    let method = words.next().unwrap();
    let path = words.next().unwrap().strip_prefix(&format!("/entities/{CHAPTER}")).unwrap();
    let mut header = String::new();
    let (status, reply) = match (method, path) {
        ("GET", "/versions?limit=100") => (200, json!({"versions":versions.iter().map(|version| json!({"id":version.id,"author_email":version.author,"created_at":format!("2026-01-01T00:{:02}:00+00:00", version.id - first),"message":version.message,"status":"draft"})).collect::<Vec<_>>()})),
        ("GET", "?draft=1") => {
            header = format!("X-Content-Version: {latest}\r\n");
            (200, store.doc(&route, latest).unwrap())
        }
        ("GET", path) if path.starts_with("?version=") => (200, store.doc(&route, path[9..].parse().unwrap()).unwrap()),
        ("PUT", "") | ("POST", "/revert") => {
            let base = body["base"].as_u64().unwrap();
            let result = if method == "PUT" {
                store.stored(CHAPTER, base, body["message"].as_str().unwrap().into(), body["content"].clone())
            } else {
                store.revert(&route, body["version"].as_u64().unwrap(), &body["content"], base)
            };
            match result {
                Ok(id) => (200, json!({"version":{"id":id}})),
                Err(Refusal::Conflict { theirs, .. }) => (409, json!({"latest":{"id":theirs}})),
                Err(other) => panic!("{other}"),
            }
        }
        _ => panic!("Unexpected request: {request}"),
    };
    let reply = reply.to_string();
    write!(socket, "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\n{header}Content-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).unwrap();
}

fn live_native(server: &Server) -> Native {
    let mut native = Native::new(None);
    let key = ChapterKey::parse(CHAPTER).unwrap();
    native.history_reopen(&key, &server.api).unwrap();
    open(&mut native);
    native
}

fn poll_save(native: &mut Native, server: &Server) {
    let until = Instant::now() + Duration::from_secs(5);
    native.poll_timeline_with_api(|| server.api.clone());
    let read = Read::Chapter(ChapterKey::parse(CHAPTER).unwrap());
    while !native.history_settled() && !native.story.timeline_needs_reload(&read) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(2));
        native.poll_timeline_with_api(|| server.api.clone());
    }
    assert!(native.history_settled() || native.story.timeline_needs_reload(&read), "Story save did not settle");
}

#[test]
fn story_history_panel_undo_redo_reopens_the_saved_slice_swap_and_refusal_is_unchanged() {
    let before = fixture()["chapters"][CHAPTER].clone();
    let server = Server::new(before.clone(), FIRST_VERSION);
    let mut native = live_native(&server);
    native.panels.floats.reopen(crate::history_panel::PANEL);
    assert!(!native.panels.floats.closed(crate::history_panel::PANEL));
    native.story.page_press(PagePress::Slice(0));
    native.story.page_press(PagePress::Move { index: 0, to: 1 });
    assert!(!native.history_settled());
    let swapped = native.story.canvas_doc().unwrap().clone();
    assert_reader(&swapped, &SWAPPED);
    poll_save(&mut native, &server);
    assert!(native.history_settled());
    let (route, base) = native.history_doc().unwrap();
    assert_eq!(route, Route::Entity(CHAPTER.into()));
    let base = base.unwrap();
    assert_eq!(base, FIRST_VERSION + 1);
    assert_eq!(server.store.newest_of(CHAPTER).0, swapped);
    assert!(crate::autosave::mine(base));
    native.story.page_press(PagePress::Remove(1));
    assert!(native.story.status.as_deref().unwrap().contains("detach"));
    assert_document(&native, &swapped);
    assert!(native.history_settled());
    let mut history = History::new(Arc::new(server.api.clone()));
    history.show(Some(&route), Some(base));
    history.settle();
    assert!(history.listed.as_ref().unwrap().rows[0].mine);
    let mut draw = DrawList::new(1.0);
    let hits = crate::history_panel::draw(&mut draw, &Tokens::default(), Rect { x: 0.0, y: 0.0, w: 560.0, h: 800.0 }, &history, native.history_doc().as_ref(), (0.0, 0.0));
    assert!(hits.iter().any(|(_, press)| *press == crate::history_panel::Press::Undo));
    assert!(hits.iter().any(|(_, press)| *press == crate::history_panel::Press::Redo));
    history.undo(&route, base);
    let done = history.settle();
    let [Done::Stored(stored_route, undo, _)] = done.as_slice() else { panic!("Undo did not store") };
    assert_eq!(stored_route, &route);
    let undo = *undo;
    native.history_reopen(&ChapterKey::parse(CHAPTER).unwrap(), &server.api).unwrap();
    assert_document(&native, &before);
    assert_reader(native.story.canvas_doc().unwrap(), &ORIGINAL);
    assert_eq!(native.story.inspector().unwrap().slice.unwrap().index, 0);
    assert_eq!(native.history_doc().unwrap().1, Some(undo));
    assert_eq!(history.redo(&route, undo), None);
    assert!(matches!(history.settle().as_slice(), [Done::Stored(..)]));
    native.history_reopen(&ChapterKey::parse(CHAPTER).unwrap(), &server.api).unwrap();
    assert_document(&native, &swapped);
    assert_eq!(native.story.inspector().unwrap().slice.unwrap().index, 1);
    assert_reader(native.story.canvas_doc().unwrap(), &SWAPPED);
}

#[test]
fn story_history_stale_save_uses_native_timeline_put_and_keeps_proposal() {
    let before = fixture()["chapters"][CHAPTER].clone();
    let server = Server::new(before.clone(), FIRST_VERSION + 100);
    let mut native = live_native(&server);
    let revision = native.history_doc().unwrap().1.unwrap();
    native.story.page_press(PagePress::Move { index: 0, to: 1 });
    let proposal = native.story.canvas_doc().unwrap().clone();
    let mut newer = before;
    newer.pointer_mut(PAGE).unwrap()["slices"][0]["dialog"][0]["text"]["es"] = json!("Primero");
    let latest = server.api.save_draft(CHAPTER, &newer, Some(revision), "Competing translation").unwrap();
    assert!(latest > revision);
    poll_save(&mut native, &server);
    assert_document(&native, &proposal);
    assert!(!native.history_settled());
    assert!(native.story.timeline_needs_reload(&Read::Chapter(ChapterKey::parse(CHAPTER).unwrap())));
    assert_eq!(server.store.newest_of(CHAPTER).0, newer);
    assert_eq!(server.store.versions(&Route::Entity(CHAPTER.into())).unwrap().len(), 2);
    assert!(native.story.take_timeline_saves().is_empty());
}

#[test]
fn story_history_placement_stale_save_preserves_the_proposal() {
    use deck_kit::base::draw::Rect;
    use deck_ui::story_editor::ComposePress;
    let before = fixture()["chapters"][CHAPTER].clone();
    let server = Server::new(before.clone(), FIRST_VERSION + 300);
    let mut native = live_native(&server);
    let revision = native.history_doc().unwrap().1.unwrap();
    let art = Rect { x: 0.0, y: 0.0, w: 400.0, h: 800.0 };
    native.story.page_press(PagePress::Compose(ComposePress::Start));
    native.story.page_press(PagePress::Compose(ComposePress::Place("asset".into())));
    native.story.compose_pointer_press(&PagePress::Compose(ComposePress::Surface(0, art)), Some((0, art)), (80.0, 80.0));
    let proposal = native.story.canvas_doc().unwrap().clone();
    assert_eq!(proposal.pointer(PAGE).unwrap()["slices"][0]["items"][0]["id"], "asset-1");
    let mut newer = before;
    newer.pointer_mut(PAGE).unwrap()["slices"][0]["dialog"][0]["text"]["es"] = json!("Primero");
    let latest = server.api.save_draft(CHAPTER, &newer, Some(revision), "Competing translation").unwrap();
    assert!(latest > revision);
    poll_save(&mut native, &server);
    assert_document(&native, &proposal);
    assert!(!native.history_settled());
    assert!(native.story.timeline_needs_reload(&Read::Chapter(ChapterKey::parse(CHAPTER).unwrap())));
    assert_eq!(server.store.newest_of(CHAPTER).0, newer);
    assert_eq!(server.store.versions(&Route::Entity(CHAPTER.into())).unwrap().len(), 2);
    assert!(native.story.take_timeline_saves().is_empty());
}

#[test]
fn story_history_reveal_stale_save_leaves_the_newer_chapter_intact() {
    use deck_ui::story_editor::ComposePress;
    let mut before = fixture()["chapters"][CHAPTER].clone();
    before.pointer_mut(PAGE).unwrap()["slices"][0]["items"] = json!([
        {"id":"asset-1","item":"asset","rect":{"x":20,"y":20,"width":18,"height":10}},
        {"id":"asset-2","item":"asset","rect":{"x":60,"y":20,"width":18,"height":10}}
    ]);
    let server = Server::new(before.clone(), FIRST_VERSION + 500);
    let mut native = live_native(&server);
    let revision = native.history_doc().unwrap().1.unwrap();
    native.story.page_press(PagePress::Compose(ComposePress::Start));
    native.story.page_press(PagePress::Compose(ComposePress::Item("asset-2".into())));
    native.story.page_press(PagePress::Compose(ComposePress::Reveal));
    native.story.page_press(PagePress::Compose(ComposePress::Pick));
    native.story.page_press(PagePress::Compose(ComposePress::Box("missing".into())));
    assert_document(&native, &before);
    assert!(native.story.take_timeline_saves().is_empty());
    native.story.page_press(PagePress::Compose(ComposePress::Box("a".into())));
    let mut proposal = before.clone();
    let item = &mut proposal.pointer_mut(PAGE).unwrap()["slices"][0]["items"][1];
    item["action"] = json!("events");
    item["events"] = json!([{"id":"asset-2-reveal","type":"showTextBox","params":{"dialog":"a"}}]);
    assert_document(&native, &proposal);
    let mut newer = before;
    newer.pointer_mut(PAGE).unwrap()["slices"][0]["dialog"][0]["text"]["es"] = json!("Primero");
    let latest = server.api.save_draft(CHAPTER, &newer, Some(revision), "Competing translation").unwrap();
    assert!(latest > revision);
    poll_save(&mut native, &server);
    assert_document(&native, &proposal);
    assert!(!native.history_settled());
    assert!(native.story.timeline_needs_reload(&Read::Chapter(ChapterKey::parse(CHAPTER).unwrap())));
    assert_eq!(server.store.newest_of(CHAPTER).0, newer);
    assert_eq!(server.store.versions(&Route::Entity(CHAPTER.into())).unwrap().len(), 2);
    assert!(native.story.take_timeline_saves().is_empty());
}

#[test]
fn story_history_lettering_conflict_reload_cancel_and_undo() {
    use deck_ui::story_editor::ComposePress;
    let mut before = fixture()["chapters"][CHAPTER].clone();
    before.pointer_mut(PAGE).unwrap()["slices"][0]["dialog"][0]["rect"] = json!({"x":20,"y":20,"width":30,"height":10});
    let server = Server::new(before.clone(), FIRST_VERSION + 400);
    let mut native = live_native(&server);
    let key = ChapterKey::parse(CHAPTER).unwrap();
    let art = Rect { x: 0.0, y: 0.0, w: 400.0, h: 800.0 };
    native.story.page_press(PagePress::Compose(ComposePress::Start));
    native.story.page_press(PagePress::Compose(ComposePress::Locale("es".into())));
    native.story.page_press(PagePress::Compose(ComposePress::Box("a".into())));
    native.story.edit_text_field(|field| { field.select_all(); field.insert("Propuesta"); });
    assert!(native.story.finish_lettering());
    let proposal = native.story.canvas_doc().unwrap().clone();
    let (_, version) = native.history_doc().unwrap();
    let mut newer = before.clone();
    newer.pointer_mut(PAGE).unwrap()["slices"][0]["dialog"][0]["text"]["en"] = json!("First");
    let latest = server.api.save_draft(CHAPTER, &newer, version, "Competing source change").unwrap();
    poll_save(&mut native, &server);
    assert_document(&native, &proposal);
    assert_eq!(server.store.newest_of(CHAPTER).0, newer);
    native.story.receive_versioned(&Read::Chapter(key.clone()), newer.clone(), Some(latest)).unwrap();
    assert_document(&native, &newer);
    native.story.page_press(PagePress::Compose(ComposePress::Start));
    native.story.compose_pointer_press(&PagePress::Compose(ComposePress::Box("a".into())), Some((0, art)), (100.0, 180.0));
    native.story.compose_release((120.0, 196.0));
    poll_save(&mut native, &server);
    let moved = native.story.canvas_doc().unwrap().clone();
    assert_ne!(moved, newer);
    native.story.page_press(PagePress::Compose(ComposePress::Box("a".into())));
    native.story.edit_text_field(|field| field.insert("cancel"));
    assert!(native.story.compose_cancel());
    assert_document(&native, &moved);
    let (route, version) = native.history_doc().unwrap();
    let mut history = History::new(Arc::new(server.api.clone()));
    history.undo(&route, version.unwrap());
    assert!(matches!(history.settle().as_slice(), [Done::Stored(..)]));
    native.history_reopen(&key, &server.api).unwrap();
    assert_document(&native, &newer);
}

#[test]
fn story_history_refuses_partial_revert_across_a_newer_chapter_save() {
    let before = fixture()["chapters"][CHAPTER].clone();
    let server = Server::new(before, FIRST_VERSION + 200);
    let mut native = live_native(&server);
    native.story.page_press(PagePress::Move { index: 0, to: 1 });
    poll_save(&mut native, &server);
    let mut newer = native.story.canvas_doc().unwrap().clone();
    newer["own_values"]["story-25/scene-25/slices/1/image"] = json!({"extra":"now bound"});
    let latest = server.store.save_in(CHAPTER, "other@test", 60_000, newer.clone());
    native.history_reopen(&ChapterKey::parse(CHAPTER).unwrap(), &server.api).unwrap();
    let (route, base) = native.history_doc().unwrap();
    assert_eq!(base, Some(latest));
    let mut history = History::new(Arc::new(server.api.clone()));
    history.undo(&route, latest);
    assert!(matches!(history.settle().as_slice(), [Done::Say(why, true)] if why.contains("changed since")));
    assert_document(&native, &newer);
    assert_eq!(server.store.newest_of(CHAPTER).0, newer);
}

#[test]
fn saved_reveal_history_undo_and_recovery_project_the_restored_target() {
    let mut before = fixture()["chapters"][CHAPTER].clone();
    let page = before.pointer_mut(PAGE).unwrap();
    page.as_object_mut().unwrap().remove("events");
    page["slices"][0]["items"] = json!([
        {"id":"asset-1","item":"asset","rect":{"x":20,"y":20,"width":18,"height":10}},
        {"id":"asset-2","item":"asset","rect":{"x":60,"y":20,"width":18,"height":10},"action":"events","events":[{"id":"asset-2-reveal","type":"showTextBox","params":{"dialog":"a"}}]}
    ]);
    let server = Server::new(before.clone(), FIRST_VERSION + 600);
    let mut native = live_native(&server);
    assert!(native.story.open_canvas());
    let mut draw = DrawList::new(0.6);
    let tokens = Tokens::new(deck_kit::base::tokens::Theme::Night, 16.0);
    let area = Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 };
    native.canvas.draw(&native.story, &mut draw, &tokens, area, (-1.0, -1.0));
    let from = native.canvas.pin_on("dialog:a", "in", false).unwrap();
    let to = native.canvas.pin_on("dialog:b", "in", false).unwrap();
    assert!(native.canvas.press(&mut native.story, from, false));
    assert!(native.canvas.move_to(to));
    assert!(native.canvas.release_with_library(&mut native.story, &[]));
    let mut expected = before.clone();
    expected.pointer_mut(PAGE).unwrap()["slices"][0]["items"][1]["events"][0]["params"]["dialog"] = json!("b");
    assert_document(&native, &expected);
    poll_save(&mut native, &server);
    let (route, version) = native.history_doc().unwrap();
    let version = version.unwrap();
    assert_eq!(server.store.newest_of(CHAPTER).0, expected);
    let mut history = History::new(Arc::new(server.api.clone()));
    history.show(Some(&route), Some(version));
    history.settle();
    history.undo(&route, version);
    let done = history.settle();
    let [Done::Stored(_, undo, _)] = done.as_slice() else { panic!("Undo did not store") };
    let key = ChapterKey::parse(CHAPTER).unwrap();
    native.history_reopen(&key, &server.api).unwrap();
    assert_document(&native, &before);
    let verify = |native: &Native, target: &str| {
        let doc = native.story.canvas_doc().unwrap();
        let weave = deck_spores::reveal_trace::project(doc, CHAPTER, "story-25", "scene-25").unwrap();
        assert_eq!(weave.threads.iter().find(|thread| thread.home.is_some()).unwrap().to.spore, target);
    };
    verify(&native, "dialog:a");
    assert_eq!(history.redo(&route, *undo), None);
    assert!(matches!(history.settle().as_slice(), [Done::Stored(..)]));
    native.history_reopen(&key, &server.api).unwrap();
    assert_document(&native, &expected);
    verify(&native, "dialog:b");
}
