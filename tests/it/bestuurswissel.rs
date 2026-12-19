// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bestuurswissel: the penningmeester records it with the date of the ALV, an account goes to a
//! new person through Overdragen, and Gebruikers en rollen warns below two people who can act.

use app::encryption;
use app::http::middleware::SignedIn;
use app::models::{AuditAction, Bestuurswissel, Invitation, RoleKind, User};
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::passkey_resets::{audited, state, with_passkeys};
use crate::roles::{Cast, as_user};
use crate::verenigingen::assert_forbidden;

const USERS: &str = "/settings/users";
const WISSEL: &str = "/settings/bestuurswissel";

fn handover_of(user: &User) -> String {
    format!("{USERS}/{}/passkey-reset", user.id)
}

fn prop(response: &TestResponse, path: &str) -> Value {
    response
        .assert_ok()
        .assert_inertia()
        .prop(path)
        .cloned()
        .unwrap_or(Value::Null)
}

// NOTE: owner decision on #853 (2026-12-19): only the penningmeester records the wissel, with the
// date of the ALV, and the record is audited.
#[laravel::test]
async fn the_penningmeester_records_a_bestuurswissel(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let other = Cast::new(&app, "B").await?;

    as_user(
        app.post(WISSEL).json(json!({ "alv_on": "2027-06-15" })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);
    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(WISSEL).json(json!({ "alv_on": "2027-06-16" })), cast.id, user)
            .await
            .assert_status(403);
    }

    let latest = cast.id.scope(async || Bestuurswissel::latest(cast.id).await).await?;
    assert_eq!(latest.map(|wissel| wissel.alv_on), Some(date(2027, 6, 15)));
    assert_eq!(audited(cast.id, AuditAction::BestuurswisselRecorded).await?.len(), 1);
    let page = as_user(app.get(USERS), cast.id, &cast.pen).await;
    assert_eq!(prop(&page, "wissel"), json!("2027-06-15"));
    // The other vereniging sees no wissel of A.
    let elsewhere = as_user(app.get(USERS), other.id, &other.pen).await;
    assert_eq!(prop(&elsewhere, "wissel"), Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_bestuurswissel_needs_the_date_of_the_alv(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;

    as_user(app.post(WISSEL).json(json!({})), cast.id, &cast.pen)
        .await
        .assert_invalid(&["alv_on"]);
    assert_eq!(audited(cast.id, AuditAction::BestuurswisselRecorded).await?.len(), 0);

    Ok(())
}

// NOTE: ASVS 5.0 6.5.6, 7.4.1, 6.4.6 and the owner decision on #853: Overdragen gives the account a
// new name and revokes everything the person before signed in with; the role stays.
#[laravel::test]
async fn overdragen_gives_an_account_to_a_new_person(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    with_passkeys(cast.id, &[&cast.bestuurslid]).await?;
    // The person before signs in through the issuer too.
    cast.id
        .scope(async || {
            let mut user = User::find_or_fail(cast.bestuurslid.id).await?;
            let record = encryption::record("users", user.id, "issuer_subject");
            update!(user {
                issuer_subject: Some(encryption::encrypt(cast.id, &record, b"https://idp.example.test\nold").await?),
                issuer_subject_index: Some(vec![7; 32]),
            })
            .await
        })
        .await?;
    // A session that signed in before the handover.
    let before = laravel::now().timestamp().minus(1.minutes());
    // The guard loads the user afresh on every request, as here.
    let old = async || -> laravel::Result<TestResponse> {
        let user = cast
            .id
            .scope(async || User::find_or_fail(cast.bestuurslid.id).await)
            .await?;
        Ok(app
            .get("/home")
            .acting_as(&user)
            .with_session(json!({
                "signed_in": SignedIn { vereniging: cast.id, at: before, seen: before }
            }))
            .await)
    };
    old().await?.assert_ok();

    as_user(
        app.post(handover_of(&cast.bestuurslid))
            .json(json!({ "name": "Nieuwe Voorzitter" })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);

    assert_eq!(
        state(cast.id, &cast.bestuurslid).await?,
        (0, 0, true, Some(RoleKind::Bestuur))
    );
    old().await?.assert_redirect_to("/sign-in");
    let (person, user, invitation) = cast
        .id
        .scope(async || {
            let user = User::find_or_fail(cast.bestuurslid.id).await?;
            let invitation = Invitation::query()
                .filter(Invitation::user_id.eq(user.id))
                .order_by(Invitation::id.desc())
                .first_or_fail()
                .await?;
            Ok((user.person().await?, user, invitation))
        })
        .await?;
    assert_eq!(person.name, "Nieuwe Voorzitter");
    assert_eq!(person.email, "bestuurslid@example.test");
    assert_eq!((user.issuer_subject, user.issuer_subject_index), (None, None));
    assert_eq!((invitation.sent_by, invitation.accepted_at), (Some(cast.pen.id), None));
    assert_eq!(audited(cast.id, AuditAction::AccountHandedOver).await?.len(), 1);
    assert_eq!(audited(cast.id, AuditAction::PasskeysReset).await?.len(), 0);

    Ok(())
}

// NOTE: owner decision on #853: an account without a passkey, such as one that signs in through
// the issuer only, can be handed over too.
#[laravel::test]
async fn overdragen_works_without_a_passkey(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;

    as_user(
        app.post(handover_of(&cast.kascommissie))
            .json(json!({ "name": "Nieuw Kascommissielid" })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);
    as_user(app.post(handover_of(&cast.aspirant)), cast.id, &cast.pen)
        .await
        .assert_invalid(&["role"]);
    // A blank name is no handover, so it asks a reset, which needs a passkey.
    as_user(
        app.post(handover_of(&cast.aspirant)).json(json!({ "name": "  " })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_invalid(&["role"]);

    assert_eq!(audited(cast.id, AuditAction::AccountHandedOver).await?.len(), 1);

    Ok(())
}

// NOTE: decision on #443, kept for Overdragen on #853: another person's penningmeester account
// goes over only when a second bestuurslid confirms; the name waits encrypted until then.
#[laravel::test]
async fn a_penningmeester_account_goes_over_after_a_second_bestuurslid(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let second = cast
        .id
        .scope(async || {
            let user = crate::verenigingen::member("tweede").await?;
            crate::verenigingen::give_role(&cast.pen, user.id, app::models::Grant::Bestuur).await?;
            Ok(user)
        })
        .await?;

    as_user(
        app.post(handover_of(&cast.pen))
            .json(json!({ "name": "Nieuwe Penningmeester" })),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_redirect_to(USERS);
    let page = as_user(app.get(USERS), cast.id, &second).await;
    let row = prop(&page, "people")
        .as_array()
        .and_then(|people| people.iter().find(|row| row["id"] == json!(cast.pen.id)).cloned())
        .unwrap_or(Value::Null);
    assert_eq!(row["handoverTo"], json!("Nieuwe Penningmeester"));
    assert_eq!(audited(cast.id, AuditAction::AccountHandedOver).await?.len(), 0);

    as_user(app.put(handover_of(&cast.pen)), cast.id, &second)
        .await
        .assert_redirect_to(USERS);

    let name = cast
        .id
        .scope(async || User::find_or_fail(cast.pen.id).await?.person().await)
        .await?
        .name;
    assert_eq!(name, "Nieuwe Penningmeester");
    assert_eq!(audited(cast.id, AuditAction::AccountHandedOver).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_and_the_bestuur_hand_an_account_over(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let other = Cast::new(&app, "B").await?;
    let body = json!({ "name": "Iemand Anders" });

    for user in [&cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(
            app.post(handover_of(&cast.bestuurslid)).json(body.clone()),
            cast.id,
            user,
        )
        .await
        .assert_status(403);
    }
    // A user of another vereniging is not found.
    as_user(
        app.post(handover_of(&other.bestuurslid)).json(body.clone()),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_status(404);
    // The own account goes over only after a fresh sign-in, here missing.
    as_user(app.post("/account/handover").json(body.clone()), cast.id, &cast.pen)
        .await
        .assert_invalid(&["credential"]);
    assert_forbidden(
        cast.id
            .scope(async || app::models::PasskeyReset::hand_over_own(&cast.lid, "Iemand").await)
            .await,
    );

    for vereniging in [cast.id, other.id] {
        assert_eq!(audited(vereniging, AuditAction::AccountHandedOver).await?.len(), 0);
    }

    Ok(())
}

// NOTE: owner decision on #853: the holder hands the own account over in one step.
#[laravel::test]
async fn the_holder_hands_the_own_account_over(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    with_passkeys(cast.id, &[&cast.bestuurslid]).await?;

    cast.id
        .scope(async || app::models::PasskeyReset::hand_over_own(&cast.bestuurslid, "Opvolger").await)
        .await?;

    assert_eq!(
        state(cast.id, &cast.bestuurslid).await?,
        (0, 0, true, Some(RoleKind::Bestuur))
    );
    let handovers = audited(cast.id, AuditAction::AccountHandedOver).await?;
    assert_eq!(handovers.len(), 1);
    assert_eq!(handovers[0].0, Some(cast.bestuurslid.id));

    Ok(())
}

// NOTE: owner decision on #853: a warning, never a block, below two people who hold the
// penningmeester or a bestuur role.
#[laravel::test]
async fn gebruikers_en_rollen_warns_below_two_people(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let page = as_user(app.get(USERS), cast.id, &cast.pen).await;
    assert_eq!(prop(&page, "tooFew"), json!(false));

    as_user(
        app.delete(format!("{USERS}/{}/role", cast.bestuurslid.id)),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);

    let page = as_user(app.get(USERS), cast.id, &cast.pen).await;
    assert_eq!(prop(&page, "tooFew"), json!(true));

    Ok(())
}
