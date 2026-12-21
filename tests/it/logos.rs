// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The logo of a vereniging: a bestuurslid uploads it, the server keeps a square WebP without
//! metadata, its own members see it at once, and nobody else sees it before the team approves it
//! (#992; OWASP ASVS 5.0 5.2.1, 5.2.2 and 5.2.6).

use std::io::Cursor;

use app::models::{AuditAction, AuditRecord, VerenigingLogo};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{GrayImage, ImageFormat, Luma, Rgb, RgbImage};
use laravel::http::client::Attachment;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

use crate::roles::{Cast, as_user};

const LOGO: &str = "/settings/logo";
const SECRET: &[u8] = b"synthetic-secret-metadata";

/// A 400 by 200 JPEG with a comment segment that must not survive.
fn jpeg_with_a_comment() -> Vec<u8> {
    let image = RgbImage::from_fn(400, 200, |x, _| Rgb([u8::try_from(x % 256).expect("a byte"), 40, 200]));
    let mut jpeg = Vec::new();
    image
        .write_with_encoder(JpegEncoder::new_with_quality(&mut jpeg, 90))
        .expect("a JPEG");
    let length = u16::try_from(SECRET.len() + 2).expect("a short comment").to_be_bytes();
    let mut comment = vec![0xFF, 0xFE, length[0], length[1]];
    comment.extend_from_slice(SECRET);
    jpeg.splice(2..2, comment);
    jpeg
}

/// A PNG of `width` by `height` grey pixels, which compresses to a few kilobytes at any size.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut png = Vec::new();
    GrayImage::from_pixel(width, height, Luma([128]))
        .write_with_encoder(PngEncoder::new(&mut png))
        .expect("a PNG");
    png
}

async fn upload(app: &Application, cast: &Cast, user: &app::models::User, bytes: Vec<u8>, name: &str) -> TestResponse {
    as_user(
        app.post(LOGO).attach("file", Attachment::from_data(bytes, name)),
        cast.id,
        user,
    )
    .await
}

#[laravel::test]
async fn a_logo_is_kept_as_a_square_webp_without_metadata(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    let jpeg = jpeg_with_a_comment();
    assert!(jpeg.windows(SECRET.len()).any(|window| window == SECRET));

    upload(&app, &a, &a.bestuurslid, jpeg, "logo.jpg")
        .await
        .assert_redirect();
    let logo =
        a.id.scope(async || VerenigingLogo::newest(a.id).await)
            .await?
            .expect("a logo");
    assert_eq!(logo.decision, None, "a new logo waits for the team");
    assert_eq!(&logo.image[..4], b"RIFF");
    assert_eq!(
        &logo.image[8..16],
        b"WEBPVP8L",
        "one lossless image chunk, no EXIF, ICC or XMP"
    );
    assert!(!logo.image.windows(SECRET.len()).any(|window| window == SECRET));
    let kept = image::load_from_memory_with_format(&logo.image, ImageFormat::WebP).expect("a WebP");
    assert_eq!((kept.width(), kept.height()), (256, 256));
    let audited = a.id.scope(async || AuditRecord::query().get().await).await?;
    assert!(
        audited
            .iter()
            .any(|record| record.action == AuditAction::LogoUploaded && record.subject_id == logo.id)
    );

    // Every member of A sees it; nobody of B, and the public address only after an approval.
    let url = format!("{LOGO}/{}", logo.id);
    as_user(app.get(&url), a.id, &a.lid)
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp")
        .assert_header("x-content-type-options", "nosniff");
    as_user(app.get(&url), b.id, &b.pen).await.assert_not_found();
    app.get(format!("/logos/{}/{}", a.id, logo.id)).await.assert_not_found();
    let home = as_user(app.get("/home"), a.id, &a.lid).await;
    assert_eq!(
        home.assert_inertia().prop("shell").map(|shell| shell["logo"].clone()),
        Some(serde_json::json!(url))
    );

    Ok(())
}

