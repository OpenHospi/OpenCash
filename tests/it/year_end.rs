// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The year end: the checklist people tick and the term of the jaarstukken (docs/ARCHITECTURE.md
//! 4.9 and 4.12).

use app::http::middleware::SignedIn;
use app::models::{
    AuditAction, AuditRecord, Boekjaar, BoekjaarId, BoekjaarState, CheckItem, ClosingReason, FiscalSwitches, Grant,
    User, Vereniging, VerenigingId, YearEndCheck,
};
use laravel::db;
use laravel::testing::TestRequest;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::json;

use crate::verenigingen::{accepted, give_role};

const PAGE: &str = "/jaarafsluiting";

/// Ticks every year-end point of the open boekjaar `boekjaar`, then closes it, which then needs
/// no reason.
pub(crate) async fn close_ticked(pen: &User, boekjaar: BoekjaarId) -> laravel::Result<()> {
    tick_all(pen, boekjaar).await?;
    Boekjaar::close(pen, boekjaar, None).await
}

/// Ticks every year-end point of the open boekjaar `boekjaar`.
pub(crate) async fn tick_all(pen: &User, boekjaar: BoekjaarId) -> laravel::Result<()> {
    for item in [
        CheckItem::Kasopname,
        CheckItem::Voorraadtelling,
        CheckItem::Debiteuren,
        CheckItem::OverlopendePosten,
        CheckItem::Afschrijvingen,
        CheckItem::Resultaatbestemming,
    ] {
        YearEndCheck::set(pen, boekjaar, item, true).await?;
    }

    Ok(())
}

/// Creates a vereniging whose first boekjaar starts on 1 September 2026, and returns its
/// penningmeester.
async fn vereniging(app: &Application) -> laravel::Result<(VerenigingId, User)> {
    app.command_args(["vereniging:create", "V", "Pen", "pen@example.test", "2026-09-01"])
        .await
        .assert_successful();
    let id = db::query!("SELECT last_value FROM verenigingen_id_seq")
        .scalar::<VerenigingId>()
        .await?
        .expect("a sequence has a value");
    let pen = id
        .scope(async || {
            let pen = User::query().first_or_fail().await?;
            accepted(pen.id).await?;
            Ok(pen)
        })
        .await?;

    Ok((id, pen))
}

/// Gives the vereniging a bestuurslid, an aspirant-penningmeester, a kascommissie member and a
/// member without a role, in that order.
async fn others(pen: &User) -> laravel::Result<Vec<User>> {
    pen.vereniging_id
        .scope(async || {
            let mut users = Vec::new();
            for (name, grant) in [
                ("bestuurslid", Some(Grant::Bestuur)),
                ("aspirant", Some(Grant::AspirantPenningmeester)),
                (
                    "kas",
                    Some(Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    }),
                ),
                ("lid", None),
            ] {
                let user = User::register(pen.vereniging_id, name, &format!("{name}@example.test")).await?;
                if let Some(grant) = grant {
                    give_role(pen, user.id, grant).await?;
                }
                users.push(user);
            }
            Ok(users)
        })
        .await
}

async fn first(pen: &User) -> laravel::Result<BoekjaarId> {
    pen.vereniging_id
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await
}

/// Sends `request` as `user`, signed in to their vereniging just now.
async fn as_user(request: TestRequest, user: &User) -> TestResponse {
    let now = laravel::now().timestamp();
    let signed_in = SignedIn {
        vereniging: user.vereniging_id,
        at: now,
        seen: now,
    };

    request
        .acting_as(user)
        .with_session(json!({ "signed_in": signed_in }))
        .from(PAGE)
        .await
}

async fn audited(pen: &User, action: AuditAction) -> laravel::Result<u64> {
    pen.vereniging_id
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
        .await
}

