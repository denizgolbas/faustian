//! Deneme S10: simulator frames (JPEG, as v2's idb MJPEG stream gives them) decoded and drawn as
//! GPUI images, and the CPU that costs at 15 fps.
//!
//! - [`load_frames`], [`make_frames`]: the frame set both sides (v3 and the v2 harness) play.
//! - [`decode_bgra`]: JPEG → the BGRA [`gpui::RenderImage`] GPUI uploads to its sprite atlas.
//! - [`cpu_time`]: this process's user + system time (all threads).

use gpui::RenderImage;
use image::{ImageFormat, imageops::FilterType};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// v2's idb stream settings (`extension/devices/ios.js` `videoStream`): 15 fps, half size, q 0.6.
pub const V2_FPS: u32 = 15;
pub const V2_SCALE: f32 = 0.5;
pub const V2_QUALITY: u8 = 60;

/// The `*.jpg` files of `dir`, in name order, read into memory.
pub fn load_frames(dir: &Path) -> std::io::Result<Vec<Vec<u8>>> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "jpg"))
        .collect();
    paths.sort();
    paths.iter().map(std::fs::read).collect()
}

/// Makes `count` frames from one simulator screenshot the way the stream would show a list being
/// scrolled: scaled by [`V2_SCALE`], shifted `step` pixels further each frame (wrapping), JPEG at
/// [`V2_QUALITY`]. Every frame differs, so neither side can skip one as unchanged.
pub fn make_frames(
    screenshot: &Path,
    out: &Path,
    count: usize,
    step: u32,
) -> image::ImageResult<(u32, u32)> {
    let src = image::open(screenshot)?.to_rgb8();
    let (w, h) = (
        (src.width() as f32 * V2_SCALE).round() as u32,
        (src.height() as f32 * V2_SCALE).round() as u32,
    );
    let small = image::imageops::resize(&src, w, h, FilterType::Triangle);
    std::fs::create_dir_all(out)?;
    for i in 0..count {
        let shift = (i as u32 * step) % h;
        let mut f = image::RgbImage::new(w, h);
        for y in 0..h {
            let sy = (y + shift) % h;
            for x in 0..w {
                f.put_pixel(x, y, *small.get_pixel(x, sy));
            }
        }
        let mut bytes = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, V2_QUALITY);
        enc.encode_image(&f)?;
        std::fs::write(out.join(format!("{i:04}.jpg")), bytes)?;
    }
    Ok((w, h))
}

/// Decodes one JPEG into the BGRA image GPUI draws.
pub fn decode_bgra(jpeg: &[u8]) -> image::ImageResult<RenderImage> {
    let mut rgba = image::load_from_memory_with_format(jpeg, ImageFormat::Jpeg)?.to_rgba8();
    for px in rgba.pixels_mut() {
        px.0.swap(0, 2);
    }
    Ok(RenderImage::new(vec![image::Frame::new(rgba)]))
}

/// User + system CPU time of this process so far (every thread).
pub fn cpu_time() -> Duration {
    // SAFETY: getrusage only writes the struct we pass.
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    let tv = |t: libc::timeval| Duration::new(t.tv_sec as u64, t.tv_usec as u32 * 1000);
    tv(ru.ru_utime) + tv(ru.ru_stime)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_made_scrolled_and_decode_to_bgra() {
        let dir = std::env::temp_dir().join(format!("s10-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A 40×80 "screenshot": red top half, blue bottom half.
        let mut src = image::RgbImage::new(40, 80);
        for (_, y, p) in src.enumerate_pixels_mut() {
            *p = if y < 40 {
                image::Rgb([255, 0, 0])
            } else {
                image::Rgb([0, 0, 255])
            };
        }
        let shot = dir.join("shot.png");
        src.save(&shot).unwrap();
        let out = dir.join("frames");
        assert_eq!(make_frames(&shot, &out, 3, 20).unwrap(), (20, 40));
        let frames = load_frames(&out).unwrap();
        assert_eq!(frames.len(), 3);
        assert_ne!(frames[0], frames[1], "each frame is scrolled further");

        let img = decode_bgra(&frames[0]).unwrap();
        let px = &img.as_bytes(0).unwrap()[..4];
        // Top-left of frame 0 is red: BGRA puts it in byte 2.
        assert!(px[2] > 200 && px[0] < 60, "{px:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cpu_time_grows_with_work() {
        let a = cpu_time();
        let mut x = 0u64;
        for i in 0..20_000_000u64 {
            x = x.wrapping_mul(31).wrapping_add(i);
        }
        std::hint::black_box(x);
        assert!(cpu_time() > a);
    }
}
