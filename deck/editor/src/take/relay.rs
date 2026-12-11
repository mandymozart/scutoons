//! The take on a real relay (#1108 u1, LIVE-CAMERAS.md §7): the editor's show host joins the relay on 127.0.0.1 as its
//! conductor, a phone joins the same session as a reader with tungstenite (a reader needs no token), and the editor hears
//! the session's camera list name who holds a camera. That is the seam the loopback tests stop short of: they hand the
//! relay's words to the host themselves (tests `Desk::say`), where here they come through a socket, the link's thread and
//! the host's frame. Ports 7200–7249 only; everything started here stops with the test. No sleep stands in for a result
//! (#639): each wait is for a STATE with a deadline that is paid only when the test fails.
//!
//! #1108 u2: the whole take over that socket – the phone's poses steer the stage, its own Record keeps a take, and the
//! panel's Record keeps another one in the same session. The editor's parts are the loopback `Desk` of take.rs's tests,
//! on a real show host instead of a channel, so the words that run the take are the relay's own.
use crate::autosave::fingerprint;
use crate::scene::SceneView;
use crate::show::build::SceneOpen;
use crate::show::Host;
use crate::take::{Parts, Recorder, Steer, Taking};
use deck_space::graph::{Graph, Kind};
use deck_space::live_cameras::offered as offered_by_scene;
use deck_space::scene_camera::{Lens, Source, TakeKey};
use deck_space::scene_document::SceneDocument;
use deck_space::space::dop::View;
use deck_space::space::portrait::Portraits;
use deck_space::space::Space;
use glam::Vec3;
use protocol::{CameraClaim, Envelope, HandPose, HandRecord, Hello, LiveCamera, Message, Role};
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

    /// A pose of the phone: at `t` on its own clock (ms), `x` metres to its right
    fn pose(&mut self, t: f64, x: f64) {
        send(&mut self.ws, Message::HandPose(HandPose { t, p: vec![x, 0.0, 0.0], q: vec![0.0, 0.0, 0.0, 1.0] }));
    }

    /// The page's Record button: `hand.record` on or off (the camera's holder's)
    fn record(&mut self, on: bool) {
        send(&mut self.ws, Message::HandRecord(HandRecord { on }));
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

/// The editor's parts a take works on, without its window and sound: the real show host on the relay's socket, the scene
/// and its space – take.rs's tests `Desk`, whose relay words come off a loopback channel, with the socket in its place.
struct Desk {
    take: Option<Recorder>,
    steer: Steer,
    show: Host,
    scene: Option<SceneView>,
    space: Space,
    now: f64,
    noted: Vec<String>,
    refused: Vec<String>,
}

impl Taking for Desk {
    fn parts(&mut self) -> Parts<'_> {
        Parts { take: &mut self.take, steer: &mut self.steer, show: &mut self.show, scene: &mut self.scene, space: &mut self.space, cursor: (0.0, 0.0), now: self.now }
    }

    fn note(&mut self, text: String) {
        self.noted.push(text);
    }

    fn refuse(&mut self, text: String, _: f32, _: f32) {
        self.refused.push(text);
    }

    fn dop_done(&mut self, done: Result<(), String>, said: String, _: f32, _: f32) {
        let view = self.scene.as_mut().expect("a scene");
        done.and_then(|()| view.refresh()).expect("the changed scene plays");
        self.space.dop.edited(view.edit.camera());
        self.noted.push(said);
    }
}

