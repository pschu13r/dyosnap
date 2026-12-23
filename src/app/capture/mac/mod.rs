//! macOS: the recording bar (`bar`) in the look of the capture overlay (`capture::look`), and
//! the debug views of both (`demo`). Always dark.

use super::look::{digits, glass, tone};
use super::*;
use crate::recbar;

mod bar;
mod corners;
#[cfg(debug_assertions)]
mod demo;

pub(super) use bar::{Bar, bar, finish_bar_window};
#[cfg(debug_assertions)]
pub(in crate::app) use demo::demo;
