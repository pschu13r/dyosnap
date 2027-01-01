//! macOS: the scale a picture says it was taken at, from the resolution in its file (PNG
//! `pHYs`, JPEG JFIF or EXIF): 144 dpi is a Retina picture, 72 dpi a normal one. The
//! pictures DyoSnap writes carry that resolution again (JPEG: see `files::encode_image`).

use std::io::Read;
use std::path::Path;

/// The resolution stands before the pixels; this much of a file is enough to find it.
const HEAD: u64 = 1 << 20;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The scale of the picture in the file, if it says one that makes sense.
pub(super) fn file_scale(p: &Path) -> Option<f32> {
    data_scale(&head(p)?)
}

/// The resolution of the picture in the file as it is, in dots per inch across and down.
pub(super) fn file_dpi(p: &Path) -> Option<[f32; 2]> {
    data_dpi(&head(p)?)
}

/// The resolution of a picture taken at `scale` pixels per point.
pub(super) fn scale_dpi(scale: f32) -> [f32; 2] {
    [scale * 72.0; 2]
}

/// Puts the resolution into a PNG that has none, as a `pHYs` chunk in pixels per metre.
/// Anything else stays as it is.
pub(super) fn add_png_dpi(png: &mut Vec<u8>, dpi: [f32; 2]) {
    // Behind the signature and IHDR, which is always the first chunk.
    const AT: usize = 33;
    if !png.starts_with(PNG_SIGNATURE)
        || png.get(12..16) != Some(b"IHDR")
        || png.len() < AT
        || has_phys(png)
    {
        return;
    }
    let mut chunk = [0; 21];
    chunk[..4].copy_from_slice(&9_u32.to_be_bytes());
    chunk[4..8].copy_from_slice(b"pHYs");
    for (at, v) in [(8, dpi[0]), (12, dpi[1])] {
        chunk[at..at + 4].copy_from_slice(&((v / 0.0254).round().max(1.0) as u32).to_be_bytes());
    }
    // Unit: metre.
    chunk[16] = 1;
    let crc = crc32(&chunk[4..17]);
    chunk[17..].copy_from_slice(&crc.to_be_bytes());
    png.splice(AT..AT, chunk);
}

/// `add_png_dpi` for a file. The pixels are not encoded again.
pub(super) fn add_file_dpi(p: &Path, dpi: [f32; 2]) {
    let Ok(mut data) = std::fs::read(p) else {
        return;
    };
    let len = data.len();
    add_png_dpi(&mut data, dpi);
    if data.len() != len
        && let Err(e) = std::fs::write(p, data)
    {
        log::warn!(target: "dyosnap", "could not write the resolution: {e}");
    }
}

fn has_phys(png: &[u8]) -> bool {
    let mut at = PNG_SIGNATURE.len();
    while let (Some(len), Some(kind)) = (u32_at(png, at, false), png.get(at + 4..at + 8)) {
        match kind {
            b"pHYs" => return true,
            b"IDAT" => break,
            // Length, name, data and checksum.
            _ => at = at.saturating_add(len as usize).saturating_add(12),
        }
    }
    false
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 * (crc & 1));
        }
    }
    !crc
}

fn head(p: &Path) -> Option<Vec<u8>> {
    let mut head = Vec::new();
    std::fs::File::open(p)
        .ok()?
        .take(HEAD)
        .read_to_end(&mut head)
        .ok()?;
    Some(head)
}

/// Like `file_scale`, for the (first bytes of the) file.
pub(super) fn data_scale(data: &[u8]) -> Option<f32> {
    let [x, y] = data_dpi(data)?;
    // Resolutions are stored rounded (144 dpi is 5669 pixels per metre).
    ((x - y).abs() < 0.5 && (71.5..=288.5).contains(&x))
        .then(|| ((x / 72.0 * 100.0).round() / 100.0).max(1.0))
}

