// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Inviting members from the Congressus member list (#709), against a Congressus the HTTP fake
//! plays with synthetic answers shaped as the Congressus API v30 document: the statuses and
//! filters, the members of one, the invitations within the limits, the roles and verenigingen
//! that may not.

use app::config::services::OpenBao;
use app::mail::{InvitationMail, SendInvitation};
use app::models::{Invitation, User, VerenigingId, VerenigingStatus};
use laravel::http::client::{self, Request};
use laravel::mail;
use laravel::model::update;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const KEY: &str = "SyntheticCongressusKey01";
const PAGE: &str = "/settings/users/congressus";
const MEMBERS: &str = "https://api.congressus.nl/v30/members";

fn page(data: Value) -> Value {
    json!({ "data": data, "has_next": false, "has_prev": false, "next_num": null, "prev_num": null, "total": 0 })
}

/// Fakes Congressus with two statuses, one saved filter and three members of status 1: one
/// without an address, one whose address is already a user's, and one new.
fn congressus() -> client::HttpFake {
    congressus_with(page(json!([
        { "id": 11, "first_name": "Noor", "primary_last_name_prefix": "van", "primary_last_name_main": "Dijk", "email": "noor@example.test" },
        { "id": 12, "first_name": "Sem", "primary_last_name_main": "Bakker", "email": null },
        { "id": 13, "first_name": "Pen", "primary_last_name_main": "Meester", "email": "PEN@example.test" },
    ])))
}

fn congressus_with(members: impl Into<client::FakeHandler>) -> client::HttpFake {
    let openbao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with("api.congressus.nl/v30/vat-categories*", page(json!([])))
        .with(
            "api.congressus.nl/v30/member-statuses*",
            page(json!([{ "id": 1, "name": "Lid" }, { "id": 2, "name": "Reünist" }])),
        )
        .with(
            "api.congressus.nl/v30/filters*",
            page(json!([{ "id": 7, "name": "Nieuwe leden" }])),
        )
        .with("api.congressus.nl/v30/members*", members)
}

async fn connect(app: &Application, vereniging: VerenigingId, pen: &User) {
    as_user(
        app.post("/integrations/congressus").json(json!({ "key": KEY })),
        vereniging,
        pen,
    )
    .await
    .assert_redirect_to("/settings/koppelingen/congressus");
}

async fn invite(app: &Application, vereniging: VerenigingId, actor: &User, members: &[i64]) -> TestResponse {
    as_user(
        app.post(PAGE).json(json!({ "status": 1, "members": members })),
        vereniging,
        actor,
    )
    .await
}

#[laravel::test]
async fn the_page_lists_the_members_of_a_status_and_marks_who_cannot_be_invited(
    app: Application,
) -> laravel::Result<()> {
    let http = congressus();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;

    let page = as_user(app.get(PAGE), a, &pen).await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/CongressusInvite")
        .has_count("statuses", 2)
        .has_count("filters", 1)
        .equals("members", Value::Null);
    http.assert_not_sent(|request: &Request| request.url().starts_with(MEMBERS));

    let listed = as_user(app.get(format!("{PAGE}?status=1")), a, &pen).await;
    listed
        .assert_ok()
        .assert_inertia()
        .equals("selection", json!({ "by": "status", "id": 1 }))
        .has_count("members", 3)
        .equals("members.0.name", "Noor van Dijk")
        .equals("members.0.known", false)
        .equals("members.1.name", "Pen Meester")
        .equals("members.1.known", true)
        .equals("members.2.email", Value::Null);
    http.assert_sent(|request: &Request| {
        request.url().starts_with(MEMBERS)
            && request.url().contains("status_id=1")
            && request.has_header("authorization", &format!("Bearer {KEY}"))
    });

    as_user(app.get(format!("{PAGE}?filter=7")), a, &pen).await.assert_ok();
    http.assert_sent(|request: &Request| request.url().starts_with(MEMBERS) && request.url().contains("filter_id=7"));

    Ok(())
}

