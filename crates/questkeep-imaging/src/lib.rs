//! Game icons for the tray menu: every source (store icon, executable icon, cover) is turned into
//! one small square PNG so the menu build only has to decode a few hundred bytes per game.
//!
//! Icons are stored as `images/icons/<game id>.png`, always [`ICON_SIZE`] x [`ICON_SIZE`] RGBA.
//! 32 px stays sharp at 150-200 % display scaling, where menu icons are drawn at 16-20 logical px.
//!
//! Memory: every decode checks the image's size from its header against a budget before any
//! pixel is decoded (a 60 KB PNG can claim 8192 x 8192 pixels), and scaling reads the decoded
//! image through a view: at most one extra copy of the cropped region (premultiplied alpha) is
//! made, none for opaque images.

use std::io::Cursor;
use std::path::Path;

use image::imageops::{self, FilterType};
use image::{
    DynamicImage, GenericImageView, ImageBuffer, ImageDecoder, ImageFormat, ImageReader, Limits,
    Rgba, RgbaImage,
};

/// Edge length of a stored icon in pixels.
pub const ICON_SIZE: u32 = 32;
/// Sources smaller than this are not icons (usually broken or placeholder images).
const MIN_SOURCE_SIDE: u32 = 8;
/// Provider icons must be (almost) square; wide logos and box art are rejected. Allowed ratio of
/// the longer to the shorter side.
const MAX_ICON_ASPECT: f32 = 1.15;
/// Longest side any decoded image may have.
const MAX_DECODED_SIDE: u32 = 8192;
/// Decoded size budget (width x height x 4 bytes, RGBA) for covers and backgrounds: 64 MiB, e.g.
/// 4096 x 4096 or a 4K screenshot. Checked from the header before decoding.
pub const MAX_IMAGE_RGBA_BYTES: u64 = 64 * 1024 * 1024;
/// Decoded size budget for icon sources (store, site and application icons): 16 MiB, 2048 x 2048.
pub const MAX_ICON_RGBA_BYTES: u64 = 16 * 1024 * 1024;
/// Decoded size budget for stored icons (they are [`ICON_SIZE`] px; 256 x 256 leaves room).
const MAX_STORED_ICON_RGBA_BYTES: u64 = 256 * 256 * 4;
/// Stored icons are tiny; anything bigger is not ours.
const MAX_STORED_ICON_BYTES: u64 = 256 * 1024;

/// How a non-square source is reduced to a square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SquareFrom {
    /// A store or application icon: it must already be (nearly) square, so a wide logo is
    /// rejected instead of being cropped into nonsense. The excess is cut off centered.
    Icon,
    /// A portrait cover: the top square (the key art), not the middle (often just a title).
    CoverTop,
}

/// Decoded RGBA pixels (row-major, straight alpha).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconRgba {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A region of an image: x, y, width, height.
type Rect = (u32, u32, u32, u32);

/// Whether a `width` x `height` image fits `budget` bytes as RGBA.
fn within_budget(width: u32, height: u32, budget: u64) -> bool {
    u64::from(width) * u64::from(height) * 4 <= budget
}

/// Decodes `bytes` if they are one of `formats` and their decoded size (read from the header,
/// before decoding) fits `budget` bytes of RGBA. The decoder's own buffer is capped at twice the
/// budget (16-bit RGBA takes 8 bytes per pixel).
fn decode_within(bytes: &[u8], formats: &[ImageFormat], budget: u64) -> Option<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    if !formats.contains(&reader.format()?) {
        return None;
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODED_SIDE);
    limits.max_image_height = Some(MAX_DECODED_SIDE);
    limits.max_alloc = Some(budget.saturating_mul(2));
    reader.limits(limits);
    let decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || !within_budget(width, height, budget) {
        return None;
    }
    DynamicImage::from_decoder(decoder).ok()
}

