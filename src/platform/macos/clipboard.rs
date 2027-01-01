//! The clipboard, through NSPasteboard. Paths and data go to the pasteboard as plain
//! values: nothing is ever turned into script text.

use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard, NSPasteboardItem, NSPasteboardTypePNG,
    NSPasteboardTypeString, NSPasteboardTypeTIFF,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString, NSURL};
use std::path::Path;

/// Goes up whenever anyone puts something on the clipboard.
pub fn clipboard_change_count() -> i64 {
    objc2::rc::autoreleasepool(|_| NSPasteboard::generalPasteboard().changeCount() as i64)
}

/// Copies plain text to the clipboard.
pub fn copy_text(text: &str) {
    objc2::rc::autoreleasepool(|_| {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        // SAFETY: An NSString constant of AppKit, set when the framework is loaded and never
        // changed.
        pb.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
    });
}

/// Writes the picture on the clipboard to a PNG file. Returns false if there is none.
/// Accepts PNG or TIFF on the clipboard (TIFF is converted to PNG).
pub fn clipboard_png_to_file(dest: &Path) -> bool {
    objc2::rc::autoreleasepool(|_| read_png(&NSPasteboard::generalPasteboard(), dest))
}

/// Puts an image (PNG, or converted to TIFF) and/or a file path on the clipboard together.
pub fn set_clipboard(png: Option<&Path>, tiff: bool, path: Option<&Path>) -> bool {
    objc2::rc::autoreleasepool(|_| write_items(&NSPasteboard::generalPasteboard(), png, tiff, path))
}

/// Puts a file reference on the clipboard (paste in Finder copies the file).
pub fn copy_file_ref(p: &Path) -> bool {
    objc2::rc::autoreleasepool(|_| write_file_ref(&NSPasteboard::generalPasteboard(), p))
}

// The pasteboard is passed in so tests can use a private one instead of the person's clipboard.

fn read_png(pb: &NSPasteboard, dest: &Path) -> bool {
    // SAFETY: An NSString constant of AppKit, set when the framework is loaded and never changed.
    let png = match pb.dataForType(unsafe { NSPasteboardTypePNG }) {
        Some(d) => Some(d.to_vec()),
        None => pb
            // SAFETY: An NSString constant of AppKit, set when the framework is loaded and never
            // changed.
            .dataForType(unsafe { NSPasteboardTypeTIFF })
            .and_then(|d| NSBitmapImageRep::imageRepWithData(&d))
            // SAFETY: The properties dictionary is empty, so it holds no value of a wrong type.
            .and_then(|rep| unsafe {
                rep.representationUsingType_properties(
                    NSBitmapImageFileType::PNG,
                    &NSDictionary::new(),
                )
            })
            .map(|d| d.to_vec()),
    };
    match png {
        Some(bytes) if !bytes.is_empty() => std::fs::write(dest, bytes).is_ok(),
        _ => false,
    }
}

fn write_items(pb: &NSPasteboard, png: Option<&Path>, tiff: bool, path: Option<&Path>) -> bool {
    let item = NSPasteboardItem::new();
    let mut any = false;
    if let Some(png) = png
        && let Ok(bytes) = std::fs::read(png)
    {
        let data = NSData::from_vec(bytes);
        if tiff {
            if let Some(t) =
                NSBitmapImageRep::imageRepWithData(&data).and_then(|rep| rep.TIFFRepresentation())
            {
                // SAFETY: An NSString constant of AppKit, set when the framework is loaded and
                // never changed.
                any |= item.setData_forType(&t, unsafe { NSPasteboardTypeTIFF });
            }
        } else {
            // SAFETY: An NSString constant of AppKit, set when the framework is loaded and never
            // changed.
            any |= item.setData_forType(&data, unsafe { NSPasteboardTypePNG });
        }
    }
    if let Some(p) = path {
        let s = NSString::from_str(&p.display().to_string());
        // SAFETY: An NSString constant of AppKit, set when the framework is loaded and never
        // changed.
        any |= item.setString_forType(&s, unsafe { NSPasteboardTypeString });
    }
    if !any {
        return false;
    }
    pb.clearContents();
    pb.writeObjects(&NSArray::from_retained_slice(&[
        ProtocolObject::from_retained(item),
    ]))
}