// NOTE: docs/ARCHITECTURE.md 4.12: every role that reads the books sees the year end; only the
// penningmeester ticks and closes (decision on #108, 2026-12-19).
#[laravel::test]
async fn every_ledger_role_reads_the_year_end_and_only_the_penningmeester_edits(
    app: Application,
) -> laravel::Result<()> {
    let (_, pen) = vereniging(&app).await?;
    let others = others(&pen).await?;

    for (user, can_edit) in [
        (&pen, true),
        (&others[0], false),
        (&others[1], false),
        (&others[2], false),
    ] {
        as_user(app.get(PAGE), user)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Jaarafsluiting/Show")
            .equals("boekjaar.label", "2026-2027")
            .equals("canEdit", can_edit)
            .equals("open", 5)
            .equals("checklist.teVerwerken", 0)
            .has_count("checklist.items", 5)
            .equals("checklist.items.0", json!({ "item": "kasopname", "ticked": false }));
    }
    as_user(app.get(PAGE), &others[3]).await.assert_forbidden();
    app.get(PAGE).await.assert_redirect_to("/sign-in");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12: the voorraadtelling is a point only for a vereniging with stock.
#[laravel::test]
async fn the_stock_count_is_a_point_only_with_stock(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app).await?;
    id.scope(async || {
        Vereniging::set_switches(
            &pen,
            FiscalSwitches {
                voorraad: true,
                ..FiscalSwitches::default()
            },
        )
        .await
    })
    .await?;

    as_user(app.get(PAGE), &pen)
        .await
        .assert_inertia()
        .has_count("checklist.items", 6)
        .equals("checklist.items.1.item", "voorraadtelling");

    Ok(())
}