// NOTE: the logo is part of the vereniging's own details (Instellingen, Algemeen); its old page
// is gone, with no redirect left behind.
#[laravel::test]
async fn algemeen_shows_the_newest_logo_and_who_may_replace_it(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let general = async |user: &app::models::User| {
        let page = as_user(app.get("/settings/vereniging"), a.id, user).await;
        let props = serde_json::json!(page.assert_inertia().page().props.clone());
        (props["logo"].clone(), props["canUpload"].clone())
    };

    assert_eq!(
        general(&a.pen).await,
        (serde_json::Value::Null, serde_json::json!(true))
    );
    upload(&app, &a, &a.bestuurslid, png(64, 32), "logo.png")
        .await
        .assert_redirect();
    let id =
        a.id.scope(async || VerenigingLogo::newest(a.id).await)
            .await?
            .expect("a logo")
            .id;
    let (logo, can) = general(&a.bestuurslid).await;
    assert_eq!(
        logo,
        serde_json::json!({ "url": format!("{LOGO}/{id}"), "decision": null, "reason": null })
    );
    assert_eq!(can, serde_json::json!(true));
    assert_eq!(general(&a.aspirant).await.1, serde_json::json!(false));
    let old = as_user(app.get(LOGO), a.id, &a.pen).await;
    assert!(matches!(old.status().as_u16(), 404 | 405), "{}", old.status());

    Ok(())
}

#[laravel::test]
async fn only_the_bestuur_uploads_a_logo(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;

    upload(&app, &a, &a.pen, png(64, 32), "logo.png")
        .await
        .assert_redirect();
    for user in [&a.kascommissie, &a.aspirant, &a.lid] {
        upload(&app, &a, user, png(64, 32), "logo.png").await.assert_forbidden();
    }
    let count = a.id.scope(async || VerenigingLogo::query().count().await).await?;
    assert_eq!(count, 1);

    Ok(())
}

// NOTE: OWASP ASVS 5.0 5.2.1, 5.2.2 and 5.2.6: an SVG, a file that is no image, a file over 2 MB
// and a small file that claims a huge canvas are refused, and nothing is kept.
#[laravel::test]
async fn a_logo_that_is_no_small_png_jpeg_or_webp_is_refused(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#.to_vec();
    let mut large = png(64, 32);
    large.resize(2 * 1024 * 1024 + 1024, 0);
    let mut cut = png(64, 32);
    cut.truncate(60);
    let bomb = png(6001, 6001);
    assert!(
        bomb.len() < 200 * 1024,
        "the bomb is a small file: {} bytes",
        bomb.len()
    );

    // The upload takes three a minute per user, so two of the bestuur share the cases.
    for (user, bytes, name, message) in [
        (&a.pen, svg, "logo.svg", "logoKind"),
        (&a.pen, b"geen afbeelding".to_vec(), "logo.png", "logoKind"),
        (&a.pen, large, "logo.png", "logoSize"),
        (&a.bestuurslid, cut, "logo.png", "logoUnreadable"),
        (&a.bestuurslid, bomb, "logo.png", "logoPixels"),
    ] {
        upload(&app, &a, user, bytes, name)
            .await
            .assert_invalid_messages(&[("file", message)]);
    }
    let count = a.id.scope(async || VerenigingLogo::query().count().await).await?;
    assert_eq!(count, 0);

    Ok(())
}

#[laravel::test]
async fn a_logo_is_encoded_again_from_its_pixels(_app: Application) -> laravel::Result<()> {
    let mut wide = Vec::new();
    RgbImage::from_pixel(1000, 10, Rgb([20, 60, 240]))
        .write_with_encoder(PngEncoder::new(Cursor::new(&mut wide)))
        .expect("a PNG");
    let kept = app::models::vereniging_logo::reencode(&wide).expect("a logo");
    let image = image::load_from_memory_with_format(&kept, ImageFormat::WebP)
        .expect("a WebP")
        .to_rgba8();
    assert_eq!(image.dimensions(), (256, 256));
    assert_eq!(image.get_pixel(128, 128).0[3], 255, "the logo sits in the middle");
    assert_eq!(image.get_pixel(128, 0).0[3], 0, "transparent around a wide logo");

    Ok(())
}