fn write_file_ref(pb: &NSPasteboard, p: &Path) -> bool {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&p.display().to_string()));
    pb.clearContents();
    pb.writeObjects(&NSArray::from_retained_slice(&[
        ProtocolObject::from_retained(url),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_app_kit::NSPasteboardTypeFileURL;

    /// Frees the private pasteboard (not bound by objc2-app-kit, so sent directly).
    fn release(pb: &NSPasteboard) {
        // SAFETY: `releaseGlobally` takes no arguments and returns nothing; every caller passes a
        // pasteboard made with a unique name.
        let _: () = unsafe { objc2::msg_send![pb, releaseGlobally] };
    }

    use std::path::PathBuf;

    fn tmp_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("dyosnap-cliptest-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn small_png(dir: &Path) -> PathBuf {
        let p = dir.join("in.png");
        image::RgbaImage::from_pixel(3, 2, image::Rgba([10, 200, 30, 255]))
            .save(&p)
            .unwrap();
        p
    }

    #[test]
    fn png_and_path_round_trip() {
        let dir = tmp_dir();
        let png = small_png(&dir);
        let pb = NSPasteboard::pasteboardWithUniqueName();
        let path = Path::new("/Users/x/Snap \"quoted\" \\ back.png");
        assert!(write_items(&pb, Some(&png), false, Some(path)));
        // SAFETY: An NSString constant of AppKit, set when the framework is loaded and never
        // changed.
        let s = pb.stringForType(unsafe { NSPasteboardTypeString }).unwrap();
        assert_eq!(s.to_string(), path.display().to_string());
        let out = dir.join("out.png");
        assert!(read_png(&pb, &out));
        let img = image::open(&out).unwrap().to_rgba8();
        assert_eq!((img.width(), img.height()), (3, 2));
        assert_eq!(img.get_pixel(1, 1).0, [10, 200, 30, 255]);
        release(&pb);
    }

    #[test]
    fn tiff_is_read_back_as_png() {
        let dir = tmp_dir();
        let png = small_png(&dir);
        let pb = NSPasteboard::pasteboardWithUniqueName();
        assert!(write_items(&pb, Some(&png), true, None));
        // SAFETY: An NSString constant of AppKit, set when the framework is loaded and never
        // changed.
        assert!(pb.dataForType(unsafe { NSPasteboardTypePNG }).is_none());
        // SAFETY: An NSString constant of AppKit, set when the framework is loaded and never
        // changed.
        assert!(pb.dataForType(unsafe { NSPasteboardTypeTIFF }).is_some());
        let out = dir.join("out-tiff.png");
        assert!(read_png(&pb, &out));
        assert_eq!(image::open(&out).unwrap().width(), 3);
        release(&pb);
    }

    /// A file name built to break out of an AppleScript string must end up on the
    /// clipboard unchanged, and nothing in it may run.
    #[test]
    fn hostile_file_name_is_just_data() {
        let dir = tmp_dir();
        let marker = dir.join("PWNED");
        let _ = std::fs::remove_file(&marker);
        let cmd = format!("touch {}", marker.display());
        let ids: Vec<String> = cmd.chars().map(|c| (c as u32).to_string()).collect();
        let name = format!(
            "a\\\"&(do shell script (character id {{{}}})))--.mov",
            ids.join(",")
        );
        let p = PathBuf::from("/Users/x/Movies").join(&name);
        let pb = NSPasteboard::pasteboardWithUniqueName();
        assert!(write_file_ref(&pb, &p));
        // SAFETY: An NSString constant of AppKit, set when the framework is loaded and never
        // changed.
        let url = pb
            .stringForType(unsafe { NSPasteboardTypeFileURL })
            .unwrap()
            .to_string();
        let back = NSURL::URLWithString(&NSString::from_str(&url))
            .and_then(|u| u.path())
            .unwrap();
        assert_eq!(back.to_string(), p.display().to_string());
        assert!(!marker.exists());
        release(&pb);
    }

    /// The resolution reaches the file that is read for the picture's scale, as PNG and
    /// as TIFF.
    #[test]
    fn the_resolution_survives_the_pasteboard() {
        let dir = tmp_dir();
        let png = dir.join("retina.png");
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(4, 2)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let mut bytes = bytes.into_inner();
        // A `pHYs` chunk of 144 dpi, with its checksum, behind IHDR.
        bytes.splice(33..33, *b"\0\0\0\x09pHYs\0\0\x16\x25\0\0\x16\x25\x01CHECK");
        let end = 33 + 17;
        let crc = crc(&bytes[37..end]);
        bytes.splice(end..end + 5, crc.to_be_bytes());
        std::fs::write(&png, &bytes).unwrap();
        for tiff in [false, true] {
            let pb = NSPasteboard::pasteboardWithUniqueName();
            assert!(write_items(&pb, Some(&png), tiff, None));
            let out = dir.join(format!("retina-out-{tiff}.png"));
            assert!(read_png(&pb, &out));
            let back = std::fs::read(&out).unwrap();
            let at = back
                .windows(4)
                .position(|w| w == b"pHYs")
                .expect("no resolution");
            assert_eq!(
                back[at + 4..at + 13],
                [0, 0, 0x16, 0x25, 0, 0, 0x16, 0x25, 1],
                "tiff {tiff}"
            );
            release(&pb);
        }
    }

    fn crc(data: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 * (crc & 1));
            }
        }
        !crc
    }
}

