//! The deck's MIDI and DMX patch, selected by venue. No rig or show document owns these assignments.
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Venue {
    /// The shared Controls MIDI patch format.
    pub midi: String,
    /// The deck-outputs configuration and mapping table.
    pub outputs: Option<toml::Table>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StageEnvironment {
    pub active: String,
    pub venues: BTreeMap<String, Venue>,
}

impl StageEnvironment {
    pub fn path() -> PathBuf {
        std::env::var_os("DECK_TOML").map(PathBuf::from)
            .map_or_else(|| crate::cache::default_dir().join("stage-environment.toml"), |file| file.with_file_name("stage-environment.toml"))
    }

    pub fn read(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).context("Invalid stage environment TOML"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).with_context(|| format!("Read {}", path.display())),
        }
    }

    pub fn venue(&self) -> Option<&Venue> {
        self.venues.get(&self.active)
    }

    #[cfg(all(feature = "events", feature = "midi"))]
    /// The deck's controls: the scene's own lines first (#1255: a rig's sensor wires, `Scene::controls`), then the venue's
    /// MIDI text. A line the deck cannot use is said, never dropped silently.
    pub fn controls(&self, graph: &deck_space::graph::Graph, scene: &str) -> deck_space::controls::Controls {
        let paths: Vec<_> = graph.nodes.iter().flat_map(|node| {
            node.kind.inputs().iter()
                .filter(|port| port.ty == deck_space::graph::PortType::Control)
                .map(move |port| format!("{}.{}", node.id, port.name))
        }).collect();
        let mut controls = deck_space::controls::Controls::new(&paths);
        let venue = self.venue().map(|venue| venue.midi.as_str()).unwrap_or_default();
        for line in controls.load_text(&format!("{scene}{venue}")) {
            tracing::warn!("controls: '{line}' is no line this deck can use – left out");
        }
        controls
    }

    pub fn edit(&mut self, line: &str) -> Result<()> {
        let args: Vec<_> = line.split_whitespace().collect();
        match args.as_slice() {
            ["venue", name] if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') => {
                self.active = name.to_string();
                self.venues.entry(self.active.clone()).or_default();
            }
            ["cc", channel, cc, path] => {
                let channel: u8 = channel.parse()?;
                let cc: u8 = cc.parse()?;
                if !(1..=16).contains(&channel) || cc > 127 || !path.contains('.') {
                    bail!("Use cc <channel 1–16> <controller 0–127> <node.port>.");
                }
                let venue = self.venues.get_mut(&self.active).context("Choose a venue first.")?;
                let prefix = format!("cc {channel} {cc} ");
                let mut patch: Vec<_> = venue.midi.lines().filter(|line| !line.starts_with(&prefix) && line.split_whitespace().last() != Some(*path)).collect();
                let binding = format!("{prefix}{path}");
                patch.push(&binding);
                venue.midi = patch.join("\n");
            }
            ["dmx", channel, path] => {
                let channel: u16 = channel.parse()?;
                if !(1..=512).contains(&channel) || !path.contains('.') {
                    bail!("Use dmx <channel 1–512> <node.port>.");
                }
                let venue = self.venues.get_mut(&self.active).context("Choose a venue first.")?;
                let outputs = venue.outputs.get_or_insert_with(toml::Table::new);
                outputs.entry("dmx").or_insert(toml::Value::String("auto".into()));
                let rows = outputs.entry("map").or_insert(toml::Value::Array(Vec::new())).as_array_mut()
                    .context("The venue's output map must be an array.")?;
                let from = toml::Value::String((*path).into());
                let dmx = toml::Value::Integer(i64::from(channel));
                rows.retain_mut(|row| {
                    let Some(targets) = row.get_mut("to").and_then(toml::Value::as_array_mut) else { return true };
                    targets.retain(|entry| entry.get("dmx") != Some(&dmx));
                    !targets.is_empty()
                });
                let target = toml::Value::Table(toml::Table::from_iter([("dmx".to_string(), dmx)]));
                rows.push(toml::Value::Table(toml::Table::from_iter([
                    ("from".to_string(), from), ("to".to_string(), toml::Value::Array(vec![target])),
                ])));
            }
            _ => bail!("Use venue <name>, cc <channel> <controller> <node.port>, or dmx <channel> <node.port>."),
        }
        Ok(())
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&tmp, toml::to_string_pretty(self)?)?;
        if let Err(error) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(error).with_context(|| format!("Save {}", path.display()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_venue_owns_its_midi_and_dmx_patch() {
        let mut environment = StageEnvironment::default();
        for command in ["venue nave", "cc 1 74 voice.index", "dmx 12 voice.index", "venue foyer", "cc 2 4 voice.index", "dmx 32 voice.index"] {
            environment.edit(command).unwrap();
        }
        let mut loaded: StageEnvironment = toml::from_str(&toml::to_string(&environment).unwrap()).unwrap();
        assert_eq!(loaded.venue().unwrap().midi, "cc 2 4 voice.index");
        assert_eq!(loaded.venue().unwrap().outputs.as_ref().unwrap()["map"][0]["to"][0]["dmx"].as_integer(), Some(32));
        loaded.edit("venue nave").unwrap();
        assert_eq!(loaded.venue().unwrap().midi, "cc 1 74 voice.index");
        assert_eq!(loaded.venue().unwrap().outputs.as_ref().unwrap()["map"][0]["to"][0]["dmx"].as_integer(), Some(12));
    }

    #[test]
    fn the_active_midi_patch_runs_through_shared_controls() {
        let mut environment = StageEnvironment::default();
        environment.edit("venue nave").unwrap();
        environment.edit("cc 1 74 voice.index").unwrap();
        let mut controls = deck_space::controls::Controls::new(&["voice.index"]);
        assert!(controls.load_text(&environment.venue().unwrap().midi).is_empty());
        assert_eq!(controls.midi(&[0xB0, 74, 127]), deck_space::controls::Midi::Set("voice.index", 1.0));
    }

    #[cfg(feature = "outputs")]
    #[test]
    fn the_active_dmx_patch_is_an_output_plan() {
        let mut environment = StageEnvironment::default();
        environment.edit("venue nave").unwrap();
        environment.edit("dmx 12 voice.index").unwrap();
        let outputs = environment.venue().unwrap().outputs.as_ref().unwrap();
        let plan = deck_outputs::config::parse(outputs, Some(&["voice.index".into()]), &|_| Err("Unexpected profile.".into())).unwrap();
        assert!(plan.targets.iter().any(|target| target.wire == deck_outputs::config::Wire::Dmx { ch: 12, fine: None }));
    }
}
