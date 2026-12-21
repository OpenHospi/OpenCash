// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The review queue of signups: the metadata of each signup and, on its page, who applied
//! (docs/ARCHITECTURE.md 4.1 and 4.3).

use super::*;
use app::encryption::KeyError;
use app::models::{Signup, SignupContact, VerenigingId};

use crate::signup::{found, kvk_answers, signed_up, signed_up_as};
use app::models::today;

#[laravel::test]
async fn the_review_reads_the_signup_and_who_applied(app: Application) -> laravel::Result<()> {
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
            assert!(vereniging.get("contact").is_none(), "the queue sends no sealed contact");
        }

        let show = app
            .get(format!("/admin/verenigingen/{}", first["id"]))
            .with_cookies_from(&support)
            .await;
        let page = show.assert_inertia();
        page.equals("vereniging.kind", "studievereniging");
        // NOTE: owner, 2026-12-21 (#1394): the review sees who applied and the general address.
        page.equals("contact.name", "Pen");
        page.equals("contact.email", "pen@example.test");
        page.equals("contact.role_address", "bestuur@example.test");
        assert!(page.prop("vereniging.contact").is_none(), "the page gets no ciphertext");

        Ok(())
    })
    .await
}

// NOTE: owner, 2026-12-21 (#1394) and tenant-isolation-and-encryption.md: the contact is sealed under
// the platform key, the admin reads it only through its view, the app only adds it, and it goes with
// the applicant's account and the vereniging.
#[laravel::test]
async fn the_contact_is_sealed_and_only_the_admin_view_reads_it(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_signup_contact", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.put("/admin/aanmeldingen/open")
            .with_cookies_from(&support)
            .json(json!({ "open": true }))
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        {
            let _kvk = kvk_answers(found());
            signed_up(app, "Synthetica", "pen@example.test", [203, 0, 113, 31])
                .await
                .assert_redirect_to("/recovery-codes");
        }
        let (id, sealed) = db::using_connection(ADMIN_CONNECTION, async {
            let row = db::query!("SELECT id, contact FROM admin_verenigingen WHERE contact IS NOT NULL")
                .select_one()
                .await?
                .expect("one sealed contact");
            Ok::<_, laravel::Error>((row.try_get::<i64>("id")?, row.try_get::<String>("contact")?))
        })
        .await?;
        assert!(sealed.starts_with("vault:v1:"), "sealed by Transit");
        for clear in ["Pen", "pen@example.test", "bestuur@example.test"] {
            assert!(!sealed.contains(clear), "no plaintext in the database");
        }
        let contact = SignupContact::open(VerenigingId::from(id), &sealed).await?;
        assert_eq!(contact.email, "pen@example.test");
        // A contact moved to another vereniging's row does not open there.
        let moved = SignupContact::open(VerenigingId::from(id + 1), &sealed)
            .await
            .unwrap_err();
        assert!(
            matches!(moved.downcast_ref::<KeyError>(), Some(KeyError::Undecryptable)),
            "{moved:?}"
        );

        // The admin user reads the table only through its view; the app's user only adds to it, so
        // no vereniging reads a contact back, its own or another's.
        let refused = db::using_connection(ADMIN_CONNECTION, async {
            db::transaction(async |tx| tx.query("SELECT * FROM signup_contacts").unprepared().await.map(drop)).await
        })
        .await
        .unwrap_err();
        assert!(refused.to_string().contains("permission denied"), "{refused}");
        for statement in [
            "SET LOCAL ROLE opencash; SELECT * FROM signup_contacts",
            "SET LOCAL ROLE opencash; UPDATE signup_contacts SET contact = 'x'",
            "SET LOCAL ROLE opencash; DELETE FROM signup_contacts",
        ] {
            let refused = db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop))
                .await
                .unwrap_err();
            assert!(
                refused.to_string().contains("permission denied"),
                "{statement}: {refused}"
            );
        }
        // The applicant's account takes the contact with it.
        let cascades = db::query!(
            "SELECT confdeltype::text FROM pg_constraint
              WHERE conrelid = 'signup_contacts'::regclass AND confrelid = 'users'::regclass"
        )
        .scalar::<String>()
        .await?;
        assert_eq!(cascades.as_deref(), Some("c"));

        Ok(())
    })
    .await
}

