// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Turns an uploaded file into what OpenCash keeps and shows: a photo is decoded and encoded again
//! as a JPEG, a PDF is kept as it came and each page is drawn into a JPEG when it is shown. Nothing
//! in a file runs. Everything runs on OpenCash's own server; no file goes to an outside service.

use std::io::Cursor;
use std::sync::Arc;
use std::time::Instant;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::page::Page;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::peniko::ImageAlphaType;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, GrayAlphaImage, GrayImage, ImageDecoder, ImageReader, Limits, RgbImage, RgbaImage};
use zune_heic::zune_core::bytestream::ZCursor;
use zune_heic::zune_core::colorspace::ColorSpace;
use zune_heic::zune_core::options::DecoderOptions;
use zune_heic::{HeicErrors, HeifDecoder};

/// The longest side of a kept photo and of a drawn PDF page, in pixels: a receipt stays readable.
const LONGEST_SIDE: u16 = 2000;
/// The JPEG qualities a kept photo or drawn page tries in turn, the first whose file fits
/// [`MAX_KEPT_BYTES`] kept; a page that fits at none is made smaller and tried again.
const QUALITIES: [u8; 3] = [80, 70, 60];
/// The most bytes a kept photo or drawn page takes: every kept byte stays 7 plus 1 years and in
/// every backup, so a noisy phone photo is made to fit, and a drawn page loads as fast.
// NOTE: docs/ARCHITECTURE.md 4.10 (owner, 2026-12-15): a photo is kept at about 400 KB.
pub const MAX_KEPT_BYTES: usize = 400 * 1024;
/// The most pages of a PDF that are shown; the original keeps all of them.
pub const MAX_PAGES: usize = 20;
/// The largest photo OpenCash decodes, per side, so a small file cannot claim a huge canvas.
const MAX_DECODED_SIDE: u32 = 12_000;
/// The most memory the pixels of one decoded photo may take: a 48-megapixel phone photo with an
/// alpha channel (8064 by 6048 pixels, 4 bytes each) fits, a larger canvas is refused.
const MAX_DECODED_BYTES: u64 = 200 * 1024 * 1024;
/// The most bytes one object stream or cross-reference stream of a PDF may decompress to while it
/// loads, at upload and to have a page blanked; page content and images stay compressed then.
// NOTE: OWASP ASVS 5.0 5.2.3: an upload is checked against a maximum uncompressed size before it
// is expanded. An upload is at most 10 MB; a PDF writer puts some hundred objects in one object
// stream, a few kilobytes, and a cross-reference stream takes under 20 bytes an object, so the
// structure of any real document of that size fits many times over.
const MAX_DECOMPRESSED: usize = 16 * 1024 * 1024;
/// The most bytes any one stream of an uploaded PDF may unpack to: as much as the pixels of one
/// decoded photo ([`MAX_DECODED_BYTES`]), so a page scanned at 600 dpi in colour (A4, about 100 MB
/// of pixels) fits, and a stream that would take more is refused before hayro reads the file.
// NOTE: OWASP ASVS 5.0 5.2.3 and 15.2.2: hayro 0.10 unpacks a stream with no limit (#571).
const MAX_UNPACKED_STREAM: usize = 200 * 1024 * 1024;

/// What OpenCash keeps of an upload.
pub struct Kept {
    /// The one file kept: the PDF or e-invoice as it came, or the photo encoded again.
    pub file: Vec<u8>,
    /// The pages shown, each drawn once to check that it draws in time.
    pub pages: usize,
    /// The pages of the file, shown or not.
    pub file_pages: usize,
    /// What an e-invoice states, read and checked; `None` for a PDF or a photo.
    pub invoice: Option<Box<opencash_ubl::Invoice>>,
}

