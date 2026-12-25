//! The menu-bar icon and the global shortcuts (tray-icon and global-hotkey crates).

use super::camera;
use crate::platform::{MenuEntry, Sink};
use crate::settings::Hotkey;
use global_hotkey::hotkey::HotKey;
use objc2::msg_send;
use objc2_app_kit::{NSImage, NSImageSymbolConfiguration, NSMenu};
use objc2_foundation::NSString;
use tray_icon::menu::{ContextMenu, Menu, MenuItem, PredefinedMenuItem, Submenu};

pub struct Tray(tray_icon::TrayIcon);

impl Tray {
    pub fn new(menu: Vec<MenuEntry>, sink: Sink) -> Option<Self> {
        crate::platform::send_opened_files_to(sink.clone());
        tray_icon::menu::MenuEvent::set_event_handler(Some(std::sync::Arc::new(
            move |e: tray_icon::menu::MenuEvent| sink(e.id.0.clone()),
        )));
        let mut b = tray_icon::TrayIconBuilder::new()
            .with_menu(Box::new(build(&menu)))
            .with_tooltip("DyoSnap")
            .with_icon_as_template(true);
        if let Some(i) = icon(false) {
            b = b.with_icon(i);
        }
        b.build().ok().map(Self)
    }

    pub fn set_menu(&self, menu: Vec<MenuEntry>) {
        self.0.set_menu(Some(Box::new(build(&menu))));
    }

    /// Switches between the camera and the red recording dot.
    pub fn set_recording(&self, on: bool) {
        let _ = self.0.set_icon_with_as_template(icon(on), !on);
    }

    /// Text next to the icon (the recording timer).
    pub fn set_title(&self, title: Option<&str>) {
        self.0.set_title(title);
    }
}

/// The menu-bar icon in pixels: 22 points at 2 pixels per point.
const ICON_PX: u32 = 44;

fn icon(recording: bool) -> Option<tray_icon::Icon> {
    tray_icon::Icon::from_rgba_with_scale(icon_pixels(recording), ICON_PX, ICON_PX, 2.0).ok()
}

/// The camera in black (macOS colours a template image itself), or while recording a
/// red dot with a thin white ring.
fn icon_pixels(recording: bool) -> Vec<u8> {
    use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
    let mut pm = Pixmap::new(ICON_PX, ICON_PX).expect("icon size");
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    let c = ICON_PX as f32 / 2.0;
    if recording {
        paint.set_color(Color::from_rgba8(255, 59, 48, 255));
        if let Some(dot) = PathBuilder::from_circle(c, c, 16.0) {
            pm.fill_path(&dot, &paint, FillRule::Winding, Transform::identity(), None);
        }
        paint.set_color(Color::WHITE);
        if let Some(ring) = PathBuilder::from_circle(c, c, 12.0) {
            pm.stroke_path(
                &ring,
                &paint,
                &Stroke {
                    width: 2.0,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
        }
    } else {
        paint.set_color(Color::BLACK);
        // 680 units of the camera's grid are 21 points.
        let scale = 42.0 / 680.0;
        let t = Transform::from_row(
            scale,
            0.0,
            0.0,
            scale,
            c - camera::CENTER.0 * scale,
            c - camera::CENTER.1 * scale,
        );
        if let Some(p) = camera::camera(124.0) {
            pm.fill_path(&p, &paint, FillRule::EvenOdd, t, None);
        }
    }
    // tiny-skia is premultiplied; the tray wants straight alpha.
    pm.pixels()
        .iter()
        .flat_map(|p| {
            let p = p.demultiply();
            [p.red(), p.green(), p.blue(), p.alpha()]
        })
        .collect()
}

fn build(entries: &[MenuEntry]) -> Menu {
    let menu = Menu::new();
    for e in entries {
        match e {
            MenuEntry::Separator => {
                let _ = menu.append(&PredefinedMenuItem::separator());
            }
            MenuEntry::Item { .. } => {
                let _ = menu.append(&item(e));
            }
            MenuEntry::Submenu { text, items } => {
                let _ = menu.append(&submenu(text, items));
            }
        }
    }
    add_symbols(&menu, entries);
    menu
}

/// The SF Symbol in front of a menu entry.
fn symbol(e: &MenuEntry) -> Option<&'static str> {
    Some(match e {
        MenuEntry::Submenu { .. } => "clock",
        MenuEntry::Item { id, .. } => match id.as_str() {
            "area" => "plus.viewfinder",
            "previous" => "arrow.counterclockwise",
            "full" => "tv",
            "record" => "smallcircle.circle",
            "open" | "folder" => "folder",
            "clipboard" => "clipboard",
            "latest" => "photo",
            "settings" => "slider.horizontal.3",
            "quit" | "cancel" => "xmark",
            "finish" => "stop",
            "pause" => "pause",
            "resume" => "play",
            _ => return None,
        },
        MenuEntry::Separator => return None,
    })
}

/// Puts the symbols on the top-level entries. muda only knows named AppKit images, so
/// they go onto the NSMenuItems directly; the nth entry is the nth item.
fn add_symbols(menu: &Menu, entries: &[MenuEntry]) {
    // SAFETY: muda's `Menu` owns this NSMenu for as long as it lives, and menus are only
    // built on the main thread.
    let Some(ns) = (unsafe { menu.ns_menu().cast::<NSMenu>().as_ref() }) else {
        return;
    };
    // Outlines: some symbols would otherwise fill parts in a second tone.
    let outline = NSImageSymbolConfiguration::configurationPreferringMonochrome();
    for (i, e) in entries.iter().enumerate() {
        let Some(name) = symbol(e) else { continue };
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(name),
            None,
        )
        .and_then(|i| i.imageWithSymbolConfiguration(&outline));
        if let Some(item) = ns.itemAtIndex(i as isize) {
            item.setImage(image.as_deref());
            // macOS 27 hides menu item images unless the item asks to show them
            // (NSMenuItemImageVisibilityVisible). objc2-app-kit 0.3 has no binding.
            // SAFETY: an NSInteger property of NSMenuItem, on every macOS DyoSnap runs on.
            let _: () = unsafe { msg_send![&*item, setPreferredImageVisibility: 1isize] };
        }
    }
}

