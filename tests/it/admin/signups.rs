// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The review queue of signups: the metadata of each signup, and the applicant's name for a claim
//! only (docs/ARCHITECTURE.md 4.1 and 4.3).

use super::*;
use crate::signup::{found, kvk_answers, signed_up};

#[laravel::test]
async fn the_review_reads_the_signup_and_the_applicant_of_a_claim_only(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_signups", 4, &SIGN_IN, async |app| {
        {
            let _kvk = kvk_answers(found());
            signed_up(app, "Synthetica", "pen@example.test", [203, 0, 113, 30])
                .await
                .assert_redirect_to("/recovery-codes");
            signed_up(app, "Synthetica Nieuw", "nieuw@example.test", [203, 0, 113, 31])
                .await
                .assert_redirect_to("/recovery-codes");
        }
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        let queue = app.get("/admin").with_cookies_from(&support).await;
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
        let claim = signup("Synthetica Nieuw");
        assert_eq!(claim["kvk_check"], "in_use");
        for vereniging in &pending {
            assert!(vereniging.get("applicant").is_none(), "the queue names no applicant");
        }

        let show = |id: &Value| format!("/admin/verenigingen/{id}");
        app.get(show(&first["id"]))
            .with_cookies_from(&support)
            .await
            .assert_inertia()
            .equals("applicant", Value::Null);
        app.get(show(&claim["id"]))
            .with_cookies_from(&support)
            .await
            .assert_inertia()
            .equals("applicant", "Pen");

        Ok(())
    })
    .await
}
