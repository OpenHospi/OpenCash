// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The team's queue of logos: support and the bestuur approve one, which the sign-in list then
//! shows, or reject it with a reason the bestuur reads in the app and hears by mail once (#992).

use app::mail::{DecisionMail, DecisionMailing};
use app::models::{LogoDecision, VerenigingLogo, decision};
use image::codecs::png::PngEncoder;
use image::{GrayImage, Luma};
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::queue;

use super::*;
use crate::issuer_sign_in::{Idp, connect, discovery};
use crate::roles::{Cast, as_user};

fn png(shade: u8) -> Vec<u8> {
    let mut png = Vec::new();
    GrayImage::from_pixel(64, 64, Luma([shade]))
        .write_with_encoder(PngEncoder::new(&mut png))
        .expect("a PNG");
    png
}

async fn uploaded(app: &Application, cast: &Cast, shade: u8) -> laravel::Result<i64> {
    as_user(
        app.post("/settings/logo")
            .attach("file", Attachment::from_data(png(shade), "logo.png")),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect();
    let newest = cast.id.scope(async || VerenigingLogo::newest(cast.id).await).await?;
    Ok(newest.expect("a logo").id)
}

async fn approved_url(vereniging: VerenigingId) -> laravel::Result<Option<String>> {
    vereniging
        .scope(async || VerenigingLogo::approved_url(vereniging).await)
        .await
}

#[laravel::test]
async fn the_team_approves_or_rejects_a_logo(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_logos", 4, &SIGN_IN, async |app| {
        let a = Cast::new(app, "A").await?;
        let first = uploaded(app, &a, 40).await?;
        assert_eq!(
            approved_url(a.id).await?,
            None,
            "the sign-in list shows no logo before an approval"
        );

        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        let queue_page = app.get("/admin/logos").with_cookies_from(&support).await;
        let page = queue_page.assert_ok().assert_inertia();
        assert_eq!(page.prop("logos").and_then(Value::as_array).map(Vec::len), Some(1));
        let listed = page.prop("logos.0").cloned().expect("a logo");
        let mut keys: Vec<&str> = listed
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["id", "name", "uploadedAt", "vereniging"],
            "the name and the image only"
        );
        app.get(format!("/admin/logos/{first}"))
            .with_cookies_from(&support)
            .await
            .assert_ok()
            .assert_header("content-type", "image/webp");

        // NOTE: docs/ARCHITECTURE.md 4.3: support decides as the bestuur does.
        app.post(format!("/admin/logos/{first}/approval"))
            .with_cookies_from(&support)
            .await
            .assert_redirect_to("/admin/logos");
        assert_eq!(audited(AdminAction::LogoApproved).await?.len(), 1);
        let public = approved_url(a.id).await?.expect("an approved logo");
        assert_eq!(public, format!("/logos/{}/{first}", a.id));
        app.get(&public)
            .await
            .assert_ok()
            .assert_header("content-type", "image/webp")
            .assert_header("cache-control", "public, max-age=31536000, immutable");
        // A decided logo leaves the queue and takes no second decision.
        app.get(format!("/admin/logos/{first}"))
            .with_cookies_from(&support)
            .await
            .assert_not_found();

        // A replacement waits; the approved logo stays public meanwhile.
        let second = uploaded(app, &a, 200).await?;
        let for_documents = async || -> laravel::Result<Option<i64>> {
            Ok(a.id
                .scope(async || VerenigingLogo::newest_not_rejected(a.id).await)
                .await?
                .map(|logo| logo.id))
        };
        // The vereniging's own documents, such as the ALV-overzicht, carry a waiting logo too.
        assert_eq!(for_documents().await?, Some(second));
        assert_eq!(approved_url(a.id).await?, Some(public.clone()));
        app.get(format!("/logos/{}/{second}", a.id)).await.assert_not_found();
        for reason in [json!({}), json!({ "reason": "" }), json!({ "reason": "x".repeat(501) })] {
            app.post(format!("/admin/logos/{second}/rejection"))
                .with_cookies_from(&support)
                .json(reason)
                .await
                .assert_invalid(&["reason"]);
        }
        app.post(format!("/admin/logos/{second}/rejection"))
            .with_cookies_from(&support)
            .json(json!({ "reason": "Het logo toont een merk van een ander." }))
            .await
            .assert_redirect_to("/admin/logos");
        assert_eq!(audited(AdminAction::LogoRejected).await?.len(), 1);
        let rejected =
            a.id.scope(async || VerenigingLogo::newest(a.id).await)
                .await?
                .expect("a logo");
        assert_eq!(rejected.decision, Some(LogoDecision::Rejected));
        assert_eq!(
            rejected.reason.as_deref(),
            Some("Het logo toont een merk van een ander.")
        );
        assert_eq!(
            approved_url(a.id).await?,
            Some(public.clone()),
            "the approved logo stays"
        );
        assert_eq!(
            for_documents().await?,
            Some(first),
            "a rejected logo never heads a document"
        );

        // The bestuur hears the rejection once.
        let queued = queue::fake();
        decision::send_due().await?;
        decision::send_due().await?;
        let pushed = queued.pushed::<DecisionMailing>();
        assert_eq!(pushed.len(), 1);
        let notice = pushed.first().map(|job| job.job().notice).expect("a job");
        let sent = mail::fake();
        app.job(DecisionMailing {
            notice,
            vereniging: a.id,
        })
        .await
        .assert_succeeded();
        sent.assert_sent_where::<DecisionMail>(|mail| {
            mail.html()
                .unwrap_or_default()
                .contains("Het logo toont een merk van een ander.")
        });

        // The sign-in list shows the approved logo once the vereniging has an issuer (#812).
        let idp = Idp::new();
        let _http = idp.fake(discovery());
        connect(app, a.id, &a.pen).await;
        let list = app.get("/sign-in/verenigingen").await;
        list.assert_ok();
        assert_eq!(list.json()[0]["logo"], json!(public));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_admin_user_reads_the_waiting_logos_and_no_other_logo(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_logo_reads", 4, &[], async |app| {
        let a = Cast::new(app, "A").await?;
        let waiting = uploaded(app, &a, 90).await?;
        let refused = db::using_connection(ADMIN_CONNECTION, async {
            db::query!("SELECT image FROM vereniging_logos").statement().await
        })
        .await
        .unwrap_err();
        assert!(refused.to_string().contains("permission denied"), "{refused}");
        let listed = db::using_connection(ADMIN_CONNECTION, async {
            db::query!("SELECT id FROM admin_logos").select_as::<i64>().await
        })
        .await?;
        assert_eq!(listed, [waiting]);

        Ok(())
    })
    .await
}
