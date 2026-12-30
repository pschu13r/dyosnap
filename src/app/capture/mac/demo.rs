//! Debug builds only: LS_CAPTURE_DEMO=select|record|options|bar|paused|window draws
//! that view in the main window, over a sample picture and a made-up screen, with the real
//! drawing code. Nothing is captured or recorded, no overlay opens. "window" also opens the bar
//! as its own window, behind every other. LS_CAPTURE_DEMO_PICTURE: a PNG for the picture,
//! LS_CAPTURE_DEMO_TIME: the time in the bar, LS_CAPTURE_DEMO_NO_PAUSE: a bar without Pause,
//! LS_CAPTURE_DEMO_AREA: the area as "x,y,w,h".
//! Run it with `--no-focus`.

use super::super::look::{Overlay, overlay};
use super::*;

/// The size of the design's screen.
const DESIGN: Vec2 = vec2(1440.0, 900.0);

struct Demo {
    img: Arc<ColorImage>,
    tex: Option<TextureHandle>,
    rect: Option<Rect>,
    before_full: Option<Rect>,
    open: bool,
    settings: Settings,
    devices: Arc<Mutex<Option<Devices>>>,
    paused: bool,
}

impl Demo {
    fn new(what: &str, settings: &Settings) -> Self {
        let picture = std::env::var_os("LS_CAPTURE_DEMO_PICTURE")
            .and_then(|p| image::open(p).ok())
            .map(|i| i.to_rgba8());
        let img = match picture {
            Some(p) => ColorImage::from_rgba_unmultiplied(
                [p.width() as usize, p.height() as usize],
                p.as_raw(),
            ),
            None => sample(),
        };
        let mut settings = settings.clone();
        settings.fps = 15;
        settings.quality = Quality::High;
        settings.audio = None;
        settings.capture_cursor = true;
        settings.capture_clicks = true;
        let devices = Devices {
            audio_inputs: vec![
                "MacBook Pro Microphone".into(),
                "An audio interface with a very long name (2 in, 2 out)".into(),
            ],
            ..Default::default()
        };
        Demo {
            img: Arc::new(img),
            tex: None,
            rect: Some(area()),
            before_full: None,
            open: what == "options",
            settings,
            devices: Arc::new(Mutex::new(Some(devices))),
            paused: what == "paused",
        }
    }
}

/// The area of the design, or LS_CAPTURE_DEMO_AREA.
fn area() -> Rect {
    let given = std::env::var("LS_CAPTURE_DEMO_AREA").unwrap_or_default();
    let n: Vec<f32> = given
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    match n[..] {
        [x, y, w, h] => Rect::from_min_size(pos2(x, y), vec2(w, h)),
        _ => Rect::from_min_size(pos2(99.0, 65.0), vec2(1243.0, 770.0)),
    }
}

/// A picture with some structure, where none is given.
fn sample() -> ColorImage {
    let size = [2316, 1440];
    let pixels = (0..size[0] * size[1])
        .map(|i| {
            let (x, y) = (i % size[0], i / size[0]);
            let card = (160..2156).contains(&x) && (104..1340).contains(&y);
            match card {
                true if (x / 96 + y / 96) % 2 == 0 => Color32::from_rgb(244, 245, 247),
                true => Color32::from_rgb(214, 218, 225),
                false => Color32::from_rgb(20 + (y / 12) as u8, 28 + (x / 40) as u8, 80),
            }
        })
        .collect();
    ColorImage::new(size, pixels)
}