impl Desk {
    /// scene:duet open with its shots shot1 (eye at x 0) and shot2 (x 10) open to phones, the source Handheld, shot1
    /// selected, and the show host joined to `port`'s relay as its conductor
    fn join(port: u16) -> Desk {
        let mut doc = SceneDocument::new("duet", "duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        let mut view = SceneView::open(SceneOpen { doc, base: Some(1), kept: None, note: None, save: None }, None).expect("it plays").0;
        for x in [0.0, 10.0] {
            let from = View::from_eye(Vec3::new(x, 1.6, 4.0), Vec3::new(x, 1.6, 0.0), Lens::focal(50.0));
            let i = view.edit.add_shot(from.shot("")).expect("a shot");
            view.edit.set_phones(Some(i), true).expect("open to phones");
        }
        view.edit.set_source(Source::Handheld).expect("the phone steers");
        view.dop.shot = Some(0);
        let scene = view.scene().expect("it plays");
        let g = Graph::build(&scene).expect("a graph");
        let mut space = Space::new(&g, g.first(Kind::Space).expect("a space"), &scene.being, std::path::Path::new("/nowhere"), Portraits::manual());
        space.dop.edited(view.edit.camera());
        // as each frame's autosave does
        view.auto.look(fingerprint(&view.edit.doc), Instant::now());
        let show = Host::new(None, None, Some(format!("ws://127.0.0.1:{port}/live/{CODE}")), "http://127.0.0.1:9/api".into());
        Desk { take: None, steer: Steer::default(), show, scene: Some(view), space, now: 0.0, noted: Vec::new(), refused: Vec::new() }
    }

    /// a frame of the editor: the relay's envelopes to the show, then the take, then the scene's cameras offered
    /// (main.rs:3610)
    fn frame(&mut self) {
        self.now += 0.05;
        self.show.frame();
        self.take_frame();
        if let Some(v) = &self.scene {
            self.show.offer_cameras(v.edit.key(), offered_by_scene(&v.edit.key(), &v.edit.camera()));
        }
    }

    /// frames until `done`: a state with a deadline, never a sleep in its place
    fn wait(&mut self, what: &str, mut done: impl FnMut(&Desk) -> bool) {
        let end = Instant::now() + PATIENCE;
        while !done(self) {
            assert!(Instant::now() < end, "the editor never {what}: {}", self.show.link_line());
            self.frame();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// the stage's eye
    fn eye(&self) -> Vec3 {
        View::of(&self.space.camera).eye()
    }

    /// the camera the phone steers or records, and whether its poses are kept
    fn now(&self) -> Option<(&str, bool)> {
        self.take.as_ref().map(|r| (r.camera(), r.keeping()))
    }

    fn view(&mut self) -> &mut SceneView {
        self.scene.as_mut().expect("a scene")
    }

    /// the scene's moves: their ids and the eyes' x they start and end on
    fn moves(&self) -> Vec<(String, f32, f32)> {
        let ends = |k: &[TakeKey]| (k[0].at[0], k[k.len() - 1].at[0]);
        let moves = &self.scene.as_ref().expect("a scene").edit.camera().moves;
        moves
            .iter()
            .map(|m| {
                let (a, b) = ends(&m.spec.take.as_ref().expect("a take").keys);
                (m.id.clone(), a, b)
            })
            .collect()
    }
}

/// within a hair of a metre, as the loopback tests take it
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.15
}

/// #1108 u2: the phone's whole take over the real socket. The editor offers the scene's cameras each frame; the phone
/// claims shot1, walks its metre while the stage follows, presses its own Record, walks another metre and Stops; the
/// scene's draft keeps `move:take1` from where Record was pressed to where Stop was. The panel's Record then keeps
/// `move:take2` from the same phone in the same session. The moves are the core's (#662), reduced to keys (#1075): this
/// proves the words that run them arrive on the host the take runs on, the part the loopback tests hand in themselves.
#[test]
fn the_phones_whole_take_goes_through_the_real_relay() {
    let (_rt, port) = relay();
    let mut desk = Desk::join(port);
    let mut phone = Phone::join(port);

    // the phone hears the session's cameras and says yes to shot1
    let end = Instant::now() + PATIENCE;
    loop {
        desk.frame();
        if heard(&mut phone.ws).into_iter().any(|m| matches!(m, Message::Cameras(c) if c.cameras.iter().any(|c| c.id == WIDE && c.holder.is_none()))) {
            break;
        }
        assert!(Instant::now() < end, "the phone never heard the session's cameras: {}", desk.show.link_line());
        std::thread::sleep(Duration::from_millis(5));
    }
    phone.claim();
    desk.wait("heard whose phone holds shot1", |d| d.show.holder_of(WIDE) == Some(phone.client.clone()));
    assert_eq!(desk.show.held_by(&phone.client).as_deref(), Some(WIDE), "and which camera it holds");

    // 21 poses over a second: the stage looks through the phone before any Record
    let stood = desk.eye();
    for i in 0..=20 {
        let u = f64::from(i) / 20.0;
        phone.pose(u * 1000.0, u);
        // the relay takes 120 poses a second at most (#469): a 20 ms cadence is safe
        std::thread::sleep(Duration::from_millis(20));
        desk.frame();
    }
    desk.wait("steered the stage through the phone", |d| d.eye().distance(stood) > 0.5);
    assert_eq!(desk.now(), Some((WIDE, false)), "a steer, nothing kept");
    let from = desk.eye().x;

    // the phone's own Record: the next second of poses is kept, Stop makes the move
    phone.record(true);
    desk.wait("began the phone's take", |d| d.now() == Some((WIDE, true)));
    for i in 0..=20 {
        let u = f64::from(i) / 20.0;
        phone.pose((1.1 + u) * 1000.0, 1.0 + u);
        std::thread::sleep(Duration::from_millis(20));
        desk.frame();
    }
    let to = desk.eye().x;
    phone.record(false);
    desk.wait("kept the phone's take", |d| d.moves().len() == 1);
    assert_eq!(desk.now(), None, "the take was kept");
    let (id, a, b) = desk.moves().remove(0);
    assert_eq!(id, "take1");
    assert!(near(a, from) && near(b, to), "from where Record was pressed to where Stop was: {a} to {b}, the stage {from}, {to}");
    assert!((b - a).abs() > 0.7 && (b - a).abs() < 1.3, "a metre walked while recording: {a} to {b}");
    assert_eq!(desk.view().dop.kept, Some(0));
    assert!(desk.noted.last().is_some_and(|n| n.starts_with("kept as scene:duet > move:take1")), "{:?}", desk.noted);
    assert!(desk.refused.is_empty(), "{:?}", desk.refused);
    assert!(desk.view().edit.changed(), "the draft holds the move");

    // the panel's Record, in the same session: another take of the same phone, kept as take2
    desk.take_toggle(0.0, 0.0);
    assert_eq!(desk.now(), Some((WIDE, true)), "the panel's Record begins a take on the phone's camera");
    for i in 0..=20 {
        let u = f64::from(i) / 20.0;
        phone.pose((2.2 + u) * 1000.0, 2.0 + u);
        std::thread::sleep(Duration::from_millis(20));
        desk.frame();
    }
    desk.take_toggle(0.0, 0.0);
    let moves = desk.moves();
    assert_eq!(moves.len(), 2, "{moves:?}");
    let (id, a, b) = moves[1].clone();
    assert_eq!(id, "take2");
    assert!(near(a, 0.0) && (b - a).abs() > 0.7, "take2 begins on shot1's own view: {a} to {b}");
    assert!(desk.refused.is_empty(), "{:?}", desk.refused);
}
