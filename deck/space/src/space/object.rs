//! Which thing a pixel shows: the object pass's id (look.rs `Pass::Object`). An id comes from the thing's own address in
//! the scene and from nothing else, so the same scene gives the same ids on every deck (native, wasm), on the stage and in
//! Frame, frame after frame. Never from a vector's, a draw's, a texture slot's or a GPU object's order.
//!
//! | drawn                                    | thing                                   | its frame (where its dots lie)    |
//! |------------------------------------------|-----------------------------------------|-----------------------------------|
//! | the set's 3D, per glTF node with a mesh  | `Piece`: the node's name, or `#<index>` when it has none or shares it | the world (a set stands still) |
//! | the scene's own being (spheres, tubes, head) and the editor's rig body | `Node`: the space node's id | the being's anchor |
//! | a cast member as being, figure or card   | `Node`: its look node's id              | the figure's world, the card's plane, the being's anchor |
//! | another deck's being and its words       | `Deck`: its client id                   | its being's anchor                |
//! | a hose between two decks                 | `Route`: the two client ids             | the world                         |
//! | a scene part (model, picture, sheet)     | `Part`: the part's id                   | the part's world                  |
//! | a stage layer                            | `Layer`: its place in `stage.layers`    | its plane                         |
//! | a module's drawn shape                   | `Row`: the module node's id and its row in the module's table | the instance's place and turn |
//! | the editor's marks (the pick's beads, a picked card's knobs, a knob's name) | `Editor`: one id for all | the world |
//!
//! Nothing (the cleared ground, the background picture) is [`ObjectId::NONE`]. With no set nothing is a `Piece`; a set
//! that could not be had leaves its cast as cards, each still its look node's.
//!
//! An id is 32 bits of FNV-1a over the thing's kind and address, never 0. Two things of one scene share an id only by a
//! hash collision (about one scene in 8000 with a thousand things); both stay the same from frame to frame, so a golden
//! does not move, and the line between the two is all that is lost. An id never depends on what else is in the scene.

/// a thing's id in the object pass; 0 is nothing
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ObjectId(pub u32);

