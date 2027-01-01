//! The picture just edited. When its editor closes, the picture and its shapes are written
//! next to `latest-capture.png`, so "Open Latest Image" can bring it back with every shape
//! still editable. A new capture makes it obsolete (see `forget`). The place is one "slot":
//! an editor that was never edited does not overwrite what it holds (see
//! `Editor::goes_into_slot`), and "Open Latest Image" swaps it with the open editor.

use super::*;
use crate::doc::Shape;
use crate::editor::Origin;
use serde::{Deserialize, Serialize};
use std::sync::Condvar;
use std::sync::atomic::{AtomicU64, Ordering};

const FORMAT_VERSION: u32 = 1;

/// Goes up when the saved edit is dropped or a newer one is written, so a write that has not
/// started yet does not bring the old one back.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// One file operation at a time.
static FILES: Mutex<()> = Mutex::new(());
/// How long to wait for a running write: a disk that hangs must not keep DyoSnap from
/// quitting.
const WRITE_WAIT: Duration = Duration::from_secs(10);

/// The writes that are not done yet.
static WRITES: Writes = Writes::new();

/// Counts running writes, so quitting can wait for them.
struct Writes {
    count: Mutex<usize>,
    done: Condvar,
}

/// One running write; dropping it, also in a panic, counts it as done.
struct Running<'a>(&'a Writes);

impl Writes {
    const fn new() -> Self {
        Self {
            count: Mutex::new(0),
            done: Condvar::new(),
        }
    }

    fn start(&self) -> Running<'_> {
        *self.count.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        Running(self)
    }

    /// Returns false if writes are still running after `limit`.
    fn wait(&self, limit: Duration) -> bool {
        let count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        let (_count, res) = self
            .done
            .wait_timeout_while(count, limit, |n| *n > 0)
            .unwrap_or_else(|e| e.into_inner());
        !res.timed_out()
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        *self.0.count.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        self.0.done.notify_all();
    }
}

/// Waits until the edits given to `save` are on disk, at most `WRITE_WAIT`.
pub(super) fn wait_for_writes() {
    if !WRITES.wait(WRITE_WAIT) {
        log::warn!("the last edit is not written yet; not waiting any longer");
    }
}

/// Whether there is a saved edit, or one is being written.
pub(super) fn has_edit() -> bool {
    !WRITES.wait(Duration::ZERO) || json_path().is_some_and(|p| p.is_file())
}

/// What "Open Latest Image" shows.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Source {
    /// The open editor, as it is.
    Open,
    /// The saved edit.
    Slot,
    /// The newest screenshot.
    Capture,
}

