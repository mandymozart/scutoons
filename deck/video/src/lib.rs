//! deck-video: frames in, a video file out, through the ffmpeg program on the machine.
//!
//! One typed `Job` (frame size, frame rate, a preset's name, where the file goes), the presets file as the only place
//! that knows encoder arguments, `Ffmpeg::find` for the program (settings path, beside the deck, the PATH), and an
//! `Encoder` that takes RGBA frames one at a time and ends in a `Made` that names what made the file. A sequence preset
//! writes numbered pictures into a folder, and `archive` makes that folder one store-only zip, so it can be stored as
//! one file. Nothing here draws, decodes or plays: the frames come from the core (`Clip`), the file is read back by
//! deck-media.
mod archive;
mod ffmpeg;
mod job;
mod presets;

pub use archive::archive;
pub use ffmpeg::{Ffmpeg, Search, Version};
pub use job::{Encoder, Job, Made};
pub use presets::{Kind, Preset, Presets};