#[laravel::test]
async fn the_penningmeester_ticks_and_unticks_a_point_and_both_are_audited(app: Application) -> laravel::Result<()> {
    let (_, pen) = vereniging(&app).await?;
    let boekjaar = first(&pen).await?;
    let others = others(&pen).await?;
    let tick = format!("{PAGE}/{boekjaar}/checklist/kasopname");

    for user in &others {
        as_user(app.put(&tick).form([("ticked", "true")]), user)
            .await
            .assert_forbidden();
    }
    as_user(app.put(&tick).form([("ticked", "true")]), &pen)
        .await
        .assert_redirect();
    // A second tick changes nothing and writes no second record.
    as_user(app.put(&tick).form([("ticked", "true")]), &pen)
        .await
        .assert_redirect();
    as_user(app.get(PAGE), &pen)
        .await
        .assert_inertia()
        .equals("checklist.items.0", json!({ "item": "kasopname", "ticked": true }))
        .equals("open", 4);
    assert_eq!(audited(&pen, AuditAction::YearEndCheckTicked).await?, 1);

    as_user(app.put(&tick).form([("ticked", "false")]), &pen)
        .await
        .assert_redirect();
    as_user(app.get(PAGE), &pen).await.assert_inertia().equals("open", 5);
    assert_eq!(audited(&pen, AuditAction::YearEndCheckUnticked).await?, 1);

    as_user(
        app.put(format!("{PAGE}/{boekjaar}/checklist/onbekend"))
            .form([("ticked", "true")]),
        &pen,
    )
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_closed_boekjaar_takes_no_tick(app: Application) -> laravel::Result<()> {
    let (_, pen) = vereniging(&app).await?;
    let boekjaar = first(&pen).await?;
    pen.vereniging_id.scope(async || tick_all(&pen, boekjaar).await).await?;
    as_user(app.post(format!("/settings/boekjaren/{boekjaar}/afsluiting")), &pen)
        .await
        .assert_redirect();

    as_user(
        app.put(format!("{PAGE}/{boekjaar}/checklist/kasopname"))
            .form([("ticked", "true")]),
        &pen,
    )
    .await
    .assert_not_found();

    Ok(())
}

// NOTE: tenant-isolation-and-encryption.md: a boekjaar of another vereniging is never reached.
#[laravel::test]
async fn another_verenigings_boekjaar_is_not_found(app: Application) -> laravel::Result<()> {
    let (_, pen) = vereniging(&app).await?;
    let (_, other) = vereniging(&app).await?;
    let theirs = first(&other).await?;

    as_user(app.get(format!("{PAGE}?boekjaar={theirs}")), &pen)
        .await
        .assert_not_found();
    as_user(
        app.put(format!("{PAGE}/{theirs}/checklist/kasopname"))
            .form([("ticked", "true")]),
        &pen,
    )
    .await
    .assert_not_found();
    as_user(
        app.post(format!("{PAGE}/{theirs}/verlenging"))
            .form([("until", "2028-06-30"), ("alv_on", "2028-02-01")]),
        &pen,
    )
    .await
    .assert_not_found();

    Ok(())
}

// NOTE: BW 2:48 lid 1: six months after the boekjaar unless the ALV extends; BW 2:25 lets the
// statuten shorten the term and never lengthen it.
#[laravel::test]
async fn the_term_is_six_months_or_shorter_by_the_statuten(app: Application) -> laravel::Result<()> {
    let (_, pen) = vereniging(&app).await?;
    let others = others(&pen).await?;
    let term = format!("{PAGE}/termijn");

    as_user(app.get(PAGE), &pen)
        .await
        .assert_inertia()
        .equals("term", json!({ "months": 6, "due": "2028-02-29", "extension": null }));

    for months in ["0", "7", ""] {
        as_user(app.put(&term).form([("months", months)]), &pen)
            .await
            .assert_invalid_messages(&[("months", "jaarstukkenMonths")]);
    }
    as_user(app.put(&term).form([("months", "4")]), &others[0])
        .await
        .assert_forbidden();
    as_user(app.put(&term).form([("months", "4")]), &pen)
        .await
        .assert_redirect();
    as_user(app.get(PAGE), &pen)
        .await
        .assert_inertia()
        .equals("term.months", 4)
        .equals("term.due", "2027-12-31");
    assert_eq!(audited(&pen, AuditAction::JaarstukkenTermSet).await?, 1);

    Ok(())
}

// NOTE: BW 2:48 lid 1, "behoudens verlenging van deze termijn door de algemene vergadering": the
// extension is recorded and never blocks.
#[laravel::test]
async fn an_alv_extension_moves_the_term(app: Application) -> laravel::Result<()> {
    let (_, pen) = vereniging(&app).await?;
    let others = others(&pen).await?;
    let boekjaar = first(&pen).await?;
    let extend = format!("{PAGE}/{boekjaar}/verlenging");

    as_user(
        app.post(&extend)
            .form([("until", "2028-02-29"), ("alv_on", "2028-01-15")]),
        &pen,
    )
    .await
    .assert_invalid_messages(&[("until", "extensionNotLater|2028-02-29")]);
    as_user(
        app.post(&extend)
            .form([("until", "2028-04-30"), ("alv_on", "2027-08-31")]),
        &pen,
    )
    .await
    .assert_invalid_messages(&[("alv_on", "alvOn")]);
    as_user(
        app.post(&extend)
            .form([("until", "2028-04-30"), ("alv_on", "2028-01-15")]),
        &others[0],
    )
    .await
    .assert_forbidden();

    as_user(
        app.post(&extend)
            .form([("until", "2028-04-30"), ("alv_on", "2028-01-15")]),
        &pen,
    )
    .await
    .assert_redirect();
    as_user(app.get(PAGE), &pen).await.assert_inertia().equals(
        "term",
        json!({ "months": 6, "due": "2028-04-30", "extension": { "until": "2028-04-30", "alvOn": "2028-01-15" } }),
    );
    assert_eq!(audited(&pen, AuditAction::JaarstukkenTermExtended).await?, 1);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-15): an unticked point warns at closing and is
// overridden with a reason, which is kept encrypted with an audit record.
#[laravel::test]
async fn open_points_close_the_boekjaar_only_with_a_reason(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app).await?;
    let boekjaar = first(&pen).await?;
    let closing = || app.post(format!("/settings/boekjaren/{boekjaar}/afsluiting"));

    for body in [json!({}), json!({ "reason": "   " })] {
        as_user(closing().json(body), &pen)
            .await
            .assert_invalid_messages(&[("reason", "yearEndOpen|5")]);
    }
    a.scope(async || {
        YearEndCheck::set(&pen, boekjaar, CheckItem::Kasopname, true).await?;
        assert_eq!(Boekjaar::find_or_fail(boekjaar).await?.state, BoekjaarState::Open);
        Ok(())
    })
    .await?;
    as_user(closing().json(json!({})), &pen)
        .await
        .assert_invalid_messages(&[("reason", "yearEndOpen|4")]);

    as_user(
        closing().json(json!({ "reason": "Synthetisch: de kascommissie telt de voorraad in januari" })),
        &pen,
    )
    .await
    .assert_redirect();
    a.scope(async || {
        assert_eq!(Boekjaar::find_or_fail(boekjaar).await?.state, BoekjaarState::Afgesloten);
        let kept = ClosingReason::query().get().await?;
        assert_eq!(kept.len(), 1);
        assert_eq!(
            (
                kept[0].boekjaar_id,
                kept[0].closed_by,
                kept[0].open_points,
                kept[0].mollie_difference
            ),
            (boekjaar, pen.id, 4, None)
        );
        let plain = b"Synthetisch: de kascommissie";
        assert!(
            !kept[0].reason.windows(plain.len()).any(|part| part == plain),
            "the reason is encrypted"
        );
        let actions: Vec<AuditAction> = AuditRecord::query()
            .get()
            .await?
            .into_iter()
            .map(|record| record.action)
            .collect();
        assert!(actions.contains(&AuditAction::YearEndPointsAccepted));
        assert!(!actions.contains(&AuditAction::MollieDifferenceAccepted));
        Ok(())
    })
    .await
}
