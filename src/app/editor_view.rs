//! The picture editor in its new look, drawn with egui alone: a bar above the picture with
//! the file name, the picture flush below it and a pill with the tools at the bottom.
//! On Linux the bar sits below the window's own title bar.

use super::vector_icons::Glyph;
use super::widgets::{
    self, CAMERA, CHECK, CHEVRON, MORE, drag_area, feedback, keyboard, paint_icon, text_at,
    text_width,
};
use super::*;
use crate::editor::{BOTTOM_STRIP_H, Stage, TOP_BAR_H};
use egui::color_picker::{Alpha, color_picker_color32};
use egui::text::{LayoutJob, TextWrapping};
use egui::{Popup, PopupCloseBehavior, Response};

/// What the editor view remembers between frames.
#[derive(Default)]
pub(super) struct EditorUi {
    /// The file name is a text field right now.
    naming: bool,
    focus_name: bool,
    custom_colour: bool,
}

/// What the view cannot do itself.
#[derive(Default)]
pub(super) struct ViewOut {
    pub action: Option<Action>,
    /// A double click on a free part of the top bar.
    pub title_double_click: bool,
}

/// Width of the file name's column: what the buttons on both sides leave.
const SIDE_W: f32 = 232.0;
/// Where the top bar's buttons start: macOS has its window buttons in this bar, Linux in a
/// title bar above it.
pub(super) const BAR_LEFT: f32 = if cfg!(target_os = "macos") {
    100.0
} else {
    14.0
};
/// The "New capture" button stands this far right of `BAR_LEFT`, after the undo capsule.
pub(super) const NEW_CAPTURE_X: f32 = 88.0;
const PILL_H: f32 = 50.0;
const PILL_W: f32 = 742.0;
const PILL_MARGIN: f32 = 7.0;
/// Linux writes its shortcuts out ("Super+Shift+G"), so the menus are wider there.
const MENU_W: f32 = if cfg!(target_os = "linux") {
    290.0
} else {
    250.0
};

const fn line(d: &'static str, view: f32, size: f32, width: f32) -> Glyph {
    Glyph::line(d, view, size, width)
}

const UNDO: Glyph = line(
    "M7.5 4.5 4 8l3.5 3.5M4.3 8h7.2a4 4 0 0 1 0 8H9",
    20.0,
    19.0,
    1.7,
);
const REDO: Glyph = line(
    "M12.5 4.5 16 8l-3.5 3.5M15.7 8H8.5a4 4 0 0 0 0 8H11",
    20.0,
    19.0,
    1.7,
);
const DOTS: Glyph = line("M3 6h0.01M6 6h0.01M9 6h0.01", 12.0, 11.0, 1.9);
const MISSING: Glyph = line("M3 6h6", 12.0, 11.0, 1.9);

/// One button of the tool pill; `tool` is `None` for "Resize picture".
struct PillTool {
    tool: Option<Tool>,
    tip: &'static str,
    glyph: Glyph,
    /// A separator stands before it.
    group: bool,
}

const fn pill(tool: Option<Tool>, tip: &'static str, d: &'static str, group: bool) -> PillTool {
    PillTool {
        tool,
        tip,
        glyph: line(d, 20.0, 20.0, 1.6),
        group,
    }
}

