// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The logo of a vereniging: its own members see the newest upload at once, and the sign-in list
//! shows it publicly once the OpenCash team approves it (`docs/ARCHITECTURE.md` 4.3, #992).

use std::io::Cursor;
use std::sync::Arc;

use image::codecs::webp::WebPEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, RgbaImage};
use laravel::auth::{Authorizable, policy};
use laravel::db;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{AuditAction, AuditRecord, User, VerenigingId};

/// The side of the square a logo is kept at, in pixels.
pub const SIDE: u32 = 256;
/// The largest canvas a logo may declare, per side, so a small file cannot claim a huge one.
const MAX_DECODED_SIDE: u32 = 6000;
/// The most memory the pixels of one decoded logo may take: 6000 by 6000 pixels at 4 bytes.
const MAX_DECODED_BYTES: u64 = 144 * 1024 * 1024;

/// What the team decided on a logo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LogoDecision {
    Approved,
    Rejected,
}

/// One uploaded logo, re-encoded as a square WebP without metadata. A vereniging keeps its newest
/// upload and its newest approved logo; the database writes the decision from the admin's record.
#[model(table = "vereniging_logos")]
pub struct VerenigingLogo {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub image: Vec<u8>,
    #[default]
    pub uploaded_at: Timestamp,
    pub decision: Option<LogoDecision>,
    /// The team's reason, on a rejection only.
    pub reason: Option<String>,
}

/// Why an upload is no logo OpenCash keeps.
#[derive(Clone, Debug, thiserror::Error)]
pub enum LogoError {
    #[error("the logo is no PNG, JPEG or WebP image")]
    Kind,
    #[error("the logo does not decode")]
    Unreadable(#[source] Arc<image::ImageError>),
    #[error("the logo is larger than OpenCash decodes")]
    TooLarge,
}

impl From<image::ImageError> for LogoError {
    fn from(error: image::ImageError) -> Self {
        match error {
            image::ImageError::Limits(_) => Self::TooLarge,
            error => Self::Unreadable(Arc::new(error)),
        }
    }
}

impl LogoError {
    /// Returns the key of the message the upload field shows.
    #[must_use]
    pub const fn message(&self) -> &'static str {
        match self {
            Self::Kind => "logoKind",
            Self::Unreadable(_) => "logoUnreadable",
            Self::TooLarge => "logoPixels",
        }
    }
}

/// Decodes `bytes` as a PNG, JPEG or WebP image and encodes it again as a lossless WebP that fits a
/// square of [`SIDE`] pixels, centred on a transparent canvas. Nothing of the file but its pixels
/// stays: no EXIF, no colour profile, no text chunk.
///
/// # Errors
///
/// Returns [`LogoError::Kind`] for any other format, [`LogoError::TooLarge`] for a canvas beyond
/// the limits, and [`LogoError::Unreadable`] when the bytes do not decode.
// NOTE: OWASP ASVS 5.0 5.2.2 (the contents match the type, and the image is rewritten) and 5.2.6
// (a canvas beyond the limit is refused before its pixels are read).
pub fn reencode(bytes: &[u8]) -> Result<Vec<u8>, LogoError> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(image::ImageError::IoError)?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ) {
        return Err(LogoError::Kind);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODED_SIDE);
    limits.max_image_height = Some(MAX_DECODED_SIDE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    if decoder.total_bytes() > MAX_DECODED_BYTES {
        return Err(LogoError::TooLarge);
    }
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    let fitted = image.resize(SIDE, SIDE, FilterType::Lanczos3).to_rgba8();
    let mut square = RgbaImage::new(SIDE, SIDE);
    imageops::overlay(
        &mut square,
        &fitted,
        i64::from((SIDE - fitted.width()) / 2),
        i64::from((SIDE - fitted.height()) / 2),
    );
    let mut webp = Vec::new();
    square.write_with_encoder(WebPEncoder::new_lossless(&mut webp))?;

    Ok(webp)
}

/// Who may upload the logo: the penningmeester or another bestuurslid.
pub struct LogoPolicy;

#[policy]
impl LogoPolicy {
    /// Allows a bestuurslid.
    pub async fn upload(user: &User) -> laravel::Result<bool> {
        Ok(user.role().await?.is_some_and(|role| role.kind.is_bestuur()))
    }
}

impl VerenigingLogo {
    /// Returns the newest logo `vereniging` uploaded, decided or not.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn newest(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .order_by(Self::id.desc())
            .first()
            .await
    }

    /// Returns the newest logo of `vereniging` the team did not reject: waiting or approved, as a
    /// document of the vereniging's own may carry.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn newest_not_rejected(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(
                Self::vereniging_id.eq(vereniging)
                    & (Self::decision.is_null() | Self::decision.eq(LogoDecision::Approved)),
            )
            .order_by(Self::id.desc())
            .first()
            .await
    }

    /// Keeps `image`, already re-encoded, as the newest logo of `actor`'s vereniging, with an
    /// audit record. Every older logo goes but the one shown publicly now, which stays until the
    /// team approves this one.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` is of the bestuur, or the database's error.
    pub async fn store(actor: &User, image: Vec<u8>, source: &str) -> laravel::Result<Self> {
        actor.authorize(LogoPolicy::upload, ()).await?;
        let vereniging = actor.vereniging_id;
        db::transaction(async |_| {
            let logo = create!(VerenigingLogo { image }).await?;
            db::query!(
                "DELETE FROM vereniging_logos
                  WHERE vereniging_id = {vereniging} AND id <> {logo.id}
                    AND id IS DISTINCT FROM (SELECT max(id) FROM vereniging_logos
                                              WHERE vereniging_id = {vereniging} AND decision = 'approved')"
            )
            .statement()
            .await?;
            AuditRecord::write(Some(actor.id), AuditAction::LogoUploaded, logo.id, Some(source)).await?;
            Ok(logo)
        })
        .await
    }

    /// Returns the address of the logo of `vereniging` the team approved last, which anyone may
    /// load; `None` while none is approved.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn approved_url(vereniging: VerenigingId) -> laravel::Result<Option<String>> {
        Ok(db::query!("SELECT approved_logo_url({vereniging})")
            .scalar::<Option<String>>()
            .await?
            .flatten())
    }

    /// Returns the approved logo `logo` of `vereniging` while it is the one shown publicly.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn approved(vereniging: VerenigingId, logo: i64) -> laravel::Result<Option<Vec<u8>>> {
        Ok(db::query!("SELECT approved_logo({vereniging}, {logo})")
            .scalar::<Option<Vec<u8>>>()
            .await?
            .flatten())
    }
}
