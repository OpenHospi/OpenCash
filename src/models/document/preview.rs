// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Turns an uploaded file into what OpenCash keeps and shows: a photo is decoded and encoded again
//! as a JPEG, a PDF is kept as it came and drawn into one JPEG per page. Nothing in a file runs.

use std::io::Cursor;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::peniko::ImageAlphaType;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, RgbaImage};

/// The longest side of a kept photo and of a drawn PDF page, in pixels: a receipt stays readable.
const LONGEST_SIDE: u16 = 2000;
/// The JPEG quality of a kept photo and a drawn page.
const QUALITY: u8 = 80;
/// The most pages of a PDF that get a preview; the original keeps all of them.
pub const MAX_PAGES: usize = 20;
/// The largest photo OpenCash decodes, per side, so a small file cannot claim a huge canvas.
const MAX_DECODED_SIDE: u32 = 12_000;

/// What OpenCash keeps of an upload.
pub struct Kept {
    /// The PDF as it came, or `None` for a photo, whose only file is its first page.
    pub original: Option<Vec<u8>>,
    /// One JPEG per page shown.
    pub pages: Vec<Vec<u8>>,
}

/// Why an upload cannot be kept.
#[derive(Debug, thiserror::Error)]
pub enum Unreadable {
    #[error("the photo does not decode")]
    Photo(#[from] image::ImageError),
    #[error("the PDF does not open, or it is locked with a password")]
    Pdf,
    #[error("the PDF has no pages")]
    NoPages,
}

/// Re-encodes a photo as a JPEG of at most [`LONGEST_SIDE`] pixels, upright, without its metadata.
///
/// # Errors
///
/// Returns [`Unreadable::Photo`] when the bytes do not decode as an image within the limits.
// NOTE: docs/ARCHITECTURE.md 4.10 (owner, 2026-12-15): a photo is encoded again to about 400 KB;
// the new file carries no EXIF, so no location or other metadata of the phone stays with it.
pub fn photo(bytes: &[u8]) -> Result<Kept, Unreadable> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(image::ImageError::IoError)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODED_SIDE);
    limits.max_image_height = Some(MAX_DECODED_SIDE);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);

    Ok(Kept {
        original: None,
        pages: vec![jpeg(image)?],
    })
}

/// Keeps a PDF as it came and draws its first [`MAX_PAGES`] pages.
///
/// # Errors
///
/// Returns [`Unreadable::Pdf`] for a file that does not open or is locked, and
/// [`Unreadable::NoPages`] for one without pages.
// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: the kept document must be a "juiste en volledige
// weergave", so a PDF is stored byte for byte; only its preview is drawn.
pub fn pdf(bytes: Vec<u8>) -> Result<Kept, Unreadable> {
    let pdf = Pdf::new(bytes).map_err(|_| Unreadable::Pdf)?;
    let pages = pdf.pages();
    if pages.is_empty() {
        return Err(Unreadable::NoPages);
    }
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let render = RenderSettings::default();
    let mut drawn = Vec::with_capacity(pages.len().min(MAX_PAGES));
    for page in pages.iter().take(MAX_PAGES) {
        let (width, height) = page.render_dimensions();
        let scale = scale_of(width, height);
        let settings = PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        };
        let pixmap = hayro::render(page, &cache, &interpreter, &render, &settings);
        let (w, h) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
        let rgba = RgbaImage::from_raw(w, h, pixmap.take_rgba8(ImageAlphaType::Alpha)).ok_or(Unreadable::Pdf)?;
        drawn.push(jpeg(DynamicImage::ImageRgba8(rgba))?);
    }
    let original = pdf.data().as_ref().to_vec();

    Ok(Kept {
        original: Some(original),
        pages: drawn,
    })
}

/// Whether bytes are a PDF, by the header PDF 2.0 (ISO 32000-2, 7.5.2) puts at their start.
#[must_use]
pub fn is_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF-")
}

/// The scale that draws a page of `width` by `height` points with its longest side at
/// [`LONGEST_SIDE`] pixels.
fn scale_of(width: f32, height: f32) -> f32 {
    let longest = width.max(height);
    if longest.is_finite() && longest > 0.0 {
        f32::from(LONGEST_SIDE) / longest
    } else {
        1.0
    }
}

fn jpeg(image: DynamicImage) -> Result<Vec<u8>, Unreadable> {
    let longest = u32::from(LONGEST_SIDE);
    let image = if image.width().max(image.height()) > longest {
        image.resize(longest, longest, FilterType::Triangle)
    } else {
        image
    };
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, QUALITY).encode_image(&image.to_rgb8())?;

    Ok(out)
}
