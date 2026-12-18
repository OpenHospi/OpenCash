// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A vereniging where no role holder signs in: the notices at 12 and 18 months, the dormancy at 24
//! with a notice every year, and the sign-in that ends it (docs/ARCHITECTURE.md 4.11, "Inactief").

use app::encryption;
use app::http::handlers::language::Locale;
use app::listeners::note_role_sign_in;
use app::models::dormancy::{self, DormancyMail, DormancyMailing};
use app::models::{MollieConnection, User, Vereniging, VerenigingId};
use laravel::auth::events::LoggedIn;
use laravel::db;
use laravel::mail;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use serde_json::json;

use crate::declaraties::submit;
use crate::mollie::{GRANTED, connect, mollie, tokens, with_mollie};
use crate::roles::{Cast, as_user};
use crate::sign_in::{enrolled, invited};

/// Moves the clock to `hour` past midnight on `day` in the Netherlands, plus `seconds`.
fn at(app: &Application, day: Date, hour: i8, minute: i8, seconds: i8) -> laravel::Result<()> {
    app.travel_to(day.at(hour, minute, seconds, 0).in_tz("Europe/Amsterdam")?);
    Ok(())
}

async fn signed_in_on(vereniging: VerenigingId) -> laravel::Result<Date> {
    Ok(vereniging
        .scope(async || Vereniging::find_or_fail(vereniging).await)
        .await?
        .role_signed_in_on)
}

/// Signs `user` in as the framework does after a passkey or an issuer sign-in.
pub(crate) async fn sign_in(app: &Application, user: &User) -> laravel::Result<()> {
    app.listener(
        note_role_sign_in,
        LoggedIn {
            user: user.clone(),
            remember: false,
        },
    )
    .await
}

/// Switches the hardware key requirement as `user`, a change only the penningmeester may make.
async fn change(app: &Application, vereniging: VerenigingId, user: &User) -> TestResponse {
    as_user(
        app.put("/settings/users/hardware-key").json(json!({ "on": true })),
        vereniging,
        user,
    )
    .await
}

/// Asserts that `response` is the dormancy's refusal, not a role's.
fn assert_dormant(response: &TestResponse) {
    response.assert_forbidden();
    assert!(response.text().contains("24 months"), "{}", response.text());
}

// NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief", owner 2026-12-15): notices after 12 and 18 months
// without a role holder's sign-in, dormant and read-only after 24, then a notice every year.
#[laravel::test]
async fn the_notices_go_at_12_and_18_months_and_it_sleeps_at_24_with_a_notice_each_year(
    app: Application,
) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    let queue = queue::fake();
    at(&app, date(2027, 1, 15), 10, 0, 0)?;
    sign_in(&app, &a.pen).await?;
    sign_in(&app, &b.pen).await?;
    assert_eq!(signed_in_on(a.id).await?, date(2027, 1, 15));
    // B's penningmeester signs in on every day the run looks, so only A falls asleep.
    let tick = async || {
        sign_in(&app, &b.pen).await?;
        dormancy::run().await
    };
    let notices = || {
        let pushed = queue.pushed::<DormancyMailing>();
        assert!(pushed.iter().all(|job| job.job().vereniging == a.id), "B signs in");
        pushed.len()
    };

    at(&app, date(2028, 1, 14), 23, 59, 0)?;
    tick().await?;
    assert_eq!(notices(), 0, "11 months");
    at(&app, date(2028, 1, 15), 0, 0, 30)?;
    tick().await?;
    tick().await?;
    assert_eq!(notices(), 1, "12 months, once");

    at(&app, date(2028, 7, 14), 12, 0, 0)?;
    tick().await?;
    assert_eq!(notices(), 1);
    at(&app, date(2028, 7, 15), 12, 0, 0)?;
    tick().await?;
    assert_eq!(notices(), 2, "18 months");

    at(&app, date(2029, 1, 14), 23, 59, 0)?;
    tick().await?;
    assert_eq!(notices(), 2);
    change(&app, a.id, &a.pen).await.assert_redirect();
    at(&app, date(2029, 1, 15), 0, 0, 30)?;
    tick().await?;
    assert_eq!(notices(), 3, "24 months: dormant");
    for user in [&a.pen, &a.bestuurslid] {
        assert_dormant(&change(&app, a.id, user).await);
    }
    assert_dormant(&submit(&app, a.id, &a.lid, 1_250, 7).await);
    let home = as_user(app.get("/home"), a.id, &a.pen).await;
    home.assert_ok();
    assert_eq!(
        home.assert_inertia().prop("shell").map(|shell| &shell["banner"]),
        Some(&json!({ "kind": "dormant" }))
    );
    // Another vereniging works on.
    change(&app, b.id, &b.pen).await.assert_redirect();
    let home = as_user(app.get("/home"), b.id, &b.pen).await;
    assert_eq!(
        home.assert_inertia().prop("shell").map(|shell| &shell["banner"]),
        Some(&json!(null))
    );

    at(&app, date(2030, 1, 14), 12, 0, 0)?;
    tick().await?;
    assert_eq!(notices(), 3);
    at(&app, date(2030, 1, 15), 12, 0, 0)?;
    tick().await?;
    assert_eq!(notices(), 4, "every year after");

    // One sign-in by a role holder ends it, and the count starts again.
    at(&app, date(2030, 2, 1), 12, 0, 0)?;
    sign_in(&app, &a.kascommissie).await?;
    assert_eq!(signed_in_on(a.id).await?, date(2030, 2, 1));
    change(&app, a.id, &a.pen).await.assert_redirect();
    tick().await?;
    assert_eq!(notices(), 4);
    let steps: Vec<_> = queue
        .pushed::<DormancyMailing>()
        .iter()
        .map(|job| (job.job().since, job.job().months))
        .collect();
    assert_eq!(steps, [12, 18, 24, 36].map(|months| (date(2027, 1, 15), months)));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11: only a role holder's sign-in counts.
