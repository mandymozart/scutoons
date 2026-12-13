//! A far canvas event on the open chapter (#1194, unit 2): another deck's event arrives, the core (deck-spores
//! `story::far::hear`) says which listeners it starts and what their runs publish, the same chapter draft save as every
//! canvas edit keeps the result. The link that carries `deck.events` (deck-space `far::Side`) hands the event over and
//! sends what comes back; this only moves it between the link and the draft.
use crate::App;
use deck_native::live::socket;
use deck_space::relay::{Client, Options, Out};
use deck_spores::registry::FarUse;
use deck_spores::results::story::far;
use protocol::{DeckDraftQuery, Message, Role};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const QUERY_MS: f64 = 2_000.0;
const RESPONSE_LIFETIME: Duration = Duration::from_secs(6);
type Sources = Arc<Mutex<Option<(Instant, Vec<FarUse>)>>>;

pub(super) struct Discovery {
    relay: String,
    chapter: String,
    sources: Sources,
    stop: Arc<AtomicBool>,
}

impl Discovery {
    fn start(relay: &str, chapter: &str, api: &str) -> Option<Self> {
        // A separate read-only connection can use the member's proof without restarting the live conductor.
        let mut opts = Options::new(relay, Role::Audience, None);
        opts.device = Some(protocol::DRAFT_DISCOVERY_DEVICE.into());
        opts.messages = true;
        let mut client = Client::new(opts).ok()?;
        client.ask_proof(api);
        let sources = Sources::default();
        let stop = Arc::new(AtomicBool::new(false));
        let mut side = DiscoverySide {
            chapter: chapter.to_owned(), sources: sources.clone(), next: f64::NEG_INFINITY, proof: None, had_proof: false,
        };
        let flag = stop.clone();
        std::thread::Builder::new().name("story-discovery".into()).spawn(move || {
            socket::run(client, &mut side, &flag, None, Duration::from_millis(100));
        }).ok()?;
        Some(Self { relay: relay.to_owned(), chapter: chapter.to_owned(), sources, stop })
    }
}

impl Drop for Discovery {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

struct DiscoverySide {
    chapter: String,
    sources: Sources,
    next: f64,
    proof: Option<mpsc::Receiver<(u16, String)>>,
    had_proof: bool,
}

impl socket::Side for DiscoverySide {
    fn feed(&mut self, client: &mut Client, now: f64) {
        if let Some((status, body)) = self.proof.as_ref().and_then(|proof| match proof.try_recv() {
            Ok(answer) => Some(answer),
            Err(mpsc::TryRecvError::Disconnected) => Some((0, String::new())),
            Err(mpsc::TryRecvError::Empty) => None,
        }) {
            self.proof = None;
            client.proof(now, status, &body);
            if matches!(status, 200 | 401 | 403) {
                // The relay's facts are from hello. Apply renewed grants (or sign-out) as soon as the API answers.
                if self.had_proof && client.joined() {
                    *self.sources.lock().unwrap() = None;
                    client.rejoin();
                }
                self.had_proof = status == 200;
                return;
            }
        }
        if client.joined() && self.had_proof && now >= self.next {
            client.send_message(Message::DeckDraftQuery(DeckDraftQuery { chapter: self.chapter.clone() }));
            self.next = now + QUERY_MS;
        }
    }

    fn hear(&mut self, out: Out, client: &Client) {
        match out {
            Out::Joined { .. } => self.next = f64::NEG_INFINITY,
            Out::Status(_) if !client.joined() => *self.sources.lock().unwrap() = None,
            Out::AskProof { url } => {
                let (send, receive) = mpsc::channel();
                self.proof = Some(receive);
                std::thread::spawn(move || { let _ = send.send(fetch_proof(&url)); });
            }
            Out::Message(e) if e.from == "relay" => {
                let Message::DeckDraftSources(reply) = e.message else { return };
                if reply.chapter != self.chapter { return; }
                let sources = reply.drafts.into_iter().flat_map(|draft| {
                    draft.canvases.into_iter().map(move |canvas| FarUse {
                        deck: draft.deck.clone(), chapter: draft.chapter.clone(), scene: canvas.scene, representation: canvas.representation,
                    })
                }).collect();
                *self.sources.lock().unwrap() = Some((Instant::now(), sources));
            }
            _ => {}
        }
    }
}

fn fetch_proof(url: &str) -> (u16, String) {
    let auth = crate::sign_in::current();
    let Some(token) = auth.token() else { return (401, String::new()); };
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).redirects(0).build();
    match agent.get(url).set("Authorization", &format!("Bearer {token}")).call() {
        Ok(reply) => (reply.status(), reply.into_string().unwrap_or_default()),
        Err(ureq::Error::Status(401, _)) => {
            auth.refused();
            (401, String::new())
        }
        Err(ureq::Error::Status(status, _)) => (status, String::new()),
        Err(_) => (0, String::new()),
    }
}

impl App {
    pub(crate) fn story_far_frame(&mut self) {
        let active = if self.workspace == crate::show::Workspace::Story {
            let relay = self.live_host().and_then(|host| host.relay()).or(self.args.relay.as_deref());
            relay.map(str::to_owned).zip(self.story_editor.story.chapter_key().map(|key| key.address()))
        } else {
            None
        };
        let story = &mut self.story_editor;
        match active {
            Some((relay, chapter)) if story.far_sources.as_ref().is_none_or(|link| link.relay != relay || link.chapter != chapter) => {
                story.far_sources = Discovery::start(&relay, &chapter, &self.args.api);
            }
            None => story.far_sources = None,
            _ => {}
        }
        let sources = story.far_sources.as_ref().map(|link| link.sources.lock().unwrap());
        let current = sources.as_deref().and_then(Option::as_ref)
            .filter(|(at, _)| at.elapsed() < RESPONSE_LIFETIME).map_or(&[][..], |(_, uses)| uses.as_slice());
        if story.canvas.far_sources != current {
            if !story.canvas.far_sources.is_empty() {
                story.canvas.take_add();
                if self.menu.as_ref().is_some_and(|menu| menu.add.iter().any(|choice| matches!(
                    choice, crate::adding::Choice::StorySpore { .. } | crate::adding::Choice::ShowAll { at: crate::adding::AddAt::Story { .. }, .. }
                ))) {
                    self.menu = None;
                }
            }
            story.canvas.far_sources = current.to_vec();
        }
    }

    /// `event` came from another deck to this one, named `deck`: the open chapter's listeners of its address play. What
    /// the chapter published meanwhile is returned for the link to send; nothing when no chapter is open or nobody listens.
    pub(crate) fn story_far_heard(&mut self, deck: &str, event: &protocol::DeckEvent) -> Vec<protocol::DeckEvent> {
        let story = &mut self.story_editor.story;
        let Some(chapter) = story.chapter_key().map(|key| key.address()) else { return Vec::new() };
        let mut sent = Vec::new();
        // what left is sent whether or not the draft changed: a refused run changes nothing and still says `canvas.refused`
        story.edit_chapter("Hear a far event", |doc| match far::hear(doc, &chapter, deck, event) {
            Ok((true, out)) => {
                sent = out;
                Some(())
            }
            _ => None,
        });
        sent
    }
}
