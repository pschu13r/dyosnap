//! After a recording: preview it, pick start and end on a timeline, then save.
//! Frames are decoded by an ffmpeg child process at reduced size, only while
//! playing or scrubbing, so the app stays idle otherwise.

use crate::editor::{MIN_WINDOW, TOP_BAR_H};
use crate::platform::TempFile;
use crate::settings::VideoFormat;
use egui::{ColorImage, Vec2, vec2};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// Videos opened by the person may come from anywhere. `-protocol_whitelist file` stops
// ffmpeg from following links inside a file (playlists, network URLs) to other places.
// `-format_whitelist` stops ffmpeg from guessing another format from the content: a crafted
// ".mp4" could otherwise be read as an HLS playlist or ffconcat file and pull in local
// files. We only open mp4/mov/m4v, and ffmpeg's "mov" demuxer covers all of them. (GIF is
// only an export format here, never an input.)
const INPUT_FORMATS: &str = "mov";

/// Linux: the preview sets the pace of the playing picture itself. ffmpeg's `-re` together
/// with `-ss` can first wait as long as the part the seek skips (ffmpeg 8.0 does, 9.1 on
/// macOS does not): after a pause or with a trimmed start the picture stood still.
const PACE_HERE: bool = cfg!(target_os = "linux");

/// Height of the strip below the picture in the new video window; it holds the timeline.
pub const STRIP_H: f32 = 78.0;
/// Small pictures along the timeline.
pub const THUMBNAILS: usize = 8;

/// The video window for a video of `natural` points on a screen with `screen` points free:
/// `editor::window_for` with the higher strip.
pub fn window_for(natural: Vec2, screen: Vec2) -> (Vec2, bool) {
    let bars = TOP_BAR_H + STRIP_H;
    let max = screen * 0.75 - vec2(0.0, bars);
    let k = (max.x / natural.x).min(max.y / natural.y).min(1.0);
    let pic = (natural * k).round();
    let size = vec2(pic.x.max(MIN_WINDOW.x), (pic.y + bars).max(MIN_WINDOW.y));
    let flush = (size.x - pic.x).abs() < 1.0 && (size.y - bars - pic.y).abs() < 1.0;
    (size, flush)
}

/// Size of a timeline picture: 96 pixels high, in the video's shape within limits.
fn thumbnail_size(video: [u32; 2]) -> [usize; 2] {
    let w = (video[0] as f32 * 96.0 / video[1].max(1) as f32).round();
    [(w as usize).clamp(16, 384), 96]
}

/// What the thread that makes the timeline's pictures shares with the window.
#[derive(Default)]
struct Thumbnails {
    new: Mutex<Vec<(usize, ColorImage)>>,
    /// The video view is gone: no more pictures.
    dropped: AtomicBool,
}

pub struct Probe {
    pub duration: f32,
    pub size: [u32; 2],
    pub fps: Option<f32>,
    pub has_audio: bool,
}

/// Reads the frame rate from a stream line like `..., 29.97 fps, 29.97 tbr, ...`.
fn parse_fps(line: &str) -> Option<f32> {
    let before = &line[..line.find(" fps")?];
    before.rsplit([' ', ',']).next()?.parse().ok()
}

/// Reads duration and size from ffmpeg's description of the file.
pub fn probe(ffmpeg: &Path, file: &Path) -> Option<Probe> {
    let out = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            INPUT_FORMATS,
            "-i",
        ])
        .arg(file)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stderr);
    let mut duration = None;
    let mut size = None;
    let mut fps = None;
    let mut has_audio = false;
    for line in text.lines() {
        has_audio |= line.contains("Stream #") && line.contains("Audio:");
        if let Some(i) = line.find("Duration: ") {
            let t = &line[i + 10..];
            let t = t.split(',').next().unwrap_or("");
            let parts: Vec<f32> = t.split(':').filter_map(|p| p.trim().parse().ok()).collect();
            if parts.len() == 3 {
                duration = Some(parts[0] * 3600.0 + parts[1] * 60.0 + parts[2]);
            }
        }
        if line.contains("Video:") && fps.is_none() {
            fps = parse_fps(line);
        }
        if line.contains("Video:") && size.is_none() {
            for tok in line.split([' ', ',']) {
                if let Some((a, b)) = tok.split_once('x')
                    && let (Ok(w), Ok(h)) = (a.parse::<u32>(), b.parse::<u32>())
                    && w > 1
                    && h > 1
                {
                    size = Some([w, h]);
                    break;
                }
            }
        }
    }
    Some(Probe {
        duration: duration?,
        size: size?,
        fps,
        has_audio,
    })
}