/// The text on the clipboard, if there is any.
fn clipboard_text() -> Option<String> {
    objc2::rc::autoreleasepool(|_| {
        // SAFETY: An NSString constant of AppKit, set when the framework is loaded and never
        // changed.
        let ty = unsafe { NSPasteboardTypeString };
        NSPasteboard::generalPasteboard()
            .stringForType(ty)
            .map(|s| s.to_string())
    })
}

/// What egui-winit pastes: a mark that `TextClipboard` swaps for the real text.
const PASTE_MARK: &str = "\0dyosnap-paste";

/// Makes copy, cut and paste in text fields use NSPasteboard, in every window. eframe is
/// built without its clipboard (it would bring arboard and an image decoder for TIFF):
/// what is left in egui-winit is a string inside the app, pasted on Cmd+V, and nothing
/// at all happens while that is empty. So it always holds the mark.
pub struct TextClipboard;

impl eframe::egui::Plugin for TextClipboard {
    fn debug_name(&self) -> &'static str {
        "text clipboard"
    }

    fn input_hook(&mut self, _ctx: &eframe::egui::Context, input: &mut eframe::egui::RawInput) {
        input.events.retain_mut(|e| match e {
            eframe::egui::Event::Paste(text) if text == PASTE_MARK => {
                *text = clipboard_text().unwrap_or_default().replace("\r\n", "\n");
                !text.is_empty()
            }
            _ => true,
        });
    }

    fn output_hook(&mut self, _ctx: &eframe::egui::Context, output: &mut eframe::egui::FullOutput) {
        use eframe::egui::OutputCommand;
        let commands = &mut output.platform_output.commands;
        for command in commands.iter() {
            if let OutputCommand::CopyText(text) = command {
                copy_text(text);
            }
        }
        // Last, so it is what stays in egui-winit.
        commands.push(OutputCommand::CopyText(PASTE_MARK.into()));
    }
}

#[cfg(test)]
mod text_tests {
    use super::*;
    use eframe::egui;

    /// Runs one frame with the events and returns the events egui saw.
    fn frame(ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<egui::Event> {
        let mut seen = Vec::new();
        let raw = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| seen = ui.input(|i| i.events.clone()));
        out.textures_delta.clear();
        // What the plugin leaves for egui-winit to keep.
        assert!(matches!(
            out.platform_output.commands.last(),
            Some(egui::OutputCommand::CopyText(t)) if t == PASTE_MARK
        ));
        seen
    }

    /// Uses the real pasteboard (and puts its text back), so it runs on request only:
    /// `cargo test text_clipboard -- --ignored`.
    #[test]
    #[ignore]
    fn text_clipboard_round_trip() {
        let before = clipboard_text();
        let ctx = egui::Context::default();
        ctx.add_plugin(TextClipboard);
        copy_text("one\r\ntwo");
        let seen = frame(&ctx, vec![egui::Event::Paste(PASTE_MARK.into())]);
        assert!(
            seen.iter()
                .any(|e| matches!(e, egui::Event::Paste(t) if t == "one\ntwo"))
        );
        // Copy from a text field goes to the pasteboard.
        let copy = egui::OutputCommand::CopyText("from egui".into());
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.ctx().output_mut(|o| o.commands.push(copy.clone()))
        });
        out.textures_delta.clear();
        assert_eq!(clipboard_text().as_deref(), Some("from egui"));
        if let Some(t) = before {
            copy_text(&t);
        }
    }
}
