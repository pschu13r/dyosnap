//! Colours, sizes and the egui style.

use super::*;

// ---------------------------------------------------------------- colours

pub(super) const BAR: Color32 = Color32::from_rgb(44, 44, 46);
pub(super) const BTN: Color32 = Color32::from_rgb(58, 58, 60);
pub(super) const BTN_HOVER: Color32 = Color32::from_rgb(72, 72, 76);
pub(super) const BLUE: Color32 = Color32::from_rgb(40, 76, 186);
#[cfg(target_os = "linux")]
pub(super) const RED: Color32 = Color32::from_rgb(226, 38, 38);
pub(super) const TEXT: Color32 = Color32::from_rgb(235, 235, 240);
pub(super) const PALETTE: [Color32; 10] = [
    Color32::from_rgb(235, 51, 36),
    Color32::from_rgb(255, 149, 0),
    Color32::from_rgb(255, 214, 10),
    Color32::from_rgb(52, 199, 89),
    Color32::from_rgb(0, 122, 255),
    Color32::from_rgb(175, 82, 222),
    Color32::from_rgb(255, 55, 140),
    Color32::from_rgb(255, 255, 255),
    Color32::from_rgb(142, 142, 147),
    Color32::from_rgb(0, 0, 0),
];

#[cfg(target_os = "linux")]
impl DyoSnap {
    /// The theme of the window, and with it of its title bar. The start page, the picture
    /// editor and Settings follow the desktop, or what was chosen in Settings. The video
    /// window and the capture overlay are always dark.
    pub(super) fn window_theme(&self) -> egui::Theme {
        // Settings alone in the window; else Settings has a window of its own, whose title bar
        // `Prefs` sets.
        let follows =
            self.root_prefs || self.ed.is_some() || (self.video.is_none() && self.select.is_none());
        if follows && !platform::system_is_dark() {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        }
    }
}

pub(super) fn setup_style(ctx: &egui::Context, font_bytes: Vec<u8>) {
    // ⌘+ / ⌘- / ⌘0 zoom the picture, not the whole interface.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    // Linux: egui's Ctrl+Q would close a DyoSnap window. macOS keeps ⌘Q.
    if cfg!(target_os = "linux") {
        ctx.options_mut(|o| o.quit_shortcuts.clear());
    }
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "annot".into(),
        Arc::new(egui::FontData::from_owned(font_bytes)),
    );
    fonts
        .families
        .insert(egui::FontFamily::Name("annot".into()), vec!["annot".into()]);
    // Small system font with the ⌥ ⌘ ⇧ key symbols, used as a fallback.
    if let Ok(sym) = std::fs::read(platform::SYMBOL_FONT) {
        fonts
            .font_data
            .insert("symbols".into(), Arc::new(egui::FontData::from_owned(sym)));
        for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(fam)
                .or_default()
                .push("symbols".into());
        }
    }
    super::editor_style::add_fonts(&mut fonts);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::dark();
        let v = &mut style.visuals;
        v.panel_fill = BAR;
        v.window_fill = Color32::from_rgb(38, 38, 40);
        v.extreme_bg_color = Color32::from_rgb(30, 30, 32);
        v.selection.bg_fill = BLUE;
        v.widgets.inactive.weak_bg_fill = BTN;
        v.widgets.inactive.bg_fill = BTN;
        v.widgets.hovered.weak_bg_fill = BTN_HOVER;
        v.widgets.hovered.bg_fill = BTN_HOVER;
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        v.widgets.inactive.fg_stroke.color = TEXT;
        // Set here, not left to egui's defaults: the dialogs are laid out with it.
        style.spacing.item_spacing = vec2(8.0, 3.0);
        style.spacing.button_padding = vec2(8.0, 3.0);
        style.spacing.interact_size.y = 22.0;
        for (ts, f) in style.text_styles.iter_mut() {
            // Same text sizes as the settings window.
            f.size = match ts {
                egui::TextStyle::Small => 11.0,
                egui::TextStyle::Heading => 17.0,
                _ => 13.0,
            };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_q_closes_no_window_on_linux() {
        let ctx = egui::Context::default();
        setup_style(&ctx, Vec::new());
        let none = ctx.options(|o| o.quit_shortcuts.is_empty());
        assert_eq!(none, cfg!(target_os = "linux"));
    }
}