#[laravel::test]
async fn a_member_without_a_role_keeps_nothing_awake(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    at(&app, date(2027, 1, 15), 10, 0, 0)?;
    sign_in(&app, &a.pen).await?;
    at(&app, date(2029, 3, 1), 10, 0, 0)?;
    sign_in(&app, &a.lid).await?;
    assert_eq!(signed_in_on(a.id).await?, date(2027, 1, 15));
    assert_dormant(&submit(&app, a.id, &a.lid, 1_250, 7).await);

    Ok(())
}

// The framework's `login` dispatches the event on a real sign-in, here the first passkey.
#[laravel::test]
async fn a_passkey_sign_in_records_the_day(app: Application) -> laravel::Result<()> {
    at(&app, date(2029, 6, 3), 9, 0, 0)?;
    let (vereniging, link) = invited(&app, "Synthetica", "synthetica").await?;
    let _queue = queue::fake();
    let (enrolment, _) = enrolled(&app, &link).await;
    enrolment.assert_authenticated();

    assert_eq!(signed_in_on(vereniging).await?, date(2029, 6, 3));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3 and 4.11; #661: the notice goes to the penningmeester, the bestuur,
// the kascommissie and the role address, and names the vereniging, the last sign-in and the dormancy.
#[laravel::test]
async fn the_notice_goes_to_the_role_holders_and_the_role_address_and_says_when(
    app: Application,
) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    Cast::new(&app, "B").await?;
    let id = a.id;
    id.scope(async || {
        let sealed =
            encryption::encrypt(id, &format!("verenigingen/{id}/role_address"), b"bestuur@example.test").await?;
        db::query!("UPDATE verenigingen SET role_address = {sealed} WHERE id = {id}")
            .statement()
            .await
            .map(drop)
    })
    .await?;
    let name = id.scope(async || Vereniging::find_or_fail(id).await).await?.name;
    let mail = mail::fake();

    app.job(DormancyMailing {
        vereniging: a.id,
        since: date(2027, 1, 15),
        months: 18,
    })
    .await
    .assert_succeeded();

    let email = async |user: &User| id.scope(async || user.person().await).await.map(|person| person.email);
    let mut to = Vec::new();
    for user in [&a.pen, &a.bestuurslid, &a.kascommissie] {
        to.push(email(user).await?);
    }
    to.push("bestuur@example.test".to_owned());
    for email in &to {
        mail.assert_sent_where::<DormancyMail>(|sent| sent.has_to(email));
    }
    // Each holder once and the role address; another vereniging's bestuur hears nothing.
    mail.assert_sent_times::<DormancyMail>(to.len());
    mail.assert_sent_where::<DormancyMail>(|sent| {
        let html = sent.html().unwrap_or_default();
        sent.subject() == format!("Niemand met een rol logt in bij {name}")
            && html.contains(&format!("Sinds 2027-01-15 heeft niemand met een rol bij {name}"))
            && html.contains("vóór 2029-01-15")
            && ![":vereniging", ":since", ":dormant_on"]
                .iter()
                .any(|left| html.contains(left))
    });
    for user in [&a.aspirant, &a.lid] {
        let email = email(user).await?;
        assert!(
            mail.sent::<DormancyMail>().iter().all(|sent| !sent.has_to(&email)),
            "{email}"
        );
    }

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11 and #661: from 24 months the notice says since when the books read
// only, in the recipient's language.
#[laravel::test]
async fn the_dormant_notice_says_since_when_it_reads_only(_app: Application) -> laravel::Result<()> {
    let nl = mail::render(DormancyMail::new(Locale::Nl, "Synthetica", date(2027, 1, 15), 36)?)?;
    assert_eq!(nl.subject(), "De administratie van Synthetica is alleen-lezen");
    let html = nl.html().unwrap_or_default();
    assert!(html.contains("sinds 2029-01-15 alleen-lezen"), "{html}");
    assert!(
        html.contains("Sinds 2027-01-15 heeft niemand met een rol bij Synthetica"),
        "{html}"
    );
    let en = mail::render(DormancyMail::new(Locale::En, "Synthetica", date(2027, 1, 15), 12)?)?;
    assert_eq!(en.subject(), "Nobody with a role signs in at Synthetica");
    assert!(en.html().unwrap_or_default().contains("before 2029-01-15"));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11: a dormant vereniging's integrations stop; Mollie docs "Revoke
// tokens": the refresh token is revoked before it is forgotten.
#[laravel::test(app = with_mollie)]
async fn the_mollie_connection_ends_when_it_sleeps(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    {
        let _http = mollie(tokens(GRANTED));
        connect(&app, a.id, &a.pen).await;
    }
    let _queue = queue::fake();
    at(&app, date(2027, 1, 15), 10, 0, 0)?;
    sign_in(&app, &a.pen).await?;
    let connection = async || a.id.scope(async || MollieConnection::of(a.id).await).await;

    at(&app, date(2028, 7, 15), 12, 0, 0)?;
    dormancy::run().await?;
    assert!(connection().await?.is_some(), "18 months: still connected");
    let http = mollie(204);
    at(&app, date(2029, 1, 15), 12, 0, 0)?;
    dormancy::run().await?;
    assert!(connection().await?.is_none());
    http.assert_sent(|request| request.url() == "https://api.mollie.com/oauth2/tokens");

    Ok(())
}