const TOOLS: [PillTool; 12] = [
    pill(
        Some(Tool::Arrow),
        "Arrow (A)",
        "M4.5 15.5 15 5M8.5 4.8h6.7v6.7",
        true,
    ),
    pill(
        Some(Tool::Rect),
        "Rectangle (R)",
        "M5 4.5h10A1.5 1.5 0 0 1 16.5 6v8a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 14V6A1.5 1.5 0 0 1 5 4.5z",
        false,
    ),
    pill(Some(Tool::Line), "Line (L)", "M4.5 15.5 15.5 4.5", false),
    pill(
        Some(Tool::Ellipse),
        "Oval (O)",
        "M10 4.5c4 0 7 2.4 7 5.5s-3 5.5-7 5.5-7-2.4-7-5.5 3-5.5 7-5.5z",
        false,
    ),
    pill(
        Some(Tool::Pen),
        "Pen (P)",
        "M4 16l.8-3.4L13.6 3.8a1.4 1.4 0 0 1 2 0l.6.6a1.4 1.4 0 0 1 0 2L7.4 15.2 4 16zM12 5.4l2.6 2.6",
        false,
    ),
    pill(
        Some(Tool::Highlight),
        "Highlighter: Shift draws a straight line (H)",
        "M7 11 13.2 4.2l3 2.8-6 6.9H7.7L7 13.2zM3.5 17h8M7 11l3.2 2.9",
        false,
    ),
    pill(
        Some(Tool::Text),
        "Text (T)",
        "M5 6V4.5h10V6M10 4.5v11M8 15.5h4",
        true,
    ),
    pill(
        Some(Tool::Callout),
        "Arrow with text: drag onto the object, then type (C)",
        "M3 10V8.8h7.4V10M6.7 8.8v6.7M5.3 15.5h2.8M11 9.3 16 4.3M12.4 4h3.9v3.9",
        false,
    ),
    pill(
        Some(Tool::Step),
        "Numbered marker: each click places the next number (N)",
        "M10 3.2a6.8 6.8 0 1 0 0 13.6 6.8 6.8 0 0 0 0-13.6zM8.5 8.2 10.3 7v6",
        false,
    ),
    pill(
        Some(Tool::Blur),
        "Blur (B)",
        "M10 3.2c2.6 3 4.6 5.4 4.6 8a4.6 4.6 0 0 1-9.2 0c0-2.6 2-5 4.6-8zM7.7 11.5a2.3 2.3 0 0 0 2.1 2.2",
        true,
    ),
    pill(
        Some(Tool::Crop),
        "Crop (X)",
        "M6 2.8V14h11.2M2.8 6H14v11.2",
        false,
    ),
    pill(
        None,
        "Resize picture",
        "M11.5 4H16v4.5M16 4l-5 5M8.5 16H4v-4.5M4 16l5-5",
        false,
    ),
];

/// `widgets::control` with an id of the editor.
fn control(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    r: Rect,
    enabled: bool,
) -> Response {
    widgets::control(ui, Id::new(("editor", id)), r, enabled)
}

impl DyoSnap {
    /// Puts the editor's style in place for this frame; `end_editor_style` takes it back,
    /// so the other windows keep the app's own.
    pub(super) fn begin_editor_style(&mut self, ui: &mut Ui, dark: bool) -> Look {
        widgets::begin_style(ui, dark)
    }

    pub(super) fn end_editor_style(&mut self, ctx: &egui::Context) {
        widgets::end_style(ctx);
    }

    /// The whole editor window.
    pub(super) fn editor_view(&mut self, ui: &mut Ui, look: Look) -> ViewOut {
        let mut out = ViewOut::default();
        keyboard(ui);
        let all = ui.max_rect();
        let top = Rect::from_min_max(all.min, pos2(all.max.x, all.min.y + TOP_BAR_H));
        let bottom = Rect::from_min_max(pos2(all.min.x, all.max.y - BOTTOM_STRIP_H), all.max);
        let mid = Rect::from_min_max(top.left_bottom(), bottom.right_top());
        ui.painter().rect_filled(all, 0.0, look.stage);

        // Before the buttons, so they lie on top of it: what is left of the bar moves the
        // window, like a title bar.
        out.title_double_click = drag_area(ui, top);

        self.history_buttons(ui, &look, top);
        self.new_capture_button(ui, &look, top, &mut out.action);
        self.right_buttons(ui, &look, top, &mut out.action);
        self.name_and_status(ui, &look, top);

        let font = self.font.clone();
        let style = self.style();
        let tool = self.tool;
        if let (Some(ed), Some(checker)) = (&mut self.ed, &self.checker) {
            ed.stage = Some(Stage { color: look.stage });
            let zoom = ed.zoom;
            ui.scope_builder(egui::UiBuilder::new().max_rect(mid), |ui| {
                ui.set_clip_rect(mid);
                ed.canvas(ui, tool, style, &font, checker);
            });
            // The zoom in the top bar was drawn before the canvas worked it out.
            if ed.zoom != zoom {
                ui.ctx().request_repaint();
            }
        }

        self.tool_pill(ui, &look, bottom);
        self.draw_toast(ui, mid, family(400));
        out
    }

