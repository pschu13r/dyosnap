//! The recording session: its state, starting it and the overlays shown while it runs.

use super::*;
use crate::recbar;

/// A recording that starts only once the selection windows are really off the screen.
/// ffmpeg's avfoundation input cannot leave our own windows out, and macOS needs a moment
/// after a window is removed before the compositor stops showing it.
#[cfg(not(target_os = "linux"))]
pub(in crate::app) struct PendingRec {
    pub rect: Rect,
    pub screen: usize,
    pub bounds: Rect,
    pub scale: f32,
    pub since: Instant,
    pub frames: u32,
}

#[cfg(not(target_os = "linux"))]
impl PendingRec {
    /// Frames painted after the windows were dropped, and the least time to wait.
    const FRAMES: u32 = 2;
    const DELAY: Duration = Duration::from_millis(120);
}

pub(in crate::app) struct RecState {
    pub(in crate::app) rec: Recorder,
    pub(in crate::app) rect: Rect,
    /// The screen being recorded (global points).
    pub(in crate::app) screen: Rect,
    pub(in crate::app) last_secs: u64,
    /// macOS: where the control bar (see `recbar`) was placed (the builder's position changes
    /// only when the bar grows, else it would fight a drag), and where it is now.
    #[cfg(target_os = "macos")]
    pub(in crate::app) bar_pos: Option<Pos2>,
    #[cfg(target_os = "macos")]
    pub(in crate::app) bar_seen: Option<Rect>,
    /// macOS: how long the time in the bar is, which its width follows.
    #[cfg(target_os = "macos")]
    pub(in crate::app) bar_chars: usize,
    /// macOS: the bar's window has no shadow, which would be recorded (see `recbar`).
    #[cfg(target_os = "macos")]
    pub(in crate::app) bar_flat: bool,
    /// Linux: the red frame around the area (KDE, Sway, Hyprland, COSMIC; not GNOME).
    /// Dropped with the recording, which removes it.
    #[cfg(target_os = "linux")]
    pub(in crate::app) frame: Option<crate::platform::RecFrame>,
}

impl DyoSnap {
    /// macOS: start a recording that was held back (see `PendingRec`). Runs every frame.
    #[cfg(not(target_os = "linux"))]
    pub(in crate::app) fn poll_pending_rec(&mut self, ctx: &egui::Context) {
        let Some(p) = &mut self.pending_rec else {
            return;
        };
        p.frames += 1;
        let left = PendingRec::DELAY.saturating_sub(p.since.elapsed());
        if p.frames < PendingRec::FRAMES || !left.is_zero() {
            ctx.request_repaint_after(left.max(Duration::from_millis(16)));
            return;
        }
        let Some(p) = self.pending_rec.take() else {
            return;
        };
        self.start_recording(ctx, p.rect, p.screen, p.bounds, p.scale);
    }

