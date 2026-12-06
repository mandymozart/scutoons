use super::*;
use deck_ui::story_editor::{InspectorPress, Piece, ScriptPanel, ScriptPress};
use serde_json::json;
use std::io::{Read as _, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

fn host() -> Native {
    let mut native = Native::new(None);
    let vectors: serde_json::Value = serde_json::from_str(include_str!("../../../../server/tests/fixtures/story/story.json")).unwrap();
    let key = ChapterKey { toon: "catpope".into(), number: 3 };
    native.story.receive_versioned(&Read::Chapter(key.clone()), vectors["cases"][0]["chapter"].clone(), Some(1)).unwrap();
    native.story.receive(&Read::Toon("catpope".into()), json!({"entry":{"sourceLanguage":"en","languages":["en"]},"toon":{"language":"en"},"seasons":[{"number":1,"chapters":[{"number":3}]}]})).unwrap();
    native.story.open_chapter(key);
    native.story.pick(Pick::Scene("story-25".into()));
    native.story.pick(Pick::Representation("story-25-blocking".into()));
    native
}

#[test]
fn nested_library_reply_with_absent_null_or_object_entry_drives_actual_draft_probes() {
    for (entry, locales) in [
        (None, vec!["es", "de"]),
        (Some(serde_json::Value::Null), vec!["es", "de"]),
        (Some(json!({"sourceLanguage":"en","languages":["en","jp","es"]})), vec!["es", "en", "jp"]),
    ] {
        let mut reply = json!({"toon":{"language":"es"},"seasons":[{"number":1,"chapters":[{"number":3}]}]});
        if let Some(entry) = entry { reply["entry"] = entry; }
        let mut replies = vec![(200, reply.to_string())];
        for _ in 1..locales.len() { replies.push((404, "{}".into())); }
        replies.push((200, json!({"text":"# 1. Chapter\n73  INT. ROOM\nActual stored draft."}).to_string()));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut paths = Vec::new();
            for (status, body) in replies {
                let (mut socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut request = Vec::new();
                let mut byte = [0];
                while !request.ends_with(b"\r\n\r\n") {
                    assert_eq!(socket.read(&mut byte).unwrap(), 1);
                    request.push(byte[0]);
                }
                paths.push(String::from_utf8(request).unwrap().lines().next().unwrap().to_string());
                write!(socket, "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
            paths
        });
        let api = show::api::Api::with_cache(base, std::path::PathBuf::from("D:/scutoons-1097-check/script-fake-api"));
        let mut native = host();
        let read = Read::Toon("catpope".into());
        let reply = api.read_story(&read).unwrap();
        native.story.receive(&read, reply.content).unwrap();
        native.story.inspector_press(InspectorPress::Attach(Piece::Script));
        let request = native.story.script_request.take().unwrap();
        native.read_script(request, &api);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !native.script_reads.is_empty() && Instant::now() < deadline {
            native.poll_scripts();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(native.script_reads.is_empty());
        assert!(matches!(native.story.script_panel(), Some(ScriptPanel::Pick(_))));
        let paths = server.join().unwrap();
        let expected: Vec<_> = std::iter::once("GET /library/toons/catpope?draft=1 HTTP/1.1".to_string())
            .chain(locales.iter().map(|locale| format!("GET /entities/season-script:catpope:1:{locale}?draft=1 HTTP/1.1")))
            .collect();
        assert_eq!(paths, expected);
    }
}

#[test]
fn late_host_reply_navigation_and_cancel_cannot_attach_to_another_target() {
    for ready in [false, true] {
        for change in 0..5 {
            let mut native = host();
            native.story.inspector_press(InspectorPress::Attach(Piece::Script));
            let request = native.story.script_request.take().unwrap();
            let (send, receive) = mpsc::channel();
            native.script_reads.push((request, receive));
            send.send(Ok(vec![("season-script:catpope:1".into(), Some("en".into()), json!({"text":"# 1. Chapter\n73  INT. ROOM"}))])).unwrap();
            if ready {
                native.poll_scripts();
                assert!(matches!(native.story.script_panel(), Some(ScriptPanel::Pick(_))));
            }
            match change {
                0 => { native.story.pick(Pick::Scene("story-28".into())); }
                1 => { native.story.pick(Pick::Toon("other".into())); }
                2 => { native.story.open_chapter(ChapterKey {toon:"other".into(), number:3}); }
                3 => { native.story.pick(Pick::Representation("scene-25".into())); }
                _ => { assert!(native.controls.timeline_key(&mut native.story, "Escape", false, false)); }
            }
            native.poll_scripts();
            assert!(native.story.script_panel().is_none());
            assert_eq!(native.story.script_press(ScriptPress::Scene { reference: "season-script:catpope:1".into(), number:73 }), view::InspectorAnswer::Ignored);
            assert!(native.story.take_timeline_saves().is_empty());
        }
    }
}