// NOTE: owner decision on #709 (2026-12-18): OpenCash stores only the members it invites, and
// takes their names and addresses from Congressus, never from the request.
#[laravel::test]
async fn inviting_stores_only_the_chosen_new_members(app: Application) -> laravel::Result<()> {
    let _http = congressus();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let queue = queue::fake();
    let users = async || a.scope(async || User::query().count().await).await;
    let before = users().await?;

    // 99 is no member of the status; 12 has no address; 13 is the penningmeester already.
    invite(&app, a, &pen, &[11, 12, 13, 99])
        .await
        .assert_redirect_to(format!("{PAGE}?status=1"));

    assert_eq!(users().await?, before + 1);
    assert_eq!(queue.pushed::<SendInvitation>().len(), 1);
    let noor = a
        .scope(async || {
            let index = User::index_of_email(a, "noor@example.test").await?;
            User::query().filter(User::email_index.eq(index)).first().await
        })
        .await?
        .expect("Noor is invited");
    assert_eq!(a.scope(async || noor.person().await).await?.name, "Noor van Dijk");
    as_user(app.get(format!("{PAGE}?status=1")), a, &pen)
        .await
        .assert_inertia()
        .equals("members.0.known", true);

    Ok(())
}

// NOTE: Congressus API v30 OpenAPI, schema `Member`: the name is the primary and the additional
// last name, as Congressus's own `last_name` joins them, each after its nobility title; the
// secondary last name is no part of it.
#[laravel::test]
async fn a_name_joins_the_primary_and_additional_last_name_each_after_its_title(
    app: Application,
) -> laravel::Result<()> {
    let _http = congressus_with(page(json!([
        {
            "id": 21, "first_name": "Anna", "primary_last_name_prefix": "van", "primary_last_name_main": "Dijk",
            "additional_nobility_title": "jkvr.", "additional_last_name_prefix": "de", "additional_last_name_main": "Graaf",
            "secondary_last_name_prefix": "ter", "secondary_last_name_main": "Partner",
            "email": "anna@example.test",
        },
        {
            "id": 22, "first_name": "Bram", "nobility_title": "jhr.", "primary_last_name_main": "Stoop",
            "additional_nobility_title": null, "additional_last_name_prefix": null, "additional_last_name_main": null,
            "email": "bram@example.test",
        },
        { "id": 23, "first_name": "Cas", "primary_last_name_main": "Smit", "additional_last_name_main": "Kok", "email": null },
    ])));
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let _queue = queue::fake();

    as_user(app.get(format!("{PAGE}?status=1")), a, &pen)
        .await
        .assert_inertia()
        .equals("members.0.name", "Anna van Dijk jkvr. de Graaf")
        .equals("members.1.name", "Bram jhr. Stoop")
        .equals("members.2.name", "Cas Smit Kok");

    invite(&app, a, &pen, &[21, 22])
        .await
        .assert_redirect_to(format!("{PAGE}?status=1"));
    for (email, name) in [
        ("anna@example.test", "Anna van Dijk jkvr. de Graaf"),
        ("bram@example.test", "Bram jhr. Stoop"),
    ] {
        let user = a
            .scope(async || {
                let index = User::index_of_email(a, email).await?;
                User::query().filter(User::email_index.eq(index)).first().await
            })
            .await?
            .expect("invited");
        // `person` opens the name sealed under the vereniging's key; the users table refuses a name
        // that is not sealed.
        assert_eq!(a.scope(async || user.person().await).await?.name, name);
    }

    Ok(())
}

fn tight_limits() -> Application {
    app::testing::configure()
        .with_envs([
            ("INVITATION_LIMIT_PER_USER", "1"),
            ("INVITATION_LIMIT_FROM_CONGRESSUS", "2"),
        ])
        .create()
}