/// Decodes PNG/JPEG/ICO bytes, makes the image square as `mode` says, scales it to
/// [`ICON_SIZE`] and returns the PNG bytes. `None` for invalid, unsupported, too small, too
/// large, wrongly shaped or fully transparent images.
pub fn icon_png_from_bytes(bytes: &[u8], mode: SquareFrom) -> Option<Vec<u8>> {
    let budget = match mode {
        SquareFrom::Icon => MAX_ICON_RGBA_BYTES,
        SquareFrom::CoverTop => MAX_IMAGE_RGBA_BYTES,
    };
    let formats = [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Ico];
    let decoded = decode_within(bytes, &formats, budget)?;
    let rect = icon_square(decoded.width(), decoded.height(), mode)?;
    encode_icon(&scale_decoded(&decoded, rect, ICON_SIZE, ICON_SIZE))
}

/// Like [`icon_png_from_bytes`] for pixels that are already decoded (executable icons).
pub fn icon_png_from_rgba(icon: &IconRgba, mode: SquareFrom) -> Option<Vec<u8>> {
    let image = rgba_view(icon)?;
    let rect = icon_square(icon.width, icon.height, mode)?;
    encode_icon(&scale_view(&image, rect, true, ICON_SIZE, ICON_SIZE))
}

/// Borrows decoded pixels as an image (no copy). `None` when the buffer has the wrong length.
fn rgba_view(icon: &IconRgba) -> Option<ImageBuffer<Rgba<u8>, &[u8]>> {
    if icon.width == 0 || icon.height == 0 {
        return None;
    }
    ImageBuffer::from_raw(icon.width, icon.height, icon.rgba.as_slice())
}

/// The square an icon is cut from, or `None` when the source is too small or (for
/// [`SquareFrom::Icon`]) not square enough.
fn icon_square(w: u32, h: u32, mode: SquareFrom) -> Option<Rect> {
    let (short, long) = (w.min(h), w.max(h));
    if short < MIN_SOURCE_SIDE {
        return None;
    }
    if mode == SquareFrom::Icon && long as f32 / short as f32 > MAX_ICON_ASPECT {
        return None;
    }
    let x = (w - short) / 2;
    let y = match mode {
        SquareFrom::Icon => (h - short) / 2,
        SquareFrom::CoverTop => 0,
    };
    Some((x, y, short, short))
}

