//! macOS implementation of `crate::platform`.

mod camera;
mod capture;
mod clipboard;
mod displays;
mod editor_window;
mod home_window;
mod open_panel;
mod permissions;
mod recording;
mod sck;
mod settings_window;
mod system;
mod tray;

pub use capture::*;
pub use clipboard::*;
pub use displays::*;
pub use editor_window::*;
pub use home_window::*;
pub use open_panel::*;
pub use permissions::*;
pub use recording::*;
pub use sck::capture_images_each;
pub use settings_window::*;
pub use system::*;
pub use tray::*;
