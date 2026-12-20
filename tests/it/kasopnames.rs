// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{
    Account, AccountChange, AuditAction, AuditRecord, Grant, JournalEntry, JournalLine, Kasopname, NewEntry, User,
    VerenigingId,
};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use laravel::validation::Sometimes;
use opencash_money::{Cents, Side};
use serde_json::{Value, json};

use super::assets::session;
use super::database::check_now;
use super::journal::{SOURCE, account, line};
use super::verenigingen::{give_role, member, vereniging};

/// A vereniging whose kas 1000 holds 100 euro in the books, on 2026-12-01.
async fn with_kas(app: &Application, name: &str) -> laravel::Result<(VerenigingId, User)> {
    app.travel_to(date(2026, 12, 1).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    let (v, pen) = vereniging(app, name).await?;
    v.scope(async || {
        let lines = vec![
            line(account("1000").await?, Side::Debit, 10_000),
            line(account("1100").await?, Side::Credit, 10_000),
        ];
        JournalEntry::post(
            &pen,
            SOURCE,
            NewEntry::new(date(2026, 10, 1), "Kas gevuld".to_owned(), lines)?,
        )
        .await?;
        Ok(())
    })
    .await?;

    Ok((v, pen))
}

async fn count(app: &Application, v: VerenigingId, user: &User, body: Value) -> TestResponse {
    app.post("/boekingen/kas")
        .acting_as(user)
        .with_session(session(v))
        .from("/boekingen/kas")
        .json(body)
        .await
}

/// The lines of the entry of the only count, as (account number, cents) by number.
async fn booked() -> laravel::Result<Vec<(String, i64)>> {
    let kept = Kasopname::query().first_or_fail().await?;
    let entry = kept.journal_entry_id.or_abort(500)?;
    let mut lines = Vec::new();
    for line in JournalLine::query()
        .filter(JournalLine::journal_entry_id.eq(entry))
        .get()
        .await?
    {
        let number = Account::find_or_fail(line.account_id).await?.number;
        lines.push((number, line.amount.get()));
    }
    lines.sort();
    Ok(lines)
}

// NOTE: #1057 (2026-12-19): a surplus debits the kas and credits 4620 Kasverschillen (RGS
// WBedAdlKav), with the counter's reason on the entry.
#[laravel::test]
async fn a_surplus_credits_kasverschillen_with_the_reason(app: Application) -> laravel::Result<()> {
    let (v, pen) = with_kas(&app, "A").await?;
    let kas = v.scope(async || account("1000").await).await?;

    count(
        &app,
        v,
        &pen,
        json!({ "account": kas, "counted": 10_500, "reason": "Fooi borrel niet geboekt" }),
    )
    .await
    .assert_redirect();

    v.scope(async || {
        check_now().await?;
        let kept = Kasopname::query().first_or_fail().await?;
        assert_eq!((kept.counted, kept.books), (Cents::new(10_500)?, Cents::new(10_000)?));
        assert_eq!(kept.counted_on, date(2026, 12, 1));
        assert_eq!(
            booked().await?,
            vec![("1000".to_owned(), 500), ("4620".to_owned(), -500)]
        );
        let entry = JournalEntry::find_or_fail(kept.journal_entry_id.or_abort(500)?).await?;
        assert_eq!(
            entry.decrypt_reason().await?.as_deref(),
            Some("Fooi borrel niet geboekt")
        );
        assert_eq!(entry.decrypt_description().await?, "Kasopname");
        let audit = AuditRecord::query()
            .order_by(AuditRecord::id.desc())
            .first_or_fail()
            .await?;
        assert_eq!(audit.action, AuditAction::JournalEntryPosted);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_shortage_debits_kasverschillen(app: Application) -> laravel::Result<()> {
    let (v, pen) = with_kas(&app, "A").await?;
    let kas = v.scope(async || account("1000").await).await?;

    count(
        &app,
        v,
        &pen,
        json!({ "account": kas, "counted": 9_750, "reason": "Wisselgeld kwijt" }),
    )
    .await
    .assert_redirect();

    v.scope(async || {
        check_now().await?;
        assert_eq!(
            booked().await?,
            vec![("1000".to_owned(), -250), ("4620".to_owned(), 250)]
        );
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_count_without_a_difference_books_nothing_and_needs_no_reason(app: Application) -> laravel::Result<()> {
    let (v, pen) = with_kas(&app, "A").await?;
    let kas = v.scope(async || account("1000").await).await?;
    let entries = v.scope(async || JournalEntry::query().count().await).await?;

    count(&app, v, &pen, json!({ "account": kas, "counted": 10_000 }))
        .await
        .assert_redirect();

    v.scope(async || {
        let kept = Kasopname::query().first_or_fail().await?;
        assert_eq!(kept.journal_entry_id, None);
        assert_eq!(JournalEntry::query().count().await?, entries);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_difference_without_a_reason_is_refused(app: Application) -> laravel::Result<()> {
    let (v, pen) = with_kas(&app, "A").await?;
    let kas = v.scope(async || account("1000").await).await?;

    count(
        &app,
        v,
        &pen,
        json!({ "account": kas, "counted": 9_000, "reason": "  " }),
    )
    .await
    .assert_invalid_messages(&[("reason", "kasReason")]);
    count(&app, v, &pen, json!({ "account": kas, "counted": -1 }))
        .await
        .assert_invalid_messages(&[("counted", "kasCounted")]);

    v.scope(async || {
        assert_eq!(Kasopname::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn only_a_kas_of_the_own_vereniging_is_counted(app: Application) -> laravel::Result<()> {
    let (a, pen) = with_kas(&app, "A").await?;
    let bank = a.scope(async || account("1100").await).await?;
    let (b, _) = vereniging(&app, "B").await?;
    let other = b.scope(async || account("1000").await).await?;

    count(&app, a, &pen, json!({ "account": bank, "counted": 100 }))
        .await
        .assert_invalid_messages(&[("account", "kasAccount")]);
    count(&app, a, &pen, json!({ "account": other, "counted": 100 }))
        .await
        .assert_invalid_messages(&[("account", "kasAccount")]);

    for v in [a, b] {
        v.scope(async || {
            assert_eq!(Kasopname::query().count().await?, 0);
            Ok(())
        })
        .await?;
    }
    Ok(())
}

#[laravel::test]
async fn kasverschillen_turned_off_names_the_account_to_turn_on(app: Application) -> laravel::Result<()> {
    let (v, pen) = with_kas(&app, "A").await?;
    let kas = v
        .scope(async || {
            let mut verschillen = Account::query()
                .filter(Account::number.eq("4620"))
                .first_or_fail()
                .await?;
            Account::change(
                &pen,
                &mut verschillen,
                AccountChange {
                    enabled: Sometimes::Present(false),
                    ..AccountChange::default()
                },
            )
            .await?;
            account("1000").await
        })
        .await?;

    count(
        &app,
        v,
        &pen,
        json!({ "account": kas, "counted": 10_100, "reason": "Fooi" }),
    )
    .await
    .assert_invalid_messages(&[("counted", "kasAccountOff|4620 Kasverschillen")]);

    v.scope(async || {
        assert_eq!(Kasopname::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_page_shows_each_kas_the_difference_and_the_counts(app: Application) -> laravel::Result<()> {
    let (v, pen) = with_kas(&app, "A").await?;
    let kas = v.scope(async || account("1000").await).await?;
    count(
        &app,
        v,
        &pen,
        json!({ "account": kas, "counted": 10_500, "reason": "Fooi" }),
    )
    .await
    .assert_redirect();

    app.get(format!("/boekingen/kas?rekening={kas}&geteld=10000"))
        .acting_as(&pen)
        .with_session(session(v))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Kas/Index")
        .equals("canBook", true)
        .equals("accounts.0.number", "1000")
        .equals("accounts.0.saldo", 10_500)
        .equals("difference", -500)
        .equals("counts.0.counted", 10_500)
        .equals("counts.0.difference", 500)
        .equals("counts.0.reason", "Fooi")
        .equals("counts.0.entry.number", "2026-0002");
    app.get("/jaarafsluiting")
        .acting_as(&pen)
        .with_session(session(v))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("kassen.0.name", "Kas")
        .equals("kassen.0.lastCount", "2026-12-01");

    Ok(())
}

#[laravel::test]
async fn the_kascommissie_reads_the_kas_and_counts_nothing(app: Application) -> laravel::Result<()> {
    let (v, pen) = with_kas(&app, "A").await?;
    let (kascommissie, lid, kas) = v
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
            Ok((kascommissie, member("lid").await?, account("1000").await?))
        })
        .await?;

    app.get("/boekingen/kas")
        .acting_as(&kascommissie)
        .with_session(session(v))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("canBook", false);
    count(&app, v, &kascommissie, json!({ "account": kas, "counted": 10_000 }))
        .await
        .assert_status(403);
    app.get("/boekingen/kas")
        .acting_as(&lid)
        .with_session(session(v))
        .await
        .assert_status(403);
    count(&app, v, &lid, json!({ "account": kas, "counted": 10_000 }))
        .await
        .assert_status(403);

    v.scope(async || {
        assert_eq!(Kasopname::query().count().await?, 0);
        Ok(())
    })
    .await
}