// NOTE: AVG art. 5 lid 1 onder c and e; owner decision of 2026-12-21 (#1439): the contact goes 30
// days after the approval or the rejection, and stays while the signup waits.
#[laravel::test]
async fn the_contact_goes_thirty_days_after_the_decision(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_signup_contact_erase", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.put("/admin/aanmeldingen/open")
            .with_cookies_from(&support)
            .json(json!({ "open": true }))
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        {
            let _kvk = kvk_answers(found());
            for (n, (name, email)) in [
                ("Synthetica", "pen@example.test"),
                ("Fictiva", "pen@fictiva.example.test"),
                ("Waitica", "pen@waitica.example.test"),
            ]
            .into_iter()
            .enumerate()
            {
                let address = format!("bestuur@{name}.example.test").to_lowercase();
                signed_up_as(
                    app,
                    n == 0,
                    (name, "Utrecht", &address),
                    email,
                    [203, 0, 113, 40 + n as u8],
                )
                .await
                .assert_redirect_to("/recovery-codes");
            }
        }
        let contacts = async || {
            db::using_connection(ADMIN_CONNECTION, async {
                db::query!("SELECT id FROM admin_verenigingen WHERE contact IS NOT NULL ORDER BY id")
                    .select_as::<(i64,)>()
                    .await
            })
            .await
            .map(|rows| rows.into_iter().map(|(id,)| id).collect::<Vec<_>>())
        };
        let [approved, rejected, waiting] = contacts().await?[..] else {
            panic!("three contacts");
        };
        db::using_connection(ADMIN_CONNECTION, async {
            db::transaction(async |_| {
                db::query!(
                    "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
                     VALUES ('synthetic-sub', 'bestuur', 'vereniging_approved', {approved})"
                )
                .statement()
                .await?;
                db::query!(
                    "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
                     VALUES ('synthetic-sub', 'bestuur', 'vereniging_rejected', {rejected})"
                )
                .statement()
                .await?;
                db::query!(
                    "INSERT INTO admin_audit_reasons (record_id, reason, note)
                     VALUES (currval('admin_audit_records_id_seq'), 'abuse', 'Synthetische toelichting.')"
                )
                .statement()
                .await
                .map(drop)
            })
            .await
        })
        .await?;
        let decided = today()?;

        app.travel_to(
            decided
                .checked_add(29.days())?
                .at(23, 59, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        assert_eq!(SignupContact::erase_decided().await?, 0, "kept the 29th day");
        assert_eq!(contacts().await?, [approved, rejected, waiting]);

        app.travel_to(
            decided
                .checked_add(30.days())?
                .at(0, 1, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        assert_eq!(SignupContact::erase_decided().await?, 2);
        assert_eq!(contacts().await?, [waiting], "an undecided signup keeps its contact");
        assert_eq!(SignupContact::erase_decided().await?, 0, "a second run erases nothing");

        app.travel_back();
        let show = app
            .get(format!("/admin/verenigingen/{approved}"))
            .with_cookies_from(&support)
            .await;
        assert!(
            show.assert_inertia().prop("contact").is_none_or(Value::is_null),
            "the page shows no contact"
        );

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

/// The queue entry of the signup named `name`.
async fn queued(app: &Application, support: &TestResponse, name: &str) -> Value {
    let queue = app.get("/admin/aanmeldingen").with_cookies_from(support).await;
    queue
        .assert_ok()
        .assert_inertia()
        .prop("pending")
        .and_then(Value::as_array)
        .and_then(|pending| pending.iter().find(|vereniging| vereniging["name"] == name).cloned())
        .expect("in the queue")
}

// NOTE: owner, 2026-12-20 (#1264): no automatic refusal; a signup without a KvK number that shares
// name and plaats, or the general address, with an administration or application is marked for the
// review, naming the match, and so is a signup with a number that matches one without.
#[laravel::test]
async fn a_signup_that_may_double_another_is_marked_for_the_review(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_signup_doubles", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.put("/admin/aanmeldingen/open")
            .with_cookies_from(&support)
            .json(json!({ "open": true }))
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        let _kvk = kvk_answers(found());
        let mark = |entry: &Value| (entry["duplicate_name"].clone(), entry["duplicate_on"].clone());

        signed_up_as(
            app,
            true,
            (
                "Studievereniging Synthetica",
                "Utrecht",
                "bestuur@synthetica.example.test",
            ),
            "een@example.test",
            [203, 0, 113, 41],
        )
        .await
        .assert_redirect_to("/recovery-codes");
        let first = queued(app, &support, "Studievereniging Synthetica").await;
        assert_eq!(
            mark(&first),
            (Value::Null, Value::Null),
            "the first signup doubles nothing"
        );

        // Case, diacritics and spaces differ; the name itself is the same.
        signed_up_as(
            app,
            false,
            ("studievereniging  SYNTHÉTICA", " utrecht", "ander@example.test"),
            "twee@example.test",
            [203, 0, 113, 42],
        )
        .await
        .assert_redirect_to("/recovery-codes");
        assert_eq!(
            mark(&queued(app, &support, "studievereniging  SYNTHÉTICA").await),
            (json!("Studievereniging Synthetica"), json!("name"))
        );

        // Another name, the same general address.
        signed_up_as(
            app,
            false,
            ("Dispuut Anders", "Leiden", "Bestuur@Synthetica.example.test"),
            "drie@example.test",
            [203, 0, 113, 43],
        )
        .await
        .assert_redirect_to("/recovery-codes");
        assert_eq!(
            mark(&queued(app, &support, "Dispuut Anders").await),
            (json!("Studievereniging Synthetica"), json!("address"))
        );

        // The same name in another plaats, with another address, is no double.
        signed_up_as(
            app,
            false,
            ("Studievereniging Synthetica", "Delft", "delft@example.test"),
            "vier@example.test",
            [203, 0, 113, 44],
        )
        .await
        .assert_redirect_to("/recovery-codes");
        let other = app
            .get("/admin/aanmeldingen")
            .with_cookies_from(&support)
            .await
            .assert_inertia()
            .prop("pending")
            .and_then(Value::as_array)
            .cloned()
            .expect("a queue")
            .into_iter()
            .find(|vereniging| vereniging["city"] == "Delft")
            .expect("in the queue");
        assert_eq!(mark(&other), (Value::Null, Value::Null));

        // The review page names the match and links to it.
        let second = queued(app, &support, "Dispuut Anders").await;
        app.get(format!("/admin/verenigingen/{}", second["id"]))
            .with_cookies_from(&support)
            .await
            .assert_inertia()
            .equals("vereniging.duplicate_of", first["id"].clone())
            .equals("vereniging.duplicate_on", "address");

        Ok(())
    })
    .await
}

// NOTE: owner, 2026-12-20 (#1264): a signup with a KvK number is marked when it matches one without.
#[laravel::test]
async fn a_signup_with_a_number_is_marked_when_it_matches_one_without(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_signup_doubles_kvk", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.put("/admin/aanmeldingen/open")
            .with_cookies_from(&support)
            .json(json!({ "open": true }))
            .await
            .assert_redirect_to("/admin/aanmeldingen");
        let _kvk = kvk_answers(found());

        signed_up_as(
            app,
            false,
            ("Dispuut Synthetica", "Groningen", "dispuut@example.test"),
            "een@example.test",
            [203, 0, 113, 51],
        )
        .await
        .assert_redirect_to("/recovery-codes");
        signed_up_as(
            app,
            true,
            ("Dispuut Synthetica", "Groningen", "bestuur@example.test"),
            "twee@example.test",
            [203, 0, 113, 52],
        )
        .await
        .assert_redirect_to("/recovery-codes");
        let entries = app
            .get("/admin/aanmeldingen")
            .with_cookies_from(&support)
            .await
            .assert_inertia()
            .prop("pending")
            .and_then(Value::as_array)
            .cloned()
            .expect("a queue");
        let with_number = entries
            .iter()
            .find(|vereniging| vereniging["kvk_check"] == "passed")
            .expect("the signup with a number");
        assert_eq!(with_number["duplicate_name"], "Dispuut Synthetica");
        assert_eq!(with_number["duplicate_on"], "name");

        Ok(())
    })
    .await
}
