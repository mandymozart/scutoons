//! The take on a real relay (#1108 u1, LIVE-CAMERAS.md §7): the editor's show host joins the relay on 127.0.0.1 as its
//! conductor, a phone joins the same session as a reader with tungstenite (a reader needs no token), and the editor hears
//! the session's camera list name who holds a camera. That is the seam the loopback tests stop short of: they hand the
//! relay's words to the host themselves (tests `Desk::say`), where here they come through a socket, the link's thread and
//! the host's frame. Ports 7200–7249 only; everything started here stops with the test. No sleep stands in for a result
//! (#639): each wait is for a STATE with a deadline that is paid only when the test fails.
use crate::show::Host;
use protocol::{CameraClaim, Envelope, Hello, LiveCamera, Message, Role};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::Message as Ws;

/// the session code the editor joins (`/live/<code>`) and the phone hello names
const CODE: &str = "TEST";
/// the camera a phone may take: the first shot of the loopback tests' scene
const WIDE: &str = "scene:duet > shot:shot1";
/// a deadline for something to HAPPEN, paid only when the test fails (#382)
const PATIENCE: Duration = Duration::from_secs(60);

/// The real relay on its own runtime (stops when the runtime drops), its port held in the agreed slot 7200–7249.
fn relay() -> (tokio::runtime::Runtime, u16) {
    let start = 7200 + (std::process::id() % 25) as u16;
    let std_listener = (start..7250).chain(7200..start).find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok()).expect("a free port in 7200–7249");
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let port = std_listener.local_addr().unwrap().port();
    std_listener.set_nonblocking(true).unwrap();
    let listener = {
        let _in = rt.enter();
        tokio::net::TcpListener::from_std(std_listener).unwrap()
    };
    rt.spawn(relay::serve(listener, Arc::new(relay::Relay::new())));
    (rt, port)
}

type Socket = tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>;

/// a phone of the session: its socket and the client id its welcome gave it
struct Phone {
    ws: Socket,
    client: String,
}

impl Phone {
    /// Joins `port`'s session as a reader – the page that steers a camera (`hand.pose`'s sender); a reader needs no token.
    fn join(port: u16) -> Phone {
        let (mut ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{port}/live/{CODE}")).expect("the relay on 127.0.0.1");
        if let MaybeTlsStream::Plain(s) = ws.get_ref() {
            s.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        }
        let hello = Hello { code: CODE.into(), role: Role::Reader, group: None, nick: Some("maya".into()), device: Some("phone".into()), token: None, proof: None, resume: None };
        ws.send(Ws::Text(serde_json::to_string(&Envelope::new("", Message::Hello(hello))).expect("a hello").into())).expect("the hello sent");
        let end = Instant::now() + PATIENCE;
        let client = loop {
            match heard(&mut ws).into_iter().find_map(|m| if let Message::Welcome(w) = m { Some(w.client) } else { None }) {
                Some(client) => break client,
                None => assert!(Instant::now() < end, "the phone was never welcomed"),
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        Phone { ws, client }
    }

    /// Says yes to `WIDE` (the person's tap on the camera's page)
    fn claim(&mut self) {
        send(&mut self.ws, Message::CameraClaim(CameraClaim { camera: WIDE.into(), key: "maya".into(), resume: None }));
    }
}

/// what a socket has been told so far, read without waiting
fn heard(ws: &mut Socket) -> Vec<Message> {
    let mut out = Vec::new();
    loop {
        match ws.read() {
            Ok(Ws::Text(t)) => out.push(serde_json::from_str::<Envelope>(&t).expect("the relay's envelope").message),
            Ok(_) => {}
            Err(_) => return out,
        }
    }
}

fn send(ws: &mut Socket, message: Message) {
    ws.send(Ws::Text(serde_json::to_string(&Envelope::new("", message)).expect("an envelope").into())).expect("sent");
}

/// the scene's camera as the DOP panel offers it: open to anyone, held by nobody
fn offered() -> Vec<LiveCamera> {
    vec![LiveCamera { id: WIDE.into(), label: Some("shot1".into()), r#for: None, release_ms: None, holder: None, nick: None, away: None }]
}

/// #1108 u1: the editor's show host on a real relay – the conductor joins, offers the open scene's camera, and a
/// tungstenite phone joins as a reader and takes it; the editor hears the session's list name the holder. The take's own
/// frame is what reads that list (`Taking::take_frame`); this proves the words arrive on the host it runs on.
#[test]
fn the_editor_hears_the_relays_camera_list_over_a_real_socket() {
    let (_rt, port) = relay();
    let mut show = Host::new(None, None, Some(format!("ws://127.0.0.1:{port}/live/{CODE}")), "http://127.0.0.1:9/api".into());
    let mut phone = Phone::join(port);

    // the editor offers the open scene's cameras as its frame does (main.rs:3610)
    show.offer_cameras("scene:duet".into(), offered());

    // the relay keeps them: the phone hears the list and says yes
    let end = Instant::now() + PATIENCE;
    let list = loop {
        if let Some(cameras) = heard(&mut phone.ws).into_iter().find_map(|m| match m {
            Message::Cameras(c) if c.cameras.iter().any(|c| c.id == WIDE) => Some(c.cameras),
            _ => None,
        }) {
            break cameras;
        }
        assert!(Instant::now() < end, "the phone never heard the session's cameras: {}", show.link_line());
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), [WIDE]);
    assert_eq!((list[0].holder.as_deref(), list[0].nick.as_deref()), (None, None), "nobody holds it yet");
    phone.claim();

    // frames until the editor's host carries the relay's list naming the phone as the holder
    let end = Instant::now() + PATIENCE;
    let held = loop {
        show.frame();
        if let Some(cameras) = show.hands.iter().find_map(|e| match &e.message {
            Message::Cameras(c) if c.cameras.iter().any(|c| c.id == WIDE && c.holder.as_ref() == Some(&phone.client)) => Some(c.cameras.clone()),
            _ => None,
        }) {
            break cameras;
        }
        assert!(Instant::now() < end, "the editor never heard the relay's list: {}", show.link_line());
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(held.iter().find(|c| c.id == WIDE).and_then(|c| c.nick.as_deref()), Some("maya"), "the relay names the phone, not only its id");
    show.heard_cameras(&held);
    assert_eq!(show.holder_of(WIDE), Some(phone.client.clone()), "the take knows whose phone steers {WIDE}");
    assert_eq!(show.held_by(&phone.client).as_deref(), Some(WIDE), "and which camera that phone holds");
}