    /// The blue (or light) outline of the control the keyboard is on.
    fn focus_ring(&self, p: &egui::Painter, look: &Look, r: Rect, radius: f32, resp: &Response) {
        widgets::focus_ring(p, look, r, radius, resp);
    }

    /// A borderless button inside a capsule or the pill.
    #[allow(clippy::too_many_arguments)]
    fn icon_control(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        id: &str,
        r: Rect,
        glyph: &Glyph,
        color: Color32,
        enabled: bool,
    ) -> Response {
        widgets::icon_control(ui, look, Id::new(("editor", id)), r, glyph, color, enabled)
    }

    fn history_buttons(&mut self, ui: &mut Ui, look: &Look, top: Rect) {
        let capsule = Rect::from_min_size(top.min + vec2(BAR_LEFT, 12.0), vec2(78.0, 36.0));
        control(ui, "history", capsule, false);
        look.capsule(ui.painter(), capsule, 18.0);
        let (undo, redo) = self
            .ed
            .as_ref()
            .map_or((false, false), |e| (e.can_undo(), e.can_redo()));
        let at =
            |i: f32| Rect::from_min_size(capsule.min + vec2(3.0 + i * 36.0, 3.0), vec2(36.0, 30.0));
        let color = |on: bool| if on { look.fg } else { look.disabled };
        let tip = format!("Undo ({})", crate::settings::keys_text(false, "Z"));
        if self
            .icon_control(ui, look, "undo", at(0.0), &UNDO, color(undo), undo)
            .on_hover_text(tip)
            .clicked()
            && undo
            && let Some(e) = &mut self.ed
        {
            e.undo();
        }
        let tip = format!("Redo ({})", crate::settings::keys_text(true, "Z"));
        if self
            .icon_control(ui, look, "redo", at(1.0), &REDO, color(redo), redo)
            .on_hover_text(tip)
            .clicked()
            && redo
            && let Some(e) = &mut self.ed
        {
            e.redo();
        }
    }

    /// A round button with a background of its own.
    #[allow(clippy::too_many_arguments)]
    fn round_button(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        id: &str,
        r: Rect,
        glyph: &Glyph,
        enabled: bool,
    ) -> Response {
        widgets::round_button(ui, look, Id::new(("editor", id)), r, glyph, enabled)
    }

    /// Opens or closes a menu at `button` and draws it below `anchor`.
    fn menu(
        &mut self,
        look: &Look,
        button: &Response,
        anchor: Rect,
        align: egui::RectAlign,
        rows: impl FnOnce(&mut Self, &mut Ui),
    ) {
        let width = self.menu_width(&button.ctx);
        widgets::menu(look, button, anchor, align, width, |ui| rows(self, ui));
    }

    /// `MENU_W`, on Linux more if a name and its key would meet: an action can have two
    /// shortcuts there ("Super+Shift+G or Print").
    fn menu_width(&self, ctx: &egui::Context) -> f32 {
        if !cfg!(target_os = "linux") {
            return MENU_W;
        }
        let p = ctx.debug_painter();
        let rows = [
            ("Capture Area", "area"),
            ("Capture Previous Area", "previous"),
            ("Capture Full Screen", "full"),
            ("Capture Window", "window"),
            ("Timed Capture (60 s)", "timed"),
            ("Record Video", "record"),
            ("Open from Clipboard", "clipboard"),
            ("Open Latest Image", "latest"),
        ];
        let widest = rows.iter().map(|(label, id)| {
            text_width(&p, label, font(13.0, 400))
                + text_width(&p, &self.settings.hotkey_short(id), font(13.0, 400))
        });
        // 12 on each side of a row, 24 between the two.
        (widest.fold(0.0, f32::max) + 48.0).ceil().max(MENU_W)
    }

    /// One line of a menu, blue under the pointer or the keyboard.
    fn row(&mut self, ui: &mut Ui, look: &Look, label: &str, key: &str) -> bool {
        widgets::row(ui, look, label, key)
    }

    fn separator(ui: &mut Ui, look: &Look) {
        widgets::separator(ui, look);
    }

