//! The record-area overlay: the selection windows. What is drawn in them is in `look`.

use super::*;

/// The title of the area overlay windows, with the position of the screen after it (macOS finds
/// them by it, see `platform::raise_overlay`). Every window has a title of its own, so one that
/// still waits for its picture can be hidden without touching the others.
const OVERLAY_TITLE: &str = "Select area to record";

/// How the frozen picture is sampled: smooth when it is shrunk, but crisp squares when it is
/// magnified, as in the loupe.
fn loupe_options() -> TextureOptions {
    TextureOptions {
        magnification: egui::TextureFilter::Nearest,
        ..TextureOptions::LINEAR
    }
}

/// macOS: takes the overlay windows off the screen, all at once (see `platform::dismiss_overlays`).
#[cfg(target_os = "macos")]
pub(in crate::app) fn dismiss_overlays() {
    platform::dismiss_overlays(OVERLAY_TITLE);
}

impl DyoSnap {
    /// `root`: on Linux the main window is the window of one screen (full screen, where the
    /// compositor opened it); every other screen gets one more full-screen window on its monitor.
    /// Wayland can neither place windows nor reliably put a new one in front, but a window made
    /// full screen on a monitor lands there. No window moves: the gray follows the pointer.
    pub(in crate::app) fn select_overlay(
        &mut self,
        ctx: &egui::Context,
        mut root: Option<&mut Ui>,
    ) -> SelectOut {
        let Some(sel) = &mut self.select else {
            return SelectOut::None;
        };
        let settings = &mut self.settings;
        let devices = &self.devices;
        let has_ff = self.ffmpeg.is_some();
        let Select {
            screens,
            rect,
            before_full,
            drag,
            settings_open,
            focus,
            #[cfg(target_os = "linux")]
            countdown,
            #[cfg(target_os = "linux")]
            reshare,
            shot,
            shown,
            instant,
            placed,
            windows,
            started,
            logged,
            painted,
            monitor_idx,
            extra_opened,
            hover_screen,
            touched,
            ..
        } = sel;
        let (instant, placed) = (*instant, *placed);
        let windows: &[Rect] = windows;
        let shown = *shown;
        let shot_mode = *shot;
        let all = screens.iter().fold(Rect::NOTHING, |a, s| a.union(s.bounds));
        let bounds_list: Vec<Rect> = screens.iter().map(|s| s.bounds).collect();
        let grids: Vec<PixelGrid> = screens.iter().map(|s| s.grid()).collect();
        // The screen that holds `p`, for the pixels of a point.
        let grid_at = |p: Pos2| grids[bounds_list.iter().position(|b| b.contains(p)).unwrap_or(0)];
        let started = *started;
        // The screen that holds `c`, or the nearest one.
        let screen_at = |c: Pos2| {
            bounds_list
                .iter()
                .position(|b| b.contains(c))
                .unwrap_or_else(|| {
                    (0..bounds_list.len())
                        .min_by(|a, b| {
                            bounds_list[*a]
                                .distance_sq_to_pos(c)
                                .total_cmp(&bounds_list[*b].distance_sq_to_pos(c))
                        })
                        .unwrap_or(0)
                })
        };
        // The screen that holds the middle of the area gets the Record button.
        let main_i = rect.map(|r| screen_at(r.center())).unwrap_or(0);
        // Where an area can go: across all screens on macOS. On Linux a recording captures one
        // monitor, so the area stays on the screen it is on.
        let limit = |p: Pos2| match cfg!(target_os = "linux") {
            true => bounds_list[screen_at(p)],
            false => all,
        };
        // Where the mouse really is (macOS). Wayland does not tell: there the window that last
        // got a real pointer event says it (`hover_screen`).
        let real_mouse = platform::mouse_position();
        let mouse_i = real_mouse
            .and_then(|m| bounds_list.iter().position(|b| b.contains(m)))
            .unwrap_or_else(|| {
                hover_screen
                    .unwrap_or(shown)
                    .min(bounds_list.len().saturating_sub(1))
            });
        // macOS: while dragging, follow the mouse itself, not the events of the window where
        // the drag began. That window can stop getting them once the mouse is on another
        // screen, and the window on that screen has to be drawn again as well.
        #[cfg(target_os = "macos")]
        let (global, released) = match drag.is_some() {
            true => {
                ctx.request_repaint();
                (platform::mouse_position(), !platform::left_button_down())
            }
            false => (None, false),
        };
        #[cfg(not(target_os = "macos"))]
        let (global, released): (Option<Pos2>, bool) = (None, false);
        let mut out = SelectOut::None;

        for (si, scr) in screens.iter_mut().enumerate() {
            // One window per physical screen, not per place in the list: after a switch between
            // screenshot and recording a screen keeps its window, and a window never jumps
            // to another screen.
            let vp_id = ViewportId::from_hash_of((
                "dyosnap_select",
                scr.bounds.min.x as i32,
                scr.bounds.min.y as i32,
            ));
            let title = format!(
                "{OVERLAY_TITLE} {},{}",
                scr.bounds.min.x as i32, scr.bounds.min.y as i32
            );
            let builder = ViewportBuilder::default()
                .with_app_id(crate::platform::APP_ID)
                .with_title(title.clone())
                .with_decorations(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_resizable(false)
                .with_taskbar(false)
                .with_has_shadow(false);
            // macOS: placed on the screen. Linux: full screen; Wayland takes no position.
            let builder = match root.is_some() {
                false => builder
                    .with_position(scr.bounds.min)
                    .with_inner_size(scr.bounds.size()),
                true => builder.with_fullscreen(true),
            };
            let body = |ui: &mut Ui, _class: egui::ViewportClass| {
                let ctx = ui.ctx().clone();
                // Linux: the screen of the window that gets pointer events has the pointer. Only real
                // events count: on GNOME the other window keeps its old position as `hover_pos`.
                #[cfg(target_os = "linux")]
                if ctx.input(|i| {
                    i.events.iter().any(|e| {
                        matches!(
                            e,
                            egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. }
                        )
                    })
                }) && *hover_screen != Some(si)
                {
                    log::info!(target: "dyosnap", "select: pointer on screen {si} (was {hover_screen:?})");
                    let first = hover_screen.is_none();
                    *hover_screen = Some(si);
                    // As on macOS, the area starts on the screen with the pointer. The main window
                    // may have opened on another one (KDE), so the first pointer event decides.
                    // After that the frame stays where it is.
                    if first
                        && !shot_mode
                        && !*touched
                        && before_full.is_none()
                        && countdown.is_none()
                        && reshare.is_none()
                    {
                        *rect = Some(Rect::from_center_size(
                            scr.bounds.center(),
                            scr.bounds.size() * 0.75,
                        ));
                    }
                    // The gray moves; the other windows are drawn with this one.
                    ctx.request_repaint_of(ViewportId::ROOT);
                }
                // macOS: above the menu bar and the Dock, which stay on top of a floating window.
                platform::raise_overlay(OVERLAY_TITLE);
                if !*logged {
                    *logged = true;
                    log::info!(target: "dyosnap", "select: overlay shown after {} ms", started.elapsed().as_millis());
                }
                // The window under the mouse has the key focus: Enter and Esc go to it. Not during
                // a drag: it belongs to its window.
                if si == mouse_i && drag.is_none() && *focus != Some(scr.bounds.min) {
                    *focus = Some(scr.bounds.min);
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                // The picture is sRGB and must look as the screen does (see `set_overlay_srgb`).
                #[cfg(target_os = "macos")]
                platform::set_overlay_srgb(&title);
                // macOS: the window opens while the picture is still being taken. It draws nothing
                // until then (the live screen shows through, no gray flash), the mouse does
                // nothing, and Esc cancels.
                platform::set_overlay_visible(&title, scr.img.is_some());
                if scr.img.is_none() {
                    if ctx.input(|i| i.key_pressed(Key::Escape) || i.viewport().close_requested()) {
                        return SelectOut::Cancel;
                    }
                    ctx.request_repaint_after(Duration::from_millis(16));
                    return SelectOut::None;
                }
                if let (None, Some(img)) = (&scr.tex, &scr.img) {
                    scr.tex = Some(ctx.load_texture(
                        format!("select_snapshot_{si}"),
                        img.clone(),
                        loupe_options(),
                    ));
                }
                let offset = ctx
                    .input(|i| i.viewport().inner_rect.map(|r| r.min.to_vec2()))
                    .unwrap_or(scr.bounds.min.to_vec2());
                let full = ui.max_rect();
                let painter = ui.painter_at(full);
                let screen_rect = scr.bounds.translate(-offset);
                if let Some(t) = &scr.tex {
                    painter.image(
                        t.id(),
                        screen_rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    if !*painted {
                        *painted = true;
                        log::info!(target: "dyosnap", "select: frozen picture painted after {} ms", started.elapsed().as_millis());
                    }
                } else {
                    painter.rect_filled(full, 0.0, Color32::from_gray(30));
                }
                if let Some((t0, area)) = instant {
                    // Wait until the window is on its screen and has the focus (or not much
                    // longer: a desktop may never give it).
                    #[cfg(target_os = "linux")]
                    let focused = platform::clipboard_ready();
                    #[cfg(not(target_os = "linux"))]
                    let focused = true;
                    if placed && (focused || t0.elapsed() > Duration::from_millis(800)) {
                        return SelectOut::Shot(area.unwrap_or(scr.bounds));
                    }
                    ctx.request_repaint_after(Duration::from_millis(20));
                    return SelectOut::None;
                }
                // Record was clicked: the area only, while the screens are shared again and
                // while the countdown runs.
                #[cfg(target_os = "linux")]
                if let Some(r) = *rect
                    && (reshare.is_some() || countdown.is_some())
                {
                    return look::countdown(
                        ui,
                        &painter,
                        full,
                        r.translate(-offset),
                        countdown.filter(|_| reshare.is_none()),
                        r,
                        si == main_i,
                    );
                }
                // The keyboard goes to the panel's buttons only, not to the picture.
                let resp = ui.interact(full, Id::new(("sel_bg", si)), Sense::CLICK | Sense::DRAG);
                let pointer = global.or_else(|| resp.interact_pointer_pos().map(|p| p + offset));

                if resp.drag_started() {
                    let p = ui.input(|i| i.pointer.press_origin()).unwrap_or_default() + offset;
                    *settings_open = false;
                    *touched = true;
                    *drag = Some(match *rect {
                        // A screenshot area is drawn in one go.
                        _ if shot_mode => SelDrag::New(p),
                        Some(r) => {
                            let e = edges_near(r, p, 8.0);
                            if e != 0 {
                                SelDrag::Resize(e, r)
                            } else if r.contains(p) {
                                SelDrag::Move(p, r)
                            } else {
                                SelDrag::New(p)
                            }
                        }
                        None => SelDrag::New(p),
                    });
                    log::info!(target: "dyosnap", "select: drag started on screen {si} at {p:?}");
                }
                // On the release the mouse can have moved on since the last drag frame.
                if (resp.dragged() || resp.drag_stopped() || (global.is_some() && drag.is_some()))
                    && let (Some(d), Some(p)) = (*drag, pointer)
                {
                    // Linux: the window's pointer stops on the last pixel, short of the right
                    // and bottom edge of the screen.
                    let to_edges = |r: Rect, screen: Rect| {
                        if cfg!(target_os = "linux") {
                            snap_to_edges(r, screen)
                        } else {
                            r
                        }
                    };
                    *rect = Some(match d {
                        // A screenshot area is whole pixels of the screen where it began.
                        SelDrag::New(s) if shot_mode => {
                            let grid = grid_at(s);
                            let reach = |p: Pos2| {
                                if cfg!(target_os = "linux") {
                                    grid.reach_edges(p)
                                } else {
                                    p
                                }
                            };
                            grid.drag_rect(reach(s), reach(p))
                        }
                        SelDrag::New(s) => {
                            to_edges(Rect::from_two_pos(s, p).intersect(limit(s)), limit(s))
                        }
                        SelDrag::Move(s, r) => {
                            let area = limit(r.center());
                            let mut nr = r.translate(p - s);
                            let dx =
                                (area.min.x - nr.min.x).max(0.0) + (area.max.x - nr.max.x).min(0.0);
                            let dy =
                                (area.min.y - nr.min.y).max(0.0) + (area.max.y - nr.max.y).min(0.0);
                            nr = nr.translate(vec2(dx, dy));
                            nr
                        }
                        SelDrag::Resize(e, r) => {
                            let mut nr = r;
                            if e & 1 != 0 {
                                nr.min.x = p.x.min(nr.max.x - 20.0);
                            }
                            if e & 2 != 0 {
                                nr.max.x = p.x.max(nr.min.x + 20.0);
                            }
                            if e & 4 != 0 {
                                nr.min.y = p.y.min(nr.max.y - 20.0);
                            }
                            if e & 8 != 0 {
                                nr.max.y = p.y.max(nr.min.y + 20.0);
                            }
                            to_edges(nr.intersect(limit(r.center())), limit(r.center()))
                        }
                    });
                    // The other screens show the area too.
                    ctx.request_repaint();
                }
                let mut shot_taken = None;
                // "Capture Window": the window under the mouse, cut to this screen.
                let hovered_window = if shot_mode && drag.is_none() {
                    resp.hover_pos()
                        .map(|p| p + offset)
                        .and_then(|p| windows.iter().find(|w| w.contains(p)))
                        .map(|w| w.intersect(scr.bounds))
                        .filter(|w| w.is_positive())
                } else {
                    None
                };
                if let (true, Some(w)) = (resp.clicked(), hovered_window) {
                    shot_taken = Some(w);
                }
                if (resp.drag_stopped() || released) && drag.is_some() {
                    *drag = None;
                    log::info!(target: "dyosnap", "select: drag stopped on screen {si}, area {rect:?}");
                    // Too small: 3 pixels for a screenshot, 16 points for a recording.
                    let too_small = |r: Rect| match shot_mode {
                        true => grid_at(r.center())
                            .rect_pixels(r)
                            .is_none_or(|p| p[2] - p[0] < 3 || p[3] - p[1] < 3),
                        false => r.width() < 16.0 || r.height() < 16.0,
                    };
                    if rect.is_some_and(too_small) {
                        *rect = None;
                    }
                    if shot_mode {
                        shot_taken = *rect;
                    }
                }
                if shot_mode {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                } else if let (Some(r), Some(h)) = (*rect, resp.hover_pos().map(|p| p + offset)) {
                    let icon = match edges_near(r, h, 8.0) {
                        1 | 2 => egui::CursorIcon::ResizeHorizontal,
                        4 | 8 => egui::CursorIcon::ResizeVertical,
                        5 | 10 => egui::CursorIcon::ResizeNwSe,
                        6 | 9 => egui::CursorIcon::ResizeNeSw,
                        _ if r.contains(h) => egui::CursorIcon::Move,
                        _ => egui::CursorIcon::Crosshair,
                    };
                    ctx.set_cursor_icon(icon);
                } else {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }

                let Some(img) = &scr.img else {
                    return SelectOut::None;
                };
                let local_mouse = ctx.input(|i| i.pointer.latest_pos()).map(|p| p + offset);
                look::overlay(
                    ui,
                    &painter,
                    look::Overlay {
                        si,
                        rect: &mut *rect,
                        before_full: &mut *before_full,
                        options_open: &mut *settings_open,
                        settings: &mut *settings,
                        devices,
                        has_ff,
                        save: true,
                        drag: *drag,
                        shot: shot_mode,
                        windows: shot_mode && !windows.is_empty(),
                        window: hovered_window,
                        bounds: scr.bounds,
                        offset,
                        scale: scr.scale,
                        grid: grids[si],
                        img,
                        tex: scr.tex.as_ref(),
                        has_area: si == main_i,
                        has_mouse: si == mouse_i,
                        mouse_screen: bounds_list[mouse_i],
                        local_mouse,
                        drag_mouse: global,
                        real_mouse,
                        shot_taken,
                    },
                )
            };
            let res = match root.as_deref_mut() {
                Some(ui) if si == shown => {
                    let mut body = body;
                    body(ui, egui::ViewportClass::Root)
                }
                // Linux: one more full-screen window on the monitor of this screen, once the
                // main window is placed. Not for an instant shot: it needs no choosing.
                Some(_) => match (
                    placed && instant.is_none(),
                    monitor_idx.get(si).copied().flatten(),
                ) {
                    (true, Some(idx)) => {
                        if extra_opened
                            .get_mut(si)
                            .is_some_and(|o| !std::mem::replace(o, true))
                        {
                            log::info!(target: "dyosnap", "select: extra window on screen {si} (monitor {idx})");
                        }
                        crate::show_immediate(ctx, vp_id, builder.with_monitor(idx), body)
                    }
                    _ => SelectOut::None,
                },
                None => crate::show_immediate(ctx, vp_id, builder, body),
            };
            if !matches!(res, SelectOut::None) {
                out = res;
            }
        }
        out
    }
}
