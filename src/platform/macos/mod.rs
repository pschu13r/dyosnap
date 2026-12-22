//! macOS implementation of `crate::platform`.

mod capture;
mod clipboard;
mod displays;
mod editor_bar;
mod permissions;
mod recording;
mod sck;
mod system;
mod tray;

pub use capture::*;
pub use clipboard::*;
pub use displays::*;
pub use editor_bar::*;
pub use permissions::*;
pub use recording::*;
pub use sck::capture_images_each;
pub use system::*;
pub use tray::*;