    pub(super) fn new_capture_button(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        top: Rect,
        action: &mut Option<Action>,
    ) {
        let r = Rect::from_min_size(
            top.min + vec2(BAR_LEFT + NEW_CAPTURE_X, 12.0),
            vec2(36.0, 36.0),
        );
        let enabled = !self.busy();
        let button = self
            .round_button(ui, look, "new", r, &CAMERA, enabled)
            .on_hover_text("New capture");
        if !enabled {
            return;
        }
        let anchor = Rect::from_min_max(pos2(r.min.x - 2.0, r.min.y), r.max);
        self.menu(
            look,
            &button,
            anchor,
            egui::RectAlign::BOTTOM_START,
            |app, ui| {
                let delay = app.settings.delay_secs;
                let rows: [(String, &str, Action); 9] = [
                    (
                        "Capture Area".into(),
                        "area",
                        Action::Capture(CaptureKind::Area),
                    ),
                    (
                        "Capture Previous Area".into(),
                        "previous",
                        Action::Capture(CaptureKind::Previous),
                    ),
                    (
                        "Capture Full Screen".into(),
                        "full",
                        Action::Capture(CaptureKind::FullScreen),
                    ),
                    (
                        "Capture Window".into(),
                        "window",
                        Action::Capture(CaptureKind::Window),
                    ),
                    (
                        format!("Timed Capture ({delay} s)"),
                        "timed",
                        Action::Capture(CaptureKind::Timed(delay)),
                    ),
                    ("Record Video".into(), "record", Action::Record),
                    ("Open Picture…".into(), "", Action::OpenImage),
                    (
                        "Open from Clipboard".into(),
                        "clipboard",
                        Action::OpenClipboard,
                    ),
                    ("Open Latest Image".into(), "latest", Action::OpenLatest),
                ];
                for (label, id, a) in rows {
                    if a == Action::OpenImage {
                        Self::separator(ui, look);
                    }
                    let key = app.settings.hotkey_short(id);
                    if app.row(ui, look, &label, &key) {
                        *action = Some(a);
                    }
                }
            },
        );
    }

    fn right_buttons(&mut self, ui: &mut Ui, look: &Look, top: Rect, action: &mut Option<Action>) {
        let y = top.min.y + 12.0;
        let more = Rect::from_min_size(pos2(top.max.x - 14.0 - 36.0, y), vec2(36.0, 36.0));
        let text = |p: &egui::Painter, label: &str| text_width(p, label, font(13.0, 510));
        let copy_w = (text(ui.painter(), "Copy") + 32.0).round();
        let save_w = (text(ui.painter(), "Save") + 30.0).round();
        let copy = Rect::from_min_size(
            pos2(more.min.x - 10.0 - copy_w - 6.0, y),
            vec2(copy_w + 6.0, 36.0),
        );
        let save = Rect::from_min_size(
            pos2(copy.min.x - 10.0 - save_w - 6.0, y),
            vec2(save_w + 6.0, 36.0),
        );

        // Tab goes from left to right.
        let tip = format!(
            "Save to {} ({})",
            short_path(&self.settings.save_dir),
            crate::settings::keys_text(false, "S")
        );
        if self
            .text_capsule(ui, look, "Save", save)
            .on_hover_text(tip)
            .clicked()
        {
            self.save_picture(false);
        }
        let tip = format!(
            "Copy to the clipboard ({}). Nothing is uploaded.",
            crate::settings::keys_text(false, "C")
        );
        if self
            .text_capsule(ui, look, "Copy", copy)
            .on_hover_text(tip)
            .clicked()
        {
            self.copy_picture();
        }
        let button = self
            .round_button(ui, look, "more", more, &MORE, true)
            .on_hover_text("More");
        self.menu(
            look,
            &button,
            more,
            egui::RectAlign::BOTTOM_END,
            |app, ui| {
                if app.row(ui, look, "Save As…", "") {
                    app.save_picture(true);
                }
                let editor = platform::editor_label(&app.settings.external_editor);
                if app.row(ui, look, &format!("Open in {editor}"), "") {
                    app.open_in_external_editor();
                }
                if let Some(path) = app.ed.as_ref().and_then(|e| e.saved.clone()) {
                    if app.row(ui, look, &format!("Show in {}", platform::FILE_MANAGER), "") {
                        platform::reveal_path(&path);
                    }
                    if app.row(ui, look, "Copy File Path", "") {
                        platform::copy_text(&path.display().to_string());
                        app.toast("Copied the file path", None);
                    }
                }
                if app.row(ui, look, "Close", &crate::settings::keys_text(false, "W")) {
                    app.close_document(ui.ctx());
                }
                Self::separator(ui, look);
                if app.row(ui, look, "Open Picture…", "") {
                    *action = Some(Action::OpenImage);
                }
                if app.row(ui, look, "Open Saved Snaps Folder", "") {
                    *action = Some(Action::OpenFolder);
                }
                if app.row(ui, look, "Settings…", &app.settings.settings_hint()) {
                    *action = Some(Action::Settings);
                }
                Self::separator(ui, look);
                if app.row(ui, look, "Quit DyoSnap", "") {
                    *action = Some(Action::Quit);
                }
            },
        );
    }