/// Why an upload cannot be kept.
#[derive(Clone, Debug, thiserror::Error)]
pub enum Unreadable {
    #[error("the photo does not decode")]
    Photo(#[source] Arc<image::ImageError>),
    #[error("the HEIC photo does not decode")]
    Heic(#[source] Arc<HeicErrors>),
    #[error("the photo is larger than OpenCash decodes")]
    TooLarge,
    #[error("the HEIC photo has a pixel layout OpenCash does not read")]
    HeicLayout,
    #[error("the PDF does not open")]
    Pdf,
    #[error("a stream of the PDF unpacks to more than OpenCash reads")]
    PdfTooLarge,
    #[error("the PDF is locked with a password")]
    Locked,
    #[error("the file takes longer to read than OpenCash allows")]
    Slow,
    #[error("the PDF has no pages")]
    NoPages,
    #[error("the e-invoice is refused: {0}")]
    Invoice(#[source] Arc<opencash_ubl::UblError>),
}

impl From<image::ImageError> for Unreadable {
    fn from(error: image::ImageError) -> Self {
        match error {
            image::ImageError::Limits(_) => Self::TooLarge,
            error => Self::Photo(Arc::new(error)),
        }
    }
}

impl From<HeicErrors> for Unreadable {
    fn from(error: HeicErrors) -> Self {
        Self::Heic(Arc::new(error))
    }
}

/// Re-encodes a photo as a JPEG of at most [`LONGEST_SIDE`] pixels and [`MAX_KEPT_BYTES`], upright,
/// without its metadata.
///
/// # Errors
///
/// Returns [`Unreadable::Photo`] when the bytes do not decode as an image, and
/// [`Unreadable::TooLarge`] for a canvas beyond [`MAX_DECODED_SIDE`] or whose pixels would take
/// more than the memory allowed.
// NOTE: docs/ARCHITECTURE.md 4.10 (owner, 2026-12-15): a photo is encoded again to about 400 KB;
// the new file carries no EXIF, so no location or other metadata of the phone stays with it.
pub fn photo(bytes: &[u8]) -> Result<Kept, Unreadable> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(image::ImageError::IoError)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODED_SIDE);
    limits.max_image_height = Some(MAX_DECODED_SIDE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    if decoder.total_bytes() > MAX_DECODED_BYTES {
        return Err(Unreadable::TooLarge);
    }
    let orientation = decoder.orientation()?;
    // Turned upright after the resize, so the full-size pixels are never copied.
    let mut image = fit(DynamicImage::from_decoder(decoder)?);
    image.apply_orientation(orientation);

    Ok(Kept {
        file: kept_jpeg(image)?,
        pages: 1,
        file_pages: 1,
        invoice: None,
    })
}

/// Re-encodes a HEIC photo, as an iPhone takes it, as [`photo`] does any other photo.
///
/// # Errors
///
/// Returns [`Unreadable::Heic`] when the bytes do not decode as a HEIC image, and
/// [`Unreadable::TooLarge`] for a canvas beyond the limits of [`photo`].
// NOTE: zune-heic 0.5.1, `HeifDecoder::decode`: the decoder applies the file's cropping (`clap`),
// rotation (`irot`) and mirroring (`imir`) itself, so its pixels are upright; the EXIF is dropped.
pub fn heic(bytes: &[u8]) -> Result<Kept, Unreadable> {
    // The sides are checked here, after the headers, because zune-heic refuses a side over its own
    // maximum with an error that does not say so.
    let options = DecoderOptions::default()
        .hvec_set_use_videotoolbox(false)
        .set_hevc_max_mdat_size(bytes.len())
        .set_num_threads(1)
        .set_max_width(usize::MAX)
        .set_max_height(usize::MAX);
    let mut decoder = HeifDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers()?;
    let (width, height) = decoder.width().zip(decoder.height()).ok_or(Unreadable::HeicLayout)?;
    let (width, height) = (
        u32::try_from(width).map_err(|_| Unreadable::TooLarge)?,
        u32::try_from(height).map_err(|_| Unreadable::TooLarge)?,
    );
    if width.max(height) > MAX_DECODED_SIDE {
        return Err(Unreadable::TooLarge);
    }
    decoder
        .output_buffer_size()
        .and_then(|size| u64::try_from(size).ok())
        .filter(|&size| size <= MAX_DECODED_BYTES)
        .ok_or(Unreadable::TooLarge)?;
    let pixels = decoder.decode()?;
    let image = match decoder.colorspace() {
        Some(ColorSpace::RGB) => RgbImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8),
        Some(ColorSpace::RGBA) => RgbaImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgba8),
        Some(ColorSpace::Luma) => GrayImage::from_raw(width, height, pixels).map(DynamicImage::ImageLuma8),
        Some(ColorSpace::LumaA) => GrayAlphaImage::from_raw(width, height, pixels).map(DynamicImage::ImageLumaA8),
        _ => None,
    }
    .ok_or(Unreadable::HeicLayout)?;

    Ok(Kept {
        file: kept_jpeg(fit(image))?,
        pages: 1,
        file_pages: 1,
        invoice: None,
    })
}

/// Keeps a PDF as it came and draws its first [`MAX_PAGES`] pages, each started before `deadline`,
/// to refuse one that does not draw in time; the drawn pages are dropped.
///
/// # Errors
///
/// Returns [`Unreadable::Pdf`] for a file that does not open, [`Unreadable::PdfTooLarge`] for one
/// with a stream that unpacks beyond [`MAX_DECOMPRESSED`] or [`MAX_UNPACKED_STREAM`],
/// [`Unreadable::Locked`] for one locked with a password, [`Unreadable::NoPages`] for one without
/// pages, and [`Unreadable::Slow`] when a stream is still to check or a page to draw at `deadline`.
// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: the kept document must be a "juiste en volledige
// weergave", so a PDF is stored byte for byte; a page is drawn only to show it.
pub fn pdf(bytes: Vec<u8>, deadline: Instant) -> Result<Kept, Unreadable> {
    unpacks_within_limits(&bytes, deadline)?;
    let pdf = open(bytes)?;
    let pages = pdf.pages();
    if pages.is_empty() {
        return Err(Unreadable::NoPages);
    }
    let cache = RenderCache::new();
    for page in pages.iter().take(MAX_PAGES) {
        draw(page, &cache, deadline)?;
    }

    Ok(Kept {
        pages: pages.len().min(MAX_PAGES),
        file_pages: pages.len(),
        file: pdf.data().as_ref().to_vec(),
        invoice: None,
    })
}

