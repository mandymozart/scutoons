//! Shared text for the Deck's Spores projection and widget.

use crate::spore_checks::{WireKind, WireRefusal};
use crate::spore_network::{CarriedKind, Signal};

#[derive(Clone, Copy, Default)]
pub enum Language {
    #[default]
    English,
    German,
}

impl WireRefusal {
    pub fn sentence(&self, language: Language) -> String {
        let german = matches!(language, Language::German);
        match self {
            Self::MissingPort => if german { "Dieser Anschluss fehlt." } else { "This port is missing." }.into(),
            Self::Direction => if german { "Ein Kabel verbindet einen Ausgang mit einem Eingang." } else { "A wire connects an outlet to an inlet." }.into(),
            Self::InvalidDeclaration => if german { "Dieser Anschluss hat eine ungültige Typangabe." } else { "This port has an invalid type declaration." }.into(),
            Self::Duplicate => if german { "Diese Verbindung besteht bereits." } else { "These ports are wired already." }.into(),
            Self::Occupied => if german { "Dieser Eingang ist bereits belegt." } else { "This inlet already has a wire." }.into(),
            Self::Cycle => if german { "Dieses Kabel würde auf dieser Fläche einen Kreis schließen." } else { "This wire would close a loop on this canvas." }.into(),
            Self::Mismatch { output, input } => {
                let accepted = input.iter().map(|kind| kind_label(*kind, german))
                    .collect::<Vec<_>>().join(if german { " oder " } else { " or " });
                let output = kind_label(*output, german);
                if german {
                    format!("Dieser Ausgang führt {output}. Der Eingang erwartet {accepted}.")
                } else {
                    format!("This outlet carries {output}. The inlet takes {accepted}.")
                }
            }
        }
    }
}

fn kind_label(kind: WireKind, german: bool) -> &'static str {
    if !german {
        return kind.as_str();
    }
    match kind {
        WireKind::Carried(CarriedKind::Video) => "Video",
        WireKind::Carried(CarriedKind::Still) => "Standbild",
        WireKind::Carried(CarriedKind::Scene) | WireKind::Signal(Signal::Scene) => "Szene",
        WireKind::Carried(CarriedKind::Text) => "Text",
        WireKind::Carried(CarriedKind::Reference) => "Referenz",
        WireKind::Signal(Signal::Event) => "Ereignis",
        WireKind::Signal(Signal::Control) => "Steuerwert",
        WireKind::Signal(Signal::Clock) => "Takt",
        WireKind::Signal(Signal::Audio) => "Audio",
        WireKind::Signal(Signal::Picture) => "Bild",
        WireKind::Signal(Signal::Address) => "Adresse",
        WireKind::Signal(Signal::Vote) => "Stimme",
        WireKind::Signal(Signal::Far) => "Fernsignal",
        WireKind::Signal(Signal::Job) => "Auftrag",
        WireKind::Signal(Signal::Asset) => "Bibliotheksobjekt",
    }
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
    pub not_running_here: &'static str,
}

const EN: Text = Text {
    scene_bus: "scene",
    rig_bus: "rig",
    unmatched_local_port: "Stub has no matching local port.",
    unknown_incoming_audio_bus: "The incoming audio bus is unknown.",
    not_running_here: "not running here",
};

const DE: Text = Text {
    scene_bus: "Szene",
    rig_bus: "Rig",
    unmatched_local_port: "Kein passender lokaler Anschluss für diese Verbindung.",
    unknown_incoming_audio_bus: "Der eingehende Audiobus ist unbekannt.",
    not_running_here: "läuft hier nicht",
};
