//! What is left of the older look on Linux: the recording options of the capture overlay.

use super::*;

const DIM_TEXT: Color32 = Color32::from_rgb(150, 150, 156);

pub(super) fn video_options(ui: &mut Ui, s: &mut Settings, devices: &Arc<Mutex<Option<Devices>>>, has_ff: bool) {
    let mut changed = false;
    ui.add_enabled_ui(has_ff, |ui| {
        egui::ComboBox::from_id_salt("fps")
            .width(240.0)
            .selected_text(format!("{} frames per second", s.fps))
            .show_ui(ui, |ui| {
                for f in [10, 15, 24, 30, 60] {
                    changed |= ui.selectable_value(&mut s.fps, f, format!("{f} frames per second")).changed();
                }
            });
        egui::ComboBox::from_id_salt("quality")
            .width(240.0)
            .selected_text(s.quality.label())
            .show_ui(ui, |ui| {
                for q in [Quality::High, Quality::Medium, Quality::Low] {
                    changed |= ui.selectable_value(&mut s.quality, q, q.label()).changed();
                }
            });
    });
    if let Some(note) = crate::platform::encoder_note() {
        ui.label(egui::RichText::new(note).small().color(DIM_TEXT));
    }
    changed |= ui.checkbox(&mut s.capture_cursor, "Capture mouse cursor").changed();
    // Wayland tells no app about clicks in other apps' windows.
    let mut off = false;
    ui.add_enabled(false, egui::Checkbox::new(&mut off, "Capture mouse clicks"))
        .on_disabled_hover_text("Not on Linux: Wayland tells no app about clicks in other windows.");
    ui.label("Audio input:");
    let inputs = devices.lock().ok().and_then(|d| d.as_ref().map(|d| d.audio_inputs.clone())).unwrap_or_default();
    let current = s.audio.clone().unwrap_or_else(|| "Do Not Record Audio".into());
    egui::ComboBox::from_id_salt("audio").width(240.0).selected_text(current).show_ui(ui, |ui| {
        changed |= ui.selectable_value(&mut s.audio, None, "Do Not Record Audio").changed();
        if has_ff {
            for name in inputs {
                changed |= ui.selectable_value(&mut s.audio, Some(name.clone()), name).changed();
            }
        } else {
            changed |= ui
                .selectable_value(&mut s.audio, Some("Default".into()), "Default microphone")
                .changed();
        }
    });
    if !has_ff {
        ui.label(
            egui::RichText::new("Install ffmpeg for frame rate, quality, pause and trimming.")
                .small()
                .color(DIM_TEXT),
        );
    }
    if changed {
        s.save();
    }
}