/// Draws page `number` of a kept PDF, counted from 1, as a JPEG, started before `deadline`.
///
/// # Errors
///
/// Returns [`Unreadable::Pdf`] or [`Unreadable::Locked`] for a file that does not open,
/// [`Unreadable::NoPages`] when it has no page `number`, and [`Unreadable::Slow`] past `deadline`.
pub fn page(bytes: Vec<u8>, number: usize, deadline: Instant) -> Result<Vec<u8>, Unreadable> {
    let pdf = open(bytes)?;
    let page = number
        .checked_sub(1)
        .and_then(|index| pdf.pages().get(index))
        .ok_or(Unreadable::NoPages)?;

    draw(page, &RenderCache::new(), deadline)
}

/// Unpacks every stream of `pdf` that a general filter (ISO 32000-1 7.4) compresses, up to
/// [`MAX_UNPACKED_STREAM`] each, so hayro, which sets no limit, never meets a larger one. A PDF
/// that does not load here is refused, because a page of it could not be blanked either.
fn unpacks_within_limits(pdf: &[u8], deadline: Instant) -> Result<(), Unreadable> {
    let document = load(pdf)?;
    for object in document.objects.values() {
        if Instant::now() >= deadline {
            return Err(Unreadable::Slow);
        }
        // An image filter such as DCTDecode is not unpacked here, and a stream that does not decode
        // is left to hayro, which refuses or skips it.
        if let lopdf::Object::Stream(stream) = object
            && let Err(lopdf::Error::Decompress(
                lopdf::DecompressError::MemoryLimitExceeded { .. } | lopdf::DecompressError::TooManyFilters { .. },
            )) = stream.decompressed_content_with_limit(MAX_UNPACKED_STREAM)
        {
            return Err(Unreadable::PdfTooLarge);
        }
    }

    Ok(())
}

/// Loads `pdf` with lopdf, each object stream and cross-reference stream unpacked to at most
/// [`MAX_DECOMPRESSED`].
fn load(pdf: &[u8]) -> Result<lopdf::Document, Unreadable> {
    let options = lopdf::LoadOptions::with_max_decompressed_size(MAX_DECOMPRESSED);
    lopdf::Document::load_mem_with_options(pdf, options).map_err(|error| match error {
        lopdf::Error::Decompress(lopdf::DecompressError::MemoryLimitExceeded { .. }) => Unreadable::PdfTooLarge,
        _ => Unreadable::Pdf,
    })
}

fn open(bytes: Vec<u8>) -> Result<Pdf, Unreadable> {
    Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(DecryptionError::PasswordProtected) => Unreadable::Locked,
        _ => Unreadable::Pdf,
    })
}

/// Draws `page` with its longest side at [`LONGEST_SIDE`] pixels into a JPEG of at most
/// [`MAX_KEPT_BYTES`].
fn draw<'a>(page: &'a Page<'a>, cache: &'a RenderCache<'a>, deadline: Instant) -> Result<Vec<u8>, Unreadable> {
    // hayro 0.10 cannot stop a page it is drawing (#571), so the deadline is checked before it.
    if Instant::now() >= deadline {
        return Err(Unreadable::Slow);
    }
    let (width, height) = page.render_dimensions();
    let scale = scale_of(width, height);
    let settings = PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: WHITE,
    };
    let pixmap = hayro::render(
        page,
        cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &settings,
    );
    let (w, h) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
    let rgba = RgbaImage::from_raw(w, h, pixmap.take_rgba8(ImageAlphaType::Alpha)).ok_or(Unreadable::Pdf)?;

    kept_jpeg(fit(DynamicImage::ImageRgba8(rgba)))
}

/// Keeps an e-invoice byte for byte, read and checked, with the pages of the PDF it embeds checked
/// as [`pdf`] checks them.
///
/// # Errors
///
/// Returns [`Unreadable::Invoice`] for a file [`opencash_ubl::read`] refuses.
// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: the kept XML is the invoice, so it is never written
// again; the embedded PDF (BT-125) is only its picture, and one that does not draw leaves no page.
pub fn einvoice(bytes: Vec<u8>, deadline: Instant) -> Result<Kept, Unreadable> {
    let mut invoice = opencash_ubl::read(&bytes).map_err(|error| Unreadable::Invoice(Arc::new(error)))?;
    let pages = invoice
        .pdf
        .take()
        .and_then(|embedded| pdf(embedded, deadline).ok())
        .map_or(0, |drawn| drawn.pages);

    Ok(Kept {
        file: bytes,
        file_pages: pages,
        pages,
        invoice: Some(Box::new(invoice)),
    })
}