/// `open`: where the open editor came from, if there is one. `slot`: see `has_edit`.
pub(super) fn latest_source(open: Option<Origin>, slot: bool) -> Source {
    match open {
        // It is the latest picture itself: never an older version in its place.
        Some(Origin::Latest | Origin::Slot) => Source::Open,
        _ if slot => Source::Slot,
        _ => Source::Capture,
    }
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
enum BaseRef {
    /// The base is `latest-capture.png` as it is.
    Latest,
    /// The base was cropped, resized or came from elsewhere: it is `latest-edit.png`.
    Own,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct EditFile {
    version: u32,
    name: String,
    saved: Option<PathBuf>,
    saved_name: String,
    ppp: f32,
    /// The resolution of the picture's files (see `Editor::dpi`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dpi: Option<[f32; 2]>,
    base: BaseRef,
    shapes: Vec<Shape>,
}

fn json_path() -> Option<PathBuf> {
    latest_capture_path().map(|p| p.with_file_name("latest-edit.json"))
}

fn png_path() -> Option<PathBuf> {
    latest_capture_path().map(|p| p.with_file_name("latest-edit.png"))
}

/// Drops the saved edit (a new capture is the latest picture now).
pub(super) fn forget() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    let _g = FILES.lock().unwrap_or_else(|e| e.into_inner());
    for p in [json_path(), png_path()].into_iter().flatten() {
        let _ = std::fs::remove_file(p);
    }
}

/// Writes the edit in the background (encoding a picture takes a while).
pub(super) fn save(ed: &Editor) {
    let file = EditFile {
        version: FORMAT_VERSION,
        name: ed.name.clone(),
        saved: ed.saved.clone(),
        saved_name: ed.saved_name.clone(),
        ppp: ed.ppp,
        dpi: ed.dpi,
        base: if ed.base_is_latest() {
            BaseRef::Latest
        } else {
            BaseRef::Own
        },
        shapes: ed.doc.shapes.clone(),
    };
    let base = ed.doc.base.clone();
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let running = WRITES.start();
    std::thread::spawn(move || {
        let _running = running;
        let _g = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if generation != GENERATION.load(Ordering::SeqCst) {
            return;
        }
        let (Some(json), Some(png)) = (json_path(), png_path()) else {
            return;
        };
        if let Some(d) = json.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let mut file = file;
        if file.base == BaseRef::Latest && !latest_capture_path().is_some_and(|p| p.is_file()) {
            file.base = BaseRef::Own;
        }
        if file.base == BaseRef::Own {
            let tmp = png.with_extension("png.tmp");
            let ok = encode_image(&base, "png", 100, file.dpi)
                .ok()
                .is_some_and(|b| std::fs::write(&tmp, b).is_ok())
                && std::fs::rename(&tmp, &png).is_ok();
            if !ok {
                let _ = std::fs::remove_file(&tmp);
                return;
            }
        } else {
            let _ = std::fs::remove_file(&png);
        }
        let Ok(text) = serde_json::to_vec(&file) else {
            return;
        };
        let tmp = json.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_err() || std::fs::rename(&tmp, &json).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    });
}

/// The saved edit as an editor, or `None` if there is none or it can't be read.
pub(super) fn load(native_ppp: f32) -> Option<Editor> {
    // An editor that was replaced just now may still be on its way.
    wait_for_writes();
    let _g = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let file: EditFile = serde_json::from_slice(&std::fs::read(json_path()?).ok()?).ok()?;
    if file.version != FORMAT_VERSION {
        return None;
    }
    let img = match file.base {
        BaseRef::Latest => image::open(latest_capture_path()?).ok()?,
        BaseRef::Own => image::open(png_path()?).ok()?,
    };
    let mut ed = Editor::new(
        img.to_rgba8(),
        file.name,
        if file.ppp.is_finite() {
            file.ppp
        } else {
            native_ppp
        },
    );
    ed.doc.shapes = file.shapes;
    ed.dpi = file.dpi;
    // A file that was saved and is gone since is saved again under a new name.
    if let Some(p) = file.saved.filter(|p| p.is_file()) {
        ed.saved = Some(p);
        ed.saved_name = file.saved_name;
    }
    if file.base == BaseRef::Latest {
        ed.mark_latest_base();
    }
    ed.origin = Origin::Slot;
    Some(ed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Style;
    use egui::{Color32, pos2};

    #[test]
    fn quitting_waits_for_a_running_write() {
        let writes = Writes::new();
        assert!(writes.wait(Duration::ZERO));
        let running = writes.start();
        assert!(!writes.wait(Duration::from_millis(10)));
        std::thread::scope(|s| {
            s.spawn(move || {
                std::thread::sleep(Duration::from_millis(20));
                drop(running);
            });
            assert!(writes.wait(Duration::from_secs(5)));
        });
    }

    #[test]
    fn a_newer_capture_outdates_an_edit_until_it_is_edited_again() {
        let mut ed = Editor::new(image::RgbaImage::new(20, 20), "Screenshot".into(), 1.0);
        ed.mark_latest_base();
        assert!(!ed.is_outdated());
        ed.outdate();
        assert!(ed.is_outdated() && !ed.base_is_latest());
        ed.version += 1;
        assert!(!ed.is_outdated());
    }

    /// The app's editor and slot, by the name of the picture, with the real decisions.
    #[derive(Default)]
    struct Model {
        ed: Option<Editor>,
        slot: Option<String>,
    }

    fn editor(name: &str, origin: Origin) -> Editor {
        let mut ed = Editor::new(image::RgbaImage::new(20, 20), name.into(), 1.0);
        ed.origin = origin;
        ed
    }

    impl Model {
        /// `keep_edit`.
        fn close(&mut self) -> bool {
            let Some(ed) = self.ed.take() else {
                return false;
            };
            let keep = ed.goes_into_slot(self.slot.is_some());
            if keep {
                self.slot = Some(ed.name);
            }
            keep
        }

        /// `set_editor`.
        fn open(&mut self, mut ed: Editor) {
            if self.close() && ed.origin == Origin::Slot {
                ed.origin = Origin::Traded;
            }
            self.ed = Some(ed);
        }

        fn edit(&mut self) {
            let ed = self.ed.as_mut().unwrap();
            ed.crop = Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                egui::vec2(10.0, 10.0),
            ));
            ed.apply_crop();
            assert!(ed.can_undo());
        }

        /// A new capture: `forget`, and the open editor is outdated.
        fn capture(&mut self) {
            self.slot = None;
            if let Some(ed) = &mut self.ed {
                ed.outdate();
            }
        }

        /// "Open Latest Image"; returns the name of the picture shown.
        fn latest(&mut self, capture: &str) -> String {
            match latest_source(self.ed.as_ref().map(|ed| ed.origin), self.slot.is_some()) {
                Source::Open => {}
                Source::Slot => {
                    let ed = editor(self.slot.as_deref().unwrap(), Origin::Slot);
                    self.open(ed);
                }
                Source::Capture => self.open(editor(capture, Origin::Latest)),
            }
            self.ed.as_ref().unwrap().name.clone()
        }
    }

    /// Picture "a" edited, then the file "b" opened.
    fn a_then_b() -> Model {
        let mut m = Model::default();
        m.open(editor("a", Origin::Other));
        m.edit();
        m.open(editor("b", Origin::Other));
        m
    }

    #[test]
    fn the_replaced_edit_comes_back() {
        let mut m = a_then_b();
        assert_eq!(m.latest("shot"), "a");
        // Nothing was done to "b", so the slot still holds "a".
        assert_eq!(m.latest("shot"), "a");
        m.close();
        assert_eq!(m.slot.as_deref(), Some("a"));
    }

    #[test]
    fn two_edits_swap_places_again_and_again() {
        let mut m = a_then_b();
        m.edit();
        assert_eq!(m.latest("shot"), "a");
        assert_eq!(m.latest("shot"), "b");
        assert_eq!(m.latest("shot"), "a");
        m.close();
        assert_eq!(m.slot.as_deref(), Some("a"));
    }

    #[test]
    fn a_picture_only_looked_at_does_not_take_the_slot() {
        let mut m = a_then_b();
        m.close();
        assert_eq!(m.slot.as_deref(), Some("a"));
        // With an empty slot it does.
        let mut m = Model::default();
        m.open(editor("b", Origin::Other));
        m.close();
        assert_eq!(m.slot.as_deref(), Some("b"));
    }

    #[test]
    fn a_fresh_capture_stays_as_the_latest_picture() {
        let mut m = a_then_b();
        m.capture();
        m.open(editor("shot", Origin::Latest));
        assert_eq!(m.latest("shot"), "shot");
        assert_eq!(m.slot, None);
    }

    #[test]
    fn without_a_saved_edit_the_capture_is_loaded() {
        let mut m = Model::default();
        m.open(editor("b", Origin::Other));
        assert_eq!(m.latest("shot"), "shot");
        assert_eq!(m.slot.as_deref(), Some("b"));
        assert_eq!(m.latest("shot"), "shot");
    }

    #[test]
    fn a_new_capture_drops_the_older_edit() {
        // The editor stays open ("Copy only"): it is not brought back.
        let mut m = Model::default();
        m.open(editor("a", Origin::Latest));
        m.edit();
        m.capture();
        assert_eq!(m.latest("shot"), "shot");
        assert_eq!(m.slot, None);
        // The new capture opens in place of the old editor.
        let mut m = a_then_b();
        m.edit();
        m.capture();
        m.open(editor("shot", Origin::Latest));
        m.close();
        assert_eq!(m.slot.as_deref(), Some("shot"));
    }

    #[test]
    fn edit_file_round_trips_every_shape() {
        let st = Style {
            color: Color32::from_rgba_unmultiplied(235, 51, 36, 200),
            width: 4.5,
        };
        let shapes = vec![
            Shape::Arrow {
                a: pos2(1.0, 2.0),
                b: pos2(3.5, 4.0),
                style: st,
            },
            Shape::Line {
                a: pos2(1.0, 2.0),
                b: pos2(3.5, 4.0),
                style: st,
            },
            Shape::Rect {
                a: pos2(1.0, 2.0),
                b: pos2(3.5, 4.0),
                style: st,
            },
            Shape::Ellipse {
                a: pos2(1.0, 2.0),
                b: pos2(3.5, 4.0),
                style: st,
            },
            Shape::Pen {
                pts: vec![pos2(0.0, 0.0), pos2(5.0, 6.0)],
                style: st,
            },
            Shape::Text {
                pos: pos2(7.0, 8.0),
                text: "Hi \"there\"\nä€".into(),
                style: st,
            },
            Shape::Callout {
                tip: pos2(1.0, 1.0),
                pos: pos2(9.0, 9.0),
                text: "Look".into(),
                style: st,
            },
            Shape::Blur {
                a: pos2(0.0, 0.0),
                b: pos2(10.0, 10.0),
            },
            Shape::Step {
                pos: pos2(2.0, 3.0),
                n: 12,
                style: st,
            },
            Shape::Highlight {
                pts: vec![pos2(0.0, 1.0), pos2(2.0, 1.0)],
                style: st,
            },
        ];
        let file = EditFile {
            version: FORMAT_VERSION,
            name: "Screenshot".into(),
            saved: Some(PathBuf::from("pic.png")),
            saved_name: "Screenshot".into(),
            ppp: 2.0,
            dpi: Some([144.0; 2]),
            base: BaseRef::Own,
            shapes,
        };
        let json = serde_json::to_string(&file).unwrap();
        let back: EditFile = serde_json::from_str(&json).unwrap();
        assert_eq!(back, file);
    }
}