pub struct VideoView {
    pub path: PathBuf,
    /// Set for a recording of this run: `path` is its temp file. `None` for the person's own
    /// file, which is never deleted.
    pub temp: Option<Arc<TempFile>>,
    pub ffmpeg: Option<PathBuf>,
    pub duration: f32,
    pub size: [u32; 2],
    pub fps: Option<f32>,
    pub trim: (f32, f32),
    pub pos: f32,
    pub name: String,
    pub saved: Option<PathBuf>,
    /// The name `saved` was made with: after a change of the name, Save writes a new file.
    pub saved_name: String,
    preview_size: [u32; 2],
    frame: Arc<Mutex<Option<ColorImage>>>,
    pub tex: Option<egui::TextureHandle>,
    generation: Arc<AtomicU64>,
    /// ffmpeg gave no still picture for the last one asked for.
    failed: Arc<AtomicBool>,
    play_started: Option<(Instant, f32)>,
    has_audio: bool,
    /// The ffmpeg that plays the sound while the picture plays.
    sound: Option<Child>,
    /// Tells videos (and, by the high bit, pictures) apart for the window's size.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    serial: u64,
    /// Video pixels per point of the recorded area; 1 for a video from a file.
    ppp: f32,
    /// `None` until the timeline asks for its pictures.
    thumbnails: Option<Arc<Thumbnails>>,
    pub thumbs: [Option<egui::TextureHandle>; THUMBNAILS],
    /// The file name is a text field right now.
    pub naming: bool,
    pub focus_name: bool,
}

impl VideoView {
    /// The file another app is to open: the saved copy, else the recording's temp file,
    /// which `keep` then holds so that it stays when the video closes.
    pub fn file_for_player(&self, keep: &mut Vec<Arc<TempFile>>) -> PathBuf {
        if let Some(p) = &self.saved {
            return p.clone();
        }
        keep.extend(self.temp.clone());
        self.path.clone()
    }

    pub fn new(
        path: PathBuf,
        ffmpeg: Option<PathBuf>,
        name: String,
        fallback_duration: f32,
    ) -> Self {
        let pr = ffmpeg.as_deref().and_then(|f| probe(f, &path));
        let (duration, size, fps, has_audio) = match &pr {
            Some(p) => (p.duration, p.size, p.fps, p.has_audio),
            None => (fallback_duration, [0, 0], None, false),
        };
        let max_w = 1280u32;
        let preview_size = if size[0] > max_w {
            let h = (size[1] as f32 * max_w as f32 / size[0] as f32) as u32 / 2 * 2;
            [max_w, h.max(2)]
        } else {
            size
        };
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        Self {
            path,
            temp: None,
            ffmpeg: if pr.is_some() { ffmpeg } else { None },
            duration,
            size,
            fps,
            trim: (0.0, duration),
            pos: 0.0,
            name,
            saved: None,
            saved_name: String::new(),
            preview_size,
            frame: Arc::new(Mutex::new(None)),
            tex: None,
            generation: Arc::new(AtomicU64::new(0)),
            failed: Arc::new(AtomicBool::new(false)),
            play_started: None,
            has_audio,
            sound: None,
            serial: (1 << 63) | SERIAL.fetch_add(1, Ordering::Relaxed),
            ppp: 1.0,
            thumbnails: None,
            thumbs: Default::default(),
            naming: false,
            focus_name: false,
        }
    }

    /// A recording of an area `width` points wide on a screen of `scale`: the video is then
    /// as large in points as that area. The pixels say more than the screen does (a low
    /// quality recording is half as large).
    pub fn set_recorded_area(&mut self, width: f32, scale: f32) {
        self.ppp = if self.size[0] > 0 && width > 0.0 {
            self.size[0] as f32 / width
        } else {
            scale.max(1.0)
        };
    }

    /// What the video window is sized for, as `EditorWindow::sync` takes it: a number for
    /// this video, its pixels and the pixels per point.
    pub fn window_shape(&self) -> (u64, [u32; 2], f32) {
        // Unknown without ffmpeg: a plain 16 : 9 window.
        let px = if self.size[0] > 0 {
            self.size
        } else {
            [(800.0 * self.ppp) as u32, (450.0 * self.ppp) as u32]
        };
        (self.serial, px, self.ppp)
    }