    /// "Save" and "Copy": a capsule with a borderless button in it.
    fn text_capsule(&mut self, ui: &mut Ui, look: &Look, label: &str, capsule: Rect) -> Response {
        widgets::text_capsule(ui, look, Id::new(("editor", label)), label, capsule)
    }

    /// The file name with its format, and below it where the picture is, its size and zoom.
    fn name_and_status(&mut self, ui: &mut Ui, look: &Look, top: Rect) {
        let column = top.width() - 2.0 * SIDE_W;
        let cx = top.center().x;
        let p = ui.painter().clone();

        // The name and the PNG/JPG chip.
        let ext = self.settings.format.ext().to_uppercase();
        let chip_w = text_width(&p, &ext, font(11.0, 600)) + 12.0;
        let room = column - chip_w - 6.0;
        let name = self.ed.as_ref().map(|e| e.name.clone()).unwrap_or_default();
        let mut job = LayoutJob::simple_singleline(name, font(13.5, 650), look.fg);
        job.wrap = TextWrapping::truncate_at_width(room);
        let galley = p.layout_job(job);
        let naming = self.editor_ui.naming;
        let name_w = if naming {
            (galley.size().x + 40.0).max(180.0).min(room)
        } else {
            galley.size().x.max(16.0).ceil()
        };
        let row_y = top.min.y + 22.0;
        let left = (cx - (name_w + 6.0 + chip_w) / 2.0).round();
        let name_rect = Rect::from_min_size(pos2(left, row_y - 9.0), vec2(name_w, 18.0));
        if naming {
            let field = name_rect.expand2(vec2(0.0, 2.0));
            p.rect_filled(
                field,
                6.0,
                if look.dark {
                    Color32::from_black_alpha(90)
                } else {
                    Color32::WHITE
                },
            );
            p.rect_stroke(field, 6.0, Stroke::new(1.5, look.ring), StrokeKind::Outside);
            if let Some(e) = &mut self.ed {
                let edit = egui::TextEdit::singleline(&mut e.name)
                    .id(Id::new(("editor", "file_name")))
                    .frame(Frame::NONE)
                    .margin(Margin::ZERO)
                    .align(egui::Align2::CENTER_TOP)
                    .font(font(13.5, 650))
                    .text_color(look.fg)
                    .desired_width(f32::INFINITY);
                let resp = ui.put(name_rect.shrink2(vec2(6.0, 0.0)), edit);
                if std::mem::take(&mut self.editor_ui.focus_name) {
                    resp.request_focus();
                // Not `resp.has_focus()`: that is also false while another app is in front,
                // and switching apps must not end the name.
                } else if !ui.memory(|m| m.has_focus(resp.id)) {
                    self.editor_ui.naming = false;
                    // Enter or Esc ended the name; they are not meant for the picture too.
                    ui.input_mut(|i| {
                        i.consume_key(Modifiers::NONE, Key::Enter);
                        i.consume_key(Modifiers::NONE, Key::Escape);
                    });
                }
            }
        } else {
            let resp = control(ui, "name", name_rect, true)
                .on_hover_text("File name")
                .on_hover_cursor(egui::CursorIcon::Text);
            self.focus_ring(&p, look, name_rect, 5.0, &resp);
            p.galley(
                pos2(name_rect.min.x, row_y - galley.size().y / 2.0),
                galley,
                look.fg,
            );
            if resp.clicked() {
                self.editor_ui.naming = true;
                self.editor_ui.focus_name = true;
                ui.ctx().request_repaint();
            }
        }
        let chip =
            Rect::from_min_size(pos2(name_rect.max.x + 6.0, row_y - 9.0), vec2(chip_w, 18.0));
        let resp =
            control(ui, "format", chip, true).on_hover_text("Click to switch between PNG and JPG");
        p.rect_filled(chip, 6.0, look.well);
        feedback(&p, look, chip, 6.0, &resp);
        self.focus_ring(&p, look, chip, 6.0, &resp);
        text_at(&p, chip.center(), ext, font(11.0, 600), look.dim);
        if resp.clicked() {
            self.settings.format = match self.settings.format {
                ImageFormat::Png => ImageFormat::Jpg,
                ImageFormat::Jpg => ImageFormat::Png,
            };
            self.settings.save();
        }

        // The status line.
        let (status, glyph, color) = match self.clip_status() {
            ClipStatus::Updating => ("Updating the clipboard", &DOTS, look.dim),
            ClipStatus::Picture => ("On the clipboard", &CHECK, look.ok),
            ClipStatus::Path => ("Path on the clipboard", &CHECK, look.ok),
            ClipStatus::Missing => ("Not on the clipboard", &MISSING, look.dim),
        };
        let size = self.ed.as_ref().map_or(String::new(), |e| {
            let percent = (e.zoom * e.ppp * 100.0).round();
            format!(
                "{} × {} · {percent}%",
                e.doc.base.width(),
                e.doc.base.height()
            )
        });
        let small = font(11.5, 400);
        let status_w = text_width(&p, status, small.clone());
        let dot_w = text_width(&p, "·", small.clone());
        let size_w = text_width(&p, &size, small.clone());
        let total = 11.0 + 5.0 + status_w + 5.0 + dot_w + 5.0 + size_w;
        let y = top.min.y + 40.0;
        let mut x = (cx - total / 2.0).round();
        let left_text = |x: f32, text: &str| {
            p.text(
                pos2(x, y),
                Align2::LEFT_CENTER,
                text,
                small.clone(),
                look.dim,
            )
        };
        paint_icon(&p, pos2(x + 5.5, y), glyph, color);
        x += 16.0;
        left_text(x, status);
        x += status_w + 5.0;
        left_text(x, "·");
        x += dot_w + 5.0;
        let r = Rect::from_min_size(pos2(x, y - 8.0), vec2(size_w, 16.0));
        let tip = format!(
            "Pinch to zoom, two fingers to move. Click or {} to fit the window.",
            crate::settings::keys_text(false, "0")
        );
        let resp = control(ui, "fit", r, true).on_hover_text(tip);
        feedback(&p, look, r.expand2(vec2(3.0, 0.0)), 5.0, &resp);
        self.focus_ring(&p, look, r, 5.0, &resp);
        left_text(x, &size);
        if resp.clicked()
            && let Some(e) = &mut self.ed
        {
            e.reset_view();
        }
    }

