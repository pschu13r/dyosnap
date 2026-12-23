//! The picture just edited. When its editor closes, the picture and its shapes are written
//! next to `latest-capture.png`, so "Open Latest Image" can bring it back with every shape
//! still editable. A new capture makes it obsolete (see `forget`).

use super::*;
use crate::doc::Shape;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

const FORMAT_VERSION: u32 = 1;

/// Goes up when the saved edit is dropped, so a write that is still running does not bring it back.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// One file operation at a time.
static FILES: Mutex<()> = Mutex::new(());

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
        base: if ed.base_is_latest() { BaseRef::Latest } else { BaseRef::Own },
        shapes: ed.doc.shapes.clone(),
    };
    let base = ed.doc.base.clone();
    let generation = GENERATION.load(Ordering::SeqCst);
    std::thread::spawn(move || {
        let _g = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if generation != GENERATION.load(Ordering::SeqCst) {
            return;
        }
        let (Some(json), Some(png)) = (json_path(), png_path()) else { return };
        if let Some(d) = json.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let mut file = file;
        if file.base == BaseRef::Latest && !latest_capture_path().is_some_and(|p| p.is_file()) {
            file.base = BaseRef::Own;
        }
        if file.base == BaseRef::Own {
            let tmp = png.with_extension("png.tmp");
            let ok = encode_image(&base, &png, 100, file.dpi).ok().is_some_and(|b| std::fs::write(&tmp, b).is_ok())
                && std::fs::rename(&tmp, &png).is_ok();
            if !ok {
                let _ = std::fs::remove_file(&tmp);
                return;
            }
        } else {
            let _ = std::fs::remove_file(&png);
        }
        let Ok(text) = serde_json::to_vec(&file) else { return };
        let tmp = json.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_err() || std::fs::rename(&tmp, &json).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    });
}

/// The saved edit as an editor, or `None` if there is none or it can't be read.
pub(super) fn load(native_ppp: f32) -> Option<Editor> {
    let _g = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let file: EditFile = serde_json::from_slice(&std::fs::read(json_path()?).ok()?).ok()?;
    if file.version != FORMAT_VERSION {
        return None;
    }
    let img = match file.base {
        BaseRef::Latest => image::open(latest_capture_path()?).ok()?,
        BaseRef::Own => image::open(png_path()?).ok()?,
    };
    let mut ed = Editor::new(img.to_rgba8(), file.name, if file.ppp.is_finite() { file.ppp } else { native_ppp });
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
    Some(ed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Style;
    use egui::{Color32, pos2};

    #[test]
    fn edit_file_round_trips_every_shape() {
        let st = Style { color: Color32::from_rgba_unmultiplied(235, 51, 36, 200), width: 4.5 };
        let shapes = vec![
            Shape::Arrow { a: pos2(1.0, 2.0), b: pos2(3.5, 4.0), style: st },
            Shape::Line { a: pos2(1.0, 2.0), b: pos2(3.5, 4.0), style: st },
            Shape::Rect { a: pos2(1.0, 2.0), b: pos2(3.5, 4.0), style: st },
            Shape::Ellipse { a: pos2(1.0, 2.0), b: pos2(3.5, 4.0), style: st },
            Shape::Pen { pts: vec![pos2(0.0, 0.0), pos2(5.0, 6.0)], style: st },
            Shape::Text { pos: pos2(7.0, 8.0), text: "Hi \"there\"\nä€".into(), style: st },
            Shape::Callout { tip: pos2(1.0, 1.0), pos: pos2(9.0, 9.0), text: "Look".into(), style: st },
            Shape::Blur { a: pos2(0.0, 0.0), b: pos2(10.0, 10.0) },
            Shape::Step { pos: pos2(2.0, 3.0), n: 12, style: st },
            Shape::Highlight { pts: vec![pos2(0.0, 1.0), pos2(2.0, 1.0)], style: st },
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