/// PNG bytes of a finished icon; `None` when it is fully transparent.
fn encode_icon(small: &RgbaImage) -> Option<Vec<u8>> {
    if small.pixels().all(|p| p.0[3] == 0) {
        return None;
    }
    let mut out = Cursor::new(Vec::new());
    small.write_to(&mut out, ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Scales the `rect` region of a decoded image to `width` x `height` (see [`scale_view`]).
fn scale_decoded(source: &DynamicImage, rect: Rect, width: u32, height: u32) -> RgbaImage {
    match source.as_rgba8() {
        // The common case: read the pixels directly instead of converting each one.
        Some(rgba) => scale_view(rgba, rect, true, width, height),
        None => scale_view(source, rect, source.color().has_alpha(), width, height),
    }
}

/// Lanczos resize of the `rect` region of `source` that does not bleed the color of transparent
/// pixels into the edges: with `alpha`, the resampling runs on a premultiplied copy of the
/// region (the only copy made) and the result is converted back. Without `alpha` it reads the
/// source directly.
fn scale_view<I>(source: &I, rect: Rect, alpha: bool, width: u32, height: u32) -> RgbaImage
where
    I: GenericImageView<Pixel = Rgba<u8>>,
{
    let (x, y, w, h) = rect;
    if !alpha {
        let region = imageops::crop_imm(source, x, y, w, h);
        return imageops::resize(&*region, width, height, FilterType::Lanczos3);
    }
    let premultiplied = RgbaImage::from_fn(w, h, |px, py| {
        let mut p = source.get_pixel(x + px, y + py);
        let a = u32::from(p.0[3]);
        for c in &mut p.0[..3] {
            *c = ((u32::from(*c) * a + 127) / 255) as u8;
        }
        p
    });
    let mut out = imageops::resize(&premultiplied, width, height, FilterType::Lanczos3);
    for p in out.pixels_mut() {
        let a = u32::from(p.0[3]);
        if a == 0 {
            p.0 = [0, 0, 0, 0];
        } else if a < 255 {
            for c in &mut p.0[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    out
}

/// Reads a stored icon (a small PNG from the icon cache) for the tray menu. `None` when the file
/// is missing, too large or not a PNG.
pub fn load_icon_rgba(path: &Path) -> Option<IconRgba> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_STORED_ICON_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let rgba = decode_within(&bytes, &[ImageFormat::Png], MAX_STORED_ICON_RGBA_BYTES)?.into_rgba8();
    Some(IconRgba {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

/// Largest image file [`load_image_filled`] reads (covers are a few hundred KB).
const MAX_IMAGE_FILE_BYTES: u64 = 32 * 1024 * 1024;

/// Reads a PNG/JPEG image and scales it to exactly `width` x `height` pixels, cropping the excess
/// like CSS `object-fit: cover` (centered horizontally, from the top when `top` is set, else
/// centered). For drawing covers at their exact on-screen pixel size, so nothing is scaled again
/// (and aliased) when drawing. `None` for missing, unsupported, invalid or too large files
/// ([`MAX_IMAGE_RGBA_BYTES`]).
pub fn load_image_filled(path: &Path, width: u32, height: u32, top: bool) -> Option<IconRgba> {
    if width == 0 || height == 0 {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_IMAGE_FILE_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let formats = [ImageFormat::Png, ImageFormat::Jpeg];
    let source = decode_within(&bytes, &formats, MAX_IMAGE_RGBA_BYTES)?;
    let rect = cover_rect(source.width(), source.height(), width, height, top);
    Some(filled(scale_decoded(&source, rect, width, height)))
}

/// The largest region of a `sw` x `sh` source with the aspect ratio of `width` x `height`,
/// centered horizontally, and from the top or centered vertically.
fn cover_rect(sw: u32, sh: u32, width: u32, height: u32, top: bool) -> Rect {
    let target_aspect = f64::from(width) / f64::from(height);
    let (cw, ch) = if f64::from(sw) / f64::from(sh) > target_aspect {
        (
            ((f64::from(sh) * target_aspect).round() as u32).clamp(1, sw),
            sh,
        )
    } else {
        (
            sw,
            ((f64::from(sw) / target_aspect).round() as u32).clamp(1, sh),
        )
    };
    let x = (sw - cw) / 2;
    let y = if top { 0 } else { (sh - ch) / 2 };
    (x, y, cw, ch)
}

fn filled(out: RgbaImage) -> IconRgba {
    IconRgba {
        width: out.width(),
        height: out.height(),
        rgba: out.into_raw(),
    }
}

/// JPEG quality of stored cover tiles.
const TILE_JPEG_QUALITY: u8 = 88;

/// Reads a cover and returns it as a JPEG of exactly `width` x `height` pixels (cropped like
/// [`load_image_filled`], centered), for the tray popup's cover tiles: small enough to decode in
/// a millisecond, so the popup never has to read the full cover. Transparency is flattened onto
/// black. `None` for missing, unsupported or invalid files.
pub fn cover_tile_jpeg(path: &Path, width: u32, height: u32) -> Option<Vec<u8>> {
    let tile = load_image_filled(path, width, height, false)?;
    let mut rgb = Vec::with_capacity(tile.rgba.len() / 4 * 3);
    for p in tile.rgba.as_chunks::<4>().0 {
        let a = u32::from(p[3]);
        rgb.extend(
            p[..3]
                .iter()
                .map(|&c| ((u32::from(c) * a + 127) / 255) as u8),
        );
    }
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, TILE_JPEG_QUALITY)
        .encode(&rgb, width, height, image::ExtendedColorType::Rgb8)
        .ok()?;
    Some(out)
}

/// Scales decoded pixels to `side` x `side` (a stored icon to its on-screen pixel size).
pub fn scale_icon(icon: &IconRgba, side: u32) -> Option<IconRgba> {
    if side == 0 {
        return None;
    }
    if icon.width == side && icon.height == side {
        return Some(icon.clone());
    }
    let image = rgba_view(icon)?;
    let rect = cover_rect(icon.width, icon.height, side, side, false);
    Some(filled(scale_view(&image, rect, true, side, side)))
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::*;

    fn encode(image: &RgbaImage, format: ImageFormat) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        if format == ImageFormat::Jpeg {
            image::DynamicImage::ImageRgba8(image.clone())
                .to_rgb8()
                .write_to(&mut out, format)
                .unwrap();
        } else {
            image.write_to(&mut out, format).unwrap();
        }
        out.into_inner()
    }

    fn decode(png: &[u8]) -> RgbaImage {
        image::load_from_memory_with_format(png, ImageFormat::Png)
            .unwrap()
            .into_rgba8()
    }

    /// Red top half, blue bottom half.
    fn two_tone(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |_, y| {
            if y < h / 2 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 255])
            }
        })
    }

    #[test]
    fn square_png_roundtrips_to_32_pixels() {
        let png = encode(&two_tone(256, 256), ImageFormat::Png);
        let icon = icon_png_from_bytes(&png, SquareFrom::Icon).unwrap();
        let out = decode(&icon);
        assert_eq!(out.dimensions(), (ICON_SIZE, ICON_SIZE));
        assert_eq!(out.get_pixel(16, 2).0, [255, 0, 0, 255]);
        assert_eq!(out.get_pixel(16, 29).0, [0, 0, 255, 255]);
    }

    #[test]
    fn cover_tiles_are_jpegs_of_the_requested_size() {
        let dir = tempfile::tempdir().unwrap();
        let cover = dir.path().join("cover.png");
        // A wide cover: cropped to the tile's 2:3, red above and blue below.
        std::fs::write(&cover, encode(&two_tone(600, 400), ImageFormat::Png)).unwrap();
        let jpeg = cover_tile_jpeg(&cover, 60, 90).unwrap();
        let tile = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg)
            .unwrap()
            .into_rgba8();
        assert_eq!(tile.dimensions(), (60, 90));
        assert!(tile.get_pixel(30, 5).0[0] > 200, "red on top");
        assert!(tile.get_pixel(30, 85).0[2] > 200, "blue below");
        assert!(cover_tile_jpeg(&dir.path().join("missing.png"), 60, 90).is_none());
    }

    #[test]
    fn small_and_jpeg_sources_work() {
        let jpg = encode(&two_tone(48, 48), ImageFormat::Jpeg);
        let out = decode(&icon_png_from_bytes(&jpg, SquareFrom::Icon).unwrap());
        assert_eq!(out.dimensions(), (ICON_SIZE, ICON_SIZE));
        let tiny = encode(&two_tone(16, 16), ImageFormat::Png);
        assert!(icon_png_from_bytes(&tiny, SquareFrom::Icon).is_some());
    }

    #[test]
    fn cover_is_cropped_from_the_top() {
        // 2:3 cover: red for the top third (the top square covers rows 0..200 of 300).
        let cover = RgbaImage::from_fn(200, 300, |_, y| {
            if y < 100 {
                Rgba([255, 0, 0, 255])
            } else if y < 200 {
                Rgba([0, 255, 0, 255])
            } else {
                Rgba([0, 0, 255, 255])
            }
        });
        let png = encode(&cover, ImageFormat::Png);
        let out = decode(&icon_png_from_bytes(&png, SquareFrom::CoverTop).unwrap());
        assert_eq!(out.dimensions(), (ICON_SIZE, ICON_SIZE));
        assert_eq!(out.get_pixel(16, 2).0, [255, 0, 0, 255]);
        assert_eq!(
            out.get_pixel(16, 29).0,
            [0, 255, 0, 255],
            "blue part is cropped away"
        );
    }

    #[test]
    fn provider_icons_must_be_square() {
        let wide = encode(&two_tone(300, 100), ImageFormat::Png);
        assert!(icon_png_from_bytes(&wide, SquareFrom::Icon).is_none());
        // The same image is fine as a cover stand-in.
        assert!(icon_png_from_bytes(&wide, SquareFrom::CoverTop).is_some());
        let nearly = encode(&two_tone(100, 105), ImageFormat::Png);
        assert!(icon_png_from_bytes(&nearly, SquareFrom::Icon).is_some());
    }

    #[test]
    fn invalid_data_is_skipped() {
        assert!(icon_png_from_bytes(b"", SquareFrom::Icon).is_none());
        assert!(icon_png_from_bytes(b"<html>nope</html>", SquareFrom::Icon).is_none());
        let truncated = encode(&two_tone(64, 64), ImageFormat::Png);
        assert!(icon_png_from_bytes(&truncated[..truncated.len() / 2], SquareFrom::Icon).is_none());
        let clear = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 0]));
        assert!(icon_png_from_bytes(&encode(&clear, ImageFormat::Png), SquareFrom::Icon).is_none());
        let speck = encode(&two_tone(4, 4), ImageFormat::Png);
        assert!(icon_png_from_bytes(&speck, SquareFrom::Icon).is_none());
    }

    #[test]
    fn transparency_is_kept_without_color_fringes() {
        // Opaque white disc-ish block on a transparent background with black "hidden" color.
        let image = RgbaImage::from_fn(64, 64, |x, y| {
            if (16..48).contains(&x) && (16..48).contains(&y) {
                Rgba([255, 255, 255, 255])
            } else {
                Rgba([0, 0, 0, 0])
            }
        });
        let out = decode(
            &icon_png_from_bytes(&encode(&image, ImageFormat::Png), SquareFrom::Icon).unwrap(),
        );
        assert_eq!(out.get_pixel(0, 0).0[3], 0);
        assert_eq!(out.get_pixel(16, 16).0, [255, 255, 255, 255]);
        for p in out.pixels().filter(|p| p.0[3] > 0) {
            assert!(
                p.0[0] >= 250,
                "partially transparent pixels stay white: {:?}",
                p.0
            );
        }
    }

    #[test]
    fn rgba_input_and_stored_icon_loading() {
        let icon = IconRgba {
            width: 48,
            height: 48,
            rgba: two_tone(48, 48).into_raw(),
        };
        let png = icon_png_from_rgba(&icon, SquareFrom::Icon).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("icon.png");
        std::fs::write(&path, &png).unwrap();
        let loaded = load_icon_rgba(&path).unwrap();
        assert_eq!((loaded.width, loaded.height), (ICON_SIZE, ICON_SIZE));
        assert_eq!(loaded.rgba.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        assert!(load_icon_rgba(&tmp.path().join("missing.png")).is_none());
        std::fs::write(tmp.path().join("bad.png"), b"nope").unwrap();
        assert!(load_icon_rgba(&tmp.path().join("bad.png")).is_none());
        let bad = IconRgba {
            width: 10,
            height: 10,
            rgba: vec![0; 5],
        };
        assert!(icon_png_from_rgba(&bad, SquareFrom::Icon).is_none());
    }

    #[test]
    fn filled_images_have_the_exact_size_and_crop_like_object_fit_cover() {
        let dir = tempfile::tempdir().unwrap();
        // 200x100: left half red, right half blue; top-left pixel green.
        let mut wide = RgbaImage::from_fn(200, 100, |x, _| {
            if x < 100 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 255])
            }
        });
        wide.put_pixel(0, 0, Rgba([0, 255, 0, 255]));
        let path = dir.path().join("wide.png");
        wide.save(&path).unwrap();

        // A square from a wide image is cut from the middle: half red, half blue.
        let square = load_image_filled(&path, 40, 40, true).unwrap();
        assert_eq!(
            (square.width, square.height, square.rgba.len()),
            (40, 40, 40 * 40 * 4)
        );
        assert!(square.rgba[0] > 200 && square.rgba[2] < 50, "left is red");
        let right = (40 * 4 - 4) as usize;
        assert!(
            square.rgba[right + 2] > 200 && square.rgba[right] < 50,
            "right is blue"
        );

        // Same aspect ratio: nothing is cut off.
        let same = load_image_filled(&path, 20, 10, false).unwrap();
        assert_eq!((same.width, same.height), (20, 10));

        assert!(load_image_filled(&dir.path().join("missing.png"), 10, 10, true).is_none());
        assert!(load_image_filled(&path, 0, 10, true).is_none());
        std::fs::write(dir.path().join("bad.png"), b"nope").unwrap();
        assert!(load_image_filled(&dir.path().join("bad.png"), 10, 10, true).is_none());
    }

    /// A black 1-bit grayscale PNG: tiny on disk however large it claims to be.
    fn one_bit_png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::One);
        let mut writer = encoder.write_header().unwrap();
        let row = width.div_ceil(8) as usize;
        writer
            .write_image_data(&vec![0; row * height as usize])
            .unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn oversized_images_are_refused_from_their_header() {
        let dir = tempfile::tempdir().unwrap();
        let huge = one_bit_png(8192, 8192);
        assert!(huge.len() < 1024 * 1024, "the bomb is small on disk");
        assert!(icon_png_from_bytes(&huge, SquareFrom::Icon).is_none());
        assert!(icon_png_from_bytes(&huge, SquareFrom::CoverTop).is_none());
        let path = dir.path().join("huge.png");
        std::fs::write(&path, &huge).unwrap();
        assert!(load_image_filled(&path, 60, 90, false).is_none());
        assert!(cover_tile_jpeg(&path, 60, 90).is_none());
        // Stored icons have their own, small budget even under the file size limit.
        assert!(load_icon_rgba(&path).is_none());
    }

    #[test]
    fn icon_sources_have_a_lower_budget_than_covers() {
        // 2048 x 2048 is exactly the icon budget; one more row and column is over it.
        let fits = one_bit_png(2048, 2048);
        assert!(icon_png_from_bytes(&fits, SquareFrom::Icon).is_some());
        let over = one_bit_png(2049, 2049);
        assert!(icon_png_from_bytes(&over, SquareFrom::Icon).is_none());
        assert!(icon_png_from_bytes(&over, SquareFrom::CoverTop).is_some());
        assert!(within_budget(4096, 4096, MAX_IMAGE_RGBA_BYTES));
        assert!(!within_budget(4096, 4097, MAX_IMAGE_RGBA_BYTES));

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.png");
        std::fs::write(&path, &one_bit_png(300, 300)).unwrap();
        assert!(load_icon_rgba(&path).is_none(), "stored icons are small");
        std::fs::write(&path, &one_bit_png(256, 256)).unwrap();
        assert!(load_icon_rgba(&path).is_some());
    }

    #[test]
    fn opaque_and_converted_sources_scale_like_rgba_ones() {
        // An RGB JPEG (no alpha: read directly) and a gray+alpha PNG (converted per pixel).
        let jpg = encode(&two_tone(64, 64), ImageFormat::Jpeg);
        let out = decode(&icon_png_from_bytes(&jpg, SquareFrom::Icon).unwrap());
        assert!(out.get_pixel(16, 2).0[0] > 200 && out.get_pixel(16, 29).0[2] > 200);
        let gray = image::GrayAlphaImage::from_fn(64, 64, |x, _| {
            if x < 32 {
                image::LumaA([255, 255])
            } else {
                image::LumaA([0, 0])
            }
        });
        let mut png = Cursor::new(Vec::new());
        gray.write_to(&mut png, ImageFormat::Png).unwrap();
        let out = decode(&icon_png_from_bytes(png.get_ref(), SquareFrom::Icon).unwrap());
        assert_eq!(out.get_pixel(2, 16).0, [255, 255, 255, 255]);
        assert_eq!(out.get_pixel(29, 16).0[3], 0);
    }

    #[test]
    fn empty_pixels_are_refused() {
        let empty = IconRgba {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        };
        assert!(scale_icon(&empty, 16).is_none());
        assert!(icon_png_from_rgba(&empty, SquareFrom::Icon).is_none());
    }

    #[test]
    fn icons_scale_to_any_side() {
        let icon = IconRgba {
            width: 32,
            height: 32,
            rgba: vec![200; 32 * 32 * 4],
        };
        let big = scale_icon(&icon, 48).unwrap();
        assert_eq!(
            (big.width, big.height, big.rgba.len()),
            (48, 48, 48 * 48 * 4)
        );
        assert_eq!(scale_icon(&icon, 32).unwrap(), icon);
        assert!(scale_icon(&icon, 0).is_none());
    }
}