fn data_dpi(data: &[u8]) -> Option<[f32; 2]> {
    let (x, y) = if let Some(chunks) = data.strip_prefix(PNG_SIGNATURE) {
        png_dpi(chunks)?
    } else {
        jpeg_dpi(data.strip_prefix(&[0xff, 0xd8])?)?
    };
    (x > 0.0 && y > 0.0).then_some([x, y])
}

fn u16_at(d: &[u8], at: usize, little: bool) -> Option<u16> {
    let b = d.get(at..at.checked_add(2)?)?.try_into().ok()?;
    Some(if little {
        u16::from_le_bytes(b)
    } else {
        u16::from_be_bytes(b)
    })
}

fn u32_at(d: &[u8], at: usize, little: bool) -> Option<u32> {
    let b = d.get(at..at.checked_add(4)?)?.try_into().ok()?;
    Some(if little {
        u32::from_le_bytes(b)
    } else {
        u32::from_be_bytes(b)
    })
}

fn png_dpi(mut d: &[u8]) -> Option<(f32, f32)> {
    loop {
        let len = u32_at(d, 0, false)? as usize;
        match d.get(4..8)? {
            b"pHYs" => {
                // Unit 1: pixels per metre. Anything else only gives the shape of a pixel.
                if len != 9 || *d.get(16)? != 1 {
                    return None;
                }
                let dpi = |at| Some(u32_at(d, at, false)? as f32 * 0.0254);
                return Some((dpi(8)?, dpi(12)?));
            }
            b"IDAT" | b"IEND" => return None,
            // Length, type, data, checksum.
            _ => d = d.get(len.checked_add(12)?..)?,
        }
    }
}

