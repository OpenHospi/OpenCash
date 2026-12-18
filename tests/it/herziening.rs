// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{
    Account, Asset, AuditAction, AuditRecord, Boekjaar, BtwPlicht, BtwStatus, Grant, HerzieningRatio, JournalEntry,
    NewEntry, NewLine, ProRata, Ratios, User, VerenigingId,
};
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::Side;
use serde_json::json;

use super::assets::{algemeen, line_of, purchase, session};
use super::journal::{SOURCE, account, line};
use super::verenigingen::{give_role, member, vereniging};

const REPORT: &str = "/rapporten/herziening";
const RATIO: &str = "/rapporten/herziening/verhouding";

// NOTE: besluit BWBR0044485 §3.3.4.2: the pro rata is a percentage rounded up to whole percents,
// so 2/3 is 67 where the Belastingdienst's own example deducts an unrounded 2/3.
#[test]
fn the_pro_rata_rounds_up_to_a_whole_percent() {
    let ratio = |taxed, exempt| ProRata { taxed, exempt }.percentage();
    assert_eq!(ratio(200_000, 100_000), Some(67));
    assert_eq!(ratio(1, 999), Some(1));
    assert_eq!(ratio(999, 1), Some(100));
    assert_eq!(ratio(50, 50), Some(50));
    assert_eq!(ratio(0, 100), Some(0));
    assert_eq!(ratio(100, 0), Some(100));
    assert_eq!(ratio(0, 0), None);
    assert_eq!(ratio(-100, 300), None);
    assert_eq!(ratio(i64::MAX, i64::MAX), Some(50));
}

/// A btw-plichtig vereniging that sold 2 000 euro at the bar under rubriek 1a, received 1 000
/// euro of deelnemersbijdragen on 8100 without a btw-code and 500 euro of contributie on 8000.
async fn with_omzet(app: &Application) -> laravel::Result<(VerenigingId, User)> {
    let (a, pen) = vereniging(app, "A").await?;
    a.scope(async || {
        BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
        let bank = account("1100").await?;
        let lines = vec![
            NewLine {
                btw_code: Some("1a".to_owned()),
                ..line(account("8400").await?, Side::Credit, 200_000)
            },
            line(account("8100").await?, Side::Credit, 100_000),
            line(account("8000").await?, Side::Credit, 50_000),
            line(bank, Side::Debit, 350_000),
        ];
        JournalEntry::post(
            &pen,
            SOURCE,
            NewEntry::new(date(2026, 10, 1), "Omzet".to_owned(), lines)?,
        )
        .await?;
        Ok(())
    })
    .await?;

    Ok((a, pen))
}

#[laravel::test]
async fn the_pro_rata_counts_only_the_accounts_marked_vrijgesteld(app: Application) -> laravel::Result<()> {
    let (a, pen) = with_omzet(&app).await?;

    app.get(REPORT)
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("proRata.taxed", 200_000)
        .equals("proRata.exempt", 0)
        .equals("proRata.percentage", 100);
    let deelnemers = a.scope(async || account("8100").await).await?;
    app.patch(format!("/accounts/{deelnemers}"))
        .acting_as(&pen)
        .with_session(session(a))
        .from("/settings/rekeningschema")
        .json(json!({ "vrijgesteld": true }))
        .await
        .assert_redirect_back_without_errors();
    assert!(
        a.scope(async || Account::find_or_fail(deelnemers).await)
            .await?
            .vrijgesteld
    );
    app.get(REPORT)
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("proRata.exempt", 100_000)
        .equals("proRata.percentage", 67)
        .equals("canSet", true)
        .has_count("ratios", 0);

    Ok(())
}

