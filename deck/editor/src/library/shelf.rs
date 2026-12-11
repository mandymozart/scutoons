//! The story pick's canvases by bundle (U19, #1179 unit 5): each bundle a head – its name, the count, a shipped one marked,
//! the toons that use it, whether this chapter does – and its masters as rows: what each makes, in how many slots of the
//! chapter, and the chip where new slots of its kind start. A chosen row can be moved to another bundle from that bundle's
//! head. The core lays the shelf out (deck-spores `results::story::shelf`); what a press asks, the host does.
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_spores::results::story::shelf::Shelf;

/// What a press on the shelf asks of the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    Choose(String),
    StartHere { bundle: String, master: String, on: bool },
    MoveHere { bundle: String, master: String },
    Rename(String),
    UseHere { bundle: String, on: bool },
    UseToon { bundle: String, on: bool },
    UseUniverse { bundle: String, on: bool },
    NewBundle,
}

#[derive(Default)]
pub struct ShelfView {
    /// the pick shows the shelf instead of the cards
    pub open: bool,
    pub shelf: Shelf,
    /// the master chosen on the shelf (`generator:<id>`)
    pub chosen: Option<String>,
    /// the open chapter's toon, once the uses of the toons and the universe were read
    pub toon: Option<String>,
    /// the universe's uses were read: the shelf offers its switch
    pub universe: bool,
    hits: Vec<(Rect, Ask)>,
}

impl ShelfView {
    /// the hits drawn, for the browser's hit list (the host maps each to its index)
    pub fn rects(&self) -> impl Iterator<Item = Rect> + '_ {
        self.hits.iter().map(|(r, _)| *r)
    }

    /// where `ask` is drawn (a check run presses it)
    pub fn find(&self, ask: &Ask) -> Option<Rect> {
        self.hits.iter().rev().find(|(_, a)| a == ask).map(|(r, _)| *r)
    }

    pub fn ask(&self, index: usize) -> Option<Ask> {
        self.hits.get(index).map(|(_, ask)| ask.clone())
    }

    pub fn draw(&mut self, d: &mut DrawList, t: &Tokens, a: Rect) {
        self.hits.clear();
        let (pad, row, font) = (t.size.pad, t.size.row, t.size.font);
        let h = row - 4.0;
        let text_y = |y: f32| y + (h - font * 1.25) * 0.5;
        let bottom = a.y + a.h - row;
        let mut y = a.y + pad * 0.5;
        let chosen_home = self.chosen.as_ref().and_then(|m| self.shelf.groups.iter().find(|g| g.masters.iter().any(|r| &r.address == m)).map(|g| g.id.clone()));
        let rows = self.shelf.groups.iter().map(|g| (Some(g), &g.masters)).chain(std::iter::once((None, &self.shelf.loose)).filter(|(_, l)| !l.is_empty()));
        for (group, masters) in rows {
            if y > bottom - row {
                break;
            }
            let mut x = a.x + pad;
            let name = group.map_or("In no bundle", |g| g.name.as_str());
            x += d.sans(x, text_y(y), font, name, t.color.text) + pad;
            let count = format!("{} {}", masters.len(), if masters.len() == 1 { "master" } else { "masters" });
            x += d.sans(x, text_y(y), font, &count, t.color.muted) + pad;
            if let Some(g) = group {
                if g.factory {
                    let chip = controls::chip_in(d, t, (x, y + 4.0), "shipped", "rest");
                    x = chip.x + chip.w + pad;
                }
                if !g.used_by.is_empty() {
                    d.sans(x, text_y(y), font, &format!("used by {}", g.used_by.join(", ")), t.color.muted);
                }
                // the head's own choices, from the right
                let mut right = a.x + a.w - pad;
                let mut put = |label: &str, state: &str, ask: Ask, hits: &mut Vec<(Rect, Ask)>, d: &mut DrawList| {
                    let w = controls::button_width(d, t, label);
                    right -= w;
                    let r = controls::button(d, t, (right, y, h), label, "quiet", state);
                    right -= 6.0;
                    hits.push((r, ask));
                };
                put("This chapter", if g.here { "on" } else { "rest" }, Ask::UseHere { bundle: g.id.clone(), on: !g.here }, &mut self.hits, d);
                if let Some(toon) = &self.toon {
                    let uses = g.used_by.contains(toon);
                    put("This toon", if uses { "on" } else { "rest" }, Ask::UseToon { bundle: g.id.clone(), on: !uses }, &mut self.hits, d);
                }
                if self.universe {
                    put("Universe", if g.universe { "on" } else { "rest" }, Ask::UseUniverse { bundle: g.id.clone(), on: !g.universe }, &mut self.hits, d);
                }
                if !g.factory {
                    put("Rename", "rest", Ask::Rename(g.id.clone()), &mut self.hits, d);
                    if let Some(master) = self.chosen.clone().filter(|_| chosen_home.as_deref() != Some(g.id.as_str())) {
                        put("Move here", "rest", Ask::MoveHere { bundle: g.id.clone(), master }, &mut self.hits, d);
                    }
                }
            }
            y += row;
            for m in masters {
                if y > bottom - row {
                    break;
                }
                let r = Rect { x: a.x + pad * 2.0, y, w: a.w - pad * 3.0, h };
                let on = self.chosen.as_deref() == Some(m.address.as_str());
                if on {
                    d.outline(r.x, r.y, r.w, r.h, (t.size.radius, t.size.edge), t.color.text);
                }
                self.hits.push((r, Ask::Choose(m.address.clone())));
                let mut x = r.x + pad;
                d.sans(x, text_y(y), font, &controls::fit_sans(d, font, &m.name, r.w * 0.3), t.color.text);
                x += r.w * 0.32;
                let makes = m.makes.as_deref().map_or_else(|| "makes nothing".to_string(), |k| format!("makes a {k}"));
                d.sans(x, text_y(y), font, &makes, t.color.muted);
                x += r.w * 0.25;
                let uses = match m.uses {
                    1 => "in 1 slot".to_string(),
                    n => format!("in {n} slots"),
                };
                d.sans(x, text_y(y), font, &uses, t.color.muted);
                if let (Some(g), Some(_)) = (group, m.makes.as_ref()) {
                    let label = "new slots start here";
                    let w = d.sans_width(t.size.label, label) + pad * 2.5;
                    let chip = controls::chip_in(d, t, (r.x + r.w - w - pad, y + 4.0), label, if m.starts.is_some() { "on" } else { "rest" });
                    if !g.factory {
                        self.hits.push((chip, Ask::StartHere { bundle: g.id.clone(), master: m.address.clone(), on: m.starts.is_none() }));
                    }
                }
                y += row;
            }
            y += pad * 0.5;
        }
        // after the last bundle: the body can run far below what the panel shows
        let r = controls::button(d, t, (a.x + pad, y.min(bottom), h), "New bundle", "quiet", "rest");
        self.hits.push((r, Ask::NewBundle));
    }
}
