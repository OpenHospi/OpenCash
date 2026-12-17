// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::middleware::SignedIn;
use app::models::{
    Account, AuditAction, AuditRecord, BtwPlicht, BtwStatus, FiscalSwitches, Grant, Role, User, Vereniging,
    VerenigingId,
};
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use laravel::time::civil::{Date, date};
use serde_json::json;

use crate::verenigingen::{assert_forbidden, member, vereniging};

const BTW: &str = "/settings/btw";

/// Sends `request` as `user`, signed in to `vereniging` just now.
async fn as_user(request: TestRequest, vereniging: VerenigingId, user: &User) -> TestResponse {
    let now = laravel::now().timestamp();
    let signed_in = SignedIn {
        vereniging,
        at: now,
        seen: now,
    };

    request
        .acting_as(user)
        .with_session(json!({ "signed_in": signed_in }))
        .from(BTW)
        .await
}

/// The numbers of the accounts the pickers and the chart offer on `on`.
async fn shown(on: Date) -> laravel::Result<Vec<String>> {
    Ok(Account::shown(on)
        .await?
        .into_iter()
        .map(|account| account.number)
        .collect())
}

fn has(shown: &[String], numbers: &[&str]) -> bool {
    numbers.iter().all(|number| shown.iter().any(|n| n == number))
}

fn has_none(shown: &[String], numbers: &[&str]) -> bool {
    numbers.iter().all(|number| shown.iter().all(|n| n != number))
}

async fn audited(action: AuditAction) -> laravel::Result<u64> {
    AuditRecord::query()
        .filter(AuditRecord::action.eq(action))
        .count()
        .await
}

const BTW_ACCOUNTS: [&str; 3] = ["1600", "1610", "4650"];
const VPB_ACCOUNTS: [&str; 2] = ["1650", "9200"];
const VOORRAAD_ACCOUNTS: [&str; 3] = ["3000", "3010", "7090"];
const BOEKVERKOOP_ACCOUNTS: [&str; 2] = ["7020", "8430"];

#[laravel::test]
async fn a_new_vereniging_shows_no_status_accounts(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;

    a.scope(async || {
        let shown = shown(date(2027, 1, 1)).await?;
        assert!(has(&shown, &["1000", "8000"]), "{shown:?}");
        for numbers in [
            &BTW_ACCOUNTS[..],
            &VPB_ACCOUNTS,
            &VOORRAAD_ACCOUNTS,
            &BOEKVERKOOP_ACCOUNTS,
        ] {
            assert!(has_none(&shown, numbers), "{numbers:?}");
        }

        Ok(())
    })
    .await
}

