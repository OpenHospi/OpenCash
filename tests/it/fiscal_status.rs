// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::middleware::SignedIn;
use app::models::{
    Account, AuditAction, AuditRecord, BtwAangifte, BtwPlicht, BtwStatus, FiscalSwitches, Grant, JournalEntry,
    NewEntry, NewLine, Role, User, Vereniging, VerenigingId,
};
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use laravel::time::civil::{Date, date};
use opencash_money::{Amount, Side, Signed};
use serde_json::json;

use crate::tax_numbers::{known, vies};
use crate::verenigingen::{assert_forbidden, give_role, member, vereniging};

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

/// Moves `cents` from the bank (1100) to the btw to claim (1600) on `on`, or back for a negative
/// amount.
async fn claim(pen: &User, on: Date, cents: i64) -> laravel::Result<()> {
    let id = async |number: &str| -> laravel::Result<_> {
        Ok(Account::query()
            .filter(Account::number.eq(number))
            .first_or_fail()
            .await?
            .id)
    };
    let (to, from) = if cents > 0 { ("1600", "1100") } else { ("1100", "1600") };
    let amount = Amount::new(cents.abs()).expect("a positive amount");
    let line = |account, side| NewLine {
        account,
        booking: Signed::new(side, amount),
        kostenplaats: None,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie: None,
        relatie: None,
    };
    let lines = vec![line(id(to).await?, Side::Debit), line(id(from).await?, Side::Credit)];
    JournalEntry::post(pen, "fiscal-status-test", NewEntry::new(on, "Btw".to_owned(), lines)?).await?;

    Ok(())
}

