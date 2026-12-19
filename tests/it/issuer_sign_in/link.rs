// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Linking the issuer's account to an account that signs in with a passkey, from Mijn account.

use app::mail::PasskeyNotice;
use app::models::PasskeyChange;

use super::*;
use crate::sign_in::{enrolled, invited};

const LINK: &str = "/account/issuer";

/// The founding penningmeester of a vereniging with the issuer connected, signed in with the passkey
/// of the invitation.
pub(crate) async fn founder(
    app: &Application,
    name: &str,
) -> laravel::Result<(VerenigingId, User, TestResponse, Authenticator)> {
    let (a, link) = invited(app, name).await?;
    let (session, passkey) = enrolled(app, &link).await;
    let pen = a.scope(async || User::query().first_or_fail().await).await?;
    connect(app, a, &pen).await;

    Ok((a, pen, session, passkey))
}

/// Opens the passkeys page and returns it with its sign-in challenge.
async fn page(app: &Application, session: &TestResponse) -> (TestResponse, Value) {
    let page = app.get("/account/passkeys").with_cookies_from(session).await;
    let confirm = page
        .assert_inertia()
        .prop("confirm")
        .cloned()
        .expect("the sign-in challenge");

    (page, confirm)
}

/// Signs in afresh with `passkey` and asks to link; returns the response.
async fn ask(app: &Application, session: &TestResponse, passkey: &mut Authenticator) -> TestResponse {
    let (page, confirm) = page(app, session).await;
    passkey.counter += 1;
    let body = json!({ "confirmation": passkey.get(&confirm, UP | UV) });
    app.post(LINK).with_cookies_from(&page).json(body).await
}

/// Asks to link and answers at the issuer as `sub`; returns the callback's response.
pub(crate) async fn linked(
    app: &Application,
    idp: &Idp,
    session: &TestResponse,
    passkey: &mut Authenticator,
    sub: &str,
) -> TestResponse {
    let start = ask(app, session, passkey).await;
    let request = authorization(&start);
    // NOTE: OIDC Core 1.0 section 3.1.2.1: `prompt=login` and `max_age=0` ask an active sign-in.
    assert_eq!(request["prompt"], "login");
    assert_eq!(request["max_age"], "0");
    idp.answer(idp.sign(&claims(sub, &request["nonce"])), info(sub, "pen@example.test"));
    let back = callback(app, &start, &format!("code=c7&state={}", request["state"])).await;
    back.assert_redirect_to("/account/passkeys");
    back
}

async fn subject_index(vereniging: VerenigingId, user: &User) -> laravel::Result<Option<Vec<u8>>> {
    vereniging
        .scope(async || Ok(User::find_or_fail(user.id).await?.issuer_subject_index))
        .await
}

async fn links(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::IssuerAccountLinked))
                .count()
                .await
        })
        .await
}

// NOTE: OIDC Core 1.0 section 5.7, ASVS 5.0 7.5.1 and 6.3.7; decision on #480 (2026-12-18): a passkey
// account links its issuer account after a fresh passkey sign-in and a fresh issuer sign-in.
#[laravel::test]
async fn a_passkey_user_links_the_issuer_account_from_mijn_account(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen, session, mut passkey) = founder(&app, "A").await?;
    let (shown, _) = page(&app, &session).await;
    assert_eq!(shown.assert_inertia().prop("issuerLink"), Some(&json!("open")));

    let queue = queue::fake();
    let back = linked(&app, &idp, &session, &mut passkey, "9001").await;
    let shown = app.get("/account/passkeys").with_cookies_from(&back).await;
    assert_eq!(shown.assert_inertia().page().flash["issuerLinked"], true);
    assert_eq!(shown.assert_inertia().prop("issuerLink"), Some(&json!("linked")));
    assert!(subject_index(a, &pen).await?.is_some());
    assert_eq!(links(a).await?, 1);
    let notices: Vec<_> = queue
        .pushed::<PasskeyNotice>()
        .iter()
        .map(|pushed| {
            let job = pushed.job();
            (job.user, job.recipient, job.change)
        })
        .collect();
    assert_eq!(notices, vec![(pen.id, pen.id, PasskeyChange::IssuerLinked)]);

    // The account now signs in through the issuer as that `sub`; one factor asks the passkey next.
    let signed_in = sign_in(&app, &idp, "9001", "pen@example.test").await;
    signed_in.assert_redirect_to("/sign-in/second-factor");

    // A second link is refused: the account has one.
    ask(&app, &back, &mut passkey).await.assert_not_found();
    assert_eq!(links(a).await?, 1);

    Ok(())
}

// NOTE: ASVS 5.0 6.8.1 and decision on #480: an issuer account another account holds is never
// linked a second time.
#[laravel::test]
async fn linking_an_issuer_account_another_account_holds_is_refused(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen, session, mut passkey) = founder(&app, "A").await?;
    join(&app, &idp, a, "1234", "lid@example.test")
        .await
        .assert_redirect_to("/home");
    let before = links(a).await?;

    let back = linked(&app, &idp, &session, &mut passkey, "1234").await;
    let shown = app.get("/account/passkeys").with_cookies_from(&back).await;
    assert_eq!(shown.assert_inertia().page().flash["issuer"], "other_account");
    assert_eq!(shown.assert_inertia().prop("issuerLink"), Some(&json!("open")));
    assert_eq!(subject_index(a, &pen).await?, None);
    assert_eq!(links(a).await?, before);

    Ok(())
}

// NOTE: ASVS 5.0 7.5.1: no link without a fresh passkey sign-in, and none without an issuer.
#[laravel::test]
async fn a_link_needs_a_fresh_passkey_sign_in_and_an_issuer(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen, session, _) = founder(&app, "A").await?;

    let (shown, _) = page(&app, &session).await;
    app.post(LINK)
        .with_cookies_from(&shown)
        .json(json!({}))
        .await
        .assert_status(422);
    let (shown, confirm) = page(&app, &session).await;
    let body = json!({ "confirmation": Authenticator::new().get(&confirm, UP | UV) });
    app.post(LINK)
        .with_cookies_from(&shown)
        .json(body)
        .await
        .assert_status(422);
    app.post(LINK).json(json!({})).await.assert_status(401);
    assert_eq!(subject_index(a, &pen).await?, None);

    // A vereniging without an issuer shows no link and answers none.
    let (b, link) = invited(&app, "B").await?;
    let (session_b, mut passkey_b) = enrolled(&app, &link).await;
    let (shown, _) = page(&app, &session_b).await;
    assert_eq!(shown.assert_inertia().prop("issuerLink"), Some(&Value::Null));
    ask(&app, &session_b, &mut passkey_b).await.assert_not_found();
    let pen_b = b.scope(async || User::query().first_or_fail().await).await?;
    assert_eq!(subject_index(b, &pen_b).await?, None);

    Ok(())
}
