//! #1215 U11: Linux's camera through V4L2, one frame at a time.
//!
//! The kernel's video4linux2 interface, with no libv4l, no bindgen and no C++: a device is opened, asked for YUYV (or RGB24)
//! at 640 x 480, given four memory-mapped buffers, and each `next_frame` waits for one buffer (`VIDIOC_DQBUF`), copies it
//! into an RGB8 [`Frame`] and hands the buffer back (`VIDIOC_QBUF`). Nothing is kept: the frame lives from the dequeue to
//! the sample it makes.
//!
//! The ioctl numbers and structure layouts are the kernel's 64-bit ones (`videodev2.h`); decks are 64-bit, and a 32-bit
//! build does not compile this file's ioctl sizes by accident – the kernel would refuse the request, which the caller reports
//! as `camera.face: unavailable`.
//!
//! `DECK_CAMERA` names another device node (`/dev/video2`); without it the first camera `/dev/video0` is read.

use std::ffi::CString;

use super::super::image::Frame;

const VIDEO_CAPTURE: u32 = 1;
const MEMORY_MMAP: u32 = 1;
const FIELD_ANY: u32 = 0;
const CAP_VIDEO_CAPTURE: u32 = 0x0000_0001;
const CAP_STREAMING: u32 = 0x0400_0000;

/// `YUYV`, four pixels' bytes per two pixels
const PIX_FMT_YUYV: u32 = 0x5659_5559;
/// `RGB3`, three bytes per pixel
const PIX_FMT_RGB24: u32 = 0x3342_4752;

const VIDIOC_QUERYCAP: u64 = 0x8068_5600;
const VIDIOC_S_FMT: u64 = 0xc0d0_5605;
const VIDIOC_REQBUFS: u64 = 0xc014_5608;
const VIDIOC_QUERYBUF: u64 = 0xc058_5609;
const VIDIOC_QBUF: u64 = 0xc058_560f;
const VIDIOC_DQBUF: u64 = 0xc058_5611;
const VIDIOC_STREAMON: u64 = 0x4004_5612;
const VIDIOC_STREAMOFF: u64 = 0x4004_5613;

/// four buffers: enough that the driver never waits on this side, few enough that a frame is never old
const BUFFERS: u32 = 4;
const WIDTH: u32 = 640;
const HEIGHT: u32 = 480;

#[repr(C)]
struct Capability {
    driver: [u8; 16],
    card: [u8; 32],
    bus_info: [u8; 32],
    version: u32,
    capabilities: u32,
    device_caps: u32,
    reserved: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PixFormat {
    width: u32,
    height: u32,
    pixelformat: u32,
    field: u32,
    bytesperline: u32,
    sizeimage: u32,
    colorspace: u32,
    priv_: u32,
    flags: u32,
    ycbcr_enc: u32,
    quantization: u32,
    xfer_func: u32,
}

#[repr(C, align(8))]
struct Format {
    type_: u32,
    pix: PixFormat,
    /// the kernel's union is 200 bytes; a pixel format is 48 of them
    _rest: [u8; 200 - 48],
}

impl Format {
    fn new(pix: PixFormat) -> Format {
        Format {
            type_: VIDEO_CAPTURE,
            pix,
            _rest: [0; 200 - 48],
        }
    }
}

#[repr(C)]
struct RequestBuffers {
    count: u32,
    type_: u32,
    memory: u32,
    capabilities: u32,
    reserved: [u32; 1],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Timecode {
    type_: u32,
    flags: u32,
    frames: u8,
    seconds: u8,
    minutes: u8,
    hours: u8,
    userbits: [u8; 4],
}

/// `struct v4l2_buffer` as the 64-bit kernel lays it out: 88 bytes, its memory union 8-byte aligned.
#[repr(C)]
struct Buffer {
    index: u32,
    type_: u32,
    bytesused: u32,
    flags: u32,
    field: u32,
    timestamp: libc::timeval,
    timecode: Timecode,
    sequence: u32,
    memory: u32,
    m: u64,
    length: u32,
    reserved2: u32,
    request_fd: i32,
    _pad: u32,
}

impl Buffer {
    fn zeroed(index: u32) -> Buffer {
        Buffer {
            index,
            type_: VIDEO_CAPTURE,
            bytesused: 0,
            flags: 0,
            field: FIELD_ANY,
            timestamp: libc::timeval {
                tv_sec: 0,
                tv_usec: 0,
            },
            timecode: Timecode {
                type_: 0,
                flags: 0,
                frames: 0,
                seconds: 0,
                minutes: 0,
                hours: 0,
                userbits: [0; 4],
            },
            sequence: 0,
            memory: MEMORY_MMAP,
            m: 0,
            length: 0,
            reserved2: 0,
            request_fd: -1,
            _pad: 0,
        }
    }
}

/// A V4L2 camera: the open node, its frame layout, and the buffers mapped into this process.
pub struct Camera {
    fd: i32,
    width: u32,
    height: u32,
    pixels: u32,
    buffers: Vec<(*mut u8, usize)>,
    named: String,
}

impl Camera {
    pub fn open() -> Result<Camera, String> {
        let path = std::env::var("DECK_CAMERA").unwrap_or_else(|_| "/dev/video0".to_string());
        let node = CString::new(path.clone()).map_err(|e| format!("{path}: {e}"))?;
        let fd = unsafe { libc::open(node.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) };
        if fd < 0 {
            return Err(format!("{path}: {}", std::io::Error::last_os_error()));
        }
        let mut camera = Camera {
            fd,
            width: 0,
            height: 0,
            pixels: 0,
            buffers: Vec::new(),
            named: path.clone(),
        };
        if let Err(why) = camera.setup() {
            return Err(format!("{path}: {why}"));
        }
        Ok(camera)
    }

