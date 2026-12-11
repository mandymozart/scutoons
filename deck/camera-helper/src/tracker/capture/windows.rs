//! #1215 U11: Windows' camera through Media Foundation, one frame at a time.
//!
//! Media Foundation's source reader is the platform's one camera path: the first video device is opened, the reader is asked
//! for RGB32 (or RGB24 when the device will not hand out 32-bit), and each `ReadSample` gives one frame that is copied into
//! an RGB8 [`Frame`] and released. No sample, buffer or bitmap is kept: `next_frame` blocks for the camera's next picture,
//! and the frame it answers is the only one alive.
//!
//! COM and Media Foundation are started once per camera and shut down when the camera drops, so a helper that stops leaves
//! nothing behind. A camera that is absent, busy or unplugged is a sentence in the error, which the helper writes to the
//! deck as `camera.face: unavailable`; nothing here panics.

use std::ptr::null_mut;

use windows::core::Interface;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaType, IMFSourceReader, MFCreateAttributes, MFCreateDeviceSource,
    MFCreateMediaType, MFCreateSourceReaderFromMediaSource, MFGetStrideForBitmapInfoHeader,
    MFMediaType_Video, MFShutdown, MFStartup, MFVideoFormat_RGB24, MFVideoFormat_RGB32,
    MFSTARTUP_FULL, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READERF_ENDOFSTREAM,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_VERSION,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

use super::super::image::Frame;

/// `RPC_E_CHANGED_MODE`: COM is already initialized with another threading model; the process is usable, we must not
/// uninitialize it.
const RPC_E_CHANGED_MODE: i32 = 0x8001_0106u32 as i32;

/// the source reader's stream index for "the first video stream"
fn stream() -> u32 {
    MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32
}

/// A Media Foundation camera: the reader, the frame's size and the pixel layout it hands out.
pub struct Camera {
    reader: IMFSourceReader,
    width: u32,
    height: u32,
    /// the reader's bytes per row, signed as Media Foundation writes it: positive rows bottom-up, negative top-down
    stride: i32,
    /// true when the reader answers RGB24 rather than RGB32
    rgb24: bool,
    named: String,
    /// shut Media Foundation and COM down after the reader has been released
    _session: Session,
}

/// Media Foundation and COM, started together and shut down in the reverse order. Declared after the reader, so the
/// reader's COM object is released first.
struct Session {
    com: bool,
    media: bool,
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            if self.media {
                let _ = MFShutdown();
            }
            if self.com {
                CoUninitialize();
            }
        }
    }
}

impl Camera {
    /// Open the first video device the machine offers, in RGB32 (or RGB24 when it insists).
    pub fn open() -> Result<Camera, String> {
        unsafe { open_inner() }
    }
}

fn size_of(media_type: &IMFMediaType) -> Result<(u32, u32), String> {
    let packed = unsafe { media_type.GetUINT64(&MF_MT_FRAME_SIZE) }
        .map_err(|e| format!("the camera's frame size: {e}"))?;
    let width = (packed >> 32) as u32;
    let height = packed as u32;
    if width == 0 || height == 0 {
        return Err("the camera says its frames have no size".to_string());
    }
    Ok((width, height))
}

/// the bytes per row Media Foundation would use for this frame, bottom-up (positive) unless it says top-down
fn stride_of(media_type: &IMFMediaType, width: u32, rgb24: bool) -> i32 {
    let fallback = width as i32 * if rgb24 { 3 } else { 4 };
    if let Ok(stride) = unsafe { media_type.GetUINT32(&MF_MT_DEFAULT_STRIDE) } {
        let stride = stride as i32;
        if stride.unsigned_abs() >= width * if rgb24 { 3 } else { 4 } {
            return stride;
        }
    }
    let format = if rgb24 {
        MFVideoFormat_RGB24
    } else {
        MFVideoFormat_RGB32
    };
    unsafe { MFGetStrideForBitmapInfoHeader(format.data1, width) }.unwrap_or(fallback)
}

unsafe fn open_inner() -> Result<Camera, String> {
    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let com = hr.is_ok();
    if !com && hr.0 != RPC_E_CHANGED_MODE {
        return Err(format!("COM could not start ({hr:?})"));
    }
    let mut session = Session { com, media: false };
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }
        .map_err(|e| format!("Media Foundation could not start ({e})"))?;
    session.media = true;

    let mut attributes: Option<IMFAttributes> = None;
    unsafe { MFCreateAttributes(&mut attributes, 1) }
        .map_err(|e| format!("the camera's attributes: {e}"))?;
    let attributes = attributes.ok_or_else(|| "the camera's attributes are empty".to_string())?;
    unsafe {
        attributes.SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )
    }
    .map_err(|e| format!("the camera's source type: {e}"))?;

    let source = unsafe { MFCreateDeviceSource(&attributes) }
        .map_err(|e| format!("no camera was found ({e})"))?;
    let reader = unsafe { MFCreateSourceReaderFromMediaSource(&source, None::<&IMFAttributes>) }
        .map_err(|e| format!("the camera's reader: {e}"))?;
    unsafe { reader.SetStreamSelection(stream(), true) }
        .map_err(|e| format!("the camera's video stream: {e}"))?;

    // RGB32 first: the shortest conversion to the RGB the tracker reads; RGB24 for a device that refuses 32-bit
    let mut rgb24 = false;
    let mut media_type = media_type_rgb32()?;
    if unsafe { reader.SetCurrentMediaType(stream(), None, &media_type) }.is_err() {
        rgb24 = true;
        media_type = media_type_rgb24()?;
        unsafe { reader.SetCurrentMediaType(stream(), None, &media_type) }
            .map_err(|e| format!("the camera will not send RGB ({e})"))?;
    }
    let settled = unsafe { reader.GetCurrentMediaType(stream()) }
        .map_err(|e| format!("the camera's media type: {e}"))?;
    let (width, height) = size_of(&settled)?;
    let stride = stride_of(&settled, width, rgb24);
    let named = name_of(&source);
    Ok(Camera {
        reader,
        width,
        height,
        stride,
        rgb24,
        named,
        _session: session,
    })
}