fn submenu(text: &str, entries: &[MenuEntry]) -> Submenu {
    let sub = Submenu::new(text, true);
    for e in entries {
        match e {
            MenuEntry::Separator => {
                let _ = sub.append(&PredefinedMenuItem::separator());
            }
            MenuEntry::Item { .. } => {
                let _ = sub.append(&item(e));
            }
            MenuEntry::Submenu { text, items } => {
                let _ = sub.append(&submenu(text, items));
            }
        }
    }
    sub
}

fn item(e: &MenuEntry) -> MenuItem {
    let MenuEntry::Item {
        id,
        text,
        enabled,
        key,
    } = e
    else {
        unreachable!()
    };
    let acc = key.as_ref().and_then(to_accelerator);
    if id.is_empty() {
        MenuItem::new(text, *enabled, acc)
    } else {
        MenuItem::with_id(id.as_str(), text, *enabled, acc)
    }
}

fn to_accelerator(k: &Hotkey) -> Option<tray_icon::menu::accelerator::Accelerator> {
    use tray_icon::menu::accelerator::{Accelerator, Code, Modifiers as M};
    let code: Code = k.code.parse().ok()?;
    let mut m = M::empty();
    m.set(M::META, k.cmd);
    m.set(M::ALT, k.alt);
    m.set(M::CONTROL, k.ctrl);
    m.set(M::SHIFT, k.shift);
    Some(Accelerator::new(m, code))
}

/// Global shortcuts that work while another app is in front.
pub struct Hotkeys {
    mgr: global_hotkey::GlobalHotKeyManager,
    registered: std::sync::Arc<std::sync::Mutex<Vec<(u32, String)>>>,
    keys: Vec<HotKey>,
}

impl Hotkeys {
    pub fn new(sink: Sink) -> Option<Self> {
        let mgr = global_hotkey::GlobalHotKeyManager::new().ok()?;
        let registered: std::sync::Arc<std::sync::Mutex<Vec<(u32, String)>>> = Default::default();
        let reg = registered.clone();
        global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(
            move |e: global_hotkey::GlobalHotKeyEvent| {
                if e.state != global_hotkey::HotKeyState::Pressed {
                    return;
                }
                let id = reg
                    .lock()
                    .ok()
                    .and_then(|r| r.iter().find(|(i, _)| *i == e.id).map(|(_, a)| a.clone()));
                if let Some(id) = id {
                    sink(id);
                }
            },
        ));
        Some(Self {
            mgr,
            registered,
            keys: Vec::new(),
        })
    }

    /// The shortcuts as the system has them. macOS uses DyoSnap's own settings.
    pub fn live_labels(&self) -> Option<std::collections::HashMap<String, String>> {
        None
    }

    /// Whether the system can open its own page for changing the shortcuts.
    pub fn can_configure(&self) -> bool {
        false
    }

    pub fn configure(&self) {}

    /// Replaces all shortcuts. Each item is (action id, description, key). Actions without a
    /// key are skipped. The description is for desktops that list the shortcuts (Linux).
    pub fn set(&mut self, keys: &[(String, String, Option<Hotkey>)]) {
        let _ = self.mgr.unregister_all(&self.keys);
        self.keys.clear();
        let mut reg = Vec::new();
        for (id, _, k) in keys {
            let Some(hk) = k.as_ref().and_then(to_global_hotkey) else {
                continue;
            };
            if self.mgr.register(hk).is_ok() {
                self.keys.push(hk);
                reg.push((hk.id(), id.clone()));
            }
        }
        if let Ok(mut r) = self.registered.lock() {
            *r = reg;
        }
    }
}

fn to_global_hotkey(k: &Hotkey) -> Option<HotKey> {
    use global_hotkey::hotkey::{Code, Modifiers as M};
    let code: Code = k.code.parse().ok()?;
    let mut m = M::empty();
    m.set(M::META, k.cmd);
    m.set(M::ALT, k.alt);
    m.set(M::CONTROL, k.ctrl);
    m.set(M::SHIFT, k.shift);
    Some(HotKey::new(if m.is_empty() { None } else { Some(m) }, code))
}
