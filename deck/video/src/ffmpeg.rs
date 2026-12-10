use crate::Preset;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What `ffmpeg -version` says about the build.
#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    /// the first line as printed: "ffmpeg version git-2020-04-17-889ad93 Copyright ..."
    pub line: String,
    /// the version word: "6.1.1" or "git-2020-04-17-889ad93"
    pub word: String,
    /// the major number of a release build; None for a git build
    pub major: Option<u32>,
    /// the date of a git build ("2020-04-17")
    pub date: Option<String>,
}

impl Version {
    pub fn parse(output: &str) -> Option<Version> {
        let line = output.lines().next()?.trim().to_string();
        let word = line.strip_prefix("ffmpeg version ")?.split_whitespace().next()?.to_string();
        let major = word.split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse().ok()).filter(|_| word.starts_with(|c: char| c.is_ascii_digit()));
        let date = word.strip_prefix("git-").map(|rest| rest.chars().take(10).collect::<String>()).filter(|d| d.len() == 10);
        Some(Version { line, word, major, date })
    }

    /// "ffmpeg 6.1.1" or "ffmpeg git build of 2020-04-17", for sentences and for a version's `based`
    pub fn label(&self) -> String {
        match (&self.major, &self.date) {
            (None, Some(date)) => format!("ffmpeg git build of {date}"),
            _ => format!("ffmpeg {}", self.word),
        }
    }
}

/// Where to look for ffmpeg, in this order. Each is optional so a test can say exactly where.
#[derive(Debug, Clone, Default)]
pub struct Search {
    /// the path in the deck's settings: a file
    pub settings: Option<PathBuf>,
    /// the folder of the deck's own binary (a bundled copy lies beside it)
    pub beside: Option<PathBuf>,
    /// the PATH's folders
    pub path: Vec<PathBuf>,
}

impl Search {
    /// settings path given, the running binary's folder, the PATH
    pub fn machine(settings: Option<PathBuf>) -> Search {
        let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
        let path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        Search { settings, beside, path }
    }

    fn candidates(&self) -> Vec<(String, PathBuf)> {
        let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
        let mut all = Vec::new();
        if let Some(p) = &self.settings {
            all.push(("the settings".to_string(), p.clone()));
        }
        if let Some(dir) = &self.beside {
            all.push(("beside the deck".to_string(), dir.join(name)));
        }
        all.extend(self.path.iter().map(|dir| ("the PATH".to_string(), dir.join(name))));
        all
    }
}

/// The program found and its version. Nothing here installs, replaces or removes a file.
#[derive(Debug, Clone)]
pub struct Ffmpeg {
    pub program: PathBuf,
    pub version: Version,
}

impl Ffmpeg {
    /// The first candidate that answers `-version`. None: a sentence naming every place looked.
    pub fn find(search: &Search) -> Result<Ffmpeg, String> {
        let mut looked = Vec::new();
        for (whence, program) in search.candidates() {
            if !program.is_file() {
                looked.push(format!("{} ({whence}, no file)", program.display()));
                continue;
            }
            match Self::probe(&program) {
                Ok(version) => return Ok(Ffmpeg { program, version }),
                Err(why) => looked.push(format!("{} ({whence}, {why})", program.display())),
            }
        }
        let places = if looked.is_empty() { "nowhere to look".to_string() } else { looked.join("; ") };
        Err(format!("Render needs ffmpeg 6 or newer; none was found (looked in {places}). Install it or set its path in the settings."))
    }

    pub fn probe(program: &Path) -> Result<Version, String> {
        let out = Command::new(program).arg("-version").stdin(Stdio::null()).output().map_err(|e| format!("it did not start: {e}"))?;
        if !out.status.success() {
            return Err("it did not answer -version".to_string());
        }
        Version::parse(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| "it is not ffmpeg".to_string())
    }

    /// the encoders this build lists (the list is only a first look: some listed ones do not encode)
    pub fn encoders(&self) -> Result<Vec<String>, String> {
        let out = Command::new(&self.program).args(["-hide_banner", "-encoders"]).stdin(Stdio::null()).output().map_err(|e| format!("{} did not start: {e}", self.version.label()))?;
        let text = String::from_utf8_lossy(&out.stdout);
        Ok(text.lines().filter_map(|l| l.split_whitespace().nth(1)).map(str::to_string).collect())
    }

    /// Whether this build has the encoder a preset names. Err says by name what it cannot do.
    pub fn can(&self, preset: &Preset) -> Result<(), String> {
        if self.encoders()?.contains(&preset.needs) {
            return Ok(());
        }
        let old = match self.version.major {
            Some(m) if m < 6 => format!(" ({} is older than 6)", self.version.label()),
            _ => String::new(),
        };
        Err(format!("Preset {} needs the encoder {}, which {} does not have{old}.", preset.name, preset.needs, self.version.label()))
    }
}
