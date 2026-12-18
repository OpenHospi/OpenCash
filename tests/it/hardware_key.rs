// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The requirement of a passkey that cannot be backed up for every role: the penningmeester's
//! switch, the refusal of a passkey that can be backed up and the sign-in that asks for one first.

use app::models::{
    AuditAction, AuditRecord, HardwareKeyMail, HardwareKeyNotice, Passkey, User, Vereniging, VerenigingId,
};
use laravel::db;
use laravel::mail;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};
use crate::sign_in::{Authenticator, UP, UV, enrolled, invited, signed_in};

/// The backup-eligible and backup-state flags of the authenticator data (WebAuthn Level 3, 6.1).
const BE: u8 = 0x08;
const BS: u8 = 0x10;

async fn count(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
        .await
}

async fn passkeys(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging.scope(async || Passkey::query().count().await).await
}

async fn require(vereniging: VerenigingId) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            db::query!("UPDATE verenigingen SET hardware_key_required = true WHERE id = {vereniging}")
                .update()
                .await
                .map(drop)
        })
        .await
}

/// Opens the passkeys page of a session and returns its props.
async fn page(app: &Application, session: &TestResponse) -> Value {
    json!(
        app.get("/account/passkeys")
            .with_cookies_from(session)
            .await
            .assert_inertia()
            .component("Account/Passkeys")
            .page()
            .props
            .clone()
    )
}

/// Adds a passkey with `flags` after a fresh sign-in with `held`.
async fn add(app: &Application, session: &TestResponse, held: &mut Authenticator, flags: u8) -> TestResponse {
    let props = page(app, session).await;
    held.counter += 1;
    let body = json!({
        "confirmation": held.get(&props["confirm"], UP | UV),
        "credential": Authenticator::new().create(&props["add"], flags),
        "name": "Sleutel",
    });

    app.post("/account/passkeys")
        .with_cookies_from(session)
        .json(body)
        .await
}

// NOTE: decision on #444 (2026-12-17): the penningmeester switches it, audited, with a notice to
// the bestuur.
#[laravel::test]
async fn the_penningmeester_switches_the_requirement_with_a_notice_to_the_bestuur(
    app: Application,
) -> laravel::Result<()> {
    let queue = queue::fake();
    let cast = Cast::new(&app, "Synthetica").await?;

    as_user(
        app.put("/settings/users/hardware-key").json(json!({ "on": true })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect();

    assert!(
        cast.id
            .scope(async || Vereniging::hardware_key_required(cast.id).await)
            .await?
    );
    assert_eq!(count(cast.id, AuditAction::HardwareKeyRequirementSwitched).await?, 1);
    let pushed = queue.pushed::<HardwareKeyNotice>();
    let mut recipients: Vec<i64> = pushed.iter().map(|job| job.job().recipient.into()).collect();
    recipients.sort_unstable();
    assert_eq!(recipients, [i64::from(cast.pen.id), i64::from(cast.bestuurslid.id)]);
    let payload = format!("{:?}", pushed[0].job());
    assert!(!payload.contains("example.test"), "ids only: {payload}");

    let mail = mail::fake();
    app.job(HardwareKeyNotice { ..*pushed[0].job() })
        .await
        .assert_succeeded();
    // NOTE: #608: the notice does not name the vereniging; it links to the own passkeys.
    mail.assert_sent_where::<HardwareKeyMail>(|sent| {
        let text = sent.text().unwrap_or_default();
        !text.contains("Synthetica") && text.contains("/account/passkeys")
    });

    let users = as_user(app.get("/settings/users"), cast.id, &cast.pen).await;
    let props = json!(users.assert_inertia().page().props.clone());
    assert_eq!(props["hardwareKey"], true);
    assert_eq!(props["can"]["configure"], true);

    Ok(())
}

#[laravel::test]
async fn no_other_role_switches_the_requirement(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let cast = Cast::new(&app, "Synthetica").await?;

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(
            app.put("/settings/users/hardware-key").json(json!({ "on": true })),
            cast.id,
            user,
        )
        .await
        .assert_forbidden();
    }

    assert!(
        !cast
            .id
            .scope(async || Vereniging::hardware_key_required(cast.id).await)
            .await?
    );
    assert_eq!(count(cast.id, AuditAction::HardwareKeyRequirementSwitched).await?, 0);
    queue.assert_not_pushed::<HardwareKeyNotice>();

    Ok(())
}

#[laravel::test]
async fn the_requirement_covers_every_role_and_no_member(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "Synthetica").await?;
    let needs = async |user: &User| cast.id.scope(async || Passkey::needs_hardware_key(user).await).await;

    assert!(!needs(&cast.pen).await?, "off until switched on");
    require(cast.id).await?;
    for user in [&cast.pen, &cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
        assert!(needs(user).await?);
    }
    assert!(!needs(&cast.lid).await?);

    Ok(())
}

