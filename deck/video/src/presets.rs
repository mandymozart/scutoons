use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// one container file
    File,
    /// numbered pictures in a folder
    Sequence,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Preset {
    #[serde(skip)]
    pub name: String,
    pub purpose: String,
    pub kind: Kind,
    /// the file's extension (a sequence: the pictures')
    pub container: String,
    /// the ffmpeg encoder the row asks for
    pub needs: String,
    /// the codec takes only even widths and heights
    #[serde(default)]
    pub even: bool,
    pub video: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Presets(BTreeMap<String, Preset>);

impl Presets {
    /// the file shipped with the crate
    pub fn builtin() -> Presets {
        Self::parse(include_str!("../presets.toml")).expect("presets.toml is valid")
    }

    pub fn parse(text: &str) -> Result<Presets, String> {
        let rows: BTreeMap<String, Preset> = toml::from_str(text).map_err(|e| format!("The presets file is not valid: {e}"))?;
        Ok(Presets(rows.into_iter().map(|(name, mut p)| { p.name = name.clone(); (name, p) }).collect()))
    }

    pub fn get(&self, name: &str) -> Result<&Preset, String> {
        self.0.get(name).ok_or_else(|| format!("No preset named {name}; the presets are {}.", self.names().join(", ")))
    }

    /// One of the presets that makes one file (`share`, `edit-prores`): a sequence preset is a folder of pictures, which
    /// a caller that has one file to store cannot take, so it is refused by name with the file presets there are.
    pub fn file(&self, name: &str) -> Result<&Preset, String> {
        let preset = self.get(name)?;
        if preset.kind == Kind::File {
            return Ok(preset);
        }
        let files: Vec<&str> = self.0.values().filter(|p| p.kind == Kind::File).map(|p| p.name.as_str()).collect();
        Err(format!("Preset {} makes a sequence of pictures; the file presets are {}.", preset.name, files.join(", ")))
    }

    pub fn names(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }
}