    fn tool_pill(&mut self, ui: &mut Ui, look: &Look, strip: Rect) {
        let pill = Rect::from_min_size(
            pos2(
                (strip.center().x - PILL_W / 2.0).round(),
                strip.max.y - PILL_MARGIN - PILL_H,
            ),
            vec2(PILL_W, PILL_H),
        );
        control(ui, "pill", pill, false);
        look.capsule(ui.painter(), pill, PILL_H / 2.0);
        let cy = pill.center().y;
        let separator = |p: &egui::Painter, x: f32| {
            p.rect_filled(
                Rect::from_min_size(pos2(x, cy - 11.0), vec2(1.0, 22.0)),
                0.0,
                look.hair,
            );
        };
        let mut x = pill.min.x + 8.0;

        let [r, g, b, a] = self.settings.color;
        let mut color = Color32::from_rgba_unmultiplied(r, g, b, a);
        let mut width = self.settings.width;
        let before = (color, width);

        self.colour_button(
            ui,
            look,
            Rect::from_min_size(pos2(x, cy - 18.0), vec2(60.0, 36.0)),
            pill,
            &mut color,
        );
        x += 60.0 + 4.0 + 4.0;
        separator(ui.painter(), x);
        x += 1.0 + 6.0 + 4.0;

        // Thickness: a small dot, the slider, a large dot.
        ui.painter().circle_filled(pos2(x + 2.0, cy), 2.0, look.dim);
        x += 12.0;
        self.thickness_slider(
            ui,
            look,
            Rect::from_min_size(pos2(x, cy - 18.0), vec2(84.0, 36.0)),
            &mut width,
        );
        x += 92.0;
        ui.painter().circle_filled(pos2(x + 7.0, cy), 7.0, look.dim);
        x += 14.0 + 4.0 + 4.0;

        if (color, width) != before {
            self.settings.color = color.to_srgba_unmultiplied();
            self.settings.width = width;
            let style = self.style();
            if let Some(e) = &mut self.ed {
                e.restyle_selected(style);
            }
        }
        // After the change above, so the value set on release still belongs to the drag.
        if !ui.input(|i| i.pointer.any_down())
            && let Some(e) = &mut self.ed
        {
            e.end_restyle();
        }

        for t in &TOOLS {
            if t.group {
                x += 5.0;
                separator(ui.painter(), x);
                x += 1.0 + 5.0 + 4.0;
            }
            let r = Rect::from_min_size(pos2(x, cy - 18.0), vec2(36.0, 36.0));
            x += 40.0;
            let chosen = t.tool == Some(self.tool);
            if chosen {
                ui.painter().rect_filled(r, 18.0, ACCENT);
            }
            let fg = if chosen { Color32::WHITE } else { look.fg };
            if self
                .icon_control(ui, look, t.tip, r, &t.glyph, fg, true)
                .on_hover_text(t.tip)
                .clicked()
            {
                match t.tool {
                    Some(tool) => self.choose_tool(tool),
                    None => {
                        if let Some(e) = &mut self.ed {
                            // An open text box would take the dialog's Enter and Esc.
                            e.commit_text();
                            // A crop frame would not fit the resized picture.
                            e.crop = None;
                            // Opened with the keyboard, this Enter must not resize at once.
                            ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                            e.resize = Some(ResizeDlg {
                                w: e.doc.base.width(),
                                h: e.doc.base.height(),
                                keep: true,
                            });
                        }
                    }
                }
            }
        }
    }