// NOTE: ASVS 5.0 6.3.3 and the decision on #444: while it is on, a role holder registers only a
// passkey with BE = 0; the refusal is audited.
#[laravel::test]
async fn a_passkey_that_can_be_backed_up_is_refused_while_it_is_required(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let (session, mut first) = enrolled(&app, &link).await;
    require(vereniging).await?;

    let refused = add(&app, &session, &mut first, UP | UV | BE | BS).await;
    refused.assert_redirect_to("/account/passkeys");
    assert_eq!(passkeys(vereniging).await?, 1);
    assert_eq!(count(vereniging, AuditAction::SyncedPasskeyRefused).await?, 1);

    let eligible = add(&app, &refused, &mut first, UP | UV | BE).await;
    eligible.assert_redirect_to("/account/passkeys");
    assert_eq!(
        passkeys(vereniging).await?,
        1,
        "backup-eligible without a backup yet is refused too"
    );

    let added = add(&app, &eligible, &mut first, UP | UV).await;
    added.assert_redirect_to("/account/passkeys");
    assert_eq!(passkeys(vereniging).await?, 2);
    let listed = page(&app, &added).await;
    let bound: Vec<bool> = listed["passkeys"]
        .as_array()
        .expect("passkeys")
        .iter()
        .map(|passkey| passkey["deviceBound"] == true)
        .collect();
    assert_eq!(bound, [true, true]);
    assert_eq!(count(vereniging, AuditAction::SyncedPasskeyRefused).await?, 2);

    Ok(())
}

#[laravel::test]
async fn an_invited_role_enrols_no_passkey_that_can_be_backed_up(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    require(vereniging).await?;
    let enrol = async |flags: u8| {
        let page = app.get(&link).await;
        let options = page
            .assert_inertia()
            .component("Auth/Enrol")
            .prop("options")
            .cloned()
            .expect("options");
        let answer = Authenticator::new().create(&options, flags);
        app.post("/passkeys").with_cookies_from(&page).json(answer).await
    };

    enrol(UP | UV | BE | BS).await.assert_status(422).assert_guest();
    assert_eq!(passkeys(vereniging).await?, 0);
    assert_eq!(count(vereniging, AuditAction::SyncedPasskeyRefused).await?, 1);

    enrol(UP | UV)
        .await
        .assert_redirect_to("/recovery-codes")
        .assert_authenticated();
    assert_eq!(passkeys(vereniging).await?, 1);

    Ok(())
}

// NOTE: decision on #444 (2026-12-17): an existing synced passkey still signs in, then a hardware key
// comes first; once one is held, the synced passkey no longer counts.
#[laravel::test]
async fn a_role_with_only_a_synced_passkey_adds_a_hardware_key_first(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let page_of_link = app.get(&link).await;
    let options = page_of_link
        .assert_inertia()
        .component("Auth/Enrol")
        .prop("options")
        .cloned()
        .expect("options");
    let mut synced = Authenticator::new();
    let answer = synced.create(&options, UP | UV | BE | BS);
    app.post("/passkeys")
        .with_cookies_from(&page_of_link)
        .json(answer)
        .await
        .assert_redirect_to("/recovery-codes");
    require(vereniging).await?;

    synced.counter += 1;
    let session = signed_in(&app, "/v/synthetica", &synced, UP | UV | BE | BS).await;
    session.assert_authenticated();
    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/account/passkeys");
    assert_eq!(page(&app, &session).await["hardwareKeyDue"], true);

    let props = page(&app, &session).await;
    synced.counter += 1;
    let mut key = Authenticator::new();
    let body = json!({
        "confirmation": synced.get(&props["confirm"], UP | UV | BE | BS),
        "credential": key.create(&props["add"], UP | UV),
        "name": "YubiKey",
    });
    let added = app
        .post("/account/passkeys")
        .with_cookies_from(&session)
        .json(body)
        .await;
    added.assert_redirect_to("/account/passkeys");
    app.get("/home").with_cookies_from(&added).await.assert_ok();

    synced.counter += 1;
    signed_in(&app, "/v/synthetica", &synced, UP | UV | BE | BS)
        .await
        .assert_status(422)
        .assert_guest();
    assert_eq!(count(vereniging, AuditAction::SyncedPasskeyRefused).await?, 1);
    key.counter += 1;
    let signed = signed_in(&app, "/v/synthetica", &key, UP | UV).await;
    signed.assert_authenticated();
    app.get("/home").with_cookies_from(&signed).await.assert_ok();

    Ok(())
}