    pub(in crate::app) fn finish_recording(&mut self, ctx: &egui::Context) {
        let Some(r) = self.recording.take() else {
            return;
        };
        self.set_tray_recording(false);
        let dest = platform::temp_file("screencast", "mp4");
        let (tx, rx) = channel();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let res = r.rec.finish(dest).map(platform::TempFile::new);
            let _ = tx.send(res);
            crate::wake(&ctx2);
        });
        self.finishing = Some(rx);
    }

    pub(in crate::app) fn start_recording(
        &mut self,
        ctx: &egui::Context,
        rect: Rect,
        screen: usize,
        screen_bounds: Rect,
        scale: f32,
    ) {
        // A recording covers one screen: keep the area inside the screen that holds most of it.
        let mut rect = rect;
        let dx = (screen_bounds.min.x - rect.min.x).max(0.0)
            + (screen_bounds.max.x - rect.max.x).min(0.0);
        let dy = (screen_bounds.min.y - rect.min.y).max(0.0)
            + (screen_bounds.max.y - rect.max.y).min(0.0);
        rect = rect.translate(vec2(dx, dy)).intersect(screen_bounds);
        let devices = self
            .devices
            .lock()
            .ok()
            .and_then(|d| d.clone())
            .unwrap_or_default();
        let audio = self
            .settings
            .audio
            .clone()
            .filter(|a| devices.audio_inputs.contains(a) || self.ffmpeg.is_none());
        let opts = RecordOptions {
            rect_pt: [
                rect.min.x - screen_bounds.min.x,
                rect.min.y - screen_bounds.min.y,
                rect.width(),
                rect.height(),
            ],
            rect_global: [rect.min.x, rect.min.y, rect.width(), rect.height()],
            screen,
            scale,
            fps: self.settings.fps,
            quality: self.settings.quality,
            cursor: self.settings.capture_cursor,
            clicks: self.settings.capture_clicks,
            audio,
        };
        #[cfg(target_os = "linux")]
        platform::keep_only_screen(screen_bounds);
        match Recorder::start(opts, self.ffmpeg.clone(), &devices) {
            Ok(rec) => {
                #[cfg(target_os = "linux")]
                let can_pause = rec.can_pause();
                self.rec_started_name = self.settings.make_name("Screencast");
                self.rec_from = Some((rect, scale));
                self.recording = Some(RecState {
                    rec,
                    rect,
                    screen: screen_bounds,
                    last_secs: u64::MAX,
                    #[cfg(target_os = "macos")]
                    bar_pos: None,
                    #[cfg(target_os = "macos")]
                    bar_seen: None,
                    #[cfg(target_os = "macos")]
                    bar_chars: 5,
                    #[cfg(target_os = "macos")]
                    bar_flat: false,
                    #[cfg(target_os = "linux")]
                    frame: crate::platform::RecFrame::show(rect, can_pause),
                });
                self.set_tray_recording(true);
                ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
            }
            Err(e) => self.recording_failed(ctx, e),
        }
    }

    /// A recording that could not start: nothing stays shared, and the window says why.
    pub(in crate::app) fn recording_failed(&mut self, ctx: &egui::Context, error: String) {
        platform::end_screen_session();
        self.show_window(ctx);
        self.toast(error, None);
    }

    /// The main window was the record selection (Linux): a normal window again.
    pub(in crate::app) fn leave_full_screen(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.window_size()));
    }

    pub(in crate::app) fn recording_overlays(&mut self, ctx: &egui::Context) -> Option<Action> {
        let r = self.recording.as_ref()?;
        let rect = r.rect;
        let screen = r.screen;
        let paused = r.rec.is_paused();
        let full_screen = recbar::is_full_screen(rect, screen);

        // Red frame around the area: thin solid bars just outside it (see `frame_bars`), so
        // nothing covers the area itself (a see-through window would be recorded as black).
        if !full_screen {
            let color = look::tone(paused);
            for (bi, b) in frame_bars(rect, screen).into_iter().enumerate() {
                let Some(b) = b else { continue };
                // A title of its own, so `place_frame_bar` finds this one.
                let title = format!("Recording area {bi}");
                let builder = ViewportBuilder::default()
                    .with_app_id(crate::platform::APP_ID)
                    .with_title(&title)
                    .with_decorations(false)
                    .with_mouse_passthrough(true)
                    .with_window_level(WindowLevel::AlwaysOnTop)
                    .with_position(b.min)
                    .with_inner_size(b.size())
                    .with_min_inner_size(vec2(1.0, 1.0))
                    .with_resizable(false)
                    .with_taskbar(false)
                    .with_has_shadow(false)
                    .with_active(false);
                crate::show_immediate(
                    ctx,
                    ViewportId::from_hash_of(("dyosnap_frame", bi)),
                    builder,
                    |ui, _| {
                        #[cfg(target_os = "macos")]
                        platform::place_frame_bar(&title, b);
                        ui.painter()
                            .rect_filled(ui.max_rect().expand(2.0), 0.0, color);
                    },
                );
            }
        }

        // The control bar is the Mac's; Linux has a layer surface (see platform::RecFrame).
        #[cfg(target_os = "macos")]
        return self.recording_bar(ctx);
        #[cfg(not(target_os = "macos"))]
        None
    }

    /// The small control bar below the area (or at the bottom right for a full-screen
    /// recording). It moves by dragging anywhere but on its buttons.
    #[cfg(target_os = "macos")]
    fn recording_bar(&mut self, ctx: &egui::Context) -> Option<Action> {
        let pause_key = self.settings.hotkey_short("rec_pause");
        let stop_key = self.settings.hotkey_short("rec_stop");
        let r = self.recording.as_mut()?;
        let (rect, screen) = (r.rect, r.screen);
        let paused = r.rec.is_paused();
        let can_pause = r.rec.can_pause();
        let elapsed = record::format_elapsed(r.rec.elapsed());
        if r.bar_pos.is_none() {
            // Clear of the Dock and the menu bar, wherever they are.
            let size = recbar::size_for(can_pause, elapsed.len());
            let at = recbar::place(rect, screen, platform::visible_frame(screen), size);
            r.bar_flat = recbar::gap_shrunk(at, rect);
            r.bar_chars = elapsed.len();
            r.bar_pos = Some(at.min);
            r.bar_seen = Some(at);
        }
        let size = recbar::size_for(can_pause, elapsed.len());
        // From an hour on the time is longer: the bar grows with it, where it is now.
        if r.bar_chars != elapsed.len() {
            r.bar_chars = elapsed.len();
            if let Some(from) = r.bar_seen {
                let at = recbar::resized(from, size, screen);
                r.bar_pos = Some(at.min);
                r.bar_seen = Some(at);
            }
        }
        let builder = ViewportBuilder::default()
            .with_app_id(crate::platform::APP_ID)
            .with_title("Recording")
            .with_decorations(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_position(r.bar_pos.unwrap_or(Pos2::ZERO))
            .with_inner_size(size)
            .with_resizable(false)
            .with_taskbar(false)
            .with_active(false);
        let builder = if r.bar_flat {
            builder.with_has_shadow(false)
        } else {
            builder
        };
        let (act, seen) = crate::show_immediate(
            ctx,
            ViewportId::from_hash_of("dyosnap_recbar"),
            builder,
            |ui, _| {
                // Above the Dock, also when it is dragged there.
                platform::raise_recbar("Recording");
                let content = mac::Bar {
                    elapsed: &elapsed,
                    paused,
                    can_pause,
                    pause_key: &pause_key,
                    stop_key: &stop_key,
                };
                let (act, tips, held) = mac::bar(ui, &content);
                mac::finish_bar_window("Recording", &tips, held);
                (act, ui.ctx().input(|i| i.viewport().outer_rect))
            },
        );
        // The window's real place, so that it grows from where it was dragged to.
        if let (Some(r), Some(s)) = (self.recording.as_mut(), seen) {
            r.bar_seen = Some(s);
        }
        act
    }
}

