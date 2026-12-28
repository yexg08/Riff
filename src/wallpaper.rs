//! a picture or a GIF of the person as the background of the window
//!
//! the file is copied beside the settings so moving the original changes
//! nothing and it is read and toned for the theme off the interface thread

use std::io::{BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use image::{AnimationDecoder as _, ImageDecoder as _};

/// the largest file that is read
const MOST_BYTES: u64 = 40 * 1024 * 1024;
/// frames kept of a GIF (a longer one keeps every second one and so on)
const MOST_FRAMES: usize = 120;
/// frames looked at before the rest of a GIF is left out
const MOST_SEEN: usize = 3000;
const STILL_SIDE: u32 = 1600;
const MOVING_SIDE: u32 = 640;
/// what a GIF that names no time gets
const UNTIMED: Duration = Duration::from_millis(100);
const PREFIX: &str = "wallpaper-";

pub struct Wallpaper {
    frames: Vec<(Arc<egui::ColorImage>, Duration)>,
    length: Duration,
}

impl Wallpaper {
    fn new(frames: Vec<(Arc<egui::ColorImage>, Duration)>) -> Self {
        let length = frames.iter().map(|(_, lasts)| *lasts).sum();
        Self { frames, length }
    }

    pub fn moves(&self) -> bool {
        self.frames.len() > 1
    }

    /// the frame shown `elapsed` after the start and how long it has left
    pub fn frame_at(&self, elapsed: Duration) -> (usize, Duration) {
        if !self.moves() || self.length.is_zero() {
            return (0, Duration::ZERO);
        }
        let mut at = Duration::from_nanos((elapsed.as_nanos() % self.length.as_nanos()) as u64);
        for (index, (_, lasts)) in self.frames.iter().enumerate() {
            if at < *lasts {
                return (index, *lasts - at);
            }
            at -= *lasts;
        }
        (0, Duration::ZERO)
    }

    pub fn frame(&self, index: usize) -> Arc<egui::ColorImage> {
        Arc::clone(&self.frames[index.min(self.frames.len() - 1)].0)
    }
}

fn limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(256 * 1024 * 1024);
    limits
}

fn bytes_of(path: &Path) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    BufReader::new(file)
        .take(MOST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MOST_BYTES {
        return Err("the file is too large".to_string());
    }
    Ok(bytes)
}

/// a frame at the size it is kept and as the theme wants it
fn ready(frame: image::DynamicImage, side: u32, soft: bool, dark: bool) -> Arc<egui::ColorImage> {
    let small = if soft {
        crate::images::soften(&frame)
    } else if frame.width().max(frame.height()) > side {
        frame
            .resize(side, side, image::imageops::FilterType::Triangle)
            .to_rgb8()
    } else {
        frame.to_rgb8()
    };
    Arc::new(crate::ui::backdrop::toned_image(&small, dark))
}

/// the parts of a picture that are see through show black
fn over_black(mut picture: image::RgbaImage) -> image::DynamicImage {
    for pixel in picture.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = (u16::from(*channel) * alpha / 255) as u8;
        }
        pixel[3] = 255;
    }
    image::DynamicImage::ImageRgba8(picture)
}

fn read_gif(bytes: &[u8], soft: bool, dark: bool) -> Result<Wallpaper, String> {
    let mut decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))
        .map_err(|error| error.to_string())?;
    decoder
        .set_limits(limits())
        .map_err(|error| error.to_string())?;
    let mut kept: Vec<(Arc<egui::ColorImage>, Duration)> = Vec::new();
    // how many frames of the file each kept one stands for
    let mut step = 1;
    for (seen, frame) in decoder.into_frames().take(MOST_SEEN).enumerate() {
        // a file cut short keeps what could be read
        let Ok(frame) = frame else { break };
        let (ms, by) = frame.delay().numer_denom_ms();
        let lasts = Duration::from_millis(u64::from(ms / by.max(1)));
        let lasts = if lasts < Duration::from_millis(20) {
            UNTIMED
        } else {
            lasts
        };
        if seen % step != 0 {
            if let Some(last) = kept.last_mut() {
                last.1 += lasts;
            }
            continue;
        }
        let picture = ready(over_black(frame.into_buffer()), MOVING_SIDE, soft, dark);
        kept.push((picture, lasts));
        if kept.len() > MOST_FRAMES {
            kept = kept
                .chunks(2)
                .map(|pair| (Arc::clone(&pair[0].0), pair.iter().map(|(_, t)| *t).sum()))
                .collect();
            step *= 2;
        }
    }
    if kept.is_empty() {
        return Err("the GIF has no frames".to_string());
    }
    Ok(Wallpaper::new(kept))
}

