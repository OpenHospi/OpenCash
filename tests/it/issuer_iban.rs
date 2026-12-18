// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The IBAN prefill from Congressus's `bank` scope: the switch, the scope a sign-in asks, the IBAN
//! kept at sign-in, the declaratie form it fills and the "nieuw IBAN" warning it spares.

use app::models::{AuditAction, AuditRecord, User, VerenigingId};
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::bank_import::iban;
use crate::declaraties::{last, submit};
use crate::issuer_sign_in::{
    CLIENT_ID, ISSUER, Idp, SECRET, accept_through_issuer, authorization, callback, claims, connect, discovery, info,
    invite, join, start,
};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const SWITCH: &str = "/settings/sign-in/iban-prefill";

/// A synthetic IBAN with a valid check number, the example of Congressus kennisbank 2637210.
const IBAN: &str = "NL91ABNA0417164300";

async fn switch(app: &Application, vereniging: VerenigingId, actor: &User, on: bool) -> TestResponse {
    as_user(app.put(SWITCH).json(json!({ "on": on })), vereniging, actor).await
}

/// Signs the joined member `1234` in through the vereniging's link, with `iban` as the userinfo's
/// `IBAN`.
async fn sign_in(app: &Application, idp: &Idp, iban: Value) -> TestResponse {
    let start = start(app, "lid@example.test").await;
    let request = authorization(&start);
    let mut userinfo = info("1234", "lid@example.test");
    userinfo["IBAN"] = iban;
    userinfo["BIC"] = json!("ABNANL2A");
    idp.answer(idp.sign(&claims("1234", &request["nonce"])), userinfo);
    let back = callback(app, &start, &format!("code=c1&state={}", request["state"])).await;
    back.assert_redirect_to("/home");
    back
}

/// The IBAN and holder the declaratie form of the signed-in member starts with.
async fn prefill(app: &Application, session: &TestResponse) -> Value {
    let page = app.get("/declaraties").with_cookies_from(session).await;
    page.assert_inertia().page().props["prefill"].clone()
}

async fn member(vereniging: VerenigingId) -> laravel::Result<User> {
    vereniging
        .scope(async || {
            Ok(User::query()
                .filter(User::issuer_subject_index.is_not_null())
                .first()
                .await?
                .expect("the member"))
        })
        .await
}

async fn audited(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<bool> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .exists()
                .await
        })
        .await
}

// NOTE: ASVS 5.0 10.2.3 and AVG art. 5 lid 1 onder c: `bank` is asked only while the switch is on.
#[laravel::test]
async fn the_bank_scope_is_asked_only_while_the_prefill_is_on(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let (_, link) = invite(&app, a, "lid@example.test").await?;

    assert_eq!(
        authorization(&accept_through_issuer(&app, &link).await)["scope"],
        "openid email profile"
    );
    switch(&app, a, &pen, true).await.assert_redirect();
    assert_eq!(
        authorization(&accept_through_issuer(&app, &link).await)["scope"],
        "openid email profile bank"
    );
    switch(&app, a, &pen, false).await.assert_redirect();
    assert_eq!(
        authorization(&accept_through_issuer(&app, &link).await)["scope"],
        "openid email profile"
    );
    assert!(audited(a, AuditAction::IbanPrefillOn).await?);
    assert!(audited(a, AuditAction::IbanPrefillOff).await?);

    Ok(())
}

#[laravel::test]
async fn the_iban_from_congressus_fills_the_declaratie_form_and_is_kept_encrypted(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    join(&app, &idp, a, "1234", "lid@example.test")
        .await
        .assert_redirect_to("/home");
    switch(&app, a, &pen, true).await.assert_redirect();

    let session = sign_in(&app, &idp, json!("nl91 abna 0417 1643 00")).await;

    // NOTE: Congressus kennisbank 2637210 gives no holder, so the member's own name fills it.
    assert_eq!(
        prefill(&app, &session).await,
        json!({ "iban": IBAN, "holder": "Lid Een" })
    );
    let kept = member(a).await?;
    let sealed = kept.issuer_iban.expect("the IBAN");
    assert!(!sealed.windows(IBAN.len()).any(|part| part == IBAN.as_bytes()));
    assert!(kept.issuer_iban_index.is_some());

    Ok(())
}