    fn colour_button(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        r: Rect,
        pill: Rect,
        color: &mut Color32,
    ) {
        let resp = control(ui, "colour", r, true).on_hover_text("Colour");
        let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&resp));
        let p = ui.painter().clone();
        if open {
            p.rect_filled(r, 18.0, look.well);
        }
        feedback(&p, look, r, 18.0, &resp);
        self.focus_ring(&p, look, r, 18.0, &resp);
        let swatch =
            Rect::from_min_size(pos2(r.min.x + 7.0, r.center().y - 11.0), vec2(30.0, 22.0));
        p.rect_filled(swatch, 7.0, *color);
        p.rect_stroke(
            swatch,
            7.0,
            Stroke::new(0.5, look.hair),
            StrokeKind::Outside,
        );
        p.rect_stroke(
            swatch,
            7.0,
            Stroke::new(0.5, Color32::from_black_alpha(77)),
            StrokeKind::Inside,
        );
        paint_icon(
            &p,
            pos2(swatch.max.x + 10.5, r.center().y),
            &CHEVRON,
            look.dim,
        );

        if !open {
            self.editor_ui.custom_colour = false;
        }
        let anchor = Rect::from_min_max(pos2(pill.min.x, pill.min.y), pill.max);
        Popup::from_toggle_button_response(&resp)
            .anchor(anchor)
            .align(egui::RectAlign::TOP_START)
            .gap(7.0)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .frame(look.popup_frame(22, 14))
            .show(|ui| {
                ui.set_width(188.0);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                self.colour_popover(ui, look, color);
            });
    }

    fn colour_popover(&mut self, ui: &mut Ui, look: &Look, color: &mut Color32) {
        const NAMES: [&str; 10] = [
            "Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Pink", "White", "Grey", "Black",
        ];
        let (grid, _) = ui.allocate_exact_size(vec2(188.0, 69.0), Sense::hover());
        for (i, (c, name)) in PALETTE.iter().zip(NAMES).enumerate() {
            let at = vec2((i % 5) as f32 * 39.5, (i / 5) as f32 * 39.0);
            let r = Rect::from_min_size(grid.min + at, vec2(30.0, 30.0));
            let resp = control(ui, name, r, true).on_hover_text(name);
            let p = ui.painter();
            p.rect_filled(r, 9.0, *c);
            feedback(p, look, r, 9.0, &resp);
            if *c == *color {
                p.rect_stroke(r, 9.0, Stroke::new(2.0, look.gap_ring), StrokeKind::Outside);
                p.rect_stroke(
                    r.expand(2.0),
                    11.0,
                    Stroke::new(2.0, ACCENT),
                    StrokeKind::Outside,
                );
            } else {
                p.rect_stroke(
                    r,
                    9.0,
                    Stroke::new(0.5, Color32::from_black_alpha(64)),
                    StrokeKind::Inside,
                );
            }
            self.focus_ring(p, look, r, 9.0, &resp);
            if resp.clicked() {
                *color = *c;
                ui.close();
            }
        }
        ui.add_space(12.0);
        let (r, _) = ui.allocate_exact_size(vec2(188.0, 30.0), Sense::hover());
        let resp = control(ui, "custom", r, true);
        let p = ui.painter();
        p.rect_filled(r, 15.0, look.well);
        feedback(p, look, r, 15.0, &resp);
        self.focus_ring(p, look, r, 15.0, &resp);
        text_at(p, r.center(), "Custom…", font(13.0, 510), look.fg);
        if resp.clicked() {
            self.editor_ui.custom_colour = !self.editor_ui.custom_colour;
        }
        if self.editor_ui.custom_colour {
            ui.add_space(12.0);
            // egui's row of values is as narrow as this makes it, to fit the column.
            ui.spacing_mut().item_spacing = vec2(2.0, 6.0);
            ui.spacing_mut().slider_width = 188.0;
            ui.spacing_mut().button_padding = vec2(2.0, 2.0);
            ui.spacing_mut().interact_size.x = 0.0;
            ui.style_mut()
                .text_styles
                .insert(egui::TextStyle::Button, font(11.0, 400));
            color_picker_color32(ui, color, Alpha::OnlyBlend);
        }
    }

    fn thickness_slider(&mut self, ui: &mut Ui, look: &Look, r: Rect, width: &mut f32) {
        const MIN: f32 = 1.0;
        const MAX: f32 = 20.0;
        const KNOB: f32 = 18.0;
        let travel = r.width() - KNOB;
        let resp = control(ui, "thickness", r, true).on_hover_text("Thickness and text size");
        if (resp.is_pointer_button_down_on() || resp.clicked())
            && let Some(at) = resp.interact_pointer_pos()
        {
            *width = MIN + (MAX - MIN) * ((at.x - r.min.x - KNOB / 2.0) / travel).clamp(0.0, 1.0);
        }
        if resp.has_focus() {
            // The arrows change the value instead of moving the focus.
            let keys = egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, keys));
            let step = ui.input(|i| {
                let on = |k| i.num_presses(k) as f32;
                on(Key::ArrowRight) + on(Key::ArrowUp) - on(Key::ArrowLeft) - on(Key::ArrowDown)
            });
            if step != 0.0 {
                *width = (width.round() + step).clamp(MIN, MAX);
            }
        }
        let p = ui.painter();
        let track = Rect::from_min_size(pos2(r.min.x, r.min.y + 16.0), vec2(r.width(), 4.0));
        p.rect_filled(track, 2.0, look.track);
        let at = (width.clamp(MIN, MAX) - MIN) / (MAX - MIN);
        let knob = pos2(r.min.x + at * travel + KNOB / 2.0, r.min.y + 18.0);
        let square = Rect::from_center_size(knob, Vec2::splat(KNOB));
        let shadow = egui::epaint::Shadow {
            offset: [0, 1],
            blur: 4,
            spread: 0,
            color: Color32::from_black_alpha(77),
        };
        p.add(shadow.as_shape(square, KNOB / 2.0));
        p.circle_filled(knob, KNOB / 2.0, Color32::WHITE);
        p.circle_stroke(
            knob,
            KNOB / 2.0 + 0.25,
            Stroke::new(0.5, Color32::from_black_alpha(56)),
        );
        self.focus_ring(p, look, square, KNOB / 2.0, &resp);
    }
}