#[laravel::test]
async fn a_btw_account_with_a_balance_stays_after_btw_plicht_ends(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let after = date(2027, 7, 1);

    a.scope(async || {
        BtwStatus::set(&pen, date(2027, 1, 1), BtwPlicht::BtwPlichtig).await?;
        claim(&pen, date(2027, 3, 31), 2_100).await?;
        BtwStatus::set(&pen, after, BtwPlicht::Kor).await?;

        let on = shown(after).await?;
        assert!(has(&on, &["1600"]) && has_none(&on, &["1610", "4650"]), "{on:?}");

        // The settled aangifte leaves no balance, so the account hides.
        claim(&pen, after, -2_100).await?;
        assert!(has_none(&shown(after).await?, &BTW_ACCOUNTS));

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
                    give_role(&pen, user.id, grant).await?;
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
            give_role(&pen, bestuurslid.id, Grant::Bestuur).await?;
            let aspirant = member("aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            let kas = member("kas").await?;
            give_role(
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

/// Posts 121,00 from the bank to contributie on `on`, the btw lines with btw-code 1a when `btw`.
async fn sale(pen: &User, on: Date, btw: bool) -> laravel::Result<JournalEntry> {
    let id = async |number: &str| -> laravel::Result<_> {
        Ok(Account::query()
            .filter(Account::number.eq(number))
            .first_or_fail()
            .await?
            .id)
    };
    let code = btw.then(|| "1a".to_owned());
    let line = |account, side, cents: i64, btw_code: Option<String>| NewLine {
        account,
        booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
        kostenplaats: None,
        subkostenplaats: None,
        btw_code,
        rgs_mutatie: None,
        relatie: None,
    };
    let lines = vec![
        line(id("1100").await?, Side::Debit, 12_100, None),
        line(id("8000").await?, Side::Credit, 10_000, code.clone()),
        line(id("1600").await?, Side::Credit, 2_100, code),
    ];
    JournalEntry::post(
        pen,
        "fiscal-status-test",
        NewEntry::new(on, "Verkoop".to_owned(), lines)?,
    )
    .await
}

/// Where the penningmeester marks a tijdvak, beside its figures in the btw report.
const AANGIFTEN: &str = "/rapporten/btw/aangiften";

/// Marks the tijdvak from `tijdvak` as aangegeven on 10 December 2026, through the form.
async fn mark(app: &Application, vereniging: VerenigingId, user: &User, tijdvak: &str) -> TestResponse {
    as_user(
        app.post(AANGIFTEN)
            .form([("tijdvak", tijdvak), ("aangegeven_on", "2026-12-10")]),
        vereniging,
        user,
    )
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.7 and 4.12 (owner, 2026-12-14): an aangegeven tijdvak takes no new
// entry with a btw-code; entries without one still go in. The tijdvak of a boekjaar from
// 1 September is a boekjaarkwartaal (Uitvoeringsregeling AWR 1994 art. 25 lid 2).
#[laravel::test]
async fn an_aangegeven_tijdvak_refuses_new_lines_with_a_btw_code(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;

    mark(&app, a, &pen, "2026-09-01").await.assert_redirect();
    let page = as_user(app.get("/rapporten/btw?tijdvak=2026-09-01"), a, &pen).await;
    let report = page.assert_inertia();
    assert_eq!(
        report.prop("tijdvak").cloned(),
        Some(json!({ "from": "2026-09-01", "to": "2026-11-30" }))
    );
    let mark_shown = report.prop("aangifte").cloned().unwrap_or_default();
    assert_eq!(mark_shown["mark"]["on"], json!("2026-12-10"));
    assert_eq!(report.prop("canMark").cloned(), Some(json!(true)));
    let id = mark_shown["mark"]["id"].as_i64().unwrap_or_default();

    a.scope(async || {
        assert_eq!(audited(AuditAction::BtwTijdvakAangegeven).await?, 1);
        // Without a btw-code, and in the next tijdvak, an entry still goes in.
        sale(&pen, date(2026, 10, 1), false).await?;
        sale(&pen, date(2026, 12, 1), true).await?;
        Ok(())
    })
    .await?;

    // Without the mark the tijdvak takes btw lines again.
    as_user(app.delete(format!("{AANGIFTEN}/{id}")), a, &pen)
        .await
        .assert_redirect();
    a.scope(async || {
        assert_eq!(audited(AuditAction::BtwTijdvakHeropend).await?, 1);
        sale(&pen, date(2026, 10, 2), true).await?;
        Ok(())
    })
    .await?;

    mark(&app, a, &pen, "2026-09-01").await.assert_redirect();
    let refused = a.scope(async || sale(&pen, date(2026, 10, 3), true).await).await;
    let error = refused.expect_err("an aangegeven tijdvak");
    assert_eq!(error.status(), 422, "{error}");
    assert!(error.to_string().contains("aangegeven"), "{error}");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.7: a btw status never starts inside a tijdvak marked as aangegeven.
#[laravel::test]
async fn a_btw_status_never_starts_inside_an_aangegeven_tijdvak(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    mark(&app, a, &pen, "2026-09-01").await.assert_redirect();

    as_user(
        app.post(format!("{BTW}/status"))
            .form([("ingangsdatum", "2026-10-01"), ("status", "kor")]),
        a,
        &pen,
    )
    .await
    .assert_invalid_messages(&[("ingangsdatum", "btwTijdvakAangegeven")]);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_marks_a_tijdvak_of_the_own_vereniging(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let holders = a
        .scope(async || {
            BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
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
                    give_role(&pen, user.id, grant).await?;
                }
                assert_forbidden(BtwAangifte::mark(&user, date(2026, 9, 1), date(2026, 12, 10)).await);
                holders.push(user);
            }
            Ok(holders)
        })
        .await?;
    for holder in &holders {
        mark(&app, a, holder, "2026-09-01").await.assert_forbidden();
    }

    // A tijdvak starts on its own first day, and is marked once.
    mark(&app, a, &pen, "2026-10-01")
        .await
        .assert_invalid_messages(&[("tijdvak", "btwTijdvak")]);
    mark(&app, a, &pen, "2026-09-01").await.assert_redirect();
    mark(&app, a, &pen, "2026-09-01")
        .await
        .assert_invalid_messages(&[("tijdvak", "btwTijdvakAangegeven")]);

    let id = a
        .scope(async || Ok(BtwAangifte::query().first_or_fail().await?.id))
        .await?;
    for holder in &holders {
        as_user(app.delete(format!("{AANGIFTEN}/{id}")), a, holder)
            .await
            .assert_forbidden();
    }
    // B's penningmeester never reaches A's mark.
    as_user(app.delete(format!("{AANGIFTEN}/{id}")), b, &pen_b)
        .await
        .assert_not_found();
    a.scope(async || {
        assert!(BtwAangifte::query().exists().await?);
        Ok(())
    })
    .await
}

/// The form of both numbers; these tests leave the omzetbelastingnummer empty.
const NUMBERS: &str = "/settings/btw/nummers";

/// The btw-id column of `vereniging` as stored, ciphertext or none.
async fn stored_btw_id(vereniging: VerenigingId) -> laravel::Result<Option<Vec<u8>>> {
    vereniging
        .scope(async || Ok(Vereniging::find_or_fail(vereniging).await?.btw_id))
        .await
}

// NOTE: decision on #554 (2026-12-18): the penningmeester enters the btw-id of a btw-plichtige
// vereniging; it is encrypted under the vereniging's key (docs/ARCHITECTURE.md 4.1).
#[laravel::test]
async fn the_penningmeester_enters_and_removes_the_btw_id_which_is_stored_encrypted(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let _vies = vies(known(true));

    as_user(app.get(BTW), a, &pen)
        .await
        .assert_inertia()
        .equals("btwId", json!(null))
        .equals("ondernemer", false);
    a.scope(async || BtwStatus::set(&pen, date(2027, 1, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    as_user(
        app.put(NUMBERS)
            .form([("btw_id", "NL123456789B01"), ("omzetbelastingnummer", "")]),
        a,
        &pen,
    )
    .await
    .assert_redirect_to(BTW);

    let sealed = stored_btw_id(a).await?.expect("the btw-id is stored");
    assert!(
        !sealed.windows(9).any(|part| part == b"123456789"),
        "the btw-id is stored encrypted"
    );
    as_user(app.get(BTW), a, &pen)
        .await
        .assert_inertia()
        .equals("btwId", "NL123456789B01")
        .equals("ondernemer", true);
    a.scope(async || {
        assert_eq!(audited(AuditAction::BtwIdChanged).await?, 1);
        Ok(())
    })
    .await?;

    as_user(
        app.put(NUMBERS).form([("btw_id", ""), ("omzetbelastingnummer", "")]),
        a,
        &pen,
    )
    .await
    .assert_redirect_to(BTW);
    assert_eq!(stored_btw_id(a).await?, None);
    a.scope(async || {
        assert_eq!(audited(AuditAction::BtwIdChanged).await?, 2);
        Ok(())
    })
    .await
}

// NOTE: a vereniging in the kleineondernemersregeling is an ondernemer (Wet OB 1968 art. 25a
// lid 1) and has a btw-id; one that was never an ondernemer gets no field (owner, 2026-12-18).
#[laravel::test]
async fn the_btw_id_shows_for_a_vereniging_in_the_kor_and_not_for_a_niet_btw_plichtige(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || BtwStatus::set(&pen, date(2027, 1, 1), BtwPlicht::NietBtwPlichtig).await)
        .await?;
    as_user(app.get(BTW), a, &pen)
        .await
        .assert_inertia()
        .equals("ondernemer", false);

    a.scope(async || BtwStatus::set(&pen, date(2027, 4, 1), BtwPlicht::Kor).await)
        .await?;
    as_user(app.get(BTW), a, &pen)
        .await
        .assert_inertia()
        .equals("ondernemer", true);

    a.scope(async || BtwStatus::set(&pen, date(2027, 7, 1), BtwPlicht::NietBtwPlichtig).await)
        .await?;
    as_user(app.get(BTW), a, &pen)
        .await
        .assert_inertia()
        .equals("ondernemer", true);
    Ok(())
}

// NOTE: Belastingdienst, "Btw-identificatienummer en omzetbelastingnummer"
// (docs/specs/belastingdienst/pages/btw-id.html): NL, 9 cijfers, B and 2 cijfers.
#[laravel::test]
async fn a_btw_id_of_another_form_is_refused(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    for wrong in [
        "nl123456789b01",
        "NL12345678B01",
        "NL1234567890B01",
        "NL123456789B1",
        "NL123456789X01",
        "BE0123456789",
        "123456789B01",
        "NL 123456789 B01",
        "NL123456789B01 extra",
    ] {
        as_user(
            app.put(NUMBERS).form([("btw_id", wrong), ("omzetbelastingnummer", "")]),
            a,
            &pen,
        )
        .await
        .assert_invalid_messages(&[("btw_id", "btwId")]);
    }
    assert_eq!(stored_btw_id(a).await?, None);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_sets_the_btw_id_of_their_own_vereniging(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let _vies = vies(known(true));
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
                    give_role(&pen, user.id, grant).await?;
                }
                holders.push(user);
            }
            Role::set_may_book(&pen, holders[0].id, true).await?;
            for holder in &holders {
                assert_forbidden(Vereniging::set_btw_id(holder, Some("NL123456789B01")).await);
            }

            Ok(holders)
        })
        .await?;

    for holder in &holders {
        as_user(
            app.put(NUMBERS)
                .form([("btw_id", "NL123456789B01"), ("omzetbelastingnummer", "")]),
            a,
            holder,
        )
        .await
        .assert_forbidden();
    }
    app.put(NUMBERS)
        .form([("btw_id", "NL123456789B01"), ("omzetbelastingnummer", "")])
        .await
        .assert_redirect_to("/sign-in");
    assert_eq!(stored_btw_id(a).await?, None);

    // Another vereniging's penningmeester sets only that vereniging's btw-id.
    as_user(
        app.put(NUMBERS)
            .form([("btw_id", "NL987654321B02"), ("omzetbelastingnummer", "")]),
        b,
        &pen_b,
    )
    .await
    .assert_redirect_to(BTW);
    assert_eq!(stored_btw_id(a).await?, None);
    let b_btw_id = b
        .scope(async || Vereniging::find_or_fail(b).await?.decrypt_btw_id().await)
        .await?;
    assert_eq!(b_btw_id.as_deref(), Some("NL987654321B02"));

    Ok(())
}