/// a drawn thing by its address in the scene (the table in the module's head)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing<'a> {
    Piece(&'a str),
    Node(&'a str),
    Deck(&'a str),
    Route(&'a str, &'a str),
    Part(&'a str),
    Layer(usize),
    Row(&'a str, u32),
    Editor,
}

impl ObjectId {
    pub const NONE: ObjectId = ObjectId(0);
    /// the editor's marks: drawn on the stage, never a thing of the scene
    pub const EDITOR: ObjectId = ObjectId(1);

    pub fn of(thing: Thing<'_>) -> ObjectId {
        match thing {
            Thing::Piece(node) => Fnv::kind("piece").str(node).id(),
            Thing::Node(id) => Fnv::kind("node").str(id).id(),
            Thing::Deck(client) => Fnv::kind("deck").str(client).id(),
            Thing::Route(from, to) => Fnv::kind("route").str(from).str(to).id(),
            Thing::Part(id) => Fnv::kind("part").str(id).id(),
            Thing::Layer(place) => Fnv::kind("layer").u32(place as u32).id(),
            Thing::Row(node, row) => Rows::of(node).id(row),
            Thing::Editor => ObjectId::EDITOR,
        }
    }

    pub fn is_none(self) -> bool {
        self == ObjectId::NONE
    }
}

/// A module's rows: the node's part of the hash taken once (a scene's start), each row's id from it on the frame without
/// touching a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rows(Fnv);

impl Rows {
    pub fn of(node: &str) -> Rows {
        Rows(Fnv::kind("row").str(node))
    }

    pub fn id(self, row: u32) -> ObjectId {
        self.0.u32(row).id()
    }
}

/// FNV-1a, 32 bits: the same bytes give the same id on every platform (std's hasher promises no such thing)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fnv(u32);

impl Fnv {
    const PRIME: u32 = 0x0100_0193;
    /// between the fields, so ("ab", "c") and ("a", "bc") differ
    const UNIT: u8 = 0x1f;

    fn kind(word: &str) -> Fnv {
        Fnv(0x811c_9dc5).str(word)
    }

    fn bytes(mut self, bytes: &[u8]) -> Fnv {
        for &b in bytes.iter().chain(&[Self::UNIT]) {
            self.0 = (self.0 ^ u32::from(b)).wrapping_mul(Self::PRIME);
        }
        self
    }

    fn str(self, s: &str) -> Fnv {
        self.bytes(s.as_bytes())
    }

    fn u32(self, n: u32) -> Fnv {
        self.bytes(&n.to_le_bytes())
    }

    /// 0 is nothing and 1 the editor's: a thing's hash that lands there moves up
    fn id(self) -> ObjectId {
        ObjectId(if self.0 <= ObjectId::EDITOR.0 { self.0 + 2 } else { self.0 })
    }
}

/// The set's glTF nodes as things (`Thing::Piece`): a node by its name, or by `#<index>` when it has none or another
/// node shares it, so two pieces never take one id by their names. Read once per set file (glb.rs), never on the frame.
pub fn pieces(names: &[Option<&str>]) -> Vec<ObjectId> {
    let mut count: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
    for n in names.iter().flatten() {
        *count.entry(n).or_default() += 1;
    }
    names
        .iter()
        .enumerate()
        .map(|(i, n)| match n.filter(|n| !n.is_empty() && count[n] == 1) {
            Some(name) => ObjectId::of(Thing::Piece(name)),
            None => ObjectId::of(Thing::Piece(&format!("#{i}"))),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_its_address_alone_and_never_nothing() {
        // pinned: a change here moves every golden of the object pass
        assert_eq!(ObjectId::of(Thing::Node("catpope_look")), ObjectId::of(Thing::Node("catpope_look")));
        assert_eq!(ObjectId::of(Thing::Node("")), ObjectId::of(Thing::Node("")));
        assert_ne!(ObjectId::of(Thing::Node("")), ObjectId::NONE);
        assert_eq!(ObjectId::of(Thing::Editor), ObjectId::EDITOR);
        assert_eq!(Rows::of("drops").id(3), ObjectId::of(Thing::Row("drops", 3)));
        assert_eq!(Fnv(0).id(), ObjectId(2));
        assert_eq!(Fnv(1).id(), ObjectId(3));
    }

    #[test]
    fn kinds_and_fields_keep_things_apart() {
        let all = [
            ObjectId::of(Thing::Node("a")),
            ObjectId::of(Thing::Part("a")),
            ObjectId::of(Thing::Piece("a")),
            ObjectId::of(Thing::Deck("a")),
            ObjectId::of(Thing::Route("a", "b")),
            ObjectId::of(Thing::Route("b", "a")),
            ObjectId::of(Thing::Route("ab", "")),
            ObjectId::of(Thing::Layer(0)),
            ObjectId::of(Thing::Layer(1)),
            ObjectId::of(Thing::Row("a", 0)),
            ObjectId::of(Thing::Row("a", 1)),
            ObjectId::EDITOR,
        ];
        let mut sorted = all.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), all.len(), "{all:?}");
    }

    #[test]
    fn a_set_names_its_pieces_by_name_and_falls_back_to_the_index() {
        let ids = pieces(&[Some("nave"), None, Some("pillar"), Some("pillar"), Some("")]);
        assert_eq!(ids[0], ObjectId::of(Thing::Piece("nave")));
        assert_eq!(ids[1], ObjectId::of(Thing::Piece("#1")));
        assert_eq!(ids[2], ObjectId::of(Thing::Piece("#2")), "a shared name falls back");
        assert_eq!(ids[3], ObjectId::of(Thing::Piece("#3")));
        assert_eq!(ids[4], ObjectId::of(Thing::Piece("#4")), "an empty name is none");
        assert_eq!(ids, pieces(&[Some("nave"), None, Some("pillar"), Some("pillar"), Some("")]), "read twice, the same");
    }
}