// NOTE: Wet OB 1968 art. 25a: under the KOR a vereniging files no aangifte, so its btw accounts
// hide like those of a vereniging without btw-plicht.
#[laravel::test]
async fn the_btw_status_shows_the_btw_accounts_from_its_ingangsdatum(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        BtwStatus::set(&pen, date(2027, 1, 1), BtwPlicht::BtwPlichtig).await?;
        BtwStatus::set(&pen, date(2027, 7, 1), BtwPlicht::Kor).await?;
        assert!(has_none(&shown(date(2026, 12, 31)).await?, &BTW_ACCOUNTS));
        assert!(has(&shown(date(2027, 1, 1)).await?, &BTW_ACCOUNTS));
        assert!(has(&shown(date(2027, 6, 30)).await?, &BTW_ACCOUNTS));
        assert!(has_none(&shown(date(2027, 7, 1)).await?, &BTW_ACCOUNTS));

        // A row on the same date replaces the one before.
        BtwStatus::set(&pen, date(2027, 7, 1), BtwPlicht::BtwPlichtig).await?;
        assert!(has(&shown(date(2027, 7, 1)).await?, &BTW_ACCOUNTS));
        BtwStatus::set(&pen, date(2028, 1, 1), BtwPlicht::NietBtwPlichtig).await?;
        assert!(has_none(&shown(date(2028, 1, 1)).await?, &BTW_ACCOUNTS));
        assert_eq!(BtwStatus::query().count().await?, 3);
        assert_eq!(audited(AuditAction::BtwStatusChanged).await?, 4);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_switches_show_the_vpb_voorraad_and_boekverkoop_accounts(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let today = date(2027, 1, 1);

    a.scope(async || {
        Vereniging::set_switches(
            &pen,
            FiscalSwitches {
                vpb_plichtig: true,
                voorraad: true,
                boekverkoop: false,
            },
        )
        .await?;
        let on = shown(today).await?;
        assert!(has(&on, &VPB_ACCOUNTS) && has(&on, &VOORRAAD_ACCOUNTS), "{on:?}");
        assert!(has_none(&on, &BOEKVERKOOP_ACCOUNTS));
        assert_eq!(audited(AuditAction::AccountChanged).await?, 0);

        // Boekverkoop enables its accounts, which start off in the default chart.
        Vereniging::set_switches(
            &pen,
            FiscalSwitches {
                boekverkoop: true,
                ..FiscalSwitches::default()
            },
        )
        .await?;
        let on = shown(today).await?;
        assert!(has(&on, &BOEKVERKOOP_ACCOUNTS), "{on:?}");
        assert!(has_none(&on, &VPB_ACCOUNTS) && has_none(&on, &VOORRAAD_ACCOUNTS));
        assert_eq!(audited(AuditAction::AccountChanged).await?, 2);

        Vereniging::set_switches(&pen, FiscalSwitches::default()).await?;
        assert!(has_none(&shown(today).await?, &BOEKVERKOOP_ACCOUNTS));
        // Turning it on again finds them enabled already.
        Vereniging::set_switches(
            &pen,
            FiscalSwitches {
                boekverkoop: true,
                ..FiscalSwitches::default()
            },
        )
        .await?;
        assert_eq!(audited(AuditAction::AccountChanged).await?, 2);
        assert_eq!(audited(AuditAction::FiscalSwitchesChanged).await?, 4);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn only_the_penningmeester_changes_the_status(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;

    let holders = a
        .scope(async || {
            let mut holders = Vec::new();
            for (name, grant) in [
                ("bestuurslid", Some(Grant::Bestuur)),
                (
                    "kas",
                    Some(Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    }),
                ),
                ("aspirant", Some(Grant::AspirantPenningmeester)),
                ("lid", None),
            ] {
                let user = member(name).await?;
                if let Some(grant) = grant {
                    Role::grant(&pen, user.id, grant).await?;
                }
                holders.push(user);
            }
            // A bestuurslid who may book still does not set the status.
            Role::set_may_book(&pen, holders[0].id, true).await?;
            for holder in &holders {
                assert_forbidden(BtwStatus::set(holder, date(2027, 1, 1), BtwPlicht::BtwPlichtig).await);
                assert_forbidden(Vereniging::set_switches(holder, FiscalSwitches::default()).await);
            }

            Ok(holders)
        })
        .await?;

    for holder in &holders {
        as_user(
            app.post(format!("{BTW}/status"))
                .form([("ingangsdatum", "2027-01-01"), ("status", "btw_plichtig")]),
            a,
            holder,
        )
        .await
        .assert_forbidden();
        as_user(
            app.put(BTW)
                .form([("vpb_plichtig", "1"), ("voorraad", "0"), ("boekverkoop", "0")]),
            a,
            holder,
        )
        .await
        .assert_forbidden();
    }

    // Another vereniging's penningmeester changes only that vereniging.
    as_user(
        app.post(format!("{BTW}/status"))
            .form([("ingangsdatum", "2027-01-01"), ("status", "btw_plichtig")]),
        b,
        &pen_b,
    )
    .await
    .assert_redirect_to(BTW);
    as_user(
        app.put(BTW)
            .form([("vpb_plichtig", "1"), ("voorraad", "1"), ("boekverkoop", "1")]),
        b,
        &pen_b,
    )
    .await
    .assert_redirect_to(BTW);
    a.scope(async || {
        assert_eq!(BtwStatus::query().count().await?, 0);
        let vereniging = Vereniging::find_or_fail(a).await?;
        assert!(!vereniging.vpb_plichtig && !vereniging.voorraad && !vereniging.boekverkoop);

        Ok(())
    })
    .await?;
    b.scope(async || {
        assert_eq!(BtwStatus::query().count().await?, 1);
        assert!(Vereniging::find_or_fail(b).await?.boekverkoop);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_section_shows_the_status_to_who_sees_the_settings(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bestuurslid, aspirant, kas, lid) = a
        .scope(async || {
            BtwStatus::set(&pen, date(2027, 1, 1), BtwPlicht::BtwPlichtig).await?;
            BtwStatus::set(&pen, date(2027, 7, 1), BtwPlicht::Kor).await?;
            let bestuurslid = member("bestuurslid").await?;
            Role::grant(&pen, bestuurslid.id, Grant::Bestuur).await?;
            let aspirant = member("aspirant").await?;
            Role::grant(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            let kas = member("kas").await?;
            Role::grant(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;

            Ok((bestuurslid, aspirant, kas, member("lid").await?))
        })
        .await?;

    for (user, can_edit) in [(&pen, true), (&bestuurslid, false), (&aspirant, false)] {
        as_user(app.get(BTW), a, user)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Settings/Btw")
            .has_count("statuses", 2)
            .equals("statuses.0", json!({ "ingangsdatum": "2027-07-01", "status": "kor" }))
            .equals(
                "switches",
                json!({ "vpbPlichtig": false, "voorraad": false, "boekverkoop": false }),
            )
            .equals("canEdit", can_edit);
    }
    for user in [&kas, &lid] {
        as_user(app.get(BTW), a, user).await.assert_forbidden();
    }
    app.get(BTW).await.assert_redirect_to("/sign-in");

    Ok(())
}

#[laravel::test]
async fn the_form_refuses_a_status_it_does_not_know(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    for (fields, field) in [
        (
            vec![("ingangsdatum", "2027-01-01"), ("status", "vrijgesteld")],
            "status",
        ),
        (vec![("ingangsdatum", ""), ("status", "kor")], "ingangsdatum"),
        (vec![("ingangsdatum", "1 januari"), ("status", "kor")], "ingangsdatum"),
    ] {
        as_user(app.post(format!("{BTW}/status")).form(fields), a, &pen)
            .await
            .assert_redirect_back_with_errors(&[field]);
    }
    assert_eq!(a.scope(async || BtwStatus::query().count().await).await?, 0);

    Ok(())
}
