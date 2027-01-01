//! macOS: the recording bar (`bar`) in the look of the capture overlay (`capture::look`), and
//! Always dark.

use super::look::{digits, glass, tone};
use super::*;
use crate::recbar;

mod bar;
mod corners;

pub(super) use bar::{Bar, bar, finish_bar_window};