#[laravel::test]
async fn a_ratio_off_the_proposal_needs_a_reason(app: Application) -> laravel::Result<()> {
    let (a, pen) = with_omzet(&app).await?;
    let boekjaar = a.scope(async || Boekjaar::query().first_or_fail().await).await?.id;
    let set = |percentage: i64, reason: Option<&str>| {
        app.put(RATIO)
            .acting_as(&pen)
            .with_session(session(a))
            .from(REPORT)
            .json(json!({ "boekjaar": boekjaar, "basis": "omzet", "percentage": percentage, "reason": reason }))
    };

    set(100, None).await.assert_redirect_back_without_errors();
    set(60, None)
        .await
        .assert_invalid_messages(&[("reason", "ratioReason")]);
    set(60, Some("  "))
        .await
        .assert_invalid_messages(&[("reason", "ratioReason")]);
    set(101, Some("x"))
        .await
        .assert_invalid_messages(&[("percentage", "ratioPercentage")]);
    set(60, Some("De bar draait ook voor de sportlessen."))
        .await
        .assert_redirect_back_without_errors();
    app.put(RATIO)
        .acting_as(&pen)
        .with_session(session(a))
        .from(REPORT)
        .json(json!({ "boekjaar": boekjaar, "basis": "onroerend", "percentage": 40 }))
        .await
        .assert_invalid_messages(&[("reason", "ratioReason")]);

    app.get(REPORT)
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("ratios", 1)
        .equals("ratios.0.percentage", 60)
        .equals("ratios.0.proposed", 100)
        .equals("ratios.0.reason", "De bar draait ook voor de sportlessen.");
    a.scope(async || {
        let ratio = HerzieningRatio::query().first_or_fail().await?;
        let audited = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::HerzieningRatioSet))
            .count()
            .await?;
        assert_eq!(
            (ratio.percentage, audited),
            (60, 2),
            "one row, an audit record per change"
        );
        Ok(())
    })
    .await
}

#[laravel::test]
async fn only_the_penningmeester_of_the_vereniging_sets_a_ratio(app: Application) -> laravel::Result<()> {
    let (a, pen) = with_omzet(&app).await?;
    let (b, other) = vereniging(&app, "B").await?;
    let (boekjaar, kascommissie, lid) = a
        .scope(async || {
            let kascommissie = member("kas").await?;
            give_role(
                &pen,
                kascommissie.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 9, 1),
                },
            )
            .await?;
            Ok((
                Boekjaar::query().first_or_fail().await?.id,
                kascommissie,
                member("lid").await?,
            ))
        })
        .await?;
    let body = json!({ "boekjaar": boekjaar, "basis": "omzet", "percentage": 100 });

    app.get(REPORT)
        .acting_as(&kascommissie)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("canSet", false);
    for user in [&kascommissie, &lid] {
        app.put(RATIO)
            .acting_as(user)
            .with_session(session(a))
            .from(REPORT)
            .json(body.clone())
            .await
            .assert_status(403);
    }
    app.get(REPORT)
        .acting_as(&lid)
        .with_session(session(a))
        .await
        .assert_status(403);
    app.put(RATIO)
        .acting_as(&other)
        .with_session(session(b))
        .from(REPORT)
        .json(body)
        .await
        .assert_status(404);
    assert_eq!(a.scope(async || HerzieningRatio::query().count().await).await?, 0);

    Ok(())
}

// NOTE: UB OB 1968 art. 11 lid 4 and art. 13 lid 1: a movable asset is herzien on the omzet ratio,
// an onroerende zaak on its werkelijk gebruik; without its ratio a row shows no figures.
#[laravel::test]
async fn the_herziening_takes_the_ratio_of_the_assets_basis(app: Application) -> laravel::Result<()> {
    let (a, pen) = with_omzet(&app).await?;
    let body = a
        .scope(async || {
            let entry = purchase(&pen, date(2026, 10, 5), 120_000).await?;
            Ok(
                json!({ "line": line_of(&entry, "0100").await?, "name": "Geluidsinstallatie",
                       "kind": "roerende_zaak", "kostenplaats": algemeen().await?, "life": 5, "residual": 0,
                       "btw": 21_000, "btw_deducted": 21_000 }),
            )
        })
        .await?;
    app.post("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(body)
        .await
        .assert_redirect_back_without_errors();

    a.scope(async || {
        let first = Boekjaar::query().first_or_fail().await?;
        let next = Boekjaar {
            starts_on: date(2027, 9, 1),
            ends_on: date(2028, 8, 31),
            ..first
        };
        let next = &next;
        let row = |ratios| async move {
            let (_, rows) = Asset::herziening(a, next, ratios).await?;
            Ok::<_, laravel::Error>(rows.into_iter().next().expect("the asset is in its term").figures)
        };
        let onroerend = Ratios {
            omzet: None,
            onroerend: Some(60),
        };
        assert_eq!(row(onroerend).await?, None);
        let figures = row(Ratios {
            omzet: Some(60),
            onroerend: None,
        })
        .await?
        .expect("figures under the omzet ratio");
        // A fifth of 210 euro is 42; 60 percent allows 25.20, beyond the tolerance of 4.20.
        assert_eq!(
            (figures.share, figures.allowed, figures.herziening),
            (4_200, 2_520, -1_680)
        );
        Ok(())
    })
    .await
}