    /// Linux: the window was made anew, so the preview and the timeline's pictures have to be
    /// sent to the graphics card again. The next frames ask for them.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn forget_textures(&mut self) {
        self.tex = None;
        self.thumbs = Default::default();
        if let Some(t) = self.thumbnails.take() {
            t.dropped.store(true, Ordering::Relaxed);
        }
    }

    /// The video's size in points, as recorded.
    pub fn natural_size(&self) -> Vec2 {
        vec2(self.size[0] as f32, self.size[1] as f32) / self.ppp
    }

    /// The timeline pictures made since the last call, with their places. The first call
    /// starts the thread that makes them.
    pub fn new_thumbnails(&mut self, ctx: &egui::Context) -> Vec<(usize, ColorImage)> {
        match &self.thumbnails {
            Some(t) => t
                .new
                .lock()
                .map(|mut v| std::mem::take(&mut *v))
                .unwrap_or_default(),
            None => {
                self.thumbnails = Some(self.make_thumbnails(ctx));
                Vec::new()
            }
        }
    }

    fn make_thumbnails(&self, ctx: &egui::Context) -> Arc<Thumbnails> {
        let shared = Arc::new(Thumbnails::default());
        let Some(ffmpeg) = self
            .ffmpeg
            .clone()
            .filter(|_| self.can_preview() && self.duration > 0.0)
        else {
            return shared;
        };
        let out = shared.clone();
        let (path, duration) = (self.path.clone(), self.duration);
        let [w, h] = thumbnail_size(self.size);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let filter = format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}");
            let grab = |at: f32| {
                let frame = Command::new(&ffmpeg)
                    .args([
                        "-hide_banner",
                        "-loglevel",
                        "error",
                        "-protocol_whitelist",
                        "file",
                    ])
                    .args([
                        "-format_whitelist",
                        INPUT_FORMATS,
                        "-ss",
                        &format!("{at:.3}"),
                        "-i",
                    ])
                    .arg(&path)
                    .args([
                        "-frames:v",
                        "1",
                        "-an",
                        "-vf",
                        &filter,
                        "-f",
                        "rawvideo",
                        "-pix_fmt",
                        "rgba",
                        "-",
                    ])
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output()
                    .ok()?;
                (frame.stdout.len() == w * h * 4)
                    .then(|| ColorImage::from_rgba_unmultiplied([w, h], &frame.stdout))
            };
            // A very short video may have no frame at a later time: the one before stays.
            let mut last = None;
            for i in 0..THUMBNAILS {
                if out.dropped.load(Ordering::SeqCst) {
                    return;
                }
                let at = (i as f32 + 0.5) / THUMBNAILS as f32 * duration;
                if let Some(img) = grab(at) {
                    last = Some(img);
                } else if last.is_none() {
                    // A single frame lies before the first time asked for.
                    last = grab(0.0);
                }
                if let Some(img) = &last
                    && let Ok(mut v) = out.new.lock()
                {
                    v.push((i, img.clone()));
                    ctx.request_repaint();
                }
            }
        });
        shared
    }

    pub fn can_preview(&self) -> bool {
        self.ffmpeg.is_some() && self.preview_size[0] > 0
    }

    pub fn is_playing(&self) -> bool {
        self.play_started.is_some()
    }

    pub fn is_trimmed(&self) -> bool {
        self.trim.0 > 0.05 || self.trim.1 < self.duration - 0.05
    }

    /// The saved file that already is what Save would write as `ext`: nothing was trimmed,
    /// and neither the name nor the format changed since.
    pub fn saved_as(&self, ext: &str) -> Option<&Path> {
        self.saved.as_deref().filter(|p| {
            !self.is_trimmed()
                && self.saved_name == self.name
                && p.extension().is_some_and(|e| e == ext)
        })
    }

    /// Takes a freshly decoded frame, if any.
    pub fn take_frame(&self) -> Option<ColorImage> {
        self.frame.lock().ok()?.take()
    }

    /// Advances the play position; returns true while playing.
    pub fn tick(&mut self) -> bool {
        if let Some((start, from)) = self.play_started {
            self.pos = from + start.elapsed().as_secs_f32();
            if self.pos >= self.trim.1 {
                self.pos = self.trim.1;
                // Let the sound play out; it ends by itself right after.
                self.generation.fetch_add(1, Ordering::SeqCst);
                self.play_started = None;
                return false;
            }
            return true;
        }
        false
    }

    /// Stops playing. A still picture that is being decoded still arrives: saving the video
    /// stops it too, right after a recording asked for the first picture.
    pub fn stop(&mut self) {
        if self.play_started.take().is_some() {
            self.generation.fetch_add(1, Ordering::SeqCst);
        }
        self.stop_sound();
    }

    /// Whether the still picture could not be decoded.
    pub fn preview_failed(&self) -> bool {
        self.failed.load(Ordering::SeqCst)
    }

    fn stop_sound(&mut self) {
        if let Some(mut c) = self.sound.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    /// Plays the sound from `from` for `secs` seconds, next to the picture.
    fn play_sound(&mut self, from: f32, secs: f32) {
        self.stop_sound();
        let Some(ffmpeg) = &self.ffmpeg else { return };
        if !self.has_audio {
            return;
        }
        self.sound = Command::new(ffmpeg)
            // No -re here: the sound card sets the pace (see sound_output_args).
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-protocol_whitelist",
                "file",
            ])
            .args(["-format_whitelist", INPUT_FORMATS])
            // Read only up to the end of the trim; the padding after it is silence.
            .args([
                "-ss",
                &format!("{from:.3}"),
                "-t",
                &format!("{:.3}", secs.max(0.05)),
                "-i",
            ])
            .arg(&self.path)
            .args(["-t", &format!("{:.3}", secs.max(0.05) + 0.3), "-vn"])
            .args(crate::platform::sound_output_args())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok();
    }

    pub fn play(&mut self, ctx: &egui::Context) {
        if !self.can_preview() {
            return;
        }
        if self.pos >= self.trim.1 - 0.05 || self.pos < self.trim.0 {
            self.pos = self.trim.0;
        }
        self.play_started = Some((Instant::now(), self.pos));
        self.decode(ctx, self.pos, Some(self.trim.1 - self.pos));
        self.play_sound(self.pos, self.trim.1 - self.pos);
    }

    /// Shows the single frame at `t`.
    pub fn seek(&mut self, ctx: &egui::Context, t: f32) {
        self.stop();
        self.pos = t.clamp(0.0, self.duration);
        self.decode(ctx, self.pos, None);
    }

    fn decode(&self, ctx: &egui::Context, from: f32, play_for: Option<f32>) {
        let Some(ffmpeg) = self.ffmpeg.clone() else {
            return;
        };
        let gen_id = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.generation.clone();
        let slot = self.frame.clone();
        let failed = self.failed.clone();
        failed.store(false, Ordering::SeqCst);
        let path = self.path.clone();
        let [w, h] = self.preview_size;
        let ctx = ctx.clone();
        // When this playing started (the clock `tick` goes by) and the frames per second
        // to show, if the pace is set here.
        let pace = (PACE_HERE && play_for.is_some()).then(|| {
            let start = self
                .play_started
                .map_or_else(Instant::now, |(start, _)| start);
            (start, self.fps.unwrap_or(30.0).clamp(1.0, 60.0))
        });
        std::thread::spawn(move || {
            let mut cmd = Command::new(ffmpeg);
            cmd.args(["-hide_banner", "-loglevel", "error"]);
            if play_for.is_some() && pace.is_none() {
                cmd.arg("-re");
            }
            cmd.args([
                "-protocol_whitelist",
                "file",
                "-format_whitelist",
                INPUT_FORMATS,
                "-ss",
                &format!("{from:.3}"),
                "-i",
            ])
            .arg(&path);
            match play_for {
                Some(d) => {
                    cmd.args(["-t", &format!("{:.3}", d.max(0.05))]);
                }
                None => {
                    cmd.args(["-frames:v", "1"]);
                }
            }
            // Paced here, each frame has to stand for the same time: recordings may not.
            let filter = match pace {
                Some((_, rate)) => format!("fps={rate}:start_time=0,scale={w}:{h}"),
                None => format!("scale={w}:{h}"),
            };
            cmd.args([
                "-an", "-vf", &filter, "-f", "rawvideo", "-pix_fmt", "rgba", "-",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
            // A still picture that never came, and was not replaced by a later request.
            let give_up = |shown: bool| {
                if play_for.is_none() && !shown && generation.load(Ordering::SeqCst) == gen_id {
                    failed.store(true, Ordering::SeqCst);
                    ctx.request_repaint();
                }
            };
            let Ok(mut child) = cmd.spawn() else {
                return give_up(false);
            };
            let Some(mut out) = child.stdout.take() else {
                return give_up(false);
            };
            let mut shown = false;
            let mut frames = 0u32;
            let mut buf = vec![0u8; (w * h * 4) as usize];
            loop {
                if generation.load(Ordering::SeqCst) != gen_id {
                    break;
                }
                if out.read_exact(&mut buf).is_err() {
                    break;
                }
                // Waiting here also holds ffmpeg back: its pipe fills up.
                if let Some((start, rate)) = pace {
                    let due = start + Duration::from_secs_f32(frames as f32 / rate);
                    std::thread::sleep(due.saturating_duration_since(Instant::now()));
                    frames += 1;
                }
                if generation.load(Ordering::SeqCst) != gen_id {
                    break;
                }
                let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &buf);
                if let Ok(mut s) = slot.lock() {
                    *s = Some(img);
                    shown = true;
                }
                ctx.request_repaint();
            }
            let _ = child.kill();
            let _ = child.wait();
            give_up(shown);
        });
    }

    /// Writes the chosen part of the video to `dest` in the chosen format. Blocks; run it on a thread.
    pub fn export(
        path: PathBuf,
        ffmpeg: Option<PathBuf>,
        o: ExportOptions,
        dest: PathBuf,
    ) -> Result<PathBuf, String> {
        if let Some(d) = dest.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let Some(ff) = ffmpeg else {
            return std::fs::copy(&path, &dest)
                .map(|_| dest)
                .map_err(|e| format!("Could not save the video: {e}"));
        };
        if o.trim.is_none() && o.same_format {
            return std::fs::copy(&path, &dest)
                .map(|_| dest)
                .map_err(|e| format!("Could not save the video: {e}"));
        }
        let mut cmd = Command::new(ff);
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-protocol_whitelist",
            "file",
        ]);
        cmd.args(["-format_whitelist", INPUT_FORMATS]);
        if let Some((s, _)) = o.trim {
            cmd.args(["-ss", &format!("{s:.3}")]);
        }
        cmd.arg("-i").arg(&path);
        if let Some((s, e)) = o.trim {
            cmd.args(["-t", &format!("{:.3}", (e - s).max(0.1))]);
        }
        match o.format {
            VideoFormat::Gif => {
                let scale = o.gif_scale.clamp(0.1, 1.0);
                let (colors, dither) = o.gif_palette.palette();
                // Never more frames than the recording has.
                let fps = o.gif_fps.min(o.fps).clamp(1, 30);
                let filter = format!(
                    "fps={fps},scale=trunc(iw*{scale:.3}/2)*2:-2:flags=lanczos,split[a][b];[a]palettegen=max_colors={colors}:stats_mode=diff[p];[b][p]paletteuse={dither}"
                );
                cmd.args(["-an", "-filter_complex", &filter, "-loop", "0"]);
            }
            VideoFormat::Mp4 | VideoFormat::Mov => {
                if o.trim.is_none() {
                    // Only the container changes: no re-encoding needed.
                    cmd.args(["-c", "copy"]);
                } else {
                    cmd.args(crate::platform::video_encoder_args(
                        o.quality.video_q(),
                        o.size[0],
                        o.size[1],
                        o.fps,
                    ))
                    .args(crate::platform::audio_encoder_args());
                }
                if o.format == VideoFormat::Mp4 {
                    cmd.args(["-movflags", "+faststart"]);
                }
            }
        }
        let ok = cmd
            .arg(&dest)
            .stdin(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            Ok(dest)
        } else {
            Err("Could not save the video.".into())
        }
    }
}