/// Whether bytes are a PDF, by the five characters `%PDF-` that open its header (ISO 32000-1 7.5.2).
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

/// Scales `image` down to at most [`LONGEST_SIDE`] pixels on its longest side.
fn fit(image: DynamicImage) -> DynamicImage {
    let longest = u32::from(LONGEST_SIDE);
    if image.width().max(image.height()) > longest {
        image.resize(longest, longest, FilterType::Triangle)
    } else {
        image
    }
}

/// Encodes `image` as a JPEG of at most [`MAX_KEPT_BYTES`]: the quality steps down first, so the
/// text keeps its pixels, and only then the image shrinks by a fifth per step.
fn kept_jpeg(mut image: DynamicImage) -> Result<Vec<u8>, Unreadable> {
    loop {
        let rgb = image.to_rgb8();
        for quality in QUALITIES {
            let out = jpeg(&rgb, quality)?;
            if out.len() <= MAX_KEPT_BYTES {
                return Ok(out);
            }
        }
        let side = (image.width().max(image.height()) * 4 / 5).max(1);
        image = image.resize(side, side, FilterType::Triangle);
    }
}

fn jpeg(image: &RgbImage, quality: u8) -> Result<Vec<u8>, Unreadable> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, quality).encode_image(image)?;

    Ok(out)
}

/// Draws a white page the size of `page`, a kept photo, to take its place.
///
/// # Errors
///
/// Returns [`Unreadable::Photo`] when `page` does not decode.
pub fn blank(page: &[u8]) -> Result<Vec<u8>, Unreadable> {
    let (width, height) = ImageReader::new(Cursor::new(page))
        .with_guessed_format()
        .map_err(image::ImageError::IoError)?
        .into_dimensions()?;

    jpeg(
        &RgbImage::from_pixel(width, height, image::Rgb([255, 255, 255])),
        QUALITIES[0],
    )
}

/// Empties page `number` of a PDF, counted from 1: its content, resources and annotations go, the
/// page and its size stay, and every object no other page uses leaves the file. The form, the
/// structure tree, the outline, the name tree and the metadata of the whole file go with it.
///
/// # Errors
///
/// Returns [`Unreadable::Pdf`] for a PDF that does not open or save,
/// [`Unreadable::PdfTooLarge`] for one with a stream that unpacks beyond [`MAX_DECOMPRESSED`], and
/// [`Unreadable::NoPages`] when it has no page `number`.
// NOTE: ISO 32000-1 7.7.3.3 (Table 30): a page draws only what its Contents and Resources name, so
// an empty content stream and no resources leave a blank page of the same MediaBox. Its text can
// also sit in field values (12.7.3.1, /V), the structure tree (14.7, 14.9.3 /Alt, 14.9.4
// /ActualText), the outline (12.3.3), the embedded files and scripts of the name tree (7.7.4,
// 7.11.4, 12.6.4.16) and the metadata (14.3), which go from the whole file.
pub fn blank_pdf_page(pdf: &[u8], number: u32) -> Result<Vec<u8>, Unreadable> {
    let mut document = load(pdf)?;
    let page = *document.get_pages().get(&number).ok_or(Unreadable::NoPages)?;
    let content = document
        .try_add_object(lopdf::Stream::new(lopdf::Dictionary::new(), Vec::new()))
        .map_err(|_| Unreadable::Pdf)?;
    let dictionary = document
        .get_object_mut(page)
        .and_then(lopdf::Object::as_dict_mut)
        .map_err(|_| Unreadable::Pdf)?;
    dictionary.set("Contents", content);
    dictionary.set("Resources", lopdf::Dictionary::new());
    for key in [
        b"Annots".as_slice(),
        b"Thumb",
        b"PieceInfo",
        b"Metadata",
        b"StructParents",
    ] {
        dictionary.remove(key);
    }
    // The form values, the tagged text and the document metadata repeat what a page shows, outside
    // its content stream.
    let catalog = document.catalog_mut().map_err(|_| Unreadable::Pdf)?;
    for key in [
        b"AcroForm".as_slice(),
        b"StructTreeRoot",
        b"Metadata",
        b"Outlines",
        b"Names",
    ] {
        catalog.remove(key);
    }
    document.trailer.remove(b"Info");
    document.prune_objects();
    let mut out = Vec::new();
    document.save_to(&mut out).map_err(|_| Unreadable::Pdf)?;

    Ok(out)
}