// NOTE: ASVS 5.0 2.4.1 and the decision on #709 (2026-12-18): the addresses come from the
// vereniging's own member administration, so a daily number per vereniging limits the mail, and
// the per-user hourly limit does not apply.
#[laravel::test(app = tight_limits)]
async fn mails_past_the_daily_number_wait_for_the_next_day(app: Application) -> laravel::Result<()> {
    let members: Vec<Value> = (1..=5)
        .map(|n| json!({ "id": n, "first_name": format!("Lid {n}"), "email": format!("lid{n}@example.test") }))
        .collect();
    let _http = congressus_with(page(Value::Array(members)));
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let queue = queue::fake();

    invite(&app, a, &pen, &[1, 2, 3])
        .await
        .assert_redirect_to(format!("{PAGE}?status=1"));
    invite(&app, a, &pen, &[4, 5])
        .await
        .assert_redirect_to(format!("{PAGE}?status=1"));

    let pushed = queue.pushed::<SendInvitation>();
    let now: Vec<bool> = pushed.iter().map(|job| job.delay() == 0.seconds()).collect();
    assert_eq!(now, [true, true, false, false, false]);
    let today = a.scope(async || app::models::today()).await?;
    let days = a
        .scope(async || {
            let invitations = Invitation::query().order_by(Invitation::id.asc()).get().await?;
            Ok(invitations
                .into_iter()
                .filter_map(|invitation| invitation.mailed_on)
                .collect::<Vec<_>>())
        })
        .await?;
    let tomorrow = today.tomorrow().expect("a date");
    let after = tomorrow.tomorrow().expect("a date");
    assert_eq!(days, [today, today, tomorrow, tomorrow, after]);
    as_user(app.get(format!("{PAGE}?status=1")), a, &pen)
        .await
        .assert_inertia()
        .equals("members.4.known", true);

    Ok(())
}

// NOTE: decision on #709 (2026-12-18): a mail held for a later day goes out only while the
// vereniging may still invite.
#[laravel::test(app = tight_limits)]
async fn a_held_mail_of_a_suspended_or_leaving_vereniging_never_goes_out(app: Application) -> laravel::Result<()> {
    let members: Vec<Value> = (1..=3)
        .map(|n| json!({ "id": n, "first_name": format!("Lid {n}"), "email": format!("lid{n}@example.test") }))
        .collect();
    let _http = congressus_with(page(Value::Array(members)));
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let queue = queue::fake();
    invite(&app, a, &pen, &[1, 2, 3])
        .await
        .assert_redirect_to(format!("{PAGE}?status=1"));
    let pushed = queue.pushed::<SendInvitation>();
    let held: Vec<SendInvitation> = pushed
        .iter()
        .filter(|job| job.delay() != 0.seconds())
        .map(|job| SendInvitation { ..*job.job() })
        .collect();
    assert_eq!(held.len(), 1);
    let today = a.scope(async || app::models::today()).await?;

    for change in ["suspended", "leaving", "active"] {
        a.scope(async || {
            let mut row = app::models::Vereniging::find_or_fail(a).await?;
            match change {
                "suspended" => update!(row {
                    status: VerenigingStatus::Suspended
                })
                .await
                .map(drop),
                "leaving" => update!(row {
                    status: VerenigingStatus::Active,
                    leaves_on: Some(today.yesterday()?)
                })
                .await
                .map(drop),
                _ => update!(row { leaves_on: None }).await.map(drop),
            }
        })
        .await?;
        let mail = mail::fake();
        app.job(SendInvitation { ..held[0] }).await.assert_succeeded();
        if change == "active" {
            mail.assert_sent::<InvitationMail>();
        } else {
            mail.assert_nothing_sent();
        }
    }

    Ok(())
}

#[laravel::test]
async fn a_pending_vereniging_invites_nobody_from_congressus(app: Application) -> laravel::Result<()> {
    let _http = congressus();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    a.scope(async || {
        let mut row = app::models::Vereniging::find_or_fail(a).await?;
        update!(row {
            status: VerenigingStatus::Pending
        })
        .await
        .map(drop)
    })
    .await?;
    let queue = queue::fake();

    invite(&app, a, &pen, &[11]).await.assert_forbidden();
    assert!(queue.pushed::<SendInvitation>().is_empty());

    Ok(())
}

