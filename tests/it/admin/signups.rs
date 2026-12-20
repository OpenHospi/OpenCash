// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The review queue of signups: the metadata of each signup, without the applicant's name
//! (docs/ARCHITECTURE.md 4.1 and 4.3).

use super::*;
use app::models::Signup;

use crate::signup::{found, kvk_answers, signed_up};

#[laravel::test]
async fn the_review_reads_the_signup_without_the_applicant(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_signups", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.put("/admin/aanmeldingen/open")
            .with_cookies_from(&support)
            .json(json!({ "open": true }))
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        {
            let _kvk = kvk_answers(found());
            signed_up(app, "Synthetica", "pen@example.test", [203, 0, 113, 30])
                .await
                .assert_redirect_to("/recovery-codes");
        }
        let queue = app.get("/admin/aanmeldingen").with_cookies_from(&support).await;
        let page = queue.assert_ok().assert_inertia();
        let pending = page
            .prop("pending")
            .and_then(Value::as_array)
            .cloned()
            .expect("a queue");
        let signup = |name: &str| {
            pending
                .iter()
                .find(|vereniging| vereniging["name"] == name)
                .cloned()
                .expect("in the queue")
        };
        let first = signup("Synthetica");
        assert_eq!(first["kvk_check"], "passed");
        assert_eq!(first["city"], "Utrecht");
        assert_eq!(first["sign_in"], "passkey");
        assert_eq!(first["email_domain"], "example.test");
        assert_eq!(first["board_role"], "secretaris");
        assert_eq!(first["fast_lane"], false);
        assert_eq!(first["kind"], "studievereniging");
        assert_eq!(first["btw_plichtig"], false);
        for vereniging in &pending {
            assert!(vereniging.get("applicant").is_none(), "the queue names no applicant");
        }

        let show = app
            .get(format!("/admin/verenigingen/{}", first["id"]))
            .with_cookies_from(&support)
            .await;
        let page = show.assert_inertia();
        page.equals("vereniging.kind", "studievereniging");
        assert!(page.prop("applicant").is_none(), "the review names no applicant");

        Ok(())
    })
    .await
}

// NOTE: owner, 2026-12-20 (#1159): the team opens and closes the signup on the dashboard; every
// change is an admin audit record, and no other user can change the switch.
#[laravel::test]
async fn the_team_opens_and_closes_the_signup(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_signup_switch", 4, &SIGN_IN, async |app| {
        let switch = async |open: bool, from: Option<&TestResponse>| {
            let request = app.put("/admin/aanmeldingen/open");
            let request = match from {
                Some(session) => request.with_cookies_from(session),
                None => request,
            };
            request.json(json!({ "open": open })).await
        };
        let soon = async || {
            app.get("/aanmelden")
                .await
                .assert_inertia()
                .component("Site/SignupSoon");
        };

        assert!(!Signup::are_open().await?);
        switch(true, None).await.assert_redirect_to("/admin/sign-in");
        assert!(!Signup::are_open().await?, "a guest opens nothing");
        soon().await;

        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        let queue = app.get("/admin/aanmeldingen").with_cookies_from(&support).await;
        queue.assert_inertia().equals("signupsOpen", false);
        switch(true, Some(&support))
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        switch(true, Some(&support))
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        assert!(Signup::are_open().await?);
        app.get("/aanmelden").await.assert_inertia().component("Auth/Signup");
        for page in ["/", "/over", "/prijzen", "/juridisch/gebruiksvoorwaarden"] {
            app.get(page).await.assert_inertia().equals("signupsOpen", true);
        }
        let opened = audited(AdminAction::SignupsOpened).await?;
        assert_eq!(opened.len(), 1, "switching to the same state records nothing");
        assert_eq!(opened[0].actor, SUPPORTER.sub);
        assert_eq!(opened[0].role, AdminRole::Support);
        assert_eq!(opened[0].vereniging_id, None);

        let board = signed_in(app, &google, &BOARD_MEMBER).await;
        switch(false, Some(&board))
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        assert!(!Signup::are_open().await?);
        soon().await;
        let closed = audited(AdminAction::SignupsClosed).await?;
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].actor, BOARD_MEMBER.sub);

        // The switch moves only with an admin audit record: neither the app's user nor the admin
        // user can write the row itself.
        let update = "UPDATE platform_settings SET signups_open = true";
        let as_app = db::transaction(async |tx| {
            tx.query("SET LOCAL ROLE opencash; UPDATE platform_settings SET signups_open = true")
                .unprepared()
                .await
                .map(drop)
        })
        .await;
        let as_admin = db::using_connection(ADMIN_CONNECTION, async {
            db::transaction(async |tx| tx.query(update).unprepared().await.map(drop)).await
        })
        .await;
        for refused in [as_app, as_admin] {
            let refused = refused.expect_err("only the audit record moves the switch");
            assert!(refused.to_string().contains("permission denied"), "{refused}");
        }
        assert!(!Signup::are_open().await?);

        Ok(())
    })
    .await
}
