//! An application's icon: the best of those its manifest and its page offer
//! that loads, made 256 px square, kept as PNG (and ICO for Windows,
//! ICNS for macOS).

use std::io::Cursor;
use std::path::Path;

use domain::{APP_ICON_SIDE, IconCandidate};
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, RgbaImage};

use crate::extensions::Download;
use crate::files;

/// The side of the icon kept.
pub const SIDE: u32 = APP_ICON_SIDE;

/// The first of `icons` that downloads and decodes, made [`SIDE`] square.
pub fn fetch_first(icons: &[IconCandidate], download: &Download) -> Option<RgbaImage> {
    icons.iter().filter(|i| !i.svg).find_map(|i| {
        let bytes = download(i.url.as_str())
            .map_err(|e| log::info!("icon {}: {e}", i.url))
            .ok()?;
        decode(&bytes)
    })
}

/// `bytes` (PNG, ICO, JPEG, WebP, GIF) as a [`SIDE`] square, the picture
/// centered on transparent when it is not square.
pub fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    let image = image::load_from_memory(bytes).ok()?;
    (image.width() > 0 && image.height() > 0).then(|| square(&image))
}

fn square(image: &DynamicImage) -> RgbaImage {
    let fitted = image.resize(SIDE, SIDE, FilterType::Lanczos3).to_rgba8();
    if fitted.width() == SIDE && fitted.height() == SIDE {
        return fitted;
    }
    let mut out = RgbaImage::new(SIDE, SIDE);
    let x = i64::from((SIDE - fitted.width()) / 2);
    let y = i64::from((SIDE - fitted.height()) / 2);
    image::imageops::overlay(&mut out, &fitted, x, y);
    out
}

fn encode(image: &RgbaImage, format: ImageFormat) -> Result<Vec<u8>, String> {
    let mut bytes = Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, format)
        .map_err(|e| e.to_string())?;
    Ok(bytes.into_inner())
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        files::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn write_png(image: &RgbaImage, path: &Path) -> Result<(), String> {
    write(path, &encode(image, ImageFormat::Png)?)
}

/// An ICO (Windows' shortcuts) with the icon at 256, 48, 32 and 16 px.
pub fn write_ico(image: &RgbaImage, path: &Path) -> Result<(), String> {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    let frames = [256u32, 48, 32, 16]
        .iter()
        .map(|&side| {
            let resized = image::imageops::resize(image, side, side, FilterType::Lanczos3);
            IcoFrame::as_png(
                resized.as_raw(),
                side,
                side,
                image::ExtendedColorType::Rgba8,
            )
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    IcoEncoder::new(&mut bytes)
        .encode_images(&frames)
        .map_err(|e| e.to_string())?;
    write(path, &bytes)
}

/// An ICNS (macOS' applications) holding the icon as PNG at 256 and 128 px.
pub fn icns(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    for (kind, side) in [(*b"ic08", 256u32), (*b"ic07", 128)] {
        let resized = image::imageops::resize(image, side, side, FilterType::Lanczos3);
        let png = encode(&resized, ImageFormat::Png)?;
        body.extend_from_slice(&kind);
        body.extend_from_slice(
            &u32::try_from(png.len() + 8)
                .map_err(|e| e.to_string())?
                .to_be_bytes(),
        );
        body.extend_from_slice(&png);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(
        &u32::try_from(body.len() + 8)
            .map_err(|e| e.to_string())?
            .to_be_bytes(),
    );
    out.extend_from_slice(&body);
    Ok(out)
}