#[laravel::test]
async fn only_who_may_invite_members_reaches_the_congressus_list(app: Application) -> laravel::Result<()> {
    let http = congressus();
    let cast = Cast::new(&app, "A").await?;
    connect(&app, cast.id, &cast.pen).await;
    let queue = queue::fake();

    as_user(app.get(PAGE), cast.id, &cast.bestuurslid).await.assert_ok();
    for (actor, offered) in [(&cast.pen, true), (&cast.bestuurslid, true), (&cast.aspirant, false)] {
        as_user(app.get("/settings/users"), cast.id, actor)
            .await
            .assert_inertia()
            .equals("congressus", offered);
    }
    for actor in [&cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.get(format!("{PAGE}?status=1")), cast.id, actor)
            .await
            .assert_forbidden();
        invite(&app, cast.id, actor, &[11]).await.assert_forbidden();
    }
    assert!(queue.pushed::<SendInvitation>().is_empty());
    http.assert_not_sent(|request: &Request| request.url().starts_with(MEMBERS));

    Ok(())
}

#[laravel::test]
async fn another_vereniging_never_uses_the_key_of_the_first(app: Application) -> laravel::Result<()> {
    let http = congressus();
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connect(&app, a, &pen_a).await;
    let queue = queue::fake();

    as_user(app.get("/settings/users"), b, &pen_b)
        .await
        .assert_inertia()
        .equals("congressus", false);
    as_user(app.get(format!("{PAGE}?status=1")), b, &pen_b)
        .await
        .assert_not_found();
    invite(&app, b, &pen_b, &[11]).await.assert_not_found();

    assert!(queue.pushed::<SendInvitation>().is_empty());
    http.assert_not_sent(|request: &Request| request.url().starts_with(MEMBERS));

    Ok(())
}

#[laravel::test]
async fn a_suspended_vereniging_invites_nobody_from_congressus(app: Application) -> laravel::Result<()> {
    let _http = congressus();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    a.scope(async || {
        let mut row = app::models::Vereniging::find_or_fail(a).await?;
        update!(row {
            status: VerenigingStatus::Suspended
        })
        .await
        .map(drop)
    })
    .await?;
    let queue = queue::fake();

    invite(&app, a, &pen, &[11]).await.assert_forbidden();
    assert!(queue.pushed::<SendInvitation>().is_empty());

    Ok(())
}

#[laravel::test]
async fn a_choice_needs_one_status_or_filter_and_a_member(app: Application) -> laravel::Result<()> {
    let _http = congressus();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;

    for body in [
        json!({ "members": [11] }),
        json!({ "status": 1, "filter": 7, "members": [11] }),
    ] {
        as_user(app.post(PAGE).json(body), a, &pen)
            .await
            .assert_invalid_messages(&[("members", "selection")]);
    }
    as_user(app.post(PAGE).json(json!({ "status": 1, "members": [] })), a, &pen)
        .await
        .assert_invalid_messages(&[("members", "members")]);

    Ok(())
}

#[laravel::test]
async fn an_unreachable_congressus_shows_why_and_invites_nobody(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = congressus();
        connect(&app, a, &pen).await;
    }
    let queue = queue::fake();
    for (answer, reason) in [
        (
            client::response()
                .status(401)
                .json(json!({ "message": "Your token has expired" })),
            "congressusExpired",
        ),
        (client::response().status(403).json(json!({})), "congressusRefused"),
        (
            client::response()
                .status(429)
                .header("Retry-After", "30")
                .json(json!({})),
            "congressusBusy",
        ),
        (client::response().status(500).json(json!({})), "congressusUnreachable"),
    ] {
        let _http = congressus_with(answer);
        // The gate holds the vereniging's requests back until the last `Retry-After` has passed.
        app.travel(1.minutes());
        as_user(app.get(format!("{PAGE}?status=1")), a, &pen)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("error", reason)
            .equals("members", Value::Null);
        invite(&app, a, &pen, &[11])
            .await
            .assert_invalid_messages(&[("members", reason)]);
    }
    assert!(queue.pushed::<SendInvitation>().is_empty());

    Ok(())
}