fn media_type_rgb32() -> Result<IMFMediaType, String> {
    let media_type =
        unsafe { MFCreateMediaType() }.map_err(|e| format!("the camera's media type: {e}"))?;
    unsafe {
        media_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|e| format!("the camera's media type: {e}"))?;
        media_type
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(|e| format!("the camera's colour: {e}"))?;
    }
    Ok(media_type)
}

fn media_type_rgb24() -> Result<IMFMediaType, String> {
    let media_type =
        unsafe { MFCreateMediaType() }.map_err(|e| format!("the camera's media type: {e}"))?;
    unsafe {
        media_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|e| format!("the camera's media type: {e}"))?;
        media_type
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB24)
            .map_err(|e| format!("the camera's colour: {e}"))?;
    }
    Ok(media_type)
}

/// the device's friendly name, for the helper's log line; a nameless device is still a camera
fn name_of(source: &windows::Win32::Media::MediaFoundation::IMFMediaSource) -> String {
    use windows::Win32::Media::MediaFoundation::MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME;
    let attributes: Result<IMFAttributes, _> = source.cast();
    let Ok(attributes) = attributes else {
        return "camera".to_string();
    };
    let mut buffer = [0u16; 128];
    let mut size = 0u32;
    unsafe {
        attributes.GetString(
            &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME,
            &mut buffer,
            Some(&mut size),
        )
    }
    .ok();
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    if end == 0 {
        "camera".to_string()
    } else {
        String::from_utf16_lossy(&buffer[..end])
    }
}

impl super::super::capture::Capture for Camera {
    fn next_frame(&mut self) -> Result<Frame, String> {
        let mut flags = 0u32;
        let mut sample: Option<windows::Win32::Media::MediaFoundation::IMFSample> = None;
        unsafe {
            self.reader
                .ReadSample(stream(), 0, None, Some(&mut flags), None, Some(&mut sample))
        }
        .map_err(|e| format!("the camera stopped ({e})"))?;
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            return Err("the camera ended its stream".to_string());
        }
        let sample = sample.ok_or_else(|| "the camera gave no picture".to_string())?;
        let buffer = unsafe { sample.ConvertToContiguousBuffer() }
            .map_err(|e| format!("the camera's picture: {e}"))?;
        let mut pointer: *mut u8 = null_mut();
        let mut length = 0u32;
        unsafe { buffer.Lock(&mut pointer, None, Some(&mut length)) }
            .map_err(|e| format!("the camera's picture: {e}"))?;
        let copied = self.copy(pointer, length as usize);
        unsafe { buffer.Unlock() }.ok();
        copied
    }

    fn describe(&self) -> String {
        format!(
            "{} · {}x{} · {}",
            self.named,
            self.width,
            self.height,
            if self.rgb24 { "RGB24" } else { "RGB32" }
        )
    }
}

impl Camera {
    /// copy one reader buffer into an RGB8 frame, undoing the stride's padding and its bottom-up rows
    fn copy(&self, pointer: *mut u8, length: usize) -> Result<Frame, String> {
        let bytes_per_pixel = if self.rgb24 { 3 } else { 4 };
        let row_bytes = self.width as usize * bytes_per_pixel;
        let stride = self.stride.unsigned_abs() as usize;
        if stride < row_bytes {
            return Err(format!(
                "the camera's row is {stride} bytes, less than its {row_bytes} pixels"
            ));
        }
        let needed = stride * (self.height as usize - 1) + row_bytes;
        if length < needed {
            return Err(format!(
                "the camera's picture is {length} bytes, less than the {needed} its size needs"
            ));
        }
        let mut rgb = vec![0u8; self.width as usize * self.height as usize * 3];
        for y in 0..self.height as usize {
            let source_row = if self.stride < 0 {
                y
            } else {
                self.height as usize - 1 - y
            };
            let row =
                unsafe { std::slice::from_raw_parts(pointer.add(source_row * stride), row_bytes) };
            let out = &mut rgb[y * self.width as usize * 3..(y + 1) * self.width as usize * 3];
            if self.rgb24 {
                for (pixel, chunk) in out.chunks_exact_mut(3).zip(row.chunks_exact(3)) {
                    pixel[0] = chunk[2];
                    pixel[1] = chunk[1];
                    pixel[2] = chunk[0];
                }
            } else {
                for (pixel, chunk) in out.chunks_exact_mut(3).zip(row.chunks_exact(4)) {
                    pixel[0] = chunk[2];
                    pixel[1] = chunk[1];
                    pixel[2] = chunk[0];
                }
            }
        }
        Ok(Frame::new(self.width, self.height, rgb))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stream_index_is_media_foundations_first_video_stream() {
        assert_eq!(stream(), (-4i32) as u32);
    }
}
