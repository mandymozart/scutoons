//! Shared text for the Deck's Spores projection and widget.

#[derive(Clone, Copy, Default)]
pub enum Language {
    #[default]
    English,
    German,
}

impl Language {
    pub fn from_tag(tag: &str) -> Self {
        match tag.split(['-', '_']).next() {
            Some("de") => Self::German,
            _ => Self::English,
        }
    }

    pub fn text(self) -> &'static Text {
        match self {
            Self::English => &EN,
            Self::German => &DE,
        }
    }
}

pub struct Text {
    pub scene_bus: &'static str,
    pub rig_bus: &'static str,
    pub unmatched_local_port: &'static str,
    pub unknown_incoming_audio_bus: &'static str,
}

const EN: Text = Text {
    scene_bus: "scene",
    rig_bus: "rig",
    unmatched_local_port: "Stub has no matching local port.",
    unknown_incoming_audio_bus: "The incoming audio bus is unknown.",
};

const DE: Text = Text {
    scene_bus: "Szene",
    rig_bus: "Rig",
    unmatched_local_port: "Kein passender lokaler Anschluss für diese Verbindung.",
    unknown_incoming_audio_bus: "Der eingehende Audiobus ist unbekannt.",
};