/// The top, bottom, left and right bar of the red frame around `area`. Only what lies on the
/// recorded `screen`: at its edge there is no room outside the area, and macOS would move a
/// bar that is off the screen back into the picture.
fn frame_bars(area: Rect, screen: Rect) -> [Option<Rect>; 4] {
    let (t, g) = (3.0, 2.0);
    let o = area.expand(g + t);
    let side = vec2(t, o.height() - 2.0 * t);
    [
        Rect::from_min_size(o.min, vec2(o.width(), t)),
        Rect::from_min_size(pos2(o.min.x, o.max.y - t), vec2(o.width(), t)),
        Rect::from_min_size(pos2(o.min.x, o.min.y + t), side),
        Rect::from_min_size(pos2(o.max.x - t, o.min.y + t), side),
    ]
    .map(|bar| {
        let on = bar.intersect(screen);
        (on.width() >= 1.0 && on.height() >= 1.0).then_some(on)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1200.0))
    }

    #[test]
    fn all_four_bars_lie_around_an_area_in_the_middle() {
        let area = Rect::from_min_max(pos2(100.0, 100.0), pos2(500.0, 400.0));
        for bar in frame_bars(area, screen()) {
            let bar = bar.unwrap();
            assert!(!bar.intersects(area), "{bar:?}");
        }
    }

    #[test]
    fn a_bar_off_the_screen_is_left_out_and_the_others_end_at_its_edge() {
        // Down to the bottom of the screen and at its left edge.
        let area = Rect::from_min_max(pos2(0.0, 100.0), pos2(500.0, 1200.0));
        let [top, bottom, left, right] = frame_bars(area, screen());
        assert_eq!((bottom, left), (None, None));
        for bar in [top.unwrap(), right.unwrap()] {
            assert!(screen().contains_rect(bar), "{bar:?}");
            assert!(!bar.shrink(0.1).intersects(area), "{bar:?}");
        }
    }
}