    fn setup(&mut self) -> Result<(), String> {
        let mut capabilities = Capability {
            driver: [0; 16],
            card: [0; 32],
            bus_info: [0; 32],
            version: 0,
            capabilities: 0,
            device_caps: 0,
            reserved: [0; 3],
        };
        self.ioctl(VIDIOC_QUERYCAP, &mut capabilities)
            .map_err(|e| format!("not a video device: {e}"))?;
        let caps = if capabilities.device_caps != 0 {
            capabilities.device_caps
        } else {
            capabilities.capabilities
        };
        if caps & CAP_VIDEO_CAPTURE == 0 || caps & CAP_STREAMING == 0 {
            return Err("this device does not capture video".to_string());
        }
        let named = String::from_utf8_lossy(&capabilities.card)
            .trim_end_matches('\0')
            .to_string();
        if !named.is_empty() {
            self.named = named;
        }
        // YUYV first (the common webcam format), then RGB24; a driver may answer another format, which is refused by name
        for format in [PIX_FMT_YUYV, PIX_FMT_RGB24] {
            let mut request = Format::new(PixFormat {
                width: WIDTH,
                height: HEIGHT,
                pixelformat: format,
                field: FIELD_ANY,
                ..PixFormat::default()
            });
            if self.ioctl(VIDIOC_S_FMT, &mut request).is_err() {
                continue;
            }
            let settled = request.pix;
            if settled.pixelformat != format || settled.width == 0 || settled.height == 0 {
                continue;
            }
            self.width = settled.width;
            self.height = settled.height;
            self.pixels = format;
            return self.map_buffers();
        }
        Err("the camera offered neither YUYV nor RGB24".to_string())
    }

    fn map_buffers(&mut self) -> Result<(), String> {
        let mut request = RequestBuffers {
            count: BUFFERS,
            type_: VIDEO_CAPTURE,
            memory: MEMORY_MMAP,
            capabilities: 0,
            reserved: [0],
        };
        self.ioctl(VIDIOC_REQBUFS, &mut request)
            .map_err(|e| format!("the camera's buffers: {e}"))?;
        if request.count < 1 {
            return Err("the camera gave no buffer".to_string());
        }
        for index in 0..request.count {
            let mut buffer = Buffer::zeroed(index);
            self.ioctl(VIDIOC_QUERYBUF, &mut buffer)
                .map_err(|e| format!("buffer {index}: {e}"))?;
            if buffer.length == 0 {
                return Err(format!("buffer {index} has no length"));
            }
            let pointer = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    buffer.length as usize,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    self.fd,
                    buffer.m as libc::off_t,
                )
            };
            if pointer == libc::MAP_FAILED {
                return Err(format!(
                    "buffer {index}: {}",
                    std::io::Error::last_os_error()
                ));
            }
            self.buffers
                .push((pointer as *mut u8, buffer.length as usize));
        }
        self.ioctl(VIDIOC_STREAMON, std::ptr::null_mut::<u32>())
            .map_err(|e| format!("the camera's stream: {e}"))?;
        Ok(())
    }

    fn ioctl<T>(&self, request: u64, value: *mut T) -> Result<(), String> {
        let result = unsafe { libc::ioctl(self.fd, request as libc::c_ulong, value) };
        if result < 0 {
            Err(std::io::Error::last_os_error().to_string())
        } else {
            Ok(())
        }
    }