/// reads the picture at `path` (`soft` puts it out of focus)
pub fn read(path: &Path, soft: bool, dark: bool) -> Result<Wallpaper, String> {
    let bytes = bytes_of(path)?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    if reader.format() == Some(image::ImageFormat::Gif) {
        return read_gif(&bytes, soft, dark);
    }
    reader.limits(limits());
    let picture = reader.decode().map_err(|error| error.to_string())?;
    let still = ready(over_black(picture.to_rgba8()), STILL_SIDE, soft, dark);
    Ok(Wallpaper::new(vec![(still, Duration::ZERO)]))
}

/// copies a picture into `folder` once it is known to be one and drops the
/// copy of the one it replaces
pub fn keep(source: &Path, folder: &Path) -> Result<PathBuf, String> {
    read(source, false, true)?;
    let extension = source
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("img")
        .to_ascii_lowercase();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let target = folder.join(format!("{PREFIX}{stamp}.{extension}"));
    std::fs::copy(source, &target).map_err(|error| error.to_string())?;
    forget_others(folder, Some(&target));
    Ok(target)
}

/// removes the copies in `folder` but the one given
pub fn forget_others(folder: &Path, keep: Option<&Path>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let ours = entry.file_name().to_string_lossy().starts_with(PREFIX);
        if ours && Some(path.as_path()) != keep {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("riff-wallpaper-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn gif(path: &Path, frames: usize) {
        let file = std::fs::File::create(path).unwrap();
        let mut encoder = image::codecs::gif::GifEncoder::new(file);
        for index in 0..frames {
            let shade = (index * 7 % 250) as u8;
            let picture = image::RgbaImage::from_pixel(8, 8, image::Rgba([shade, 0, 0, 255]));
            let delay = image::Delay::from_numer_denom_ms(100, 1);
            encoder
                .encode_frame(image::Frame::from_parts(picture, 0, 0, delay))
                .unwrap();
        }
    }

    #[test]
    fn a_gif_plays_in_a_loop_and_a_long_one_is_thinned() {
        let folder = scratch("gif");
        let path = folder.join("short.gif");
        gif(&path, 3);
        let short = read(&path, false, true).unwrap();
        assert!(short.moves());
        assert_eq!(short.frames.len(), 3);
        assert_eq!(short.length, Duration::from_millis(300));
        assert_eq!(short.frame_at(Duration::from_millis(150)).0, 1);
        assert_eq!(short.frame_at(Duration::from_millis(350)).0, 0);
        let path = folder.join("long.gif");
        gif(&path, MOST_FRAMES * 2 + 5);
        let long = read(&path, false, true).unwrap();
        assert!(long.frames.len() <= MOST_FRAMES);
        // no time is lost with the frames that are left out
        assert_eq!(
            long.length,
            Duration::from_millis(100 * (MOST_FRAMES as u64 * 2 + 5))
        );
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn only_a_picture_is_kept_and_only_the_last_one() {
        let folder = scratch("keep");
        let config = folder.join("config");
        let text = folder.join("notes.png");
        std::fs::write(&text, "not a picture").unwrap();
        assert!(keep(&text, &config).is_err());
        let picture = folder.join("big.png");
        image::RgbImage::from_pixel(2000, 1000, image::Rgb([255, 255, 255]))
            .save(&picture)
            .unwrap();
        let first = keep(&picture, &config).unwrap();
        std::thread::sleep(Duration::from_millis(5));
        let second = keep(&picture, &config).unwrap();
        assert!(!first.exists() && second.exists());
        let still = read(&second, false, true).unwrap();
        assert!(!still.moves());
        let frame = still.frame(0);
        assert_eq!(
            frame.resolution(),
            [STILL_SIDE as usize, STILL_SIDE as usize / 2]
        );
        // white is toned down so light words can be read over it
        assert!(frame.pixels()[0].r() < 160, "{:?}", frame.pixels()[0]);
        forget_others(&config, None);
        assert!(!second.exists());
        let _ = std::fs::remove_dir_all(folder);
    }
}
