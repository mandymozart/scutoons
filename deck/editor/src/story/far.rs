//! A far canvas event on the open chapter (#1194, unit 2): another deck's event arrives, the core (deck-spores
//! `story::far::hear`) says which listeners it starts and what their runs publish, the same chapter draft save as every
//! canvas edit keeps the result. The link that carries `deck.events` (deck-space `far::Side`) hands the event over and
//! sends what comes back; this only moves it between the link and the draft.
use crate::App;
use deck_spores::results::story::far;

impl App {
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