/// How a video is saved.
pub struct ExportOptions {
    pub trim: Option<(f32, f32)>,
    pub format: VideoFormat,
    pub gif_fps: u32,
    /// Colors of the GIF.
    pub gif_palette: crate::settings::GifQuality,
    /// Size of the GIF relative to the recording (0.1–1.0).
    pub gif_scale: f32,
    /// The recording is already in the wanted format.
    pub same_format: bool,
    /// Size of the video in pixels, for the encoder's bit rate.
    pub size: [u32; 2],
    /// Frame rate of the video.
    pub fps: u32,
    /// Picture quality when the video is encoded again (a trimmed MP4 or MOV).
    pub quality: crate::settings::Quality,
}

impl Drop for VideoView {
    fn drop(&mut self) {
        // Ends the picture threads and the sound.
        if let Some(t) = &self.thumbnails {
            t.dropped.store(true, Ordering::SeqCst);
        }
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A video view whose "ffmpeg" is `program`.
    #[cfg(unix)]
    fn still(program: &str) -> VideoView {
        let mut v = VideoView::new(PathBuf::new(), None, String::new(), 1.0);
        v.ffmpeg = Some(PathBuf::from(program));
        v.preview_size = [2, 2];
        v
    }

    #[cfg(unix)]
    fn wait_for(done: impl Fn() -> bool) -> bool {
        let start = Instant::now();
        while !done() && start.elapsed().as_secs() < 10 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        done()
    }

    /// Saving a recording right after it ended stops the video; its first picture was lost.
    #[cfg(unix)]
    #[test]
    fn stopping_keeps_the_still_picture_on_its_way() {
        // `echo` answers with its arguments: more than the 16 bytes of a 2 x 2 picture.
        let mut v = still("/bin/echo");
        v.seek(&egui::Context::default(), 0.0);
        v.stop();
        assert!(wait_for(|| v.frame.lock().is_ok_and(|f| f.is_some())));
        assert!(!v.preview_failed());
    }

    #[cfg(unix)]
    #[test]
    fn no_picture_from_ffmpeg_is_not_loading_for_ever() {
        let mut v = still(if cfg!(target_os = "macos") {
            "/usr/bin/true"
        } else {
            "/bin/true"
        });
        v.seek(&egui::Context::default(), 0.0);
        assert!(wait_for(|| v.preview_failed()));
    }

    /// A file in the temp folder and a video view of it.
    fn video_of_a_file() -> (PathBuf, VideoView) {
        let path = crate::platform::temp_file("test", "mp4");
        std::fs::write(&path, b"x").unwrap();
        let v = VideoView::new(path.clone(), None, String::new(), 1.0);
        (path, v)
    }

    #[test]
    fn a_recordings_temp_file_goes_with_its_last_holder() {
        let (path, mut v) = video_of_a_file();
        v.temp = Some(Arc::new(TempFile::new(path.clone())));
        let export = v.temp.clone();
        drop(v);
        assert!(path.exists());
        drop(export);
        assert!(!path.exists());
    }

    #[test]
    fn the_persons_own_video_stays() {
        let (path, v) = video_of_a_file();
        let mut keep = Vec::new();
        v.file_for_player(&mut keep);
        drop(v);
        assert!(keep.is_empty() && path.exists());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_recording_given_to_a_player_stays_until_quit() {
        let (path, mut v) = video_of_a_file();
        v.temp = Some(Arc::new(TempFile::new(path.clone())));
        let mut keep = Vec::new();
        assert_eq!(v.file_for_player(&mut keep), path);
        drop(v);
        assert!(path.exists());
        // What `prepare_quit` does.
        keep.clear();
        assert!(!path.exists());
    }

    #[test]
    fn a_recording_is_as_large_in_points_as_its_area() {
        let mut v = VideoView::new(PathBuf::new(), None, String::new(), 1.0);
        // Full quality on a 2x screen, then low quality, which halves the pixels.
        for size in [[1600, 900], [800, 450]] {
            v.size = size;
            v.set_recorded_area(800.0, 2.0);
            assert_eq!(v.natural_size(), vec2(800.0, 450.0));
        }
    }

    #[test]
    fn the_video_window_has_the_higher_strip() {
        let screen = vec2(1600.0, 1000.0);
        // Small enough: the picture at its real size between the bars.
        assert_eq!(
            window_for(vec2(900.0, 500.0), screen),
            (vec2(900.0, 638.0), true)
        );
        // Too large: 75% of the screen, the picture keeps its shape.
        let (size, flush) = window_for(vec2(3200.0, 1800.0), screen);
        assert!(
            flush && size.y == 750.0 && (size.x - 612.0 * 16.0 / 9.0).abs() < 1.0,
            "{size}"
        );
        assert_eq!(window_for(vec2(200.0, 120.0), screen), (MIN_WINDOW, false));
    }

    #[test]
    fn timeline_pictures_stay_within_limits() {
        assert_eq!(thumbnail_size([1920, 1080]), [171, 96]);
        assert_eq!(thumbnail_size([4000, 200]), [384, 96]);
        assert_eq!(thumbnail_size([10, 2000]), [16, 96]);
    }

    #[test]
    fn fps_is_read_from_the_stream_line() {
        let l = "  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(progressive), 1920x1080, 1200 kb/s, 29.97 fps, 29.97 tbr, 15360 tbn (default)";
        assert_eq!(parse_fps(l), Some(29.97));
        assert_eq!(
            parse_fps("Video: h264, 1920x1080, 30 fps, 30 tbr"),
            Some(30.0)
        );
        assert_eq!(parse_fps("Video: h264, 1920x1080, 30 tbr"), None);
    }
}
