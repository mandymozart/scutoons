use deck_kit::editor::timeline::{Media, MediaLane, VideoFrame};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const STORY_FRAME: [usize; 2] = [64, 48];
pub const STORY_FRAMES_PER_ASSET: usize = 12;

#[derive(Deserialize)]
pub struct StoryFrame {
    pub time: f64,
    pub rgba: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StoryMedia {
    Audio {
        duration: f64,
        peaks: Vec<f32>,
    },
    Video {
        duration: f64,
        aspect: f32,
        frames: Vec<StoryFrame>,
    },
}

#[derive(Default)]
pub(super) struct MediaBook {
    assets: BTreeMap<String, (u64, StoryMedia)>,
    serial: u64,
}

impl MediaBook {
    pub fn add(&mut self, reference: String, asset: StoryMedia) -> Result<(), String> {
        let valid = match &asset {
            StoryMedia::Audio { duration, peaks } => {
                reference.starts_with("audio:")
                    && positive(*duration)
                    && !peaks.is_empty()
                    && peaks.len() <= 4096
                    && peaks
                        .iter()
                        .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            }
            StoryMedia::Video {
                duration,
                aspect,
                frames,
            } => {
                reference.starts_with("video:")
                    && positive(*duration)
                    && positive(f64::from(*aspect))
                    && !frames.is_empty()
                    && frames.len() <= STORY_FRAMES_PER_ASSET
                    && frames.iter().all(|f| {
                        f.time.is_finite()
                            && (0.0..*duration).contains(&f.time)
                            && f.rgba.len() == STORY_FRAME[0] * STORY_FRAME[1] * 4
                    })
            }
        };
        if !valid {
            return Err(format!("{reference}: invalid Story media preview"));
        }
        self.serial += 1;
        self.assets.insert(reference, (self.serial, asset));
        Ok(())
    }

    pub fn revision(&self) -> u64 {
        self.serial
    }

    pub fn retain(&mut self, refs: &[String]) {
        let before = self.assets.len();
        self.assets.retain(|reference, _| refs.contains(reference));
        if self.assets.len() != before {
            self.serial += 1;
        }
    }

    pub fn contains(&self, reference: &str) -> bool {
        self.assets.contains_key(reference)
    }

    pub fn duration(&self, reference: &str) -> f64 {
        match self.assets.get(reference) {
            Some((_, StoryMedia::Audio { duration, .. } | StoryMedia::Video { duration, .. })) => {
                *duration
            }
            None => 0.0,
        }
    }

    pub fn pictures(&self) -> Vec<(u64, &[u8])> {
        self.assets
            .values()
            .flat_map(|(serial, asset)| match asset {
                StoryMedia::Audio { .. } => Vec::new(),
                StoryMedia::Video { frames, .. } => frames
                    .iter()
                    .enumerate()
                    .map(|(i, f)| (key(*serial, i), f.rgba.as_slice()))
                    .collect(),
            })
            .collect()
    }

    pub fn lane(&self, reference: &str, start: f64) -> Option<MediaLane> {
        let (duration, media) = match self.assets.get(reference) {
            Some((_, StoryMedia::Audio { duration, peaks })) => {
                (*duration, Media::Audio(peaks.clone()))
            }
            Some((
                serial,
                StoryMedia::Video {
                    duration,
                    aspect,
                    frames,
                },
            )) => (
                *duration,
                Media::Video {
                    aspect: *aspect,
                    frames: frames
                        .iter()
                        .enumerate()
                        .map(|(i, f)| VideoFrame {
                            time: f.time,
                            picture: key(*serial, i),
                        })
                        .collect(),
                },
            ),
            _ => (
                0.0,
                Media::Video {
                    aspect: 1.0,
                    frames: Vec::new(),
                },
            ),
        };
        let label = reference
            .split_once(':')
            .map_or(reference, |(_, path)| path);
        MediaLane::new(label.into(), start, duration, media)
    }
}

fn key(serial: u64, index: usize) -> u64 {
    u64::MAX - serial * STORY_FRAMES_PER_ASSET as u64 - index as u64
}
fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}