fn jpeg_dpi(mut d: &[u8]) -> Option<(f32, f32)> {
    loop {
        let (&[0xff, marker], len) = (d.get(..2)?, usize::from(u16_at(d, 2, false)?)) else {
            return None;
        };
        // The pixels start: nothing more to find.
        if marker == 0xda {
            return None;
        }
        // The length counts itself.
        let body = d.get(4..len.checked_add(2)?)?;
        let found = match marker {
            0xe0 => body.strip_prefix(b"JFIF\0").and_then(jfif_dpi),
            0xe1 => body.strip_prefix(b"Exif\0\0").and_then(exif_dpi),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
        d = d.get(len + 2..)?;
    }
}

fn jfif_dpi(d: &[u8]) -> Option<(f32, f32)> {
    // Version, unit, x, y. Unit 0 only gives the shape of a pixel.
    let per_inch = match d.get(2)? {
        1 => 1.0,
        2 => 2.54,
        _ => return None,
    };
    let dpi = |at| Some(f32::from(u16_at(d, at, false)?) * per_inch);
    Some((dpi(3)?, dpi(5)?))
}

/// The resolution tags of the first directory of the TIFF structure inside EXIF.
fn exif_dpi(d: &[u8]) -> Option<(f32, f32)> {
    let le = match d.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let start = u32_at(d, 4, le)? as usize;
    let (mut x, mut y, mut per_inch) = (None, None, 1.0);
    for i in 0..usize::from(u16_at(d, start, le)?) {
        let entry = start.checked_add(2 + i * 12)?;
        let rational = || {
            let at = u32_at(d, entry + 8, le)? as usize;
            let below = u32_at(d, at.checked_add(4)?, le)?;
            (below > 0)
                .then(|| u32_at(d, at, le).map(|above| above as f32 / below as f32))
                .flatten()
        };
        match u16_at(d, entry, le)? {
            0x011a => x = rational(),
            0x011b => y = rational(),
            // Unit: 2 inch (also if there is none), 3 centimetre.
            0x0128 => match u16_at(d, entry + 8, le)? {
                2 => {}
                3 => per_inch = 2.54,
                _ => return None,
            },
            _ => {}
        }
    }
    Some((x? * per_inch, y? * per_inch))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut c = (data.len() as u32).to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(data);
        // The checksum, which is not read here.
        let mut crc = !0u32;
        for &b in kind.iter().chain(data) {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 * (crc & 1));
            }
        }
        c.extend_from_slice(&(!crc).to_be_bytes());
        c
    }

    /// A real PNG of the given size with `x` by `y` pixels per metre.
    pub(crate) fn png(size: [u32; 2], x: u32, y: u32) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(size[0], size[1])
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        let mut out = out.into_inner();
        let mut data = x.to_be_bytes().to_vec();
        data.extend_from_slice(&y.to_be_bytes());
        data.push(1);
        // Behind the signature and IHDR.
        out.splice(33..33, chunk(b"pHYs", &data));
        out
    }

    fn jfif(unit: u8, x: u16, y: u16) -> Vec<u8> {
        let mut d = vec![0xff, 0xd8, 0xff, 0xe0, 0, 16];
        d.extend_from_slice(b"JFIF\0\x01\x01");
        d.push(unit);
        d.extend_from_slice(&x.to_be_bytes());
        d.extend_from_slice(&y.to_be_bytes());
        d.extend_from_slice(&[0, 0]);
        d
    }

    fn exif(dpi: u32) -> Vec<u8> {
        let mut t = b"MM\0\x2a\0\0\0\x08\0\x03".to_vec();
        for (tag, kind, value) in [
            (0x011a_u16, 5_u16, 50_u32),
            (0x011b, 5, 50),
            (0x0128, 3, 2 << 16),
        ] {
            t.extend_from_slice(&tag.to_be_bytes());
            t.extend_from_slice(&kind.to_be_bytes());
            t.extend_from_slice(&1_u32.to_be_bytes());
            t.extend_from_slice(&value.to_be_bytes());
        }
        t.extend_from_slice(&[0; 4]);
        t.extend_from_slice(&dpi.to_be_bytes());
        t.extend_from_slice(&1_u32.to_be_bytes());
        let mut d = vec![0xff, 0xd8, 0xff, 0xe1];
        d.extend_from_slice(&((t.len() + 8) as u16).to_be_bytes());
        d.extend_from_slice(b"Exif\0\0");
        d.extend(t);
        d
    }

    #[test]
    fn the_resolution_gives_the_scale() {
        assert_eq!(data_scale(&png([2, 2], 2835, 2835)), Some(1.0));
        assert_eq!(data_scale(&png([2, 2], 5669, 5669)), Some(2.0));
        assert_eq!(data_scale(&jfif(1, 72, 72)), Some(1.0));
        assert_eq!(data_scale(&jfif(1, 144, 144)), Some(2.0));
        assert_eq!(data_scale(&jfif(2, 57, 57)), Some(2.01));
        assert_eq!(data_scale(&exif(144)), Some(2.0));
    }

    #[test]
    fn missing_unequal_and_implausible_resolutions_give_none() {
        let mut plain = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(2, 2)
            .write_to(&mut plain, image::ImageFormat::Png)
            .unwrap();
        assert_eq!(data_scale(plain.get_ref()), None);
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(2, 2)
            .write_to(&mut jpeg, image::ImageFormat::Jpeg)
            .unwrap();
        assert_eq!(data_scale(jpeg.get_ref()), None);
        assert_eq!(data_scale(&png([2, 2], 5669, 2835)), None);
        assert_eq!(data_scale(&png([2, 2], 1000, 1000)), None);
        assert_eq!(data_scale(&png([2, 2], 100_000, 100_000)), None);
        assert_eq!(data_scale(&jfif(0, 144, 144)), None);
        assert_eq!(data_scale(&jfif(1, 0, 0)), None);
    }

    #[test]
    fn broken_files_give_none() {
        for whole in [png([2, 2], 5669, 5669), jfif(1, 144, 144), exif(144)] {
            for end in 0..whole.len() {
                // Cut short anywhere: the right answer or none, never a panic.
                assert!(
                    matches!(data_scale(&whole[..end]), None | Some(2.0)),
                    "{end}"
                );
            }
            for at in 0..whole.len() {
                let mut bad = whole.clone();
                bad[at] = 0xff;
                data_scale(&bad);
            }
        }
        assert_eq!(data_scale(b"\x89PNG\r\n\x1a\n\xff\xff\xff\xffabcd"), None);
        assert_eq!(data_scale(&[0xff, 0xd8, 0xff, 0xe0, 0, 0]), None);
    }

    fn gradient() -> image::RgbaImage {
        image::RgbaImage::from_fn(40, 20, |x, y| {
            image::Rgba([(x * 6) as u8, (y * 12) as u8, 90, 255])
        })
    }

    fn written(dir: &Path, name: &str, dpi: Option<[f32; 2]>) -> std::path::PathBuf {
        let p = dir.join(name);
        std::fs::write(
            &p,
            crate::app::files::encode_image(
                &gradient(),
                p.extension().and_then(|e| e.to_str()).unwrap(),
                90,
                dpi,
            )
            .unwrap(),
        )
        .unwrap();
        p
    }

    fn test_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("dyosnap-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn written_pictures_carry_their_resolution_and_the_same_pixels() {
        let dir = test_dir("writescale");
        for ext in ["png", "jpg"] {
            let bare = image::open(written(&dir, &format!("bare.{ext}"), None))
                .unwrap()
                .to_rgba8();
            // Scale 1 and 2 (also a shrunk Retina capture, which has scale 1), and 96 dpi.
            for (dpi, scale) in [
                (scale_dpi(1.0), 1.0),
                (scale_dpi(2.0), 2.0),
                ([96.0; 2], 1.33),
            ] {
                let p = written(&dir, &format!("{scale}.{ext}"), Some(dpi));
                assert_eq!(file_scale(&p), Some(scale), "{ext}");
                let back = file_dpi(&p).unwrap();
                assert!(
                    (back[0] - dpi[0]).abs() < 0.1 && back[0] == back[1],
                    "{ext} {back:?}"
                );
                assert_eq!(image::open(&p).unwrap().to_rgba8(), bare, "{ext}");
                // Opened and saved again: the same resolution.
                assert_eq!(
                    file_dpi(&written(&dir, &format!("again.{ext}"), Some(back))),
                    Some(back),
                    "{ext}"
                );
            }
        }
        assert_eq!(file_dpi(&written(&dir, "none.png", None)), None);
        assert_eq!(file_scale(&written(&dir, "none.jpg", None)), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_resolution_is_added_only_where_there_is_none() {
        let dir = test_dir("addscale");
        let p = written(&dir, "bare.png", None);
        add_file_dpi(&p, scale_dpi(2.0));
        assert_eq!(
            std::fs::read(&p).unwrap(),
            std::fs::read(written(&dir, "with.png", Some(scale_dpi(2.0)))).unwrap()
        );
        assert!(image::open(&p).is_ok());
        add_file_dpi(&p, scale_dpi(1.0));
        assert_eq!(file_scale(&p), Some(2.0));
        let mut jpeg = vec![0xff, 0xd8, 0xff];
        add_png_dpi(&mut jpeg, scale_dpi(2.0));
        assert_eq!(jpeg, [0xff, 0xd8, 0xff]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Autosave copies a PNG as it is, so what `screencapture` wrote into it stays.
    #[test]
    fn a_saved_retina_capture_keeps_its_size_when_reopened() {
        let dir = std::env::temp_dir().join(format!("dyosnap-scaletest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let taken = png([400, 200], 5669, 5669);
        let saved = crate::app::files::write_new(&dir, "Snap", "png", &taken).unwrap();
        let ppp = file_scale(&saved).unwrap();
        assert_eq!(
            crate::editor::natural_size([400, 200], ppp),
            crate::editor::natural_size([400, 200], 2.0)
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