// NOTE: Congressus kennisbank 2637210 names `IBAN`; strict by default, anything else fills nothing.
#[laravel::test]
async fn an_iban_that_is_missing_or_does_not_parse_fills_nothing(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    join(&app, &idp, a, "1234", "lid@example.test")
        .await
        .assert_redirect_to("/home");
    switch(&app, a, &pen, true).await.assert_redirect();
    sign_in(&app, &idp, json!(IBAN)).await;

    for (case, iban) in [
        json!("NL00ABNA0417164300"),
        json!("not an iban"),
        json!(1234),
        Value::Null,
    ]
    .into_iter()
    .enumerate()
    {
        let session = sign_in(&app, &idp, iban).await;
        assert_eq!(prefill(&app, &session).await, Value::Null, "case {case}");
        let kept = member(a).await?;
        assert!(
            kept.issuer_iban.is_none() && kept.issuer_iban_index.is_none(),
            "case {case}"
        );
    }

    Ok(())
}

#[laravel::test]
async fn without_the_prefill_no_iban_is_kept_and_switching_off_removes_them(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    join(&app, &idp, a, "1234", "lid@example.test")
        .await
        .assert_redirect_to("/home");

    // Off: an issuer that sends an IBAN anyway fills nothing.
    let session = sign_in(&app, &idp, json!(IBAN)).await;
    assert_eq!(prefill(&app, &session).await, Value::Null);

    switch(&app, a, &pen, true).await.assert_redirect();
    sign_in(&app, &idp, json!(IBAN)).await;
    assert!(member(a).await?.issuer_iban.is_some());
    switch(&app, a, &pen, false).await.assert_redirect();
    let kept = member(a).await?;
    assert!(kept.issuer_iban.is_none() && kept.issuer_iban_index.is_none());

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_switches_the_prefill_of_a_congressus_issuer(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let cast = Cast::new(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connect(&app, cast.id, &cast.pen).await;

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        switch(&app, cast.id, actor, true).await.assert_forbidden();
    }
    // Another vereniging's penningmeester reaches only the own, which has no issuer.
    switch(&app, b, &pen_b, true).await.assert_not_found();
    assert!(!audited(cast.id, AuditAction::IbanPrefillOn).await?);
    let (_, link) = invite(&app, cast.id, "nieuw@example.test").await?;
    assert_eq!(
        authorization(&accept_through_issuer(&app, &link).await)["scope"],
        "openid email profile"
    );

    // A generic issuer has no `bank` scope to ask.
    as_user(
        app.put("/settings/sign-in/issuer").form([
            ("kind", "generic"),
            ("address", ISSUER),
            ("client_id", CLIENT_ID),
            ("client_secret", SECRET),
        ]),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect();
    switch(&app, cast.id, &cast.pen, true).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_switch_takes_only_a_boolean(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;

    // The framework reads "yes", "on" and "1" as true (laravel-rust 0.4 requests.md); anything else is refused.
    for body in [
        json!({}),
        json!({ "on": "maybe" }),
        json!({ "on": [true] }),
        json!({ "on": null }),
    ] {
        as_user(app.put(SWITCH).json(body), a, &pen)
            .await
            .assert_invalid(&["on"]);
    }
    assert!(!audited(a, AuditAction::IbanPrefillOn).await?);

    Ok(())
}

// NOTE: owner, 2026-12-18 (ARCHITECTURE 4.5): the member's IBAN from Congressus, the vereniging's own
// member administration, is no "nieuw IBAN"; any other IBAN still is.
#[laravel::test]
async fn the_members_iban_from_congressus_is_not_a_new_iban(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    join(&app, &idp, a, "1234", "lid@example.test")
        .await
        .assert_redirect_to("/home");
    switch(&app, a, &pen, true).await.assert_redirect();
    sign_in(&app, &idp, json!(iban(7))).await;
    let lid = member(a).await?;

    submit(&app, a, &lid, 1250, 7).await.assert_redirect();
    assert!(!last(a).await?.new_iban);
    submit(&app, a, &lid, 1250, 8).await.assert_redirect();
    assert!(last(a).await?.new_iban);

    Ok(())
}