    /// copy one mapped buffer into an RGB8 frame, undoing the camera's own layout
    fn copy(&self, bytes: &[u8]) -> Result<Frame, String> {
        let width = self.width as usize;
        let height = self.height as usize;
        let mut rgb = vec![0u8; width * height * 3];
        if self.pixels == PIX_FMT_RGB24 {
            if bytes.len() < width * height * 3 {
                return Err(format!(
                    "the camera sent {} bytes for a {} x {} RGB frame",
                    bytes.len(),
                    width,
                    height
                ));
            }
            rgb.copy_from_slice(&bytes[..width * height * 3]);
            return Ok(Frame::new(self.width, self.height, rgb));
        }
        // YUYV: Y0 U Y1 V, two pixels per four bytes
        if bytes.len() < width * height * 2 {
            return Err(format!(
                "the camera sent {} bytes for a {} x {} YUYV frame",
                bytes.len(),
                width,
                height
            ));
        }
        for (pair, out) in bytes[..width * height * 2]
            .chunks_exact(4)
            .zip(rgb.chunks_exact_mut(6))
        {
            let y0 = pair[0] as f32;
            let u = pair[1] as f32 - 128.0;
            let y1 = pair[2] as f32;
            let v = pair[3] as f32 - 128.0;
            let (r0, g0, b0) = yuv(y0, u, v);
            let (r1, g1, b1) = yuv(y1, u, v);
            out.copy_from_slice(&[r0, g0, b0, r1, g1, b1]);
        }
        Ok(Frame::new(self.width, self.height, rgb))
    }
}

/// one BT.601 full-range YUV pixel as RGB
fn yuv(y: f32, u: f32, v: f32) -> (u8, u8, u8) {
    let r = (y + 1.402 * v).clamp(0.0, 255.0);
    let g = (y - 0.344_136 * u - 0.714_136 * v).clamp(0.0, 255.0);
    let b = (y + 1.772 * u).clamp(0.0, 255.0);
    (r as u8, g as u8, b as u8)
}

impl super::super::capture::Capture for Camera {
    fn next_frame(&mut self) -> Result<Frame, String> {
        let mut buffer = Buffer::zeroed(0);
        self.ioctl(VIDIOC_DQBUF, &mut buffer)
            .map_err(|e| format!("the camera stopped ({e})"))?;
        let index = buffer.index as usize;
        let Some(&(pointer, length)) = self.buffers.get(index) else {
            return Err(format!(
                "the camera answered buffer {index} of {}",
                self.buffers.len()
            ));
        };
        let used = (buffer.bytesused as usize).min(length);
        let bytes = unsafe { std::slice::from_raw_parts(pointer, used) };
        let copied = self.copy(bytes);
        // hand the buffer back even when its frame was refused: the camera has no other way to continue
        let _ = self.ioctl(VIDIOC_QBUF, &mut buffer);
        copied
    }

    fn describe(&self) -> String {
        format!(
            "{} · {}x{} · {}",
            self.named,
            self.width,
            self.height,
            if self.pixels == PIX_FMT_RGB24 {
                "RGB24"
            } else {
                "YUYV"
            }
        )
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        if self.fd >= 0 {
            let _ = self.ioctl(VIDIOC_STREAMOFF, std::ptr::null_mut::<u32>());
            for (pointer, length) in self.buffers.drain(..) {
                unsafe { libc::munmap(pointer as *mut libc::c_void, length) };
            }
            unsafe { libc::close(self.fd) };
            self.fd = -1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yuyv_converts_by_the_bt_601_matrix() {
        // a neutral grey: Y = 128 with U = V = 128
        assert_eq!(yuv(128.0, 0.0, 0.0), (128, 128, 128));
        assert_eq!(yuv(0.0, 0.0, 0.0), (0, 0, 0));
        assert_eq!(yuv(255.0, 0.0, 0.0), (255, 255, 255));
    }

    #[test]
    fn a_yuyv_buffer_of_one_pair_is_two_pixels() {
        let camera = Camera {
            fd: -1,
            width: 2,
            height: 1,
            pixels: PIX_FMT_YUYV,
            buffers: Vec::new(),
            named: "test".to_string(),
        };
        let frame = camera.copy(&[128, 128, 128, 128]).unwrap();
        assert_eq!(frame.rgb(), &[128, 128, 128, 128, 128, 128]);
    }

    #[test]
    fn the_format_and_buffer_layouts_are_the_kernel_sizes() {
        assert_eq!(std::mem::size_of::<Format>(), 208);
        assert_eq!(std::mem::size_of::<Buffer>(), 88);
        assert_eq!(std::mem::size_of::<RequestBuffers>(), 20);
        assert_eq!(std::mem::size_of::<Capability>(), 104);
    }
}