/// Draws the view in the main window; false without LS_CAPTURE_DEMO.
pub(in crate::app) fn demo(app: &mut DyoSnap, ui: &mut Ui) -> bool {
    let Ok(what) = std::env::var("LS_CAPTURE_DEMO") else {
        return false;
    };
    let ctx = ui.ctx().clone();
    let id = Id::new("capture_demo");
    let state = ctx
        .data(|d| d.get_temp::<Arc<Mutex<Demo>>>(id))
        .unwrap_or_else(|| {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(DESIGN));
            let state = Arc::new(Mutex::new(Demo::new(&what, &app.settings)));
            ctx.data_mut(|d| d.insert_temp(id, state.clone()));
            state
        });
    let Ok(mut state) = state.lock() else {
        return true;
    };
    let d = &mut *state;
    let full = ui.max_rect();
    let painter = ui.painter_at(full);
    let tex = d.tex.get_or_insert_with(|| {
        let options = TextureOptions {
            magnification: egui::TextureFilter::Nearest,
            ..TextureOptions::LINEAR
        };
        ctx.load_texture("capture_demo", d.img.clone(), options)
    });
    painter.image(
        tex.id(),
        full,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    let elapsed = std::env::var("LS_CAPTURE_DEMO_TIME").unwrap_or_else(|_| "00:07".into());

    match what.as_str() {
        "select" | "record" | "options" => {
            let shot = what == "select";
            let grid = PixelGrid {
                bounds: full,
                scale: d.img.width() as f32 / full.width(),
                size: d.img.resolution(),
            };
            let (from, to) = (full.min + vec2(153.0, 526.0), full.min + vec2(894.0, 674.0));
            let mut selection = shot.then(|| grid.drag_rect(from, to));
            let mouse = if shot {
                Some(to)
            } else {
                ctx.input(|i| i.pointer.latest_pos())
            };
            let out = overlay(
                ui,
                &painter,
                Overlay {
                    si: 0,
                    rect: if shot { &mut selection } else { &mut d.rect },
                    before_full: &mut d.before_full,
                    options_open: &mut d.open,
                    settings: &mut d.settings,
                    devices: &d.devices,
                    has_ff: true,
                    save: false,
                    drag: shot.then_some(SelDrag::New(from)),
                    shot,
                    windows: false,
                    window: None,
                    bounds: full,
                    offset: Vec2::ZERO,
                    scale: 1.0,
                    grid,
                    img: &d.img,
                    tex: Some(tex),
                    has_area: true,
                    has_mouse: true,
                    mouse_screen: full,
                    local_mouse: mouse,
                    drag_mouse: shot.then_some(to),
                    real_mouse: None,
                    shot_taken: None,
                },
            );
            match out {
                SelectOut::None => {}
                SelectOut::Cancel => eprintln!("DEMO cancel"),
                SelectOut::Record(r) => eprintln!("DEMO record {r:?}"),
                SelectOut::Shot(r) => eprintln!("DEMO shot {r:?}"),
            }
        }
        _ => {
            let area = area();
            painter.rect_stroke(
                area.expand(2.0),
                0.0,
                Stroke::new(3.0, tone(d.paused)),
                StrokeKind::Outside,
            );
            let can_pause = std::env::var_os("LS_CAPTURE_DEMO_NO_PAUSE").is_none();
            let size = recbar::size_for(can_pause, elapsed.len());
            let at = recbar::place(area, full, full, size);
            let content = Bar {
                elapsed: &elapsed,
                paused: d.paused,
                can_pause,
                pause_key: "",
                stop_key: "",
            };
            let act = if what == "window" {
                let builder = ViewportBuilder::default()
                    .with_title("Recording")
                    .with_decorations(false)
                    .with_window_level(WindowLevel::AlwaysOnBottom)
                    .with_position(pos2(200.0, 200.0))
                    .with_inner_size(size)
                    .with_resizable(false)
                    .with_taskbar(false)
                    .with_active(false);
                crate::show_immediate(
                    &ctx,
                    ViewportId::from_hash_of("dyosnap_demo_recbar"),
                    builder,
                    |ui, _| {
                        let (act, tips, held) = bar(ui, &content);
                        finish_bar_window("Recording", &tips, held);
                        act
                    },
                )
            } else {
                ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| bar(ui, &content))
                    .inner
                    .0
            };
            match act {
                Some(Action::PauseRec) => d.paused = !d.paused,
                Some(a) => eprintln!("DEMO {a:?}"),
                None => {}
            }
        }
    }
    true
}
